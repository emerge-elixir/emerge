//! The device reads one immutable set of samples per draw. Only replayed,
//! installed commands open targets; private departures read their old occurrence.
use crate::tree::Attachment;
use skia_safe::Image;
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};

#[derive(Clone)]
pub(crate) enum Frame {
    Bitmap(Image),
    #[cfg(all(
        target_os = "linux",
        any(
            all(feature = "wayland", feature = "vulkan"),
            all(feature = "opengl", any(feature = "wayland", feature = "drm"))
        )
    ))]
    External(Arc<GpuFrame>),
}
#[cfg(all(
    target_os = "linux",
    any(
        all(feature = "wayland", feature = "vulkan"),
        all(feature = "opengl", any(feature = "wayland", feature = "drm"))
    )
))]
pub(crate) struct GpuFrame {
    pub picture: Mutex<Option<Picture>>,
    pub draws: std::sync::atomic::AtomicU64,
    pub _grant: crate::tree::storage::Grant,
}
#[derive(Clone)]
pub(crate) struct Picture {
    pub crop: skia_safe::Rect,
    source: Source,
}
#[derive(Clone)]
enum Source {
    Rgba(Image, Option<skia_safe::ColorFilter>),
    #[cfg(all(
        target_os = "linux",
        feature = "opengl",
        any(feature = "wayland", feature = "drm")
    ))]
    Planes(skia_safe::Shader),
}
impl Picture {
    pub fn image(i: Image, crop: skia_safe::Rect, filter: Option<skia_safe::ColorFilter>) -> Self {
        Self {
            crop,
            source: Source::Rgba(i, filter),
        }
    }
    #[cfg(all(
        target_os = "linux",
        feature = "opengl",
        any(feature = "wayland", feature = "drm")
    ))]
    pub fn planes(shader: skia_safe::Shader, crop: skia_safe::Rect) -> Self {
        Self {
            crop,
            source: Source::Planes(shader),
        }
    }
    pub fn draw(
        &self,
        canvas: &skia_safe::Canvas,
        src: skia_safe::Rect,
        dst: skia_safe::Rect,
        mut paint: skia_safe::Paint,
    ) {
        match &self.source {
            Source::Rgba(im, filter) => {
                paint.set_color_filter(filter.clone());
                canvas.draw_image_rect_with_sampling_options(
                    im,
                    Some((&src, skia_safe::canvas::SrcRectConstraint::Strict)),
                    dst,
                    skia_safe::SamplingOptions::from(skia_safe::FilterMode::Linear),
                    &paint,
                );
            }
            #[cfg(all(
                target_os = "linux",
                feature = "opengl",
                any(feature = "wayland", feature = "drm")
            ))]
            Source::Planes(shader) => {
                if let Some(m) = skia_safe::Matrix::rect_2_rect(src, dst, None) {
                    paint.set_shader(shader.with_local_matrix(&m));
                    canvas.draw_rect(dst, &paint);
                }
            }
        }
    }
}
impl From<Image> for Frame {
    fn from(im: Image) -> Self {
        Self::Bitmap(im)
    }
}
impl Frame {
    fn view(&self) -> Option<Picture> {
        match self {
            Self::Bitmap(i) => Some(Picture::image(
                i.clone(),
                skia_safe::Rect::from_wh(i.width() as f32, i.height() as f32),
                None,
            )),
            #[cfg(all(
                target_os = "linux",
                any(
                    all(feature = "wayland", feature = "vulkan"),
                    all(feature = "opengl", any(feature = "wayland", feature = "drm"))
                )
            ))]
            Self::External(f) => {
                f.draws.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                f.picture.lock().unwrap().clone()
            }
        }
    }
}
#[derive(Default)]
struct Seen {
    live: HashSet<Arc<str>>,
    pictures: HashMap<Attachment, Frame>,
}
pub(crate) enum Pose {
    Drawing(Draw),
    Installed(Arc<HashMap<Attachment, Frame>>),
}
pub(crate) struct Draw {
    current: HashMap<Arc<str>, Frame>,
    previous: Arc<HashMap<Attachment, Frame>>,
    seen: Mutex<Seen>,
}
impl Pose {
    pub fn sample(&self, name: &Arc<str>, key: Attachment, private: bool) -> Option<Picture> {
        let draw = match self {
            Self::Drawing(draw) => draw,
            Self::Installed(images) => return images.get(&key)?.view(),
        };
        let mut seen = draw.seen.lock().unwrap_or_else(|e| e.into_inner());
        let im = if private {
            draw.previous.get(&key)
        } else {
            seen.live.insert(name.clone());
            draw.current.get(name)
        }?;
        seen.pictures.insert(key, im.clone());
        im.view()
    }
}
#[derive(Default)]
struct Slot {
    request: u64,
    // Ready-to-read watermark, not a publication receipt. Keep it across
    // dequeue so a late acquire cannot queue behind a newer in-flight read.
    ready: std::cell::Cell<u64>,
    image: Option<Frame>,
}
#[derive(Default)]
pub(crate) struct Registry {
    active: HashMap<Arc<str>, Slot>,
    installed: Arc<HashMap<Attachment, Frame>>,
    sequence: u64,
}
impl Registry {
    #[cfg(test)]
    pub(crate) fn pose_for(&self, names: &[&str]) -> Arc<Pose> {
        let pending = self.snapshot();
        let Pose::Drawing(pose) = &*pending else {
            unreachable!()
        };
        pose.seen
            .lock()
            .unwrap()
            .live
            .extend(names.iter().map(|n| Arc::from(*n)));
        pending
    }
    #[cfg(test)]
    pub(crate) fn activate(&mut self, names: &[&str]) {
        let pose = self.pose_for(names);
        self.install(Some(&pose), |_| {});
    }
    #[cfg(all(
        target_os = "linux",
        any(feature = "opengl", feature = "vulkan"),
        any(feature = "wayland", feature = "drm")
    ))]
    pub fn claim_ready(&mut self, name: &str, ticket: u64) -> Option<&Arc<str>> {
        let (key, s) = self.active.get_key_value(name)?;
        if ticket <= s.ready.get() {
            return None;
        }
        s.ready.set(ticket);
        Some(key)
    }
    pub fn ticket(&mut self, name: &str) -> Option<u64> {
        self.active.get(name)?;
        self.sequence += 1;
        Some(self.sequence)
    }
    #[cfg(all(
        target_os = "linux",
        any(
            all(feature = "wayland", feature = "vulkan"),
            all(feature = "opengl", any(feature = "wayland", feature = "drm"))
        )
    ))]
    pub fn accepts(&self, name: &str, ticket: u64) -> bool {
        self.active
            .get(name)
            .is_some_and(|s| s.request < ticket && s.ready.get() == ticket)
    }
    pub fn replace(&mut self, name: &str, ticket: u64, image: impl Into<Frame>) -> bool {
        if let Some(s) = self.active.get_mut(name)
            && s.request < ticket
        {
            s.request = ticket;
            s.ready.set(s.ready.get().max(ticket));
            s.image = Some(image.into());
            true
        } else {
            false
        }
    }
    pub fn snapshot(&self) -> Arc<Pose> {
        Arc::new(Pose::Drawing(Draw {
            current: self
                .active
                .iter()
                .filter_map(|(n, s)| Some((n.clone(), s.image.clone()?)))
                .collect(),
            previous: self.installed.clone(),
            seen: Default::default(),
        }))
    }
    pub fn pinned(&self) -> Arc<Pose> {
        Arc::new(Pose::Installed(self.installed.clone()))
    }
    pub fn install(&mut self, pose: Option<&Pose>, mut retire: impl FnMut(&str)) {
        if let Some(Pose::Drawing(pose)) = pose {
            let seen = std::mem::take(&mut *pose.seen.lock().unwrap_or_else(|e| e.into_inner()));
            self.active.retain(|n, _| {
                let live = seen.live.contains(n);
                if !live {
                    retire(n)
                }
                live
            });
            for name in seen.live {
                self.active.entry(name).or_insert_with(|| Slot {
                    request: self.sequence,
                    ready: self.sequence.into(),
                    image: None,
                });
            }
            if self.active.capacity() > 4 * self.active.len() {
                self.active.shrink_to_fit();
            }
            self.installed = Arc::new(seen.pictures);
        } else if !self.active.is_empty() || !self.installed.is_empty() {
            self.active.keys().for_each(|n| retire(n));
            self.active = HashMap::new();
            self.installed = Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_conversions_cannot_replace_a_newer_sample_or_bind_after_remount() {
        let mut r = Registry::default();
        let im = skia_safe::surfaces::raster_n32_premul((1, 1))
            .unwrap()
            .image_snapshot();
        r.activate(&["camera"]);
        let slow = r.ticket("camera").unwrap();
        let fast = r.ticket("camera").unwrap();
        assert!(r.replace("camera", fast, im.clone()));
        assert!(!r.replace("camera", slow, im.clone()));
        let late = r.ticket("camera").unwrap();
        r.install(None, |_| {});
        assert_eq!(r.ticket("camera"), None);
        r.activate(&["camera"]);
        assert!(r.active["camera"].image.is_none());
        assert!(!r.replace("camera", late, im));
    }
}
