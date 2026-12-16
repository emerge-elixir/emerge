//! Keep the sealed scene and the painter private to the renderer.
use super::{Scene, Tree};

pub struct Frame(pub(crate) Scene);

impl Frame {
    pub fn sequence<const N: usize>(updates: [&[u8]; N]) -> [Self; N] {
        let mut tree = Tree::for_session(0);
        tree.output.probe.ordinal = Some(1);
        updates.map(|bytes| {
            tree.patch(bytes).unwrap();
            tree.refresh(1200., 960., 1.).unwrap();
            Self(tree.seal().expect("reserved reader"))
        })
    }

    pub fn same_drawing(&self, other: &Self) -> bool {
        self.0.same_drawing(&other.0)
    }

    pub fn pixels(&self) -> Vec<u8> {
        self.0.rasterize().unwrap()
    }
}

/// Forced panel experiment, including the same fresh target as Frame::pixels.
#[derive(Default)]
pub struct CachedReplay(pub(crate) super::paint::layer_probe::LayerCache);

impl CachedReplay {
    pub fn pixels(&mut self, frame: &Frame) -> Vec<u8> {
        self.0.raster(&frame.0).unwrap()
    }

    pub fn hits(&self) -> u64 {
        self.0.stats.hits
    }
}

/// Time CPU outline construction and command dispatch without GPU execution.
#[cfg(all(target_os = "linux", any(feature = "vulkan", feature = "opengl")))]
pub fn geometry_replay() -> impl FnMut(&Frame) {
    let mut painter = super::GeometryPainter::default();
    let mut target = skia_safe::surfaces::null((1200, 960)).unwrap();
    move |frame| painter.record(target.canvas(), &frame.0).unwrap()
}
