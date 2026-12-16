//! Diagnostic PRIME snapshot credits. One account per active owner, shared
//! across all devices (even different APIs on the same GPU). No driver calls
//! under the shared lock, no wait for room and no reference to a leased frame.
use super::{Producer, export::Export};
use crate::tree::{GeometryPainter, PortCache, PortCapture, Scene};
use skia_safe::{IRect, Surface};
use std::{
    cell::RefCell,
    sync::{LazyLock, Mutex},
};

#[cfg(any(test, feature = "opengl"))]
use std::os::fd::{AsRawFd, OwnedFd};
#[cfg(feature = "vulkan")]
mod pressure;
#[cfg(test)]
mod tests;

const MIB: usize = 1 << 20;
const SHARED: usize = 16 * MIB;
const OWNERS: usize = 16;
const GRANULE: usize = 64 << 10;
const RETRY: u8 = 8;

// A GL producer can finish before its last draw. Retain the charge until
// the existing sync file signals, independently of the consumer's lifetime.
// A failed duplication or submission never counts as proof of completion.
#[derive(Default)]
enum Completion {
    #[default]
    Done,
    #[cfg(any(test, feature = "opengl"))]
    Pending(OwnedFd),
    Unknown,
}
impl Completion {
    fn ready(&self) -> bool {
        match self {
            Self::Done => true,
            Self::Unknown => false,
            #[cfg(any(test, feature = "opengl"))]
            Self::Pending(fd) => {
                let mut p = libc::pollfd {
                    fd: fd.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                };
                // SAFETY: one live pollfd and a borrowed descriptor, no wait.
                unsafe { libc::poll(&mut p, 1, 0) == 1 && p.revents == libc::POLLIN }
            }
        }
    }
}
#[derive(Default)]
struct Slot {
    bytes: usize,
    // None while owned. Only the owner adjusts a live reservation.
    released: Option<Completion>,
}
#[derive(Default)]
struct Pool([Slot; OWNERS]);
static POOL: LazyLock<Mutex<Pool>> = LazyLock::new(Mutex::default);
impl Pool {
    fn claim(&mut self, current: Option<usize>, extra: usize) -> Option<usize> {
        for slot in &mut self.0 {
            if slot.released.as_ref().is_some_and(Completion::ready) {
                *slot = Slot::default();
            }
        }
        let used = self.0.iter().map(|s| s.bytes).sum::<usize>();
        if extra == 0 || extra > SHARED - used {
            return None;
        }
        let i = current.or_else(|| self.0.iter().position(|s| s.bytes == 0))?;
        self.0[i].bytes += extra;
        Some(i)
    }
}

#[derive(Default, Debug)]
struct Stats {
    peak_charged: usize,
    peak_texture: usize,
    denied: usize,
    failed: usize,
    trims: usize,
}
#[derive(Default)]
struct Account {
    limit: usize,
    texture_target: bool,
    slot: Option<usize>,
    charged: usize,
    resident: usize,
    last: Completion,
    retiring: Completion,
    backoff: u8,
    // Defer only stores after a denied renewal. Unlike pressure or a
    // failed transfer, this doesn't invalidate the current snapshot.
    defer_store: u8,
    stats: Stats,
}
impl Drop for Account {
    fn drop(&mut self) {
        if let Some(i) = self.slot
            && let Ok(mut pool) = POOL.lock()
        {
            // The latest submission on this context also covers earlier uses.
            pool.0[i].released = Some(std::mem::take(&mut self.last));
        }
    }
}
impl Account {
    fn fits_replacement(&self) -> bool {
        self.resident != 0 && self.resident <= self.limit / 2
    }
    fn collect(&mut self) {
        if self.resident < self.charged
            && self.retiring.ready()
            && let Some(i) = self.slot
            && let Ok(mut pool) = POOL.lock()
        {
            self.retiring = Completion::Done;
            self.charged = self.resident;
            pool.0[i].bytes = self.resident;
            if self.resident == 0 {
                self.slot = None;
            }
        }
    }
    fn reserve(&mut self, bytes: usize) -> bool {
        // One retiring generation at most. Do not spend its bytes twice,
        // even if the previous texture handle has already been dropped.
        if self.charged != self.resident || bytes > self.limit.saturating_sub(self.charged) {
            return false;
        }
        let Some(slot) = POOL.lock().ok().and_then(|mut p| p.claim(self.slot, bytes)) else {
            return false;
        };
        self.slot = Some(slot);
        self.last = Completion::Unknown;
        self.charged += bytes;
        self.stats.peak_charged = self.stats.peak_charged.max(self.charged);
        true
    }
    // Both surfaces are textures on the same Ganesh context. Surface::draw
    // orders the old band's read, this overwrite and the later chrome. No
    // snapshot of either surface survives to force a copy on write. The
    // private target stays charged through its final submission as usual.
    fn refresh(surface: &mut Surface, rect: IRect, mut dst: Surface) -> PortCapture {
        let mut copy = skia_safe::Paint::default();
        copy.set_blend_mode(skia_safe::BlendMode::Src);
        surface.draw(
            dst.canvas(),
            (-(rect.left as f32), -(rect.top as f32)),
            skia_safe::SamplingOptions::default(),
            Some(&copy),
        );
        PortCapture::Private(dst)
    }
    fn capture(
        &mut self,
        surface: &mut Surface,
        rect: IRect,
        renewal: bool,
        buffer: Option<Surface>,
    ) -> PortCapture {
        // Strict, exact-fit, non-mipmapped RGBA8 copy. Credits include
        // rounding, not a claim about physical device allocation size.
        let bytes = (rect.width() as usize * rect.height() as usize * 4).next_multiple_of(GRANULE);
        if let Some(dst) = buffer {
            if dst.image_info().dimensions() != rect.size() || self.resident != bytes {
                return PortCapture::Discard;
            }
            return Self::refresh(surface, rect, dst);
        }
        if self.defer_store != 0 {
            // If two generations can *never* fit and we're still moving
            // away, retire after this hit. The next frame can capture its
            // direct result only if completion has actually freed the slot.
            let single = bytes > self.limit.saturating_sub(self.resident);
            return if !renewal || (single && self.defer_store == 1) {
                PortCapture::Discard
            } else {
                PortCapture::Keep
            };
        }
        if !self.reserve(bytes) {
            self.stats.denied += 1;
            if renewal {
                self.defer_store = RETRY;
                return PortCapture::Keep;
            }
            self.backoff = RETRY;
            return PortCapture::Discard;
        }
        // When a second generation cannot fit, use one private renderable
        // texture instead. Validate it once and drop the view before drawing.
        let mut private = None;
        let image = if self.texture_target && bytes > self.limit / 2 && self.resident == 0 {
            private = surface.new_surface_with_dimensions(rect.size());
            private.as_mut().and_then(Surface::make_temporary_image)
        } else {
            surface.image_snapshot_with_bounds(rect)
        }
        .filter(|image| {
            image.is_texture_backed()
                && image.dimensions() == rect.size()
                && (1..=bytes).contains(&image.texture_size())
        });
        if let Some(image) = image {
            self.stats.peak_texture = self.stats.peak_texture.max(image.texture_size());
            self.resident = bytes;
            if let Some(dst) = private {
                drop(image);
                Self::refresh(surface, rect, dst)
            } else {
                PortCapture::Replace(image)
            }
        } else {
            self.stats.failed += 1;
            self.backoff = 120;
            PortCapture::Discard
        }
    }
    fn finish(&mut self, resident: bool, completion: impl Fn() -> Completion) {
        if self.charged == 0 {
            return;
        }
        let evicted = !resident && self.resident > 0;
        if evicted {
            self.resident = 0;
        }
        self.last = completion();
        // Don't move the retirement fence forward on every subsequent hit.
        if self.charged > self.resident
            && (evicted || matches!(self.retiring, Completion::Done | Completion::Unknown))
        {
            self.retiring = completion();
            self.collect();
        }
    }
}

#[derive(Default)]
pub(super) struct Port {
    // Release the image before relinquishing its credits or the context.
    pub cache: PortCache,
    account: Account,
    paired: Option<(bool, usize)>,
    batch_only: bool,
    #[cfg(feature = "vulkan")]
    pressure: Option<pressure::Monitor>,
}
impl Port {
    pub fn new(device: &Producer, size: (u32, u32), limit: usize) -> Self {
        let viewport = (size.0 as usize)
            .saturating_mul(size.1 as usize)
            .saturating_mul(4);
        let mut port = Self::default();
        port.account.limit = limit.min(4 * MIB).min(viewport.saturating_mul(2));
        #[cfg(feature = "vulkan")]
        {
            port.pressure = match device {
                Producer::Vk(vk) => pressure::Monitor::new(&vk.dev, device.bytes()),
                #[cfg(feature = "opengl")]
                Producer::Gl(_) => None,
            };
        }
        // GL wraps the exported EGLImage as a texture. A Vulkan export can
        // be render-target-only: sampling it might copy the entire target.
        #[cfg(feature = "opengl")]
        {
            port.account.texture_target = matches!(device, Producer::Gl(_));
        }
        port
    }
    // A selector-only control for disjoint jumps. Exclude mount, then
    // alternate blocks of 16 frames in ABBA or BAAB order on one context.
    pub fn select_arm(&mut self, arm: Option<&str>) {
        self.batch_only = arm == Some("batch");
        self.paired = match arm {
            Some("abba") => Some((true, 0)),
            Some("baab") => Some((false, 0)),
            _ => None,
        };
    }
    // A one-image owner needs time for final-use retirement. Shortening
    // its next frame can turn a cold denial into eight bypassed draws.
    #[cfg(feature = "opengl")]
    pub fn can_prepare(&self) -> bool {
        self.account.fits_replacement() && self.cache.scroll_resident()
    }
    pub fn report(&self) {
        eprintln!("PRIME port {:?}", self.cache.stats());
        eprintln!("PRIME credits {:?}", self.account.stats);
        #[cfg(feature = "vulkan")]
        if let Some(m) = &self.pressure {
            eprintln!("PRIME pressure {m:?}");
        }
    }
    pub fn draw(
        &mut self,
        device: &mut Producer,
        single: bool,
        painter: &mut GeometryPainter,
        scene: &Scene,
    ) -> Result<Export, String> {
        if self.batch_only {
            return device.draw(single, |s| {
                painter.record_port(s.canvas(), scene, &mut self.cache, false, None)
            });
        }
        if let Some((first, index)) = &mut self.paired {
            let i = *index;
            *index = index.wrapping_add(1);
            if i == 0 || matches!((i - 1) / 16 % 4, 0 | 3) != *first {
                return device.draw(single, |s| painter.record(s.canvas(), scene));
            }
        }
        let a = &mut self.account;
        a.collect();
        #[cfg(feature = "vulkan")]
        let pressured = match device {
            Producer::Vk(vk) => self.pressure.as_mut().is_some_and(|p| p.blocked(&vk.dev)),
            #[cfg(feature = "opengl")]
            Producer::Gl(_) => false,
        };
        #[cfg(not(feature = "vulkan"))]
        let pressured = false;
        let deferred = a.defer_store > 0;
        let bypass = pressured || a.backoff > 0 || a.limit == 0;
        a.backoff = a.backoff.saturating_sub(1);
        if bypass {
            a.stats.trims += usize::from(self.cache.resident());
            self.cache.trim();
        }
        // If recording unwinds, don't release a charge on an older proof.
        a.last = Completion::Unknown;
        let result = device.draw(single, |s| {
            if bypass {
                return painter.record(s.canvas(), scene);
            }
            // A new generation needs headroom; refreshing a private surface
            // uses its original charge. Neither bypasses final retirement.
            let can_replace = a.fits_replacement();
            let target = RefCell::new((s.clone(), &mut *a));
            painter.record_port(
                s.canvas(),
                scene,
                &mut self.cache,
                can_replace,
                Some(&|rect, renewal, buffer| {
                    let mut target = target.borrow_mut();
                    let (surface, account) = &mut *target;
                    account.capture(surface, rect, renewal, buffer)
                }),
            )
        });
        if deferred {
            a.defer_store -= 1;
        }
        a.finish(self.cache.resident(), || match &result {
            Err(_) => Completion::Unknown,
            Ok(_export) => match device {
                #[cfg(feature = "vulkan")]
                Producer::Vk(_) => Completion::Done, // already waited in Device::draw
                #[cfg(feature = "opengl")]
                Producer::Gl(_) => match _export.fence() {
                    None => Completion::Done, // implicit GL used Finish
                    Some(fd) => fd
                        .try_clone()
                        .map_or(Completion::Unknown, Completion::Pending),
                },
            },
        });
        result
    }
}
