//! Authored leaves live in immutable attribute bytes. Only mounted ports need
//! an effective value; walk ownership (including Nearby), never paint ancestry.
use super::*;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Visibility {
    #[default]
    Always,
    Active,
    Never,
    HitOnly,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Part {
    pub mode: Visibility,
    pub color: u32,
    pub width: f32,
    pub gap: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Policy {
    pub ios: bool,
    pub bounce: bool,
    pub hide_after: u16,
    pub fade: u16,
    pub thumb: Part,
    pub track: Part,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            ios: false,
            bounce: false,
            hide_after: 800,
            fade: 250,
            thumb: Part {
                color: 0xd0d5dc99,
                ..Default::default()
            },
            track: Part {
                mode: Visibility::HitOnly,
                color: 0x1d293d40,
                ..Default::default()
            },
        }
    }
}
impl Policy {
    pub fn timed(self) -> bool {
        self.thumb.mode == Visibility::Active || self.track.mode == Visibility::Active
    }
    pub(in crate::tree) fn read(
        &mut self,
        r: &mut wire::Reader,
        claimed: &mut usize,
    ) -> Result<(), String> {
        let mask = r.count()?;
        if mask >= 4096 {
            return Err("invalid scroll config mask".into());
        }
        for bit in (0..12).filter(|i| mask & (1 << i) != 0) {
            let apply = *claimed & (1 << bit) == 0;
            match bit {
                0 | 1 => {
                    let v = r.flag()?;
                    if apply {
                        if bit == 0 {
                            self.ios = v
                        } else {
                            self.bounce = v
                        }
                    }
                }
                2 | 3 => {
                    let v = r.count()?;
                    if v > 60000 {
                        return Err("invalid scroll duration".into());
                    }
                    if apply {
                        if bit == 2 {
                            self.hide_after = v as u16
                        } else {
                            self.fade = v as u16
                        }
                    }
                }
                _ => {
                    let part = if bit < 8 {
                        &mut self.thumb
                    } else {
                        &mut self.track
                    };
                    match bit % 4 {
                        0 => {
                            let v = match r.byte()? {
                                0 => Visibility::Always,
                                1 => Visibility::Active,
                                2 => Visibility::Never,
                                3 if bit == 8 => Visibility::HitOnly,
                                _ => return Err("invalid scroll visibility".into()),
                            };
                            if apply {
                                part.mode = v
                            }
                        }
                        1 => {
                            let v = r.long()? as u32;
                            if apply {
                                part.color = v
                            }
                        }
                        _ => {
                            let n = r.signed()?;
                            let v = n as f32;
                            if n < 0.
                                || (bit % 4 == 2 && n.is_sign_negative())
                                || !v.is_finite()
                                || (n > 0. && v == 0.)
                            {
                                return Err("invalid scroll dimension".into());
                            }
                            if apply {
                                if bit % 4 == 2 {
                                    part.width = v
                                } else {
                                    part.gap = v
                                }
                            }
                        }
                    }
                }
            }
        }
        *claimed |= mask;
        Ok(())
    }
    pub(super) fn resolve(e: &Elements, k: Key) -> Self {
        let mut policy = Self::default();
        let mut claimed = 0;
        for key in std::iter::successors(Some(k), |&k| e.slots[k].parent) {
            let bytes = e.attrs[key].scroll_policy;
            if bytes.len != 0 {
                policy
                    .read(&mut wire::Reader(bytes.get(e.raw(key))), &mut claimed)
                    .expect("validated scroll config");
                if claimed == 4095 {
                    break;
                }
            }
        }
        policy
    }
}
