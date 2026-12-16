//! Keep the sealed scene and the painter private to the renderer.
use super::{Scene, Tree};

pub struct Frame(Scene);

impl Frame {
    pub fn pair(full: &[u8], patch: &[u8]) -> [Self; 2] {
        let mut tree = Tree::for_session(0);
        tree.output.probe.ordinal = Some(1);
        [full, patch].map(|bytes| {
            tree.patch(bytes).unwrap();
            tree.refresh(1200., 960., 1.).unwrap();
            Self(tree.seal().expect("two reserved readers"))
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
pub fn cached_replay() -> impl FnMut(&Frame) -> Vec<u8> {
    let mut cache = super::paint::layer_probe::LayerCache::default();
    move |frame| cache.raster(&frame.0).unwrap()
}

/// Time CPU outline construction and command dispatch without GPU execution.
#[cfg(all(target_os = "linux", any(feature = "vulkan", feature = "opengl")))]
pub fn geometry_replay() -> impl FnMut(&Frame) {
    let mut painter = super::GeometryPainter::default();
    let mut target = skia_safe::surfaces::null((1200, 960)).unwrap();
    move |frame| painter.record(target.canvas(), &frame.0).unwrap()
}
