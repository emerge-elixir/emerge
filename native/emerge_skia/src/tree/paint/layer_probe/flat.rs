//! One stationary, self-contained subtree in the flat stream. Select by
//! visible work, not an ordinal. No command copies or retained scene handles.
use super::*;
use skia_safe::{IRect, RoundOut};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Stamp {
    root: Attachment,
    child: Attachment,
    revision: u64,
    edges: u64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::tree) struct Panel {
    stamp: Stamp,
    workspace: u64,
    scale: f32,
    pub(in crate::tree::paint) start: usize,
    pub(in crate::tree::paint) end: usize,
    pub(in crate::tree::paint) bounds: IRect,
    pub(in crate::tree::paint) glyphs: usize,
}
#[derive(Default)]
pub(in crate::tree::paint) struct Selector {
    workspace: Option<u64>,
    root: Option<Attachment>,
    open: Option<(usize, Stamp, Cursor)>,
    best: Option<(Stamp, Cursor, Cursor)>,
    pub(in crate::tree::paint) installed: Option<Panel>,
}
impl Selector {
    pub(super) fn begin(&mut self, e: &Elements, root: Option<Key>) {
        static ENABLED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
            cfg!(all(
                target_os = "linux",
                any(feature = "vulkan", feature = "opengl")
            )) && (cfg!(test) || std::env::var_os("EMERGE_BENCH_PORT").is_some())
        });
        self.open = None;
        self.best = None;
        self.root = root
            .filter(|_| *ENABLED)
            .filter(|&k| {
                !e.attrs[k].posed()
                    && e.attrs[k].opacity.is_none()
                    && e.attrs[k].decor.radius == [0.; 4]
                    && matches!(e.slots[k].shape, Shape::El | Shape::Column | Shape::Row)
            })
            .map(|k| Attachment(k, e.slots[k].attachment));
    }
    pub(super) fn open(&mut self, k: Key, depth: usize, d: &Drawing, e: &Elements, l: &Layers) {
        let Some(root) = self.root else { return };
        if self.open.is_some()
            || e.slots[k].parent != Some(root.0)
            || e.slots[k].slot.is_some()
            || e.slots[k].private()
            || d.commands.len() > 64
        {
            return;
        }
        let port = l.parts.at(k).drawing.side.port;
        if port.exports || !port.nonempty {
            return;
        }
        let stamp = Stamp {
            root,
            child: Attachment(k, e.slots[k].attachment),
            revision: port.revision,
            edges: l.edge_epoch,
        };
        self.open = Some((depth, stamp, Cursor::at(d)));
    }
    pub(super) fn close(&mut self, depth: usize, d: &Drawing) {
        let Some((at, stamp, start)) = self.open else {
            return;
        };
        if at != depth {
            return;
        }
        self.open = None;
        let end = Cursor::at(d);
        let glyphs = end.ids - start.ids;
        if glyphs >= 256
            && end.commands - start.commands <= 256
            && self.best.is_none_or(|(_, a, b)| glyphs > b.ids - a.ids)
        {
            self.best = Some((stamp, start, end));
        }
    }
    pub(super) fn publish(&mut self, d: &Drawing, scale: f32) {
        self.installed = self.best.and_then(|(stamp, a, b)| {
            let (start, end) = (a.commands, b.commands);
            // Compose propagates changes to resolved own ink and ordered
            // children. No bindings, group folds or borrowed scopes below.
            let bounds = if let Some(old) = self.installed.filter(|p| {
                p.stamp == stamp && p.scale == scale && p.start == start && p.end == end
            }) {
                old.bounds
            } else {
                ink(d, start..end)?
            };
            // The earlier sibling can change on every draw. Re-prove its
            // separation even on a warm publication. Later ink stays live.
            if start != 0 && IRect::intersects(&bounds, &ink(d, 0..start)?) {
                return None;
            }
            // Flat drawings need not have any recording tables. Give the
            // owning probe a non-recycling generation without allocating.
            static NEXT: AtomicU64 = AtomicU64::new(1);
            if self.workspace.is_none() {
                self.workspace = NEXT
                    .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
                    .ok();
            }
            Some(Panel {
                stamp,
                workspace: self.workspace?,
                scale,
                start,
                end,
                bounds,
                glyphs: b.ids - a.ids,
            })
        });
    }
}

// Only stationary solid ink with bounded coverage. Use the same glyph
// overhang / hard owner clip as group isolation, with an extra pixel guard.
fn ink(d: &Drawing, range: Range<usize>) -> Option<IRect> {
    let mut area = skia_safe::Rect::default();
    for (scope, cmd) in &d.commands.vec()[range] {
        // Root rounding is excluded. Ordinary internal rounded masks are
        // immutable and can only reduce the envelope of stationary ink.
        if (Scope {
            mask: OPEN,
            ..*scope
        }) != Scope::default()
        {
            return None;
        }
        let r = match cmd {
            Command::Glyphs {
                bounds,
                color: Brush::Solid(_),
                snap_owner: false,
                face,
                size,
                range,
                ..
            } if !face.synthetic() && *size <= 128. && range.len() <= 256 => sk(*bounds),
            Command::Fill(r, Brush::Solid(_)) => sk(*r),
            Command::Box {
                material,
                rect,
                phase,
                ..
            } if !d.materials.shadow_pass(*material, *phase) => sk(*rect),
            _ => return None,
        };
        if !r.is_finite()
            || r.is_empty()
            || r.left < -16384.
            || r.top < -16384.
            || r.right > 16384.
            || r.bottom > 16384.
        {
            return None;
        }
        area.join(r);
    }
    (!area.is_empty()).then(|| area.with_outset((2., 2.)).round_out())
}
