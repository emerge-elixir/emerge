use super::*;

pub(super) struct Text;
impl ShapeMeta for Text {
    const TAG: u8 = 5;
    type Payload = Utf8;
    type Paint = Self;
}
impl LayoutBehaviour for Text {
    fn measure(text: &str, cx: &mut Measuring<'_>) -> Demand {
        cx.glyph_run(text)
    }
    fn reflow(_: Mounted<'_, Utf8>, cx: &mut ReflowCx<'_>) -> Heights {
        cx.measured_height.into()
    }
}
impl PaintBehaviour<Utf8> for Text {
    fn attrs_changed(a: &Attrs, b: &Attrs) -> bool {
        <BoxPaint as PaintBehaviour<Utf8>>::attrs_changed(a, b)
            || [0, 1, 3]
                .into_iter()
                .any(|i| a.sizing.padding[i] != b.sizing.padding[i])
    }
    fn reads_context(_: &Attrs, old: Option<PaintContext>, ctx: PaintContext) -> bool {
        old != Some(ctx)
    }
    fn paint(node: Mounted<'_, Utf8>, ctx: &PaintContext, run: Option<&Run>) -> OwnPaint {
        glyph_paint(node, ctx, run, false)
    }
}
pub(super) fn glyph_paint<P: Payload>(
    node: Mounted<'_, P>,
    ctx: &PaintContext,
    run: Option<&Run>,
    caret: bool,
) -> OwnPaint {
    let mut own = OwnPaint::background(node.attrs(), ctx);
    if let Some(run) = run.filter(|_| caret || ctx.color & 255 != 0) {
        let m = run.metrics;
        let f = ctx.frame;
        if node.attrs().multiline
            && node.elements.slots[node.key].shape == Shape::Text
            && node.elements.inline_host(node.key).is_none()
        {
            // The shared run describes a single baseline. Its ink cannot cull
            // lower lines, which are aligned independently when packed.
            if let Some(clip) = f.intersection(ctx.clip) {
                own.text = Some(paint::GlyphPaint {
                    pos: [f.x, f.y],
                    color: ctx.color,
                    rules: ctx.rules,
                    gradient: ctx.gradient,
                    revision: run.revision,
                    clip: Some(clip),
                });
            }
            return own;
        }
        let [top, right, _, left] = node
            .attrs()
            .sizing
            .padding
            .map(|v| scale::pixels(v, ctx.scale));
        let pos = [ctx.line_x(left, right, m), f.y + top + m.ascent];
        let ink = Rect {
            x: pos[0] + m.ink.x,
            y: pos[1] + m.ink.y,
            ..m.ink
        };
        // Clip the ink to its own frame, not its padded content area.
        let clip = f
            .intersection(ctx.clip)
            .unwrap_or_default()
            .paint_clip(ctx.transformed);
        // A focused empty or whitespace-only run still owns visible caret ink.
        let visible = ink.intersection(clip);
        // A spaced whitespace run can have a nonempty decoration but no glyph ink.
        let rule = m.spacing.active() && ctx.rules != 0 && m.width > 0. && clip.width > 0.;
        if visible.is_some() || caret || rule {
            own.text = Some(paint::GlyphPaint {
                pos,
                color: ctx.color,
                rules: ctx.rules | (if caret { paint::CARET } else { 0 }),
                gradient: ctx.gradient,
                revision: run.revision,
                clip: (visible != Some(ink)).then_some(clip),
            });
        }
    }
    own
}
