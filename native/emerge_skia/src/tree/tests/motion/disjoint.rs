use super::*;
mod box_handoff;
mod detours;
mod opacity_handoff;
mod priority;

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
    for (axis, reverse) in [(1, false), (2, false), (1, true), (2, true)] {
        let attrs = |length| {
            let mut fields = [
                length,
                px(3 - axis, 8.),
                color([255, 0, 0]),
                vec![40, 1],
                sidebar::policy(if axis == 1 { "width" } else { "height" }, 800., "linear"),
                scalar_spec(35, &[0., 1.], 1000., "linear", &[0]),
            ];
            if reverse {
                fields.reverse();
            }
            block(&fields)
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

// A fresh plain publication at each known pose is independent of both clocks.
pub(super) fn ordinary_pose(t: &mut Tree, at: Instant, plain: Bytes, wh: [f32; 2]) -> paint::Scene {
    let [w, h] = wh;
    let mut reference = Tree::default();
    reference.upload(&plain).unwrap();
    reference.refresh(w, h, 1.).unwrap();
    t.sample_motion(at);
    t.refresh(w, h, 1.).unwrap();
    for (id, r) in reference.frames() {
        assert_eq!(t.layers.frames[t.elements.ids[&id]], r, "frame {id}");
    }
    let s = t.seal().unwrap();
    let expected = reference.seal().unwrap();
    assert!(
        s.rasterize().unwrap() == expected.rasterize().unwrap(),
        "ordinary RGBA"
    );
    for (x, y) in (0..w as usize)
        .map(|x| (x as f32 + 0.5, 2.))
        .chain((0..h as usize).map(|y| (2., y as f32 + 0.5)))
    {
        let hit = |s: &paint::Scene| {
            s.hits
                .target_at(s.viewport, x, y)
                .map(|(_, id, u, v)| (id, u, v))
        };
        assert_eq!(hit(&s), hit(&expected), "installed local hit at {x},{y}");
    }
    s
}

#[test]
fn width_retargets_from_installed_size_without_restarting_translation_or_solid_ink() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let fields = |u: f64| [number(31, 16. * u), color([(240. * u) as u8, 16, 128])];
    let ink = keyframes(
        &[block(&fields(0.)), block(&fields(1.))],
        1600.,
        "linear",
        &[0],
    );
    let size = |n| {
        block(&[
            px(1, n),
            px(2, 8.),
            vec![40, 1],
            sidebar::policy("width", 800., "linear"),
            ink.clone(),
        ])
    };
    let plain = |n, ms| {
        scene(
            1,
            block(
                &[
                    &[px(1, n), px(2, 8.), vec![40, 1]][..],
                    &fields(ms as f64 / 1600.),
                ]
                .concat(),
            ),
        )
    };
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let unpaired = block(&[px(1, 20.), px(2, 8.), vec![40, 1], ink.clone()]);
    p.apply(&scene(1, unpaired), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let show = |t: &mut Tree, ms, n| ordinary_pose(t, at(ms), plain(n, ms), [80., 8.]);
    let first = show(&mut t, 0, 20.);
    present(&t, &first, start);
    p.apply(&set(2, 4, size(20.)), 1.)
        .unwrap()
        .install_at(&mut t, at(100));
    let paired = show(&mut t, 100, 20.);
    present(&t, &paired, at(100));
    drop(paired);
    p.apply(&set(2, 4, size(60.)), 1.)
        .unwrap()
        .install_at(&mut t, at(200));
    let s = show(&mut t, 200, 20.);
    present(&t, &s, at(200));
    drop(s);
    let pin = show(&mut t, 400, 30.);
    present(&t, &pin, at(400));
    let saved = pin.rasterize().unwrap();
    drop(show(&mut t, 600, 40.)); // This newer width never reached the display.
    p.apply(&set(2, 4, size(70.)), 1.)
        .unwrap()
        .install_at(&mut t, at(600));
    for (ms, n) in [(600, 30.), (800, 40.), (1400, 70.), (1600, 70.)] {
        let s = show(&mut t, ms, n);
        present(&t, &s, at(ms));
    }
    assert!(!t.motion_active());
    assert!(saved == pin.rasterize().unwrap());
}

#[test]
fn a_variable_material_keeps_its_phase_and_funds_its_intermediate_during_a_height_change() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for (tag, grouped) in [(12, false), (12, true), (17, false), (17, true)] {
        // background and inherited text ink
        let field = |u: f64| {
            let v = (u * 255.).round() as u8;
            let mut f = if u == 0. {
                vec![tag, 0, 0, 0, 0]
            } else {
                let mut f =
                    materials::gradient(&[[v, 0, 0, 255], [0, v, 0, 255], [0, 0, v, 255]], 90.);
                f[0] = tag;
                f
            };
            if tag == 12 {
                f.insert(1, 0);
            }
            f
        };
        let ink = keyframes(
            &[block(&[field(0.)]), block(&[field(1.)])],
            800.,
            "linear",
            &[0],
        );
        let attrs = |n, rows: Vec<Bytes>| {
            let u = (n - 20.) / 32.;
            let fields = if grouped {
                vec![
                    px(1, 50. + 16. * u),
                    px(2, n),
                    number(31, 8. * u),
                    number(32, 2. * u),
                    number(33, 16. * u),
                    number(34, 1. - 0.25 * u),
                    number(35, 1. - 0.5 * u),
                    vec![40, 1],
                ]
            } else {
                vec![px(1, 90.), px(2, n), vec![40, 1]]
            };
            block(&[fields, rows].concat())
        };
        let moving = |n| {
            attrs(
                n,
                vec![
                    ink.clone(),
                    if grouped {
                        sidebar::policies(
                            &[
                                "width", "height", "move_x", "move_y", "rotate", "scale", "alpha",
                            ]
                            .map(|f| (f, 800., "linear")),
                        )
                    } else {
                        sidebar::policy("height", 800., "linear")
                    },
                ],
            )
        };
        let doc = |b| {
            upload(&[
                node(1, 3, block(&[px(1, 90.), px(2, 60.)]), &[2, 4]),
                node(2, 4, b, &[3]),
                node(3, 5, text("Ink"), &[]),
                node(
                    4,
                    4,
                    block(&[px(1, 90.), px(2, 4.), color([0, 0, 255])]),
                    &[],
                ),
            ])
        };
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&doc(moving(20.)), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let show = |t: &mut Tree, ms, n| {
            ordinary_pose(
                t,
                at(ms),
                doc(attrs(n, vec![field((ms as f64 / 800.).min(1.))])),
                [90., 60.],
            )
        };
        let a = t.elements.attrs.authored(t.elements.ids[&2]);
        assert!(a.material_bytes() >= field(1.).len() - 1 - usize::from(tag == 12));
        let pin = show(&mut t, 0, 20.);
        present(&t, &pin, start);
        let previous = pin.rasterize().unwrap();
        p.apply(&set(2, 4, moving(52.)), 1.)
            .unwrap()
            .install_at(&mut t, at(200));
        for (ms, n) in [(200, 20.), (400, 28.), (800, 44.), (1000, 52.)] {
            let s = show(&mut t, ms, n);
            present(&t, &s, at(ms));
        }
        assert!(!t.motion_active());
        assert!(previous == pin.rasterize().unwrap());
    }
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[test]
fn a_paired_tick_uses_no_heap_or_visits_in_an_independent_branch() {
    for (grouped, indexed) in [(false, false), (true, false), (false, true), (true, true)] {
        heap_test(|c| {
            let at = Instant::now();
            let paint = if indexed {
                let rows = (0..=1000)
                    .map(|i| {
                        let ink = if i % 2 == 0 {
                            color([0, 0, 255])
                        } else {
                            vec![12, 0, 2, 0, 3, b'r', b'e', b'd']
                        };
                        block(&[number(31, f64::from(i) * 16. / 1000.), ink])
                    })
                    .collect::<Vec<_>>();
                keyframes(&rows, 1000., "linear", &[0])
            } else {
                scalar_spec(31, &[0., 16.], 1000., "linear", &[0])
            };
            let attrs = |size| {
                if grouped {
                    return block(&[
                        px(1, size),
                        px(2, 8.),
                        number(35, 0.5),
                        state(46, &[color([0, 255, 0])]),
                        paint.clone(),
                        sidebar::policies(&[("width", 800., "linear"), ("alpha", 400., "linear")]),
                    ]);
                }
                owner(1, size, Some(paint.clone()), true, false)
            };
            let ids = (10..522).collect::<Vec<_>>();
            let wire = upload(
                &[
                    vec![
                        node(1, 1, block(&[px(1, 80.), px(2, 8.)]), &[2, 3]),
                        node(2, 3, block(&[px(1, 8.), px(2, 8.)]), &ids),
                        node(3, 4, attrs(20.), &[]),
                    ],
                    ids.iter()
                        .map(|&id| node(id, 4, block(&[px(1, 1.), px(2, 1.)]), &[]))
                        .collect(),
                ]
                .concat(),
            );
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
            t.refresh(80., 8., 1.).unwrap();
            let s = t.seal().unwrap();
            present(&t, &s, at);
            drop(s);
            p.apply(&set(3, 4, attrs(60.)), 1.)
                .unwrap()
                .install_at(&mut t, at);
            t.refresh(80., 8., 1.).unwrap();
            let s = t.seal().unwrap();
            present(&t, &s, at);
            drop(s);
            if grouped {
                let k = t.elements.ids[&3];
                let inbox = interaction::styles::Inbox::default();
                let mut sel = interaction::styles::Selection::default();
                sel.over.push(Attachment(k, t.elements.slots[k].attachment));
                inbox.post(&sel);
                assert!(inbox.collect(&mut t, false));
                t.refresh(80., 8., 1.).unwrap();
            }
            for ms in [100, 200, 300, 400] {
                let calls = c.count(|| {
                    t.sample_motion(at + Duration::from_millis(ms));
                    t.layout(80., 8., 1.).unwrap();
                });
                assert_eq!(calls, [0; 3]);
                assert!(t.layers.trace.iter().all(|(_, id, _)| *id < 10));
            }
            let k = t.elements.ids[&3];
            assert_eq!(t.layers.frames[k].width, 40.);
            assert_eq!(t.elements.attrs[k].offset[0], 6.4);
            if indexed {
                assert_eq!(
                    t.elements.attrs[k].background,
                    Some(if grouped { 0x00ff00ff } else { 0x0000ffff })
                );
            }
        });
    }
}

#[test]
fn a_larger_intermediate_material_with_the_same_first_row_rejects_before_retargeting() {
    for grouped in [false, true] {
        let attrs = |size, stops| {
            let black = color([0, 0, 0]);
            let mut grad = materials::gradient(&vec![[255, 0, 0, 255]; stops], 90.);
            grad[0] = 12;
            grad.insert(1, 0);
            let run = keyframes(&[block(&[black]), block(&[grad])], 1000., "linear", &[0]);
            block(&[
                px(1, size),
                px(2, 8.),
                vec![40, 1],
                if grouped {
                    sidebar::policies(&[("width", 800., "linear"), ("height", 400., "linear")])
                } else {
                    sidebar::policy("width", 800., "linear")
                },
                run,
            ])
        };
        let full = scene(1, attrs(20., 2));
        let generous = storage::Storage::default();
        let cap = {
            let mut p = Publisher::with_storage(0, generous.clone());
            let _cold = p.apply(&full, 1.).unwrap();
            generous.workspace.bytes().0
        };
        let quota = storage::Storage::with_limits(1 << 20, 2 * cap, 1 << 20);
        let mut p = Publisher::with_storage(0, quota);
        let mut t = Tree::for_session(0);
        let at = Instant::now();
        p.apply(&full, 1.).unwrap().install_at(&mut t, at);
        t.refresh(80., 8., 1.).unwrap();
        let pin = t.seal().unwrap();
        present(&t, &pin, at);
        let pixels = pin.rasterize().unwrap();
        assert_eq!(
            p.apply(&set(2, 4, attrs(60., 128)), 1.).err().as_deref(),
            Some(storage::LIMIT)
        );
        assert!(t.encode() == full);
        assert_eq!(pin.hits.target_at(pin.viewport, 21., 2.).unwrap().1, 3);
        p.apply(&set(2, 4, attrs(60., 2)), 1.)
            .unwrap()
            .install_at(&mut t, at);
        t.refresh(80., 8., 1.).unwrap();
        let first = t.seal().unwrap();
        present(&t, &first, at);
        t.sample_motion(at + Duration::from_millis(400));
        t.refresh(80., 8., 1.).unwrap();
        assert_eq!(t.layers.frames[t.elements.ids[&2]].width, 40.);
        assert!(pin.rasterize().unwrap() == pixels);
    }
}

#[test]
fn group_interruption_restarts_only_the_edited_field_from_its_installed_sample() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let spec = scalar_spec(31, &[0., 16.], 800., "linear", &[0]);
    let shape = |w, h, alpha, extra: Vec<Bytes>| {
        block(
            &[
                vec![
                    px(1, w),
                    px(2, h),
                    number(35, alpha),
                    color([255, 0, 0]),
                    vec![40, 1],
                ],
                extra,
            ]
            .concat(),
        )
    };
    let moving = |w, h, alpha| {
        shape(
            w,
            h,
            alpha,
            vec![
                sidebar::policies(&[
                    ("width", 800., "linear"),
                    ("height", 1600., "linear"),
                    ("alpha", 400., "linear"),
                ]),
                spec.clone(),
            ],
        )
    };
    let doc = |b| {
        upload(&[
            node(1, 1, block(&[px(1, 96.), px(2, 32.)]), &[2]),
            node(2, 4, b, &[]),
        ])
    };
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&doc(moving(20., 8., 1.)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let show = |t: &mut Tree, ms, w, h, alpha| {
        ordinary_pose(
            t,
            at(ms),
            doc(shape(
                w,
                h,
                alpha,
                vec![number(31, 16. * ms.min(800) as f64 / 800.)],
            )),
            [96., 32.],
        )
    };
    let s = show(&mut t, 0, 20., 8., 1.);
    present(&t, &s, start);
    drop(s);
    p.apply(&set(2, 4, moving(60., 24., 0.5)), 1.)
        .unwrap()
        .install_at(&mut t, at(200));
    let s = show(&mut t, 200, 20., 8., 1.);
    present(&t, &s, at(200));
    drop(s);
    let pin = show(&mut t, 400, 30., 10., 0.75);
    present(&t, &pin, at(400));
    let pixels = pin.rasterize().unwrap();
    drop(show(&mut t, 600, 40., 12., 0.5)); // newer but never installed
    p.apply(&set(2, 4, moving(70., 24., 0.5)), 1.)
        .unwrap()
        .install_at(&mut t, at(600));
    for (ms, w, h) in [
        (600, 30., 12.),
        (800, 40., 14.),
        (1400, 70., 20.),
        (1800, 70., 24.),
    ] {
        let s = show(&mut t, ms, w, h, 0.5);
        present(&t, &s, at(ms));
        assert_eq!(t.motion_active(), ms < 1800);
    }
    assert!(pin.rasterize().unwrap() == pixels);
    let overlap = shape(
        20.,
        8.,
        1.,
        vec![
            number(31, 8.),
            sidebar::policies(&[("move_x", 800., "linear"), ("height", 400., "linear")]),
            spec,
        ],
    );
    assert!(
        p.apply(&set(2, 4, overlap), 1.)
            .err()
            .unwrap()
            .contains("unsupported composition")
    );
}

#[test]
fn withdrawing_a_group_member_or_the_paint_table_leaves_the_other_clocks_alone() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let shape = |w, h, extra: Vec<Bytes>| {
        block(
            &[
                vec![px(1, w), px(2, h), color([255, 0, 0]), vec![40, 1]],
                extra,
            ]
            .concat(),
        )
    };
    let spec = scalar_spec(31, &[0., 16.], 1600., "linear", &[0]);
    let moving = |w, h, group, paint: bool| {
        shape(
            w,
            h,
            [
                Some(if group {
                    sidebar::policies(&[("width", 800., "linear"), ("height", 800., "linear")])
                } else {
                    sidebar::policy("height", 800., "linear")
                }),
                paint.then(|| spec.clone()),
            ]
            .into_iter()
            .flatten()
            .collect(),
        )
    };
    let doc = |b| {
        upload(&[
            node(1, 1, block(&[px(1, 96.), px(2, 32.)]), &[2]),
            node(2, 4, b, &[]),
        ])
    };
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&doc(moving(20., 8., true, true)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    for (ms, change, w, h, x) in [
        (0, None, 20., 8., 0.),
        (200, Some((true, true)), 20., 8., 2.),
        (400, None, 30., 12., 4.),
        (500, Some((false, true)), 60., 14., 5.),
        (600, Some((false, false)), 60., 16., 0.),
        (1000, None, 60., 24., 0.),
    ] {
        if let Some((group, paint)) = change {
            p.apply(&set(2, 4, moving(60., 24., group, paint)), 1.)
                .unwrap()
                .install_at(&mut t, at(ms));
        }
        let s = ordinary_pose(
            &mut t,
            at(ms),
            doc(shape(w, h, vec![number(31, x)])),
            [96., 32.],
        );
        present(&t, &s, at(ms));
    }
    assert!(!t.motion_active());
}

#[test]
fn a_stationary_pointer_selects_ink_only_from_installed_paired_poses() {
    use interaction::styles::{Inbox, Selection};
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let ink = |u: u64| vec![17, 0, (200 * u / 1000) as u8, 0, 255];
    let paint = keyframes(
        &[
            block(&[number(31, 0.), ink(0)]),
            block(&[number(31, 40.), ink(1000)]),
        ],
        1000.,
        "linear",
        &[0],
    );
    let doc = |card| {
        upload(&[
            node(1, 1, block(&[px(1, 96.), px(2, 16.)]), &[2]),
            node(2, 4, card, &[3]),
            node(3, 5, text("X"), &[]),
        ])
    };
    let attrs = |w, over, extras: Vec<Bytes>| {
        block(
            &[
                vec![
                    px(1, w),
                    px(2, 16.),
                    number(16, 6.),
                    vec![40, 1],
                    color(if over { [0, 255, 0] } else { [255, 0, 0] }),
                ],
                extras,
            ]
            .concat(),
        )
    };
    for grouped in [false, true] {
        let moving = |w| {
            attrs(
                w,
                false,
                vec![
                    paint.clone(),
                    state(46, &[color([0, 255, 0]), number(35, 0.5)]),
                    if grouped {
                        sidebar::policies(&[("width", 800., "linear"), ("height", 400., "linear")])
                    } else {
                        sidebar::policy("width", 800., "linear")
                    },
                ],
            )
        };
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        let inbox = Inbox::default();
        let show = |t: &mut Tree, ms, w, over| {
            ordinary_pose(
                t,
                at(ms),
                doc(attrs(
                    w,
                    over,
                    vec![
                        number(31, 40. * ms as f64 / 1000.),
                        ink(ms),
                        number(35, if over { 0.5 } else { 1. }),
                    ],
                )),
                [96., 16.],
            )
        };
        let pick = |s: &paint::Scene| Selection {
            over: s
                .hits
                .match_at(s.viewport, 22., 2., u32::MAX)
                .zip(s.navigation.as_ref())
                .into_iter()
                .flat_map(|(hit, n)| n.styled_chain(hit.key))
                .collect(),
            ..Default::default()
        };
        p.apply(&doc(moving(8.)), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let first = show(&mut t, 0, 8., false);
        present(&t, &first, start);
        assert!(pick(&first).over.is_empty());
        drop(first);
        p.apply(&set(2, 4, moving(24.)), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let pin = show(&mut t, 0, 8., false);
        present(&t, &pin, start);
        let saved = pin.rasterize().unwrap();
        let discard = show(&mut t, 300, 14., false);
        assert!(!pick(&discard).over.is_empty());
        drop(discard);
        // The installed scene still uses the old hit program. Sampling a
        // geometry covering x=22 did not produce an input selection.
        assert!(!inbox.post(&pick(&pin)));
        assert!(!inbox.collect(&mut t, false));
        let shown = show(&mut t, 400, 16., false);
        present(&t, &shown, at(400));
        assert!(inbox.post(&pick(&shown)));
        assert!(inbox.collect(&mut t, false));
        drop(shown);
        // Selecting green must not reset either size or the unrelated text ink.
        let hover = show(&mut t, 400, 16., true);
        present(&t, &hover, at(400));
        drop(hover);
        p.apply(&set(2, 4, moving(32.)), 1.)
            .unwrap()
            .install_at(&mut t, at(400));
        let bound = show(&mut t, 400, 16., true);
        present(&t, &bound, at(400));
        drop(bound);
        let leave = show(&mut t, 600, 20., true);
        present(&t, &leave, at(600));
        assert!(inbox.post(&pick(&leave)));
        assert!(inbox.collect(&mut t, false));
        drop(leave);
        let plain = show(&mut t, 600, 20., false);
        present(&t, &plain, at(600));
        drop(plain);
        drop(show(&mut t, 1000, 28., false));
        assert!(saved == pin.rasterize().unwrap());
    }
}

#[test]
fn a_paired_retarget_funds_all_interaction_variants_before_acceptance() {
    let attrs = |size, all| {
        let fields = vec![
            px(1, size),
            px(2, 8.),
            vec![40, 1],
            color([255, 0, 0]),
            scalar_spec(31, &[0., 8.], 800., "linear", &[0]),
            sidebar::policy("width", 800., "linear"),
            state(46, &[color([0, 255, 0])]),
        ];
        block(
            &[
                fields,
                if all {
                    vec![
                        state(59, &[color([0, 0, 255])]),
                        state(60, &[color([255, 255, 255])]),
                    ]
                } else {
                    vec![]
                },
            ]
            .concat(),
        )
    };
    let full = upload(&[node(1, 4, attrs(20., false), &[])]);
    let fit = set(1, 4, attrs(40., false));
    let at = Instant::now();
    let generous = storage::Storage::default();
    let cap = {
        let mut p = Publisher::with_storage(0, generous.clone());
        let _cold = p.apply(&full, 1.).unwrap();
        generous.document.bytes().1
    };
    let mut p =
        Publisher::with_storage(0, storage::Storage::with_limits(2 * cap, 1 << 20, 1 << 20));
    let mut t = Tree::for_session(0);
    p.apply(&full, 1.).unwrap().install_at(&mut t, at);
    t.refresh(64., 8., 1.).unwrap();
    let pin = t.seal().unwrap();
    present(&t, &pin, at);
    let saved = pin.rasterize().unwrap();
    assert_eq!(
        p.apply(&set(1, 4, attrs(60., true)), 1.).err().as_deref(),
        Some(storage::LIMIT)
    );
    assert!(t.encode() == full);
    assert_eq!(pin.hits.target_at(pin.viewport, 2., 2.).unwrap().1, 1);
    p.apply(&fit, 1.).unwrap().install_at(&mut t, at);
    t.refresh(64., 8., 1.).unwrap();
    let first = t.seal().unwrap();
    present(&t, &first, at);
    t.sample_motion(at + Duration::from_millis(400));
    t.refresh(64., 8., 1.).unwrap();
    assert_eq!(
        t.elements.attrs[t.elements.ids[&1]].sizing.width,
        Length::Px(30.)
    );
    assert!(saved == pin.rasterize().unwrap());
}

fn pixel_entrance(axis: u8) -> Bytes {
    let mut enter = keyframes(
        &[block(&[px(axis, 12.)]), block(&[px(axis, 32.)])],
        400.,
        "linear",
        &[0],
    );
    enter[0] = 66;
    enter
}

#[test]
fn a_pixel_entrance_releases_both_successor_clocks_only_on_installation() {
    for (axis, name, viewport) in [(1, "width", [80., 8.]), (2, "height", [8., 80.])] {
        let epoch = Instant::now();
        let at = |ms| epoch + Duration::from_millis(ms);
        let enter = pixel_entrance(axis);
        let paint = scalar_spec(30 + axis, &[8., 24.], 800., "linear", &[0]);
        let attrs = |w, x, rows: Vec<Bytes>| {
            block(
                &[
                    vec![
                        px(axis, w),
                        px(3 - axis, 8.),
                        number(30 + axis, x),
                        color([255, 0, 0]),
                        vec![40, 1],
                    ],
                    rows,
                ]
                .concat(),
            )
        };
        let pair = |w, keep: bool| {
            attrs(
                w,
                2.,
                [
                    Some(paint.clone()),
                    Some(sidebar::policy(name, 400., "linear")),
                    keep.then(|| enter.clone()),
                ]
                .into_iter()
                .flatten()
                .collect(),
            )
        };
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&scene(axis, pair(40., true)), 1.)
            .unwrap()
            .install_at(&mut t, epoch);
        let show = |t: &mut Tree, ms, w, x| {
            ordinary_pose(t, at(ms), scene(axis, attrs(w, x, vec![])), viewport)
        };
        drop(show(&mut t, 0, 12., 2.)); // first entrance never installed
        let pin = show(&mut t, 100, 12., 2.);
        present(&t, &pin, at(100));
        let saved = pin.rasterize().unwrap();
        p.apply(&set(2, 4, pair(64., true)), 1.)
            .unwrap()
            .install_at(&mut t, at(300));
        drop(show(&mut t, 300, 22., 2.));
        drop(show(&mut t, 500, 32., 8.));
        let stale = t.motion_endpoints();
        p.apply(&set(2, 4, pair(72., false)), 1.)
            .unwrap()
            .install_at(&mut t, at(600));
        stale.observe(at(650));
        assert!(t.motion_active());
        let release = show(&mut t, 900, 32., 8.);
        present(&t, &release, at(900));
        assert!(t.motion_active());
        drop(release);
        for (ms, w, x) in [(1100, 52., 12.), (1300, 72., 16.), (1700, 72., 24.)] {
            let s = show(&mut t, ms, w, x);
            present(&t, &s, at(ms));
            assert_eq!(t.motion_active(), ms < 1700);
        }
        assert!(saved == pin.rasterize().unwrap());
    }
}

#[test]
fn unfunded_dimension_successor_does_not_replace_a_captured_handoff() {
    for (axis, name, viewport) in [(1, "width", [80., 8.]), (2, "height", [8., 80.])] {
        let enter = pixel_entrance(axis);
        let attrs = |change| {
            block(
                &[
                    vec![
                        px(axis, 40.),
                        px(3 - axis, 8.),
                        color([255, 0, 0]),
                        vec![40, 1],
                        enter.clone(),
                        scalar_spec(30 + axis, &[0., 16.], 800., "linear", &[0]),
                    ],
                    if change {
                        vec![sidebar::policy(name, 800., "linear")]
                    } else {
                        vec![]
                    },
                ]
                .concat(),
            )
        };
        let full = scene(axis, attrs(false));
        let generous = storage::Storage::default();
        let cap = {
            let mut p = Publisher::with_storage(0, generous.clone());
            let _cold = p.apply(&full, 1.).unwrap();
            generous.workspace.bytes().0
        };
        let mut p =
            Publisher::with_storage(0, storage::Storage::with_limits(1 << 20, 2 * cap, 1 << 20));
        let mut t = Tree::for_session(0);
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        p.apply(&full, 1.).unwrap().install_at(&mut t, start);
        let plain = |w, x| {
            scene(
                axis,
                block(&[
                    px(axis, w),
                    px(3 - axis, 8.),
                    number(30 + axis, x),
                    color([255, 0, 0]),
                    vec![40, 1],
                ]),
            )
        };
        let pin = ordinary_pose(&mut t, start, plain(12., 0.), viewport);
        present(&t, &pin, start);
        let saved = pin.rasterize().unwrap();
        assert_eq!(
            p.apply(&set(2, 4, attrs(true)), 1.).err().as_deref(),
            Some(storage::LIMIT)
        );
        assert!(t.encode() == full);
        let release = ordinary_pose(&mut t, at(400), plain(40., 0.), viewport);
        present(&t, &release, at(400));
        assert!(t.motion_active());
        drop(release);
        drop(ordinary_pose(&mut t, at(800), plain(40., 8.), viewport));
        assert!(saved == pin.rasterize().unwrap());
    }
}

#[test]
fn withdrawing_either_unshown_successor_on_a_text_card_invalidates_the_old_release() {
    for (axis, name, viewport) in [(1, "width", [100., 16.]), (2, "height", [16., 100.])] {
        let enter = pixel_entrance(axis);
        let regular = scalar_spec(30 + axis, &[8., 24.], 800., "linear", &[0]);
        let change = sidebar::policy(name, 400., "linear");
        let card = |w, x, rows: Vec<Bytes>| {
            block(
                &[
                    vec![
                        px(axis, w),
                        px(3 - axis, 16.),
                        number(16, 8.),
                        number(30 + axis, x),
                        color([255, 0, 0]),
                        vec![40, 1],
                    ],
                    rows,
                ]
                .concat(),
            )
        };
        let attrs = |w, ink: bool, size: bool| {
            card(
                w,
                2.,
                [
                    Some(enter.clone()),
                    ink.then(|| regular.clone()),
                    size.then(|| change.clone()),
                ]
                .into_iter()
                .flatten()
                .collect(),
            )
        };
        let doc = |b| {
            upload(&[
                node(
                    1,
                    if axis == 1 { 1 } else { 3 },
                    block(&[px(axis, 100.), px(3 - axis, 16.)]),
                    &[2],
                ),
                node(2, 4, b, &[3]),
                node(3, 5, text("X"), &[]),
            ])
        };
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let show =
            |t: &mut Tree, ms, w, x| ordinary_pose(t, at(ms), doc(card(w, x, vec![])), viewport);
        for (ink, attach_after_mount) in [(false, false), (true, false), (false, true)] {
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(&doc(attrs(40., true, !attach_after_mount)), 1.)
                .unwrap()
                .install_at(&mut t, start);
            let first = show(&mut t, 0, 12., 2.);
            present(&t, &first, start);
            drop(first);
            if attach_after_mount {
                p.apply(&set(2, 4, attrs(40., true, true)), 1.)
                    .unwrap()
                    .install_at(&mut t, at(100));
                drop(show(&mut t, 100, 17., 2.));
            }
            p.apply(&set(2, 4, attrs(64., true, true)), 1.)
                .unwrap()
                .install_at(&mut t, at(200));
            drop(show(&mut t, 200, 22., 2.));
            let pin = show(&mut t, 400, 32., 8.);
            let saved = pin.rasterize().unwrap();
            let stale = t.motion_endpoints();
            p.apply(&set(2, 4, attrs(64., ink, !ink)), 1.)
                .unwrap()
                .install_at(&mut t, at(500));
            stale.observe(at(600));
            assert!(t.motion_active());
            let s = show(
                &mut t,
                800,
                if ink { 64. } else { 32. },
                if ink { 8. } else { 2. },
            );
            present(&t, &s, at(800));
            drop(s);
            assert!(t.motion_active());
            drop(show(
                &mut t,
                1000,
                if ink { 64. } else { 48. },
                if ink { 12. } else { 2. },
            ));
            assert!(pin.rasterize().unwrap() == saved);
        }
    }
}

#[test]
fn a_height_change_with_no_new_goal_releases_to_authored_height_then_uses_its_installed_source() {
    let epoch = Instant::now();
    let at = |ms| epoch + Duration::from_millis(ms);
    let attrs = |height, policies: &[Bytes]| {
        block(
            &[
                &[px(1, 8.), px(2, height), color([255, 0, 0]), vec![40, 1]][..],
                policies,
            ]
            .concat(),
        )
    };
    let change = sidebar::policy("height", 400., "linear");
    let full = scene(2, attrs(44., &[pixel_entrance(2), change.clone()]));
    let show = |t: &mut Tree, ms, h| ordinary_pose(t, at(ms), scene(2, attrs(h, &[])), [8., 80.]);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&full, 1.).unwrap().install_at(&mut t, epoch);
    let first = show(&mut t, 0, 12.);
    present(&t, &first, epoch);
    drop(first);
    let release = show(&mut t, 400, 44.);
    present(&t, &release, at(400));
    drop(release);
    assert!(!t.motion_active());
    p.apply(&set(2, 4, attrs(72., &[change])), 1.)
        .unwrap()
        .install_at(&mut t, at(500));
    drop(show(&mut t, 500, 44.));
    let shown = show(&mut t, 900, 44.);
    present(&t, &shown, at(900));
    drop(shown);
    drop(show(&mut t, 1100, 58.));
    let last = show(&mut t, 1300, 72.);
    present(&t, &last, at(1300));
    assert!(!t.motion_active());
}

#[test]
fn a_pending_regular_successor_can_be_withdrawn_or_sampled_after_a_thousand_missed_cycles() {
    for (axis, viewport) in [(1, [80., 8.]), (2, [8., 80.])] {
        let many = [2, 0, 0, 1, 244];
        for repeat in [&[0][..], &many, &[1]] {
            let trace = |skip: Option<u64>| {
                let mut p = Publisher::new(0);
                let mut t = Tree::for_session(0);
                let start = Instant::now();
                let ms = |n| start + Duration::from_millis(n);
                let plain = |size| owner(axis, size, None, false, false);
                let draw = |t: &mut Tree, time, w| {
                    ordinary_pose(t, ms(time), scene(axis, plain(w)), viewport)
                };
                p.apply(
                    &scene(
                        axis,
                        owner(axis, 60., Some(pixel_entrance(axis)), false, false),
                    ),
                    1.,
                )
                .unwrap()
                .install_at(&mut t, start);
                let pin = draw(&mut t, 0, 12.);
                let old = pin.rasterize().unwrap();
                let origin = t.motion_endpoints().single_point();
                present(&t, &pin, start);
                let keys = [32., 64., 24.].map(|w| block(&[px(axis, w)]));
                let spec = keyframes(&keys, 1000., "linear", repeat);
                p.apply(&set(2, 4, owner(axis, 60., Some(spec), false, false)), 1.)
                    .unwrap()
                    .install_at(&mut t, ms(200));
                let k = t.elements.ids[&2];
                let successor = std::sync::Arc::downgrade(
                    &t.elements
                        .attrs
                        .version
                        .as_ref()
                        .unwrap()
                        .get(k)
                        .unwrap()
                        .block,
                );
                drop(draw(&mut t, 200, 22.));
                drop(draw(&mut t, 400, 32.));
                let release = t.motion_endpoints();
                let boundary = release.single_point();
                assert!(origin.upgrade().is_some());
                let work = if let Some(cycles) = skip {
                    release.observe(ms(400));
                    drop(release);
                    assert!(t.motion_active());
                    let elapsed = cycles * 1000 + 750;
                    let done = match repeat {
                        [0] => cycles >= 1,
                        [1] => false,
                        _ => cycles >= 500,
                    };
                    let s = draw(&mut t, 400 + elapsed, if done { 24. } else { 44. });
                    let work = t.layers.trace.len();
                    present(&t, &s, ms(400 + elapsed));
                    assert_eq!(t.motion_active(), !done);
                    work
                } else {
                    p.apply(&set(2, 4, plain(60.)), 1.)
                        .unwrap()
                        .install_at(&mut t, ms(500));
                    release.observe(ms(510));
                    drop(release);
                    let s = draw(&mut t, 600, 60.);
                    // Reclaim retired declaration pages before checking motion ownership.
                    p.collected();
                    assert!(successor.upgrade().is_none());
                    present(&t, &s, ms(600));
                    assert!(!t.motion_active());
                    drop(draw(&mut t, 1_001_150, 60.));
                    0
                };
                assert!(origin.upgrade().is_none() && boundary.upgrade().is_none());
                assert!(pin.rasterize().unwrap() == old);
                work
            };
            trace(None);
            let direct = trace(Some(0));
            assert!(direct > 0);
            assert!(trace(Some(499)) <= direct);
            assert!(trace(Some(1000)) <= direct);
        }
    }
}
