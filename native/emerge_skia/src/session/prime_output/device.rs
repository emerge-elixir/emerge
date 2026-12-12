//! Render directly to a linear Vulkan image, release to EXTERNAL and export
//! its sync file. Each exported allocation is immutable: no producer reuse
//! can race a late holder. Only file descriptors leave the device thread.
use crate::session::stats::gpu::VkTimer;
use crate::vk_window::selection_node::open_selection_node;
use crate::{
    session::{DeviceReport, DrmReport},
    vk_window::{
        device::{ExactDeviceRequirements, VulkanDevice},
        export::ExportableSyncFdSemaphore,
        external_image::{EXPORTED_PRIME_IMAGE_USAGE, ExportedDmaBufImage},
        ganesh::{GaneshContext, TargetImageState, VulkanTargetFormat, VulkanTargetSurface},
        instance::VulkanInstance,
        raw,
    },
};
use ash::vk;
use skia_safe::{Canvas, gpu};
use std::{
    os::fd::{AsRawFd, BorrowedFd, OwnedFd},
    sync::Arc,
};
use video_interop::{AcquireSync, Descriptor, Layer, Modifier, Object, Plane, SyncFile};
pub(in crate::session) const AB24: u32 = u32::from_le_bytes(*b"AB24");
pub(in crate::session) struct Export {
    pub descriptor: Descriptor,
    pub acquire: AcquireSync,
    #[cfg(feature = "wayland")]
    _single: Option<super::credit_hint::Single>,
    _memory: OwnedFd,
    _fence: OwnedFd,
}
#[cfg(feature = "wayland")]
impl Export {
    pub fn with_credit_hint(mut self, single: bool) -> Self {
        if single {
            self._single = super::credit_hint::Single::register(&self._memory);
        }
        self
    }
}
struct Context {
    ctx: GaneshContext,
    signal: ExportableSyncFdSemaphore,
}
pub(in crate::session) struct Device {
    pub(super) timer: VkTimer,
    gpu: Option<Box<Context>>,
    first: Option<ExportedDmaBufImage>,
    pub bytes: usize,
    pub dev: Arc<VulkanDevice>,
    size: (u32, u32),
}
impl Device {
    pub fn new(path: Option<&str>, size: (u32, u32)) -> Result<(Self, DeviceReport), String> {
        let (_fd, path, node) = open_selection_node(path)?;
        let instance = VulkanInstance::new(&[])?;
        let dev = VulkanDevice::new_for_drm_node(
            instance,
            ExactDeviceRequirements {
                required_extensions: &[
                    ash::khr::external_memory_fd::NAME,
                    ash::ext::external_memory_dma_buf::NAME,
                    ash::ext::image_drm_format_modifier::NAME,
                    ash::khr::external_semaphore_fd::NAME,
                    ash::ext::physical_device_drm::NAME,
                ],
                require_timestamps: false,
                selection_node: node,
            },
        )?;
        let d = dev.report();
        let report = DeviceReport {
            physical_device_name: d.physical_device_name.clone(),
            driver_name: d.driver_name.clone(),
            driver_id: d.driver_id.clone(),
            software: d.software,
            drm_node: Some(DrmReport {
                path,
                match_field: node.field.as_str().into(),
                major: node.node.major,
                minor: node.node.minor,
            }),
        };
        let first = ExportedDmaBufImage::new_linear_rgba(dev.clone(), size)?;
        let bytes = first
            .fd_allocation_size()
            .try_into()
            .map_err(|_| "PRIME allocation exceeds usize")?;
        let ctx = GaneshContext::new(&dev)?;
        let signal = ExportableSyncFdSemaphore::new(dev.clone())?;
        Ok((
            Self {
                timer: VkTimer::disabled(),
                gpu: Some(Box::new(Context { ctx, signal })),
                first: Some(first),
                bytes,
                dev,
                size,
            },
            report,
        ))
    }
    pub fn quarantined(&self) -> bool {
        self.gpu.is_none()
    }
    pub fn draw(
        &mut self,
        paint: impl FnOnce(&Canvas) -> Result<(), String>,
    ) -> Result<Export, String> {
        let image = match self.first.take() {
            Some(i) => i,
            None => ExportedDmaBufImage::new_linear_rgba(self.dev.clone(), self.size)?,
        };
        if image.fd_allocation_size() != self.bytes as u64 {
            return Err("PRIME allocation changed size".into());
        }
        let gpu = self.gpu.as_mut().ok_or("PRIME device quarantined")?;
        let mut target = VulkanTargetSurface::new_with_format_usage_and_tiling(
            &mut gpu.ctx,
            image.image(),
            image.dimensions(),
            TargetImageState {
                layout: vk::ImageLayout::UNDEFINED,
                queue_family_index: self.dev.queue_family_index(),
            },
            VulkanTargetFormat::Rgba8888,
            EXPORTED_PRIME_IMAGE_USAGE,
            gpu::vk::ImageTiling::DRM_FORMAT_MODIFIER_EXT,
        )?;
        let s = target.surface_mut();
        s.canvas().clear(skia_safe::Color::TRANSPARENT);
        let result = (|| {
            paint(s.canvas())?;
            let state = gpu::vk::mutable_texture_states::new_vulkan(
                gpu::vk::ImageLayout::GENERAL,
                video_interop::vulkan::DMA_BUF_EXTERNAL_QUEUE_FAMILY,
            );
            let mut info = gpu::FlushInfo::default();
            let mut sem = unsafe {
                gpu::backend_semaphores::make_vk(raw::semaphore_to_skia(gpu.signal.begin_signal()?))
            };
            unsafe { info.set_signal_semaphores(std::slice::from_mut(&mut sem)) };
            let ctx = gpu.ctx.direct_context_mut()?;
            let submitted = self.timer.flush(|_| {
                Ok::<_, String>(
                    ctx.flush_surface_with_texture_state(s, &info, Some(&state))
                        .map_err(|e| format!("PRIME flush: {e:?}"))?
                        == gpu::SemaphoresSubmitted::Yes
                        && ctx.submit(gpu::SyncCpu::No),
                )
            })?;
            if !submitted || ctx.abandoned() {
                return Err("PRIME GPU submission failed".into());
            }
            let fence = gpu.signal.export_submitted_sync_fd()?;
            let memory = unsafe { BorrowedFd::borrow_raw(image.fd()) }
                .try_clone_to_owned()
                .map_err(|e| e.to_string())?;
            let p = image.plane();
            Ok(Export {
                descriptor: Descriptor {
                    version: 1,
                    objects: vec![Object {
                        fd: memory.as_raw_fd(),
                        size: image.fd_allocation_size(),
                        modifier: Modifier::Explicit(image.modifier()),
                    }],
                    layers: vec![Layer {
                        fourcc: AB24,
                        planes: vec![Plane {
                            object_index: 0,
                            offset: p.offset,
                            pitch: p.pitch,
                        }],
                    }],
                },
                acquire: AcquireSync::SyncFile(SyncFile {
                    acquire_fence_fd: fence.as_raw_fd(),
                }),
                #[cfg(feature = "wayland")]
                _single: None,
                _memory: memory,
                _fence: fence,
            })
        })();
        // Unlike scanout we destroy the Vulkan wrappers here. Complete driver
        // work before returning; the duplicated DMA-BUF still owns its pages.
        if let Err(e) = self.dev.wait_idle("headless PRIME export") {
            if self.dev.is_device_lost() {
                gpu.ctx.abandon()
            } else {
                // Completion is uncertain: neither semaphore, surface, nor its
                // backing can be destroyed on the way out of the worker.
                std::mem::forget((self.gpu.take(), target, image));
            }
            return Err(e);
        }
        if result.is_err() {
            gpu.ctx.abandon()
        }
        result
    }
}
