//! Changing a parent's visual font can combine with a descendant's independently
//! authored size, weight or italic. Prepare the finite cross-product before
//! publication, never build a strike while dispatching or measuring a hover.
use super::*;
use std::collections::{BTreeMap, HashSet};
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::tree) struct StyleFonts {
    pub(in crate::tree) faces: u64,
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
#[derive(Clone)]
pub(in crate::tree) struct FontDemand {
    faces: [usize; 45],
    sizes: BTreeMap<u32, usize>,
}
impl Default for FontDemand {
    fn default() -> Self {
        Self {
            faces: [0; 45],
            sizes: Default::default(),
        }
    }
}
const MAX_KEYS: usize = 1024;
pub(super) const STYLED_TABLE_BYTES: usize = TABLE_BYTES - (1 << 20);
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
        self.fonts.faces != [0; 45] || !self.fonts.sizes.is_empty()
    }
    pub fn font_demand(&self) -> FontDemand {
        self.fonts.clone()
    }
    pub fn with_fonts(&self, fonts: FontDemand, base: &[StrikeDelta]) -> Result<Self, String> {
        let mut deltas = base.to_vec();
        let alt = self.plan_styles(&fonts, &mut deltas)?;
        let mut next = self.clone();
        next.prepare_within(&deltas, &mut Vec::new(), STYLED_TABLE_BYTES)?;
        next.commit(&deltas);
        next.set_styles(fonts, alt);
        Ok(next)
    }
    pub(in crate::tree) fn set_styles(&mut self, fonts: FontDemand, alternate: HashSet<StrikeKey>) {
        self.fonts = fonts;
        self.alternate = alternate;
    }
    // Derive the reachable keys *before* asking Skia for anything. A key
    // shared by a label and a dormant visual override gets one dense build.
    pub(in crate::tree) fn plan_styles(
        &self,
        fonts: &FontDemand,
        deltas: &mut Vec<StrikeDelta>,
    ) -> Result<HashSet<StrikeKey>, String> {
        if self.bytes > STYLED_TABLE_BYTES {
            return Err("font strike workspace capacity exceeded".into());
        }
        let mut counts: HashMap<_, _> = self
            .entries
            .iter()
            .map(|(&k, (_, refs))| (k, refs - usize::from(self.alternate.contains(&k))))
            .collect();
        for (old, new) in deltas.iter() {
            if let Some(k) = old {
                *counts.get_mut(k).expect("accepted font reader") -= 1;
            }
            if let Some(k) = new {
                *counts.entry(*k).or_default() += 1;
            }
        }
        let live = counts.iter().filter_map(|(&k, &n)| (n != 0).then_some(k));
        let override_bits = fonts
            .faces
            .iter()
            .enumerate()
            .fold(0u64, |mask, (i, n)| mask | (u64::from(*n != 0) << i));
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
        for face in faces(&self.catalog) {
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
        deltas.extend(
            needed
                .difference(&self.alternate)
                .map(|&k| (None, Some(k)))
                .chain(self.alternate.difference(&needed).map(|&k| (Some(k), None))),
        );
        Ok(needed)
    }
}

impl Face {
    fn bits(self) -> u64 {
        self.family.bit() | self.weight.bit() | Self::slant_bit(self.italic)
    }
    pub(in crate::tree) fn slant_bit(italic: bool) -> u64 {
        1 << (43 + u8::from(italic))
    }
}
impl Family {
    pub(in crate::tree) fn bit(self) -> u64 {
        1 << self.index()
    }
}
impl Weight {
    pub(in crate::tree) fn bit(self) -> u64 {
        1 << (34 + self as u8)
    }
}
fn faces(catalog: &Catalog) -> impl Iterator<Item = Face> + '_ {
    catalog.families().flat_map(|family| {
        Weight::ALL.into_iter().flat_map(move |weight| {
            [false, true].map(|italic| Face {
                family,
                weight,
                italic,
            })
        })
    })
}
