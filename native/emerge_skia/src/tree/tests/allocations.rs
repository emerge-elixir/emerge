//! Process isolation matters: Skia calls malloc outside Rust's GlobalAlloc.
use super::*;
use std::{ffi::CStr, hint::black_box, process::Command};
pub(in crate::tree) struct Counter {
    start: extern "C" fn(),
    requested: extern "C" fn() -> u64,
    pub(in crate::tree) fail_next_reserve: extern "C" fn(),
    stop: extern "C" fn(*mut u64),
}
impl Counter {
    fn load() -> Self {
        fn symbol(name: &CStr) -> *mut libc::c_void {
            let p = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
            assert!(!p.is_null(), "interposer not loaded");
            p
        }
        // Both symbols are defined with these C signatures in heap_calls.c.
        unsafe {
            Self {
                start: std::mem::transmute::<*mut libc::c_void, extern "C" fn()>(symbol(
                    c"emerge_heap_start",
                )),
                requested: std::mem::transmute::<*mut libc::c_void, extern "C" fn() -> u64>(
                    symbol(c"emerge_heap_requested"),
                ),
                fail_next_reserve: std::mem::transmute::<*mut libc::c_void, extern "C" fn()>(
                    symbol(c"emerge_fail_next_reserve"),
                ),
                stop: std::mem::transmute::<*mut libc::c_void, extern "C" fn(*mut u64)>(symbol(
                    c"emerge_heap_stop",
                )),
            }
        }
    }
    fn measure<T>(&self, f: impl FnOnce() -> T) -> (T, [u64; 3]) {
        let mut c = [0; 3];
        (self.start)();
        let value = f();
        (self.stop)(c.as_mut_ptr());
        (value, c)
    }
    pub(in crate::tree) fn count(&self, f: impl FnOnce()) -> [u64; 3] {
        self.measure(f).1
    }
    pub(in crate::tree) fn zero<T>(&self, operation: &str, f: impl FnOnce() -> T) -> T {
        let (value, calls) = self.measure(f);
        assert_eq!(
            calls, [0; 3],
            "{operation}: allocations/reallocations/frees"
        );
        value
    }
}
fn scroll_projection(c: &Counter) {
    use nearby::mounted;
    let port = |v: f64| {
        block(&[
            px(1, 100.),
            px(2, 60.),
            vec![7, 1],
            vec![8, 1],
            vec![40, 1],
            [86, 0].into_iter().chain(v.to_be_bytes()).collect(),
            [13, 0].into_iter().chain(8f64.to_be_bytes()).collect(),
        ])
    };
    let card = |id| {
        node(
            id,
            4,
            block(&[px(1, 180.), px(2, 40.), color([10, 20, 30]), vec![40, 1]]),
            &[],
        )
    };
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 3, port(0.), &[2, 3, 4]),
            card(2),
            mounted(card(3), &[(4, 5)]),
            card(4),
            card(5),
        ]))
        .unwrap();
    c.zero(
        "both scroll tracks, content mask, escaping panel and installed hit",
        || {
            r.settle(180., 170., 1.).unwrap();
            r.install();
            assert_eq!(r.hit_at(10., 20.), Some((2, 10., 20.)));
        },
    );
    for (f, id, y) in [(1., 4, 0.), (0.5, 3, 10.), (0., 2, 20.)] {
        let edit = set(1, 3, port(f));
        c.zero(
            "fitting scroll edit through packing and installed hit",
            || {
                r.tree.patch(&edit).unwrap();
                r.settle(180., 170., 1.).unwrap();
                r.install();
                // The mounted panel covers card 4 at the bottom endpoint.
                let id = if f == 1. { 5 } else { id };
                assert_eq!(r.hit_at(10., 20.), Some((id, 10., y)));
            },
        );
    }
}
fn scroll_visual_samples(c: &Counter) {
    use std::time::{Duration, Instant};
    // Bounce + timed thumb and track, zero hold, 120ms fade, both axes.
    let attrs = block(&[
        px(1, 60.),
        px(2, 60.),
        vec![7, 1],
        vec![8, 1],
        vec![89, 1, 30, 1, 0, 0, 0, 120, 1, 1],
    ]);
    let bytes = upload(&[
        node(1, 4, attrs, &[2]),
        node(2, 4, block(&[px(1, 180.), px(2, 180.), vec![40, 1]]), &[]),
    ]);
    let mut t = Tree::for_session(0);
    Publisher::new(0).apply(&bytes, 1.).unwrap().install(&mut t);
    t.refresh(60., 60., 1.).unwrap();
    let idle = t.seal().unwrap();
    let k = t.elements.ids[&1];
    let key = Attachment(k, t.elements.slots[k].attachment);
    let v = t.layers.scroll.view(k);
    let mut u = scroll::Update::default();
    u.visual = Some(scroll::VisualInput {
        epochs: v.axes.map(|p| p.epoch),
        version: v.visual_epoch,
        held: Some(false),
        elastic: Some(scroll::Elastic {
            offset: [16., 20.],
            velocity: Some([10., 30.]),
        }),
    });
    let frame = |t: &mut Tree| {
        t.refresh(60., 60., 1.).unwrap();
        t.seal().unwrap()
    };
    c.zero(
        "active-key insertion, spring, fade and idle with five readers",
        || {
            assert!(t.scroll_input(key, u));
            let now = Instant::now();
            let dt = Duration::from_millis(8);
            let first = frame(&mut t);
            let poses = [16, 1300, 1360].map(|ms| {
                assert!(t.sample_scroll(now + Duration::from_millis(ms), dt).0);
                frame(&mut t)
            });
            assert!((127..=128).contains(&poses[2].hits.scroll_port(key).unwrap().view.activity));
            assert_eq!(idle.hits.scroll_port(key).unwrap().view.activity, 0);
            assert_eq!(
                first.hits.scroll_port(key).unwrap().view.elastic,
                [16., 20.]
            );
            drop(poses);
            assert_eq!(
                t.sample_scroll(now + Duration::from_secs(2), dt),
                (true, None)
            );
            let end = frame(&mut t);
            assert_eq!(end.hits.scroll_port(key).unwrap().view.activity, 0);
        },
    );
}
fn scroll_anchor(c: &Counter) {
    let bytes = scrolling::anchors::corner_scene();
    let mut detached = Tree::default();
    detached.upload(&bytes).unwrap();
    let mut live = Tree::for_session(0);
    Publisher::new(0)
        .apply(&bytes, 1.)
        .unwrap()
        .install(&mut live);
    for (i, offset) in [0., 6., 6.25, 8., 0., 6.25].into_iter().enumerate() {
        c.zero(
            "rounded anchor hide, first exposure and return on both ingresses",
            || {
                for t in [&mut detached, &mut live] {
                    if i != 0 {
                        scrolling::recordings::move_to(t, 2, offset, i as u64);
                    }
                    t.refresh(80., 80., 1.).unwrap();
                    let s = t.seal().unwrap();
                    assert_eq!(
                        s.hits.target_at(s.viewport, 2., 46.).unwrap().1,
                        if offset > 6. { 6 } else { 8 }
                    );
                    if i >= 3 {
                        assert_eq!(t.output.recorded(), [0; 2]);
                    }
                }
            },
        );
    }
}
// Selection is scratch on the layout owner. Growing a workspace is allowed
// only before acceptance, never on first projection or on fallback to all rows.
fn long_scroll_window(c: &Counter) {
    let n = 1024;
    let bytes = scrolling::visibility::list(n, false, false, true);
    let mut r = Raster::default();
    r.tree.upload(&bytes).unwrap();
    let mut writer = Publisher::new(0);
    let mut live = Tree::for_session(0);
    writer.apply(&bytes, 1.).unwrap().install(&mut live);
    let range = (n - 4) as f64 * 20.;
    for (i, (pos, records)) in [
        (0., 4),
        (1. / range, 1),
        (2. / range, 0),
        (1., 4),
        (0.5, 4),
        (0., 0),
    ]
    .into_iter()
    .enumerate()
    {
        c.zero(
            "reserved first demand, warm translation, far seek and revisit on both admission paths",
            || {
                for t in [&mut r.tree, &mut live] {
                    if i != 0 {
                        assert!(scrolling::set_input(t, 1, [0., pos], i as u64, None));
                    }
                    t.refresh(100., 80., 1.).unwrap();
                    assert_eq!(t.output.packed_children, [0; 2]);
                    assert_eq!(t.output.recorded(), [records; 2]);
                    if records == 0 {
                        assert_eq!(t.output.assembly().1, [0; 3]);
                    }
                    let s = t.seal().unwrap();
                    assert_eq!(
                        s.hits.target_at(s.viewport, 5., 5.).unwrap().1,
                        10 + ((n - 4) as f64 * pos) as u64
                    );
                }
            },
        );
    }
    let all = (10..10 + n).filter(|i| i % 2 == 1).map(|id| {
        attr_record(
            id,
            4,
            block(&[
                px(1, 100.),
                px(2, 20.),
                number(32, -20. * (id - 10) as f64),
                color([0, 0, 255]),
                vec![40, 1],
            ]),
        )
    });
    let order = edges(1, 3, &(10..10 + n).collect::<Vec<_>>());
    let edits = patch(1, 1, &std::iter::once(order).chain(all).collect::<Vec<_>>());
    r.tree.patch(&edits).unwrap();
    writer.apply(&edits, 1.).unwrap().install(&mut live);
    for t in [&mut r.tree, &mut live] {
        c.zero(
            "refit, save alternating disjoint runs, pack in original order",
            || {
                t.refresh(100., 80., 1.).unwrap();
                let s = t.seal().unwrap();
                assert_eq!(s.hits.target_at(s.viewport, 5., 5.).unwrap().1, n + 9);
            },
        );
    }
    let before = r.tree.encode();
    let grow = at(scrolling::visibility::list(4096, false, false, true), 1);
    (c.fail_next_reserve)();
    assert!(r.tree.patch(&grow).is_err());
    assert_eq!(r.tree.encode(), before);
}
fn pruned_draw_window(c: &Counter) {
    let mut framed = Tree::for_session(0);
    Publisher::new(0)
        .apply_at(&scrolling::framed::fixture(512), 1., Some(176.))
        .unwrap()
        .install(&mut framed);
    assert!(framed.layers.parts.is_framed());
    c.zero(
        "responsive header, variable row heights and five disjoint scroll readers",
        || {
            let pins: [paint::Scene; 5] = std::array::from_fn(|i| {
                if i != 0 {
                    scrolling::recordings::move_to(&mut framed, 5, 3200. * i as f64, i as u64);
                }
                framed.refresh(320., 176., 1.).unwrap();
                framed.seal().unwrap()
            });
            for p in &pins {
                assert_eq!(p.hits.listener_at(p.viewport, 8., 8.).unwrap().id, 3);
            }
        },
    );
    // No strikes to create: the first real display-scale walk must fit the
    // live domain-only scratch without allocating edit stacks or a hash table.
    let mut boxes = Tree::for_session(0);
    let wire = scrolling::hit_storage::document(512, false, true, true);
    Publisher::new(0)
        .apply(&wire, 1.)
        .unwrap()
        .install(&mut boxes);
    c.zero("first live domain-only scale rebase", || {
        boxes.prepare_display(2.).unwrap()
    });
    #[cfg(all(target_arch = "x86_64", target_env = "gnu", target_os = "linux"))]
    {
        let ids = &mut boxes.elements.ids;
        let n = ids.len() as u64;
        assert!(ids.capacity() >= 2 * ids.len());
        let key = boxes.root.unwrap();
        ids.clear();
        ids.extend((1..=n).map(|id| (id, key)));
        c.zero("full live ID turnover at a fitting owner extent", || {
            for round in 0..16 {
                for old in (round * n + 1)..=((round + 1) * n) {
                    let k = ids.remove(&old).unwrap();
                    ids.insert(old + n, k);
                }
            }
        });
    }

    let (mut live, _) = scrolling::hit_storage::sparse_live_rows(1024);
    assert!(live.output.draw_demand().records < 64);
    assert!(live.layers.parts.compact());
    c.zero(
        "first pooled measure and disjoint COW draw windows with an old reader",
        || {
            live.refresh(100., 80., 1.).unwrap();
            let old = live.seal().unwrap();
            for (i, y) in [2000., 16000., 0.].into_iter().enumerate() {
                scrolling::recordings::move_to(&mut live, 1, y, i as u64 + 1);
                live.refresh(100., 80., 1.).unwrap();
                let new = live.seal().unwrap();
                assert_eq!(
                    new.hits.target_at(new.viewport, 5., 5.).unwrap().1,
                    2 + 3 * ((5 + y as u64) / 32)
                );
            }
            assert_eq!(old.hits.target_at(old.viewport, 5., 5.).unwrap().1, 2);
        },
    );
}
// Admission may provision a workspace. First exposure, publishing all its
// readers, refusing a sixth (second for raster), and retrying may not grow it.
fn pinned_scroll_bindings(c: &Counter) {
    let bytes = scrolling::visibility::list(32, false, false, true);
    let mut live = Tree::for_session(0);
    Publisher::new(0)
        .apply(&bytes, 1.)
        .unwrap()
        .install(&mut live);
    let mut detached = Tree::default();
    detached.upload(&bytes).unwrap();
    for (t, readers) in [(&mut detached, 1), (&mut live, 5)] {
        c.zero(
            "pin every reserved scroll generation, refuse, release and retry",
            || {
                let mut pins: [Option<paint::Scene>; 5] = Default::default();
                for (i, slot) in pins[..readers].iter_mut().enumerate() {
                    if i != 0 {
                        scrolling::recordings::move_to(t, 1, i as f64, i as u64);
                    }
                    t.refresh(100., 80., 1.).unwrap();
                    *slot = Some(t.seal().unwrap());
                }
                scrolling::recordings::move_to(t, 1, 280., readers as u64);
                t.layout(100., 80., 1.).unwrap();
                assert!(!t.collect_if_available());
                assert!(t.seal().is_none());
                let start = pins[0].as_ref().unwrap();
                assert_eq!(start.hits.target_at(start.viewport, 5., 5.).unwrap().1, 10);
                pins[readers - 1] = None;
                assert!(t.collect_if_available());
                let ready = t.seal().unwrap();
                assert_eq!(ready.hits.target_at(ready.viewport, 5., 5.).unwrap().1, 24);
            },
        );
    }
}
fn reserved_focus_order(c: &Counter) {
    let ids = (2..514).collect::<Vec<_>>();
    let attrs = block(&[px(1, 50.), px(2, 20.), vec![61, 1]]);
    let bytes = upload(
        &std::iter::once(node(
            1,
            3,
            block(&[px(1, 60.), px(2, 40.), vec![7, 1]]),
            &ids,
        ))
        .chain(ids.iter().map(|&id| node(id, 4, attrs.clone(), &[])))
        .collect::<Vec<_>>(),
    );
    let mut live = Tree::for_session(0);
    Publisher::new(0)
        .apply(&bytes, 1.)
        .unwrap()
        .install(&mut live);
    let mut detached = Tree::default();
    detached.upload(&bytes).unwrap();
    for t in [&mut detached, &mut live] {
        c.zero(
            "first focus order, hidden stop and release/reuse after a far jump",
            || {
                t.refresh(60., 40., 1.).unwrap();
                let front = t.seal().unwrap();
                let nav = front.navigation.as_ref().unwrap();
                assert_eq!(nav.tab(None, true).unwrap().id, 513);
                drop(front);
                assert!(scrolling::set_input(t, 1, [0., 1.], 1, None));
                t.refresh(60., 40., 1.).unwrap();
                let end = t.seal().unwrap();
                assert_eq!(end.hits.listener_at(end.viewport, 5., 25.).unwrap().id, 513);
            },
        );
    }
}
fn nearby_bands(c: &Counter) {
    use nearby::mounted;
    let n = MAX_DEPTH as u64 + 1;
    let refs = (2..=n).map(|id| (6, id)).collect::<Vec<_>>();
    let attrs = |id| block(&[px(1, 20.), px(2, 20.), color([id as u8, 0, 0]), vec![40, 1]]);
    let root = block(&[
        px(1, 20.),
        px(2, 20.),
        number(35, 0.5),
        vec![77, 1],
        number(33, 5.),
    ]);
    let mut r = Raster::default();
    let full = upload(
        &std::iter::once(mounted(node(1, 4, root, &[]), &refs))
            .chain((2..=n).map(|id| node(id, 4, attrs(id), &[])))
            .collect::<Vec<_>>(),
    );
    r.tree.upload(&full).unwrap();
    c.zero(
        "first Nearby bands, group, opted-in plane and installed inverse hit",
        || {
            r.settle(180., 170., 1.).unwrap();
            r.install();
            assert_eq!(r.hit_at(10., 10.).unwrap().0, n);
        },
    );
    let root_order = |refs: &[(u8, u64)]| patch(1, 1, &[mounted(edges(1, 4, &[]), refs)]);
    let reverse = refs.iter().copied().rev().collect::<Vec<_>>();
    let deep = patch(
        1,
        1,
        &(1..=n)
            .map(|id| {
                if id < n {
                    mounted(edges(id, 4, &[]), &[(6, id + 1)])
                } else {
                    edges(id, 4, &[])
                }
            })
            .collect::<Vec<_>>(),
    );
    let wide = patch(
        1,
        1,
        &std::iter::once(mounted(edges(1, 4, &[]), &refs))
            .chain((2..=n).map(|id| edges(id, 4, &[])))
            .collect::<Vec<_>>(),
    );
    let role = patch(1, 1, &[mounted(edges(1, 4, &[n]), &refs[..refs.len() - 1])]);
    let append = patch(
        1,
        1,
        &[mounted(edges(1, 4, &[]), &refs), node(n, 4, attrs(n), &[])],
    );
    for (edit, winner) in [
        (root_order(&reverse), 2),
        (deep, n),
        (wide, n),
        (role, n - 1),
        (root_order(&refs), n),
        (patch(n, 0, &[]), n - 1),
        (append, n),
    ] {
        c.zero(
            "fitting Nearby reorder, depth change, role change or remount through installed hit",
            || {
                r.tree.patch(&edit).unwrap();
                r.settle(180., 170., 1.).unwrap();
                r.install();
                assert_eq!(r.hit_at(10., 10.).unwrap().0, winner);
            },
        );
    }
    draw(&mut r);
    let before = r.tree.encode();
    let installed = r.pixels().to_vec();
    let refs = (2..3002).map(|id| (6, id)).collect::<Vec<_>>();
    let growth = patch(
        1,
        1,
        &std::iter::once(mounted(edges(1, 4, &[]), &refs))
            .chain((n + 1..3002).map(|id| node(id, 4, attrs(id), &[])))
            .collect::<Vec<_>>(),
    );
    (c.fail_next_reserve)();
    assert!(r.tree.patch(&growth).is_err());
    assert_eq!(r.tree.encode(), before);
    assert!(r.pixels() == installed);
    assert_eq!(r.hit_at(10., 10.).unwrap().0, n);
}
fn nearby_layout(c: &Counter) {
    use nearby::mounted;
    let mut r = Raster::default();
    let mut live = Tree::for_session(0);
    let mut publisher = Publisher::new(0);
    let panel = node(4, 4, nearby::chip(12., 10., [0, 255, 0], true), &[]);
    let initial = upload(&[
        node(1, 3, block(&[px(1, 70.)]), &[2, 4]),
        node(2, 4, block(&[px(1, 20.), px(2, 20.)]), &[3]),
        node(3, 6, block(&[]), &[]),
        panel,
    ]);
    let attach = patch(
        1,
        1,
        &[edges(1, 3, &[2]), mounted(edges(2, 4, &[3]), &[(3, 4)])],
    );
    for (wire, x, y) in [(&initial, 2., 22.), (&attach, 22., 2.)] {
        r.tree.patch(wire).unwrap();
        publisher.apply(wire, 1.).unwrap().install(&mut live);
        c.zero(
            "first mount, new rank storage with unchanged key count",
            || {
                r.settle(180., 170., 1.).unwrap();
                r.install();
                assert_eq!(r.hit_at(x, y), Some((4, 2., 2.)));
                live.refresh(180., 170., 1.).unwrap();
            },
        );
        let f = live.seal().unwrap();
        assert_eq!(f.hits.target_at(f.viewport, x, y).unwrap().1, 4);
    }
    let mut r = Raster::default();
    let children = (3..1027).collect::<Vec<_>>();
    let full = upload(
        &[
            vec![
                mounted(node(1, 4, block(&[]), &[]), &[(6, 2)]),
                node(2, 3, block(&[]), &children),
            ],
            children
                .iter()
                .map(|&n| node(n, 4, block(&[px(1, 10.), px(2, 1.), vec![40, 1]]), &[]))
                .collect(),
        ]
        .concat(),
    );
    r.tree.upload(&full).unwrap();
    c.zero(
        "one pending key per ordinary descendant under a single mount",
        || {
            r.settle(180., 170., 1.).unwrap();
            r.install();
            assert_eq!(r.hit_at(1., 0.5), Some((3, 1., 0.5)));
        },
    );
    let mut r = Raster::default();
    let art = |n| {
        node(
            n,
            4,
            block(&[vec![1, 0], px(2, 12.), vec![40, 1], color([0, 255, 0])]),
            &[],
        )
    };
    let header = |w| prose::host(w, 1);
    r.tree
        .upload(&upload(&[
            node(1, 7, header(110.), &[2, 5]),
            mounted(node(2, 4, prose::wrapper(100), &[3]), &[(1, 4), (4, 7)]),
            node(3, 5, text("AAA BBB C DDDD EEEE F"), &[]),
            art(4),
            mounted(
                node(5, 4, block(&[px(1, 12.), px(2, 12.), vec![5, 0]]), &[]),
                &[(6, 6)],
            ),
            art(6),
            art(7),
        ]))
        .unwrap();
    for (w, i) in [110., 60., 110.].into_iter().zip(0..) {
        let edit = set(1, 7, header(w));
        c.zero(
            "first reserved inline draw, behind and float, rewrap and installed panel hit",
            || {
                if i != 0 {
                    r.tree.patch(&edit).unwrap();
                }
                r.settle(180., 170., 1.).unwrap();
                r.install();
                let f = bounds(&r, 7);
                let (id, x, y) = r.hit_at(f.x + f.width - 2., f.y + 2.).unwrap();
                assert_eq!((id, y), (7, 2.));
                assert!((x - f64::from(f.width - 2.)).abs() < 0.001);
                assert_eq!(r.tree.output.mounted_visits, [3, 3]);
            },
        );
    }
}
// No lexical words at all: the inline anchor may have zero area, but
// it and a float can still export overlapping panels in declaration order.
fn empty_exporters(c: &Counter) {
    use nearby::{chip, mounted};
    let full = upload(&[
        node(1, 7, prose::host(72., 0), &[2, 4]),
        mounted(node(2, 4, block(&[]), &[3]), &[(6, 5)]),
        node(3, 5, text(""), &[]),
        mounted(
            node(4, 4, block(&[px(1, 10.), px(2, 8.), vec![5, 0]]), &[]),
            &[(6, 6)],
        ),
        node(5, 4, chip(60., 12., [255, 0, 0], true), &[]),
        node(6, 4, chip(60., 12., [0, 0, 255], true), &[]),
    ]);
    let mut r = Raster::default();
    let mut live = Tree::for_session(0);
    Publisher::new(0)
        .apply(&full, 1.)
        .unwrap()
        .install(&mut live);
    r.tree.upload(&full).unwrap();
    c.zero(
        "float and empty inline releases in both first reserved workspaces",
        || {
            r.settle(180., 170., 1.).unwrap();
            r.install();
            assert_eq!(r.hit_at(30., 5.).unwrap().0, 6);
            live.refresh(180., 170., 1.).unwrap();
            assert_eq!(live.output.mounted_visits, [2, 2]);
        },
    );
    let frame = live.seal().unwrap();
    assert_eq!(frame.hits.target_at(frame.viewport, 30., 5.).unwrap().1, 6);
}
fn nested_transforms(c: &Counter) {
    let mut r = Raster::default();
    let host = |angle| block(&[px(1, 100.), px(2, 120.), number(79, angle)]);
    let span = |tag, angle| {
        block(&[
            number(tag, angle),
            number(34, -1.),
            number(35, 0.5),
            color([255, 0, 0]),
            vec![40, 1],
        ])
    };
    let peer = |align| block(&[text("I")[2..].to_vec(), vec![6, align], vec![40, 1]]);
    let source = |angle| {
        let t = text("AAA BBB CCC DDD EEE FFF");
        block(&[
            t[2..].to_vec(),
            number(33, angle),
            number(35, 0.75),
            vec![40, 1],
        ])
    };
    r.tree
        .upload(&upload(&[
            node(1, 4, host(0.), &[2]),
            node(2, 7, prose::host(52., 1), &[5, 3]),
            node(3, 4, span(33, 0.), &[4]),
            node(4, 5, source(0.), &[]),
            node(5, 5, peer(1), &[]),
        ]))
        .unwrap();
    c.zero("first layout and span scopes after reservation", || {
        r.settle(180., 170., 1.).unwrap();
    });
    r.install();
    for edit in [
        set(1, 4, host(90.)),
        set(3, 4, span(79, 45.)),
        set(5, 5, peer(2)),
        set(4, 5, source(-30.)),
        set(3, 4, span(33, 45.)),
        set(3, 4, span(33, 0.)),
        set(1, 4, host(0.)),
    ] {
        c.zero(
            "fitting nested transforms through prepared group, continuations and inverse hits",
            || {
                r.tree.patch(&edit).unwrap();
                r.settle(180., 170., 1.).unwrap();
            },
        );
        r.install();
    }
}
fn paragraphs(c: &Counter) {
    let mut r = Raster::default();
    let sentence = "AAA BBB \u{200b} C ".repeat(120);
    r.tree.upload(&prose::doc(&sentence, 64.)).unwrap();
    c.zero(
        "first paragraph from reserved inputs to glyphs, rules, gradient and hits",
        || {
            r.settle(180., 170., 1.).unwrap();
        },
    );
    r.install();
    for patch in [
        set(1, 7, prose::host(110., 1)),
        set(2, 4, prose::wrapper(180)),
        set(3, 5, text(&sentence.replace("AAA", "BBB"))),
        set(1, 7, prose::host(64., 0)),
    ] {
        c.zero(
            "fitting paragraph replacement through prepared draw and hit inputs",
            || {
                r.tree.patch(&patch).unwrap();
                r.settle(180., 170., 1.).unwrap();
            },
        );
        r.install();
    }
    let before = r.tree.encode();
    let too_large = set(3, 5, text(&"plus ".repeat(8_000)));
    (c.fail_next_reserve)();
    assert!(r.tree.patch(&too_large).is_err());
    assert_eq!(r.tree.encode(), before);
}
fn documents(c: &Counter) {
    let mut r = Raster::default();
    r.tree.upload(&document::story()).unwrap();
    c.zero("first document after reservation", || {
        r.settle(180., 170., 1.).unwrap();
    });
    r.install();
    for edit in [
        set(2, 4, document::margin(2, 30., 72.)),
        order(1, 8, &[3, 2, 5, 8]),
        set(7, 5, text("BB AA")),
        order(1, 8, &[2, 3, 5, 8]),
        set(2, 4, document::margin(0, 30., 70.)),
    ] {
        c.zero("fitting document change through draw and hits", || {
            r.tree.patch(&edit).unwrap();
            r.settle(180., 170., 1.).unwrap();
        });
        r.install();
    }
    let accepted = r.tree.encode();
    let bigger = set(7, 5, text(&"big ".repeat(1000)));
    (c.fail_next_reserve)();
    assert!(r.tree.patch(&bigger).is_err());
    assert_eq!(r.tree.encode(), accepted);

    // Reserve sides for all residents, not just the number of paragraphs or
    // float sides seen at first layout. No paragraph or glyph is needed here.
    let ids: Vec<_> = (2..2050).collect();
    let nodes = std::iter::once(node(1, 8, block(&[px(1, 98.)]), &ids))
        .chain(
            ids.iter()
                .map(|&id| node(id, 4, document::margin(0, 9., 1.), &[])),
        )
        .collect::<Vec<_>>();
    let mut wide = Raster::default();
    wide.tree.upload(&upload(&nodes)).unwrap();
    c.zero("2048 same-side floats after reservation", || {
        wide.settle(180., 170., 1.).unwrap();
    });
    wide.install();
    let reverse = order(1, 8, &ids.into_iter().rev().collect::<Vec<_>>());
    c.zero(
        "reverse document floats without a second child order",
        || {
            wide.tree.patch(&reverse).unwrap();
            wide.settle(180., 170., 1.).unwrap();
        },
    );
}
fn text_alignment(c: &Counter) {
    let ids: Vec<_> = (2..10_002).collect();
    let labels = std::iter::once(node(1, 3, text_align::host(Some(1)), &ids))
        .chain(
            ids.iter()
                .map(|&id| node(id, 5, text_align::label(None), &[])),
        )
        .collect::<Vec<_>>();
    for (doc, id, tag, attrs) in [
        (
            text_align::line(),
            1,
            4,
            text_align::host as fn(Option<u8>) -> Bytes,
        ),
        (
            text_align::packed(vec![1, 4, 1, 0]),
            3,
            5,
            text_align::label,
        ),
        (upload(&labels), 1, 3, text_align::host),
    ] {
        let mut r = Raster::default();
        r.tree.upload(&doc).unwrap();
        r.tree.patch(&set(id, tag, attrs(Some(1)))).unwrap();
        c.zero("first aligned-text layout after reservation", || {
            r.settle(180., 170., 1.).unwrap();
        });
        for mode in [Some(2), Some(0), Some(1), None] {
            let edit = set(id, tag, attrs(mode));
            c.zero("fitting text alignment through draw and hit inputs", || {
                r.tree.patch(&edit).unwrap();
                r.settle(180., 170., 1.).unwrap();
            });
        }
        assert_eq!(r.tree.layers.text.shapes, 1);
    }
}
fn alignment_zones(c: &Counter) {
    for (kind, axis, n, even) in [
        (1, 1, 10_000, false),
        (1, 1, 10_000, true),
        (3, 2, 12, false),
        (3, 2, 10_000, true),
        (2, 1, 16, false),
        (2, 1, 10_000, true),
        (14, 2, 16, false),
        (14, 2, 10_000, true),
    ] {
        let ids: Vec<_> = (2..n + 2).collect();
        let host = |extent, z, on| {
            let mut fields = vec![
                px(axis, extent),
                px(3 - axis, 40.),
                number(4, 2.),
                vec![4 + axis, z],
            ];
            if on {
                fields.push(vec![37, 1]);
            }
            block(&fields)
        };
        let item = |z| {
            block(&[
                if even && z == 1 {
                    nested::range(axis, 1., 3., 2.)
                } else {
                    px(axis, 2.)
                },
                px(3 - axis, 4.),
                vec![4 + axis, z],
                color([255, 0, 0]),
                vec![40, 1],
            ])
        };
        let extent = if even && matches!(kind, 1 | 3) {
            48_000.
        } else {
            60.
        };
        let nodes = std::iter::once(node(1, kind, host(extent, 2, even), &ids))
            .chain(ids.iter().map(|&id| node(id, 4, item((id % 3) as u8), &[])))
            .collect::<Vec<_>>();
        let mut r = Raster::default();
        r.tree.upload(&upload(&nodes)).unwrap();
        c.zero("first aligned groups after reservation", || {
            r.settle(100., 100., 1.).unwrap();
        });
        for edit in [
            set(2, 4, item(0)),
            set(1, kind, host(extent, 1, even)), // the root has no placing parent
            set(1, kind, host(extent, 1, false)),
            set(1, kind, host(extent - 3., 1, even)),
            set(2, 4, item(1)),
            set(2, 4, item(2)),
        ] {
            c.zero(
                "fitting zone edit through prepared draw and hit inputs",
                || {
                    r.tree.patch(&edit).unwrap();
                    r.settle(100., 100., 1.).unwrap();
                },
            );
        }
    }
}
fn weighted_splits(c: &Counter) {
    for axis in [1, 2] {
        let mut r = Raster::default();
        r.tree
            .upload(&weighted::pair(axis, weighted::weight(axis, 2.)))
            .unwrap();
        c.zero("first weighted split after reservation", || {
            assert!(r.settle(180., 170., 1.).unwrap());
        });
        draw(&mut r);
        let add = patch(
            1,
            1,
            &[
                edges(1, weighted::host(axis), &[2, 5, 3]),
                node(5, 4, block(&[weighted::weight(axis, f64::MAX)]), &[]),
            ],
        );
        for p in [
            weighted::edit(axis, 3, 1.),
            weighted::edit(axis, 3, 2.),
            weighted::edit(axis, 2, 0.5),
            weighted::edit(axis, 2, f64::MAX),
            weighted::edit(axis, 3, f64::MAX),
            add,
            patch(5, 0, &[]),
        ] {
            c.zero(
                "fitting weighted edit through prepared paint/hit inputs",
                || {
                    r.tree.patch(&p).unwrap();
                    assert!(r.settle(180., 170., 1.).unwrap());
                },
            );
            draw(&mut r);
        }
        let (x, y) = if axis == 1 { (55., 5.) } else { (5., 55.) };
        let visible = r.pixels().to_vec();
        r.tree.patch(&weighted::edit(axis, 3, 1.)).unwrap();
        let pending = r.tree.encode();
        let over = set(4, 5, text(&"W".repeat(512)));
        (c.fail_next_reserve)();
        assert_eq!(
            r.tree.patch(&over).unwrap_err(),
            "tree workspace capacity exceeded"
        );
        assert_eq!(r.tree.encode(), pending);
        assert_eq!(r.pixels(), visible);
        assert_eq!(r.target_at(x, y).unwrap().1, 3);
        c.zero("first weighted split after refused growth", || {
            assert!(r.settle(180., 170., 1.).unwrap());
        });
        draw(&mut r);
        assert_eq!(r.target_at(x, y).unwrap().1, 2);
    }
}

fn nested_splits(c: &Counter) {
    for axis in [1, 2] {
        let mut r = Raster::default();
        let edit = |l| set(3, 4, weighted::panel(axis, 3, l));
        r.tree
            .upload(&weighted::pair(axis, nested::deep(axis, 64, true)))
            .unwrap();
        c.zero("first nested split after reservation", || {
            r.settle(180., 170., 1.).unwrap();
        });
        draw(&mut r);
        for p in [
            edit(nested::deep(axis, 64, false)),
            edit(nested::range(axis, 10., 30., 0.5)),
            edit(nested::range(axis, 60., 80., 3.)),
        ] {
            c.zero("fitting nested expression through paint/hit inputs", || {
                r.tree.patch(&p).unwrap();
                r.settle(180., 170., 1.).unwrap();
            });
            draw(&mut r);
        }
        r.tree
            .patch(&edit(nested::range(axis, 5., 9., 1.)))
            .unwrap();
        let pending = r.tree.encode();
        let over = set(4, 5, text(&"W".repeat(512)));
        (c.fail_next_reserve)();
        assert_eq!(
            r.tree.patch(&over).unwrap_err(),
            "tree workspace capacity exceeded"
        );
        assert_eq!(r.tree.encode(), pending);
        c.zero("pending nested split after refused growth", || {
            r.settle(180., 170., 1.).unwrap();
        });
        assert_eq!(weighted::span(&r, axis, 3), (81., 9.));
    }
}

fn mixed_splits(c: &Counter) {
    for axis in [1, 2] {
        let mut r = Raster::default();
        let switch = |n| [vec![axis, 5, 4], number(3, 3.), number(2, n), vec![4, 1, 0]].concat();
        r.tree
            .upload(&content_bounds::doc(axis, switch(30.), 20.))
            .unwrap();
        c.zero("first mixed split", || {
            r.settle(180., 170., 1.).unwrap();
        });
        draw(&mut r);
        for (policy, demand, expected) in [
            (switch(50.), 80., 80.),
            (vec![axis, 4, 1, 0], 180., 120.),
            (vec![axis, 5, 1, 0], 180., 180.),
        ] {
            let update = set(2, 4, weighted::panel(axis, 2, policy));
            let child = set(4, 6, weighted::size(axis, px(axis, demand)));
            c.zero(
                "fitting mixed policy and demand through prepared paint/hit inputs",
                || {
                    r.tree.patch(&update).unwrap();
                    r.tree.patch(&child).unwrap();
                    r.settle(180., 170., 1.).unwrap();
                },
            );
            assert_eq!(weighted::span(&r, axis, 2).1, expected);
            draw(&mut r);
        }
        r.tree
            .patch(&set(2, 4, weighted::panel(axis, 2, switch(30.))))
            .unwrap();
        let pending = r.tree.encode();
        let over = set(5, 5, text(&"W".repeat(512)));
        (c.fail_next_reserve)();
        assert_eq!(
            r.tree.patch(&over).unwrap_err(),
            "tree workspace capacity exceeded"
        );
        assert_eq!(r.tree.encode(), pending);
        c.zero("mixed split after refused growth", || {
            r.settle(180., 170., 1.).unwrap();
        });
        assert_eq!(weighted::span(&r, axis, 2).1, 120.);
    }
}

fn independent_column_widths(c: &Counter) {
    let mut r = Raster::default();
    r.tree.upload(&column_width::stack()).unwrap();
    c.zero("first Column width flow after reservation", || {
        r.settle(180., 170., 1.).unwrap();
    });
    draw(&mut r);
    let policy = |op| set(2, 4, weighted::panel(1, 2, column_width::mixed(op)));
    for (p, w) in [(policy(5), 108.), (set(4, 6, block(&[px(1, 150.)])), 150.)] {
        c.zero("fitting cross-axis edit through paint/hit inputs", || {
            r.tree.patch(&p).unwrap();
            r.settle(180., 170., 1.).unwrap();
        });
        assert_eq!(bounds(&r, 2).width, w);
        draw(&mut r);
    }
    let target = r.target_at(117., 10.).unwrap();
    let old = r.pixels().to_vec();
    r.tree.patch(&policy(4)).unwrap();
    let pending = r.tree.encode();
    let over = set(5, 5, text(&"W".repeat(512)));
    (c.fail_next_reserve)();
    assert_eq!(
        r.tree.patch(&over).unwrap_err(),
        "tree workspace capacity exceeded"
    );
    assert_eq!(r.tree.encode(), pending);
    c.zero("pending Column cap after refused growth", || {
        r.settle(180., 170., 1.).unwrap();
    });
    assert_eq!(bounds(&r, 2).width, 108.);
    assert_eq!(r.pixels(), old);
    assert_eq!(r.target_at(117., 10.), Some(target));
    draw(&mut r);
    assert_eq!(r.target_at(117., 10.).unwrap().1, 1);
}

fn independent_row_heights(c: &Counter) {
    let mut r = Raster::default();
    r.tree.upload(&row_height::line()).unwrap();
    c.zero("first Row height placement after reservation", || {
        r.settle(180., 170., 1.).unwrap();
    });
    draw(&mut r);
    let edit = |op| set(2, 4, weighted::panel(2, 2, row_height::mixed(op)));
    for (p, h) in [(edit(5), 108.), (set(4, 6, block(&[px(2, 150.)])), 150.)] {
        c.zero(
            "fitting Row height through prepared paint/hit inputs",
            || {
                r.tree.patch(&p).unwrap();
                r.settle(180., 170., 1.).unwrap();
            },
        );
        assert_eq!(bounds(&r, 2).height, h);
        draw(&mut r);
    }
    r.tree.patch(&edit(4)).unwrap();
    let pending = r.tree.encode();
    let over = set(5, 5, text(&"W".repeat(512)));
    (c.fail_next_reserve)();
    assert_eq!(
        r.tree.patch(&over).unwrap_err(),
        "tree workspace capacity exceeded"
    );
    assert_eq!(r.tree.encode(), pending);
    c.zero("Row cap after refused growth", || {
        r.settle(180., 170., 1.).unwrap();
    });
    assert_eq!(bounds(&r, 2).height, 108.);
    assert_eq!(r.hit_at(10., 117.), Some((2, 4., 111.)));
    draw(&mut r);
    assert_eq!(r.hit_at(10., 117.), Some((1, 10., 117.)));
}

fn relative_moves(c: &Counter) {
    let mut t = Tree::default();
    t.upload(&relative::passive()).unwrap();
    let changes = [20., 8.].map(|h| set(2, 4, block(&[px(1, 10.), px(2, h)])));
    let mut output = Vec::with_capacity(6);
    c.zero(
        "first layout, branch move, undo and repeated absolute export",
        || {
            for edit in std::iter::once(None).chain(changes.iter().map(Some)) {
                if let Some(edit) = edit {
                    t.patch(edit).unwrap();
                }
                t.refresh(180., 170., 1.).unwrap();
                for _ in 0..2 {
                    output.clear();
                    output.extend(t.frames());
                    assert_eq!(output.len(), 6);
                    black_box(&output);
                }
            }
        },
    );
}

#[test]
fn prepared_directory_edits_are_heap_free_even_on_a_full_depth_path() {
    heap_test(|c| {
        let mut tree = Tree::for_session(0);
        Publisher::new(0)
            .apply(&wrapped_width::chips(1), 1.)
            .unwrap()
            .install(&mut tree);
        let record = tree
            .elements
            .attrs
            .version
            .as_ref()
            .unwrap()
            .get(tree.elements.ids[&2])
            .unwrap();
        // Force one fork at every possible digit, then remove them in an
        // order that promotes both shared and already-private descendants.
        let base = (1_u64 << 32) | 1;
        let key = |n| Key::from(slotmap::KeyData::from_ffi(n));
        let keys = std::iter::once(key(base))
            .chain((0..16).map(|i| key(base | (2_u64 << (4 * i)))))
            .collect::<Vec<_>>();
        let storage = storage::Storage::default();
        let mut pages = declaration::Pages::default();
        let mut version = declaration::Records::default();
        for insert in [true, false] {
            let old = version.clone();
            pages
                .reserve(
                    &old,
                    keys.iter().copied(),
                    &mut storage.document.allowance(),
                )
                .unwrap();
            c.zero("apply full-depth directory paths", || {
                for i in 0..keys.len() {
                    let k = keys[(i * 7) % keys.len()];
                    version.set(k, insert.then(|| record.clone()), &mut pages);
                }
            });
            for &k in &keys {
                assert_eq!(version.public(k).is_some(), insert);
                assert_eq!(old.public(k).is_none(), insert);
            }
        }
        assert_eq!(version.extent, 0);
        pages.trim();
        assert_eq!(storage.document.bytes().0, 0);
    });
}

fn wrapped_widths(c: &Counter) {
    let mut fixed = Tree::default();
    fixed.upload(&wrapped_width::chips(1000)).unwrap();
    c.zero(
        "first unweighted wrap and repeated reoffers after reservation",
        || {
            for width in [960., 1280., 960., 961., 960.] {
                fixed.layout(width, 4000., 1.).unwrap();
            }
        },
    );
    for stride in [1, 2, 64] {
        let mut fills = Tree::default();
        fills
            .upload(&wrapped_width::chips_with_fills(1000, |i| i % stride == 0))
            .unwrap();
        c.zero(
            "dense and sparse shares across line changes and undo",
            || {
                for width in [960., 1280., 120_000., 128_000., 960.] {
                    fills.layout(width, 4000., 1.).unwrap();
                }
            },
        );
    }
    let mut r = Raster::default();
    r.tree.upload(&wrapped_width::nested(20., 20.)).unwrap();
    c.zero("first wrapped line split after reservation", || {
        r.settle(50., 80., 1.).unwrap();
    });
    let edits = [
        set(4, 6, wrapped_width::chip(10.)),
        set(5, 6, wrapped_width::chip(30.)),
    ];
    c.zero(
        "fitting demand edits through prepared multiline inputs",
        || {
            for edit in &edits {
                r.tree.patch(edit).unwrap();
            }
            r.settle(50., 80., 1.).unwrap();
        },
    );
    assert_eq!(bounds(&r, 3).y, 16.);
    let over = patch(4, 14, &[node(14, 5, text(&"W".repeat(512)), &[])]);
    (c.fail_next_reserve)();
    assert_eq!(
        r.tree.patch(&over).unwrap_err(),
        "tree workspace capacity exceeded"
    );
    c.zero("resize and redistribute after refused growth", || {
        r.settle(54., 80., 1.).unwrap();
    });
    assert_eq!(bounds(&r, 3).y, 0.);
}

fn pixel_bounded_lines(c: &Counter) {
    let mut r = Raster::default();
    let panel = |width| weighted::panel(1, 2, width);
    r.tree
        .upload(&upload(&[
            node(1, 2, block(&[vec![1, 0], number(4, 4.)]), &[2, 3]),
            node(2, 4, panel(nested::range(1, 0., 30., 1.)), &[4]),
            node(4, 6, wrapped_width::chip(20.), &[]),
            node(3, 4, weighted::panel(1, 3, vec![1, 0]), &[5]),
            node(5, 6, wrapped_width::chip(20.), &[]),
        ]))
        .unwrap();
    c.zero("first wrapped pixel clamp after reservation", || {
        r.settle(100., 40., 1.).unwrap();
    });
    assert_eq!(bounds(&r, 3).x, 34.);
    let edit = set(2, 4, panel(wrapped_width::two_rates(3., 50., 1.)));
    c.zero(
        "fitting edit changes the active fill leaf on a wrapped line",
        || {
            r.tree.patch(&edit).unwrap();
            r.settle(84., 40., 1.).unwrap();
        },
    );
    assert_eq!(bounds(&r, 3).x, 54.);
    let edit = set(2, 4, panel(nested::range(1, 70., 120., 3.)));
    c.zero("fitting floor/weight edit changes line membership", || {
        r.tree.patch(&edit).unwrap();
        r.settle(93., 40., 1.).unwrap();
    });
    assert_eq!(bounds(&r, 3).y, 16.);
    r.tree
        .patch(&set(2, 4, panel(bounded::bound(1, 4, 10., None, true))))
        .unwrap();
    let pending = r.tree.encode();
    let over = patch(4, 14, &[node(14, 5, text(&"W".repeat(512)), &[])]);
    (c.fail_next_reserve)();
    assert_eq!(
        r.tree.patch(&over).unwrap_err(),
        "tree workspace capacity exceeded"
    );
    assert_eq!(r.tree.encode(), pending);
    c.zero("pending cap after refused growth", || {
        r.settle(34., 40., 1.).unwrap();
    });
    assert_eq!((bounds(&r, 3).x, bounds(&r, 3).y), (14., 0.));
}

fn content_bounded_lines(c: &Counter) {
    for (policy, w, narrow, wide, before, after) in [
        (vec![1, 4, 1, 0], 100., 10., 20., (38., 0.), (48., 0.)),
        (vec![1, 5, 1, 0], 67., 19., 20., (47., 0.), (0., 16.)),
        (
            wrapped_width::capped_floor(50., 3.),
            64.,
            16.,
            17.,
            (44., 0.),
            (0., 16.),
        ),
        (
            wrapped_width::two_floors(50., 3.),
            64.,
            16.,
            17.,
            (44., 0.),
            (0., 16.),
        ),
    ] {
        let mut r = Raster::default();
        let peer = |r: &Raster| {
            let f = bounds(r, 3);
            (f.x, f.y)
        };
        r.tree
            .upload(&wrapped_width::content_bound(policy, narrow))
            .unwrap();
        c.zero("first wrapped content bound after reservation", || {
            r.settle(w, 40., 1.).unwrap();
        });
        assert_eq!(peer(&r), before);
        let wider = set(5, 6, wrapped_width::chip(wide));
        c.zero(
            "preferred-only edit through prepared paint/hit inputs",
            || {
                r.tree.patch(&wider).unwrap();
                r.settle(w, 40., 1.).unwrap();
            },
        );
        assert_eq!(peer(&r), after);
        r.tree
            .patch(&set(5, 6, wrapped_width::chip(narrow)))
            .unwrap();
        let over = patch(5, 15, &[node(15, 5, text(&"W".repeat(512)), &[])]);
        (c.fail_next_reserve)();
        assert_eq!(
            r.tree.patch(&over).unwrap_err(),
            "tree workspace capacity exceeded"
        );
        c.zero("pending wrapped content bound after refused growth", || {
            r.settle(w, 40., 1.).unwrap();
        });
        assert_eq!(peer(&r), before);
    }
}

fn viewport_offers(c: &Counter) {
    let mut r = Raster::default();
    r.tree.upload(&viewport::wrapped()).unwrap();
    for (w, h, expected) in [
        (80., 80., 16.),
        (79., 80., 32.),
        (79., 10., 10.),
        (0., 0., 0.),
        (80., 80., 16.),
    ] {
        c.zero(
            "first and resized viewport through prepared draw/hit inputs",
            || {
                r.settle(w, h, 1.).unwrap();
            },
        );
        assert_eq!(bounds(&r, 2).height, expected);
    }
    let edit = set(3, 6, block(&[px(1, 37.), px(2, 12.)]));
    c.zero(
        "fitting edit changes the viewport-constrained root's post-wrap height",
        || {
            r.tree.patch(&edit).unwrap();
            r.settle(80., 80., 1.).unwrap();
        },
    );
    assert_eq!(bounds(&r, 2).height, 32.);

    let mut r = Raster::default();
    r.tree.upload(&viewport::aligned_root(4, [1, 2])).unwrap();
    c.zero("first aligned root after reservation", || {
        r.settle(180., 170., 1.).unwrap();
    });
    for (edit, at) in [
        (viewport::demote_aligned_root(), [70., 96.]),
        (patch(3, 1, &[]), [40., 40.]),
        (set(1, 4, viewport::root_attrs(4, [2, 0])), [76., 4.]),
    ] {
        c.zero(
            "aligned root move or edit through prepared draw/hit inputs",
            || {
                r.tree.patch(&edit).unwrap();
                r.settle(180., 170., 1.).unwrap();
            },
        );
        let b = bounds(&r, 2);
        assert_eq!([b.x, b.y], at);
    }
}

fn el_child_offers(c: &Counter) {
    let mut r = Raster::default();
    r.tree.upload(&el_child::example()).unwrap();
    c.zero("first El offers after reservation", || {
        r.settle(180., 170., 1.).unwrap();
    });
    draw(&mut r);
    for (edit, w, h) in [
        (set(2, 4, el_child::policy(5)), 108., 68.),
        (set(3, 4, el_child::demand(150., 90.)), 150., 90.),
    ] {
        c.zero(
            "fitting El policy/demand through prepared paint/hit inputs",
            || {
                r.tree.patch(&edit).unwrap();
                r.settle(180., 170., 1.).unwrap();
            },
        );
        assert_eq!((bounds(&r, 2).width, bounds(&r, 2).height), (w, h));
        draw(&mut r);
    }
    let visible = r.pixels().to_vec();
    let target = r.target_at(123., 86.).unwrap();
    r.tree.patch(&set(2, 4, el_child::policy(4))).unwrap();
    let pending = r.tree.encode();
    let over = set(4, 5, text(&"W".repeat(512)));
    (c.fail_next_reserve)();
    assert_eq!(
        r.tree.patch(&over).unwrap_err(),
        "tree workspace capacity exceeded"
    );
    assert_eq!(r.tree.encode(), pending);
    c.zero("pending El cap after refused growth", || {
        r.settle(180., 170., 1.).unwrap();
    });
    assert_eq!(r.pixels(), visible);
    assert_eq!(r.target_at(123., 86.), Some(target));
    draw(&mut r);
    assert!(r.target_at(123., 86.).is_none());

    let mut r = Raster::default();
    r.tree.upload(&el_alignment::packed()).unwrap();
    c.zero(
        "first explicitly aligned El child after reservation",
        || {
            r.settle(64., 43., 1.).unwrap();
        },
    );
    for (op, alignment, x) in [(4, 2, 34.), (4, 1, 17.), (5, 1, 26.), (5, 2, 52.)] {
        let edit = set(2, 14, el_alignment::packed_attrs(op, alignment));
        c.zero(
            "El child alignment and late width through prepared draw/hit inputs",
            || {
                r.tree.patch(&edit).unwrap();
                r.settle(64., 43., 1.).unwrap();
            },
        );
        assert_eq!(bounds(&r, 2).x, x);
    }
}

fn shared_fit_growth(c: &Counter) {
    let bytes = scrolling::visibility::shared_photo();
    for live in [false, true] {
        let mut t = if live {
            Tree::for_session(0)
        } else {
            Tree::with_headroom(0)
        };
        if live {
            Publisher::new(0).apply(&bytes, 1.).unwrap().install(&mut t);
        } else {
            t.upload(&bytes).unwrap();
        }
        let mut worker = images::image_loader(true, 0);
        for _ in 0..4 {
            images::load(&mut t, &mut worker);
        }
        let mut pinned = None;
        for (i, y) in [0., 30., 31.].into_iter().enumerate() {
            c.zero(
                "discover a shared fit including previously recorded readers",
                || {
                    if i > 0 {
                        scrolling::recordings::move_to(&mut t, 2, y, i as u64);
                    }
                    t.refresh(240., 50., 1.).unwrap();
                },
            );
            if i < 2 {
                images::load(&mut t, &mut worker);
            }
            c.zero("bind coalesced thumbnail and full-size uses", || {
                t.refresh(240., 50., 1.).unwrap();
            });
            assert!(!t.waiting_for_pixels());
            if i == 0 {
                pinned = t.seal();
                assert!(pinned.is_some());
            }
        }
        drop(pinned);
    }
}

fn bounded_content(c: &Counter) {
    for axis in [1, 2] {
        let mut r = Raster::default();
        let floor = |px| content_bounds::bound(axis, 5, px);
        r.tree
            .upload(&content_bounds::doc(axis, floor(140.), 80.))
            .unwrap();
        c.zero("first content floor after reservation", || {
            r.settle(180., 170., 1.).unwrap();
        });
        draw(&mut r);
        let demand = |px_value| set(4, 6, weighted::size(axis, px(axis, px_value)));
        let edit = |l| set(2, 4, weighted::panel(axis, 2, l));
        for p in [
            demand(180.),
            edit(content_bounds::bound(axis, 4, 100.)),
            edit(floor(150.)),
            demand(80.),
        ] {
            c.zero("fitting content edit through paint/hit inputs", || {
                r.tree.patch(&p).unwrap();
                r.settle(180., 170., 1.).unwrap();
            });
            draw(&mut r);
        }
        r.tree.patch(&demand(180.)).unwrap();
        let pending = r.tree.encode();
        let over = set(5, 5, text(&"W".repeat(512)));
        (c.fail_next_reserve)();
        assert_eq!(
            r.tree.patch(&over).unwrap_err(),
            "tree workspace capacity exceeded"
        );
        assert_eq!(r.tree.encode(), pending);
        c.zero("pending content demand after refused growth", || {
            r.settle(180., 170., 1.).unwrap();
        });
        assert_eq!(weighted::span(&r, axis, 3), (180., 60.));
    }
}

fn bounded_splits(c: &Counter) {
    use bounded::bound;
    for axis in [1, 2] {
        let mut r = Raster::default();
        let cap = |w| bound(axis, 4, 20., Some(w), false);
        let edit = |l| set(3, 4, weighted::panel(axis, 3, l));
        r.tree.upload(&weighted::pair(axis, cap(1.))).unwrap();
        c.zero("first bounded split after reservation", || {
            assert!(r.settle(180., 170., 1.).unwrap());
        });
        draw(&mut r);
        let add = patch(
            1,
            1,
            &[
                edges(1, weighted::host(axis), &[2, 5, 3]),
                node(
                    5,
                    4,
                    block(&[bound(axis, 5, 10., None, true), number(78, 1.5)]),
                    &[],
                ),
            ],
        );
        for p in [
            edit(cap(3.)),
            edit(bound(axis, 4, 30., Some(3.), true)),
            edit(bound(axis, 5, 80., Some(f64::MAX), true)),
            add,
            patch(5, 0, &[]),
            edit(cap(1.)),
        ] {
            c.zero(
                "fitting bounded edit through prepared paint/hit inputs",
                || {
                    r.tree.patch(&p).unwrap();
                    r.settle(180., 170., 1.).unwrap();
                },
            );
            draw(&mut r);
        }
        let (x, y) = if axis == 1 { (65., 5.) } else { (5., 65.) };
        let visible = r.pixels().to_vec();
        r.tree
            .patch(&edit(bound(axis, 4, 30., Some(3.), true)))
            .unwrap();
        let pending = r.tree.encode();
        let over = set(4, 5, text(&"W".repeat(512)));
        (c.fail_next_reserve)();
        assert_eq!(
            r.tree.patch(&over).unwrap_err(),
            "tree workspace capacity exceeded"
        );
        assert_eq!(r.tree.encode(), pending);
        assert_eq!(r.pixels(), visible);
        assert_eq!(r.target_at(x, y).unwrap().1, 2);
        c.zero("pending bounded split survives refused growth", || {
            assert!(r.settle(180., 170., 1.).unwrap());
        });
        draw(&mut r);
        assert_eq!(r.target_at(x, y).unwrap().1, 3);
    }
}

mod row_content;
mod shared_motion;

pub(in crate::tree) fn heap_test(run: impl FnOnce(Counter)) {
    if std::env::var_os("EMERGE_TREE_HEAP_CHILD").is_none() {
        let thread = std::thread::current();
        let name = thread.name().expect("libtest test name");
        let leaf = name.rsplit("::").next().unwrap();
        let file =
            std::env::temp_dir().join(format!("emerge-heap-{}-{leaf}.so", std::process::id()));
        assert!(
            Command::new("cc")
                .args(["-O2", "-shared", "-fPIC", "-Wall", "-Werror"])
                .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/heap_calls.c"))
                .arg("-o")
                .arg(&file)
                .status()
                .unwrap()
                .success()
        );
        let result = Command::new(std::env::current_exe().unwrap())
            .env("LD_PRELOAD", &file)
            .env("EMERGE_TREE_HEAP_CHILD", "1")
            .args(["--exact", name, "--nocapture"])
            .output()
            .unwrap();
        std::fs::remove_file(file).unwrap();
        assert!(
            result.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        eprint!("{}", String::from_utf8_lossy(&result.stderr));
        return;
    }
    run(Counter::load());
}

#[test]
fn fitting_wire_through_draw_inputs_uses_no_heap() {
    heap_test(fitting_wire);
}

fn fitting_wire(c: Counter) {
    let control = c.count(|| {
        let mut v = Vec::with_capacity(4);
        v.extend_from_slice(black_box(b"abc"));
        v.reserve(black_box(100));
        drop(black_box(v))
    });
    assert!(
        control.iter().all(|&n| n > 0),
        "Rust allocator sentinel {control:?}"
    );
    let skia = c.count(|| drop(black_box(skia_safe::Data::new_copy(black_box(&[42; 256])))));
    assert!(
        skia[0] > 0 && skia[2] > 0,
        "Skia allocator sentinel {skia:?}"
    );
    let full = upload(&[
        node(
            1,
            4,
            block(&[
                [3, 0].into_iter().chain(4f64.to_be_bytes()).collect(),
                [18, 0, 0, 9].into_iter().chain(*b"monospace").collect(),
            ]),
            &[2],
        ),
        node(2, 5, text("AA"), &[]),
    ]);
    let mut r = Raster::default();
    let storage = storage::Storage::default();
    let mut writer = Publisher::with_storage(80, storage.clone());
    let mut actor = Tree::for_session(0);
    writer.apply(&full, 1.).unwrap().install(&mut actor);
    actor.refresh(180., 170., 1.).unwrap();
    let _front = actor.seal().unwrap();
    let edit = set(2, 5, text("BB"));
    let mut stream = Stream::bounded(edit.len(), &storage).unwrap();
    stream.push(0, &edit).unwrap();
    let mut d = writer.prepare(stream.finish().unwrap(), 1.).unwrap();
    c.zero("live fitting NIF directory application", || {
        assert!(d.apply_slice())
    });
    let version = d.publish();
    writer.release(d, true);
    version.install(&mut actor);
    c.zero("live fitting calculation with older reader", || {
        actor.refresh(180., 170., 1.).unwrap()
    });
    let initial = c.count(|| r.tree.upload(&full).unwrap());
    assert!(initial[0] > 0);
    c.zero("cold padded text", || {
        r.tree.refresh(180., 170., 1.).unwrap()
    });
    draw(&mut r);
    for s in ["BB", "BBBB", "BBBB"] {
        let patch = set(2, 5, text(s));
        c.zero("fitting text patch", || {
            r.tree.patch(&patch).unwrap();
            r.tree.refresh(180., 170., 1.).unwrap()
        });
        draw(&mut r);
    }
    let full = at(full, 1);
    c.zero("fitting full replacement", || {
        r.tree.upload(&full).unwrap();
        r.tree.refresh(180., 170., 1.).unwrap()
    });
    draw(&mut r);
    let first_key = r.tree.root.unwrap();
    let before = r.tree.encode();
    let big = patch(1, 8, &[node(8, 5, text(&"Q".repeat(512)), &[])]);
    (c.fail_next_reserve)();
    assert_eq!(
        r.tree.upload(&big).unwrap_err(),
        "tree workspace capacity exceeded"
    );
    assert_eq!(r.tree.root, Some(first_key));
    assert_eq!(r.tree.encode(), before);
    c.zero("failed full upload preserves reused workspace", || {
        r.tree.upload(&full).unwrap();
        r.tree.refresh(180., 170., 1.).unwrap()
    });
    let mut r = Raster::default();
    let base = "X".repeat(100);
    r.tree
        .upload(&upload(&[node(1, 5, text(&base), &[])]))
        .unwrap();
    c.zero("cold 100 glyphs", || {
        r.tree.refresh(180., 170., 1.).unwrap()
    });
    draw(&mut r);
    // At the last fit the 180 installed glyphs and 180 different candidate
    // glyphs coexist in the 360-slot run pool; the draw buffer also uses 180/180.
    for (s, n) in [("X", 140), ("Y", 180), ("Z", 180)] {
        let p = set(1, 5, text(&s.repeat(n)));
        c.zero("spend headroom", || {
            r.tree.patch(&p).unwrap();
            r.tree.refresh(180., 170., 1.).unwrap()
        });
        draw(&mut r);
    }
    let p = set(1, 5, text(&"Z".repeat(181)));
    let before = r.tree.encode();
    let pixels = r.pixels().to_vec();
    let draws = r.draws;
    (c.fail_next_reserve)();
    assert_eq!(
        r.tree.patch(&p).unwrap_err(),
        "tree workspace capacity exceeded"
    );
    assert_eq!(r.tree.encode(), before);
    c.zero("rejected reserve leaves previous tree drawable", || {
        assert_eq!(draw(&mut r), pixels);
    });
    assert_eq!(r.draws, draws);
    assert_eq!(r.tree.layers.bounds.desired(), 180);
    let growth = c.count(|| r.tree.patch(&p).unwrap());
    assert!(growth[0] + growth[1] > 0, "one over last slot did not grow");
    c.zero("first compute after genuine growth", || {
        r.tree.refresh(180., 170., 1.).unwrap()
    });
    draw(&mut r);
    let p = set(1, 5, text(&"A".repeat(181)));
    c.zero("subsequent fit", || {
        r.tree.patch(&p).unwrap();
        r.tree.refresh(180., 170., 1.).unwrap()
    });
    let col = |w| block(&[px(1, w), number(4, 10.)]);
    let chip = block(&[px(1, 50.), px(2, 30.), color([0, 0, 255])]);
    let below = |rgb, click| block(&[vec![1, 0], px(2, 40.), vec![40, click], color(rgb)]);
    let full = upload(&[
        node(1, 3, col(170.), &[2, 6]),
        node(2, 2, block(&[vec![1, 0], number(4, 10.)]), &[3, 4, 5]),
        node(3, 4, chip.clone(), &[]),
        node(4, 4, chip.clone(), &[]),
        node(5, 4, chip, &[]),
        node(6, 4, below([255, 0, 0], 1), &[]),
    ]);
    let mut r = Raster::default();
    r.tree.upload(&full).unwrap();
    c.zero("cold wrap", || r.tree.refresh(180., 170., 1.).unwrap());
    draw(&mut r);
    let previous = r.target_at(5., 45.).unwrap().0;
    let draws = r.draws;
    let clear = patch(1, 0, &[]);
    c.zero(
        "full replacement with accepted pixels installs new paint and hit inputs",
        || {
            r.tree.patch(&clear).unwrap();
            r.tree.upload(&full).unwrap();
            draw(&mut r);
            assert_ne!(r.target_at(5., 45.).unwrap().0, previous)
        },
    );
    assert_eq!(r.draws, draws);
    for p in [
        set(1, 3, col(100.)),
        set(1, 3, col(170.)),
        order(2, 2, &[4, 3, 5]),
        set(6, 4, below([0, 255, 0], 1)),
    ] {
        c.zero("width/order/color edit", || {
            r.tree.patch(&p).unwrap();
            r.tree.refresh(180., 170., 1.).unwrap()
        });
        draw(&mut r);
    }
    let listener = set(6, 4, below([0, 255, 0], 0));
    c.zero("listener edit + reuse/install + hit lookup", || {
        r.tree.patch(&listener).unwrap();
        draw(&mut r);
        assert!(r.target_at(5., 45.).is_none())
    });
    // Row offers and paint clips are keyed results reserved at admission too.
    let mut line = Raster::default();
    let attrs = row::row_attrs(px(1, 120.), 5., 5.);
    let full = row::band(attrs.clone(), row::red(px(1, 20.)), &[2, 3, 4]);
    line.tree.upload(&full).unwrap();
    c.zero("cold single-line row", || {
        line.tree.refresh(180., 170., 1.).unwrap()
    });
    draw(&mut line);
    for p in [
        set(2, 4, row::red(px(1, 60.))),
        set(2, 4, row::red(px(1, 20.))),
        order(1, 1, &[2, 4, 3]),
        set(2, 4, row::red(vec![1, 0])),
        set(1, 1, row::row_attrs(px(1, 120.), 8., 7.)),
        set(1, 1, row::row_attrs(vec![1, 1], 8., 7.)),
        set(1, 1, row::row_attrs(px(1, 19.5), 5., 5.)),
    ] {
        c.zero(
            "single-line row: wire edit through paint/hit inputs",
            || {
                line.tree.patch(&p).unwrap();
                line.tree.refresh(180., 170., 1.).unwrap()
            },
        );
        draw(&mut line);
    }
    let full = at(full, 1);
    c.zero("fitting row replacement", || {
        line.tree.upload(&full).unwrap();
        line.tree.refresh(180., 170., 1.).unwrap()
    });
    let mut stack = Raster::default();
    stack.tree.upload(&column::document()).unwrap();
    c.zero("first height split after reservation", || {
        assert!(stack.settle(180., 170., 1.).unwrap());
    });
    let visible = draw(&mut stack).to_vec();
    stack
        .tree
        .patch(&set(2, 4, column::header(px(2, 60.))))
        .unwrap();
    let pending = stack.tree.encode();
    let bigger = patch(
        3,
        3,
        &[
            node(3, 4, column::panel([0, 255, 0]), &[6]),
            node(6, 5, text(&"W".repeat(512)), &[]),
        ],
    );
    (c.fail_next_reserve)();
    assert_eq!(
        stack.tree.patch(&bigger).unwrap_err(),
        "tree workspace capacity exceeded"
    );
    assert_eq!(stack.tree.encode(), pending);
    assert_eq!(stack.pixels(), visible);
    assert_eq!(stack.hit_at(10., 80.), Some((4, 5., 5.)));
    c.zero(
        "rejected growth keeps the earlier height edit ready",
        || {
            assert!(stack.settle(180., 170., 1.).unwrap());
        },
    );
    draw(&mut stack);
    assert_eq!(stack.hit_at(10., 80.), Some((3, 5., 10.)));
    for edit in [
        set(2, 4, column::header(px(2, 20.))),
        set(2, 4, column::header(vec![2, 0])),
        order(1, 3, &[2, 4, 3]),
        set(1, 3, column::stack(vec![2, 1], 4.)),
        set(1, 3, column::stack(vec![2, 0], 4.)),
    ] {
        c.zero(
            "fitting height split: wire edit through paint/hit inputs",
            || {
                stack.tree.patch(&edit).unwrap();
                assert!(stack.settle(180., 170., 1.).unwrap());
            },
        );
        draw(&mut stack);
    }
    c.zero("height-only resize through paint/hit inputs", || {
        assert!(stack.settle(180., 53., 1.).unwrap());
    });
    alignment_zones(&c);
    nested_transforms(&c);
    nearby_bands(&c);
    nearby_layout(&c);
    empty_exporters(&c);
    scroll_projection(&c);
    scroll_visual_samples(&c);
    scroll_anchor(&c);
    long_scroll_window(&c);
    pinned_scroll_bindings(&c);
    pruned_draw_window(&c);
    reserved_focus_order(&c);
    let mut split = Raster::default();
    split.tree.upload(&transforms::split_prose()).unwrap();
    c.zero(
        "first independent Row charge through prepared draw and hit inputs",
        || {
            split.settle(180., 170., 1.).unwrap();
        },
    );
    split.install();
    for words in ["AA BB", "AA BB CC DD EE"] {
        let edit = set(5, 5, text(words));
        c.zero("fitting text edit resizes a Row fill", || {
            split.tree.patch(&edit).unwrap();
            split.settle(180., 170., 1.).unwrap();
        });
        split.install();
    }
    let mut pack = Raster::default();
    pack.tree.upload(&size::packed()).unwrap();
    c.zero("first reserved pack uses the final paragraph fit", || {
        pack.settle(180., 170., 1.).unwrap();
    });
    pack.install();
    for (s, x) in [("AA BB", 48.), ("AA BB CC DD EE", 74.)] {
        let edit = set(4, 5, text(s));
        c.zero(
            "fitting edit through pack membership, fill peer, draw and hits",
            || {
                pack.tree.patch(&edit).unwrap();
                pack.settle(180., 170., 1.).unwrap();
            },
        );
        assert_eq!(bounds(&pack, 6).x, x);
        pack.install();
    }
    paragraphs(&c);
    documents(&c);
    shared_fit_growth(&c);
    for name in [images::GRID, "test_assets/turn_right.jpeg"] {
        let mut image = Raster::default();
        image.tree.upload(&images::story(name, 0.5)).unwrap();
        images::load(&mut image.tree, &mut images::loader());
        c.zero("first prepared raster after decode and reservation", || {
            image.settle(180., 170., 1.).unwrap();
        });
        image.install();
        for alpha in [0.25, 1., 0., 0.5] {
            let edit = set(2, 9, images::attrs(name, alpha));
            c.zero(
                "opacity-only image edit through prepared drawing and hits",
                || {
                    image.tree.patch(&edit).unwrap();
                    image.settle(180., 170., 1.).unwrap();
                },
            );
            image.install();
        }
    }
    let mut shared_height = Raster::default();
    shared_height
        .tree
        .upload(&upload(&[
            node(1, 3, block(&[vec![2, 0]]), &[2, 3]),
            node(
                2,
                9,
                block(&[images::path(images::WIDE), vec![2, 4, 1, 0], vec![40, 1]]),
                &[],
            ),
            node(3, 4, block(&[px(2, 8.)]), &[]),
        ]))
        .unwrap();
    images::load(&mut shared_height.tree, &mut images::loader());
    for h in [8., 16., 8.] {
        let edit = set(3, 4, block(&[px(2, h)]));
        c.zero(
            "bounded image and independent Column share through prepared hits",
            || {
                shared_height.tree.patch(&edit).unwrap();
                shared_height.settle(180., 48., 1.).unwrap();
            },
        );
        assert_eq!(bounds(&shared_height, 2).width, 2. * (48. - h as f32));
        shared_height.install();
    }
    let mut posed = Raster::default();
    let pose = |angle, zoom| {
        block(&[
            images::path(images::GRID),
            number(33, angle),
            number(34, zoom),
            vec![40, 1],
        ])
    };
    posed
        .tree
        .upload(&upload(&[node(1, 9, pose(0., 1.), &[])]))
        .unwrap();
    images::load(&mut posed.tree, &mut images::loader());
    for (angle, zoom) in [(45., 1.), (90., -2.), (30., 0.), (0., 1.)] {
        let edit = set(1, 9, pose(angle, zoom));
        c.zero(
            "fitting image pose through prepared samples and inverse hits",
            || {
                posed.tree.patch(&edit).unwrap();
                posed.settle(180., 170., 1.).unwrap();
            },
        );
        posed.install();
    }
    let mut fitted = Raster::default();
    let mut loader = images::image_loader(true, 1);
    fitted
        .tree
        .upload(&images::story("sample_assets/static.jpg", 0.5))
        .unwrap();
    images::load(&mut fitted.tree, &mut loader);
    c.zero("discover fitted bitmap demand after metadata", || {
        fitted.settle(180., 170., 1.).unwrap();
    });
    images::load(&mut fitted.tree, &mut loader);
    c.zero("bind prepared fitted bitmap after worker decode", || {
        fitted.settle(180., 170., 1.).unwrap();
    });
    fitted.install();
    let shrink = set(1, 3, block(&[px(1, 48.)]));
    c.zero("shrink and bind the installed larger bitmap", || {
        fitted.tree.patch(&shrink).unwrap();
        fitted.settle(180., 170., 1.).unwrap();
        assert!(!fitted.tree.waiting_for_pixels());
    });
    text_alignment(&c);
    for kind in [4, 5, 6] {
        let mut r = Raster::default();
        r.tree
            .upload(&upload(&[node(
                1,
                kind,
                inactive_even::attrs(kind, Some(1)),
                &[],
            )]))
            .unwrap();
        c.zero("first inactive even flag after reservation", || {
            r.settle(100., 100., 1.).unwrap();
        });
        for flag in [Some(0), None, Some(1)] {
            let edit = set(1, kind, inactive_even::attrs(kind, flag));
            c.zero(
                "inactive even edit through prepared draw and hit inputs",
                || {
                    r.tree.patch(&edit).unwrap();
                    r.settle(100., 100., 1.).unwrap();
                },
            );
        }
    }
    let mut early = Raster::default();
    early.tree.upload(&wrapped_column::shared_column()).unwrap();
    c.zero("first independent Column height group", || {
        early.settle(100., 100., 1.).unwrap();
    });
    for flag in [0, 1, 0] {
        let edit = linear_even::outer(flag);
        c.zero("even share through packed width and peer reflow", || {
            early.tree.patch(&edit).unwrap();
            early.settle(100., 100., 1.).unwrap();
        });
    }
    let mut reader = Raster::default();
    reader
        .tree
        .upload(&wrapped_column::reader_column())
        .unwrap();
    reader.settle(64., 80., 1.).unwrap();
    for reads in [true, false] {
        let edit = set(3, 14, wrapped_column::reader_attrs(80., reads));
        c.zero(
            "sparse width edit adds or removes a Column share reader",
            || {
                reader.tree.patch(&edit).unwrap();
                reader.settle(64., 80., 1.).unwrap();
            },
        );
    }
    weighted_splits(&c);
    bounded_splits(&c);
    nested_splits(&c);
    bounded_content(&c);
    mixed_splits(&c);
    independent_column_widths(&c);
    viewport_offers(&c);
    relative_moves(&c);
    wrapped_widths(&c);
    for (bytes, id, kind, w, heights) in [
        (wrapped_column::shared(), 1, 1, 64., [43., 44.]),
        (wrapped_column::shared_column(), 3, 4, 0., [17., 16.]),
    ] {
        let mut columns = Raster::default();
        columns.tree.upload(&bytes).unwrap();
        c.zero("cold packed width before sibling width sharing", || {
            columns.settle(180., 170., 1.).unwrap();
        });
        for h in heights {
            let edit = set(id, kind, block(&[px(1, w), px(2, h)]));
            c.zero(
                "changed height offer/share through prepared draw/hit inputs",
                || {
                    columns.tree.patch(&edit).unwrap();
                    columns.settle(180., 170., 1.).unwrap();
                },
            );
        }
    }
    let mut wrapped = Raster::default();
    wrapped.tree.upload(&wrapped_height::assigned()).unwrap();
    c.zero("cold wrapped height after reservation", || {
        wrapped.settle(80., 80., 1.).unwrap();
    });
    for h in [64., 16.] {
        let edit = set(2, 6, block(&[px(2, h)]));
        c.zero("fitting edit repositions lines at assigned height", || {
            wrapped.tree.patch(&edit).unwrap();
            wrapped.settle(80., 80., 1.).unwrap();
        });
        assert_eq!(bounds(&wrapped, 4).height, if h == 64. { 0. } else { 28. });
    }
    let edit = set(3, 2, wrapped_height::host(vec![2, 1]));
    c.zero(
        "natural wrapped offer and packed fit through paint/hit inputs",
        || {
            wrapped.tree.patch(&edit).unwrap();
            wrapped.settle(80., 80., 1.).unwrap();
        },
    );
    assert_eq!(
        (bounds(&wrapped, 3).height, bounds(&wrapped, 6).y),
        (32., 34.)
    );
    pixel_bounded_lines(&c);
    content_bounded_lines(&c);
    independent_row_heights(&c);
    el_child_offers(&c);
    // 100 slots + 80% = 180. The inserted subtree and edited parent's
    // first input coexist with the old glyph/command buffers and batch scratch.
    let ids: Vec<u64> = (2..=100).collect();
    let fill = || block(&[vec![2, 0]]);
    let mut nodes = vec![node(1, 3, fill(), &ids)];
    nodes.extend(ids.iter().map(|&id| node(id, 6, fill(), &[])));
    let mut topology = Tree::default();
    topology.upload(&upload(&nodes)).unwrap();
    topology.refresh(80., 20., 1.).unwrap();
    let ids: Vec<u64> = (102..=180).collect();
    let mut nodes = vec![node(101, 3, fill(), &ids)];
    nodes.extend(ids.iter().map(|&id| node(id, 6, fill(), &[])));
    let mut children: Vec<_> = (2..=100).collect();
    children.insert(50, 101);
    nodes.insert(0, edges(1, 3, &children));
    let add = patch(1, 1, &nodes);
    let remove = patch(101, 0, &[]);
    for _ in 0..2 {
        c.zero("insert at the last fitting topology slot", || {
            topology.patch(&add).unwrap();
            topology.refresh(80., 20., 1.).unwrap();
        });
        c.zero("detach subtree including retained declarations", || {
            topology.patch(&remove).unwrap();
            topology.refresh(80., 20., 1.).unwrap();
        });
    }
    c.zero("back-to-back topology edits plus pending reattach", || {
        for p in [&add, &remove, &add] {
            topology.patch(p).unwrap();
        }
        topology.refresh(80., 20., 1.).unwrap();
    });
    topology
        .patch(&set(1, 3, block(&[px(1, 73.), px(2, 100.)])))
        .unwrap();
    children.insert(0, 181);
    let over = patch(1, 1, &[edges(1, 3, &children), node(181, 6, fill(), &[])]);
    let pending = topology.encode();
    (c.fail_next_reserve)();
    assert_eq!(
        topology.patch(&over).unwrap_err(),
        "tree workspace capacity exceeded"
    );
    assert_eq!(topology.encode(), pending);
    c.zero(
        "earlier edit still computes after failed topology admission",
        || topology.refresh(80., 20., 1.).unwrap(),
    );
    assert_eq!(topology.frame(topology.root.unwrap()).width, 73.);
    assert_eq!(topology.frame_by_id(101).height, 1.);
    let topology_growth = c.count(|| topology.patch(&over).unwrap());
    assert!(topology_growth[0] + topology_growth[1] > 0);
    c.zero("first compute after topology growth", || {
        topology.refresh(80., 20., 1.).unwrap()
    });
    let mut moving = Tree::default();
    moving
        .upload(&upload(&[
            node(1, 1, block(&[]), &[2, 3]),
            node(2, 3, block(&[px(1, 60.)]), &[17]),
            node(3, 3, block(&[px(1, 60.)]), &[]),
            node(17, 4, block(&[vec![40, 1]]), &[18]),
            node(18, 5, text("Pay"), &[]),
        ]))
        .unwrap();
    moving.refresh(120., 20., 1.).unwrap();
    let transfer = patch(
        1,
        1,
        &[edges(1, 1, &[2, 3]), edges(2, 3, &[]), edges(3, 3, &[17])],
    );
    let promote = patch(1, 17, &[]);
    for p in [&transfer, &promote] {
        c.zero(
            "continuous sparse move or bare promotion through draw inputs",
            || {
                moving.patch(p).unwrap();
                moving.refresh(120., 20., 1.).unwrap();
            },
        );
    }
    assert_eq!(moving.layers.text.shapes, 1);
    for declared in [Some(12.), None] {
        let mut scaled = Raster::default();
        let at_scale = |s| match declared {
            Some(size) => block(&[number(78, s), number(16, size)]),
            None => block(&[number(78, s)]),
        };
        let edits = [set(1, 4, at_scale(2.)), set(1, 4, at_scale(1.))];
        scaled
            .tree
            .upload(&upload(&[
                node(1, 4, at_scale(1.), &[2]),
                node(2, 5, text("Pay"), &[]),
            ]))
            .unwrap();
        draw(&mut scaled);
        let cold = c.count(|| scaled.tree.patch(&edits[0]).unwrap());
        c.zero("first compute after admitting a cold scaled strike", || {
            assert!(scaled.settle(180., 170., 1.).unwrap());
        });
        draw(&mut scaled); // Rasterization is outside the measured interval.
        for p in [&edits[1], &edits[0], &edits[1]] {
            c.zero("warmed scale edit: wire through draw inputs", || {
                scaled.tree.patch(p).unwrap();
                assert!(scaled.settle(180., 170., 1.).unwrap());
            });
            draw(&mut scaled);
        }
        eprintln!(
            "font {declared:?}: cold scale admission {cold:?}; first settle and warmed edits [0, 0, 0]"
        );
        scaled.tree.patch(&edits[0]).unwrap();
        let rejected = set(1, 4, at_scale(1.25));
        let pending = scaled.tree.encode();
        (c.fail_next_reserve)();
        assert_eq!(
            scaled.tree.patch(&rejected).unwrap_err(),
            "tree workspace capacity exceeded"
        );
        assert_eq!(scaled.tree.encode(), pending);
        c.zero("rejected strike leaves previous scale ready", || {
            scaled.tree.refresh(180., 170., 1.).unwrap();
        });
        assert_eq!(
            scaled.tree.layers.runs[scaled.tree.elements.ids[&2]]
                .metrics
                .size,
            2. * declared.unwrap_or(16.) as f32
        );
    }
    let column_tree = |ids: &[u64], deep| {
        let nodes: Vec<_> = ids
            .iter()
            .enumerate()
            .map(|(i, &id)| {
                let kids = if deep {
                    ids.get(i + 1..(i + 2).min(ids.len())).unwrap_or_default()
                } else if i == 0 {
                    &ids[1..]
                } else {
                    &[]
                };
                node(id, 3, block(&[]), kids)
            })
            .collect();
        upload(&nodes)
    };
    for n in [400, MAX_DEPTH + 1] {
        let mut r = Raster::default();
        let ids: Vec<_> = (1..=n as u64).collect();
        let wide = column_tree(&ids, false);
        let deep = column_tree(&ids, true);
        r.tree.upload(&wide).unwrap();
        c.zero("wide cold", || r.tree.refresh(180., 170., 1.).unwrap());
        assert_eq!(r.tree.layers.trace.len(), 7 * n);
        for next in [&deep, &wide] {
            c.zero(
                "redistribute fitting work across depths, from wire through compute",
                || {
                    r.tree.patch(&clear).unwrap();
                    r.tree.upload(next).unwrap();
                    r.tree.refresh(180., 170., 1.).unwrap();
                },
            );
            assert_eq!(r.tree.frames().count(), n);
            assert_eq!(r.tree.elements.slots[r.tree.root.unwrap()].stats.count, n);
        }
    }
    // Replacement must also discard an undrained workset without allocating.
    let ids: Vec<_> = (1..=(MAX_DEPTH + 1) as u64).collect();
    let deep = column_tree(&ids, true);
    let wide = column_tree(&ids, false);
    let mut r = Raster::default();
    r.tree.upload(&deep).unwrap();
    let ids: Vec<_> = (1..=(MAX_DEPTH + 2) as u64).collect();
    assert_eq!(
        r.tree.patch(&at(column_tree(&ids, true), 1)).unwrap_err(),
        "tree depth exceeds 512"
    );
    c.zero("drain work preserved by a rejected upload", || {
        r.tree.refresh(180., 170., 1.).unwrap()
    });
    assert_eq!(r.tree.frames().count(), MAX_DEPTH + 1);
    c.zero("replace pending work", || {
        r.tree.patch(&clear).unwrap();
        r.tree.upload(&deep).unwrap();
        r.tree.patch(&clear).unwrap();
        r.tree.upload(&wide).unwrap();
        r.tree.refresh(180., 170., 1.).unwrap();
    });
    assert_eq!(r.tree.frames().count(), MAX_DEPTH + 1);
    eprintln!(
        "alloc/realloc/free: Rust control {control:?}; Skia control {skia:?}; initial reservation {initial:?}; one-over text growth {growth:?}; one-over topology growth {topology_growth:?}; cold and fitting intervals (including topology) [0, 0, 0]"
    );
}

#[test]
fn fitting_editor_selection_and_five_installed_lines_use_no_heap() {
    heap_test(|counter| {
        let full = upload(&[node(
            1,
            10,
            block(&[px(1, 120.), px(2, 32.), vec![21, 0, 1, b'a']]),
            &[],
        )]);
        let mut t = Tree::for_session(0);
        Publisher::new(0).apply(&full, 1.).unwrap().install(&mut t);
        let k = t.root.unwrap();
        let key = Attachment(k, t.elements.slots[k].attachment);
        let field = t.elements.editors[&k].input.clone();
        let inbox = editor::Inbox::default();
        inbox.focus(Some(key));
        assert!(inbox.collect(&mut t));
        let frame = |t: &mut Tree| {
            t.refresh(120., 32., 1.).unwrap();
            t.seal().unwrap()
        };
        let first = frame(&mut t);
        let now = std::time::Instant::now();
        let preedit = ["猫", "é", "に本", "abc"].map(|s| editor::ImeBatch {
            preedit: Some(s.into()),
            cursor: Some((0, 0)),
            ..Default::default()
        });
        counter.zero(
            "pinned preedits do not mutate a value or allocate during layout",
            || {
                let pins = preedit.each_ref().map(|b| {
                    assert!(
                        inbox
                            .ime(
                                key,
                                b,
                                editor::Note {
                                    field: &field,
                                    now,
                                    emit: true,
                                    send: |_: &str| unreachable!()
                                }
                            )
                            .unwrap()
                    );
                    assert!(inbox.collect(&mut t));
                    frame(&mut t)
                });
                for s in &pins {
                    assert!(matches!(
                        s.navigation
                            .as_ref()
                            .unwrap()
                            .pick(key, [110., 5.], false, false),
                        Some(editor::Pick::Caret(1, false))
                    ));
                }
                assert!(inbox.cancel_preedit(key, &field));
                assert!(inbox.collect(&mut t));
                drop(pins);
                drop(frame(&mut t));
            },
        );
        counter.zero("five distinct line readers and selection/replacement",||{
            let frames=["b","x","猫","z"].map(|s|{assert!(inbox.append(key,&field,s,now,true,|_|()).unwrap());assert!(inbox.collect(&mut t));frame(&mut t)});
            for (i,s) in std::iter::once(&first).chain(&frames).enumerate(){
                assert!(matches!(s.navigation.as_ref().unwrap().pick(key,[100.,0.],false,false),Some(editor::Pick::Caret(n,false)) if n==i+1));
            }
            drop(frames);
            let shapes=t.layers.text.shapes;
            assert!(inbox.pick(key,&field,editor::Pick::Word(0)));assert!(inbox.collect(&mut t));let selection=frame(&mut t);
            assert_eq!(t.layers.text.shapes,shapes);
            for cmd in [editor::Command::Copy,editor::Command::Cut,editor::Command::Paste]{inbox.command(key,cmd,editor::Note{field:&field,now,emit:true,send:|_:&str|()}).unwrap();}
            assert!(inbox.collect(&mut t));drop((frame(&mut t),selection));
        });
    });
}

#[test]
fn five_binding_readers_keep_their_own_key_routes_without_layout_allocations() {
    use crate::{keys::CanonicalKey as K, tree::key_bindings::Phase};
    heap_test(|c| {
        let mut w = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let frames = ["a", "b", "c", "d", "e"].map(|route| {
            let raw = block(&[
                px(1, 20.),
                px(2, 20.),
                key_list(68, &[(route, "digit_1", 2, 1)]),
                soft_text(route),
            ]);
            let bytes = if t.root.is_none() {
                upload(&[node(1, 4, raw, &[])])
            } else {
                set(1, 4, raw)
            };
            w.apply(&bytes, 1.).unwrap().install(&mut t);
            let scene = c.zero(
                "refresh/seal a changed key-only binding with old readers",
                || {
                    t.refresh(20., 20., 1.).unwrap();
                    t.seal().unwrap()
                },
            );
            (route, scene)
        });
        c.zero("five installed key and modifier lookups", || {
            for (route, scene) in &frames {
                let n = scene.navigation.as_ref().unwrap();
                let s = n.tab(None, false).unwrap();
                let b = n.bindings(s.key);
                assert_eq!(n.virtual_key(s.key).unwrap().text.as_deref(), Some(*route));
                assert_eq!(b.winner(K::Digit1, Phase::Down, 3), Some(18));
                assert!(b.routes(K::Digit1, Phase::Down, 18).eq([*route]));
            }
        });
    })
}

#[test]
fn eight_multiline_fields_can_each_decorate_every_scalar_without_heap_growth() {
    heap_test(|counter| {
        let ids = (2..=9).collect::<Vec<_>>();
        let root = node(
            1,
            3,
            block(&[px(1, 80.), px(2, 48.), vec![7, 1], vec![47, 1], vec![48, 1]]),
            &ids,
        );
        let field = block(&[px(1, 1.), px(2, 6.), text("")[2..].to_vec()]);
        let wire = upload(
            &std::iter::once(root)
                .chain(ids.iter().map(|&id| node(id, 12, field.clone(), &[])))
                .collect::<Vec<_>>(),
        );
        let mut t = Tree::for_session(0);
        Publisher::new(80).apply(&wire, 1.).unwrap().install(&mut t);
        let inbox = editor::Inbox::default();
        let now = std::time::Instant::now();
        let letters = "W".repeat(editor::LIMIT);
        let frame = |t: &mut Tree| {
            t.refresh(80., 48., 1.).unwrap();
            t.seal().unwrap()
        };
        let old = frame(&mut t);
        let pixels = old.rasterize().unwrap();
        let full = counter.zero(
            "eight independent maximum predictions, wrap, decorate, and seal",
            || {
                for (&k, v) in &t.elements.editors {
                    let key = Attachment(k, t.elements.slots[k].attachment);
                    assert!(
                        inbox
                            .append(key, &v.input, &letters, now, false, |_| unreachable!())
                            .unwrap()
                    );
                }
                assert!(inbox.collect(&mut t));
                frame(&mut t)
            },
        );
        assert_eq!(t.elements.editors.len(), 8);
        assert!(t.elements.editors.values().all(|v| v.value == letters));
        assert!(old.rasterize().unwrap() == pixels);
        drop(full);
    });
}

#[test]
fn fitting_multiline_extremes_and_five_installed_line_tables_use_no_heap() {
    multiline_extremes(block(&[px(1, 1.), px(2, 20.), text("")[2..].to_vec()]));
}

#[test]
fn fitting_multiline_extremes_with_nested_scrollbars_use_no_heap() {
    multiline_extremes(block(&[
        px(1, 1.),
        px(2, 20.),
        vec![7, 1],
        vec![8, 1],
        text("")[2..].to_vec(),
    ]));
}

fn multiline_extremes(attrs: Bytes) {
    heap_test(|c| {
        // Force local recordings (including the inherited rules), not just
        // the flat drawing. A one-pixel field can put every glyph on a row.
        let full = upload(&[
            node(
                1,
                3,
                block(&[px(1, 80.), px(2, 64.), vec![8, 1], vec![47, 1], vec![48, 1]]),
                &[2],
            ),
            node(2, 12, attrs, &[]),
        ]);
        let mut t = Tree::for_session(0);
        Publisher::new(0).apply(&full, 1.).unwrap().install(&mut t);
        let k = t.elements.ids[&2];
        let key = Attachment(k, t.elements.slots[k].attachment);
        let field = t.elements.editors[&k].input.clone();
        let inbox = editor::Inbox::default();
        let now = std::time::Instant::now();
        let append = |s| inbox.append(key, &field, s, now, false, |_| unreachable!());
        let frame = |t: &mut Tree| {
            t.refresh(80., 64., 1.).unwrap();
            t.seal().unwrap()
        };
        let lines = "\n".repeat(editor::LIMIT);
        let letters = "a".repeat(editor::LIMIT);
        inbox.focus(Some(key));
        assert!(inbox.collect(&mut t));
        let first = frame(&mut t);
        c.zero(
            "incremental wraps, pinned picks and funded ASCII/LF extremes",
            || {
                let frames = ["a", "\n", "b", "\n"].map(|s| {
                    assert!(append(s).unwrap() && inbox.collect(&mut t));
                    frame(&mut t)
                });
                let pick = |s: &paint::Scene, y| {
                    s.navigation
                        .as_ref()
                        .unwrap()
                        .pick(key, [1e7, y], false, false)
                };
                for (n, s) in std::iter::once(&first).chain(&frames).enumerate() {
                    assert!(matches!(pick(s,1e7),Some(editor::Pick::Caret(i,false)) if i==n));
                }
                drop(frames);
                for value in [&lines, &letters] {
                    inbox.pick(key, &field, editor::Pick::Caret(0, false));
                    inbox.pick(key, &field, editor::Pick::Caret(editor::LIMIT, true));
                    assert!(append(value).unwrap());
                    // Still targeting the first, empty scene: navigate the largest
                    // prediction at its installed width without a fresh frame.
                    let nav = first.navigation.as_ref().unwrap();
                    assert!(nav.navigate(key, editor::Motion::Up, true, &inbox));
                    inbox.pick(key, &field, editor::Pick::Caret(editor::LIMIT, false));
                    assert!(inbox.collect(&mut t));
                    let last = frame(&mut t);
                    assert!(matches!(
                        pick(&last, 1e7),
                        Some(editor::Pick::Caret(editor::LIMIT, false))
                    ));
                    assert!(matches!(
                        pick(&first, 1e7),
                        Some(editor::Pick::Caret(0, false))
                    ));
                    assert_eq!(
                        append("!"),
                        Err("multiline value exceeds 65535 UTF-8 bytes")
                    );
                    let shapes = t.layers.text.shapes;
                    assert!(last.navigation.as_ref().unwrap().navigate(
                        key,
                        editor::Motion::Up,
                        true,
                        &inbox
                    ));
                    inbox.pick(key, &field, editor::Pick::Caret(0, true));
                    assert!(inbox.collect(&mut t));
                    drop(frame(&mut t));
                    assert_eq!(t.layers.text.shapes, shapes);
                }
            },
        );
    });
}

#[test]
fn five_slider_layouts_keep_independent_thumb_hits_without_heap_traffic() {
    heap_test(|c| {
        let mut writer = Publisher::new(0);
        let mut t = Tree::for_session(0);
        writer.apply(&slider::tree(0.), 1.).unwrap().install(&mut t);
        let pins = [0., 25., 50., 75., 100.].map(|v| {
            let patch = set(1, 13, slider::attrs(0., 100., v, 1.));
            writer.apply(&patch, 1.).unwrap().install(&mut t);
            c.zero("slider reflow and immutable publication", || {
                t.refresh(200., 40., 1.).unwrap();
                t.seal().unwrap()
            })
        });
        for (i, scene) in pins.iter().enumerate() {
            assert_eq!(
                scene
                    .hits
                    .target_at(scene.viewport, 5. + i as f32 * 45., 20.)
                    .unwrap()
                    .1,
                4
            );
        }
    });
}

#[test]
fn five_predicted_slider_values_share_the_stop_not_the_installed_thumb() {
    use crate::tree::slider::{Edit, Inbox};
    heap_test(|c| {
        let mut writer = Publisher::new(0);
        let mut t = Tree::for_session(0);
        writer.apply(&slider::tree(0.), 1.).unwrap().install(&mut t);
        let frame = |t: &mut Tree| {
            t.refresh(200., 40., 1.).unwrap();
            t.seal().unwrap()
        };
        let first = frame(&mut t);
        let nav = first.navigation.as_ref().unwrap();
        let key = nav.tab(None, false).unwrap().key;
        let (ep, track) = nav.slider(key).unwrap();
        assert_eq!(track, [10., 180.]);
        let inbox = Inbox::default();
        c.zero(
            "slider predictions, sparse handoff and five immutable scenes",
            || {
                let pins = [0.25, 0.5, 0.75, 1.].map(|r| {
                    assert!(
                        inbox
                            .edit(
                                key,
                                ep,
                                Edit::Point(r),
                                Some(crate::tree::slider::DEFAULT_TTL),
                                |v| assert_eq!(v, r * 100.)
                            )
                            .unwrap()
                    );
                    assert!(inbox.collect(&mut t));
                    frame(&mut t)
                });
                for (i, s) in std::iter::once(&first).chain(&pins).enumerate() {
                    assert!(nav.same_order(s.navigation.as_ref().unwrap()));
                    let x = 5. + 45. * i as f32;
                    assert_eq!(s.hits.target_at(s.viewport, x, 20.).unwrap().1, 4);
                }
            },
        );
        // An older tree echo keeps the endpoint's latest layout; a genuine
        // reset makes even a later input from the old installed scene harmless.
        for (v, expected) in [(50., 1.), (20., 0.2), (75., 0.2)] {
            writer
                .apply(&set(1, 13, slider::attrs(0., 100., v, 1.)), 1.)
                .unwrap()
                .install(&mut t);
            if v == 20. {
                assert!(
                    inbox
                        .edit(
                            key,
                            ep,
                            Edit::Point(0.9),
                            Some(crate::tree::slider::DEFAULT_TTL),
                            |_| {}
                        )
                        .unwrap()
                );
                assert!(!inbox.collect(&mut t));
            }
            assert_eq!(t.elements.sliders[&key.0].fraction, expected);
        }
        let block = t.elements.raw(key.0);
        assert_eq!(t.elements.attrs[key.0].slider_params(block).unwrap().1, 75.);
        assert_eq!(first.hits.target_at(first.viewport, 5., 20.).unwrap().1, 4);
    });
}

#[test]
fn five_mouse_readers_keep_their_own_hover_ancestry_and_release_geometry() {
    use interaction::Actions;
    heap_test(|c| {
        let parent = |on| block(&[px(1, 64.), px(2, 32.), vec![43, on]]);
        let child = |width, leave| {
            block(&[
                px(1, width),
                px(2, 32.),
                vec![42, 1],
                vec![43, 1],
                vec![44, leave],
            ])
        };
        let mut writer = Publisher::new(0);
        let mut tree = Tree::for_session(0);
        let frames = [
            (8., 1, 0),
            (16., 1, 1),
            (24., 0, 0),
            (32., 0, 1),
            (40., 1, 0),
        ]
        .map(|(width, on, leave)| {
            let wire = if tree.root.is_none() {
                upload(&[
                    node(1, 4, parent(1), &[2]),
                    node(2, 4, parent(on), &[3]),
                    node(3, 4, child(width, leave), &[]),
                ])
            } else {
                patch(
                    2,
                    2,
                    &[
                        node(2, 4, parent(on), &[3]),
                        attr_record(3, 4, child(width, leave)),
                    ],
                )
            };
            writer.apply(&wire, 1.).unwrap().install(&mut tree);
            let scene = c.zero("publish sparse hover parents and hit sites", || {
                tree.refresh(64., 32., 1.).unwrap();
                tree.seal().unwrap()
            });
            (width as f32, on, leave, scene)
        });
        c.zero(
            "read all five installed hover paths and release locations",
            || {
                for (width, on, leave, s) in &frames {
                    let nav = s.navigation.as_ref().unwrap();
                    assert!(nav.tab(None, false).is_none());
                    let at = |x, mask| s.hits.match_at(s.viewport, x, 3., mask);
                    let leaf = at(*width - 1., Actions::HOVER).unwrap();
                    assert_eq!(nav.listens_for_leave(leaf.key), *leave != 0);
                    let parent = at(*width + 1., Actions::HOVER).unwrap();
                    assert_eq!(parent.id, if *on == 1 { 2 } else { 1 });
                    let mut path = nav.hover_chain(leaf.key);
                    assert_eq!(path.next(), Some(leaf.key));
                    assert_eq!(path.next(), Some(parent.key));
                    assert_eq!(path.count(), usize::from(*on));
                    assert_eq!(at(*width - 1., Actions::MOUSE_UP).unwrap().id, 3);
                    assert!(at(*width + 1., Actions::MOUSE_UP).is_none());
                }
            },
        )
    })
}

#[test]
fn five_readers_pin_the_selected_style_not_the_next_pointer_or_document() {
    use interaction::{
        Actions,
        styles::{Inbox, Selection},
    };
    heap_test(|c| {
        let fields = block(&[
            px(1, 16.),
            px(2, 24.),
            vec![61, 1],
            state(46, &[number(31, 4.), number(16, 12.), color([0, 255, 0])]),
            state(59, &[number(31, 8.), color([0, 0, 255])]),
            state(60, &[number(31, 12.), color([255, 255, 255])]),
        ]);
        let wire = upload(&[
            node(1, 4, block(&[px(1, 64.), px(2, 24.)]), &[2]),
            node(2, 4, fields, &[3]),
            node(3, 5, text("a"), &[]),
        ]);
        let mut writer = Publisher::new(0);
        let mut tree = Tree::for_session(0);
        writer.apply(&wire, 1.).unwrap().install(&mut tree);
        let key = Attachment(tree.elements.ids[&2], 0);
        let inbox = Inbox::default();
        let frames = [0, 1, 3, 7, 2].map(|mask| {
            let mut selected = Selection::default();
            if mask & 1 != 0 {
                selected.over.push(key);
            }
            selected.focus = (mask & 2 != 0).then_some(key);
            selected.down = (mask & 4 != 0).then_some(key);
            let s = c.zero("select, resolve inherited strike, refresh and seal", || {
                inbox.post(&selected);
                inbox.collect(&mut tree, false);
                tree.refresh(64., 24., 1.).unwrap();
                tree.seal().unwrap()
            });
            (mask, s)
        });
        for (mask, s) in frames {
            let x = match mask {
                0 => 0,
                1 => 4,
                2 | 3 => 8,
                7 => 12,
                _ => unreachable!(),
            };
            let at = |x| s.hits.match_at(s.viewport, x, 2., Actions::PRESS);
            assert!(at(x as f32 - 1.).is_none());
            assert_eq!(at(x as f32 + 2.).unwrap().key, key);
            let expected = match mask {
                0 => [0; 4],
                1 => [0, 255, 0, 255],
                2 | 3 => [0, 0, 255, 255],
                7 => [255; 4],
                _ => unreachable!(),
            };
            let i = (22 * 64 + x + 2) * 4;
            assert_eq!(&s.rasterize().unwrap()[i..i + 4], &expected);
        }
        assert_eq!(tree.encode(), wire);
    })
}

#[test]
fn a_warm_composed_transform_pulse_through_seal_needs_no_heap() {
    use std::time::{Duration, Instant};
    heap_test(|c| {
        for kind in [
            "paint",
            "pixels",
            "shadows",
            "gradient_shadows",
            "svg",
            "enter",
            "fill_enter",
            "fill_change",
        ] {
            let entrance = matches!(kind, "enter" | "fill_enter" | "fill_change");
            let values = |x, y, alpha| {
                if kind == "svg" {
                    let stops = std::array::from_fn::<_, 181, _>(|i| [i as u8, x as u8, 255, 255]);
                    return block(&[super::motion::materials::gradient(&stops, x)]);
                }
                if kind == "gradient_shadows" {
                    let mut list = super::motion::materials::shadow(x, y, [15, 23, 42, 96]);
                    if x != 0. {
                        list.truncate(list.len() - 6);
                        list.extend_from_slice(
                            &super::motion::materials::gradient(&[[11, 22, 33, 255]; 181], 45.)
                                [1..],
                        );
                        list.push(1);
                    }
                    return block(&[list]);
                }
                if kind == "shadows" {
                    return block(&[super::motion::materials::shadow(x, y, [15, 23, 42, 96])]);
                }
                if matches!(kind, "fill_enter" | "fill_change") {
                    return block(&[if x == 0. { px(1, 20.) } else { vec![1, 0] }]);
                }
                if kind == "enter" {
                    return block(&[number(31, x), number(32, y), number(35, alpha)]);
                }
                let mut fields = vec![
                    number(31, x),
                    number(32, y),
                    number(35, alpha),
                    number(33, x),
                ];
                if kind == "pixels" {
                    fields.push(px(1, 40. + x));
                    fields.push(px(2, 20. + y));
                }
                block(&fields)
            };
            let mut spec = super::motion::keyframes(
                &[values(0., 0., 1.), values(40., 12., 0.25)],
                100.,
                "linear",
                &[u8::from(!entrance)],
            );
            if entrance {
                spec[0] = 66;
            }
            let wire = upload(&[
                node(1, 1, block(&[px(1, 150.), px(2, 80.)]), &[2, 3]),
                node(
                    2,
                    if kind == "svg" { 9 } else { 4 },
                    block(&[
                        px(1, 40.),
                        px(2, 20.),
                        if kind == "svg" {
                            super::images::path("test_assets/gradient_mask.svg")
                        } else {
                            color([255, 0, 0])
                        },
                        if kind == "svg" {
                            vec![64, 1]
                        } else {
                            vec![40, 1]
                        },
                        spec,
                    ]),
                    &[],
                ),
                node(
                    3,
                    4,
                    block(&[px(1, 20.), px(2, 20.), color([0, 0, 255])]),
                    &[],
                ),
            ]);
            let start = Instant::now();
            let mut t = Tree::for_session(0);
            let mut writer = Publisher::new(0);
            writer.apply(&wire, 1.).unwrap().install_at(&mut t, start);
            if kind == "svg" {
                let mut loader = super::images::image_loader(true, 0);
                super::images::load(&mut t, &mut loader);
            }
            let pulse = |t: &mut Tree, ms| {
                assert!(t.sample_motion(start + Duration::from_millis(ms)));
                t.refresh(150., 80., 1.).unwrap();
                (t.seal().unwrap(), t.motion_endpoints())
            };
            t.refresh(150., 80., 1.).unwrap();
            drop(t.seal().unwrap());
            t.motion_endpoints().observe(start);
            let (first, _) = pulse(&mut t, 10);
            if kind == "fill_change" {
                let latest = block(&[
                    px(1, 50.),
                    px(2, 20.),
                    color([255, 0, 0]),
                    vec![40, 1],
                    super::motion::sidebar::policy("width", 100., "linear"),
                ]);
                writer
                    .apply(&set(2, 4, latest), 1.)
                    .unwrap()
                    .install_at(&mut t, start + Duration::from_millis(10));
            }
            drop(pulse(&mut t, 20));
            for ms in [30, 40, 50, 60] {
                let (next, _) = c.zero("warm composed sample through seal", || pulse(&mut t, ms));
                drop(next);
            }
            if kind == "fill_change" {
                let (boundary, ends) = pulse(&mut t, 100);
                let at = start + Duration::from_millis(100);
                boundary.size_frame.observe(at);
                ends.observe(at);
                assert!(t.motion_active());
                drop(pulse(&mut t, 110));
                for ms in [120, 130, 140] {
                    let (next, _) = c.zero("warm width after fill handoff", || pulse(&mut t, ms));
                    drop(next);
                }
            }
            drop(first);
        }
    });
}

#[test]
fn presenting_several_warm_width_changes_through_seal_needs_no_heap() {
    use super::motion::sidebar::policy;
    use std::time::{Duration, Instant};
    heap_test(|c| {
        for (label, opacity, share) in [
            (false, false, false),
            (true, false, false),
            (false, true, false),
            (false, true, true),
        ] {
            let attrs = |w| {
                let mut fields = vec![
                    if label {
                        vec![1, 1]
                    } else if share && w == 80. {
                        vec![1, 0]
                    } else {
                        px(1, w)
                    },
                    px(2, 20.),
                    color([255, 0, 0]),
                    policy("width", 100., "linear"),
                ];
                if opacity {
                    fields.push(super::motion::scalar_spec(
                        35,
                        &[1., 0.],
                        100.,
                        "linear",
                        &[1],
                    ));
                }
                block(&fields)
            };
            let start = Instant::now();
            let doc = |w| {
                let words = if w == 20. {
                    ["L", "P"]
                } else {
                    ["Live ", "Preview"]
                };
                let mut rows = vec![
                    node(1, 1, block(&[px(1, 300.), px(2, 20.)]), &[2, 3]),
                    node(2, 4, attrs(w), if label { &[4] } else { &[] }),
                    node(3, 4, attrs(w), if label { &[5] } else { &[] }),
                ];
                if label {
                    rows.extend([
                        node(4, 5, text(words[0]), &[]),
                        node(5, 5, text(words[1]), &[]),
                    ]);
                }
                upload(&rows)
            };
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(0);
            p.apply(&doc(20.), 1.).unwrap().install_at(&mut t, start);
            let pulse = |t: &mut Tree, ms| {
                let at = start + Duration::from_millis(ms);
                t.sample_motion(at);
                t.refresh(300., 20., 1.).unwrap();
                let s = t.seal().unwrap();
                s.size_frame.observe(at);
                s
            };
            let pin = pulse(&mut t, 0);
            t.motion_endpoints().observe(start);
            p.apply(&at(doc(80.), 1), 1.)
                .unwrap()
                .install_at(&mut t, start);
            drop(pulse(&mut t, 0));
            drop(pulse(&mut t, 10));
            for ms in [20, 30, 40, 50] {
                let s = c.zero("sample, seal and observe two changes", || pulse(&mut t, ms));
                drop(s);
            }
            drop(pin);
        }
    })
}

#[test]
fn a_warm_height_reveal_reuses_the_wrapped_lines_and_scene_banks() {
    use super::motion::accordion::{panel, toggle};
    use std::time::{Duration, Instant};
    heap_test(|c| {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let start = Instant::now();
        let pulse = |t: &mut Tree, ms| {
            let at = start + Duration::from_millis(ms);
            t.sample_motion(at);
            t.refresh(160., 200., 1.).unwrap();
            let s = t.seal().unwrap();
            s.size_frame.observe(at);
            s
        };
        p.apply(&panel(false, None), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let pin = pulse(&mut t, 0);
        p.apply(&toggle(true), 1.)
            .unwrap()
            .install_at(&mut t, start);
        drop(pulse(&mut t, 0));
        drop(pulse(&mut t, 10));
        for ms in [50, 100, 150, 200] {
            drop(
                c.zero("sample, seal and observe a wrapping height change", || {
                    pulse(&mut t, ms)
                }),
            );
        }
        drop(pin);
    });
}

#[test]
fn pinned_finite_pairs_sample_in_flow_without_warm_heap_traffic() {
    use std::time::{Duration, Instant};
    heap_test(|counter| {
        for wire in [
            super::motion::adjacent::doc(1, [3, 2], 2000., "linear"),
            super::motion::literal_peer::heap_wire(),
            super::motion::literal_peer::foreign::loop_wire(),
            super::motion::viewport::natural::doc(1, 400.),
            super::motion::viewport::natural::doc(2, 400.),
            super::motion::viewport::distribution::doc(1, false, "ease_in_out"),
            super::motion::viewport::distribution::doc(2, true, "ease_out"),
            super::motion::viewport::upward::doc(1, [2, 3], 1000., 400., ["ease_out", "ease_in"]),
            super::motion::viewport::upward::doc(2, [3, 2], 1000., 400., ["ease_out", "ease_in"]),
            super::motion::feedback::heap_wire(),
            super::motion::pixel_goal::heap_wire(),
        ] {
            let at = Instant::now();
            let mut t = Tree::for_session(0);
            Publisher::new(0)
                .apply(&wire, 1.)
                .unwrap()
                .install_at(&mut t, at);
            let pulse = |t: &mut Tree, ms| {
                t.sample_motion(at + Duration::from_millis(ms));
                t.refresh(600., 12., 1.).unwrap();
                t.seal().unwrap()
            };
            let pin = pulse(&mut t, 0);
            pin.size_frame.observe(at);
            t.motion_endpoints().observe(at);
            drop(pulse(&mut t, 10));
            drop(pulse(&mut t, 20));
            for ms in [250, 500, 999, 1000, 1500, 1900] {
                drop(counter.zero("finite pair sample through seal", || pulse(&mut t, ms)));
            }
            drop(pin);
        }
    });
}

#[test]
fn synchronous_fill_and_paint_only_retries_need_no_warm_heap_traffic() {
    use std::time::{Duration, Instant};
    heap_test(|counter| {
        for paint_only in [false, true] {
            let moving = |rgb| {
                let (width, spec) = if paint_only {
                    (
                        px(1, 40.),
                        motion::scalar_spec(35, &[0., 1.], 1000., "linear", &[0]),
                    )
                } else {
                    (
                        vec![1, 0],
                        motion::keyframes(
                            &[block(&[px(1, 40.)]), block(&[vec![1, 0]])],
                            1000.,
                            "linear",
                            &[0],
                        ),
                    )
                };
                block(&[width, px(2, 12.), color(rgb), vec![40, 1], spec])
            };
            let wire = upload(&[
                node(1, 1, block(&[px(1, 600.), px(2, 12.)]), &[2, 3]),
                node(2, 4, moving([255, 0, 0]), &[]),
                node(
                    3,
                    4,
                    if paint_only {
                        block(&[vec![1, 0], px(2, 12.), color([0, 0, 255]), vec![40, 1]])
                    } else {
                        moving([0, 0, 255])
                    },
                    &[],
                ),
            ]);
            let mut t = Tree::for_session(0);
            let start = Instant::now();
            Publisher::new(0)
                .apply(&wire, 1.)
                .unwrap()
                .install_at(&mut t, start);
            let at = |ms| start + Duration::from_millis(ms);
            let pulse = |t: &mut Tree, ms| {
                t.sample_motion(at(ms));
                t.refresh(600., 12., 1.).unwrap();
                t.seal().unwrap()
            };
            let old = pulse(&mut t, 0);
            let first = old.rasterize().unwrap();
            t.motion_endpoints().observe(start);
            drop(pulse(&mut t, 10));
            drop(pulse(&mut t, 20));
            let mut installed = old.clone();
            for (ms, install) in [
                (250, true),
                (500, false),
                (500, true),
                (750, true),
                (1000, true),
            ] {
                let s = counter.zero("warm pair sample through seal", || pulse(&mut t, ms));
                let (width, peer, alpha) = if paint_only {
                    assert_paint_only(&t);
                    (40., 560., (255. * ms as f32 / 1000.).round() as u8)
                } else {
                    let share = 40. + 260. * ms as f32 / 1000.;
                    (share, share, 255)
                };
                let a = t.frame_by_id(2);
                let b = t.frame_by_id(3);
                assert_eq!((a.width, b.x, b.width), (width, width, peer));
                let pixels = s.rasterize().unwrap();
                let row = &pixels.as_chunks::<4>().0[..600];
                let split = width as usize;
                assert!(row[..split].iter().all(|p| *p == [alpha, 0, 0, alpha]));
                assert!(
                    row[split..split + peer as usize]
                        .iter()
                        .all(|p| *p == [0, 0, 255, 255])
                );
                assert!(row[split + peer as usize..].iter().all(|p| *p == [0; 4]));
                let (_, id, x, y) = s.hits.target_at(s.viewport, width + 2., 3.).unwrap();
                assert_eq!((id, x, y), (3, 2., 3.));
                if install {
                    t.motion_endpoints().observe(at(ms));
                    installed = s;
                } else {
                    drop(t.motion_endpoints());
                    drop(s);
                    // The discarded midpoint cannot replace the quarter pose.
                    let quarter = installed.rasterize().unwrap();
                    assert_eq!(quarter[3], if paint_only { 64 } else { 255 });
                    let edge = if paint_only { 40. } else { 105. };
                    let pick = installed
                        .hits
                        .target_at(installed.viewport, edge + 2., 3.)
                        .unwrap();
                    assert_eq!((pick.1, pick.2), (3, 2.));
                    assert!(t.motion_active());
                }
                assert!(old.rasterize().unwrap() == first);
                assert_eq!(old.hits.target_at(old.viewport, 42., 3.).unwrap().1, 3);
            }
            assert!(!t.motion_active());
        }
    });
}

#[test]
fn editor_table_workspace() {
    heap_test(|counter| {
        let wires = std::env::var_os("EDITOR_WIRE");
        let (full, edit) = if let Some(path) = wires {
            let path = std::path::Path::new(&path);
            (
                std::fs::read(path).unwrap(),
                std::fs::read(path.with_extension("patch")).unwrap(),
            )
        } else {
            let field = |s| block(&[vec![1, 0], px(2, 20.), text(s)[2..].to_vec()]);
            (
                upload(&[
                    node(1, 3, block(&[vec![1, 0], vec![2, 0], vec![7, 1]]), &[2, 3]),
                    node(2, 10, field("1"), &[]),
                    node(3, 10, field("2"), &[]),
                ]),
                set(3, 10, field("43")),
            )
        };
        let storage = storage::Storage::default();
        let percent = std::env::var("EDITOR_HEADROOM").map_or(80, |n| n.parse().unwrap());
        let mut writer = Publisher::with_storage(percent, storage.clone());
        let mut t = Tree::for_session(0);
        let frame = |t: &mut Tree| {
            t.refresh(320., 240., 1.).unwrap();
            t.seal().unwrap()
        };
        let (mount, calls) = counter.measure(|| writer.apply_at(&full, 1., Some(240.)));
        let traffic = (counter.requested)();
        mount.unwrap().install(&mut t);
        let shown = frame(&mut t);
        let pixels = shown.rasterize().unwrap();
        let ((), patch) = counter.measure(|| {
            writer
                .apply_with_frame(&edit, 1., Some(240.), shown.exit_frame.clone())
                .unwrap()
                .install(&mut t)
        });
        let patch_bytes = (counter.requested)();
        let next = frame(&mut t);
        assert_eq!(pixels, shown.rasterize().unwrap());
        assert_eq!(pixels.len(), next.rasterize().unwrap().len());
        if let Some((key, field)) = next.navigation.as_ref().and_then(|nav| {
            let key = nav.tab(None, false)?.key;
            Some((key, nav.editor(key)?.clone()))
        }) {
            let inbox = editor::Inbox::default();
            let before = storage.workspace.bytes();
            let mut timings = [0u128; 32];
            for sample in &mut timings {
                let start = std::time::Instant::now();
                let current = counter.zero(
                    "typing through collection, layout and seal with table readers pinned",
                    || {
                        assert!(
                            inbox
                                .append(key, &field, "x", start, false, |_| unreachable!())
                                .unwrap()
                        );
                        assert!(inbox.collect(&mut t));
                        frame(&mut t)
                    },
                );
                *sample = start.elapsed().as_micros();
                assert!(
                    current
                        .exit_frame
                        .values
                        .as_ref()
                        .unwrap()
                        .get(key.0)
                        .unwrap()
                        .ends_with('x')
                );
            }
            assert_eq!(storage.workspace.bytes(), before);
            assert_eq!(pixels, shown.rasterize().unwrap());
            timings.sort_unstable();
            eprintln!(
                "32 fitting input/collect/layout/seal turns: p50={} p95={} us; no allocator calls",
                timings[15], timings[30]
            );
        }
        if std::env::var_os("EDITOR_FILL").is_some() {
            // Every value at maximum, with no intervening display or echo.
            let inbox = editor::Inbox::default();
            let fill = "W".repeat(editor::LIMIT);
            let start = std::time::Instant::now();
            let all = counter.zero("simultaneous independent maximum predictions", || {
                for (&k, v) in &t.elements.editors {
                    let key = Attachment(k, t.elements.slots[k].attachment);
                    let suffix = &fill[v.value.len()..];
                    assert!(
                        inbox
                            .append(key, &v.input, suffix, start, false, |_| unreachable!())
                            .unwrap()
                    );
                }
                assert!(inbox.collect(&mut t));
                frame(&mut t)
            });
            let image = all.exit_frame.values.as_ref().unwrap();
            assert!(
                t.elements
                    .editors
                    .keys()
                    .all(|&k| image.get(k).unwrap().len() == editor::LIMIT)
            );
            assert_eq!(pixels, shown.rasterize().unwrap());
            assert_eq!(pixels.len(), all.rasterize().unwrap().len());
            eprintln!(
                "{} maximum fields, no allocator calls through seal",
                t.elements.editors.len()
            );
        }
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        eprintln!(
            "editor table: headroom={percent} mount={calls:?}/{traffic} patch={patch:?}/{patch_bytes} document={:?} workspace={:?} {}",
            storage.document.bytes(),
            storage.workspace.bytes(),
            status.lines().find(|l| l.starts_with("VmHWM")).unwrap()
        );
    });
}

#[test]
fn independent_maximum_editor_predictions_survive_a_staged_reorder_and_replacement() {
    heap_test(|counter| {
        let mut writer = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let field = |s| block(&[px(1, 120.), px(2, 24.), text(s)[2..].to_vec()]);
        writer
            .apply(
                &upload(&[
                    node(1, 3, block(&[vec![1, 0]]), &[2, 3]),
                    node(2, 10, field(""), &[]),
                    node(3, 10, field(""), &[]),
                ]),
                1.,
            )
            .unwrap()
            .install(&mut t);
        let [a, b] = [2, 3].map(|id| {
            let k = t.elements.ids[&id];
            Attachment(k, t.elements.slots[k].attachment)
        });
        let inbox = editor::Inbox::default();
        let frame = |t: &mut Tree| {
            t.refresh(120., 48., 1.).unwrap();
            t.seal().unwrap()
        };
        let old = frame(&mut t);
        let patch = patch(1, 1, &[edges(1, 3, &[3, 2])]);
        let next = writer.apply(&patch, 1.).unwrap();
        let ascii = "a".repeat(editor::LIMIT);
        let unicode = "猫".repeat(editor::LIMIT / 3);
        let now = std::time::Instant::now();
        let [left, right] = [a, b].map(|key| t.elements.editors[&key.0].input.clone());
        counter.zero("both maximum commits before either is collected", || {
            for (key, f, value) in [(a, &left, &ascii), (b, &right, &unicode)] {
                inbox.focus(Some(key));
                assert!(
                    inbox
                        .append(key, f, value, now, true, |s| assert_eq!(s, value))
                        .unwrap()
                );
                assert_eq!(
                    inbox.append(key, f, "x", now, true, |_| unreachable!()),
                    Err("single-line value exceeds 65535 UTF-8 bytes")
                );
            }
        });
        next.install(&mut t);
        let full = counter.zero("collect and seal two independent maximum edits", || {
            assert!(inbox.collect(&mut t));
            frame(&mut t)
        });
        let check = |s: &paint::Scene, x: &str, y: &str| {
            let values = s.exit_frame.values.as_ref().unwrap();
            assert_eq!(values.get(a.0), Some(x));
            assert_eq!(values.get(b.0), Some(y));
        };
        check(&old, "", "");
        check(&full, &ascii, &unicode);
        let fresh = writer.apply(&set(2, 10, field("replacement")), 1.).unwrap();
        assert!(inbox.pick(a, &left, editor::Pick::Caret(0, true)));
        assert!(
            inbox
                .append(a, &left, "a", now, false, |_| unreachable!())
                .unwrap()
        );
        fresh.install(&mut t);
        assert!(!inbox.collect(&mut t));
        let replaced = frame(&mut t);
        check(&replaced, "replacement", &unicode);
        check(&full, &ascii, &unicode);
        assert!(!std::sync::Arc::ptr_eq(
            &left,
            &t.elements.editors[&a.0].input
        ));
    });
}

#[test]
fn five_short_long_and_marked_editor_readers_keep_their_own_reveal_and_picks() {
    heap_test(|counter| {
        let mut t = Tree::for_session(0);
        let initial = "i".repeat(editor::INLINE - 1);
        let doc = upload(&[node(
            1,
            10,
            block(&[px(1, 120.), px(2, 32.), text(&initial)[2..].to_vec()]),
            &[],
        )]);
        Publisher::new(0).apply(&doc, 1.).unwrap().install(&mut t);
        let k = t.root.unwrap();
        let key = Attachment(k, t.elements.slots[k].attachment);
        let field = t.elements.editors[&k].input.clone();
        let inbox = editor::Inbox::default();
        inbox.focus(Some(key));
        let now = std::time::Instant::now();
        let mark = editor::ImeBatch {
            preedit: Some("かんじ".into()),
            cursor: Some((3, 3)),
            ..Default::default()
        };
        let frame = |t: &mut Tree| {
            assert!(inbox.collect(t));
            t.refresh(120., 32., 1.).unwrap();
            t.seal().unwrap()
        };
        let first = frame(&mut t);
        let pins = counter.zero("inline boundary, long values, IME and cancellation", || {
            let [second, third] = ["W", "猫"].map(|s| {
                assert!(inbox.append(key, &field, s, now, true, |_| {}).unwrap());
                frame(&mut t)
            });
            assert!(
                inbox
                    .ime(
                        key,
                        &mark,
                        editor::Note {
                            field: &field,
                            emit: true,
                            now,
                            send: |_: &str| unreachable!()
                        }
                    )
                    .unwrap()
            );
            let marked = frame(&mut t);
            assert!(inbox.cancel_preedit(key, &field));
            [first, second, third, marked, frame(&mut t)]
        });
        counter.zero("pinned caret and word lookup",||{
            for (s,n) in pins.iter().zip([255,256,257,257,257]) {
                let nav=s.navigation.as_ref().unwrap();
                assert!(matches!(nav.pick(key,[120.,6.],false,true),Some(editor::Pick::Caret(i,true)) if i==n));
                assert!(matches!(nav.pick(key,[120.,6.],true,false),Some(editor::Pick::Word(i)) if i==n-1||i==n));
            }
        });
        let images = pins.each_ref().map(|s| s.rasterize().unwrap());
        assert_eq!(images[2], images[4]);
        assert_ne!(images[2], images[3]);
        assert_ne!(images[0], images[1]);
        assert_ne!(images[1], images[2]);
    });
}
