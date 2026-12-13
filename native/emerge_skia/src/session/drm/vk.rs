//! No window system or swapchain: GBM owns the scanout storage. Vulkan must
//! match the configured node and import the actual BO modifier/stride/offset.
use super::{
    Bundle, Kms, Scanout,
    core::{Card, duplicate_card, open_vulkan_selection_node, prop_handle},
    gpu::CanvasTarget,
    modifiers::parse_in_formats_modifiers,
};
use crate::session::stats::gpu::VkTimer;
use crate::{
    session::{DeviceReport, DrmReport},
    vk_window::{
        device::{ExactDeviceRequirements, VulkanDevice},
        ganesh::{
            GANESH_TARGET_IMAGE_USAGE, GaneshContext, TargetImageState, VulkanTargetFormat,
            VulkanTargetSurface,
        },
        instance::VulkanInstance,
    },
};
use ash::vk;
use drm::control::{Device as _, FbCmd2Flags, framebuffer};
use gbm::{BufferObject, BufferObjectFlags, Device, Format, Modifier};
use skia_safe::gpu;
use std::{os::fd::AsRawFd, sync::Arc};
use video_interop::vulkan::{DMA_BUF_EXTERNAL_QUEUE_FAMILY, ImportedDmaBufImage, ImportedPlane};
struct Slot {
    surface: VulkanTargetSurface,
    signal: crate::vk_window::export::ExportableSyncFdSemaphore,
    _image: ImportedDmaBufImage<VulkanDevice>,
    bo: BufferObject<()>,
}
struct Registered(Arc<Card>, framebuffer::Handle);
impl Drop for Registered {
    fn drop(&mut self) {
        let _ = self.0.destroy_framebuffer(self.1);
    }
}
pub(super) struct Vk {
    pub video: Option<crate::session::video::prime::Worker>,
    fb: [Registered; 2],
    renderer: Renderer,
}
struct Renderer {
    timer: VkTimer,
    slots: [Slot; 2],
    next: usize,
    pub(super) canvas: CanvasTarget,
    ctx: GaneshContext,
    _gbm: Device<Card>,
    device: Arc<VulkanDevice>,
}
fn err(e: impl std::fmt::Display) -> String {
    format!("DRM Vulkan: {e}")
}
impl Vk {
    pub fn new(kms: &Kms, path: &str) -> Result<(Self, DeviceReport), String> {
        let props = kms.card.get_properties(kms.plane).map_err(err)?;
        prop_handle(
            &props.as_hashmap(kms.card.as_ref()).map_err(err)?,
            "IN_FENCE_FD",
        )?;
        let id = prop_handle(
            &props.as_hashmap(kms.card.as_ref()).map_err(err)?,
            "IN_FORMATS",
        )?;
        let blob = props
            .iter()
            .find_map(|(&k, &v)| (k == id).then_some(v))
            .ok_or("missing IN_FORMATS blob")?;
        let formats = parse_in_formats_modifiers(
            &kms.card.get_property_blob(blob).map_err(err)?,
            Format::Xrgb8888 as u32,
        )?;

        let (renderer, report) = Renderer::allocate(&kms.card, kms.dimensions(), path, formats)?;
        let register = |s: &Slot| {
            kms.card
                .add_planar_framebuffer(&s.bo, FbCmd2Flags::MODIFIERS)
                .map(|fb| Registered(kms.card.clone(), fb))
                .map_err(err)
        };
        let fb = [register(&renderer.slots[0])?, register(&renderer.slots[1])?];
        let video = crate::session::video::prime::Worker::vk(renderer.device.clone(), path.into());
        Ok((
            Self {
                video,
                fb,
                renderer,
            },
            report,
        ))
    }
    pub fn start_timer(&mut self, stats: &crate::session::stats::Collector) {
        self.renderer.timer = VkTimer::primary(stats, &self.renderer.device);
    }
    pub fn poll_timer(&mut self) -> Option<std::time::Instant> {
        self.renderer.timer.poll()
    }
    pub fn quiesce(&self) -> Result<(), String> {
        self.renderer.device.wait_idle("DRM scanout retirement")
    }
    pub fn read(&mut self) -> Result<Arc<Vec<u8>>, String> {
        self.renderer.canvas.read()
    }
    pub fn draw(&mut self, b: &Bundle, p: &super::Pointer) -> Result<Scanout, String> {
        let (idx, fence) = self.renderer.render(&b.scene, p)?;
        Ok(Scanout {
            fb: self.fb[idx].1,
            pixels: super::Pixels::DrmTarget,
            fence: Some(fence),
        })
    }
}
impl Renderer {
    fn allocate(
        card: &Card,
        size: (u32, u32),
        path: &str,
        formats: Vec<u64>,
    ) -> Result<(Self, DeviceReport), String> {
        let node = open_vulkan_selection_node(path)?;
        let instance = VulkanInstance::new(&[])?;
        let device = VulkanDevice::new_for_drm_node(
            instance,
            ExactDeviceRequirements {
                required_extensions: &[
                    ash::khr::external_memory_fd::NAME,
                    ash::khr::external_semaphore_fd::NAME,
                    ash::ext::external_memory_dma_buf::NAME,
                    ash::ext::image_drm_format_modifier::NAME,
                    ash::khr::image_format_list::NAME,
                    ash::ext::physical_device_drm::NAME,
                ],
                require_timestamps: false,
                selection_node: node.selection,
            },
        )?;
        let d = device.report();
        let report = DeviceReport {
            physical_device_name: d.physical_device_name.clone(),
            driver_name: d.driver_name.clone(),
            driver_id: d.driver_id.clone(),
            software: d.software,
            drm_node: Some(DrmReport {
                path: node.path,
                match_field: node.selection.field.as_str().into(),
                major: node.selection.node.major,
                minor: node.selection.node.minor,
            }),
        };
        let modifiers: Vec<_> = formats
            .into_iter()
            .filter(|&m| {
                video_interop::vulkan::validate_bgra_scanout_import_support(
                    device.as_ref(),
                    m,
                    GANESH_TARGET_IMAGE_USAGE,
                )
                .is_ok()
            })
            .collect();
        if modifiers.is_empty() {
            return Err("no common Vulkan/KMS scanout modifier".into());
        }
        let gbm = Device::new(duplicate_card(card)?).map_err(err)?;
        let mut ctx = GaneshContext::new(&device)?;
        let mut slot = || -> Result<Slot, String> {
            let bo: BufferObject<()> = gbm
                .create_buffer_object_with_modifiers2(
                    size.0,
                    size.1,
                    Format::Xrgb8888,
                    modifiers.iter().copied().map(Modifier::from),
                    BufferObjectFlags::RENDERING | BufferObjectFlags::SCANOUT,
                )
                .map_err(err)?;
            let m = u64::from(bo.modifier());
            if bo.format() != Format::Xrgb8888 || bo.plane_count() != 1 || !modifiers.contains(&m) {
                return Err("unsupported GBM scanout allocation".into());
            }
            let fd = bo.fd().map_err(err)?;
            let image = ImportedDmaBufImage::new_bgra_scanout(
                device.clone(),
                size,
                fd.as_raw_fd(),
                video_interop::dmabuf_allocation_size(fd.as_raw_fd()).map_err(err)?,
                m,
                ImportedPlane {
                    offset: bo.offset(0).into(),
                    pitch: bo.stride_for_plane(0),
                },
                GANESH_TARGET_IMAGE_USAGE,
            )?;
            let surface = VulkanTargetSurface::new_with_format_usage_and_tiling(
                &mut ctx,
                image.image(),
                size,
                TargetImageState {
                    layout: vk::ImageLayout::UNDEFINED,
                    queue_family_index: DMA_BUF_EXTERNAL_QUEUE_FAMILY,
                },
                VulkanTargetFormat::Bgra8888,
                GANESH_TARGET_IMAGE_USAGE,
                gpu::vk::ImageTiling::DRM_FORMAT_MODIFIER_EXT,
            )?;
            Ok(Slot {
                signal: crate::vk_window::export::ExportableSyncFdSemaphore::new(device.clone())?,
                surface,
                _image: image,
                bo,
            })
        };
        let slots = [slot()?, slot()?];
        let canvas = CanvasTarget::new(ctx.direct_context_mut()?, size)?;
        Ok((
            Self {
                slots,
                timer: VkTimer::disabled(),
                next: 0,
                canvas,
                ctx,
                _gbm: gbm,
                device,
            },
            report,
        ))
    }
    fn render(
        &mut self,
        scene: &crate::tree::Scene,
        p: &super::Pointer,
    ) -> Result<(usize, std::os::fd::OwnedFd), String> {
        let slot = &mut self.slots[self.next];
        let s = slot.surface.surface_mut();
        self.canvas.draw(scene, p, s)?;
        // KMS waits for the external-family release. Never give it an implicit
        // fence or reuse this slot before a replacing commit has completed.
        let ctx = self.ctx.direct_context_mut()?;
        let state = gpu::vk::mutable_texture_states::new_vulkan(
            gpu::vk::ImageLayout::GENERAL,
            DMA_BUF_EXTERNAL_QUEUE_FAMILY,
        );
        let mut info = gpu::FlushInfo::default();
        let signal = slot.signal.begin_signal()?;
        // The per-slot semaphore outlives submission. Skia borrows this one-element
        // array only for flush; successful SYNC_FD export consumes its payload.
        let mut sem = unsafe {
            gpu::backend_semaphores::make_vk(crate::vk_window::raw::semaphore_to_skia(signal))
        };
        unsafe { info.set_signal_semaphores(std::slice::from_mut(&mut sem)) };
        let submitted = self.timer.flush(|_| {
            let submitted = ctx
                .flush_surface_with_texture_state(s, &info, Some(&state))
                .map_err(err)?;
            Ok::<_, String>(
                submitted == gpu::SemaphoresSubmitted::Yes && ctx.submit(gpu::SyncCpu::No),
            )
        })?;
        if !submitted || ctx.abandoned() {
            return Err("Vulkan scanout buffer release failed".into());
        }
        self.next ^= 1;
        Ok((self.next ^ 1, slot.signal.export_submitted_sync_fd()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires explicit Vulkan render node; no master, lease or modeset"]
    fn render_node_vulkan_buffers_match_retained_scenes() {
        let (card, path, pointer) = super::super::tests::render_node();
        let (mut r, report) =
            Renderer::allocate(&card, (64, 32), &path, vec![u64::from(Modifier::Linear)]).unwrap();
        assert_eq!(report.drm_node.unwrap().path, path);
        let stats = crate::session::stats::Collector::new(true, false, None);
        r.timer = VkTimer::primary(&stats, &r.device);
        let reader =
            crate::session::video::prime::Worker::vk(r.device.clone(), path.clone().into())
                .expect("linear host-readable Vulkan import");
        let imported = reader.port.check_on(&path);
        for (reads, rgb) in [[53, 79, 201], [97, 59, 17], [99, 101, 103]]
            .into_iter()
            .enumerate()
        {
            let scene = crate::tree::drm_scene(rgb, Some(&imported));
            let (slot, fence) = r.render(&scene, &pointer).unwrap();
            let mut fd = [libc::pollfd {
                fd: fence.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            }];
            assert_eq!(
                crate::linux_wait::poll_fds(&mut fd, Some(std::time::Duration::from_secs(2)))
                    .unwrap(),
                1
            );
            assert_eq!(fd[0].revents, libc::POLLIN);
            super::super::tests::check_bo(&r.slots[slot].bo, &scene);
            assert_eq!(r.canvas.reads, reads);
            assert_eq!(*r.canvas.read().unwrap(), scene.rasterize().unwrap());
            assert_eq!(r.canvas.reads, reads + 1);
            while let Some(next) = r.timer.poll() {
                std::thread::sleep(next.saturating_duration_since(std::time::Instant::now()));
            }
        }
        stats.check_device_timer(3);
        r.canvas.check_text_phase();
    }
}
