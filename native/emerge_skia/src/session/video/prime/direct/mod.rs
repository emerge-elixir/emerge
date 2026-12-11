//! Wayland Vulkan draws imported images on its existing Ganesh drawing queue.
//! NIF threads wait for producer readiness, never operate the graphics context.
mod contract;
mod image;
use super::{
    layout::{Acquired, Input, NV12},
    mailboxes::{Mailboxes, Skip},
    packed, va,
};
use crate::{
    session::{
        Owner,
        video::{Refusal, borrowed::Holder},
    },
    tree::storage::{BUSY, Grant},
    video_frames::{Frame, GpuFrame},
    vk_window::device::VulkanDevice,
};
use contract::Recipe;
use crossbeam_channel::{Sender, bounded};
use image::Source;
use skia_safe::{AlphaType, ColorType, ImageInfo, Rect, gpu};
use std::{
    sync::{Arc, Mutex, atomic::Ordering},
    time::{Duration, Instant},
};
use video_interop::{Format, OwnedFrame};
const AB24: u32 = u32::from_le_bytes(*b"AB24");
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
    packed: Option<Recipe>,
    nv12: Option<Recipe>,
}
impl Port {
    pub fn names(&self) -> Vec<String> {
        self.nv12
            .map(|_| "NV12".into())
            .into_iter()
            .chain(self.packed.map(|_| "ABGR8888".into()))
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
        let recipe = match p.fourcc {
            AB24 => self.packed,
            NV12 => self.nv12,
            _ => None,
        }
        .filter(|r| r.accepts(&p))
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
        owner.render.notify();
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
    dev: Arc<VulkanDevice>,
    port: Arc<Port>,
    frames: Vec<Resident>,
    prices: contract::RetentionSizes,
    retiring: Vec<(std::mem::ManuallyDrop<Borrow>, bool)>,
}
fn probe(
    dev: &Arc<VulkanDevice>,
    ctx: &mut gpu::DirectContext,
    p: Acquired,
) -> Result<(Recipe, Vec<u8>), String> {
    let recipe = Recipe::query(dev, &p)?;
    let s = Source::bind(dev, ctx, &p, recipe)?;
    let result = (|| {
        let mut target = s.retain(ctx)?;
        let mut bytes = vec![0; p.len];
        let info = ImageInfo::new(
            (p.crop.width as i32, p.crop.height as i32),
            ColorType::RGBA8888,
            AlphaType::Premul,
            skia_safe::ColorSpace::new_srgb(),
        );
        if !target.read_pixels(&info, &mut bytes, p.crop.width as usize * 4, (0, 0)) {
            return Err("GPU probe could not capture drawn pixels".into());
        }
        Ok(bytes)
    })();
    if !s.return_ownership(ctx) || !ctx.submit(gpu::SyncCpu::Yes) || ctx.abandoned() {
        std::mem::forget(s);
        dev.mark_device_lost();
        return Err("GPU probe completion unproven".into());
    }
    result.map(|pixels| (recipe, pixels))
}
impl Reader {
    pub fn new(
        dev: Arc<VulkanDevice>,
        ctx: &mut gpu::DirectContext,
        owner: &Owner,
    ) -> Option<Self> {
        if !dev
            .enabled_extensions()
            .iter()
            .any(|e| e == "VK_EXT_external_memory_dma_buf")
        {
            return None;
        }
        let node = dev.identity().render_node?;
        let qualify = |p: Acquired, slot: &mut Option<Recipe>, ctx: &mut gpu::DirectContext| {
            let (recipe, pixels) = probe(&dev, ctx, p)?;
            *slot = Some(recipe);
            Ok(pixels)
        };
        let mut packed = None;
        if packed::probe(node, |p| qualify(p, &mut packed, ctx)).is_err() {
            packed = None;
        }
        let mut nv12 = None;
        if dev.is_device_lost()
            || !dev.ycbcr_enabled
            || va::qualify(node, |p| qualify(p, &mut nv12, ctx)).is_err()
        {
            nv12 = None;
        }
        if dev.is_device_lost() {
            owner
                .lifecycle
                .quarantine("unproven direct video qualification");
            return None;
        }
        if packed.is_none() && nv12.is_none() {
            return None;
        }
        let port = Arc::new(Port {
            mail: Default::default(),
            packed,
            nv12,
        });
        owner.videos.direct.set(port.clone()).ok()?;
        Some(Self {
            dev,
            port,
            frames: Vec::new(),
            prices: Default::default(),
            retiring: Vec::new(),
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
        let retention = fund(
            owner,
            self.prices
                .bytes(&self.dev, (pixels.crop.width, pixels.crop.height))?,
        )?;
        let image = Source::bind(&self.dev, ctx, &pixels, recipe)?;
        let cell = Arc::new(GpuFrame {
            draws: 0.into(),
            picture: Mutex::new(Some((
                image.image.clone(),
                image.crop,
                image.filter.clone(),
            ))),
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
                single: pixels.fourcc == AB24
                    && crate::session::prime_output::credit_hint::single(&pixels.fd),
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
                    match b.image.retain(ctx) {
                        Ok(mut s) => {
                            let im = s.image_snapshot();
                            let rect = Rect::from_wh(im.width() as f32, im.height() as f32);
                            *c.picture.lock().unwrap() = Some((im, rect, None));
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

#[cfg(test)]
#[test]
#[ignore = "requires explicit VA and Vulkan render node; no modeset"]
fn render_node_direct_video_pixels() {
    use crate::vk_window::{
        device::ExactDeviceRequirements, ganesh::GaneshContext, instance::VulkanInstance,
        selection_node::open_selection_node,
    };
    let (_, _, node) =
        open_selection_node(Some(&std::env::var("EMERGE_DRM_TEST_RENDER_NODE").unwrap())).unwrap();
    let dev = VulkanDevice::new_for_drm_node(
        VulkanInstance::new(&[]).unwrap(),
        ExactDeviceRequirements {
            required_extensions: &[
                ash::khr::external_memory_fd::NAME,
                ash::ext::external_memory_dma_buf::NAME,
                ash::ext::image_drm_format_modifier::NAME,
                ash::ext::queue_family_foreign::NAME,
                ash::khr::sampler_ycbcr_conversion::NAME,
            ],
            require_timestamps: false,
            selection_node: node,
        },
    )
    .unwrap();
    let mut ganesh = GaneshContext::new(&dev).unwrap();
    let ctx = ganesh.direct_context_mut().unwrap();
    packed::probe(node.node, |p| probe(&dev, ctx, p).map(|(_, pixels)| pixels)).unwrap();
    va::qualify(node.node, |p| probe(&dev, ctx, p).map(|(_, pixels)| pixels)).unwrap();
}
