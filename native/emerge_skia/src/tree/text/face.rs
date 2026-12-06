//! Bundled faces, including the reference renderer's synthetic fallback for
//! weights without an embedded face. Metrics and both painters use one key.
use skia_safe::{Data, Font, FontHinting, FontMgr, Typeface, font::Edging};
use skrifa::{FontRef, MetadataProvider, charmap::Charmap};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq)]
pub struct Family(std::num::NonZeroU8);
impl Default for Family {
    fn default() -> Self {
        Self::Sans
    }
}
#[allow(non_upper_case_globals)]
impl Family {
    pub const Sans: Self = Self::at(0);
    pub const Mono: Self = Self::at(1);
    pub(super) const fn at(i: u8) -> Self {
        Self(std::num::NonZeroU8::new(i + 1).unwrap())
    }
    pub(in crate::tree) fn index(self) -> usize {
        usize::from(self.0.get() - 1)
    }
}
#[derive(Clone, Copy, Debug, Default, Hash, Eq, PartialEq)]
pub(in crate::tree) enum Weight {
    #[default]
    Regular,
    Bold,
    Thin,
    ExtraLight,
    Light,
    Medium,
    SemiBold,
    ExtraBold,
    Black,
}
#[derive(Clone, Copy, Debug, Default, Hash, Eq, PartialEq)]
pub(in crate::tree) struct Face {
    pub family: Family,
    pub weight: Weight,
    pub italic: bool,
}
impl Weight {
    pub(super) const ALL: [Self; 9] = [
        Self::Thin,
        Self::ExtraLight,
        Self::Light,
        Self::Regular,
        Self::Medium,
        Self::SemiBold,
        Self::Bold,
        Self::ExtraBold,
        Self::Black,
    ];
    pub(super) fn number(self) -> u16 {
        match self {
            Self::Thin => 100,
            Self::ExtraLight => 200,
            Self::Light => 300,
            Self::Regular => 400,
            Self::Medium => 500,
            Self::SemiBold => 600,
            Self::Bold => 700,
            Self::ExtraBold => 800,
            Self::Black => 900,
        }
    }
}
impl From<Family> for Face {
    fn from(family: Family) -> Self {
        Self {
            family,
            ..Self::default()
        }
    }
}
pub(crate) const BUNDLED_FONTS: [&[u8]; 8] = [
    include_bytes!("../../fonts/inter/Inter-Regular.ttf"),
    include_bytes!("../../fonts/inter/Inter-Italic.ttf"),
    include_bytes!("../../fonts/inter/Inter-Bold.ttf"),
    include_bytes!("../../fonts/inter/Inter-BoldItalic.ttf"),
    include_bytes!("../../fonts/jetbrains-mono/JetBrainsMonoNL-Regular.ttf"),
    include_bytes!("../../fonts/jetbrains-mono/JetBrainsMonoNL-Italic.ttf"),
    include_bytes!("../../fonts/jetbrains-mono/JetBrainsMonoNL-Bold.ttf"),
    include_bytes!("../../fonts/jetbrains-mono/JetBrainsMonoNL-BoldItalic.ttf"),
];
impl Face {
    pub fn synthetic(self) -> bool {
        !matches!(self.weight, Weight::Regular | Weight::Bold)
            && (self.weight.number() >= 600 || self.italic)
    }
    fn index(self) -> usize {
        let real = matches!(self.weight, Weight::Regular | Weight::Bold);
        usize::from(self.family == Family::Mono) * 4
            + usize::from(self.weight == Weight::Bold) * 2
            + usize::from(real && self.italic)
    }
    pub fn bytes(self) -> &'static [u8] {
        BUNDLED_FONTS[self.index()]
    }
    pub(in crate::tree) fn max_bundled_glyphs() -> usize {
        use skrifa::raw::TableProvider;
        static N: OnceLock<usize> = OnceLock::new();
        *N.get_or_init(|| {
            BUNDLED_FONTS
                .iter()
                .map(|b| FontRef::new(b).unwrap().maxp().unwrap().num_glyphs() as usize)
                .max()
                .unwrap()
        })
    }
    pub(super) fn cmap(self) -> &'static Charmap<'static> {
        static MAPS: [OnceLock<Charmap>; 8] = [const { OnceLock::new() }; 8];
        MAPS[self.index()]
            .get_or_init(|| FontRef::new(self.bytes()).expect("bundled font").charmap())
    }
    pub fn font(self, size: f32) -> Font {
        static FACES: [OnceLock<Typeface>; 8] = [const { OnceLock::new() }; 8];
        let face = FACES[self.index()].get_or_init(|| {
            FontMgr::new()
                .new_from_data(Data::new_with_owner(self.bytes()), 0)
                .expect("bundled typeface")
        });
        self.styled_font(face, size, self.synthetic())
    }
    pub(super) fn styled_font(self, typeface: &Typeface, size: f32, synthetic: bool) -> Font {
        let mut f = Font::from_typeface(typeface.clone(), size);
        f.set_subpixel(true);
        f.set_linear_metrics(true);
        f.set_baseline_snap(true);
        f.set_edging(Edging::SubpixelAntiAlias);
        f.set_hinting(FontHinting::Normal);
        if synthetic {
            f.set_embolden(self.weight.number() >= 600);
            if self.italic {
                f.set_skew_x(-0.25);
            }
        }
        f
    }
}
