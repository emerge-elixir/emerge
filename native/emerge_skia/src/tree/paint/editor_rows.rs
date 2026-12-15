//! One glyph command per field. Selection, IME marks and rules share one
//! (width, y) point per decorated row. Only the two ends of a range can be
//! partial; the field's horizontal origin and alignment are constant.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Origin {
    left: f32,
    width: f32,
    align: Alignment,
    scroll: bool,
}
impl Origin {
    pub(super) fn x(self, extent: f32) -> f32 {
        self.left + multiline::row_offset(extent, self.align, self.width, self.scroll)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Style {
    Selection {
        origin: Origin,
        edges: [f32; 2],
        height: f32,
    },
    Mark {
        origin: Origin,
        edges: [f32; 2],
        ascent: f32,
        size: f32,
    },
    Rules {
        origin: Origin,
        bits: u8,
        ascent: f32,
        size: f32,
    },
    // One (x, width) per hard break. The final line needs no separator.
    Label {
        bits: u8,
        baseline: f32,
        height: f32,
        size: f32,
        last: Point,
    },
}
impl Style {
    pub fn replay(
        self,
        canvas: &skia_safe::Canvas,
        draw: &Drawing,
        points: Range<usize>,
        paint: Paint,
        clip: Rect,
    ) {
        let fill = |r: Rect| {
            if let Some(r) = r.intersection(clip) {
                canvas.draw_rect(sk(r), &paint);
            }
        };
        let rules = |bits: u8, size: f32, x, baseline: f32, width| {
            let h = (size * 0.06).max(1.);
            for (bit, off) in [(1, 0.08), (2, -0.3)] {
                if bits & bit != 0 {
                    fill(Rect {
                        x,
                        y: baseline + size * off - h / 2.,
                        width,
                        height: h,
                    });
                }
            }
        };
        if let Self::Label {
            bits,
            baseline,
            height,
            size,
            last,
        } = self
        {
            for (i, p) in points.map(|i| draw.positions[i]).chain([last]).enumerate() {
                rules(bits, size, p.x, baseline + i as f32 * height, p.y);
            }
            return;
        }
        let (first, end) = (points.start, points.end);
        for i in points {
            let p = draw.positions[i];
            let span = |origin: Origin, edges: [f32; 2], y, height| {
                let a = if i == first { edges[0] } else { 0. };
                let b = if i + 1 == end { edges[1] } else { p.x };
                fill(Rect {
                    x: origin.x(p.x) + a.min(b),
                    y,
                    width: (b - a).abs(),
                    height,
                });
            };
            match self {
                Self::Selection {
                    origin,
                    edges,
                    height,
                } => span(origin, edges, p.y, height),
                Self::Mark {
                    origin,
                    edges,
                    ascent,
                    size,
                } => {
                    let h = (size * 0.06).max(1.);
                    span(origin, edges, p.y + ascent + size * 0.08 - h / 2., h);
                }
                Self::Rules {
                    origin,
                    bits,
                    ascent,
                    size,
                } => rules(bits, size, origin.x(p.x), p.y + ascent, p.x),
                Self::Label { .. } => unreachable!(),
            }
        }
    }
}

// Preformatted Text never enters the editable/wrapping path. Keep one
// glyph command and at most one rule command even in a sealed row window.
pub(super) fn label(
    draw: &mut Drawing,
    e: &Elements,
    k: Key,
    l: &Layers,
    ctx: PaintContext,
    brush: Brush,
) {
    let run = l.runs[k];
    let m = run.metrics;
    let f = ctx.frame;
    let Some(clip) = f.intersection(ctx.clip) else {
        return;
    };
    let [top, right, _, left] = e.attrs[k]
        .sizing
        .padding
        .map(|v| scale::pixels(v, ctx.scale));
    let baseline = f.y + top + m.ascent;
    let lines = l.text.label_lines(run);
    // Reuse positions paid for by the omitted CR/LF glyphs. No line table
    // or per-line command reservation, including for all-empty labels.
    let bands = draw.positions.len();
    if ctx.rules != 0 {
        for _ in lines.clone().skip(1) {
            draw.positions.push(Point::default());
        }
    }
    let points = draw.positions.len();
    let start = draw.ids.len();
    let mut last = Point::default();
    for (i, line) in lines.enumerate() {
        let at = draw.positions.len();
        let metrics = line.layout(|g| {
            draw.ids.push(g.id);
            draw.positions.push(g.pos);
        });
        let x = ctx.line_x(left, right, metrics);
        let y = baseline + i as f32 * m.height;
        for p in &mut draw.positions.edit()[at..] {
            p.x += x;
            p.y = y;
        }
        if ctx.rules != 0 {
            let extent = Point::new(x, metrics.width);
            if bands + i < points {
                draw.positions[bands + i] = extent;
            } else {
                last = extent;
            }
        }
    }
    if start < draw.ids.len() {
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
        if ctx.rules != 0 {
            draw.push(Command::EditorBands {
                points: bands..points,
                style: Style::Label {
                    bits: ctx.rules,
                    baseline,
                    height: m.height,
                    size: m.size,
                    last,
                },
                brush,
                clip,
            });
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
    let field = e.field_look(k);
    let src = l.text.lines(run);
    let inner = editor_line::inner(e, k, ctx);
    let Some(clip) = inner.intersection(ctx.clip) else {
        return;
    };
    let selection = field.filter(|_| rules & CARET != 0).map(|v| v.selection);
    let bits = rules & 3;
    let [scroll_x, scroll_y] = e.attrs[k].scroll.enabled;
    let offset = if scroll_y {
        ctx.content_scroll[1]
    } else {
        field.map_or(0., |v| v.reveal)
    };
    let origin = Origin {
        left: inner.x - ctx.content_scroll[0],
        width: inner.width,
        align: ctx.text_align,
        scroll: scroll_x,
    };
    let visit = |f: &mut dyn FnMut(multiline::Row, f32, f32)| {
        src.each(e.editors.get(&k), run.revision, inner.width, |i, r| {
            let y = inner.y + (i as f32 * src.height - offset);
            f(r, origin.x(r.width), y)
        })
    };
    let mark = field
        .filter(|_| selection.is_some() && bits & 1 == 0)
        .and_then(|v| v.marked)
        .map(|m| m.range());
    let mut selected = None;
    let mut marked = None;
    let mut caret = None;
    // A long live field uses the same (width, y) as its bands. Record
    // nonempty row lengths alongside them, not an additional glyph array.
    // The detached reference has no reader bank and always emits glyphs.
    let stream = l.values.is_some() && e.editor_value(k).len() > editor::INLINE;
    let lengths = draw.ids.len();
    let start = draw.positions.len();
    if stream || bits != 0 || selection.is_some() {
        visit(&mut |r, x, y| {
            let range = r.range();
            if let Some(s) = selection
                && (range.start..=range.end).contains(&s.cursor)
            {
                // The following line wins at a soft boundary.
                let w = (m.size * 0.08).max(1.).min(inner.width);
                let pen = x + src.edge(r, s.cursor);
                caret =
                    (!scroll_x || (inner.x..=inner.x + inner.width).contains(&pen)).then(|| Rect {
                        x: pen.clamp(inner.x, (inner.x + inner.width - w).max(inner.x)),
                        y,
                        width: w,
                        height: src.height,
                    });
            }
            let include = |span: Range<usize>, band: &mut Option<(Range<usize>, [f32; 2])>| {
                let a = range.start.max(span.start);
                let b = range.end.min(span.end);
                if a >= b {
                    return false;
                }
                let i = draw.positions.len();
                let (points, edges) = band.get_or_insert_with(|| (i..i, [src.edge(r, a), 0.]));
                points.end = i + 1;
                edges[1] = src.edge(r, b);
                true
            };
            let highlight = selection.is_some_and(|s| include(s.range(), &mut selected));
            let underline = mark
                .as_ref()
                .is_some_and(|m| include(m.clone(), &mut marked));
            if stream && !range.is_empty() {
                draw.ids.push(r.end - r.start);
                draw.positions.push(Point::new(r.width, y));
            } else if (bits != 0 && r.width > 0.) || highlight || underline {
                draw.positions.push(Point::new(r.width, y));
            }
        });
    }
    let bands = start..draw.positions.len();
    if let Some((points, edges)) = selected {
        draw.push(Command::EditorBands {
            points,
            style: Style::Selection {
                origin,
                edges,
                height: src.height,
            },
            brush: Brush::Solid(0x4A90E266),
            clip,
        });
    }
    if stream {
        debug_assert_eq!(bands.len(), draw.ids.len() - lengths);
        if !bands.is_empty() {
            draw.push(Command::Field {
                bounds: clip,
                face: m.face,
                size: m.size,
                color: brush,
                key: k,
                stream: values::Stream::Rows {
                    origin,
                    ascent: m.ascent,
                    lengths,
                    points: bands.start,
                    count: bands.len() as u16,
                },
            });
        }
    } else {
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
    }
    if bits != 0 && !bands.is_empty() {
        draw.push(Command::EditorBands {
            points: bands,
            style: Style::Rules {
                origin,
                bits,
                ascent: m.ascent,
                size: m.size,
            },
            brush,
            clip,
        });
    }
    if let Some((points, edges)) = marked {
        draw.push(Command::EditorBands {
            points,
            style: Style::Mark {
                origin,
                edges,
                ascent: m.ascent,
                size: m.size,
            },
            brush,
            clip,
        });
    }
    if !field.is_some_and(|f| f.marked.is_some_and(|m| m.hidden))
        && let Some(r) = caret.and_then(|r| r.intersection(clip))
    {
        draw.push(Command::LocalRule(r, brush, clip));
    }
}
