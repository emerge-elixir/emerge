use super::*;

// A real Column, not a second solver: every expected pose is an independent
// ordinary document with the same paragraph widths, gaps and insets.
fn attrs(height: Option<f64>, animated: bool, gap: f64) -> Bytes {
    block(
        &[
            vec![1, 0],
            height.map_or(vec![2, 1], |n| px(2, n)),
            [vec![3, 0], 3f64.to_be_bytes().to_vec()].concat(),
            number(4, gap),
            color([90, 16, 24]),
            vec![40, 1],
        ]
        .into_iter()
        .chain(animated.then(|| sidebar::policy("height", 1000., "linear")))
        .collect::<Vec<_>>(),
    )
}
fn doc(h: Option<f64>, animated: bool, words: &str, gap: f64, second: bool) -> Bytes {
    let body = block(&[vec![1, 0], number(16, 14.)]);
    let mut nodes = vec![
        node(1, 3, block(&[vec![1, 0]]), &[2, 3]),
        node(
            2,
            3,
            attrs(h, animated, gap),
            if second { &[4, 6] } else { &[4] },
        ),
        node(4, 1, block(&[vec![1, 0]]), &[14, 15]),
        node(14, 7, body.clone(), &[5]),
        node(5, 5, text(words), &[]),
        node(15, 4, block(&[px(1, 8.), px(2, 8.)]), &[]),
    ];
    if second {
        nodes.extend([
            node(6, 7, body, &[7]),
            node(7, 5, text("Another paragraph"), &[]),
        ]);
    }
    nodes.push(node(
        3,
        4,
        block(&[vec![1, 0], px(2, 10.), color([0, 0, 255]), vec![40, 1]]),
        &[],
    ));
    upload(&nodes)
}
fn reference(w: f32, s: f32, h: Option<f64>, words: &str, gap: f64, second: bool) -> Tree {
    let mut d = Tree::default();
    d.upload_scaled(&doc(h, false, words, gap, second), s)
        .unwrap();
    d.refresh(w * s, 400. * s, s).unwrap();
    d
}
fn goal(w: f32, s: f32, words: &str, gap: f64, second: bool) -> f64 {
    let d = reference(w, s, None, words, gap, second);
    f64::from(d.layers.frames[d.elements.ids[&2]].height) / f64::from(s)
}
fn check(
    t: &mut Tree,
    at: Instant,
    [w, s]: [f32; 2],
    h: f64,
    words: &str,
    gap: f64,
    second: bool,
) -> paint::Scene {
    let mut plain = reference(w, s, Some(h), words, gap, second);
    t.sample_motion(at);
    t.refresh(w * s, 400. * s, s).unwrap();
    for (id, r) in plain.frames() {
        assert_eq!(
            t.layers.frames[t.elements.ids[&id]], r,
            "frame {id}, w={w}, h={h}"
        );
    }
    let scene = t.seal().unwrap();
    let expected = plain.seal().unwrap();
    assert!(
        scene.rasterize().unwrap() == expected.rasterize().unwrap(),
        "ordinary RGBA at {h}"
    );
    for y in 0..(400. * s) as usize {
        let hit = |s: &paint::Scene| {
            s.hits
                .target_at(s.viewport, 5., y as f32 + 0.5)
                .map(|(_, id, x, y)| (id, x, y))
        };
        assert_eq!(hit(&scene), hit(&expected));
    }
    scene
}
#[test]
fn sparse_text_edit_and_reoffer_retarget_a_column_from_the_installed_height() {
    for s in [1., 1.5] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        p.apply(&doc(None, true, "short", 5., true), s)
            .unwrap()
            .install_at(&mut t, start);
        let a = goal(120., s, "short", 5., true);
        let b = goal(120., s, WORDS, 5., true);
        let c = goal(260., s, WORDS, 5., true);
        assert!(a < c && c < b);
        let first = check(&mut t, start, [120., s], a, "short", 5., true);
        first.size_frame.observe(start);
        p.apply(&set(5, 5, text(WORDS)), s)
            .unwrap()
            .install_at(&mut t, at(100));
        let cold_edges = t.layers.content_operand_edges;
        let begin = check(&mut t, at(100), [120., s], a, WORDS, 5., true);
        begin.size_frame.observe(at(100));
        let edge_count = t.layers.content_operand_edges;
        assert_eq!(
            edge_count - cold_edges,
            2,
            "one natural reflow for the edited text"
        );
        let half = (a + b) / 2.;
        let pin = check(&mut t, at(600), [120., s], half, WORDS, 5., true);
        pin.size_frame.observe(at(600));
        let pixels = pin.rasterize().unwrap();
        drop(check(
            &mut t,
            at(850),
            [120., s],
            a + (b - a) * 0.75,
            WORDS,
            5.,
            true,
        ));
        assert_eq!(
            t.layers.content_operand_edges, edge_count,
            "samples must not refit body"
        );
        let resize = check(&mut t, at(850), [260., s], half, WORDS, 5., true);
        resize.size_frame.observe(at(850));
        check(
            &mut t,
            at(1350),
            [260., s],
            (half + c) / 2.,
            WORDS,
            5.,
            true,
        )
        .size_frame
        .observe(at(1350));
        check(&mut t, at(1850), [260., s], c, WORDS, 5., true)
            .size_frame
            .observe(at(1850));
        assert!(!t.motion_active());
        assert!(pixels == pin.rasterize().unwrap());
        p.apply(&set(2, 3, attrs(None, true, 11.)), s)
            .unwrap()
            .install_at(&mut t, at(2000));
        let g = goal(260., s, WORDS, 11., true);
        assert!(g > c);
        check(&mut t, at(2000), [260., s], c, WORDS, 11., true)
            .size_frame
            .observe(at(2000));
        check(&mut t, at(3000), [260., s], g, WORDS, 11., true)
            .size_frame
            .observe(at(3000));
        p.apply(&patch(2, 2, &[edges(2, 3, &[4])]), s)
            .unwrap()
            .install_at(&mut t, at(3100));
        let last = goal(260., s, WORDS, 11., false);
        assert!(last < g);
        check(&mut t, at(3100), [260., s], g, WORDS, 11., false)
            .size_frame
            .observe(at(3100));
        check(&mut t, at(4100), [260., s], last, WORDS, 11., false)
            .size_frame
            .observe(at(4100));
        let scale = s * 2.;
        let rebased = goal(120., scale, WORDS, 11., false);
        check(&mut t, at(4200), [120., scale], last, WORDS, 11., false)
            .size_frame
            .observe(at(4200));
        check(&mut t, at(5200), [120., scale], rebased, WORDS, 11., false)
            .size_frame
            .observe(at(5200));
        assert!(!t.motion_active());
    }
}
#[test]
fn a_sparse_edit_cannot_introduce_a_height_dependency_or_unbounded_reader() {
    use crate::tree::tests::attribute_table::{record, table};
    let full = doc(None, true, WORDS, 5., true);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&full, 1.).unwrap().install_at(&mut t, start);
    let mut d = Tree::default();
    d.upload(&full).unwrap();
    let saved = d.encode();
    let a = goal(120., 1., WORDS, 5., true);
    let b = goal(320., 1., WORDS, 5., true);
    let first = check(&mut t, start, [120., 1.], a, WORDS, 5., true);
    first.size_frame.observe(start);
    let pin = check(&mut t, at(100), [320., 1.], a, WORDS, 5., true);
    pin.size_frame.observe(at(100));
    let pixels = pin.rasterize().unwrap();
    let bad_text = block(&[number(78, 2.), text("short")[2..].to_vec()]);
    for edit in [
        set(14, 7, block(&[vec![1, 0], vec![2, 0]])),
        table(5, 5, &[(5, bad_text.clone())], &[record(5, 0, 5, &[])]),
        set(5, 5, bad_text),
        patch(5, 0, &[]),
        set(1, 3, block(&[vec![1, 1]])),
    ] {
        assert!(p.apply(&edit, 1.).is_err());
        assert!(d.patch(&edit).is_err());
        assert_eq!(d.encode(), saved);
    }
    let _ = check(&mut t, at(600), [320., 1.], (a + b) / 2., WORDS, 5., true);
    assert!(pixels == pin.rasterize().unwrap());
}

#[test]
fn unfunded_text_growth_does_not_replace_the_old_content_operand() {
    let full = doc(None, true, WORDS, 5., true);
    let measured = storage::Storage::default();
    let cap = {
        let mut p = Publisher::with_storage(0, measured.clone());
        let _cold = p.apply(&full, 1.).unwrap();
        measured.workspace.bytes().0
    };
    let mut p =
        Publisher::with_storage(0, storage::Storage::with_limits(8 << 20, 2 * cap, 8 << 20));
    let mut t = Tree::for_session(0);
    let now = Instant::now();
    let at = |ms| now + Duration::from_millis(ms);
    p.apply(&full, 1.).unwrap().install_at(&mut t, now);
    let a = goal(120., 1., WORDS, 5., true);
    let b = goal(320., 1., WORDS, 5., true);
    let initial = check(&mut t, now, [120., 1.], a, WORDS, 5., true);
    initial.size_frame.observe(now);
    let pin = check(&mut t, at(100), [320., 1.], a, WORDS, 5., true);
    pin.size_frame.observe(at(100));
    let pixels = pin.rasterize().unwrap();
    assert_eq!(
        p.apply(&set(5, 5, text(&WORDS.repeat(300))), 1.)
            .err()
            .as_deref(),
        Some(storage::LIMIT)
    );
    assert!(t.encode() == full);
    check(&mut t, at(600), [320., 1.], (a + b) / 2., WORDS, 5., true)
        .size_frame
        .observe(at(600));
    assert!(pixels == pin.rasterize().unwrap());
}

#[test]
fn a_below_panel_uses_the_sampled_edge_without_charging_the_content_target() {
    use crate::tree::tests::nearby::{chip, mounted};
    let p_attrs = block(&[vec![1, 0], number(16, 14.)]);
    let make = |height: Option<f64>, animated, words: &str| {
        upload(&[
            node(1, 3, block(&[vec![1, 0]]), &[2]),
            mounted(node(2, 3, attrs(height, animated, 5.), &[4, 6]), &[(4, 9)]),
            node(4, 7, p_attrs.clone(), &[5]),
            node(5, 5, text(words), &[]),
            node(6, 7, p_attrs.clone(), &[7]),
            node(7, 5, text("Another paragraph"), &[]),
            node(9, 4, chip(30., 16., [0, 255, 0], true), &[]),
        ])
    };
    let (mut p, mut t) = (Publisher::new(0), Tree::for_session(0));
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let a = goal(120., 1., "short", 5., true);
    let b = goal(120., 1., WORDS, 5., true);
    p.apply(&make(None, true, "short"), 1.)
        .unwrap()
        .install_at(&mut t, start);
    for (ms, h, words) in [
        (0, a, "short"),
        (100, a, WORDS),
        (600, (a + b) / 2., WORDS),
        (1100, b, WORDS),
    ] {
        if ms == 100 {
            p.apply(&set(5, 5, text(words)), 1.)
                .unwrap()
                .install_at(&mut t, at(ms));
        }
        t.sample_motion(at(ms));
        t.refresh(120., 400., 1.).unwrap();
        let s = t.seal().unwrap();
        s.size_frame.observe(at(ms));
        let mut d = Tree::default();
        d.upload(&make(Some(h), false, words)).unwrap();
        d.refresh(120., 400., 1.).unwrap();
        let expected = d.seal().unwrap();
        let pixels = s.rasterize().unwrap();
        assert!(pixels == expected.rasterize().unwrap());
        let box_ = t.layers.frames[t.elements.ids[&9]];
        assert_eq!(box_.y, h as f32);
        let x = box_.x as usize + 2;
        let y = box_.y.ceil() as usize + 2;
        assert_eq!(&pixels[(120 * y + x) * 4..][..4], &[0, 255, 0, 255]);
        assert_eq!(
            s.hits.target_at(s.viewport, x as f32, y as f32).unwrap().1,
            9
        );
    }
}

mod images;
