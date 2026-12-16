//! Draw straight into negotiated tiled images. Linear exports need a private
//! composition surface. Both paths release fresh images to EXTERNAL with a
//! sync file; the producer never reuses a leased allocation.
use super::export::Export;
use crate::session::stats::gpu::VkTimer;
use crate::vk_window::selection_node::open_selection_node;
use crate::{
    session::{DeviceReport, DrmReport},
    tree::storage::{Grant, Quota},
    vk_window::{
        device::{ExactDeviceRequirements, VulkanDevice},
        export::ExportableSyncFdSemaphore,
        external_image::{
            EXPORTED_PRIME_IMAGE_USAGE, ExportLayout, ExportedDmaBufImage, negotiate,
        },
        ganesh::{
            GaneshContext, TargetImageState, VulkanTargetFormat, VulkanTargetSurface,
            text_surface_props,
        },
        instance::VulkanInstance,
        raw,
    },
};
use ash::vk;
use skia_safe::{
    AlphaType, BlendMode, Color, ColorType, ImageInfo, Paint, SamplingOptions, Surface, gpu,
};
use std::{os::fd::BorrowedFd, sync::Arc};
struct Context {
    // Drop the surface before shutting down its Ganesh context.
    composition: Option<(Surface, Option<Grant>)>,
    #[cfg(feature = "bench-diagnostics")]
    verify: bool,
    ctx: GaneshContext,
    signal: ExportableSyncFdSemaphore,
}
pub(in crate::session) struct Device {
    pub(super) timer: VkTimer,
    gpu: Option<Box<Context>>,
    first: Option<ExportedDmaBufImage>,
    pub bytes: usize,
    pub dev: Arc<VulkanDevice>,
    layout: ExportLayout,
}
impl Device {
    pub fn probe(
        path: Option<&str>,
        size: (u32, u32),
        optional: bool,
        quota: Option<&Quota>,
        accepts: impl Fn(u64) -> bool,
    ) -> Result<Option<(Self, DeviceReport)>, String> {
        let (_fd, path, node) = open_selection_node(path)?;
        let Some(instance) = VulkanInstance::probe(&[], optional)? else {
            return Ok(None);
        };
        let Some(dev) = VulkanDevice::probe_drm_node(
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
            optional,
        )?
        else {
            return Ok(None);
        };
        let Some(layout) = negotiate(&dev, size, accepts)? else {
            return if optional {
                Ok(None)
            } else {
                Err("no compatible Vulkan PRIME AB24 modifier".into())
            };
        };
        if optional && crate::vk_window::export::validate_sync_fd_export(&dev).is_err() {
            return Ok(None);
        }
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
        let first = ExportedDmaBufImage::new_rgba(dev.clone(), layout)?;
        let bytes = first
            .fd_allocation_size()
            .try_into()
            .map_err(|_| "PRIME allocation exceeds usize")?;
        let mut ctx = GaneshContext::new(&dev)?;
        let composition = if layout.linear() {
            let info = ImageInfo::new(
                (size.0 as i32, size.1 as i32),
                ColorType::RGBA8888,
                AlphaType::Premul,
                None,
            );
            // One surface per producer, independent of exported reader credits.
            let grant = quota
                .map(|q| q.reserve_reader(info.compute_min_byte_size()))
                .transpose()?;
            let composition = gpu::surfaces::render_target(
                ctx.direct_context_mut()?,
                gpu::Budgeted::Yes,
                &info,
                None,
                gpu::SurfaceOrigin::TopLeft,
                Some(&text_surface_props()),
                false,
                false,
            )
            .ok_or("cannot allocate Vulkan PRIME composition surface")?;
            Some((composition, grant))
        } else {
            None
        };
        let signal = ExportableSyncFdSemaphore::new(dev.clone())?;
        Ok(Some((
            Self {
                timer: VkTimer::disabled(),
                gpu: Some(Box::new(Context {
                    composition,
                    ctx,
                    signal,
                    #[cfg(feature = "bench-diagnostics")]
                    verify: std::env::var_os("EMERGE_BENCH_VERIFY").is_some(),
                })),
                first: Some(first),
                bytes,
                dev,
                layout,
            },
            report,
        )))
    }
    #[cfg(feature = "bench-diagnostics")]
    pub(super) fn prepare(&mut self) -> Result<(), String> {
        assert!(self.first.is_none());
        let image = ExportedDmaBufImage::new_rgba(self.dev.clone(), self.layout)?;
        if image.fd_allocation_size() != self.bytes as u64 {
            return Err("PRIME allocation changed size".into());
        }
        self.first = Some(image);
        Ok(())
    }
    #[cfg(feature = "bench-diagnostics")]
    pub(super) fn discard(&mut self) {
        self.first = None;
    }
    pub fn quarantined(&self) -> bool {
        self.gpu.is_none()
    }
    pub fn draw(
        &mut self,
        single: bool,
        paint: impl FnOnce(&mut Surface) -> Result<(), String>,
    ) -> Result<Export, String> {
        let image = match self.first.take() {
            Some(i) => i,
            None => ExportedDmaBufImage::new_rgba(self.dev.clone(), self.layout)?,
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
        let result = (|| {
            // Multi-draw rendering on a linear DMA-BUF intermittently lost
            // pixel pairs on RADV, even on direct replay. Do all blending
            // on Ganesh's render target. Src must replace even transparent
            // pixels; the exported allocation has undefined prior contents.
            {
                let surface = match &mut gpu.composition {
                    Some((surface, _)) => surface,
                    None => &mut *s,
                };
                let count = surface.canvas().save();
                surface.canvas().clear(Color::TRANSPARENT);
                let result = paint(surface);
                surface.canvas().restore_to_count(count);
                result?;
            }
            if let Some((composition, _)) = &mut gpu.composition {
                let mut copy = Paint::default();
                copy.set_blend_mode(BlendMode::Src);
                composition.draw(
                    s.canvas(),
                    (0., 0.),
                    SamplingOptions::default(),
                    Some(&copy),
                );
                #[cfg(feature = "bench-diagnostics")]
                if gpu.verify {
                    verify_copy(composition, s)?;
                }
            }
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
            Ok(Export::new(
                memory,
                image.fd_allocation_size(),
                p.offset,
                p.pitch,
                self.layout.modifier,
                Some(fence),
                single,
            ))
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

#[cfg(feature = "bench-diagnostics")]
fn verify_copy(source: &mut Surface, export: &mut Surface) -> Result<(), String> {
    let info = source.image_info();
    let read = |s: &mut Surface| {
        let mut pixels = vec![0; info.compute_min_byte_size()];
        s.read_pixels(&info, &mut pixels, info.min_row_bytes(), (0, 0))
            .then_some(pixels)
            .ok_or("Vulkan PRIME readback failed")
    };
    if read(source)? != read(export)? {
        return Err("Vulkan PRIME export differs from composition".into());
    }
    Ok(())
}
