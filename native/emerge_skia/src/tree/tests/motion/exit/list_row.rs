//! A departing list row keeps its slot and both labels, but not their routes.
use super::*;

fn list(row: Bytes) -> Bytes {
    let label = |s| block(&[text(s)[2..].to_vec(), vec![40, 1]]);
    upload(&[
        node(1, 3, block(&[px(1, 96.), px(2, 48.)]), &[2, 5]),
        node(2, 1, row, &[3, 4]),
        node(3, 5, label("one"), &[]),
        node(4, 5, label("two"), &[]),
        node(
            5,
            4,
            block(&[px(1, 96.), px(2, 20.), color([0, 0, 255]), vec![40, 1]]),
            &[],
        ),
    ])
}
fn surface(policies: &[Bytes]) -> Bytes {
    block(
        &[px(1, 80.), px(2, 20.), color([255, 0, 0]), vec![40, 1]]
            .into_iter()
            .chain(policies.iter().cloned())
            .collect::<Vec<_>>(),
    )
}
fn draw(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(96., 48., 1.).unwrap();
    t.seal().unwrap()
}
#[test]
fn a_departing_flat_row_keeps_its_labels_and_releases_the_next_rows_slot_on_display() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let spec = |tag, start, end| {
        let mut data = keyframes(
            &[
                block(&[
                    number(31, start),
                    number(35, if tag == 66 { 0. } else { 1. }),
                ]),
                block(&[number(31, end), number(35, if tag == 66 { 1. } else { 0. })]),
            ],
            200.,
            "linear",
            &[0],
        );
        data[0] = tag;
        data
    };
    let wire = list(surface(&[spec(66, -16., 0.), spec(67, 0., 32.)]));
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
    let plain = |x, alpha| {
        let mut control = Tree::default();
        control
            .upload(&list(surface(&[number(31, x), number(35, alpha)])))
            .unwrap();
        draw(&mut control, at).rasterize().unwrap()
    };
    let first = draw(&mut t, at);
    assert!(first.rasterize().unwrap() == plain(-16., 0.));
    let delayed = draw(&mut t, ms(50));
    assert!(delayed.rasterize().unwrap() == plain(-16., 0.));
    drop((first, delayed));
    t.motion_endpoints().observe(ms(50));
    let midpoint = draw(&mut t, ms(150));
    assert!(midpoint.rasterize().unwrap() == plain(-8., 0.5));
    drop(midpoint);
    let shown = draw(&mut t, ms(250));
    let pin = shown.rasterize().unwrap();
    assert!(pin == plain(0., 1.));
    t.motion_endpoints().observe(ms(250));
    let labels = [3, 4].map(|id| t.elements.ids[&id]);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(300));
    let parked = draw(&mut t, ms(300));
    assert!(parked.rasterize().unwrap() == pin);
    t.motion_endpoints().observe(ms(300));
    let half = draw(&mut t, ms(400));
    assert!(half.rasterize().unwrap() == plain(16., 0.5));
    for x in 0..96 {
        assert!(
            half.hits
                .target_at(half.viewport, x as f32 + 0.5, 8.)
                .is_none()
        );
    }
    for k in labels {
        assert!(t.elements.slots[k].private());
    }
    let pick = |s: &paint::Scene, y| {
        s.hits
            .target_at(s.viewport, 2., y)
            .map(|(_, i, x, y)| (i, x, y))
    };
    assert_eq!(pick(&half, 22.), Some((5, 2., 2.)));
    let terminal = draw(&mut t, ms(500));
    assert_eq!(pick(&terminal, 22.), Some((5, 2., 2.)));
    assert!(!p.has_finished_exit());
    t.motion_endpoints().observe(ms(520));
    let mut d = p.cleanup(1., None).unwrap();
    while !d.apply_slice() {}
    d.check_extent().unwrap();
    let next = d.publish();
    p.release(d, true);
    next.install_at(&mut t, ms(521));
    let released = draw(&mut t, ms(521));
    assert_eq!(pick(&released, 2.), Some((5, 2., 2.)));
    assert_eq!(&released.rasterize().unwrap()[..4], &[0, 0, 255, 255]);
    assert!(shown.rasterize().unwrap() == pin);
    assert!(!t.motion_active());
}

fn editor_row(at: Instant) -> (Publisher, Tree) {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&list(surface(&[fade()])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    p.apply(
        &patch(
            3,
            8,
            &[
                node(8, 4, block(&[]), &[9]),
                node(9, 10, text("editor"), &[]),
            ],
        ),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    (p, t)
}

#[test]
fn a_sparse_editor_replacement_leaves_its_displayed_value_but_no_input_endpoint() {
    let at = Instant::now();
    let (mut p, mut t) = editor_row(at);
    let k = t.elements.ids[&9];
    let shown = draw(&mut t, at);
    assert!(t.elements.editors.contains_key(&k));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    let gone = draw(&mut t, at);
    assert!(gone.rasterize().unwrap() == shown.rasterize().unwrap());
    assert!(!t.elements.editors.contains_key(&k));
    assert!(gone.hits.target_at(gone.viewport, 78., 8.).is_none());
}

#[test]
fn replacing_or_clearing_an_unshown_exit_never_keeps_the_nested_editor_live() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for clear in [false, true] {
        let (mut p, mut t) = editor_row(at);
        let shown = draw(&mut t, at);
        let ink = shown.rasterize().unwrap();
        let editor = shown.hits.listener_at(shown.viewport, 2., 8.).unwrap();
        let key = editor.key;
        assert_eq!(editor.id, 9);
        assert!(shown.hits.target_at(shown.viewport, 78., 8.).is_some());
        let nav = shown.navigation.as_ref().unwrap();
        assert_eq!(nav.tab(None, false).unwrap().key, key);
        assert!(nav.editor(key).is_some());
        // Locate actual editor ink, not just the red background of its row.
        let glyph = ink
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .position(|(i, rgba)| {
                rgba[0] < 128
                    && rgba[3] == 255
                    && shown
                        .hits
                        .listener_at(shown.viewport, (i % 96) as f32 + 0.5, (i / 96) as f32 + 0.5)
                        .is_some_and(|hit| hit.key == key)
            })
            .unwrap();

        let edit = if clear {
            surface(&[])
        } else {
            surface(&[exit(scalar_spec(35, &[1., 0.], 360., "linear", &[0]))])
        };
        p.apply(&set(2, 1, edit), 1.)
            .unwrap()
            .install_at(&mut t, ms(1));
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(2));
        assert!(!t.elements.editors.contains_key(&key.0));
        // At the original 180 ms deadline the replacement is still half visible.
        for elapsed in [0, 180] {
            let time = ms(2 + elapsed);
            let s = draw(&mut t, time);
            let data = s.rasterize().unwrap();
            let pixels = data.as_chunks::<4>().0;
            if clear {
                let (peer, rest) = pixels.split_at(96 * 20);
                assert!(peer.iter().all(|&p| p == [0, 0, 255, 255]));
                assert!(rest.iter().all(|&p| p == [0; 4]));
            } else {
                if elapsed == 0 {
                    assert!(data == ink);
                } else {
                    let [red, _, _, alpha] = pixels[glyph];
                    assert!((127..=128).contains(&alpha));
                    assert!(red < 65, "editor ink lost in the fade");
                }
                assert!(
                    (0..96).all(|x| s.hits.listener_at(s.viewport, x as f32 + 0.5, 8.).is_none())
                );
            }
            assert!(s.hits.captured(key, 2., 8.).is_none());
            if let Some(n) = &s.navigation {
                assert!(n.get(key).is_none());
                assert!(n.editor(key).is_none());
                assert!(n.tab(None, false).is_none_or(|stop| stop.id == 5));
            }
            let y = if clear { 2. } else { 22. };
            let (_, id, u, v) = s.hits.target_at(s.viewport, 2., y).unwrap();
            assert_eq!((id, u, v), (5, 2., 2.));
            t.motion_endpoints().observe(time);
        }
        assert!(shown.hits.captured(key, 2., 8.).is_some());
        assert!(nav.editor(key).is_some());
        assert!(shown.rasterize().unwrap() == ink);
    }
}

#[test]
fn a_cut_uses_the_installed_button_style_and_label_not_a_newer_unshown_frame() {
    use crate::tree::interaction::styles;
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let title = |paint: Bytes| block(&[vec![1, 0], vec![2, 0], paint, vec![40, 1]]);
    let doc = |row, button, label| {
        upload(&[
            node(1, 3, block(&[px(1, 96.), px(2, 48.)]), &[2, 5]),
            node(2, 1, row, &[3]),
            node(3, 4, button, &[4]),
            node(4, 7, block(&[vec![1, 0]]), &[6]),
            node(6, 5, text(label), &[]),
            node(
                5,
                4,
                block(&[px(1, 96.), px(2, 20.), color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ])
    };
    let green = color([0, 255, 0]);
    let paint = block(&[
        vec![1, 0],
        vec![2, 0],
        color([255, 0, 0]),
        state(46, std::slice::from_ref(&green)),
        vec![40, 1],
    ]);
    let x = |x| number(31, x);
    let alpha = |a| number(35, a);
    let exit = exit(keyframes(
        &[block(&[x(0.), alpha(1.)]), block(&[x(32.), alpha(0.)])],
        200.,
        "linear",
        &[0],
    ));
    let plain = |dx, a| {
        let mut control = Tree::default();
        control
            .upload(&doc(
                surface(&[x(dx), alpha(a)]),
                title(green.clone()),
                "displayed",
            ))
            .unwrap();
        draw(&mut control, at).rasterize().unwrap()
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&doc(surface(&[exit]), paint, "displayed"), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let id = {
        let s = draw(&mut t, at);
        s.hits.target_at(s.viewport, 70., 8.).unwrap().0
    };
    let inbox = styles::Inbox::default();
    let mut sel = styles::Selection::default();
    sel.over.push(id);
    inbox.post(&sel);
    inbox.collect(&mut t, false);
    let shown = draw(&mut t, at);
    assert!(shown.rasterize().unwrap() == plain(0., 1.));
    // Neither a newer ready label nor a ready pointer leave reached display.
    inbox.post(&Default::default());
    inbox.collect(&mut t, false);
    p.apply(&set(6, 5, text("new")), 1.)
        .unwrap()
        .install_at(&mut t, ms(1));
    assert!(draw(&mut t, ms(1)).rasterize().unwrap() != shown.rasterize().unwrap());
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(2));
    assert!(draw(&mut t, ms(2)).rasterize().unwrap() == plain(0., 1.));
    t.motion_endpoints().observe(ms(2));
    let half = draw(&mut t, ms(102));
    assert!(half.rasterize().unwrap() == plain(16., 0.5));
    assert!(half.hits.target_at(half.viewport, 70., 8.).is_none());
    assert_eq!(half.hits.target_at(half.viewport, 2., 22.).unwrap().1, 5);
    assert!(shown.rasterize().unwrap() == plain(0., 1.));
}

#[test]
fn a_wide_sparse_edit_is_not_a_ghost_membership_limit() {
    // Cross the former sixteen-member ceiling with a sparse order edit.
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let at = Instant::now();
    let ids = (4..18).collect::<Vec<_>>();
    let doc = [
        node(1, 3, block(&[px(1, 96.), px(2, 48.)]), &[2]),
        node(2, 1, surface(&[fade()]), &[3]),
        node(3, 1, block(&[]), &ids),
    ]
    .into_iter()
    .chain(ids.iter().map(|&id| node(id, 5, text("x"), &[])))
    .collect::<Vec<_>>();
    p.apply(&upload(&doc), 1.).unwrap().install_at(&mut t, at);
    let _before = draw(&mut t, at);
    let extra = (4..19).collect::<Vec<_>>();
    p.apply(
        &patch(
            3,
            3,
            &[edges(3, 1, &extra), node(18, 5, text("extra"), &[])],
        ),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    let parked = draw(&mut t, at);
    assert!(parked.rasterize().unwrap() == shown.rasterize().unwrap());
    assert!(parked.hits.target_at(parked.viewport, 10., 8.).is_none());
}

#[test]
fn a_claimed_inner_button_is_not_painted_or_retired_with_the_removed_row() {
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let button = block(&[px(1, 40.), px(2, 20.), color([0, 255, 0]), vec![40, 1]]);
    let wire = upload(&[
        node(1, 3, block(&[px(1, 96.), px(2, 48.)]), &[2, 5]),
        node(2, 1, surface(&[fade()]), &[3]),
        node(3, 4, block(&[]), &[4]),
        node(4, 4, button, &[6]),
        node(6, 5, text("move"), &[]),
        node(
            5,
            4,
            block(&[px(1, 96.), px(2, 20.), color([0, 0, 255])]),
            &[],
        ),
    ]);
    p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let target = shown.hits.target_at(shown.viewport, 30., 8.).unwrap().0;
    p.apply_with_frame(
        &patch(1, 1, &[edges(1, 3, &[5]), edges(5, 4, &[4])]),
        1.,
        None,
        shown.exit_frame.clone(),
    )
    .unwrap()
    .install_at(&mut t, at);
    let scene = draw(&mut t, at);
    let rgba = scene.rasterize().unwrap();
    let pixel = |y| &rgba[4 * (96 * y + 30)..4 * (96 * y + 31)];
    assert_eq!(pixel(8usize), [255, 0, 0, 255]);
    let before = shown.rasterize().unwrap();
    assert_eq!(
        pixel(28usize),
        &before[4 * (96 * 8 + 30)..4 * (96 * 8 + 31)]
    );
    assert!(scene.hits.target_at(scene.viewport, 30., 8.).is_none());
    assert_eq!(
        scene.hits.target_at(scene.viewport, 30., 28.).unwrap().0,
        target
    );
}

#[test]
fn a_nearby_column_freezes_ordinary_and_nearby_ink_from_the_same_install() {
    use crate::tree::tests::nearby::mounted;
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let layer = |rgb| block(&[px(1, 80.), px(2, 20.), color(rgb), vec![40, 1]]);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(
        &upload(&[
            mounted(node(1, 4, layer([0, 0, 255]), &[]), &[(6, 2)]),
            node(2, 3, block(&[px(1, 80.), px(2, 20.), fade()]), &[3]),
            mounted(node(3, 4, layer([255, 0, 0]), &[]), &[(6, 4)]),
            node(
                4,
                4,
                block(&[
                    px(1, 20.),
                    px(2, 10.),
                    color([0, 255, 0]),
                    vec![40, 1],
                    scalar_spec(35, &[1., 0.], 100., "linear", &[0]),
                ]),
                &[],
            ),
        ]),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    present_initial(&mut t, at, 96., 48., 1.);
    let shown = draw(&mut t, ms(25));
    let before = shown.rasterize().unwrap();
    let key = shown.hits.target_at(shown.viewport, 2., 2.).unwrap();
    assert_eq!(key.1, 4);
    let discarded = draw(&mut t, ms(90));
    assert!(discarded.rasterize().unwrap() != before);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(91));
    let gone = draw(&mut t, ms(91));
    assert!(gone.rasterize().unwrap() == before);
    assert!(gone.hits.captured(key.0, 2., 2.).is_none());
    assert_eq!(gone.hits.target_at(gone.viewport, 2., 2.).unwrap().1, 1);
    t.motion_endpoints().observe(ms(91));
    let half = draw(&mut t, ms(181));
    let pixels = half.rasterize().unwrap();
    assert!(
        pixels[1] > 20 && pixels[1] < before[1] && pixels[2] > 20,
        "{:?}",
        &pixels[..4]
    );
    assert_eq!(&pixels[4 * 30..4 * 30 + 4], &[128, 0, 127, 255]);
    assert_eq!(half.hits.target_at(half.viewport, 2., 2.).unwrap().1, 1);
}

#[test]
fn a_departing_thumb_does_not_change_its_replacements_semantic_slot() {
    let at = Instant::now();
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let thumb = |id, ink, fields: Vec<Bytes>| {
        node(
            id,
            4,
            block(
                &[
                    vec![px(1, 20.), px(2, 20.), color(ink), vec![40, 1]],
                    fields,
                ]
                .concat(),
            ),
            &[],
        )
    };
    p.apply(
        &upload(&[
            node(
                1,
                13,
                crate::tree::tests::slider::attrs(0., 100., 25., 1.),
                &[2, 3, 4],
            ),
            node(2, 4, block(&[]), &[]),
            node(3, 4, block(&[]), &[]),
            thumb(4, [255, 0, 0], vec![fade()]),
        ]),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let old = t.elements.ids[&4];
    let f = t.layers.frames[old];
    p.apply_with_frame(
        &patch(4, 5, &[thumb(5, [0, 255, 0], vec![])]),
        1.,
        None,
        shown.exit_frame.clone(),
    )
    .unwrap()
    .install_at(&mut t, at);
    let both = draw(&mut t, at);
    assert_eq!(t.layers.frames[old], f);
    assert_eq!(t.layers.frames[t.elements.ids[&5]], f);
    assert_eq!(
        both.hits
            .target_at(both.viewport, f.x + 4., f.y + 4.)
            .unwrap()
            .1,
        5
    );
}

#[test]
fn a_parent_cut_keeps_an_already_departing_child_at_its_installed_alpha() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let box_attrs = |rgb| block(&[px(1, 80.), px(2, 20.), color(rgb), fade()]);
    p.apply(
        &upload(&[
            node(1, 3, block(&[]), &[2]),
            node(2, 3, box_attrs([255, 0, 0]), &[3]),
            node(3, 4, box_attrs([0, 255, 0]), &[]),
        ]),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    let a = draw(&mut t, at);
    let inner = t.elements.ids[&3];
    p.apply_with_frame(&patch(3, 0, &[]), 1., None, a.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    let _ = draw(&mut t, at);
    t.motion_endpoints().observe(at);
    let b = draw(&mut t, ms(90));
    let ink = b.rasterize().unwrap();
    assert!(ink[0] > 100 && ink[1] > 100);
    drop(draw(&mut t, ms(160)));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, b.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(161));
    let c = draw(&mut t, ms(161));
    assert_eq!(&c.rasterize().unwrap()[..4], &ink[..4]);
    assert!(t.elements.slots[inner].private());
    assert!(t.elements.attrs.motion.get(inner).is_none());
    t.motion_endpoints().observe(ms(161));
    drop(draw(&mut t, ms(390)));
    t.motion_endpoints().observe(ms(390));
    let mut d = p.cleanup(1., None).unwrap();
    while !d.apply_slice() {}
    d.check_extent().unwrap();
    let next = d.publish();
    p.release(d, true);
    next.install_at(&mut t, ms(391));
    assert!(!t.elements.slots.contains_key(inner));
}

#[test]
fn a_shrinking_row_moves_its_follower_without_restoring_child_routes() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let out = exit(keyframes(
        &[block(&[px(2, 7.)]), block(&[px(2, 0.)])],
        200.,
        "linear",
        &[0],
    ));
    let mut enter = scalar_spec(33, &[-90., 0.], 100., "linear", &[0]);
    enter[0] = 66;
    let (mut t, mut p) = (Tree::for_session(0), Publisher::new(0));
    p.apply(&list(surface(&[enter, out])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let still = |turn| {
        let mut control = Tree::default();
        control.upload(&list(surface(&[number(33, turn)]))).unwrap();
        draw(&mut control, at).rasterize().unwrap()
    };
    assert!(draw(&mut t, ms(250)).rasterize().unwrap() == still(-90.));
    t.motion_endpoints().observe(ms(250));
    assert!(draw(&mut t, ms(300)).rasterize().unwrap() == still(-45.));
    let shown = draw(&mut t, ms(350));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(360));
    let first = draw(&mut t, ms(800));
    assert!(first.rasterize().unwrap() == shown.rasterize().unwrap());
    t.motion_endpoints().observe(ms(800));
    for (time, h) in [(900, 10.), (1000, 0.)] {
        let s = draw(&mut t, ms(time));
        let hit = |y| {
            s.hits
                .target_at(s.viewport, 2., y)
                .map(|(_, i, x, y)| (i, x, y))
        };
        assert_eq!(hit(h + 2.), Some((5, 2., 2.)));
        if h > 0. {
            assert_eq!(hit(2.), None)
        }
        assert!(!p.has_finished_exit());
    }
    t.motion_endpoints().observe(ms(1100));
    assert!(p.has_finished_exit());
}

#[test]
fn a_front_menu_is_scaled_once_even_when_a_live_sibling_changes_scale_at_removal() {
    let start = Instant::now();
    let ms = |m| start + Duration::from_millis(m);
    let sibling = |scale| {
        block(&[
            px(1, 20.),
            px(2, 20.),
            number(78, scale),
            vec![5, 2],
            vec![6, 2],
            vec![40, 1],
        ])
    };
    let sample = |t: &mut Tree, at: Instant, alpha: u8| {
        t.sample_motion(at);
        t.refresh(480., 320., 1.).unwrap();
        let s = t.seal().unwrap();
        let pixels = s.rasterize().unwrap();
        for (i, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
            let inside = i % 480 < 245 && i / 480 < 100;
            assert_eq!(
                *pixel,
                if inside { [alpha, 0, 0, alpha] } else { [0; 4] },
                "at {},{}",
                i % 480,
                i / 480
            );
        }
        s
    };
    for scaled in [false, true] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let host = block(&[vec![1, 0], vec![2, 0], number(78, 1.25)]);
        let menu = block(&[
            px(1, 196.),
            px(2, 80.),
            color([255, 0, 0]),
            vec![40, 1],
            fade(),
        ]);
        let kids: &[u64] = if scaled { &[4] } else { &[] };
        let doc = upload(
            &[
                nearby::mounted(node(1, 4, host, kids), &[(6, 2)]),
                node(2, 3, menu, &[3]),
                node(3, 4, block(&[px(1, 40.), px(2, 40.), vec![40, 1]]), &[]),
            ]
            .into_iter()
            .chain(scaled.then(|| node(4, 4, sibling(1.1), &[])))
            .collect::<Vec<_>>(),
        );
        p.apply(&doc, 1.).unwrap().install_at(&mut t, start);
        let old = sample(&mut t, start, 255);
        let listeners = [(5., 5., 3), (244., 99., 2)].map(|(x, y, id)| {
            let (key, target, ..) = old.hits.target_at(old.viewport, x, y).unwrap();
            assert_eq!(target, id);
            (key, x, y)
        });
        if scaled {
            assert_eq!(t.layers.frames[t.elements.ids[&4]].width, 27.5);
        }
        let cut = patch(
            1,
            1,
            &std::iter::once(edges(1, 4, kids))
                .chain(scaled.then(|| attr_record(4, 4, sibling(1.2))))
                .collect::<Vec<_>>(),
        );
        p.apply_with_frame(&cut, 1., None, old.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(1));
        for (time, alpha) in [(1, 255), (91, 128), (181, 0)] {
            let gone = sample(&mut t, ms(time), alpha);
            for (key, x, y) in listeners {
                assert!(!gone.hits.has_target(key));
                assert!(gone.hits.captured(key, x, y).is_none());
                assert!(gone.hits.target_at(gone.viewport, x, y).is_none());
                assert!(old.hits.has_target(key));
            }
            if scaled {
                assert_eq!(t.layers.frames[t.elements.ids[&4]].width, 30.);
                assert_eq!(gone.hits.target_at(gone.viewport, 451., 291.).unwrap().1, 4);
            }
            assert!(!p.has_finished_exit());
            t.motion_endpoints().observe(ms(time));
            assert_eq!(p.has_finished_exit(), time == 181);
            assert_eq!(t.motion_active(), time < 181);
        }
        assert_eq!(&old.rasterize().unwrap()[..4], &[255, 0, 0, 255]);
    }
}

#[test]
fn a_frozen_long_field_keeps_installed_bytes_through_a_discarded_shorter_value() {
    let at = Instant::now();
    let (mut p, mut t) = editor_row(at);
    let k = t.elements.ids[&9];
    let key = Attachment(k, t.elements.slots[k].attachment);
    let field = t.elements.editors[&k].input.clone();
    let inbox = editor::Inbox::default();
    assert!(inbox.pick(key, &field, editor::Pick::Caret(0, false)));
    assert!(
        inbox
            .append(
                key,
                &field,
                &"www".repeat(240),
                at,
                false,
                |_| unreachable!()
            )
            .unwrap()
    );
    assert!(inbox.collect(&mut t));
    let shown = draw(&mut t, at);
    let pixels = shown.rasterize().unwrap();
    assert_eq!(
        shown
            .exit_frame
            .values
            .as_ref()
            .unwrap()
            .get(k)
            .unwrap()
            .len(),
        726
    );
    p.apply(&set(9, 10, text("i")), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let discarded = draw(&mut t, at);
    assert!(pixels != discarded.rasterize().unwrap());
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    let gone = draw(&mut t, at);
    assert!(pixels == gone.rasterize().unwrap());
    assert!(!t.elements.editors.contains_key(&k));
    assert!(
        gone.navigation
            .as_ref()
            .and_then(|n| n.editor(key))
            .is_none()
    );
    assert!(gone.hits.listener_at(gone.viewport, 2., 8.).is_none());
    assert!(pixels == shown.rasterize().unwrap());
}
