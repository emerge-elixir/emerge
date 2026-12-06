//! Changing a parent's visual font can combine with a descendant's independently
//! authored size, weight or italic. Prepare the finite cross-product before
//! publication, never build a strike while dispatching or measuring a hover.
use super::*;
use std::collections::{BTreeMap, HashSet};
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::tree) struct StyleFonts {
    pub(in crate::tree) faces: u8,
    pub(in crate::tree) sizes: [u64; 3],
}
impl StyleFonts {
    pub fn sizes(self) -> impl Iterator<Item = f64> {
        self.sizes
            .into_iter()
            .filter_map(|s| s.checked_sub(1).map(f64::from_bits))
    }
    pub fn any(self) -> bool {
        self.faces != 0 || self.sizes != [0; 3]
    }
    pub fn merge(&mut self, other: Self) {
        self.faces |= other.faces;
        for (a, b) in self.sizes.iter_mut().zip(other.sizes) {
            if b != 0 {
                *a = b;
            }
        }
    }
    pub fn at(self, scale: f32) -> Self {
        Self {
            sizes: self.sizes.map(|s| {
                s.checked_sub(1).map_or(0, |bits| {
                    (crate::tree::scale::pixels(f64::from_bits(bits), scale) as f64).to_bits() + 1
                })
            }),
            ..self
        }
    }
}
#[derive(Default, Clone)]
pub(in crate::tree) struct FontDemand {
    faces: [usize; 8],
    sizes: BTreeMap<u32, usize>,
}
const MAX_KEYS: usize = 1024;
const STYLED_TABLE_BYTES: usize = TABLE_BYTES - (1 << 20);
impl FontDemand {
    pub fn update(&mut self, f: StyleFonts, add: bool) -> Result<(), String> {
        for (i, n) in self.faces.iter_mut().enumerate() {
            if f.faces & (1 << i) != 0 {
                if add { *n += 1 } else { *n -= 1 }
            }
        }
        for size in f.sizes() {
            let key = (size as f32).to_bits();
            if add {
                if self.sizes.len() == MAX_KEYS && !self.sizes.contains_key(&key) {
                    return Err("font strike workspace capacity exceeded".into());
                }
                *self.sizes.entry(key).or_default() += 1
            } else {
                let n = self.sizes.get_mut(&key).expect("declared style size");
                *n -= 1;
                if *n == 0 {
                    self.sizes.remove(&key);
                }
            }
        }
        Ok(())
    }
}
impl Strikes {
    pub fn styled(&self) -> bool {
        self.fonts.faces != [0; 8] || !self.fonts.sizes.is_empty()
    }
    pub fn font_demand(&self) -> FontDemand {
        self.fonts.clone()
    }
    pub fn with_fonts(&self, fonts: FontDemand, base: &[StrikeDelta]) -> Result<Self, String> {
        let mut next = self.clone();
        let mut added = Vec::new();
        if next.bytes > STYLED_TABLE_BYTES {
            return Err("font strike workspace capacity exceeded".into());
        }
        next.prepare_within(base, &mut added, STYLED_TABLE_BYTES)?;
        next.commit(base);
        let live = next.entries.iter().filter_map(|(k, (_, refs))| {
            (*refs > usize::from(next.alternate.contains(k))).then_some(*k)
        });
        let override_bits = fonts
            .faces
            .iter()
            .enumerate()
            .fold(0u8, |mask, (i, n)| mask | (u8::from(*n != 0) << i));
        if fonts.sizes.keys().any(|&s| !f32::from_bits(s).is_finite()) {
            return Err("styled font size exceeds device range".into());
        }
        let mut needed = HashSet::new();
        let mut insert = |key| -> Result<(), String> {
            if needed.len() == MAX_KEYS && !needed.contains(&key) {
                return Err("font strike workspace capacity exceeded".into());
            }
            needed.insert(key);
            Ok(())
        };
        // A dynamic field either retains its base component or takes a declared
        // override. A bold style alone needn't prepare every bundled family.
        for face in bundled_faces() {
            let permitted = |base: Face| face.bits() & !(base.bits() | override_bits) == 0;
            if override_bits != 0 {
                for base in live.clone().filter(|k| k.0 != face && permitted(k.0)) {
                    insert(StrikeKey(face, base.1))?;
                }
            }
            if !fonts.sizes.is_empty() && live.clone().any(|k| permitted(k.0)) {
                for &size in fonts.sizes.keys() {
                    insert(StrikeKey(face, size))?;
                }
            }
        }
        let delta = needed
            .difference(&next.alternate)
            .map(|&k| (None, Some(k)))
            .chain(next.alternate.difference(&needed).map(|&k| (Some(k), None)))
            .collect::<Vec<_>>();
        next.prepare_within(&delta, &mut added, STYLED_TABLE_BYTES)?;
        next.commit(&delta);
        next.alternate = needed;
        next.fonts = fonts;
        Ok(next)
    }
}

impl Face {
    fn bits(self) -> u8 {
        (1 << (self.family as u8)) | (4 << (self.weight as u8)) | (64 << u8::from(self.italic))
    }
}
fn bundled_faces() -> impl Iterator<Item = Face> {
    [Family::Sans, Family::Mono].into_iter().flat_map(|family| {
        [
            Weight::Regular,
            Weight::Bold,
            Weight::OtherHeavy,
            Weight::OtherLight,
        ]
        .into_iter()
        .flat_map(move |weight| {
            [false, true].map(|italic| Face {
                family,
                weight,
                italic,
            })
        })
    })
}
