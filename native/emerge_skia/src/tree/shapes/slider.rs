use super::*;

pub(in crate::tree) struct Slider;
impl ShapeMeta for Slider {
    const TAG: u8 = 13;
    type Payload = Children;
    type Paint = BoxPaint;
}

/// The exact authored doubles remain in the immutable block. Only the normalized
/// fraction is needed during layout. Halve first if the finite endpoints span
/// more than f64::MAX. A step below representable precision can't move the pen.
impl Slider {
    pub(in crate::tree) fn fraction(fields: [Option<f64>; 4]) -> Result<f32, String> {
        let [Some(min), Some(max), Some(value), Some(step)] = fields else {
            return Err("missing slider range, value or step".into());
        };
        if max <= min || step < 0. {
            return Err("invalid slider range or step".into());
        }
        let value = value.clamp(min, max);
        let (offset, span, step) = if (max - min).is_finite() {
            (value - min, max - min, step)
        } else {
            (value * 0.5 - min * 0.5, max * 0.5 - min * 0.5, step * 0.5)
        };
        let offset = if step > 0. && (offset / step).is_finite() {
            ((offset / step).round() * step).min(span)
        } else {
            offset
        };
        Ok((offset / span) as f32)
    }
}
impl LayoutBehaviour for Slider {
    const OFFERS_INNER_HEIGHT: bool = true;
    fn reads_placed_width(_: impl FnOnce() -> Alignment) -> bool {
        true
    }
    fn reads_flow(_: Length, input: FlowInput) -> bool {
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
        let &[track, filled, thumb] = node.children() else {
            unreachable!("validated slider slots")
        };
        let thumb_width = cx.offer_thumb(thumb);
        let travel = (cx.inner - thumb_width).max(0.);
        cx.impose_width(track, travel);
        cx.impose_width(filled, travel * node.attrs().slider_fraction);
    }
    fn reflow(node: Mounted<'_, Children>, cx: &mut ReflowCx<'_>) -> Heights {
        line_height(node.children(), cx)
    }
    fn place_children(node: Mounted<'_, Children>, cx: &mut PlaceCx<'_>) {
        let &[track, filled, thumb] = node.children() else {
            unreachable!("validated slider slots")
        };
        let area = cx.padded_area(node.attrs().sizing);
        let height = Constraint::Available(area.height);
        let thumb_width = cx.occupied_at(thumb, height).w;
        let start = area.x + thumb_width * 0.5;
        let offset = (area.width - thumb_width).max(0.) * node.attrs().slider_fraction;
        for (c, x) in [
            (track, start),
            (filled, start),
            (thumb, area.x + offset),
        ] {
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
