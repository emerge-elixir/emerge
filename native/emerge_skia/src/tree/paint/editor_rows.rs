//! One glyph command per field. Selection and font rules share a packed
//! three-point record per nonempty decorated row, independent of wrap count.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Style {
    Selection,
    Rules { bits: u8, ascent: f32, size: f32 },
}
impl Style {
    pub fn replay(
        self,
        canvas: &skia_safe::Canvas,
        draw: &Drawing,
        points: Range<usize>,
        brush: Brush,
        clip: Rect,
    ) {
        let paint = draw.materials.paint(brush);
        let fill = |r: Rect| {
            if let Some(r) = r.intersection(clip) {
                canvas.draw_rect(sk(r), &paint);
            }
        };
        for i in points.step_by(multiline::BAND_POINTS) {
            let p = draw.positions[i];
            let extent = draw.positions[i + 1];
            let sel = draw.positions[i + 2];
            match self {
                Self::Selection => fill(Rect {
                    x: p.x + sel.x,
                    y: p.y,
                    width: sel.y - sel.x,
                    height: extent.y,
                }),
                Self::Rules { bits, ascent, size } => {
                    let h = (size * 0.06).max(1.);
                    for (bit, off) in [(1, 0.08), (2, -0.3)] {
                        if bits & bit != 0 {
                            fill(Rect {
                                x: p.x,
                                y: p.y + ascent + size * off - h / 2.,
                                width: extent.x,
                                height: h,
                            });
                        }
                    }
                }
            }
        }
    }
}

pub(super) fn paint(
    draw: &mut Drawing,
    e: &Elements,
    k: Key,
    l: &Layers,
    ctx: PaintContext,
    brush: Brush,
    rules: u8,
) {
    let run = l.runs[k];
    let m = run.metrics;
    let field = e.editors.get(&k);
    let src = l.text.lines(run);
    let inner = editor_line::inner(e, k, ctx);
    let Some(clip) = inner.intersection(ctx.clip) else {
        return;
    };
    let selection = field.filter(|_| rules & CARET != 0).map(|v| v.selection);
    let bits = rules & 3;
    let offset = field.map_or(0., |v| v.reveal.get());
    let visit = |f: &mut dyn FnMut(multiline::Row, f32, f32)| {
        src.each(field, run.revision, inner.width, |i, r| {
            let y = inner.y + (i as f32 * src.height - offset);
            let x = inner.x + ctx.text_align.offset(inner.width, r.width);
            f(r, x, y)
        })
    };
    let mut caret = None;
    let start = draw.positions.len();
    if bits != 0 || selection.is_some() {
        visit(&mut |r, x, y| {
            let range = r.range();
            let mut sel = Point::default();
            if let Some(s) = selection {
                if (range.start..=range.end).contains(&s.cursor) {
                    // The following line wins at a soft boundary.
                    let w = (m.size * 0.08).max(1.).min(inner.width);
                    caret = Some(Rect {
                        x: (x + src.edge(r, s.cursor))
                            .clamp(inner.x, (inner.x + inner.width - w).max(inner.x)),
                        y,
                        width: w,
                        height: src.height,
                    });
                }
                let selected = s.range();
                let a = range.start.max(selected.start);
                let b = range.end.min(selected.end);
                if a < b {
                    sel = Point::new(src.edge(r, a), src.edge(r, b));
                }
            }
            if r.width > 0. && (bits != 0 || sel.x < sel.y) {
                draw.positions.push(Point::new(x, y));
                draw.positions.push(Point::new(r.width, src.height));
                draw.positions.push(sel);
            }
        });
    }
    let bands = start..draw.positions.len();
    if !bands.is_empty() && selection.is_some_and(|s| s.anchor != s.cursor) {
        draw.push(Command::EditorBands {
            points: bands.clone(),
            style: Style::Selection,
            brush: Brush::Solid(0x4A90E266),
            clip,
        });
    }
    let points = draw.positions.len();
    let start = draw.ids.len();
    visit(&mut |r, x, y| {
        for (id, pen) in src.positions(r) {
            draw.ids.push(id);
            draw.positions.push(Point::new(x + pen, y + m.ascent));
        }
    });
    if draw.ids.len() > start {
        draw.push(Command::Glyphs {
            pos: [0., 0.],
            clip: Some(clip),
            snap_owner: false,
            bounds: clip,
            face: m.face,
            size: m.size,
            color: brush,
            range: start..draw.ids.len(),
            points,
        });
    }
    if bits != 0 && !bands.is_empty() {
        draw.push(Command::EditorBands {
            points: bands,
            style: Style::Rules {
                bits,
                ascent: m.ascent,
                size: m.size,
            },
            brush,
            clip,
        });
    }
    if let Some(r) = caret.and_then(|r| r.intersection(clip)) {
        draw.push(Command::LocalRule(r, brush, clip));
    }
}
