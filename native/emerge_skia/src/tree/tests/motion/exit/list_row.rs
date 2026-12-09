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
                node(9, 5, text("nested"), &[]),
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
