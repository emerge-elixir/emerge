//! Binary grayscale input and output share the same row layout and polarity.
//! Internally, zero is always black. Only BW1 can invert that on the wire.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gray {
    Gray8,
    Gray2,
    Bw1 { one_black: bool },
}
impl Gray {
    fn bits(self) -> usize {
        match self {
            Self::Gray8 => 8,
            Self::Gray2 => 2,
            Self::Bw1 { .. } => 1,
        }
    }
    pub fn stride(self, width: usize) -> usize {
        width.div_ceil(8 / self.bits())
    }
    fn slot(self, x: usize) -> (usize, usize) {
        let bits = self.bits();
        let per_byte = 8 / bits;
        (x / per_byte, 8 - bits * (1 + x % per_byte))
    }
    fn max(self) -> u8 {
        u8::MAX >> (8 - self.bits())
    }
    fn invert(self) -> u8 {
        u8::from(matches!(self, Self::Bw1 { one_black: true }))
    }
    pub fn read(self, row: &[u8], x: usize) -> u8 {
        let (byte, shift) = self.slot(x);
        let level = (row[byte] >> shift) & self.max();
        (level ^ self.invert()) * (255 / self.max())
    }
    pub fn write(
        self,
        width: usize,
        height: usize,
        luma: impl Fn(usize) -> u8,
        policy: Option<&[u8]>,
        out: &mut [u8],
    ) -> Result<(), String> {
        let stride = self.stride(width);
        let pixels = width.checked_mul(height).ok_or("grayscale size overflow")?;
        if pixels == 0 || out.len() != stride * height {
            return Err("invalid grayscale output length".into());
        }
        if let Some(mask) = policy
            && (self == Self::Gray8 || mask.len() != pixels.div_ceil(8))
        {
            return Err("invalid grayscale dither policy".into());
        }
        if self == Self::Gray8 {
            for (i, dst) in out.iter_mut().enumerate() {
                *dst = luma(i);
            }
            return Ok(());
        }
        let mut errors = Atkinson::new(width, height, policy.is_some())?;
        let max = i32::from(self.max());
        for (y, row) in out.chunks_exact_mut(stride).enumerate() {
            row.fill(0);
            errors.left = [0; 2];
            for x in 0..width {
                let i = y * width + x;
                let mut v = i32::from(luma(i));
                let diffuse = policy.is_some_and(|mask| mask[i / 8] & (128 >> (i % 8)) != 0);
                if diffuse {
                    v = (v + i32::from(errors.incoming(x, y))).clamp(0, 255);
                }
                let level = (v * max + 127) / 255;
                if policy.is_some() {
                    let residual = if diffuse { v - level * (255 / max) } else { 0 };
                    errors.record(x, y, (residual / 8) as i8);
                }
                let (byte, shift) = self.slot(x);
                row[byte] |= (level as u8 ^ self.invert()) << shift;
            }
        }
        Ok(())
    }
}

// Gather at the destination instead of testing six neighbours per source.
// A protected pixel ignores incoming shares and records zero. At most six
// signed shares of 127/8 fit in i8. The two side columns stay zero.
#[derive(Default)]
struct Atkinson {
    left: [i8; 2],
    rows: Vec<[i8; 2]>,
}
impl Atkinson {
    fn new(width: usize, height: usize, enabled: bool) -> Result<Self, String> {
        let mut errors = Self::default();
        if enabled && height > 1 {
            let n = width.checked_add(2).ok_or("dither row overflow")?;
            errors
                .rows
                .try_reserve_exact(n)
                .map_err(|_| "cannot allocate dither rows")?;
            errors.rows.resize(n, [0; 2]);
        }
        Ok(errors)
    }
    fn incoming(&self, x: usize, y: usize) -> i8 {
        let left = self.left[0] + self.left[1];
        if y == 0 {
            return left;
        }
        let prev = 1 - y % 2;
        let r = &self.rows;
        left + r[x][prev] + r[x + 1][prev] + r[x + 2][prev] + r[x + 1][y % 2]
    }
    fn record(&mut self, x: usize, y: usize, share: i8) {
        self.left = [self.left[1], share];
        if !self.rows.is_empty() {
            self.rows[x + 1][y % 2] = share;
        }
    }
}

#[test]
fn gray_levels_round_trip_across_unaligned_rows() {
    for format in [
        Gray::Gray8,
        Gray::Gray2,
        Gray::Bw1 { one_black: false },
        Gray::Bw1 { one_black: true },
    ] {
        let step = 255 / format.max();
        let value = |i: usize| (i as u8 & format.max()) * step;
        let stride = format.stride(257);
        let mut bytes = vec![0xff; stride * 2];
        format.write(257, 2, value, None, &mut bytes).unwrap();
        for (y, row) in bytes.chunks_exact(stride).enumerate() {
            for x in 0..257 {
                assert_eq!(format.read(row, x), value(y * 257 + x));
            }
        }
    }
}
