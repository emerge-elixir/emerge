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

#[test]
fn a_sparse_edit_cannot_turn_a_parkable_row_into_an_unfunded_branch() {
    let at = Instant::now();
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&list(surface(&[fade()])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    // Replace one direct leaf without resending the row, or add a ninth
    // plain leaf. Both failures precede name withdrawal and clock creation.
    let ids = (10..19).collect::<Vec<_>>();
    let nine = std::iter::once(edges(2, 1, &ids))
        .chain(ids.iter().map(|&id| node(id, 5, text("nine"), &[])))
        .collect::<Vec<_>>();
    for invalid in [
        patch(
            3,
            8,
            &[
                node(8, 4, block(&[]), &[9]),
                node(9, 10, text("editor"), &[]),
            ],
        ),
        patch(2, 2, &nine),
    ] {
        assert!(
            p.apply(&invalid, 1.)
                .err()
                .unwrap()
                .contains("unsupported live exit")
        );
    }
    let next = draw(&mut t, at);
    assert!(shown.rasterize().unwrap() == next.rasterize().unwrap());
    assert_eq!(next.hits.target_at(next.viewport, 78., 8.).unwrap().1, 2);
    let edit = set(4, 5, text("updated"));
    p.apply(&edit, 1.).unwrap().install_at(&mut t, at);
    assert!(draw(&mut t, at).rasterize().unwrap() != shown.rasterize().unwrap());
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
fn a_sparse_edit_below_the_row_must_still_fit_its_display_receipt() {
    // Row + inner Row + fourteen leaves exactly fill the receipt. The edited
    // parent is not the exit owner, and none of its old labels are resent.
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
    let shown = draw(&mut t, at);
    let extra = (4..19).collect::<Vec<_>>();
    assert!(
        p.apply(
            &patch(
                3,
                3,
                &[edges(3, 1, &extra), node(18, 5, text("extra"), &[])]
            ),
            1.
        )
        .is_err()
    );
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
