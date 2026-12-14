//! Offscreen GPU owner. At most one read is submitted; newer scenes coalesce
//! in the existing command slot while the presenter services controls and pins.
use super::{presentation::Frame, *};
#[cfg(feature = "vulkan")]
use crate::vk_window::{
    device::{DeviceRequirements, VulkanDevice},
    ganesh::GaneshContext,
    instance::VulkanInstance,
    selection_node::open_selection_node,
};
use skia_safe::{
    AlphaType, Color, ColorType, IRect, ImageInfo, Surface, gpu,
    surface::{AsyncReadResult, RescaleGamma, RescaleMode},
};
use std::{cell::Cell, rc::Rc};

enum Device {
    #[cfg(feature = "opengl")]
    Gl(Box<egl::Gl>),
    #[cfg(feature = "vulkan")]
    Vk(Box<Vulkan>),
}
#[cfg(feature = "vulkan")]
struct Vulkan {
    timer: stats::gpu::VkTimer,
    ctx: GaneshContext,
    _dev: Arc<VulkanDevice>,
}
#[cfg(feature = "vulkan")]
impl Vulkan {
    fn open(owner: &Owner, path: Option<&str>) -> Result<Option<(Device, Selected)>, String> {
        let requested = path.map(|p| open_selection_node(Some(p))).transpose()?;
        let Some(instance) = VulkanInstance::probe(&[], owner.api == "auto")? else {
            return Ok(None);
        };
        // No WSI, external memory, sync-fd or split queue requirement.
        let Some(dev) = VulkanDevice::probe_surface(
            instance,
            DeviceRequirements {
                required_extensions: &[],
                require_timestamps: false,
                compositor_device: None,
                selection_node: requested.as_ref().map(|(_, _, n)| *n),
            },
            |_, _| Ok(true),
        )?
        else {
            return Ok(None);
        };
        let d = dev.report();
        let selected = Selected::Vk(DeviceReport {
            physical_device_name: d.physical_device_name.clone(),
            driver_name: d.driver_name.clone(),
            driver_id: d.driver_id.clone(),
            software: d.software,
            drm_node: requested.map(|(_, path, node)| DrmReport {
                path,
                match_field: node.field.as_str().into(),
                major: node.node.major,
                minor: node.node.minor,
            }),
        });
        let ctx = GaneshContext::new(&dev)?;
        let timer = stats::gpu::VkTimer::primary(&owner.stats, &dev);
        Ok(Some((
            Device::Vk(Box::new(Self {
                ctx,
                timer,
                _dev: dev,
            })),
            selected,
        )))
    }
}
impl Device {
    fn open(owner: &Owner, _path: Option<&str>) -> Result<Option<(Self, Selected)>, String> {
        let api = owner.api.as_str();
        #[cfg(feature = "vulkan")]
        if matches!(api, "auto" | "vulkan")
            && let Some(v) = Vulkan::open(owner, _path)?
        {
            return Ok(Some(v));
        }
        #[cfg(feature = "opengl")]
        if matches!(api, "auto" | "opengl")
            && let Some(path) = crate::dri::automatic()?
            && let Some(g) = egl::Gl::open(&path, &owner.stats)?
        {
            return Ok(Some((Self::Gl(Box::new(g)), Selected::Gl)));
        }
        match api {
            "auto" | "raster" => Ok(None),
            _ => Err(format!("no available hardware headless {api} renderer")),
        }
    }
    fn ctx(&mut self) -> Result<&mut gpu::DirectContext, String> {
        match self {
            #[cfg(feature = "opengl")]
            Self::Gl(g) => Ok(&mut g.ctx),
            #[cfg(feature = "vulkan")]
            Self::Vk(v) => v.ctx.direct_context_mut(),
        }
    }
    fn flush(&mut self, s: &mut Surface) -> Result<(), String> {
        let mut submit = |ctx: &mut gpu::DirectContext| {
            ctx.flush_surface(s)
                .map_err(|e| format!("binary GPU flush: {e:?}"))?;
            if !ctx.submit(gpu::SyncCpu::No) {
                return Err("binary GPU submission failed".to_string());
            }
            Ok(())
        };
        match self {
            #[cfg(feature = "opengl")]
            Self::Gl(g) => g.timer.flush(|| submit(&mut g.ctx)),
            #[cfg(feature = "vulkan")]
            Self::Vk(v) => v.timer.flush(|_| submit(v.ctx.direct_context_mut()?)),
        }
    }
    fn poll(&mut self) -> Option<Instant> {
        match self {
            #[cfg(feature = "opengl")]
            Self::Gl(g) => g.timer.poll(),
            #[cfg(feature = "vulkan")]
            Self::Vk(v) => v.timer.poll(),
        }
    }
}

pub(super) struct BinaryGpu {
    surface: Surface,
    painter: crate::tree::GeometryPainter,
    pending: Option<Frame<Bundle>>,
    result: Rc<Cell<Option<Option<AsyncReadResult>>>>,
    device: Device,
    channels: Channels,
    info: ImageInfo,
    _grant: crate::tree::storage::Grant,
}
impl BinaryGpu {
    pub fn new(owner: &Owner, sink: &BinarySink) -> Result<Option<Self>, String> {
        let Some((mut device, selected)) = Device::open(owner, sink.path.as_deref())? else {
            return Ok(None);
        };
        let (w, h) = lock(&owner.pipe)?.view.ok_or("missing binary view")?.size;
        let info = ImageInfo::new(
            (w as i32, h as i32),
            ColorType::RGBA8888,
            AlphaType::Premul,
            None,
        );
        let grant = owner
            .admission
            .media_quota()
            .reserve_reader(w as usize * h as usize * 4)?;
        let surface = gpu::surfaces::render_target(
            device.ctx()?,
            gpu::Budgeted::Yes,
            &info,
            None,
            gpu::SurfaceOrigin::TopLeft,
            None,
            false,
            false,
        )
        .ok_or("cannot allocate binary GPU surface")?;
        owner
            .selected
            .set(selected)
            .map_err(|_| "already selected")?;
        Ok(Some(Self {
            surface,
            painter: Default::default(),
            pending: None,
            result: Default::default(),
            device,
            channels: sink.channels,
            info,
            _grant: grant,
        }))
    }
    pub fn service(&mut self, owner: &Owner) -> Result<Option<Instant>, String> {
        let timer = self.device.poll();
        if self.pending.is_some() {
            let ctx = self.device.ctx()?;
            ctx.check_async_work_completion();
            if ctx.abandoned() {
                return Err("headless GPU context abandoned".into());
            }
            if let Some(result) = self.result.take() {
                let pixels = self.pixels(result.ok_or("binary GPU readback failed")?)?;
                let frame = self.pending.take().unwrap();
                self.complete(owner, frame, Arc::new(pixels))?;
            }
        } else {
            let (next, due) = {
                let mut p = lock(&owner.pipe)?;
                owner.draw(&mut p)
            };
            let Some(frame) = next else {
                return Ok(timer.into_iter().chain(due).min());
            };
            let mut times = owner.stats.draw_times();
            let b = &frame.value;
            let reused = owner.reused_pixels(&frame, self.channels.gray_target())?;
            if let Some(pixels) = reused {
                owner.drawn(b, times, true);
                self.complete(owner, frame, pixels)?;
            } else {
                let canvas = self.surface.canvas();
                canvas.clear(if self.channels.gray_target() {
                    Color::WHITE
                } else {
                    Color::TRANSPARENT
                });
                times.time(|t| &mut t.draw, || self.painter.record(canvas, &b.scene))?;
                times.time(
                    |t| &mut t.gpu_flush,
                    || self.device.flush(&mut self.surface),
                )?;
                let slot = self.result.clone();
                self.surface.async_rescale_and_read_pixels(
                    &self.info,
                    IRect::from_wh(self.info.width(), self.info.height()),
                    RescaleGamma::Src,
                    RescaleMode::Nearest,
                    move |r| slot.set(Some(r)),
                );
                if !self.device.ctx()?.submit(gpu::SyncCpu::No) {
                    return Err("cannot submit binary GPU readback".into());
                }
                owner.drawn(b, times, false);
                self.pending = Some(frame);
            }
        }
        Ok(Some(Instant::now() + Duration::from_millis(1)))
    }
    fn pixels(&self, r: AsyncReadResult) -> Result<Vec<u8>, String> {
        let stride = self.info.width() as usize * 4;
        if r.count() != 1 || r.data(0).is_null() || r.row_bytes(0) < stride {
            return Err("invalid GPU readback plane".into());
        }
        let gray = self.channels.gray_target();
        let width = if gray { stride / 4 } else { stride };
        let mut pixels = vec![0; width * self.info.height() as usize];
        for (y, row) in pixels.chunks_exact_mut(width).enumerate() {
            // SAFETY: Skia owns one RGBA plane of the requested height until
            // r drops. The last row need not include any trailing padding.
            let bytes = unsafe {
                std::slice::from_raw_parts(r.data(0).cast::<u8>().add(y * r.row_bytes(0)), stride)
            };
            if gray {
                // Match Skia Gray8 over white (SkComputeLuminance), NOT
                // the premultiplied transport conversion for :gray8.
                for (p, &[r, g, b, _]) in row.iter_mut().zip(bytes.as_chunks::<4>().0) {
                    *p = ((r as u16 * 54 + g as u16 * 183 + b as u16 * 19) >> 8) as u8;
                }
            } else {
                row.copy_from_slice(bytes);
            }
        }
        Ok(pixels)
    }
    fn complete(
        &self,
        owner: &Owner,
        frame: Frame<Bundle>,
        pixels: Arc<Vec<u8>>,
    ) -> Result<(), String> {
        #[cfg(feature = "stage-probes")]
        owner.probes.pause(
            probes::Stage::Drawing,
            frame.id.serial,
            frame.value.revision,
            owner,
        );
        let target =
            Cpu::Binary(self.channels).finish(frame.value.view.size, pixels, &frame.value.scene)?;
        owner.completed(frame.map(|bundle| Completed { bundle, target }))
    }
}
