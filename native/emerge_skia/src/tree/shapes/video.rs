//! The optional authored size hint is a layout input. Neither submission nor
//! the aspect ratio of an installed source can change that input.
use super::*;
impl LeafRefs {
    pub(in crate::tree) fn video_target(self, raw: &[u8]) -> &str {
        wire::Reader(&raw[self.0[0] as usize..])
            .string()
            .expect("validated target")
    }
    pub(in crate::tree) fn video_hint(self, raw: &[u8]) -> [f64; 2] {
        if self.0[1] == 0 {
            return [0.; 2];
        }
        let mut r = wire::Reader(&raw[self.0[1] as usize..]);
        std::array::from_fn(|_| r.number().expect("validated hint"))
    }
}
pub(super) struct Video;
impl ShapeMeta for Video {
    const TAG: u8 = 11;
    type Payload = Self;
    type Paint = Self;
}
impl Payload for Video {
    type Data<'a> = Mounted<'a, Self>;
    const MAX_CHILDREN: usize = 0;
    fn get(e: &Elements, k: Key) -> Mounted<'_, Self> {
        Mounted::new(e, k)
    }
    fn decode(tag: u8, r: &mut wire::Reader<'_>, raw: &[u8], a: &mut Attrs) -> Result<(), String> {
        let at = wire::range(raw, r.0).start as u32;
        match tag {
            62 => {
                if r.string()?.is_empty() {
                    return Err("empty video target".into());
                }
                a.leaf.0[0] = at;
            }
            54 => a.image_fit = r.image_fit(false)?,
            55 => {
                r.number()?;
                r.number()?;
                a.leaf.0[1] = at;
            }
            _ => return Err(format!("unsupported video attribute {tag}")),
        };
        Ok(())
    }
}
impl LayoutBehaviour for Video {
    fn measure(node: Mounted<'_, Self>, _: &mut Measuring<'_>) -> Demand {
        let scale = node.elements.layout_scale(node.key);
        let [w, h] = node
            .attrs()
            .leaf
            .video_hint(node.elements.raw(node.key))
            .map(|n| scale::pixels(n, scale));
        Demand { w, h, min_w: w }
    }
    fn reflow(_: Mounted<'_, Self>, cx: &mut ReflowCx<'_>) -> Heights {
        cx.measured_height.into()
    }
}
impl PaintBehaviour<Video> for Video {
    fn reads_context(_: &Attrs, old: Option<PaintContext>, ctx: PaintContext) -> bool {
        old.is_none_or(|p| p.frame != ctx.frame || p.clip != ctx.clip || p.scale != ctx.scale)
    }
    fn attrs_changed(a: &Attrs, b: &Attrs) -> bool {
        a.background != b.background || a.sizing.padding != b.sizing.padding
    }
}
