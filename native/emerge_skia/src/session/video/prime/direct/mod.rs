//! Direct video imports live on the existing Ganesh draw context.
//! NIF threads wait for producer readiness, never operate the graphics context.
#[cfg(all(feature = "wayland", feature = "vulkan"))]
mod contract;
#[cfg(feature = "opengl")]
mod egl;
#[cfg(all(feature = "wayland", feature = "vulkan"))]
mod image;
#[cfg(all(feature = "wayland", feature = "vulkan"))]
mod vk;
use super::{
    layout::{Acquired, FORMATS, Input},
    mailboxes::{Mailboxes, Skip},
};
use crate::{
    session::{
        Owner, Wake,
        prime_output::export::AB24,
        video::{Refusal, borrowed::Holder},
    },
    tree::storage::{BUSY, Grant},
    video_frames::{Frame, GpuFrame, Picture},
};
use crossbeam_channel::{Sender, bounded};
use skia_safe::{AlphaType, ColorSpace, ColorType, ImageInfo, Rect, gpu};
use std::{
    sync::{Arc, Mutex, atomic::Ordering},
    time::{Duration, Instant},
};
use video_interop::{Format, OwnedFrame};
#[derive(Copy, Clone)]
enum Recipe {
    #[cfg(all(feature = "wayland", feature = "vulkan"))]
    Vk(contract::Recipe),
    #[cfg(feature = "opengl")]
    Gl(egl::Recipe),
}
impl Recipe {
    fn accepts(self, p: &Input) -> bool {
        match self {
            #[cfg(all(feature = "wayland", feature = "vulkan"))]
            Self::Vk(r) => r.accepts(p),
            #[cfg(feature = "opengl")]
            Self::Gl(r) => r.accepts(p),
        }
    }
}
enum Backend {
    #[cfg(all(feature = "wayland", feature = "vulkan"))]
    Vk(
        Arc<crate::vk_window::device::VulkanDevice>,
        contract::RetentionSizes,
    ),
    #[cfg(feature = "opengl")]
    Gl(Box<egl::Device>),
}
struct Source {
    picture: Picture,
    backing: Backing,
}
enum Backing {
    #[cfg(all(feature = "wayland", feature = "vulkan"))]
    Vk(gpu::BackendTexture, u32, image::Allocation),
    #[cfg(feature = "opengl")]
    Gl(egl::Texture),
}
impl Source {
    fn return_ownership(&self, ctx: &mut gpu::DirectContext) -> bool {
        match &self.backing {
            #[cfg(all(feature = "wayland", feature = "vulkan"))]
            Backing::Vk(t, family, _allocation) => ctx.set_backend_texture_state(
                t,
                &gpu::vk::mutable_texture_states::new_vulkan(
                    gpu::vk::ImageLayout::GENERAL,
                    *family,
                ),
            ),
            #[cfg(feature = "opengl")]
            Backing::Gl(_texture) => !ctx.abandoned(),
        }
    }
}
#[cfg(all(feature = "wayland", feature = "vulkan"))]
fn transfer() -> Result<skia_safe::ColorFilter, String> {
    static TRANSFER: std::sync::OnceLock<Option<skia_safe::ColorFilter>> =
        std::sync::OnceLock::new();

    let f = TRANSFER.get_or_init(|| {
        let lut = std::array::from_fn(|i| super::layout::bt709_to_srgb(i as f32 / 255.));
        skia_safe::color_filters::table_argb(None, &lut, &lut, &lut)
    });
    f.clone()
        .ok_or("GPU video transfer filter unavailable".into())
}
fn retain(pic: &Picture, ctx: &mut gpu::DirectContext) -> Result<skia_safe::Surface, String> {
    let crop = pic.crop;
    let size = (crop.width() as i32, crop.height() as i32);
    let mut s = gpu::surfaces::render_target(
        ctx,
        gpu::Budgeted::No,
        &skia_safe::ImageInfo::new(
            size,
            ColorType::RGBA8888,
            AlphaType::Premul,
            ColorSpace::new_srgb(),
        ),
        None,
        gpu::SurfaceOrigin::TopLeft,
        None,
        false,
        None,
    )
    .ok_or("cannot reserve GPU video retention target")?;
    let mut paint = skia_safe::Paint::default();
    paint.set_blend_mode(skia_safe::BlendMode::Src);
    pic.draw(
        s.canvas(),
        crop,
        Rect::from_wh(crop.width(), crop.height()),
        paint,
    );
    ctx.flush_surface(&mut s)
        .map_err(|e| format!("GPU retention flush: {e:?}"))?;
    Ok(s)
}

fn probe_pixels(
    ctx: &mut gpu::DirectContext,
    pic: &Picture,
    len: usize,
) -> Result<Vec<u8>, String> {
    let mut target = retain(pic, ctx)?;
    let mut bytes = vec![0; len];
    let info = ImageInfo::new(
        (target.width(), target.height()),
        ColorType::RGBA8888,
        AlphaType::Premul,
        ColorSpace::new_srgb(),
    );
    if !target.read_pixels(&info, &mut bytes, info.min_row_bytes(), (0, 0)) {
        return Err("cannot capture video qualification pixels".into());
    }
    Ok(bytes)
}
// A retained last picture cannot keep a producer's only credit forever.
// Continuously replaced samples normally retire without a retention copy.
const MAX_HOLD: Duration = Duration::from_millis(80);
struct Job {
    pixels: Acquired,
    recipe: Recipe,
    holder: Holder,
    source: Grant,
    target: String,
    ticket: u64,
    reply: Sender<Result<bool, Refusal>>,
}
impl Skip for Job {
    fn skip(self) {
        let _ = self.reply.send(Ok(false));
    }
}
pub(in crate::session) struct Port {
    mail: Mailboxes<Job>,
    recipes: Vec<(u32, Recipe)>,
    wake: Option<Wake>,
}
impl Port {
    pub fn abgr8888_modifiers(&self) -> Vec<u64> {
        self.recipes
            .iter()
            .filter(|(format, _)| *format == AB24)
            .map(|(_, r)| match r {
                #[cfg(all(feature = "wayland", feature = "vulkan"))]
                Recipe::Vk(r) => r.modifier,
                #[cfg(feature = "opengl")]
                Recipe::Gl(r) => r.modifier,
            })
            .collect()
    }
    pub fn names(&self) -> Vec<String> {
        FORMATS
            .iter()
            .filter(|(f, _)| self.recipes.iter().any(|(v, _)| v == f))
            .map(|(_, n)| n.to_string())
            .collect()
    }
    pub fn retire(&self, name: &str) {
        self.mail.retire(name)
    }
    pub(in crate::session::video) fn import(
        &self,
        owner: &Owner,
        target: &str,
        ticket: u64,
        frame: OwnedFrame,
        fmt: Option<Format>,
        holder: Holder,
    ) -> Result<bool, Refusal> {
        let p = Input::validate(frame, fmt, true)?;
        let recipe = self
            .recipes
            .iter()
            .find(|(f, r)| *f == p.fourcc && r.accepts(&p))
            .map(|(_, r)| *r)
            .ok_or("DMA-BUF layout not qualified for direct GPU sampling")?;
        let source = fund(owner, p.source_size)?;
        let pixels = p.acquire()?;
        let (reply, rx) = bounded(1);
        {
            let mut r = owner.videos.registry.lock().unwrap();
            let Some(name) = r.claim_ready(target, ticket) else {
                return Ok(false);
            };
            self.mail.submit(
                name.clone(),
                Job {
                    pixels,
                    recipe,
                    holder,
                    source,
                    target: target.into(),
                    ticket,
                    reply,
                },
            )?;
        }
        if let Some(w) = &self.wake {
            w.notify()
        } else {
            owner.render.notify();
        }
        rx.recv().map_err(|_| "GPU video reader stopped")?
    }
}
fn fund(owner: &Owner, n: usize) -> Result<Grant, Refusal> {
    owner
        .admission
        .media_quota()
        .reserve_reader(n)
        .map_err(|e| if e == BUSY { Refusal::Busy } else { e.into() })
}
struct Borrow {
    image: Source,
    holder: Holder,
    _credit: Grant,
    deadline: Instant,
    single: bool,
}
struct Resident {
    // Keep the last host reference and the retention grant on the draw thread
    // until GPU use of the borrowed or durable picture has completed.
    cell: Arc<GpuFrame>,
    ended: bool,
    borrow: Option<std::mem::ManuallyDrop<Borrow>>,
}
pub(in crate::session) struct Reader {
    backend: Backend,
    port: Arc<Port>,
    frames: Vec<Resident>,

    retiring: Vec<(std::mem::ManuallyDrop<Borrow>, bool)>,
}
impl Reader {
    fn attach(
        owner: &Owner,
        backend: Backend,
        recipes: Vec<(u32, Recipe)>,
        wake: Option<Wake>,
    ) -> Option<Self> {
        if recipes.is_empty() {
            return None;
        }
        let port = Arc::new(Port {
            recipes,
            wake,
            mail: Default::default(),
        });
        owner.videos.direct.set(port.clone()).ok()?;
        Some(Self {
            backend,
            port,
            frames: vec![],
            retiring: vec![],
        })
    }
    fn import(
        &mut self,
        ctx: &mut gpu::DirectContext,
        owner: &Owner,
        job: Job,
    ) -> Result<bool, Refusal> {
        let Job {
            pixels,
            recipe,
            holder,
            source,
            target,
            ticket,
            reply: _,
        } = job;
        let size = (pixels.crop.width, pixels.crop.height);
        let (retention, image) = match (&mut self.backend, recipe) {
            #[cfg(all(feature = "wayland", feature = "vulkan"))]
            (Backend::Vk(dev, prices), Recipe::Vk(r)) => (
                fund(owner, prices.bytes(dev, size)?)?,
                image::bind(dev, ctx, &pixels, r)?,
            ),
            #[cfg(feature = "opengl")]
            (Backend::Gl(dev), Recipe::Gl(r)) => (
                fund(owner, egl::retention_bytes(size)?)?,
                dev.bind(ctx, &pixels, r)?,
            ),
            #[cfg(all(feature = "wayland", feature = "vulkan", feature = "opengl"))]
            _ => return Err("wrong video device".into()),
        };

        let cell = Arc::new(GpuFrame {
            draws: 0.into(),
            picture: Mutex::new(Some(image.picture.clone())),
            _grant: retention,
        });
        let mut r = owner.videos.registry.lock().unwrap();
        if owner.lifecycle.stop.load(Ordering::Acquire) {
            return Err("renderer is stopped".into());
        }
        if !r.accepts(&target, ticket) {
            return Ok(false);
        }
        self.frames.push(Resident {
            cell: cell.clone(),
            ended: false,
            borrow: Some(std::mem::ManuallyDrop::new(Borrow {
                image,
                holder,
                _credit: source,
                deadline: Instant::now() + MAX_HOLD,
                single: pixels.fourcc == AB24 && single_credit(&pixels),
            })),
        });
        r.replace(&target, ticket, Frame::External(cell));
        if !owner.videos.dirty.swap(true, Ordering::AcqRel) {
            owner.actor.notify()
        }
        Ok(true)
    }
    pub fn service(
        &mut self,
        ctx: &mut gpu::DirectContext,
        owner: &Owner,
    ) -> Result<Option<Instant>, String> {
        self.retire(ctx, owner, false)?;
        let worked = if let Some(job) = self.port.mail.pop() {
            let reply = job.reply.clone();
            let result = self.import(ctx, owner, job);
            let _ = reply.send(result);
            true
        } else {
            false
        };
        Ok(if worked {
            Some(Instant::now())
        } else {
            self.frames
                .iter()
                .filter_map(|r| Some(r.borrow.as_ref()?.deadline))
                .min()
        })
    }
    fn retire(
        &mut self,
        ctx: &mut gpu::DirectContext,
        owner: &Owner,
        stop: bool,
    ) -> Result<(), String> {
        let now = Instant::now();
        let mut failure =
            stop && !self.frames.is_empty() && ctx.flush_submit_and_sync_cpu().is_err();
        let mut ended = false;
        let (mut direct_draws, mut retained_draws) = (0, 0);
        for r in &mut self.frames {
            let c = &r.cell;
            let draws = c.draws.swap(0, Ordering::Relaxed);
            if r.borrow.is_some() {
                direct_draws += draws;
            } else {
                retained_draws += draws;
            }
            r.ended = stop || Arc::strong_count(c) == 1;
            ended |= r.ended;
            if let Some(b) = &r.borrow
                && (r.ended || b.deadline <= now || b.single && draws != 0)
            {
                let b = r.borrow.take().unwrap();
                let retained = if !r.ended {
                    match retain(&b.image.picture, ctx) {
                        Ok(mut s) => {
                            let im = s.image_snapshot();
                            let rect = Rect::from_wh(im.width() as f32, im.height() as f32);
                            *c.picture.lock().unwrap() = Some(Picture::image(im, rect, None));
                            true
                        }
                        Err(_) => {
                            failure = true;
                            false
                        }
                    }
                } else {
                    false
                };
                failure |= !b.image.return_ownership(ctx);
                self.retiring.push((b, retained));
            }
        }
        if direct_draws != 0 || retained_draws != 0 {
            owner.stats.gpu_video_draws(direct_draws, retained_draws);
        }
        if ended || !self.retiring.is_empty() {
            failure |= !ctx.submit(gpu::SyncCpu::Yes) || ctx.abandoned();
        }
        if failure {
            self.retiring.clear(); // ManuallyDrop keeps the allocations, credits and guards quarantined.
            std::mem::forget(std::mem::take(&mut self.frames));
            owner.lifecycle.quarantine("unproven GPU video retirement");
            Err("GPU video retirement failed".into())
        } else {
            if ended {
                self.frames.retain(|r| {
                    if r.ended {
                        r.cell.picture.lock().unwrap().take();
                    }
                    !r.ended
                });
            }
            for (b, retained) in self.retiring.drain(..) {
                let b = std::mem::ManuallyDrop::into_inner(b);
                owner.stats.gpu_retired(b.holder.release(), retained);
            }
            Ok(())
        }
    }
    pub fn stop(&mut self, ctx: &mut gpu::DirectContext, owner: &Owner) {
        self.port.mail.close();
        let _ = self.retire(ctx, owner, true);
    }
}
impl Drop for Reader {
    fn drop(&mut self) {
        self.port.mail.close(); // ManuallyDrop preserves in-flight sources if teardown unwinds.
    }
}

fn single_credit(_p: &Input) -> bool {
    #[cfg(any(feature = "wayland", feature = "drm"))]
    {
        crate::session::prime_output::credit_hint::single(&_p.fd)
    }
    #[cfg(not(any(feature = "wayland", feature = "drm")))]
    false
}
