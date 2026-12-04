//! Differential fixture, not a second production dispatch path. Work on one
//! contiguous slice of square, unposed sites in the same coordinate space.
use super::*;

struct RowRun {
    first: Rect,
    pitch: f64,
    actions: Actions,
    scale: f32,
    members: Box<[(Attachment, u64)]>,
}
impl RowRun {
    fn compile(rows: &[Hit]) -> Option<Self> {
        let [a, b, ..] = rows else { return None };
        let first = a.rect;
        let pitch = f64::from(b.rect.y) - f64::from(first.y);
        if !(first.width > 0.
            && first.height > 0.
            && a.scale > 0.
            && pitch.is_finite()
            && pitch >= f64::from(first.height)
            && a.actions.any())
        {
            return None;
        }
        // Reject rather than approximate. A rect clipped at its origin, a
        // rounded ancestor, an order marker or an intervening blocker splits
        // this simple encoding. Identity deliberately isn't an eligibility key.
        rows.iter()
            .enumerate()
            .all(|(i, h)| {
                h.kind == HitKind::Listener
                    && h.scope == HitScope::default()
                    && h.wheel == 0
                    && h.actions == a.actions
                    && h.scale == a.scale
                    && h.rect.x == first.x
                    && h.rect.width == first.width
                    && h.rect.height == first.height
                    && h.origin == [h.rect.x, h.rect.y]
                    && f64::from(h.rect.y) == f64::from(first.y) + pitch * i as f64
            })
            .then(|| Self {
                first,
                pitch,
                actions: a.actions,
                scale: a.scale,
                members: rows.iter().map(|h| (h.key, h.id)).collect(),
            })
    }

    fn at(&self, x: f32, y: f32, probes: &mut usize) -> Option<Listener> {
        let ordinal = ((f64::from(y) - f64::from(self.first.y)) / self.pitch).floor() as usize;
        // Include neighbors at rounded/shared boundaries; later paint wins.
        (ordinal.saturating_sub(1)..ordinal.saturating_add(2).min(self.members.len()))
            .rev()
            .find_map(|i| {
                *probes += 1;
                let top = (f64::from(self.first.y) + self.pitch * i as f64) as f32;
                let rect = Rect {
                    y: top,
                    ..self.first
                };
                rect.contains(x, y).then(|| {
                    let (key, id) = self.members[i];
                    Listener {
                        key,
                        id,
                        actions: self.actions,
                        local: [
                            (f64::from(x) - f64::from(rect.x)) / f64::from(self.scale),
                            (f64::from(y) - f64::from(top)) / f64::from(self.scale),
                        ],
                    }
                })
            })
    }
}

fn rows(count: usize, height: f32) -> Vec<Hit> {
    let mut keys = SlotMap::with_key();
    let mut actions = Actions::default();
    actions.set(40, true);
    (0..count)
        .map(|i| {
            let rect = Rect {
                x: 2.,
                y: 1.5 + 32. * i as f32,
                width: 100.,
                height,
            };
            HitSite {
                actions,
                generation: i as u64 + 7,
                escapes: false,
                rect,
                origin: [rect.x, rect.y],
                scale: 1.5,
            }
            .pack(keys.insert(()), (count - i) as u64 * 3, Scope::default(), 0)
        })
        .collect()
}

#[test]
fn uniform_20k_rows_match_reverse_paint_lookup_with_constant_probes() {
    for height in [28., 32.] {
        let items = rows(20_000, height);
        let run = RowRun::compile(&items).unwrap();
        let frame = HitFrame {
            base: Arc::new(Hits {
                items: Buffer::Build(items),
                ..Default::default()
            }),
            ..Default::default()
        };
        let viewport = Rect {
            width: 128.,
            height: 640_040.,
            ..Default::default()
        };
        let signature = |l: Listener| (l.key, l.id, l.actions, l.local);
        assert_eq!(run.members.len(), 20_000);
        for i in [0, 1, 10_000, 19_999] {
            let y = 1.5 + 32. * i as f32;
            for x in [1.75, 2., 73.25, 102., 102.25] {
                for offset in [-0.25, 0., 0.25, height, height + 0.25, 32.] {
                    let mut probes = 0;
                    let got = run.at(x, y + offset, &mut probes).map(signature);
                    let reference = frame.listener_at(viewport, x, y + offset).map(signature);
                    assert_eq!(got, reference, "row {i}, height {height}, ({x}, {offset})");
                    assert!(probes <= 3);
                }
            }
        }
    }
}

#[test]
fn move_the_port_not_the_compact_rows() {
    let rows = rows(20_000, 28.);
    let run = RowRun::compile(&rows).unwrap();
    let viewport = Rect {
        width: 110.,
        height: 80.,
        ..Rect::default()
    };
    for scroll in [7.25, 320_007.25, 639_945.25] {
        // Independent scalar oracle: install individually shifted and clipped sites.
        let visible = rows
            .iter()
            .filter_map(|h| {
                let y = h.rect.y - scroll;
                Some(Hit {
                    rect: Rect { y, ..h.rect }.intersection(viewport)?,
                    origin: [h.origin[0], y],
                    ..*h
                })
            })
            .collect();
        let frame = HitFrame {
            base: Arc::new(Hits {
                items: Buffer::Build(visible),
                ..Hits::default()
            }),
            ..HitFrame::default()
        };
        for y in [0., 0.25, 22.25, 24., 26.25, 79.75] {
            let mut probes = 0;
            let signature = |l: Listener| (l.key, l.id, l.actions, l.local);
            assert_eq!(
                run.at(5., y + scroll, &mut probes).map(signature),
                frame.listener_at(viewport, 5., y).map(signature)
            );
            assert!(probes <= 3);
        }
    }
}

#[test]
fn nonuniform_or_interrupted_stream_is_not_a_uniform_run() {
    let mut items = rows(4, 28.);
    let row = items[2];
    for changed in [
        Hit {
            rect: Rect {
                y: row.rect.y + 0.25,
                ..row.rect
            },
            origin: [row.origin[0], row.origin[1] + 0.25],
            ..row
        },
        Hit {
            kind: HitKind::Escape,
            ..row
        },
        Hit {
            scope: HitScope {
                mask: 1,
                ..row.scope
            },
            ..row
        },
        Hit {
            actions: Actions::default(),
            ..row
        },
        Hit {
            origin: [0.; 2],
            ..row
        },
    ] {
        items[2] = changed;
        assert!(RowRun::compile(&items).is_none());
    }
    assert!(RowRun::compile(&rows(4, 33.)).is_none());
}

#[test]
#[cfg(target_arch = "x86_64")]
fn retained_hit_storage_strides() {
    // Strides only: these are not allocator, reservation, or RSS figures.
    let sizes = [
        size_of::<Hit>(),
        size_of::<Option<HitSite>>(),
        size_of::<Composition>(),
        size_of::<ProjectionSlot>(),
    ];
    eprintln!(
        "Hit, optional compose site, general Composition, ProjectionSlot (bytes): {sizes:?}; draw-only composition {} B",
        size_of::<DrawPart>()
    );
    assert!(size_of::<DrawPart>() < size_of::<Composition>());
    assert!(size_of::<Composition>() <= 344); // no larger general fallback
    for (actual, old) in sizes.into_iter().zip([96, 96, 400, 840]) {
        assert!(actual < old);
    }
}
