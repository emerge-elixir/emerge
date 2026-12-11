use super::*;
use crate::tree::tests::nearby::{chip, mounted};

fn row_attrs(width: Option<f64>, policy: bool, gap: f64) -> Bytes {
    block(
        &[
            width.map_or(vec![1, 1], |w| px(1, w)),
            px(2, 30.),
            [vec![3, 0], 3f64.to_be_bytes().to_vec()].concat(),
            number(4, gap),
            color([255, 0, 0]),
            vec![40, 1],
        ]
        .into_iter()
        .chain(policy.then(|| sidebar::policy("width", 1000., "linear")))
        .collect::<Vec<_>>(),
    )
}
fn doc(width: Option<f64>, policy: bool, word: &str, gap: f64, second: bool) -> Bytes {
    let rows = vec![
        node(1, 1, block(&[vec![1, 0], px(2, 30.)]), &[2, 3]),
        mounted(
            node(
                2,
                1,
                row_attrs(width, policy, gap),
                if second { &[4, 5] } else { &[4] },
            ),
            &[(3, 8)],
        ),
        node(8, 4, chip(22., 30., [0, 255, 0], true), &[]),
        node(4, 5, text(word), &[]),
        node(
            3,
            4,
            block(&[px(1, 11.), px(2, 30.), vec![40, 1], color([0, 0, 255])]),
            &[],
        ),
    ];
    upload(
        &rows
            .into_iter()
            .chain(second.then(|| {
                node(
                    5,
                    4,
                    block(&[
                        vec![1, 1],
                        [vec![3, 0], 2f64.to_be_bytes().to_vec()].concat(),
                    ]),
                    &[9],
                )
            }))
            .chain(second.then(|| node(9, 5, text("tail"), &[])))
            .collect::<Vec<_>>(),
    )
}
// Static Row: ordinary measurement supplies the destination. Ordinary fixed
// width placement, clipping and local picks supply the oracle at each sample.
fn plain(s: f32, w: Option<f64>, word: &str, gap: f64, second: bool) -> Tree {
    let mut t = Tree::default();
    t.upload_scaled(&doc(w, false, word, gap, second), s)
        .unwrap();
    t.refresh(400. * s, 40. * s, s).unwrap();
    t
}
fn goal(s: f32, word: &str, gap: f64, second: bool) -> f64 {
    let t = plain(s, None, word, gap, second);
    f64::from(t.layers.frames[t.elements.ids[&2]].width) / f64::from(s)
}
fn check(
    t: &mut Tree,
    at: Instant,
    s: f32,
    w: f64,
    word: &str,
    gap: f64,
    second: bool,
) -> paint::Scene {
    let mut reference = plain(s, Some(w), word, gap, second);
    t.sample_motion(at);
    t.refresh(400. * s, 40. * s, s).unwrap();
    for (id, frame) in reference.frames() {
        assert_eq!(t.layers.frames[t.elements.ids[&id]], frame, "frame {id}");
    }
    let scene = t.seal().unwrap();
    let expected = reference.seal().unwrap();
    assert!(
        expected.rasterize().unwrap() == scene.rasterize().unwrap(),
        "ordinary RGBA at {w}"
    );
    // The independently escaping Right panel advances with the owner, but
    // is not a third input to its natural width. Probe past the follower.
    let x = (w as f32 + 15.) * s;
    assert_eq!(scene.hits.target_at(scene.viewport, x, 5.).unwrap().1, 8);
    for x in 0..(400. * s) as usize {
        let hit = |s: &paint::Scene| {
            s.hits
                .target_at(s.viewport, x as f32 + 0.5, 5.)
                .map(|(_, id, x, y)| (id, x, y))
        };
        assert_eq!(hit(&scene), hit(&expected));
    }
    scene
}
#[test]
fn a_sparse_text_edit_moves_the_horizontal_follower_from_installed_width() {
    for s in [1., 1.5] {
        let (mut p, mut t) = (Publisher::new(0), Tree::for_session(0));
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let short = "S";
        let long = "Something";
        let a = goal(s, short, 5., true);
        let b = goal(s, long, 5., true);
        assert!(a < b);
        p.apply(&doc(None, true, short, 5., true), s)
            .unwrap()
            .install_at(&mut t, start);
        check(&mut t, start, s, a, short, 5., true)
            .size_frame
            .observe(start);
        p.apply(&set(4, 5, text(long)), s)
            .unwrap()
            .install_at(&mut t, at(100));
        let reads = t.layers.content_operand_edges;
        check(&mut t, at(100), s, a, long, 5., true)
            .size_frame
            .observe(at(100));
        assert_eq!(t.layers.content_operand_edges - reads, 2);
        let mid = (a + b) / 2.;
        let pin = check(&mut t, at(600), s, mid, long, 5., true);
        pin.size_frame.observe(at(600));
        let pixels = pin.rasterize().unwrap();
        drop(check(
            &mut t,
            at(850),
            s,
            a + (b - a) * 0.75,
            long,
            5.,
            true,
        ));
        assert_eq!(
            t.layers.content_operand_edges - reads,
            2,
            "no endpoint reads for mere samples"
        );
        let c = goal(s, long, 11., true);
        assert_eq!(c - b, 6.);
        p.apply(&set(2, 1, row_attrs(None, true, 11.)), s)
            .unwrap()
            .install_at(&mut t, at(900));
        check(&mut t, at(900), s, mid, long, 11., true)
            .size_frame
            .observe(at(900));
        check(&mut t, at(1900), s, c, long, 11., true)
            .size_frame
            .observe(at(1900));
        assert!(!t.motion_active());
        let d = goal(s, long, 11., false);
        assert!(d < b);
        p.apply(&patch(2, 2, &[mounted(edges(2, 1, &[4]), &[(3, 8)])]), s)
            .unwrap()
            .install_at(&mut t, at(2000));
        check(&mut t, at(2000), s, c, long, 11., false)
            .size_frame
            .observe(at(2000));
        check(&mut t, at(3000), s, d, long, 11., false)
            .size_frame
            .observe(at(3000));
        let scale = s * 2.;
        check(&mut t, at(3100), scale, d, long, 11., false)
            .size_frame
            .observe(at(3100));
        check(
            &mut t,
            at(4100),
            scale,
            goal(scale, long, 11., false),
            long,
            11.,
            false,
        )
        .size_frame
        .observe(at(4100));
        assert!(!t.motion_active());
        assert!(pixels == pin.rasterize().unwrap());
    }
}
#[test]
fn a_dependent_or_unfunded_child_cannot_replace_the_natural_width() {
    let full = doc(None, true, "iiii", 5., true);
    let measured = storage::Storage::default();
    let cap = {
        let mut p = Publisher::with_storage(0, measured.clone());
        let _cold = p.apply(&full, 1.).unwrap();
        measured.workspace.bytes().0
    };
    let mut p =
        Publisher::with_storage(0, storage::Storage::with_limits(8 << 20, 2 * cap, 8 << 20));
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    p.apply(&full, 1.).unwrap().install_at(&mut t, start);
    let a = goal(1., "iiii", 5., true);
    let first = check(&mut t, start, 1., a, "iiii", 5., true);
    first.size_frame.observe(start);
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&set(4, 5, text("1234")), 1.)
        .unwrap()
        .install_at(&mut t, at(100));
    let b = goal(1., "1234", 5., true);
    assert!(a < b);
    check(&mut t, at(100), 1., a, "1234", 5., true)
        .size_frame
        .observe(at(100));
    let mid = (a + b) / 2.;
    let pin = check(&mut t, at(600), 1., mid, "1234", 5., true);
    pin.size_frame.observe(at(600));
    let pixels = pin.rasterize().unwrap();
    let saved = t.encode();
    for edit in [
        set(4, 5, text("wrap\nhere")),
        set(4, 5, block(&[vec![1, 0], text("fill")[2..].to_vec()])),
    ] {
        let err = p.apply(&edit, 1.).err().unwrap();
        assert!(
            err.contains("content width Row") || err.contains("multiline text"),
            "{err}"
        );
    }
    assert_eq!(
        p.apply(&set(4, 5, text(&"word".repeat(8000))), 1.)
            .err()
            .as_deref(),
        Some(storage::LIMIT)
    );
    assert!(t.encode() == saved);
    // A real paint edit at unchanged preferred width changes neither the
    // natural operand nor the installation origin of the transition.
    assert_eq!(b, goal(1., "1324", 5., true));
    p.apply(&set(4, 5, text("1324")), 1.)
        .unwrap()
        .install_at(&mut t, at(700));
    let reads = t.layers.content_operand_edges;
    check(&mut t, at(850), 1., a + (b - a) * 0.75, "1324", 5., true)
        .size_frame
        .observe(at(850));
    check(&mut t, at(1100), 1., b, "1324", 5., true)
        .size_frame
        .observe(at(1100));
    assert_eq!(
        t.layers.content_operand_edges, reads,
        "same-width ink is not a new operand"
    );
    assert!(!t.motion_active());
    assert!(pixels == pin.rasterize().unwrap());
}

#[test]
fn a_bound_image_retargets_width_and_ordinary_wrap_redistributes_each_line() {
    use crate::tree::tests::images::{GRID, WIDE, load, loader, path};
    const INVERSE: &str = "test_assets/alpha_inverse.png";
    let epoch = Instant::now();
    let at = |ms| epoch + Duration::from_millis(ms);
    for (root, offered) in [(1, false), (2, false), (1, true), (2, true)] {
        let art = |file| {
            block(&[
                path(file),
                if offered { vec![2, 0] } else { px(2, 30.) },
                vec![40, 1],
            ])
        };
        let s = 1.5;
        let doc = |file, w, policy| {
            upload(&[
                node(1, root, block(&[vec![1, 0]]), &[2, 3, 7]),
                node(2, 1, row_attrs(w, policy, 5.), &[4, 5]),
                node(4, 5, text("i"), &[]),
                node(5, 9, art(file), &[]),
                node(3, 4, chip(25., 20., [0, 0, 255], true), &[]),
                node(
                    7,
                    4,
                    block(&[vec![1, 0], px(2, 20.), color([0, 255, 0]), vec![40, 1]]),
                    &[],
                ),
            ])
        };
        let plain = |file, w, room| {
            let mut t = Tree::default();
            t.upload_scaled(&doc(file, w, false), s).unwrap();
            load(&mut t, &mut loader());
            t.refresh(room, 80. * s, s).unwrap();
            t
        };
        let width = |file| {
            let t = plain(file, None, 320. * s);
            f64::from(t.layers.frames[t.elements.ids[&2]].width) / f64::from(s)
        };
        let a = width(GRID);
        let b = width(WIDE);
        assert_eq!(b - a, if offered { 8. } else { 10. });
        let room = (a as f32 + 28.) * s;
        let (mut p, mut t) = (Publisher::new(0), Tree::for_session(0));
        p.apply(&doc(GRID, None, true), s)
            .unwrap()
            .install_at(&mut t, epoch);
        let mut l = loader();
        load(&mut t, &mut l);
        let check = |t: &mut Tree, ms, file, w| {
            let mut oracle = plain(file, Some(w), room);
            t.sample_motion(at(ms));
            t.refresh(room, 80. * s, s).unwrap();
            for (id, f) in oracle.frames() {
                assert_eq!(t.layers.frames[t.elements.ids[&id]], f, "{ms} id {id}");
            }
            let scene = t.seal().unwrap();
            let expected = oracle.seal().unwrap();
            assert!(expected.rasterize().unwrap() == scene.rasterize().unwrap());
            for y in [4., 54.] {
                for x in 0..room as usize {
                    let pick = |s: &paint::Scene| {
                        s.hits
                            .target_at(s.viewport, x as f32 + 0.5, y)
                            .map(|(_, id, u, v)| (id, u, v))
                    };
                    assert_eq!(pick(&scene), pick(&expected));
                }
            }
            scene
        };
        let pin = check(&mut t, 0, GRID, a);
        pin.size_frame.observe(epoch);
        let pixels = pin.rasterize().unwrap();
        p.apply(&set(5, 9, art(INVERSE)), s)
            .unwrap()
            .install_at(&mut t, at(50));
        let (stale, request) = t.next_image().unwrap();
        p.apply(&set(5, 9, art(WIDE)), s)
            .unwrap()
            .install_at(&mut t, at(100));
        assert!(!l.fulfill(request, |source| t.complete_image(&stale, source)));
        check(&mut t, 100, GRID, a).size_frame.observe(at(100));
        let initial_reads = t.layers.content_operand_edges;
        load(&mut t, &mut l);
        check(&mut t, 200, WIDE, a).size_frame.observe(at(200));
        let reads = t.layers.content_operand_edges;
        assert_eq!(reads - initial_reads, 2);
        let mid = (a + b) / 2.;
        check(&mut t, 700, WIDE, mid).size_frame.observe(at(700));
        if root == 2 {
            assert!(t.layers.frames[t.elements.ids[&3]].y >= 30. * s);
        }
        drop(check(&mut t, 950, WIDE, a + (b - a) * 0.75));
        assert_eq!(t.layers.content_operand_edges, reads);
        p.apply(&set(5, 9, art(GRID)), s)
            .unwrap()
            .install_at(&mut t, at(1000));
        load(&mut t, &mut l);
        check(&mut t, 1000, GRID, mid).size_frame.observe(at(1000));
        let reads = t.layers.content_operand_edges;
        p.apply(&set(5, 9, art(INVERSE)), s)
            .unwrap()
            .install_at(&mut t, at(1500));
        load(&mut t, &mut l);
        check(&mut t, 1500, INVERSE, (mid + a) / 2.)
            .size_frame
            .observe(at(1500));
        check(&mut t, 2000, INVERSE, a).size_frame.observe(at(2000));
        assert_eq!(t.layers.content_operand_edges, reads);
        assert!(!t.motion_active());
        assert_eq!(t.layers.frames[t.elements.ids[&3]].y, 0.);
        assert!(pixels == pin.rasterize().unwrap());
    }
}
