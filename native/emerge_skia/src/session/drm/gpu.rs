//! Keep one device-local color target. Copy it GPU-to-GPU to the scanout
//! surface. The output owner serves capture pins between commits, so a GPU
//! readback happens only on request, never just to acknowledge a frame.
use super::Pointer;
use crate::tree::GeometryPainter;
use crate::tree::Scene;
use skia_safe::{
    AlphaType, BlendMode, Color, ColorType, ImageInfo, Paint, SamplingOptions, Surface, gpu,
};
use std::sync::Arc;
pub(super) struct CanvasTarget {
    surface: Surface,
    painter: GeometryPainter,
    #[cfg(test)]
    pub(super) reads: usize,
}
impl CanvasTarget {
    pub fn new(ctx: &mut gpu::DirectContext, (w, h): (u32, u32)) -> Result<Self, String> {
        let info = ImageInfo::new(
            (w as i32, h as i32),
            ColorType::RGBA8888,
            AlphaType::Premul,
            None,
        );
        let surface = gpu::surfaces::render_target(
            ctx,
            gpu::Budgeted::Yes,
            &info,
            None,
            gpu::SurfaceOrigin::TopLeft,
            None,
            false,
            false,
        )
        .ok_or("cannot allocate DRM GPU color target")?;
        Ok(Self {
            surface,
            painter: Default::default(),
            #[cfg(test)]
            reads: 0,
        })
    }
    pub fn draw(&mut self, scene: &Scene, p: &Pointer, dst: &mut Surface) -> Result<(), String> {
        self.surface.canvas().clear(Color::TRANSPARENT);
        self.painter.record(self.surface.canvas(), scene)?;
        p.paint(self.surface.canvas());
        let mut paint = Paint::default();
        paint.set_blend_mode(BlendMode::Src);
        self.surface.draw(
            dst.canvas(),
            (0, 0),
            SamplingOptions::default(),
            Some(&paint),
        );
        Ok(())
    }
    pub fn read(&mut self) -> Result<Arc<Vec<u8>>, String> {
        let s = &mut self.surface;
        let info = ImageInfo::new(
            (s.width(), s.height()),
            ColorType::RGBA8888,
            AlphaType::Premul,
            None,
        );
        let stride = s.width() as usize * 4;
        let mut data = vec![0; stride * s.height() as usize];
        #[cfg(test)]
        {
            self.reads += 1;
        }
        if !s.read_pixels(&info, &mut data, stride, (0, 0)) {
            return Err("DRM GPU capture failed".into());
        }
        Ok(Arc::new(data))
    }
}

#[cfg(test)]
impl CanvasTarget {
    pub(super) fn check_text_phase(&mut self) {
        crate::tree::check_text_phase(
            |scene| {
                self.surface.canvas().clear(Color::TRANSPARENT);
                self.painter.record(self.surface.canvas(), scene).unwrap();
                Arc::into_inner(self.read().unwrap()).unwrap()
            },
            true,
        );
    }
}
