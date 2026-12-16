use super::*;

/// A borrowed, typed view of the mount's existing storage. No payload is copied
/// into the shape or used as a second child order.
pub(super) trait Payload {
    type Data<'a>;
    const MAX_CHILDREN: usize;
    const USES_GLYPHS: bool = false;
    fn get(e: &Elements, k: Key) -> Self::Data<'_>;

    /// The shared codec has already handled the common box and listener fields.
    fn decode(tag: u8, _: &mut wire::Reader<'_>, _: &[u8], _: &mut Attrs) -> Result<(), String> {
        Err(format!("unsupported attribute {tag} in first slice"))
    }
}

pub(super) struct Children;
impl Payload for Children {
    type Data<'a> = &'a [Key];
    const MAX_CHILDREN: usize = usize::MAX;
    fn get(e: &Elements, k: Key) -> &[Key] {
        e.children(k)
    }
}

pub(super) struct OnlyChild;
impl Payload for OnlyChild {
    type Data<'a> = &'a [Key];
    const MAX_CHILDREN: usize = 1;
    fn get(e: &Elements, k: Key) -> &[Key] {
        e.children(k)
    }
}

pub(super) struct NoData;
impl Payload for NoData {
    type Data<'a> = NoData;
    const MAX_CHILDREN: usize = 0;
    fn get(_: &Elements, _: Key) -> NoData {
        NoData
    }
}

// Keep all shape-local wire references separate from animation operands.
// A Slider has children but its four numbers are still one payload.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::tree) enum LeafRefs {
    #[default]
    Empty,
    Text {
        span: decoration::Bytes,
        glyphs: u16,
        words: u16,
    },
    Image(decoration::Bytes),
    Video {
        target: u32,
        hint: u32,
    },
    Slider([u32; 4]),
}
impl LeafRefs {
    pub(in crate::tree) fn text(&self) -> decoration::Bytes {
        match self {
            Self::Text { span, .. } => *span,
            _ => decoration::Bytes::default(),
        }
    }
    pub(in crate::tree) fn glyph_count(&self) -> u16 {
        match self {
            Self::Text { glyphs, .. } => *glyphs,
            _ => 0,
        }
    }
    pub(in crate::tree) fn words(&self) -> u16 {
        match self {
            Self::Text { words, .. } => *words,
            _ => 0,
        }
    }
    pub(in crate::tree) fn image(&self) -> decoration::Bytes {
        match self {
            Self::Image(span) => *span,
            _ => decoration::Bytes::default(),
        }
    }
}
pub(super) struct Utf8;
impl Payload for Utf8 {
    type Data<'a> = &'a str;
    const MAX_CHILDREN: usize = 0;
    const USES_GLYPHS: bool = true;
    fn get(e: &Elements, k: Key) -> &str {
        e.text(k)
    }
    fn decode(tag: u8, r: &mut wire::Reader<'_>, raw: &[u8], a: &mut Attrs) -> Result<(), String> {
        if tag != 21 {
            return Err(format!("unsupported attribute {tag} in first slice"));
        }
        let s = r.string()?;
        a.multiline = s.contains(['\r', '\n']);
        a.leaf = LeafRefs::Text {
            span: decoration::Bytes::of(raw, s.as_bytes()),
            words: s.split_whitespace().count().max(1) as u16,
            glyphs: s.chars().count() as u16,
        };
        Ok(())
    }
}
