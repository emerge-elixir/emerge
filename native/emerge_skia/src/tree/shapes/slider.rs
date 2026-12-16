use super::*;

pub(in crate::tree) struct Slider;
impl ShapeMeta for Slider {
    const TAG: u8 = 13;
    type Payload = Children;
    type Paint = BoxPaint;
}

impl Mounted<'_, Children> {
    fn slider_fraction(&self) -> f32 {
        if let Some(v) = self.elements.ghost_look(self.key).and_then(|v| v.fraction) {
            return v;
        }
        self.elements.sliders.get(&self.key).map_or_else(
            || {
                let (range, value) = self
                    .attrs()
                    .slider_params(self.elements.raw(self.key))
                    .expect("validated slider");
                range.fraction(value)
            },
            |m| m.fraction,
        )
    }
}
impl LayoutBehaviour for Slider {
    const OFFERS_INNER_HEIGHT: bool = true;
    fn reads_placed_width(_: impl FnOnce() -> Alignment) -> bool {
        true
    }
    fn reads_flow(_: Mounted<'_, Children>, input: FlowInput) -> bool {
        !matches!(input, FlowInput::HorizontalGaps { .. })
    }
    fn measure(children: &[Key], cx: &mut Measuring<'_>) -> Demand {
        children
            .iter()
            .map(|&c| cx.child(c))
            .fold(Demand::default(), |a, b| Demand {
                w: a.w.max(b.w),
                min_w: a.min_w.max(b.min_w),
                h: a.h.max(b.h),
            })
    }
    fn offer_widths(node: Mounted<'_, Children>, cx: &mut FlowCx<'_>) {
        let thumb = node.elements.slider_slot(node.key, 2);
        let thumb_width = thumb.map_or(0., |c| cx.offer_thumb(c));
        let travel = (cx.inner - thumb_width).max(0.);
        for &c in node.children() {
            match node.elements.slider_role(node.key, c) {
                0 => cx.impose_width(c, travel),
                1 => cx.impose_width(c, travel * node.slider_fraction()),
                _ if Some(c) != thumb => {
                    cx.offer_thumb(c);
                }
                _ => (),
            }
        }
    }
    fn reflow(node: Mounted<'_, Children>, cx: &mut ReflowCx<'_>) -> Heights {
        line_height(node.children(), cx)
    }
    fn place_children(node: Mounted<'_, Children>, cx: &mut PlaceCx<'_>) {
        let area = cx.padded_area(node.attrs().sizing);
        let height = Constraint::Available(area.height);
        let thumb_width = node
            .elements
            .slider_slot(node.key, 2)
            .map_or(0., |c| cx.occupied_at(c, height).w);
        let start = area.x + thumb_width * 0.5;
        let offset = (area.width - thumb_width).max(0.) * node.slider_fraction();
        for &c in node.children() {
            let x = if node.elements.slider_role(node.key, c) == 2 {
                area.x + offset
            } else {
                start
            };
            cx.place(
                c,
                [
                    x,
                    area.y + (area.height - cx.occupied_at(c, height).h) * 0.5,
                ],
                height,
            );
        }
    }
}
