//! Public-wire ingress on both paths. Inspect the pre-pack capacity, not just
//! the length of the resulting hit stream (a growing Vec would still match).
use super::*;

fn document(n: u64, labels: bool, port: bool, click: bool) -> Bytes {
    let rows = (0..n).map(|i| 2 + i * 3).collect::<Vec<_>>();
    let root = block(&[px(1, 320.), px(2, 176.), vec![7, u8::from(port)]]);
    let row = block(&[px(1, 320.), px(2, 32.), vec![40, u8::from(click)]]);
    upload(
        &std::iter::once(node(1, 3, root, &rows))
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
            if i != 0 {
                recordings::move_to(&mut t, 1, 32. * row as f64 + 1.25, i as u64);
                t.refresh(320., 176., 1.).unwrap();
            }
            let frame = t.seal().unwrap();
            assert_eq!(at(&frame, 5., 5.), 2 + 3 * row);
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
// wire, in the disposable raised-limit build described in the checkpoint.
#[test]
#[ignore = "requires ROWS_WIRE, a multi-GiB workspace and diagnostic admission ceilings"]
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
                .then_some(block.raw.len())
        })
        .sum();
    eprintln!(
        "EMRG v{}: {} installed blocks x {} B + {raw} raw bytes; document / workspace credits (current, peak): {:?} / {:?}",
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
    let parts = &t.layers.parts;
    let compose_stride = parts.values().next().unwrap().hit_backing_per_slot();
    let topo_stride = size_of::<paint::HitTopology>();
    let mounts = t.elements.slots.capacity();
    let floor = slots * stride + idle + parts.capacity() * compose_stride + mounts * topo_stride;
    eprintln!(
        "composition: {} slots x {} hit-only bytes; layout mounts: {} slots x {} inline HitTopology bytes",
        parts.capacity(),
        compose_stride,
        mounts,
        topo_stride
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
    assert!(
        floor < BUDGET,
        "Rust alone exceeds the combined listener budget"
    );
    eprintln!("Lower bound below budget: inconclusive without the other costs and peak overlap.");
}
