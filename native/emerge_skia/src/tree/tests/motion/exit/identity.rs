//! Renderer-private identity is independent of wire naming and output clocks.
use super::*;

fn scene(w: f32, h: f32) -> impl Fn(&mut Tree) -> paint::Scene {
    move |t| {
        t.refresh(w, h, 1.).unwrap();
        t.seal().unwrap()
    }
}

#[test]
fn a_retired_branch_releases_its_wire_names_without_rekeying_its_storage() {
    // Use the entire wire namespace, including the value a descending ghost-ID
    // allocator might otherwise steal. There is no public tombstone to match.
    let card = u64::MAX;
    let label = u64::MAX - 1;
    let row = || block(&[px(1, 80.), px(2, 10.)]);
    let red = bar(&[fade()]);
    let blue = block(&[px(1, 20.), px(2, 10.), color([0, 0, 255]), vec![40, 1]]);
    for shared in [false, true] {
        let branch = |target, attrs: Bytes| {
            if shared {
                table(
                    target,
                    1,
                    &[(1, row()), (4, attrs), (5, text(""))],
                    &[
                        record(1, 0, 1, &[card]),
                        record(card, 1, 4, &[label]),
                        record(label, 2, 5, &[]),
                    ],
                )
            } else {
                patch(
                    target,
                    1,
                    &[
                        node(1, 1, row(), &[card]),
                        node(card, 4, attrs, &[label]),
                        node(label, 5, text(""), &[]),
                    ],
                )
            }
        };
        let mut t = Tree::for_session(400);
        let seal = scene(80., 10.);
        t.upload(&branch(0, red.clone())).unwrap();
        let old_keys = [card, label].map(|id| t.elements.ids[&id]);
        let old = seal(&mut t);
        let (pressed, id, ..) = old.hits.target_at(old.viewport, 2., 2.).unwrap();
        assert_eq!(id, card);
        t.patch(&patch(card, 0, &[])).unwrap();
        let absent = seal(&mut t);
        assert!(absent.hits.target_at(absent.viewport, 2., 2.).is_none());
        assert_eq!(&absent.rasterize().unwrap()[..4], &[0; 4]);
        assert!(t.patch(&set(label, 5, text("stale"))).is_err());
        t.patch(&branch(1, blue.clone())).unwrap();
        let fresh = seal(&mut t);
        let (key, id, ..) = fresh.hits.target_at(fresh.viewport, 2., 2.).unwrap();
        assert_eq!(id, card);
        assert_ne!(key, pressed);
        assert!(!fresh.hits.has_target(pressed));
        assert!(old.hits.has_target(pressed));
        assert_eq!(&old.rasterize().unwrap()[..4], &[255, 0, 0, 255]);
        assert_eq!(&fresh.rasterize().unwrap()[..4], &[0, 0, 255, 255]);
        let live_keys = [card, label].map(|id| t.elements.ids[&id]);
        assert!(old_keys.iter().all(|&k| t.elements.slots[k].private()));
        let ids = std::iter::once(card).chain(10..110).collect::<Vec<_>>();
        let records = std::iter::once(edges(1, 1, &ids))
            .chain((10..110).map(|id| node(id, 6, block(&[]), &[])))
            .collect::<Vec<_>>();
        t.patch(&patch(1, 1, &records)).unwrap(); // evict the cache under pressure
        for ((old, new), id) in old_keys.into_iter().zip(live_keys).zip([card, label]) {
            assert!(!t.elements.slots.contains_key(old));
            assert_eq!(t.elements.live(id), Some(new));
        }
        t.patch(&set(label, 5, text("new"))).unwrap();
        assert!(seal(&mut t).hits.has_target(key));
    }
}

#[test]
fn a_private_occurrence_still_paints_in_its_slot_but_cannot_receive_input() {
    // Exercise the versioned actor, not just the detached occurrence cache.
    let mut p = Publisher::new(80);
    let mut t = Tree::for_session(80);
    let wire = |c| {
        upload(&[
            node(1, 1, block(&[px(1, 100.), px(2, 20.)]), &[2, 4]),
            node(2, 4, block(&[px(1, 50.), px(2, 20.), color(c)]), &[3]),
            node(
                3,
                5,
                block(&[text("bye")[2..].to_vec(), vec![40, 1], vec![61, 1]]),
                &[],
            ),
            node(
                4,
                4,
                block(&[
                    px(1, 50.),
                    px(2, 20.),
                    color([0, 0, 255]),
                    vec![40, 1],
                    vec![61, 1],
                ]),
                &[],
            ),
        ])
    };
    let seal = scene(100., 20.);
    p.apply(&wire([255, 0, 0]), 1.).unwrap().install(&mut t);
    let scene = seal(&mut t);
    let ink = scene.rasterize().unwrap();
    let (pressed, id, ..) = scene.hits.target_at(scene.viewport, 2., 5.).unwrap();
    assert_eq!(id, 3);
    let keys = [2, 3].map(|id| t.elements.ids[&id]);
    for key in keys {
        t.elements.privatize(key);
    }
    let ghost = seal(&mut t);
    assert_eq!(ghost.rasterize().unwrap(), ink); // glyphs and follower have not moved
    assert!(ghost.hits.target_at(ghost.viewport, 2., 5.).is_none());
    assert!(!ghost.hits.has_target(pressed));
    let nav = ghost.navigation.as_ref().unwrap();
    assert_eq!(nav.tab(None, false).unwrap().id, 4);
    assert!(nav.get(pressed).is_none());
    assert_eq!(ghost.hits.target_at(ghost.viewport, 52., 5.).unwrap().1, 4);
    assert!(scene.hits.has_target(pressed)); // no mutation of an installed reader
    // Real publications can already be queued while the ghost frame is pinned.
    // Neither actor cleanup nor a stale capture may resolve through the reused name.
    let cut = p.apply(&patch(2, 0, &[]), 1.).unwrap();
    let insert = p.apply(&at(wire([0, 255, 0]), 1), 1.).unwrap();
    cut.install(&mut t);
    insert.install(&mut t);
    let fresh = seal(&mut t);
    let (key, id, ..) = fresh.hits.target_at(fresh.viewport, 2., 5.).unwrap();
    assert_eq!(id, 3);
    assert_ne!(key, pressed);
    assert!(!fresh.hits.has_target(pressed));
    assert_ne!(fresh.rasterize().unwrap(), ink);
    assert_eq!(ghost.rasterize().unwrap(), ink);
    assert!(ghost.hits.target_at(ghost.viewport, 2., 5.).is_none());
}

#[test]
fn a_live_replacement_and_its_private_predecessor_can_paint_the_same_frame() {
    // The old layout key continues to charge the row. A new mount under
    // the adjacent host uses ordinary allocation, even with exactly its ID.
    let mut t = Tree::for_session(80);
    let card = |color_value| block(&[px(1, 20.), px(2, 10.), color(color_value), vec![40, 1]]);
    t.upload(&upload(&[
        node(1, 1, block(&[px(1, 80.), px(2, 10.)]), &[2, 3]),
        node(2, 4, card([255, 0, 0]), &[]),
        node(3, 4, block(&[px(1, 20.), px(2, 10.)]), &[]),
    ]))
    .unwrap();
    let frame = scene(80., 10.);
    let before = frame(&mut t);
    let pressed = before.hits.target_at(before.viewport, 5., 5.).unwrap().0;
    t.elements.privatize(pressed.0);
    t.patch(&patch(
        3,
        3,
        &[edges(3, 4, &[2]), node(2, 4, card([0, 255, 0]), &[])],
    ))
    .unwrap();
    let both = frame(&mut t);
    let ink = both.rasterize().unwrap();
    assert_eq!(&ink[4 * 5..4 * 6], &[255, 0, 0, 255]);
    assert_eq!(&ink[4 * 25..4 * 26], &[0, 255, 0, 255]);
    assert!(both.hits.target_at(both.viewport, 5., 5.).is_none());
    let (fresh, id, x, y) = both.hits.target_at(both.viewport, 25., 5.).unwrap();
    assert_eq!((id, x, y), (2, 5., 5.));
    assert_ne!(fresh, pressed);
    assert!(!both.hits.has_target(pressed));
    assert!(before.hits.has_target(pressed));
    // The logical export omits the private predecessor, although this live
    // frame shows both. The replacement alone owns the exported ID.
    let mut exported = Tree::default();
    exported.upload(&t.encode()).unwrap();
    let clean = frame(&mut exported);
    assert_eq!(&clean.rasterize().unwrap()[4 * 5..4 * 6], &[0, 255, 0, 255]);
    assert!(clean.hits.target_at(clean.viewport, 25., 5.).is_none());
    t.patch(&set(2, 4, card([0, 0, 255]))).unwrap();
    let next = frame(&mut t);
    let ink = next.rasterize().unwrap();
    assert_eq!(&ink[4 * 5..4 * 6], &[255, 0, 0, 255]);
    assert_eq!(&ink[4 * 25..4 * 26], &[0, 0, 255, 255]);
    t.refresh(160., 20., 2.).unwrap();
    let scaled = t.seal().unwrap();
    let ink = scaled.rasterize().unwrap();
    assert_eq!(&ink[4 * 10..4 * 11], &[255, 0, 0, 255]);
    assert_eq!(&ink[4 * 50..4 * 51], &[0, 0, 255, 255]);
    assert!(scaled.hits.listener_at(scaled.viewport, 10., 5.).is_none());
    assert_eq!(
        scaled
            .hits
            .listener_at(scaled.viewport, 50., 5.)
            .unwrap()
            .key,
        fresh
    );
}

#[test]
fn removing_an_exit_owner_does_not_privatize_a_child_claimed_by_the_patch() {
    let mut t = Tree::for_session(400);
    let child = block(&[px(1, 20.), px(2, 10.), color([0, 255, 0]), vec![40, 1]]);
    t.upload(&upload(&[
        node(1, 1, block(&[]), &[2, 4]),
        node(2, 4, bar(&[fade()]), &[3]),
        node(3, 4, child, &[]),
        node(4, 4, block(&[]), &[]),
    ]))
    .unwrap();
    let seal = scene(80., 10.);
    let old = seal(&mut t);
    let (key, id, ..) = old.hits.target_at(old.viewport, 5., 5.).unwrap();
    assert_eq!(id, 3);
    let owner = t.elements.ids[&2];
    assert!(
        t.patch(&patch(1, 1, &[edges(1, 1, &[4]), edges(4, 4, &[99])]))
            .is_err()
    );
    assert_eq!(t.elements.live(2), Some(owner));
    assert!(seal(&mut t).hits.has_target(key));
    t.patch(&patch(1, 1, &[edges(1, 1, &[4]), edges(4, 4, &[3])]))
        .unwrap();
    assert!(t.elements.live(2).is_none());
    assert_eq!(t.elements.live(3), Some(key.0));
    let fresh = seal(&mut t);
    assert_eq!(fresh.hits.target_at(fresh.viewport, 5., 5.).unwrap().0, key);
}

#[test]
fn privatizing_a_running_visual_preserves_its_sample_without_running_its_old_clock() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let at = Instant::now();
    let attrs = bar(&[scalar_spec(35, &[1., 0.], 100., "linear", &[1])]);
    p.apply(&strip(false, attrs), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let frame = scene(80., 10.);
    present_initial(&mut t, at, 80., 10., 1.);
    t.sample_motion(at + Duration::from_millis(58));
    let before = frame(&mut t);
    let k = t.elements.ids[&2];
    let ink = before.rasterize().unwrap();
    assert_eq!(&ink[..4], &[107, 0, 0, 107]);
    t.elements.privatize(k);
    assert!(!t.motion_active());
    assert!(!t.sample_motion(at + Duration::from_millis(99)));
    let parked = frame(&mut t);
    assert_eq!(parked.rasterize().unwrap(), ink);
    assert!(parked.hits.listener_at(parked.viewport, 2., 2.).is_none());
}

#[test]
fn a_private_port_keeps_ink_but_not_its_wheel_target_or_recorded_listeners() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let cell = block(&[px(1, 30.), px(2, 20.), color([240, 32, 64]), vec![40, 1]]);
    let wire = upload(&[
        node(1, 1, block(&[]), &[2, 5]),
        node(2, 3, block(&[px(1, 30.), px(2, 24.), vec![7, 1]]), &[3, 4]),
        node(3, 4, cell.clone(), &[]),
        node(4, 4, cell.clone(), &[]),
        node(5, 4, cell, &[]),
    ]);
    p.apply(&wire, 1.).unwrap().install(&mut t);
    let seal = scene(60., 24.);
    let old = seal(&mut t);
    let ink = old.rasterize().unwrap();
    let a = old.hits.listener_at(old.viewport, 5., 5.).unwrap();
    assert_eq!(a.id, 3);
    assert!(old.hits.region_at(old.viewport, 5., 5.).is_some());
    for id in [2, 3, 4] {
        let k = t.elements.ids[&id];
        t.elements.privatize(k);
    }
    let parked = seal(&mut t);
    assert_eq!(parked.rasterize().unwrap(), ink);
    assert!(parked.hits.listener_at(parked.viewport, 5., 5.).is_none());
    assert!(parked.hits.captured(a.key, 5., 5.).is_none());
    assert!(parked.hits.region_at(parked.viewport, 5., 5.).is_none());
    assert_eq!(
        parked
            .hits
            .listener_at(parked.viewport, 35., 5.)
            .unwrap()
            .id,
        5
    );
    assert!(old.hits.captured(a.key, 5., 5.).is_some());
}
