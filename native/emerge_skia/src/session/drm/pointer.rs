use crate::cursor::CursorState;
use skia_safe::{AlphaType, Canvas, ColorType, ImageInfo, Picture, surfaces};
pub(super) struct Pointer {
    art: Picture,
    state: CursorState,
}
impl Pointer {
    pub fn new(state: CursorState) -> Result<Self, String> {
        Ok(Self {
            art: crate::raster_assets::default_cursor().ok_or("invalid bundled cursor")?,
            state,
        })
    }
    pub fn update(&mut self, s: CursorState) -> bool {
        std::mem::replace(&mut self.state, s) != s
    }
    pub fn paint(&self, c: &Canvas) {
        if self.state.visible {
            c.save();
            c.translate((self.state.pos.0 - 1., self.state.pos.1 - 1.));
            c.draw_picture(&self.art, None, None);
            c.restore();
        }
    }
    pub fn rgba(&self, buf: &mut [u8], (w, h): (u32, u32)) -> Result<(), String> {
        if self.state.visible {
            let info = ImageInfo::new(
                (w as i32, h as i32),
                ColorType::RGBA8888,
                AlphaType::Premul,
                None,
            );
            let mut s = surfaces::wrap_pixels(&info, buf, w as usize * 4, None)
                .ok_or("invalid cursor destination")?;
            self.paint(s.canvas());
        }
        Ok(())
    }
}
