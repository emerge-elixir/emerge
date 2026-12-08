use super::*;

fn owner(axis: u8, goal: f64, ink: Option<Bytes>, change: bool, reverse: bool) -> Bytes {
    let mut runs: Vec<_> =
        ink.into_iter()
            .chain(change.then(|| {
                sidebar::policy(if axis == 1 { "width" } else { "height" }, 800., "linear")
            }))
            .collect();
    if reverse {
        runs.reverse();
    }
    block(
        &[
            &[
                px(axis, goal),
                px(3 - axis, 8.),
                color([255, 0, 0]),
                vec![40, 1],
            ][..],
            &runs,
        ]
        .concat(),
    )
}
fn scene(axis: u8, a: Bytes) -> Bytes {
    pool(axis, 80., a)
}
fn pool(axis: u8, extent: f64, a: Bytes) -> Bytes {
    upload(&[
        node(
            1,
            if axis == 1 { 1 } else { 3 },
            block(&[px(axis, extent), px(3 - axis, 8.)]),
            &[2, 3],
        ),
        node(2, 4, a, &[]),
        node(
            3,
            4,
            block(&[
                vec![axis, 0],
                px(3 - axis, 8.),
                color([0, 0, 255]),
                vec![40, 1],
            ]),
            &[],
        ),
    ])
}
fn sample(t: &mut Tree, axis: u8, at: Instant, size: f32, alpha: u8) -> paint::Scene {
    sample_in(t, axis, at, 80, size, alpha)
}
fn sample_in(
    t: &mut Tree,
    axis: u8,
    at: Instant,
    extent: u32,
    size: f32,
    alpha: u8,
) -> paint::Scene {
    let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
    t.sample_motion(at);
    let (w, h) = xy(extent as f32, 8.);
    t.refresh(w, h, 1.).unwrap();
    let s = t.seal().unwrap();
    let pixels = s.rasterize().unwrap();
    for i in 0..extent {
        let (x, y) = xy(i as f32 + 0.5, 2.);
        let inside = (i as f32) < size;
        let (_, id, u, v) = s.hits.target_at(s.viewport, x, y).unwrap();
        assert_eq!(
            (id, if axis == 1 { u } else { v }),
            if inside {
                (2, i as f64 + 0.5)
            } else {
                (3, i as f64 + 0.5 - f64::from(size))
            }
        );
        let off = 4 * (w as usize * y as usize + x as usize);
        assert_eq!(
            &pixels[off..off + 4],
            if inside {
                [alpha, 0, 0, alpha]
            } else {
                [0, 0, 255, 255]
            },
            "pixel {i} size {size}"
        );
    }
    s
}
fn present(t: &Tree, s: &paint::Scene, at: Instant) {
    s.size_frame.observe(at);
    t.motion_endpoints().observe(at);
}

#[test]
fn a_regular_opacity_clock_and_size_retarget_keep_distinct_display_boundaries() {
    use super::super::attribute_table::{record, table};
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for (axis, reverse) in [(1, false), (2, true)] {
        let a = |size| {
            owner(
                axis,
                size,
                Some(scalar_spec(35, &[0., 1.], 1000., "linear", &[0])),
                true,
                reverse,
            )
        };
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&scene(axis, a(20.)), 1.)
            .unwrap()
            .install_at(&mut t, at(0));
        let first = sample(&mut t, axis, at(0), 20., 0);
        present(&t, &first, at(0));
        let patch = |size| table(2, 2, &[(4, a(size))], &[record(2, 0, 4, &[])]);
        p.apply(&patch(60.), 1.)
            .unwrap()
            .install_at(&mut t, at(250));
        drop(sample(&mut t, axis, at(250), 20., 64));
        let shown = sample(&mut t, axis, at(400), 20., 102);
        present(&t, &shown, at(400));
        drop(shown);
        let half = sample(&mut t, axis, at(600), 30., 153);
        present(&t, &half, at(600));
        drop(sample(&mut t, axis, at(800), 40., 204));
        p.apply(&patch(70.), 1.)
            .unwrap()
            .install_at(&mut t, at(800));
        let next = sample(&mut t, axis, at(800), 30., 204);
        present(&t, &next, at(800));
        drop(next);
        let ink_done = sample(&mut t, axis, at(1000), 40., 255);
        present(&t, &ink_done, at(1000));
        drop(ink_done);
        assert!(t.motion_active());
        drop(sample(&mut t, axis, at(1600), 70., 255));
        assert!(t.motion_active());
        let end = sample(&mut t, axis, at(1750), 70., 255);
        present(&t, &end, at(1750));
        assert!(!t.motion_active());
        let (x, y) = if axis == 1 { (25., 1.) } else { (1., 25.) };
        assert_eq!(first.hits.target_at(first.viewport, x, y).unwrap().1, 3);
        assert_eq!(half.hits.target_at(half.viewport, x, y).unwrap().1, 2);
    }
}

#[test]
fn replacing_or_withdrawing_one_clock_does_not_restart_the_other() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let a = |size, rev, change| {
        owner(
            1,
            size,
            Some(if rev {
                scalar_spec(35, &[1., 0.], 400., "linear", &[1])
            } else {
                scalar_spec(35, &[0., 1.], 400., "linear", &[1])
            }),
            change,
            false,
        )
    };
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&scene(1, a(20., false, true)), 1.)
        .unwrap()
        .install_at(&mut t, at(0));
    let first = sample(&mut t, 1, at(0), 20., 0);
    present(&t, &first, at(0));
    drop(first);
    let put = |p: &mut Publisher, t: &mut Tree, ms, attrs| {
        p.apply(&set(2, 4, attrs), 1.)
            .unwrap()
            .install_at(t, at(ms))
    };
    put(&mut p, &mut t, 100, a(60., false, true));
    let began = sample(&mut t, 1, at(100), 20., 64);
    present(&t, &began, at(100));
    drop(began);
    put(&mut p, &mut t, 300, a(60., true, true));
    drop(sample(&mut t, 1, at(300), 30., 255));
    let shown = sample(&mut t, 1, at(500), 40., 255);
    present(&t, &shown, at(500));
    drop(shown);
    put(&mut p, &mut t, 700, a(25., true, false));
    let plain_size = sample(&mut t, 1, at(700), 25., 128);
    present(&t, &plain_size, at(700));
    drop(plain_size);
    // Attach at the unchanged plain size without restarting the surviving loop.
    put(&mut p, &mut t, 800, a(25., true, true));
    let s = sample(&mut t, 1, at(800), 25., 64);
    present(&t, &s, at(800));
    drop(s);
    put(&mut p, &mut t, 900, a(65., true, true));
    let s = sample(&mut t, 1, at(900), 25., 255);
    present(&t, &s, at(900));
    drop(s);
    put(&mut p, &mut t, 1100, owner(1, 65., None, true, false));
    let s = sample(&mut t, 1, at(1100), 35., 255);
    present(&t, &s, at(1100));
    drop(s);
    let s = sample(&mut t, 1, at(1700), 65., 255);
    present(&t, &s, at(1700));
    assert!(!t.motion_active());
}

#[test]
fn a_regular_opacity_and_fill_change_use_the_ordinary_joint_goal_and_displayed_source() {
    use super::super::{
        attribute_table::{record, table},
        weighted::weight,
    };
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for axis in [1, 2] {
        let attrs = |length| {
            block(&[
                length,
                px(3 - axis, 8.),
                color([255, 0, 0]),
                vec![40, 1],
                sidebar::policy(if axis == 1 { "width" } else { "height" }, 800., "linear"),
                scalar_spec(35, &[0., 1.], 1000., "linear", &[0]),
            ])
        };
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&pool(axis, 600., attrs(px(axis, 20.))), 1.)
            .unwrap()
            .install_at(&mut t, at(0));
        let patch = |len| table(2, 2, &[(4, attrs(len))], &[record(2, 0, 4, &[])]);
        let show = |t: &mut Tree, ms, n, a| {
            let s = sample_in(t, axis, at(ms), 600, n, a);
            present(t, &s, at(ms));
            s
        };
        let first = show(&mut t, 0, 20., 0);
        p.apply(&patch(vec![axis, 0]), 1.)
            .unwrap()
            .install_at(&mut t, at(400));
        drop(show(&mut t, 400, 20., 102));
        let half = show(&mut t, 600, 90., 153);
        drop(sample_in(&mut t, axis, at(800), 600, 160., 204));
        p.apply(&patch(weight(axis, 3.)), 1.)
            .unwrap()
            .install_at(&mut t, at(800));
        drop(show(&mut t, 800, 90., 204));
        drop(show(&mut t, 1000, 180., 255));
        assert!(t.motion_active());
        drop(show(&mut t, 1600, 450., 255));
        assert!(!t.motion_active());
        // Both clocks have idled. Editing only the actual host's offer starts
        // a new size interval without restarting the completed regular ink.
        p.apply(
            &set(
                1,
                if axis == 1 { 1 } else { 3 },
                block(&[px(axis, 800.), px(3 - axis, 8.)]),
            ),
            1.,
        )
        .unwrap()
        .install_at(&mut t, at(1800));
        let s = sample_in(&mut t, axis, at(1800), 800, 450., 255);
        present(&t, &s, at(1800));
        drop(s);
        assert!(t.motion_active());
        let s = sample_in(&mut t, axis, at(2200), 800, 525., 255);
        present(&t, &s, at(2200));
        drop(s);
        // Withdrawing the fill policy restores its ordinary allocation without changing ink.
        let b = block(&[
            weight(axis, 3.),
            px(3 - axis, 8.),
            color([255, 0, 0]),
            vec![40, 1],
            scalar_spec(35, &[0., 1.], 1000., "linear", &[0]),
        ]);
        p.apply(&set(2, 4, b), 1.)
            .unwrap()
            .install_at(&mut t, at(2200));
        let s = sample_in(&mut t, axis, at(2200), 800, 600., 255);
        present(&t, &s, at(2200));
        assert!(!t.motion_active());
        let xy = if axis == 1 { (50., 1.) } else { (1., 50.) };
        assert_eq!(
            first.hits.target_at(first.viewport, xy.0, xy.1).unwrap().1,
            3
        );
        assert_eq!(half.hits.target_at(half.viewport, xy.0, xy.1).unwrap().1, 2);
    }
}

#[test]
fn a_fill_mount_has_its_real_first_share_and_a_new_opacity_run_leaves_its_size_clock_alone() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for axis in [1, 2] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let attrs = |n, ink: Option<[f64; 2]>| {
            block(
                &[
                    &[
                        super::super::weighted::weight(axis, n),
                        px(3 - axis, 8.),
                        color([255, 0, 0]),
                        vec![40, 1],
                        sidebar::policy(if axis == 1 { "width" } else { "height" }, 800., "linear"),
                    ][..],
                    &ink.map(|colors| scalar_spec(35, &colors, 400., "linear", &[1]))
                        .into_iter()
                        .collect::<Vec<_>>(),
                ]
                .concat(),
            )
        };
        let put = |p: &mut Publisher, t: &mut Tree, ms, b| {
            p.apply(&set(2, 4, b), 1.).unwrap().install_at(t, at(ms))
        };
        let up = Some([0., 1.]);
        let down = Some([1., 0.]);
        p.apply(&pool(axis, 80., attrs(1., up)), 1.)
            .unwrap()
            .install_at(&mut t, at(0));
        drop(sample(&mut t, axis, at(0), 40., 0));
        let s = sample(&mut t, axis, at(200), 40., 0);
        present(&t, &s, at(200));
        drop(s);
        put(&mut p, &mut t, 400, attrs(3., up));
        let s = sample(&mut t, axis, at(400), 40., 128);
        present(&t, &s, at(400));
        drop(s);
        put(&mut p, &mut t, 600, attrs(3., down));
        drop(sample(&mut t, axis, at(600), 45., 255));
        let s = sample(&mut t, axis, at(800), 50., 255);
        present(&t, &s, at(800));
        drop(s);
        let s = sample(&mut t, axis, at(1000), 55., 128);
        present(&t, &s, at(1000));
        drop(s);
        put(&mut p, &mut t, 1000, attrs(3., None));
        drop(sample(&mut t, axis, at(1000), 55., 255));
        let s = sample(&mut t, axis, at(1200), 60., 255);
        present(&t, &s, at(1200));
        assert!(!t.motion_active());
    }
}
