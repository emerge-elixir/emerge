use super::*;

fn buffer(n: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(n)
        .map_err(|_| "cannot allocate grayscale buffer")?;
    bytes.resize(n, 0);
    Ok(bytes)
}
impl Scene {
    fn gray_size(&self) -> Result<(usize, usize), String> {
        let w = self.viewport.width.ceil() as usize;
        let h = self.viewport.height.ceil() as usize;
        w.checked_mul(h)
            .filter(|n| (1..=64 * 1024 * 1024).contains(n))
            .ok_or("invalid grayscale dimensions")?;
        Ok((w, h))
    }
    fn gray_pass(&self, size: (usize, usize), pixels: &mut [u8]) -> Result<(), String> {
        let (w, h) = size;
        let info = ImageInfo::new(
            (w as i32, h as i32),
            ColorType::Gray8,
            AlphaType::Opaque,
            None,
        );
        let mut target =
            surfaces::wrap_pixels(&info, pixels, w, None).ok_or("invalid grayscale surface")?;
        let replay = recording::Replay::root(self.hits.tables()).video(self.video.as_deref());
        target.canvas().clear(Color::WHITE);
        raster_replay(target.canvas(), &self.drawing, replay, self.fonts.as_ref())
    }
    pub fn rasterize_gray(&self) -> Result<Vec<u8>, String> {
        let size = self.gray_size()?;
        let mut pixels = buffer(size.0 * size.1)?;
        self.gray_pass(size, &mut pixels)?;
        Ok(pixels)
    }
}
