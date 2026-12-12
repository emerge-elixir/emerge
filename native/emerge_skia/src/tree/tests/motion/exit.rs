//! An exit is a declaration, not a regular track with a different tag. A
//! detached tree has no presented removal from which to start a clock.
use super::*;
mod identity;
mod list_row;
use crate::tree::tests::attribute_table::{record, table};

fn exit(mut spec: Bytes) -> Bytes {
    spec[0] = 67;
    spec
}
fn fade() -> Bytes {
    exit(scalar_spec(35, &[1., 0.], 180., "linear", &[0]))
}
fn bar(policies: &[Bytes]) -> Bytes {
    let mut fields = vec![px(1, 20.), px(2, 10.), color([255, 0, 0]), vec![40, 1]];
    fields.extend_from_slice(policies);
    block(&fields)
}
fn strip(table_wire: bool, attrs: Bytes) -> Bytes {
    let row = block(&[px(1, 80.), px(2, 10.)]);
    let peer = block(&[vec![1, 0], px(2, 10.), color([0, 0, 255]), vec![40, 1]]);
    if table_wire {
        table(
            0,
            1,
            &[(1, row), (4, attrs), (4, peer)],
            &[
                record(1, 0, 1, &[2, 3]),
                record(2, 1, 4, &[]),
                record(3, 2, 4, &[]),
            ],
        )
    } else {
        upload(&[
            node(1, 1, row, &[2, 3]),
            node(2, 4, attrs, &[]),
            node(3, 4, peer, &[]),
        ])
    }
}
fn set_bar(shared: bool, attrs: Bytes) -> Bytes {
    if shared {
        table(2, 2, &[(4, attrs)], &[record(2, 0, 4, &[])])
    } else {
        set(2, 4, attrs)
    }
}
fn check_strip(t: &mut Tree, width: usize) {
    assert_strip(t, width);
    assert!(!t.motion_active());
}
fn assert_strip(t: &mut Tree, width: usize) {
    t.refresh(80., 10., 1.).unwrap();
    let s = t.seal().unwrap();
    let data = s.rasterize().unwrap();
    for x in 0..80 {
        let (ink, id, origin) = if x < width {
            ([255, 0, 0, 255], 2, 0)
        } else {
            ([0, 0, 255, 255], 3, width)
        };
        assert_eq!(&data[4 * x..4 * x + 4], &ink);
        assert_eq!(
            s.hits
                .target_at(s.viewport, x as f32 + 0.5, 2.)
                .map(|(_, i, u, v)| (i, u, v)),
            Some((id, (x - origin) as f64 + 0.5, 2.))
        );
    }
}
#[test]
fn detached_exit_preserves_ordinary_allocation_or_regular_frame_zero() {
    let width = exit(keyframes(
        &[block(&[px(1, 10.)]), block(&[vec![1, 0]])],
        120.,
        "linear",
        &[0],
    ));
    let regular = keyframes(
        &[block(&[px(1, 8.)]), block(&[px(1, 32.)])],
        100.,
        "linear",
        &[0],
    );
    for shared in [false, true] {
        let mut d = Tree::default();
        let wire = strip(shared, bar(std::slice::from_ref(&width)));
        d.upload(&wire).unwrap();
        assert_eq!(d.encode(), wire);
        check_strip(&mut d, 20);
        for fields in [vec![fade(), regular.clone()], vec![regular.clone(), fade()]] {
            d.patch(&set_bar(shared, bar(&fields))).unwrap();
            check_strip(&mut d, 8);
        }
        d.patch(&set_bar(shared, bar(&[]))).unwrap();
        check_strip(&mut d, 20);
        d.patch(&order(1, 1, &[3])).unwrap();
        check_strip(&mut d, 0);
    }
}
#[test]
fn exit_is_checked_on_the_final_root_not_the_sparse_patch_target() {
    for shared in [false, true] {
        let mut d = Tree::default();
        d.upload(&strip(shared, bar(&[]))).unwrap();
        d.patch(&set_bar(shared, bar(&[fade()]))).unwrap();
        check_strip(&mut d, 20);
        let saved = d.encode();
        // Promote the existing child without resending the declaration that contains tag 67.
        assert!(
            d.patch(&patch(1, 2, &[edges(2, 4, &[])]))
                .unwrap_err()
                .contains("viewport root")
        );
        assert_eq!(d.encode(), saved);
        check_strip(&mut d, 20);
    }
}
#[test]
fn both_ingresses_refuse_malformed_exit_without_disturbing_the_accepted_tree() {
    let rows =
        |a: Bytes, b: Bytes| exit(keyframes(&[block(&[a]), block(&[b])], 120., "linear", &[0]));
    let malformed = [
        vec![fade(), fade()],
        vec![rows(number(35, 0.), number(31, 12.))],
        vec![rows(px(1, 12.), vec![1, 4, 0, 1])],
        vec![rows(number(32, 0.), number(32, f64::NAN))],
        vec![rows(px(1, 12.), number(1, 2.))],
        vec![exit(scalar_spec(
            35,
            &[1., 0.],
            180.,
            "linear",
            &[2, 0, 0, 0, 1],
        ))],
        vec![exit(scalar_spec(35, &[1., 0.], 180., "linear", &[1]))],
        vec![exit(scalar_spec(35, &[1., 0.], 180., "linear", &[0, 0]))],
        vec![exit(scalar_spec(35, &[1., 0.], 0., "linear", &[0]))],
    ];
    for shared in [false, true] {
        let before = strip(shared, bar(&[]));
        let mut d = Tree::default();
        d.upload(&before).unwrap();
        let mut p = Publisher::new(0);
        let mut live = Tree::for_session(0);
        p.apply(&before, 1.).unwrap().install(&mut live);
        for fields in &malformed {
            for wire in [
                set_bar(shared, bar(fields)),
                at(strip(shared, bar(fields)), 1),
            ] {
                let error = d.patch(&wire).unwrap_err();
                assert!(!error.contains("live animate_exit"));
                assert_eq!(p.apply(&wire, 1.).err().unwrap(), error);
                assert_eq!(d.encode(), before);
            }
        }
        let good = set_bar(shared, bar(&[fade()]));
        d.patch(&good).unwrap();
        p.apply(&good, 1.).unwrap().install(&mut live);
        check_strip(&mut live, 20);
    }
}

#[test]
fn a_cut_publication_parks_the_visual_in_its_slot_across_queued_reuse() {
    for table in [false, true] {
        let mut writer = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let rgba = |s: &paint::Scene, x: usize| s.rasterize().unwrap()[4 * x..4 * x + 4].to_vec();
        let draw = |t: &mut Tree| {
            t.refresh(80., 10., 1.).unwrap();
            t.seal().unwrap()
        };
        writer
            .apply(&strip(table, bar(&[fade()])), 1.)
            .unwrap()
            .install(&mut t);
        let old = draw(&mut t);
        let pressed = old.hits.target_at(old.viewport, 5., 5.).unwrap().0;
        let index = t.elements.slots[pressed.0].index;
        let cut = writer
            .apply_with_frame(&patch(2, 0, &[]), 1., None, old.exit_frame.clone())
            .unwrap();
        assert!(writer.apply(&set_bar(table, bar(&[])), 1.).is_err());
        let green = block(&[px(1, 20.), px(2, 10.), color([0, 255, 0]), vec![40, 1]]);
        let reuse = writer
            .apply(
                &patch(1, 1, &[edges(1, 1, &[2, 3]), node(2, 4, green, &[])]),
                1.,
            )
            .unwrap();
        cut.install(&mut t);
        let parked = draw(&mut t);
        assert_eq!(rgba(&parked, 5), [255, 0, 0, 255]);
        assert!(parked.hits.listener_at(parked.viewport, 5., 5.).is_none());
        assert_eq!(
            parked.hits.target_at(parked.viewport, 25., 5.).unwrap().1,
            3
        );
        reuse.install(&mut t);
        let both = draw(&mut t);
        assert_eq!(rgba(&both, 5), [255, 0, 0, 255]);
        assert_eq!(rgba(&both, 25), [0, 255, 0, 255]);
        assert_eq!(rgba(&both, 45), [0, 0, 255, 255]);
        assert!(!both.hits.has_target(pressed));
        assert!(old.hits.has_target(pressed));
        let (key, id, x, ..) = both.hits.target_at(both.viewport, 25., 5.).unwrap();
        assert_eq!((id, x), (2, 5.));
        assert_ne!(pressed, key);
        assert_eq!(t.elements.slots[pressed.0].index, index);
        assert_ne!(t.elements.slots[key.0].index, index);
        // Observe the old endpoint only after the replacement is visible. The
        // same public id isn't a release token. Readers before, during and
        // after the cut remain usable across reclamation.
        let at = Instant::now();
        t.motion_endpoints().observe(at);
        t.sample_motion(at + Duration::from_secs(1));
        let transparent = draw(&mut t);
        assert_eq!(rgba(&transparent, 5), [0; 4]);
        t.motion_endpoints().observe(at + Duration::from_secs(1));
        let mut d = writer.cleanup(1., None).unwrap();
        while !d.apply_slice() {}
        d.check_extent().unwrap();
        let clean = d.publish();
        writer.release(d, true);
        clean.install(&mut t);
        writer.collected();
        let final_frame = draw(&mut t);
        assert_eq!(rgba(&final_frame, 5), [0, 255, 0, 255]);
        assert_eq!(
            final_frame
                .hits
                .target_at(final_frame.viewport, 5., 5.)
                .unwrap()
                .0,
            key
        );
        assert_eq!(rgba(&both, 5), [255, 0, 0, 255]);
        assert!(old.hits.has_target(pressed));
    }
}

#[test]
fn interrupted_exit_fades_from_installed_alpha_and_releases_only_after_terminal_install() {
    let mut enter = scalar_spec(35, &[0., 1.], 100., "linear", &[0]);
    enter[0] = 66;
    for table in [false, true] {
        let at = Instant::now();
        let ms = |n| at + Duration::from_millis(n);
        let draw = |t: &mut Tree| {
            t.refresh(80., 10., 1.).unwrap();
            t.seal().unwrap()
        };
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(
            &strip(
                table,
                bar(&[
                    enter.clone(),
                    exit(scalar_spec(35, &[0.8, 0.2], 360., "linear", &[0])),
                ]),
            ),
            1.,
        )
        .unwrap()
        .install_at(&mut t, at);
        draw(&mut t);
        t.motion_endpoints().observe(ms(100));
        t.sample_motion(ms(142));
        let shown = draw(&mut t);
        let first = shown.rasterize().unwrap();
        assert_eq!(&first[..4], &[107, 0, 0, 107]);
        let old = shown.hits.target_at(shown.viewport, 5., 5.).unwrap().0;
        t.sample_motion(ms(184));
        let discarded = draw(&mut t);
        assert_eq!(&discarded.rasterize().unwrap()[..4], &[214, 0, 0, 214]);
        // New latest timing and destination; neither this edit nor the 84%
        // candidate is the displayed source for the real removal.
        p.apply(&set_bar(table, bar(&[fade()])), 1.)
            .unwrap()
            .install_at(&mut t, ms(185));
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(200));
        t.sample_motion(ms(260));
        let start = draw(&mut t);
        assert_eq!(start.rasterize().unwrap(), first);
        // The departed card still contributes its installed translucent ink,
        // not the opaque fill from the last accepted edit or the adjacent peer.
        let coverage = shown.dither_policy().unwrap().unwrap();
        assert_eq!(coverage[..4], [0xff, 0xff, 0xf0, 0]);
        assert_eq!(start.dither_policy().unwrap().unwrap(), coverage);
        assert!(!start.hits.has_target(old));
        assert!(shown.hits.has_target(old));
        t.motion_endpoints().observe(ms(260));
        t.sample_motion(ms(350));
        let half = draw(&mut t);
        assert_eq!(&half.rasterize().unwrap()[..4], &[54, 0, 0, 54]);
        assert_eq!(half.hits.target_at(half.viewport, 25., 5.).unwrap().1, 3);
        t.sample_motion(ms(440));
        let clear = draw(&mut t);
        assert_eq!(&clear.rasterize().unwrap()[..4], &[0; 4]);
        assert!(clear.dither_policy().unwrap().is_none());
        assert_eq!(start.dither_policy().unwrap().unwrap(), coverage);
        let discarded_end = t.motion_endpoints();
        drop(discarded_end);
        assert!(!p.has_finished_exit());
        assert!(t.motion_active());
        assert!(clear.hits.target_at(clear.viewport, 5., 5.).is_none());
        t.motion_endpoints().observe(ms(500));
        assert!(p.has_finished_exit());
        assert!(!t.motion_active());
        let mut d = p.cleanup(1., None).unwrap();
        while !d.apply_slice() {}
        d.check_extent().unwrap();
        let release = d.publish();
        p.release(d, true);
        release.install_at(&mut t, ms(501));
        assert!(!p.has_finished_exit());
        assert!(!t.motion_active());
        drop(discarded);
        let next = draw(&mut t);
        assert_eq!(&next.rasterize().unwrap()[..4], &[0, 0, 255, 255]);
        assert_eq!(next.hits.target_at(next.viewport, 5., 5.).unwrap().1, 3);
        assert_eq!(start.rasterize().unwrap(), first);
    }
}

#[test]
fn a_never_displayed_card_does_not_take_a_visual_slot_on_removal() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let initial = p.apply(&strip(true, bar(&[fade()])), 1.).unwrap();
    let cut = p.apply(&patch(2, 0, &[]), 1.).unwrap();
    initial.install(&mut t);
    cut.install(&mut t);
    check_strip(&mut t, 0);
    assert!(!p.has_finished_exit());
}

#[test]
fn multiple_departing_panels_keep_their_order_before_same_or_different_slot_replacements() {
    use crate::tree::tests::nearby::mounted;
    for slot in [6, 4] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let bg = |rgb| block(&[px(1, 20.), px(2, 10.), color(rgb), vec![61, 1], fade()]);
        let host = || node(1, 4, block(&[px(1, 40.), px(2, 12.)]), &[]);
        p.apply(
            &upload(&[
                mounted(host(), &[(6, 2), (6, 3)]),
                node(2, 4, bg([255, 0, 0]), &[]),
                node(3, 4, bg([0, 255, 0]), &[]),
            ]),
            1.,
        )
        .unwrap()
        .install(&mut t);
        let draw = |t: &mut Tree| {
            t.refresh(60., 30., 1.).unwrap();
            t.seal().unwrap()
        };
        let old = draw(&mut t);
        let ink = old.rasterize().unwrap();
        assert_eq!(&ink[..4], &[0, 255, 0, 255]);
        let press = old.hits.listener_at(old.viewport, 5., 5.).unwrap().key;
        let cut = p
            .apply_with_frame(
                &patch(1, 1, &[edges(1, 4, &[])]),
                1.,
                None,
                old.exit_frame.clone(),
            )
            .unwrap();
        let next = p
            .apply(
                &patch(
                    1,
                    1,
                    &[
                        mounted(edges(1, 4, &[]), &[(slot, 2)]),
                        node(2, 4, bg([0, 0, 255]), &[]),
                    ],
                ),
                1.,
            )
            .unwrap();
        cut.install(&mut t);
        let parked = draw(&mut t);
        assert_eq!(parked.rasterize().unwrap(), ink);
        assert!(parked.hits.captured(press, 5., 5.).is_none());
        assert!(parked.hits.listener_at(parked.viewport, 5., 5.).is_none());
        next.install(&mut t);
        let both = draw(&mut t);
        let y = if slot == 4 { 12 } else { 0 };
        let off = y * 60 * 4;
        let pixels = both.rasterize().unwrap();
        assert_eq!(&pixels[off..off + 4], &[0, 0, 255, 255]);
        if slot == 4 {
            assert_eq!(&pixels[..4], &[0, 255, 0, 255]);
        }
        let hit = both
            .hits
            .listener_at(both.viewport, 5., y as f32 + 5.)
            .unwrap();
        assert_eq!((hit.id, hit.local), (2, [5., 5.]));
        assert_ne!(hit.key, press);
        assert!(old.hits.captured(press, 5., 5.).is_some());
    }
}

#[test]
fn live_cut_keeps_the_card_but_a_claimed_text_moves_only_once() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let text = block(&[text("bye")[2..].to_vec(), vec![61, 1]]);
    let full = upload(&[
        node(1, 1, block(&[]), &[2, 4]),
        node(2, 4, bar(&[fade()]), &[3]),
        node(3, 5, text, &[]),
        node(4, 4, block(&[px(1, 40.), px(2, 16.)]), &[]),
    ]);
    p.apply(&full, 1.).unwrap().install(&mut t);
    let draw = |t: &mut Tree| {
        t.refresh(80., 16., 1.).unwrap();
        t.seal().unwrap()
    };
    let old = draw(&mut t);
    let key = t.elements.ids[&3];
    let cut = patch(1, 1, &[edges(1, 1, &[4]), edges(4, 4, &[3])]);
    p.apply_with_frame(&cut, 1., None, old.exit_frame.clone())
        .unwrap()
        .install(&mut t);
    let parked = draw(&mut t);
    let ink = parked.rasterize().unwrap();
    assert!(parked.hits.target_at(parked.viewport, 4., 5.).is_none());
    assert_eq!(
        parked
            .hits
            .listener_at(parked.viewport, 24., 5.)
            .unwrap()
            .key
            .0,
        key
    );
    for y in 0..10 {
        for x in 0..20 {
            assert_eq!(
                &ink[4 * (y * 80 + x)..4 * (y * 80 + x) + 4],
                &[255, 0, 0, 255]
            );
        }
    }
}

#[test]
fn unadmitted_visual_overlap_refuses_the_cut_before_names_or_input_change() {
    let attrs = bar(&[fade()]);
    let caption = text(&"x".repeat(900));
    let initial = upload(&[
        node(1, 1, block(&[]), &[2]),
        node(2, 4, attrs.clone(), &[3]),
        node(3, 5, caption.clone(), &[]),
    ]);
    let next = patch(2, 4, &[node(4, 4, attrs, &[5]), node(5, 5, caption, &[])]);
    let show = |p: &mut Publisher| {
        let mut t = Tree::for_session(0);
        p.apply(&initial, 1.).unwrap().install(&mut t);
        t.refresh(40., 10., 1.).unwrap();
        let s = t.seal().unwrap();
        (t, s)
    };
    // Price the same wire and new generational keys without a presented
    // departure. Reusing the public tree's 900 glyphs isn't a valid overlap proof.
    let grant = |t: &Tree| t.workspace.as_ref().unwrap().lock().unwrap().bytes();
    let mut control = Publisher::new(0);
    let (mut t, _scene) = show(&mut control);
    let base = grant(&t);
    control.apply(&next, 1.).unwrap().install(&mut t);
    let limit = base.max(grant(&t));
    let mut p = Publisher::with_storage(
        0,
        storage::Storage::with_limits(512 << 20, 2 * limit, 256 << 20),
    );
    let (mut t, old) = show(&mut p);
    let id = old.hits.target_at(old.viewport, 2., 5.).unwrap().0;
    assert_eq!(
        p.apply_with_frame(&next, 1., None, old.exit_frame.clone())
            .err()
            .as_deref(),
        Some(storage::LIMIT)
    );
    assert_eq!(t.encode(), initial);
    assert!(old.hits.has_target(id));
    assert!(!p.has_finished_exit());
    assert!(p.apply(&set(4, 4, bar(&[])), 1.).is_err());
    p.apply(&set(2, 4, bar(&[])), 1.).unwrap().install(&mut t);
    t.refresh(40., 10., 1.).unwrap();
    assert!(t.seal().unwrap().hits.has_target(id));
}

#[test]
fn a_scale_change_rebases_installed_translation_not_an_unshown_edit() {
    let at = Instant::now();
    let move_to = exit(scalar_spec(31, &[0., 15.], 100., "linear", &[0]));
    let card = |x| bar(&[number(31, x), move_to.clone()]);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let draw = |t: &mut Tree, scale| {
        t.refresh(240., 30., scale).unwrap();
        t.seal().unwrap()
    };
    let edge = |s: &Scene| {
        s.rasterize()
            .unwrap()
            .chunks_exact(4)
            .position(|rgba| rgba == [255, 0, 0, 255])
    };
    p.apply(&strip(true, card(5.)), 2.)
        .unwrap()
        .install_at(&mut t, at);
    let old = draw(&mut t, 2.);
    assert_eq!(edge(&old), Some(10));
    p.apply(&set_bar(true, card(16.)), 3.)
        .unwrap()
        .install_at(&mut t, at);
    let discarded = draw(&mut t, 3.);
    assert_eq!(edge(&discarded), Some(48));
    p.apply_with_frame(&patch(2, 0, &[]), 3., None, old.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    assert_eq!(edge(&draw(&mut t, 3.)), Some(15));
    t.motion_endpoints().observe(at);
    t.sample_motion(at + Duration::from_millis(50));
    let mid = draw(&mut t, 2.);
    assert_eq!(edge(&mid), Some(20));
    assert!(mid.hits.listener_at(mid.viewport, 22., 1.).is_none());
    assert_eq!(edge(&old), Some(10));
    assert_eq!(edge(&discarded), Some(48));
}

#[test]
fn a_cut_stops_regular_paint_and_fades_its_displayed_ink_and_translation_in_place() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let draw = |t: &mut Tree| {
        t.refresh(80., 10., 1.).unwrap();
        t.seal().unwrap()
    };
    let spec = keyframes(
        &[
            block(&[color([200, 0, 0]), number(31, 0.)]),
            block(&[number(31, 10.), color([0, 200, 0])]),
        ],
        100.,
        "linear",
        &[1],
    );
    for shared in [false, true] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&strip(shared, bar(&[spec.clone(), fade()])), 1.)
            .unwrap()
            .install_at(&mut t, at);
        present_initial(&mut t, at, 80., 10., 1.);
        t.sample_motion(ms(50));
        let shown = draw(&mut t);
        let front = shown.rasterize().unwrap();
        assert_eq!(&front[5 * 4..6 * 4], [100, 100, 0, 255]);
        let k = shown.hits.target_at(shown.viewport, 6., 2.).unwrap().0;
        t.sample_motion(ms(75));
        let discard = draw(&mut t);
        assert!(discard.rasterize().unwrap() != front);
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(80));
        let ghost = draw(&mut t);
        assert!(ghost.rasterize().unwrap() == front);
        assert!(!ghost.hits.has_target(k));
        t.motion_endpoints().observe(ms(82));
        t.sample_motion(ms(172));
        let mid = draw(&mut t);
        let ink = mid.rasterize().unwrap();
        assert_eq!(&ink[5 * 4..6 * 4], [50, 50, 0, 128]);
        assert_eq!(&ink[..4], [0; 4]);
        assert!(shown.hits.has_target(k));
        assert_eq!(
            &shown.rasterize().unwrap()[5 * 4..6 * 4],
            [100, 100, 0, 255]
        );
    }
}

#[test]
fn a_cut_replaces_a_paint_change_with_an_exit_from_its_installed_sample() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let card = |x| {
        bar(&[
            fade(),
            number(31, x),
            super::sidebar::policy("move_x", 100., "linear"),
        ])
    };
    let draw = |t: &mut Tree, time| {
        t.sample_motion(ms(time));
        t.refresh(80., 10., 1.).unwrap();
        t.seal().unwrap()
    };
    for shared in [false, true] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&strip(shared, card(0.)), 1.)
            .unwrap()
            .install_at(&mut t, at);
        draw(&mut t, 0).size_frame.observe(at);
        p.apply(&set_bar(shared, card(12.)), 1.)
            .unwrap()
            .install_at(&mut t, ms(1));
        draw(&mut t, 1).size_frame.observe(ms(1));
        let shown = draw(&mut t, 51);
        let k = shown.hits.target_at(shown.viewport, 7., 1.).unwrap().0;
        let lost = draw(&mut t, 101);
        assert_ne!(shown.rasterize().unwrap(), lost.rasterize().unwrap());
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(102));
        let start = draw(&mut t, 102);
        assert!(!start.hits.has_target(k));
        assert_eq!(shown.rasterize().unwrap(), start.rasterize().unwrap());
        t.motion_endpoints().observe(ms(102));
        let half = draw(&mut t, 192);
        let ink = half.rasterize().unwrap();
        assert_eq!(&ink[5 * 4..7 * 4], [0, 0, 0, 0, 128, 0, 0, 128]);
        assert_eq!(
            half.hits
                .target_at(half.viewport, 21., 2.)
                .map(|(_, i, x, y)| (i, x, y)),
            Some((3, 1., 2.))
        );
        assert!(shown.hits.has_target(k));
    }
}

#[test]
fn one_shot_symbolic_regular_uses_only_row_zero_and_a_symbolic_enter_uses_neither_endpoint() {
    let weight = |v: f64| [vec![1, 3], v.to_be_bytes().to_vec()].concat();
    for (first, w) in [
        (px(1, 10.), 10),
        (vec![1, 0], 40),
        (vec![1, 1], 0),
        (weight(3.), 60),
    ] {
        let reg = keyframes(
            &[block(&[first]), block(&[vec![1, 0]]), block(&[px(1, 32.)])],
            100.,
            "linear",
            &[1],
        );
        let mut ent = reg.clone();
        ent[0] = 66;
        for shared in [false, true] {
            let mut d = Tree::default();
            for (i, fields, width) in [
                (0, vec![ent.clone()], 20),
                (1, vec![reg.clone()], w),
                (2, vec![reg.clone(), ent.clone()], w),
                (3, vec![ent.clone(), reg.clone(), fade()], w),
            ] {
                let a = bar(&fields);
                if i == 0 {
                    let bytes = strip(shared, a);
                    d.upload(&bytes).unwrap();
                    assert_eq!(d.encode(), bytes);
                } else {
                    d.patch(&set_bar(shared, a)).unwrap();
                }
                check_strip(&mut d, width);
            }
            let mut p = Publisher::new(0);
            let at = Instant::now();
            let mut live = Tree::for_session(0);
            p.apply(&strip(shared, bar(std::slice::from_ref(&reg))), 1.)
                .unwrap()
                .install_at(&mut live, at);
            assert_strip(&mut live, w);
            live.motion_endpoints().observe(at);
            assert!(
                p.apply(&set_bar(shared, bar(std::slice::from_ref(&ent))), 1.)
                    .is_err()
            );
            live.sample_motion(at + Duration::from_millis(50));
            assert_strip(&mut live, 40);
        }
    }
}

#[test]
fn a_two_axis_exit_reflows_from_the_installed_changing_card_not_the_discarded_endpoint() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let plain = |w, h| [px(1, w), px(2, h), color([255, 0, 0]), vec![40, 1]];
    let card = |w, h| {
        let a = sidebar::policy("width", 100., "linear");
        let b = sidebar::policy("height", 100., "linear");
        let body = [&[0, 2][..], &a[7..], &b[7..]].concat();
        let policy = [&[84][..], &(body.len() as u32).to_be_bytes(), &body].concat();
        let retire = exit(keyframes(
            &[
                block(&[px(1, 4.), px(2, 2.)]),
                block(&[px(2, 2.), px(1, 8.)]),
            ],
            100.,
            "linear",
            &[0],
        ));
        block(
            &plain(w, h)
                .into_iter()
                .chain([policy, retire])
                .collect::<Vec<_>>(),
        )
    };
    let draw = |t: &mut Tree, time| {
        t.sample_motion(ms(time));
        t.refresh(80., 10., 1.).unwrap();
        t.seal().unwrap()
    };
    for shared in [false, true] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&strip(shared, card(20., 4.)), 1.)
            .unwrap()
            .install_at(&mut t, at);
        draw(&mut t, 0).size_frame.observe(at);
        p.apply(&set_bar(shared, card(60., 8.)), 1.)
            .unwrap()
            .install_at(&mut t, ms(1));
        draw(&mut t, 1).size_frame.observe(ms(1));
        let shown = draw(&mut t, 51);
        let k = shown.hits.target_at(shown.viewport, 20., 2.).unwrap().0;
        let lost = draw(&mut t, 101);
        assert_ne!(lost.rasterize().unwrap(), shown.rasterize().unwrap());
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(110));
        let check = |s: &paint::Scene, w, h| {
            let mut d = Tree::default();
            d.upload(&strip(shared, block(&plain(w, h)))).unwrap();
            d.refresh(80., 10., 1.).unwrap();
            let cold = d.seal().unwrap();
            assert!(
                s.rasterize().unwrap() == cold.rasterize().unwrap(),
                "expected {w}x{h}"
            );
            assert!(!s.hits.has_target(k));
            for x in 0..80 {
                let hit = s
                    .hits
                    .target_at(s.viewport, x as f32 + 0.5, 2.)
                    .map(|(_, i, u, v)| (i, u, v));
                assert_eq!(
                    hit,
                    if (x as f64) < w {
                        None
                    } else {
                        Some((3, x as f64 + 0.5 - w, 2.))
                    }
                );
            }
        };
        let first = draw(&mut t, 500);
        check(&first, 40., 6.);
        assert_eq!(shown.rasterize().unwrap(), first.rasterize().unwrap());
        t.motion_endpoints().observe(ms(500));
        let half = draw(&mut t, 550);
        check(&half, 24., 4.);
        check(&draw(&mut t, 600), 8., 2.);
        assert!(!p.has_finished_exit());
        t.motion_endpoints().observe(ms(610));
        assert!(p.has_finished_exit());
        let mut d = p.cleanup(1., None).unwrap();
        while !d.apply_slice() {}
        d.check_extent().unwrap();
        let pubn = d.publish();
        p.release(d, true);
        pubn.install(&mut t);
        p.collected();
        assert_strip(&mut t, 0);
        assert!(shown.hits.has_target(k));
        check(&half, 24., 4.);
    }
}

#[test]
fn pixel_exit_reads_the_last_parent_offer_and_rebases_it_at_the_cut() {
    let at = Instant::now();
    let attrs = |len, ex| block(&[len, px(2, 8.), color([255, 0, 0]), vec![40, 1], ex]);
    let scene = upload(&[
        node(1, 1, block(&[vec![1, 0], vec![2, 0]]), &[2, 3]),
        node(2, 4, attrs(vec![1, 0], fade()), &[]),
        node(
            3,
            4,
            block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
            &[],
        ),
    ]);
    let size = exit(keyframes(
        &[block(&[px(1, 8.)]), block(&[px(1, 20.)])],
        100.,
        "linear",
        &[0],
    ));
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&scene, 2.).unwrap().install_at(&mut t, at);
    let draw = |t: &mut Tree, w, scale| {
        t.refresh(w, 16., scale).unwrap();
        t.seal().unwrap()
    };
    let edge = |s: &Scene| {
        s.rasterize()
            .unwrap()
            .chunks_exact(4)
            .position(|rgba| rgba == [0, 0, 255, 255])
            .unwrap()
    };
    let small = draw(&mut t, 80., 2.);
    let shown = draw(&mut t, 160., 2.);
    assert_eq!((edge(&small), edge(&shown)), (40, 80));
    let k = shown.hits.target_at(shown.viewport, 20., 2.).unwrap().0;
    p.apply(&set(2, 4, attrs(px(1, 10.), size.clone())), 3.)
        .unwrap()
        .install_at(&mut t, at);
    let discarded = draw(&mut t, 240., 3.);
    assert_eq!(edge(&discarded), 30);
    p.apply_with_frame(&patch(2, 0, &[]), 3., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    let first = draw(&mut t, 240., 3.);
    assert_eq!(edge(&first), 120);
    assert!(!first.hits.has_target(k));
    t.motion_endpoints().observe(at);
    t.sample_motion(at + Duration::from_millis(50));
    assert_eq!(edge(&draw(&mut t, 160., 2.)), 60);
    assert_eq!(edge(&shown), 80);
    // The latest declaration can fit even when the displayed source can't.
    // Refuse the cut before losing the name or publishing an oversized ghost.
    drop(t);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&scene, 1.).unwrap().install_at(&mut t, at);
    let huge = draw(&mut t, 150000., 1.);
    p.apply(&set(2, 4, attrs(px(1, 10.), size)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    assert_eq!(
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, huge.exit_frame.clone())
            .err()
            .as_deref(),
        Some("installed exit extent exceeds pixel range")
    );
    p.apply(&set(2, 4, attrs(px(1, 9.), fade())), 1.)
        .unwrap()
        .install_at(&mut t, at);
    assert_eq!(edge(&draw(&mut t, 80., 1.)), 9);
}

#[test]
fn a_paint_cut_holds_only_the_displayed_pixel_axes_of_the_interrupted_policy() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let draw = |t: &mut Tree, n| {
        t.sample_motion(ms(n));
        t.refresh(80., 10., 1.).unwrap();
        t.seal().unwrap()
    };
    let reg = keyframes(
        &[block(&[px(1, 12.)]), block(&[px(1, 52.)])],
        100.,
        "linear",
        &[0],
    );
    for tag in [65, 66, 84] {
        let card = |w, active| {
            let mut fields = vec![
                px(1, w),
                px(2, 10.),
                color([255, 0, 0]),
                vec![40, 1],
                fade(),
            ];
            if active {
                if tag == 84 {
                    fields.push(sidebar::policy("width", 100., "linear"));
                } else {
                    let mut s = reg.clone();
                    s[0] = tag;
                    fields.push(s);
                }
            }
            block(&fields)
        };
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        p.apply(&strip(true, card(12., true)), 1.)
            .unwrap()
            .install_at(&mut t, at);
        draw(&mut t, 0).size_frame.observe(at);
        t.motion_endpoints().observe(at);
        if tag == 84 {
            p.apply(&set_bar(true, card(52., true)), 1.)
                .unwrap()
                .install_at(&mut t, at);
            draw(&mut t, 0).size_frame.observe(at);
        }
        let installed = draw(&mut t, 50);
        let k = installed
            .hits
            .target_at(installed.viewport, 30., 2.)
            .unwrap()
            .0;
        // An accepted withdrawal/new base and a later sample are not evidence
        // that this geometry was displayed. Captured entrances also survive
        // the withdrawal while public, but must stop ticking in private.
        p.apply(&set_bar(true, card(8., false)), 1.)
            .unwrap()
            .install_at(&mut t, ms(60));
        let later = draw(&mut t, 75);
        assert!(later.rasterize().unwrap() != installed.rasterize().unwrap());
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, installed.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(100));
        let first = draw(&mut t, 100);
        assert!(first.rasterize().unwrap() == installed.rasterize().unwrap());
        t.motion_endpoints().observe(ms(100));
        let mid = draw(&mut t, 190);
        let ink = mid.rasterize().unwrap();
        assert_eq!(&ink[31 * 4..33 * 4], &[128, 0, 0, 128, 0, 0, 255, 255]);
        assert!(!mid.hits.has_target(k));
        assert_eq!(
            mid.hits
                .target_at(mid.viewport, 35., 3.)
                .map(|(_, i, x, y)| (i, x, y)),
            Some((3, 3., 3.))
        );
        assert!(installed.hits.has_target(k));
    }
}

#[test]
fn a_cut_after_policy_withdrawal_keeps_the_installed_text_reveal_not_just_box_size() {
    let at = Instant::now();
    let attrs = |change: bool| {
        let fields = [px(1, 16.), px(2, 30.), vec![40, 1], fade()]
            .into_iter()
            .chain(change.then(|| sidebar::policy("width", 100., "linear")))
            .collect::<Vec<_>>();
        block(&fields)
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(
        &upload(&[
            node(1, 1, block(&[px(1, 120.), px(2, 30.)]), &[2]),
            node(2, 4, attrs(true), &[3]),
            node(3, 5, text("Live Preview"), &[]),
        ]),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    let draw = |t: &mut Tree| {
        t.refresh(120., 30., 1.).unwrap();
        t.seal().unwrap()
    };
    let shown = draw(&mut t);
    let saved = shown.rasterize().unwrap();
    let overflow = |p: &[u8]| {
        p.chunks_exact(4)
            .enumerate()
            .any(|(i, c)| i % 120 > 20 && c[3] != 0)
    };
    assert!(!overflow(&saved));
    assert!(saved.chunks_exact(4).any(|c| c[3] != 0));
    p.apply(&set(2, 4, attrs(false)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    assert!(overflow(&draw(&mut t).rasterize().unwrap()));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    assert!(saved == draw(&mut t).rasterize().unwrap());
}
