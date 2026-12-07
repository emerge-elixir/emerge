use super::*;

pub(super) struct El;
impl ShapeMeta for El {
    const TAG: u8 = 4;
    type Payload = OnlyChild;
    type Paint = BoxPaint;
}
impl LayoutBehaviour for El {
    const OFFERS_INNER_HEIGHT: bool = true;
    // The wire stays unary. While a child exits, its private version and
    // any new live child share this content box rather than forming a row.
    fn measure(children: &[Key], cx: &mut Measuring<'_>) -> Demand {
        children
            .iter()
            .map(|&c| cx.child(c))
            .reduce(|a, b| Demand {
                w: a.w.max(b.w),
                h: a.h.max(b.h),
                min_w: a.min_w.max(b.min_w),
            })
            .unwrap_or_default()
    }
    fn reflow(node: Mounted<'_, OnlyChild>, cx: &mut ReflowCx<'_>) -> Heights {
        line_height(node.children(), cx)
    }
    fn place_children(node: Mounted<'_, OnlyChild>, cx: &mut PlaceCx<'_>) {
        for &child in node.data() {
            if node.elements.inline_host(child).is_some() {
                continue;
            }
            let area = cx.padded_area(node.attrs().sizing);
            let mut origin = [area.x, area.y];
            let edge = Constraint::Available(area.height);
            let e = node.elements;
            let [x, y] = [0, 1].map(|axis| e.alignment(child, axis));
            if Self::reads_placed_width(|| x) {
                origin[0] += node
                    .attrs()
                    .scroll
                    .align(0, x, area.width, cx.width_at(child, edge));
            }
            if y != Alignment::Start {
                let h = if e.attrs[child].rotation.mixes_axes() {
                    cx.occupied_at(child, edge).h
                } else {
                    edge.resolve_height(e, child, cx.child(child).h)
                };
                origin[1] += node.attrs().scroll.align(1, y, area.height, h);
            }
            cx.place(child, origin, edge);
        }
    }
}
