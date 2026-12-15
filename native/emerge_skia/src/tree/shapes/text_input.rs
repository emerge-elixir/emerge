use super::*;

pub(super) struct TextInput;
pub(super) struct Value;
impl Elements {
    pub(in crate::tree) fn editor_value(&self,k:Key)->&str {self.editors.get(&k).map_or_else(||self.text(k),|v| v.value.as_str())}
}
impl Payload for Value {
    type Data<'a> = &'a str;
    const MAX_CHILDREN: usize = 0;
    const USES_GLYPHS: bool = true;
    fn get(e: &Elements, k: Key) -> &str {
        e.editor_value(k)
    }
    fn decode(tag: u8, r: &mut wire::Reader<'_>, raw: &[u8], a: &mut Attrs) -> Result<(), String> {
        Utf8::decode(tag, r, raw, a)
    }
}
impl ShapeMeta for TextInput {
    const TAG: u8 = 10;
    type Payload = Value;
    type Paint = Self;
}
impl LayoutBehaviour for TextInput {
    fn measure(value: &str, cx: &mut Measuring<'_>) -> Demand {
        let d = cx.glyph_run(value);
        Demand {
            w: d.w.max(1.),
            min_w: d.min_w.max(1.),
            ..d
        }
    }
    fn reflow(_: Mounted<'_, Value>, cx: &mut ReflowCx<'_>) -> Heights {
        cx.measured_height.into()
    }
}
impl PaintBehaviour<Value> for TextInput {
    fn reads_context(a: &Attrs, old: Option<PaintContext>, ctx: PaintContext) -> bool {
        text_leaf::Text::reads_context(a, old, ctx)
    }
    fn attrs_changed(a: &Attrs, b: &Attrs) -> bool {
        text_leaf::Text::attrs_changed(a, b)
    }
    fn paint(node: Mounted<'_, Value>, ctx: &PaintContext, run: Option<&Run>) -> OwnPaint {
        let caret = node.elements.field_look(node.key).is_some_and(|v|v.focused);
        text_leaf::glyph_paint(node, ctx, run, caret)
    }
}
