//! Immutable per-renderer font sources. Family ordinals are local to the catalog,
//! never public IDs, process-global names or pointers into a BEAM binary.
use super::{Face, Family, Weight};
use crate::tree::storage::{Grant, Quota};
use skia_safe::{Data, Font, FontMgr, Typeface};
use skrifa::{
    FontRef, MetadataProvider,
    charmap::{Charmap, MappingIndex},
    raw::TableProvider,
};
use std::sync::Arc;

pub(crate) const MAX_VARIANTS: usize = 32;
pub(crate) const MAX_FILE: usize = 16 << 20;
const MAX_BYTES: usize = 64 << 20;
const INVALID: &str = "invalid custom font data";

struct File {
    bytes: Arc<[u8]>,
    face: Typeface,
    mapping: MappingIndex,
    quota: Quota,
    _grant: Grant,
}
#[derive(Clone)]
struct Entry {
    name: Arc<str>,
    family: Family,
    weight: u16,
    italic: bool,
    file: Arc<File>,
}
#[derive(Clone, Default)]
pub(crate) struct Catalog {
    entries: Option<Arc<Vec<Entry>>>,
    pub(in crate::tree) credit: usize,
    pub(super) outlines: bool,
}
impl Catalog {
    pub(crate) fn new(outlines: bool) -> Self {
        Self {
            outlines,
            ..Default::default()
        }
    }
    pub(crate) fn same(&self, other: &Self) -> bool {
        match (&self.entries, &other.entries) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
    fn entries(&self) -> &[Entry] {
        self.entries.as_deref().map_or(&[], Vec::as_slice)
    }
    pub(super) fn max_glyphs(&self) -> usize {
        self.entries()
            .iter()
            .map(|e| e.file.face.count_glyphs())
            .max()
            .unwrap_or(0)
            .max(Face::max_bundled_glyphs())
    }
    pub(in crate::tree) fn custom(&self) -> bool {
        self.entries.is_some()
    }
    pub(super) fn quota(&self) -> Option<&Quota> {
        self.entries().first().map(|e| &e.file.quota)
    }
    fn known(&self, name: &str) -> Option<Family> {
        match name {
            "default" | "sans-serif" => Some(Family::Sans),
            "monospace" | "JetBrains Mono NL" | "JetBrains Mono" => Some(Family::Mono),
            _ => self
                .entries()
                .iter()
                .find(|e| e.name.as_ref() == name)
                .map(|e| e.family),
        }
    }
    pub(in crate::tree) fn family(&self, name: &str) -> Result<Family, String> {
        if name.is_empty() {
            return Err("invalid font family".into());
        }
        Ok(self.known(name).unwrap_or_default())
    }
    pub(crate) fn register(
        &mut self,
        name: &str,
        weight: u32,
        italic: bool,
        bytes: &[u8],
        quota: &Quota,
    ) -> Result<(), String> {
        if !(1..=65535).contains(&name.len()) || !(100..=900).contains(&weight) {
            return Err("invalid font registration".into());
        }
        let old = self.entries();
        let family = self
            .known(name)
            .unwrap_or_else(|| Family::at(self.family_count()));
        let at = old
            .iter()
            .position(|e| (e.family, e.weight, e.italic) == (family, weight as u16, italic));
        if at.is_some_and(|i| old[i].file.bytes.as_ref() == bytes) {
            return Ok(());
        }
        let kept = old
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != at)
            .map(|(_, e)| e.file.bytes.len())
            .sum::<usize>();
        if bytes.len() > MAX_FILE
            || kept + bytes.len() > MAX_BYTES
            || (at.is_none() && old.len() == MAX_VARIANTS)
        {
            return Err("font registration exceeds storage limit".into());
        }
        let price = bytes.len() * 2 + name.len() + 4096;
        let credit = self.credit - at.map_or(0, |i| old[i].file._grant.bytes()) + price;
        if credit > quota.single_limit() {
            return Err("font registration exceeds storage limit".into());
        }
        let grant = quota.reserve(price)?;
        let font = FontRef::new(bytes).map_err(|_| INVALID)?;
        let count = font.maxp().map_err(|_| INVALID)?.num_glyphs();
        if count == 0
            || font.head().is_err()
            || font.hmtx().is_err()
            || !font.charmap().has_map()
            || font.outline_glyphs().format().is_none()
            || font.table_directory().table_records().iter().any(|r| {
                (r.offset() as usize)
                    .checked_add(r.length() as usize)
                    .is_none_or(|end| end > bytes.len())
            })
        {
            return Err(INVALID.into());
        }
        let mapping = MappingIndex::new(&font);
        let bytes: Arc<[u8]> = bytes.into();
        let face = FontMgr::new()
            .new_from_data(Data::new_with_owner(bytes.clone()), 0)
            .ok_or(INVALID)?;
        if face.count_glyphs() != usize::from(count) {
            return Err(INVALID.into());
        }
        let entry = Entry {
            name: name.into(),
            family,
            weight: weight as u16,
            italic,
            file: Arc::new(File {
                bytes,
                face,
                mapping,
                quota: quota.clone(),
                _grant: grant,
            }),
        };
        let entries = Arc::make_mut(self.entries.get_or_insert_with(Default::default));
        if let Some(i) = at {
            entries[i] = entry
        } else {
            entries.push(entry)
        }
        self.credit = credit;
        Ok(())
    }
    pub(in crate::tree) fn family_count(&self) -> u8 {
        self.entries()
            .iter()
            .map(|e| e.family.index() as u8 + 1)
            .max()
            .unwrap_or(2)
            .max(2)
    }
    pub(super) fn families(&self) -> impl Iterator<Item = Family> {
        (0..self.family_count()).map(Family::at)
    }
    pub(super) fn resolve(&self, face: Face) -> Resolved {
        let regular = Weight::Regular;
        let lookup = |family, weight: Weight, italic| {
            let file = self
                .entries()
                .iter()
                .find(|e| (e.family, e.weight, e.italic) == (family, weight.number(), italic))
                .map(|e| e.file.clone());
            (file.is_some()
                || family.index() < 2 && matches!(weight, Weight::Regular | Weight::Bold))
            .then_some((family, file))
        };
        let exact = lookup(face.family, face.weight, face.italic)
            .or_else(|| lookup(Family::Sans, face.weight, face.italic));
        let synthetic = exact.is_none() && (face.weight.number() >= 600 || face.italic);
        let (family, file) = exact
            .or_else(|| lookup(face.family, regular, false))
            .or_else(|| lookup(Family::Sans, regular, false))
            .unwrap();
        Resolved {
            face: Face { family, ..face },
            file,
            synthetic,
        }
    }
}
pub(super) struct Resolved {
    face: Face,
    file: Option<Arc<File>>,
    synthetic: bool,
}
impl Resolved {
    pub fn font(&self, size: f32) -> Font {
        self.file.as_ref().map_or_else(
            || self.face.font(size),
            |f| self.face.styled_font(&f.face, size, self.synthetic),
        )
    }
    pub fn cmap(&self) -> Charmap<'_> {
        self.file.as_ref().map_or_else(
            || self.face.cmap().clone(),
            |f| {
                f.mapping
                    .charmap(&FontRef::new(&f.bytes).expect("validated font"))
            },
        )
    }
    pub fn custom(&self) -> bool {
        self.file.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_default_variant_precedes_synthesizing_the_requested_regular() {
        let mut catalog = Catalog::default();
        let quota = Quota::detached_inline();
        let bytes = include_bytes!("../../../../../priv/test_assets/Lobster-Regular.ttf");
        catalog
            .register("local", 400, false, bytes, &quota)
            .unwrap();
        let requested = Face::from(catalog.family("local").unwrap());
        let variant = |weight, italic| Face {
            weight,
            italic,
            ..requested
        };
        let regular = catalog.resolve(requested).font(20.);
        let bold = catalog.resolve(variant(Weight::Bold, false)).font(20.);
        assert_eq!(
            bold.typeface().unique_id(),
            Face {
                weight: Weight::Bold,
                ..Default::default()
            }
            .font(20.)
            .typeface()
            .unique_id()
        );
        assert!(!bold.is_embolden());
        let synthetic = catalog.resolve(variant(Weight::SemiBold, true)).font(20.);
        assert_eq!(
            regular.typeface().unique_id(),
            synthetic.typeface().unique_id()
        );
        assert!(synthetic.is_embolden());
        assert_eq!(synthetic.skew_x(), -0.25);

        let prior = catalog.clone();
        catalog.register("local", 600, true, bytes, &quota).unwrap();
        let exact = catalog.resolve(variant(Weight::SemiBold, true)).font(20.);
        assert!(!exact.is_embolden());
        assert_eq!(exact.skew_x(), 0.);
        assert!(
            prior
                .resolve(variant(Weight::SemiBold, true))
                .font(20.)
                .is_embolden()
        );
        let installed = catalog.clone();
        catalog.register("local", 600, true, bytes, &quota).unwrap();
        assert!(installed.same(&catalog));
        assert!(
            catalog
                .register("local", 600, true, &bytes[..bytes.len() / 2], &quota)
                .is_err()
        );
        assert!(installed.same(&catalog));
    }
}
