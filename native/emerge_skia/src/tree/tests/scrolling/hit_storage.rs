//! Public-wire ingress on both paths. Inspect the pre-pack capacity, not just
//! the length of the resulting hit stream (a growing Vec would still match).
use super::*;

pub(in crate::tree::tests) fn document(n: u64, labels: bool, port: bool, click: bool) -> Bytes {
    rows_at(1, n, labels, port, click)
}
fn rows_at(id: u64, n: u64, labels: bool, port: bool, click: bool) -> Bytes {
    let rows = (0..n).map(|i| id + 1 + i * 3).collect::<Vec<_>>();
    let root = block(&[px(1, 320.), px(2, 176.), vec![7, u8::from(port)]]);
    let row = block(&[px(1, 320.), px(2, 32.), vec![40, u8::from(click)]]);
    upload(
        &std::iter::once(node(id, 3, root, &rows))
            .chain(rows.iter().flat_map(|&id| {
                let kids = [id + 1, id + 2];
                std::iter::once(node(id, 1, row.clone(), if labels { &kids } else { &[] })).chain(
                    kids.into_iter()
                        .filter(move |_| labels)
                        .map(|child| node(child, 5, text("label"), &[])),
                )
            }))
            .collect::<Vec<_>>(),
    )
}
fn apply(t: &mut Tree, writer: &mut Option<Publisher>, bytes: &[u8]) {
    if let Some(writer) = writer {
        writer.apply(bytes, 1.).unwrap().install(t);
    } else {
        t.patch(bytes).unwrap();
    }
}
fn setup(live: bool) -> (Tree, Option<Publisher>) {
    if live {
        (Tree::for_session(0), Some(Publisher::new(80)))
    } else {
        (Tree::with_headroom(80), None)
    }
}
#[test]
fn flat_hit_reservation_changes_with_routes_not_passive_children() {
    for live in [false, true] {
        for (labels, click) in [(false, true), (true, true), (true, false)] {
            let (mut t, mut p) = setup(live);
            apply(&mut t, &mut p, &document(32, labels, false, click));
            let cap = t.output.hit_ledger().flat;
            assert_eq!(cap.len(), if live { 6 } else { 2 });
            assert!(cap.iter().all(|c| c[0] == if click { 58 } else { 0 }));
            t.refresh(320., 176., 1.).unwrap();
            assert_eq!(t.output.hit_ledger().flat, cap);
            if !click {
                apply(
                    &mut t,
                    &mut p,
                    &set(2, 1, block(&[px(1, 320.), px(2, 32.), vec![40, 1]])),
                );
                t.refresh(320., 176., 1.).unwrap();
                let scene = t.seal().unwrap();
                assert_eq!(
                    scene.hits.listener_at(scene.viewport, 5., 5.).unwrap().id,
                    2
                );
                assert_eq!(t.output.hit_ledger().flat[0][0], 2);
            }
        }
    }
}
fn at(s: &paint::Scene, x: f32, y: f32) -> u64 {
    s.hits.listener_at(s.viewport, x, y).unwrap().id
}
#[test]
fn hit_reservation_packed_windows_pin_members_not_previously_visited_rows() {
    for live in [false, true] {
        let (mut t, mut p) = setup(live);
        apply(&mut t, &mut p, &document(256, true, true, true));
        assert!(t.layers.parts.compact());
        assert_eq!(t.listener_slots()[0].0, 1); // only the port shell
        let cold = t.output.hit_ledger();
        assert!(cold.flat.iter().all(|v| v[0] == 8));
        assert_eq!(cold.compiler[0], 4);
        assert_eq!(cold.headers, (0, 0));
        assert_eq!(cold.hits, [(0, 0); 2]);
        assert_eq!(cold.members.map(|v| v.1), [9, 0]);
        assert_eq!(t.layers.hit_locals.capacity(), 0);
        assert!(cold.shared_order.1 > 0); // drawing still owns an ordinal tree
        t.refresh(320., 176., 1.).unwrap();
        let mut pins = Vec::new();
        for (i, row) in [0, 41, 131, 197, 245].into_iter().enumerate() {
            paint::ROW_HIT_READS.set(0);
            if i != 0 {
                recordings::move_to(&mut t, 1, 32. * row as f64 + 1.25, i as u64);
                t.refresh(320., 176., 1.).unwrap();
            }
            let frame = t.seal().unwrap();
            assert_eq!(at(&frame, 5., 5.), 2 + 3 * row);
            if i != 0 {
                // Two binary searches plus two passes over the aperture.
                assert!((1..=2 * 10 + 2 * 7).contains(&paint::ROW_HIT_READS.get()));
            }
            assert_eq!(t.output.hit_ledger().flat, cold.flat);
            if live {
                pins.push(frame);
            }
        }
        for (old, row) in pins.iter().zip([0, 41, 131, 197, 245]) {
            assert_eq!(at(old, 5., 5.), 2 + 3 * row);
        }
        let hot = t.output.hit_ledger();
        eprintln!("live={live}: {hot:?}");
        assert_eq!(hot.members[0].0, if live { 5 } else { 1 }); // one selected leaf per version
        assert_eq!(hot.members[1].0, 0); // no old visited-order forks in the sealed window
        drop(pins);
        recordings::move_to(&mut t, 1, 0., 6);
        apply(
            &mut t,
            &mut p,
            &order(1, 3, &(0..256).rev().map(|i| 2 + i * 3).collect::<Vec<_>>()),
        );
        t.refresh(320., 176., 1.).unwrap();
        let frame = t.seal().unwrap();
        assert_eq!(at(&frame, 5., 5.), 767);
        let source = frame.hits.listener_at(frame.viewport, 5., 5.).unwrap();
        assert_eq!(
            frame.hits.captured(source.key, 40.5, 50.).unwrap().local,
            [40.5, 50.]
        );
        drop(frame);
        // A listener in a formerly passive child needs an ordinary program
        // and Children call, even though row and key counts are unchanged.
        apply(
            &mut t,
            &mut p,
            &set(768, 5, block(&[px(1, 50.), px(2, 32.), vec![40, 1]])),
        );
        t.refresh(320., 176., 1.).unwrap();
        assert_eq!(at(&t.seal().unwrap(), 5., 5.), 768);
        assert!(t.output.hit_ledger().headers.0 > 0);
        assert!(!t.layers.parts.compact());
        assert!(t.listener_slots()[0].0 >= t.elements.attached_count());
    }
}

#[test]
fn dense_members_keep_reverse_priority_and_captured_identity_across_pages() {
    // Same nominal row pitch as the sparse port, but every declared offset
    // places its body at y=0. Seven entries would silently drop 89 captures.
    let rows = (2..98).collect::<Vec<_>>();
    let bytes = upload(
        &std::iter::once(node(
            1,
            3,
            block(&[px(1, 320.), px(2, 176.), vec![7, 1]]),
            &rows,
        ))
        .chain(rows.iter().enumerate().map(|(i, &id)| {
            node(
                id,
                1,
                block(&[
                    px(1, 320.),
                    px(2, 32.),
                    number(32, -32. * i as f64),
                    vec![40, 1],
                ]),
                &[],
            )
        }))
        .collect::<Vec<_>>(),
    );
    let (mut t, mut p) = setup(true);
    apply(&mut t, &mut p, &bytes);
    t.refresh(320., 176., 1.).unwrap();
    let old = t.seal().unwrap();
    assert_eq!(at(&old, 4., 4.), 97);
    let ledger = t.output.hit_ledger();
    assert_eq!(ledger.members.map(|x| x.0), [3, 2]);
    let key = t.elements.ids[&2];
    let key = Attachment(key, t.elements.slots[key].attachment);
    assert_eq!(old.hits.captured(key, 42., 36.).unwrap().local, [42., 36.]);
    t.refresh(100., 50., 1.5).unwrap();
    let new = t.seal().unwrap();
    assert_eq!(at(&new, 9., 12.), 97);
    assert_eq!(new.hits.captured(key, 9., 12.).unwrap().local, [6., 8.]);
    assert_eq!(old.hits.captured(key, 9., 12.).unwrap().local, [9., 12.]);
}

#[test]
fn a_sparse_listener_can_migrate_without_leaking_hidden_child_calls() {
    let mut t = Tree::with_headroom(0);
    t.upload(&document(256, true, true, false)).unwrap();
    let child = |id, on| set(id, 5, block(&[px(1, 40.), px(2, 32.), vec![40, on]]));
    t.patch(&child(3, 1)).unwrap();
    t.refresh(320., 176., 1.).unwrap();
    let reserve = t.output.hit_ledger().headers.1;
    for i in 1..36 {
        // Hide the old split shell *before* withdrawing its sole listener.
        recordings::move_to(&mut t, 1, (i * 7 * 32) as f64, i);
        t.refresh(320., 176., 1.).unwrap();
        t.patch(&child(3 + (i - 1) * 21, 0)).unwrap();
        t.patch(&child(3 + i * 21, 1)).unwrap();
        t.refresh(320., 176., 1.).unwrap();
        let scene = t.seal().unwrap();
        assert_eq!(at(&scene, 5., 5.), 3 + i * 21);
        assert_eq!(t.output.hit_ledger().headers.1, reserve);
    }
}

#[test]
fn resize_reprices_a_fill_aperture_before_installation() {
    // Unequal pitch, no authored port cap. Prove against the small display
    // then install at another height and scale with the old scene pinned.
    let rows = (2..258).collect::<Vec<_>>();
    let doc = upload(
        &std::iter::once(node(
            1,
            3,
            block(&[px(1, 320.), vec![2, 0], vec![7, 1]]),
            &rows,
        ))
        .chain(rows.iter().enumerate().map(|(i, &id)| {
            node(
                id,
                1,
                block(&[
                    px(1, 320.),
                    px(2, if i % 2 == 0 { 16. } else { 32. }),
                    vec![40, 1],
                ]),
                &[],
            )
        }))
        .collect::<Vec<_>>(),
    );
    let install = |storage: storage::Storage| {
        let mut t = Tree::for_session(0);
        Publisher::with_storage(0, storage)
            .apply_at(&doc, 1., Some(32.))
            .unwrap()
            .install(&mut t);
        t.refresh(320., 32., 1.).unwrap();
        t
    };
    let storage = storage::Storage::default();
    let mut t = install(storage.clone());
    let small = storage.workspace.bytes().0;
    let old = t.seal().unwrap();
    assert_eq!(t.output.hit_ledger().members.map(|v| v.1), [9, 0]);
    t.refresh(320., 960., 0.5).unwrap();
    assert!(storage.workspace.bytes().0 > small);
    let tall = t.seal().unwrap();
    assert_eq!(at(&tall, 5., 959.), 81);
    assert_eq!(at(&old, 5., 31.), 3);
    drop(t);
    drop(tall);
    assert!(storage.workspace.bytes().0 > small); // same grant pinned by old reader
    drop(old);
    assert_eq!(storage.workspace.bytes().0, 0);

    let mut tight = install(storage::Storage::with_limits(1 << 24, 2 * small, 1 << 20));
    let installed = tight.seal().unwrap();
    assert_eq!(tight.refresh(320., 960., 0.5).unwrap_err(), storage::LIMIT);
    assert_eq!(tight.layers.viewport.height, 32.);
    assert_eq!(at(&installed, 5., 31.), 3);
    tight.refresh(320., 32., 1.).unwrap();
    assert_eq!(at(&tight.seal().unwrap(), 5., 31.), 3);
}

// A necessary gate, not a total-memory estimator. Run on the exact public
// wire under normal limits. The public combined check also holds BEAM routes.
#[test]
#[ignore = "set ROWS_WIRE to the 20k public upload on a qualified host"]
fn installed_listener_budget_lower_bound() {
    const BUDGET: usize = 20 * 1024 * 1024;
    let storage = storage::Storage::default();
    let mut t = Tree::for_session(0);
    let mut p = Some(Publisher::with_storage(80, storage.clone()));
    let wire = std::fs::read(std::env::var_os("ROWS_WIRE").expect("ROWS_WIRE")).unwrap();
    apply(&mut t, &mut p, &wire);
    t.refresh(320., 176., 1.).unwrap();
    let scene = t.seal().unwrap();
    let rows = t.elements.children(t.root.unwrap());
    assert_eq!(rows.len(), 20_000);
    assert_eq!(t.elements.attached_count(), 60_001);
    assert_eq!(at(&scene, 5., 5.), t.elements.slots[rows[0]].id);

    let version = t.elements.attrs.version.as_ref().unwrap();
    let mut seen = std::collections::HashSet::new();
    let raw: usize = t
        .elements
        .slots
        .iter()
        .filter_map(|(k, _)| {
            let block = &version.get(k).unwrap().block;
            seen.insert(std::sync::Arc::as_ptr(block))
                .then_some(if block.raw.spilled() {
                    block.raw.capacity()
                } else {
                    0
                })
        })
        .sum();
    eprintln!(
        "EMRG v{}: {} installed blocks x {} B + {raw} out-of-line raw bytes; document / workspace credits (current, peak): {:?} / {:?}",
        wire[4],
        seen.len(),
        size_of::<declaration::Block>(),
        storage.document.bytes(),
        storage.workspace.bytes()
    );
    if wire[4] == 11 {
        assert_eq!(seen.len(), 20_003);
    }
    t.output.profile_recording_banks();

    let cache = &t.layers.hit_locals;
    let (occupied, slots, stride) = (cache.len(), cache.capacity(), size_of::<paint::Local>());
    let ledger = t.output.hit_ledger();
    // Same page capacity as the 256-row control, including replacement overlap.
    assert_eq!(ledger.members, [(1, 9), (0, 0)]);
    let idle = ledger.free_member_bytes;
    // Complex mutable records are now a separate store. On a fresh packed
    // upload there must be no addressable hit locals, occupied or spare.
    assert_eq!(slots, 0);
    let layout = t.listener_slots();
    let writer = p.as_ref().unwrap().listener_slots();
    let inline: usize = layout
        .iter()
        .chain(&writer)
        .map(|(n, stride)| n * stride)
        .sum();
    let floor = inline + slots * stride + t.output.listener_banks().into_iter().sum::<usize>();
    eprintln!(
        "listener slots (composition, visibility, projected, layout mounts, writer mounts, writer edits, current records): {layout:?} {writer:?}"
    );
    eprintln!(
        "hit cache: {occupied} occupied / {slots} reserved x {stride} bytes; idle member leaf payload: {idle} bytes; Rust listener backing >= {floor} bytes (gate < {BUDGET})"
    );
    // Follow public-wire identities across disjoint installed windows. Keep
    // the first frame pinned while jumping and returning.
    let last = t.elements.slots[*rows.last().unwrap()].id;
    assert!(set_input(&mut t, 1, [0., 1.], 1, None));
    t.refresh(320., 176., 1.).unwrap();
    let end = t.seal().unwrap();
    let target = end.hits.listener_at(end.viewport, 5., 171.).unwrap();
    assert_eq!((target.id, target.local), (last, [5., 27.]));
    assert!(set_input(&mut t, 1, [0., 0.], 2, None));
    t.refresh(320., 176., 1.).unwrap();
    let back = t.seal().unwrap();
    let target = back.hits.listener_at(back.viewport, 5., 5.).unwrap();
    assert_eq!((target.id, target.local), (at(&scene, 5., 5.), [5., 5.]));
    assert_eq!(back.rasterize().unwrap(), scene.rasterize().unwrap());
    assert!(
        floor < BUDGET,
        "Rust alone exceeds the combined listener budget"
    );
    eprintln!("Lower bound below budget: inconclusive without the other costs and peak overlap.");
}

#[test]
#[ignore = "requires ROWS_WIRE; cold install, census outside timed interval"]
fn profile_retained_measurements() {
    let (mut t, mut p) = setup(true);
    let wire = std::fs::read(std::env::var_os("ROWS_WIRE").expect("ROWS_WIRE")).unwrap();
    let start = std::time::Instant::now();
    apply(&mut t, &mut p, &wire);
    let accepted = start.elapsed();
    t.refresh(320., 176., 1.).unwrap();
    let first = t.seal().unwrap();
    eprintln!(
        "accept {accepted:?}; refresh/seal {:?}",
        start.elapsed() - accepted
    );
    t.layers.profile_measurements();
    if std::env::var_os("ROWS_HIT_EDITS").is_some() {
        let n = t.elements.children(t.root.unwrap()).len();
        let end = (32 * n - 176) as f64;
        let edits = [0, 1].map(|on| set(2, 1, block(&[px(1, 320.), px(2, 32.), vec![40, on]])));
        let samples: Vec<_> = (0..100)
            .map(|i| {
                let start = std::time::Instant::now();
                apply(&mut t, &mut p, &edits[i % 2]);
                t.refresh(320., 176., 1.).unwrap();
                drop(t.seal().unwrap());
                let edit = start.elapsed();
                let start = std::time::Instant::now();
                recordings::move_to(&mut t, 1, if i % 2 == 0 { end } else { 0. }, i as u64 + 1);
                t.refresh(320., 176., 1.).unwrap();
                drop(t.seal().unwrap());
                (edit, start.elapsed())
            })
            .collect();
        for (name, mut times) in [
            ("sparse", samples.iter().map(|x| x.0).collect::<Vec<_>>()),
            ("jump", samples.iter().map(|x| x.1).collect()),
        ] {
            times.sort_unstable();
            eprintln!("{name} p50/p95 {:?} {:?}", times[49], times[94]);
        }
        assert_eq!(at(&first, 5., 5.), 2);
    }
    if std::env::var_os("ROWS_SWEEP").is_some() {
        let n = t.elements.children(t.root.unwrap()).len();
        let end = n * 32 - 176;
        let start = std::time::Instant::now();
        for (i, y) in (176..end).step_by(176).chain([end, 0]).enumerate() {
            recordings::move_to(&mut t, 1, y as f64, i as u64 + 1);
            t.refresh(320., 176., 1.).unwrap();
            let current = t.seal().unwrap();
            assert_eq!(at(&current, 5., 5.), 2 + 3 * ((y + 5) / 32) as u64);
        }
        eprintln!(
            "sweep and return {:?} (first frame pinned)",
            start.elapsed()
        );
        assert_eq!(at(&first, 5., 5.), 2);
        t.output.profile_recording_banks();
    }
}

// A fresh dense tree now keeps its measure pairs inline. Exercise shared
// bindings on real sparse keys by staging a disjoint, equal-sized remount.
pub(in crate::tree::tests) fn sparse_live_rows(n: u64) -> (Tree, Option<Publisher>) {
    let (mut t, mut writer) = setup(true);
    let old = 3 * n + 2;
    apply(&mut t, &mut writer, &rows_at(old, n, true, true, true));
    let replace = crate::tree::tests::at(document(n, true, true, true), old);
    apply(&mut t, &mut writer, &replace);
    assert!(t.elements.slots.capacity() > t.layers.owners + t.layers.owners / 2);
    (t, writer)
}

#[test]
fn sparse_measure_rebind_matches_exhaustive_boxes_and_old_reader() {
    let (t, mut writer) = sparse_live_rows(256);
    let wire = document(256, true, true, true);
    let mut fast = Raster::with_tree(t);
    let mut reference = Raster::default(); // dense detached keys, inline pairs
    reference.tree.layers.intrinsic.exhaustive = true;
    reference.tree.upload(&wire).unwrap();
    let compare = |a: &mut Raster, b: &mut Raster, scale| {
        assert_eq!(
            a.draw(320., 176., scale).unwrap(),
            b.draw(320., 176., scale).unwrap()
        );
        for y in [5., 35., 125., 171.] {
            assert_eq!(a.hit_at(5., y), b.hit_at(5., y));
        }
    };
    compare(&mut fast, &mut reference, 1.);
    let old = fast.tree.seal().unwrap();
    // Change glyphs under a fixed-size parent, then change just one row that shared dimensions
    // with all its peers. Reorder reused keys across the width/scale change.
    for edit in [
        set(3, 5, text("LABEL")),
        set(2, 1, block(&[px(1, 270.), px(2, 53.), vec![40, 1]])),
        order(1, 3, &(0..256).rev().map(|i| 2 + i * 3).collect::<Vec<_>>()),
    ] {
        apply(&mut fast.tree, &mut writer, &edit);
        reference.tree.patch(&edit).unwrap();
        compare(&mut fast, &mut reference, 1.);
        assert_eq!(at(&old, 5., 5.), 2);
    }
    compare(&mut fast, &mut reference, 1.5);
}

#[test]
fn departing_draw_programs_release_pages_without_mutating_pinned_orders() {
    let wire = document(256, true, true, true);
    for live in [false, true] {
        let (mut t, mut p) = setup(live);
        apply(&mut t, &mut p, &wire);
        let mut reference = Tree::default();
        reference.output.retain_all_drawings();
        reference.upload(&wire).unwrap();
        // The reference keeps whole-order reuse and the corresponding banks.
        let mut pins = Vec::new();
        let mut first_headers = 0;
        let rows = [0, 40, 100, 150, 210, 250, 0];
        for (i, row) in rows.into_iter().enumerate() {
            if i == 5 {
                // free four readers; retain the initial scene through edit and return
                pins.truncate(1);
                let edit = set(
                    2 + 3 * 255 + 1,
                    5,
                    text(&"a long hidden final label ".repeat(12)),
                );
                apply(&mut t, &mut p, &edit);
                reference.patch(&edit).unwrap();
            }
            for tree in [&mut t, &mut reference] {
                if i != 0 {
                    recordings::move_to(tree, 1, (row * 32) as f64, i as u64);
                }
                tree.refresh(320., 176., 1.).unwrap();
            }
            let current = t.seal().unwrap();
            let expected = reference.seal().unwrap();
            let pixels = expected.rasterize().unwrap();
            assert_eq!(current.rasterize().unwrap(), pixels);
            let id = at(&current, 5., 5.);
            assert_eq!(id, 2 + 3 * row);
            if i == 0 {
                first_headers = t.output.draw_headers().0;
            }
            if live && i < 5 {
                pins.push((current, pixels, id));
            }
            for (scene, pixels, id) in &pins {
                assert_eq!(scene.rasterize().unwrap(), *pixels);
                assert_eq!(at(scene, 5., 5.), *id);
            }
        }
        drop(pins);
        t.reclaim_frames();
        assert_eq!(t.output.draw_headers().0, first_headers);
        assert!(reference.output.draw_headers().0 > 4 * first_headers);
        // Reorder at the same offset: ordinal 0 must bind the former tail,
        // including its edited glyphs, not revive the first row's program.
        let edit = order(1, 3, &(0..256).rev().map(|i| 2 + 3 * i).collect::<Vec<_>>());
        apply(&mut t, &mut p, &edit);
        reference.patch(&edit).unwrap();
        for tree in [&mut t, &mut reference] {
            tree.refresh(320., 176., 1.).unwrap();
        }
        let frame = t.seal().unwrap();
        assert_eq!(
            frame.rasterize().unwrap(),
            reference.seal().unwrap().rasterize().unwrap()
        );
        assert_eq!(at(&frame, 5., 5.), 767);
    }
}

#[test]
fn draw_banks_price_the_heaviest_clipped_window_not_the_document() {
    for live in [false, true] {
        let provision = |n| {
            let (mut t, mut p) = setup(live);
            apply(&mut t, &mut p, &document(n, true, true, true));
            // Inspect the banks before layout has touched a single row.
            (t.output.draw_demand(), t.output.draw_headers().1)
        };
        let (small, headers) = provision(256);
        let (large, other_headers) = provision(2048);
        assert_eq!(
            (
                small.records,
                small.saved,
                small.compiler,
                small.intervals,
                headers
            ),
            (
                large.records,
                large.saved,
                large.compiler,
                large.intervals,
                other_headers
            )
        );
        assert!(large.nodes > small.nodes); // a deeper midpoint path, not 2048 row programs
        assert!(large.nodes < 256 && headers < 512);
    }
}

#[test]
fn draw_aperture_growth_is_funded_before_layout_even_without_listeners() {
    let rows = (0..256).map(|i| 2 + i * 3).collect::<Vec<_>>();
    let wire = upload(
        &std::iter::once(node(
            1,
            3,
            block(&[px(1, 320.), vec![2, 0], vec![7, 1]]),
            &rows,
        ))
        .chain(rows.iter().enumerate().flat_map(|(i, &r)| {
            [
                node(
                    r,
                    1,
                    block(&[px(2, if i % 2 == 0 { 16. } else { 32. }), px(1, 320.)]),
                    &[r + 1, r + 2],
                ),
                node(
                    r + 1,
                    5,
                    text(if i == 255 {
                        "a longer label at the tail"
                    } else {
                        "ink"
                    }),
                    &[],
                ),
                node(r + 2, 5, text("right"), &[]),
            ]
        }))
        .collect::<Vec<_>>(),
    );
    let install = |storage: storage::Storage| {
        let mut t = Tree::for_session(0);
        Publisher::with_storage(0, storage)
            .apply_at(&wire, 1., Some(32.))
            .unwrap()
            .install(&mut t);
        t.refresh(320., 32., 1.).unwrap();
        t
    };
    let storage = storage::Storage::default();
    let mut t = install(storage.clone());
    let small = storage.workspace.bytes().0;
    let prior = t.seal().unwrap();
    let pixels = prior.rasterize().unwrap();
    let cold = t.output.draw_demand();
    t.refresh(320., 480., 0.75).unwrap();
    assert!(t.output.draw_demand().records > cold.records && storage.workspace.bytes().0 > small);
    let mut oracle = Tree::default();
    oracle.layers.scroll.exhaustive = true;
    oracle.upload(&wire).unwrap();
    oracle.refresh(320., 480., 0.75).unwrap();
    for tree in [&mut t, &mut oracle] {
        recordings::move_to(tree, 1, 4100.25, 1);
        tree.refresh(320., 480., 0.75).unwrap();
    }
    assert_eq!(
        t.seal().unwrap().rasterize().unwrap(),
        oracle.seal().unwrap().rasterize().unwrap()
    );
    assert_eq!(prior.rasterize().unwrap(), pixels);
    let mut tight = install(storage::Storage::with_limits(1 << 24, 2 * small, 1 << 20));
    let pinned = tight.seal().unwrap();
    assert_eq!(tight.refresh(320., 480., 0.75).unwrap_err(), storage::LIMIT);
    assert_eq!(tight.layers.viewport.height, 32.);
    assert_eq!(tight.output.draw_demand(), cold);
    assert_eq!(pinned.rasterize().unwrap(), pixels);
    tight.refresh(320., 32., 1.).unwrap();
}

#[test]
fn a_warmed_exhaustive_order_is_not_repriced_as_an_empty_window() {
    for live in [false, true] {
        let (mut t, mut p) = setup(live);
        apply(&mut t, &mut p, &document(256, true, true, true));
        let row = |h| set(2, 1, block(&[px(1, 320.), px(2, h), vec![40, 1]]));
        let bounded = t.output.draw_headers().1;
        apply(&mut t, &mut p, &row(32.25)); // no pitch proof
        let full = t.output.draw_headers().1;
        assert!(full > bounded);
        t.refresh(320., 176., 1.).unwrap();
        let pin = live.then(|| t.seal().unwrap());
        for (i, y) in [1200., 3200., 8000.].into_iter().enumerate() {
            recordings::move_to(&mut t, 1, y, i as u64 + 1);
            t.refresh(320., 176., 1.).unwrap();
            t.seal().unwrap();
        }
        apply(&mut t, &mut p, &row(32.));
        // Live published a new, empty workspace; detached kept its paid capacity.
        assert_eq!(t.output.draw_headers().1, if live { bounded } else { full });
        assert_eq!(t.layers.parts.compact(), live);
        t.refresh(320., 176., 1.).unwrap();
        recordings::move_to(&mut t, 1, 0., 4);
        t.refresh(320., 176., 1.).unwrap();
        let returned = t.seal().unwrap();
        assert_eq!(at(&returned, 5., 5.), 2);
        if let Some(old) = pin {
            assert_eq!(at(&old, 5., 5.), 2);
        }
    }
}

#[cfg(all(target_arch = "x86_64", target_os = "linux", target_env = "gnu"))]
#[test]
fn first_scroll_callback_requires_a_funded_replacement_even_at_the_same_extent() {
    let full = document(512, true, true, true);
    let root = |emit| {
        set(
            1,
            3,
            block(&[px(1, 320.), px(2, 176.), vec![7, 1], vec![87, emit]]),
        )
    };
    let storage = storage::Storage::default();
    let mut w = Publisher::with_storage(80, storage.clone());
    let mut t = Tree::for_session(0);
    w.apply(&full, 1.).unwrap().install(&mut t);
    let typed = storage.workspace.bytes().0;
    w.apply(&root(1), 1.).unwrap().install(&mut t);
    assert!(storage.workspace.bytes().0 > typed);
    let grant = t.workspace.clone().unwrap();
    w.apply(&root(0), 1.).unwrap().install(&mut t);
    assert!(std::sync::Arc::ptr_eq(
        &grant,
        t.workspace.as_ref().unwrap()
    ));

    let tight = storage::Storage::with_limits(1 << 24, 2 * typed, 1 << 20);
    let mut w = Publisher::with_storage(80, tight.clone());
    w.apply(&full, 1.).unwrap().install(&mut t);
    t.refresh(320., 176., 1.).unwrap();
    let old = t.seal().unwrap();
    assert_eq!(w.apply(&root(1), 1.).err().as_deref(), Some(storage::LIMIT));
    assert_eq!(tight.workspace.bytes().0, typed);
    assert_eq!(t.encode(), full);
    assert_eq!(at(&old, 5., 5.), 2);
    // Refusal must not poison future fitting submissions with callback history.
    w.apply(&root(0), 1.).unwrap().install(&mut t);
    assert_eq!(tight.workspace.bytes().0, typed);
}

#[test]
fn listener_handoff_counts_only_allocated_workspaces() {
    let mut writer = Publisher::new(80);
    let mut t = Tree::for_session(0);
    writer
        .apply(&document(256, true, true, true), 1.)
        .unwrap()
        .install(&mut t);
    t.refresh(320., 176., 1.).unwrap();
    let pin = t.seal().unwrap();
    let slots = |t: &Tree| {
        t.listener_slots()
            .iter()
            .map(|(n, stride)| n * stride)
            .sum::<usize>()
    };
    let installed = slots(&t);
    let before = pin.rasterize().unwrap();
    for (underline, strike) in [(1, 0), (1, 1), (0, 0)] {
        let edit = set(
            2,
            1,
            block(&[
                px(1, 320.),
                px(2, 32.),
                vec![40, 1],
                vec![47, underline],
                vec![48, strike],
            ]),
        );
        let fitting = writer.apply(&edit, 1.).unwrap();
        assert_eq!(fitting.listener_handoff(&t), [installed, 0]);
        fitting.install(&mut t);
        t.refresh(320., 176., 1.).unwrap();
        let pixels = t.seal().unwrap().rasterize().unwrap();
        // A cold recording of the same declaration must produce identical
        // rule pixels without relying on any cached inherited inputs.
        let mut cold = Tree::default();
        cold.output.retain_all_drawings();
        cold.layers.scroll.exhaustive = true;
        cold.upload(&t.encode()).unwrap();
        cold.refresh(320., 176., 1.).unwrap();
        assert!(pixels == cold.seal().unwrap().rasterize().unwrap());
        assert_eq!(pixels == before, underline == 0);
    }
    // Force compiler growth without changing a single callback. Compare the
    // observed reserve-before-install capacity to the actual destination.
    let growth = writer.apply(&set(3, 5, text(&"x".repeat(64))), 1.).unwrap();
    let [old, new] = growth.listener_handoff(&t);
    assert_eq!(old, installed);
    assert!(new > 0);
    growth.install(&mut t);
    assert_eq!(slots(&t), new);
    t.refresh(320., 176., 1.).unwrap();
    let grown = t.seal().unwrap();
    assert_eq!(at(&grown, 5., 5.), 2);
    assert!(grown.rasterize().unwrap() != before);
    assert_eq!(at(&pin, 5., 5.), 2);
    assert!(pin.rasterize().unwrap() == before);
}

#[test]
fn pinned_window_grant_blocks_then_retries_a_third_glyph_generation() {
    let full = document(512, true, true, true);
    let change = |n| set(3, 5, text(&"x".repeat(n)));
    let install = |storage| {
        let mut w = Publisher::with_storage(0, storage);
        let mut t = Tree::for_session(0);
        w.apply(&full, 1.).unwrap().install(&mut t);
        (w, t)
    };
    let s = storage::Storage::default();
    let cap = {
        let (mut w, mut t) = install(s.clone());
        for n in [6, 7] {
            w.apply(&change(n), 1.).unwrap().install(&mut t);
        }
        s.workspace.bytes().0
    };
    let s = storage::Storage::with_limits(1 << 24, 2 * cap, 1 << 20);
    let (mut w, mut t) = install(s.clone());
    t.refresh(320., 176., 1.).unwrap();
    let old = t.seal().unwrap();
    let pixels = old.rasterize().unwrap();
    w.apply(&change(6), 1.).unwrap().install(&mut t);
    assert_eq!(
        w.apply(&change(7), 1.).err().as_deref(),
        Some(storage::BUSY)
    );
    assert_eq!(pixels, old.rasterize().unwrap());
    assert_eq!(at(&old, 5., 5.), 2);
    drop(old);
    assert!(s.available());
    w.apply(&change(7), 1.).unwrap().install(&mut t);
    assert_eq!(cap, s.workspace.bytes().0);
}

#[cfg(all(target_arch = "x86_64", target_os = "linux", target_env = "gnu"))]
#[test]
fn first_material_or_paragraph_leaves_the_fixed_base_before_install() {
    let full = document(512, true, true, true);
    let material = set(
        2,
        1,
        block(&[
            px(1, 320.),
            px(2, 32.),
            vec![40, 1],
            [13, 0].into_iter().chain(4f64.to_be_bytes()).collect(),
        ]),
    );
    let paragraph = patch(
        2,
        2,
        &[edges(2, 1, &[9001]), node(9001, 7, block(&[]), &[3, 4])],
    );
    for edit in [material, paragraph] {
        let install = |storage| {
            let mut w = Publisher::with_storage(80, storage);
            let mut t = Tree::for_session(0);
            w.apply(&full, 1.).unwrap().install(&mut t);
            t.refresh(320., 176., 1.).unwrap();
            (w, t)
        };
        let s = storage::Storage::default();
        let (mut w, mut t) = install(s.clone());
        let cap = s.workspace.bytes().0;
        let pin = t.seal().unwrap();
        w.apply(&edit, 1.).unwrap().install(&mut t);
        assert!(s.workspace.bytes().0 > 2 * cap);
        t.refresh(320., 176., 1.).unwrap();
        assert!(t.seal().is_some());
        assert_eq!(at(&pin, 5., 5.), 2);
        let tight = storage::Storage::with_limits(1 << 24, 2 * cap, 1 << 20);
        let (mut w, mut t) = install(tight.clone());
        let old = t.seal().unwrap();
        assert_eq!(w.apply(&edit, 1.).err().as_deref(), Some(storage::LIMIT));
        assert_eq!(tight.workspace.bytes().0, cap);
        assert_eq!(t.encode(), full);
        assert_eq!(at(&old, 5., 5.), 2);
    }
}

#[test]
fn port_owned_hits_follow_inkless_rows_not_the_draw_selection() {
    // Large enough to qualify but no text, background or other row ink.
    let rows = 512;
    let full = document(rows, false, true, true);
    let attrs = |id, w, click| set(id, 1, block(&[px(1, w), px(2, 32.), vec![40, click]]));
    let last = 2 + 3 * (rows - 1);
    for live in [false, true] {
        let (mut t, mut p) = setup(live);
        let mut oracle = Tree::default();
        oracle.layers.scroll.exhaustive = true;
        oracle.upload(&full).unwrap();
        apply(&mut t, &mut p, &full);
        assert!(t.layers.parts.compact());
        assert!(!oracle.layers.parts.compact());
        let compare = |t: &mut Tree, oracle: &mut Tree| {
            for tree in [&mut *t, &mut *oracle] {
                tree.refresh(320., 176., 1.).unwrap();
            }
            let a = t.seal().unwrap();
            let b = oracle.seal().unwrap();
            for x in [0., 5., 79., 80., 81., 319.] {
                for y in [0., 0.25, 5., 31.75, 32., 32.25, 171., 176.] {
                    let point = |s: &paint::Scene| {
                        s.hits
                            .listener_at(s.viewport, x, y)
                            .map(|p| (p.id, p.local))
                    };
                    assert_eq!(point(&a), point(&b), "at {x},{y}");
                }
            }
            assert_eq!(a.rasterize().unwrap(), b.rasterize().unwrap());
            a
        };
        let first = compare(&mut t, &mut oracle);
        let first_hit = first.hits.listener_at(first.viewport, 5., 5.).unwrap();
        assert_eq!(first_hit.id, 2);
        let pin = live.then_some(first);
        for edit in [attrs(2, 320., 0), attrs(last, 80., 1)] {
            apply(&mut t, &mut p, &edit);
            oracle.patch(&edit).unwrap();
            let installed = compare(&mut t, &mut oracle);
            if let Some(first) = &pin {
                assert!(std::sync::Arc::ptr_eq(&installed.drawing, &first.drawing));
            }
            assert!(
                installed
                    .hits
                    .listener_at(installed.viewport, 5., 5.)
                    .is_none()
            );
        }
        for (i, pos) in [1., 0.00001, 0.].into_iter().enumerate() {
            for tree in [&mut t, &mut oracle] {
                assert!(set_input(tree, 1, [0., pos], i as u64 + 1, None));
            }
            let frame = compare(&mut t, &mut oracle);
            if i == 0 {
                assert_eq!(at(&frame, 5., 171.), last);
            }
        }
        // Same visible ordinal and rectangle, fresh attachment and address.
        let fresh = last + 100;
        let ids = std::iter::once(fresh)
            .chain((1..rows).map(|i| 2 + 3 * i))
            .collect::<Vec<_>>();
        let replacement = patch(
            1,
            1,
            &[
                edges(1, 3, &ids),
                node(
                    fresh,
                    1,
                    block(&[px(1, 320.), px(2, 32.), vec![40, 1]]),
                    &[],
                ),
            ],
        );
        apply(&mut t, &mut p, &replacement);
        oracle.patch(&replacement).unwrap();
        let frame = compare(&mut t, &mut oracle);
        assert_eq!(at(&frame, 5., 5.), fresh);
        assert!(frame.hits.captured(first_hit.key, 40.5, 50.).is_none());
        if let Some(first) = pin {
            assert_eq!(
                first.hits.captured(first_hit.key, 40.5, 50.).unwrap().local,
                [40.5, 50.]
            );
        }
    }
}

#[test]
fn five_resisted_poses_keep_qualified_pixels_and_hits_with_their_own_frame() {
    let (mut tree, mut writer) = setup(true);
    let mut oracle = Tree::with_headroom(80);
    oracle.layers.scroll.exhaustive = true;
    let bytes = document(256, true, true, true);
    let config = set(
        1,
        3,
        block(&[px(1, 320.), px(2, 176.), vec![7, 1], vec![89, 0, 2, 1]]),
    );
    apply(&mut tree, &mut writer, &bytes);
    apply(&mut tree, &mut writer, &config);
    oracle.upload(&bytes).unwrap();
    oracle.patch(&config).unwrap();
    let mut pinned = Vec::new();
    for dy in [0., 12., 31., 49., 76.] {
        let install = |t: &mut Tree| {
            if dy != 0. {
                let k = t.elements.ids[&1];
                let v = t.layers.scroll.view(k);
                let mut update = scroll::Update::default();
                update.visual = Some(scroll::VisualInput {
                    epochs: v.axes.map(|p| p.epoch),
                    version: v.visual_epoch,
                    held: Some(true),
                    elastic: Some(scroll::Elastic {
                        offset: [0., dy],
                        velocity: None,
                    }),
                });
                assert!(t.scroll_input(Attachment(k, t.elements.slots[k].attachment), update));
            }
            t.refresh(320., 176., 1.).unwrap();
            t.seal().unwrap()
        };
        let next = install(&mut tree);
        let other = install(&mut oracle);
        assert_eq!(next.rasterize().unwrap(), other.rasterize().unwrap());
        pinned.push((dy, next));
    }
    for (dy, s) in pinned {
        assert_eq!(
            s.hits.listener_at(s.viewport, 5., dy + 5.).unwrap().local,
            [5., 5.]
        );
        if dy > 0. {
            assert!(s.hits.listener_at(s.viewport, 5., 5.).is_none());
        }
    }
}

#[test]
fn mixed_ports_budget_only_possible_input_owners_and_recheck_listener_edits() {
    let root = block(&[px(1, 200.), px(2, 100.), vec![7, 1]]);
    let ids = (2..=33).collect::<Vec<_>>();
    let listener = |click| block(&[px(1, 150.), px(2, 40.), vec![40, u8::from(click)]]);
    let doc = upload(
        &std::iter::once(node(1, 3, root.clone(), &ids))
            .chain(ids.iter().map(|&id| {
                node(
                    id,
                    3,
                    if id == 33 {
                        root.clone()
                    } else {
                        listener(false)
                    },
                    &[],
                )
            }))
            .collect::<Vec<_>>(),
    );
    for live in [false, true] {
        let (mut t, mut p) = setup(live);
        apply(&mut t, &mut p, &doc);
        let sites = |t: &Tree| {
            let stats = t.elements.slots[t.root.unwrap()].stats;
            paint::Sites::for_tree(stats.count, 2, 0, stats)
        };
        assert_eq!(sites(&t).instances, 33);
        assert_eq!(sites(&t).hit_instances, 3); // two ports plus the root as ancestor
        t.refresh(200., 100., 1.).unwrap();
        let pinned = t.seal().unwrap();
        assert!(pinned.hits.listener_at(pinned.viewport, 5., 5.).is_none());
        let pixels = pinned.rasterize().unwrap();
        // Detached raster has just one sealable generation.
        let pinned = live.then_some(pinned);
        apply(&mut t, &mut p, &set(2, 3, listener(true)));
        assert_eq!(sites(&t).hit_instances, 4);
        t.refresh(200., 100., 1.).unwrap();
        let edited = t.seal().unwrap();
        assert_eq!(at(&edited, 5., 5.), 2);
        if let Some(pinned) = pinned {
            assert!(pinned.hits.listener_at(pinned.viewport, 5., 5.).is_none());
            assert_eq!(pinned.rasterize().unwrap(), pixels);
        }
    }
}
