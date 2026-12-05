use super::*;
use text_input::Value;
pub(super) struct Multiline;
impl ShapeMeta for Multiline {
    const TAG: u8 = 12;
    type Payload = Value;
    type Paint = Self;
}
impl LayoutBehaviour for Multiline {
    fn measure(value: &str, cx: &mut Measuring<'_>) -> Demand {
        cx.glyph_run(value)
    }
    fn reflow(node: Mounted<'_, Value>, cx: &mut ReflowCx<'_>) -> Heights {
        cx.multiline_height(node.key).into()
    }
}
impl PaintBehaviour<Value> for Multiline {
    fn reads_context(_: &Attrs, old: Option<PaintContext>, ctx: PaintContext) -> bool {
        old != Some(ctx)
    }
    fn attrs_changed(a: &Attrs, b: &Attrs) -> bool {
        a.background != b.background || a.sizing.padding != b.sizing.padding
    }
    fn paint(node: Mounted<'_, Value>, ctx: &PaintContext, run: Option<&Run>) -> OwnPaint {
        let mut own = OwnPaint::background(node.attrs(), ctx);
        let focused = node.elements.editor_focus
            == Some(Attachment(
                node.key,
                node.elements.slots[node.key].attachment,
            ));
        if let Some(run) = run.filter(|_| focused || ctx.color & 255 != 0) {
            // Single-line ink bounds cannot cull lower wrapped rows.
            own.text = Some(paint::GlyphPaint {
                pos: [ctx.frame.x, ctx.frame.y],
                clip: Some(ctx.clip),
                color: ctx.color,
                gradient: ctx.gradient,
                rules: ctx.rules | if focused { paint::CARET } else { 0 },
                revision: run.revision,
            });
        }
        own
    }
}
