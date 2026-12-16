use super::*;
mod fill_enter;
mod handoff;
mod insets;
mod mixed_share;
mod replacements;

pub(in crate::tree::tests) fn policy(field: &str, ms: f64, curve: &str) -> Bytes {
    policies(&[(field, ms, curve)])
}
pub(super) fn policies(fields: &[(&str, f64, &str)]) -> Bytes {
    let body: Bytes = (fields.len() as u16)
        .to_be_bytes()
        .into_iter()
        .chain(fields.iter().flat_map(|(field, ms, curve)| {
            (field.len() as u16)
                .to_be_bytes()
                .into_iter()
                .chain(field.bytes())
                .chain(ms.to_be_bytes())
                .chain((curve.len() as u16).to_be_bytes())
                .chain(curve.bytes())
        }))
        .collect();
    [84].into_iter()
        .chain((body.len() as u32).to_be_bytes())
        .chain(body)
        .collect()
}
fn attrs(x: f64, ms: f64) -> Bytes {
    block(&[
        px(1, x),
        px(2, 20.),
        color([255, 0, 0]),
        vec![40, 1],
        policy("width", ms, "linear"),
    ])
}
fn row(a: Bytes) -> Bytes {
    upload(&[
        node(1, 1, block(&[px(1, 600.), px(2, 20.)]), &[2, 3]),
        node(2, 4, a, &[]),
        node(
            3,
            4,
            block(&[vec![1, 0], px(2, 20.), color([0, 0, 255]), vec![40, 1]]),
            &[],
        ),
    ])
}
fn frame(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(600., 20., 1.).unwrap();
    t.seal().unwrap()
}
fn verify(s: &paint::Scene, w: usize) {
    let pixels = s.rasterize().unwrap();
    for x in 0..600 {
        let owner = x < w;
        assert_eq!(
            &pixels[4 * x..4 * x + 4],
            if owner {
                &[255, 0, 0, 255]
            } else {
                &[0, 0, 255, 255]
            }
        );
        let (_, id, local, _) = s.hits.target_at(s.viewport, x as f32 + 0.5, 2.).unwrap();
        assert_eq!(
            (id, local),
            if owner {
                (2, x as f64 + 0.5)
            } else {
                (3, (x - w) as f64 + 0.5)
            }
        );
    }
}
#[test]
fn pixel_change_interrupts_from_displayed_width_not_a_dropped_candidate() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let update = |p: &mut Publisher, t: &mut Tree, wire: Bytes, ms| {
        p.apply(&wire, 1.).unwrap().install_at(t, at(ms))
    };
    update(&mut p, &mut t, row(attrs(40., 1000.)), 0);
    let first = frame(&mut t, at(0));
    verify(&first, 40);
    first.size_frame.observe(at(0));
    assert!(!t.motion_active());
    update(&mut p, &mut t, set(2, 4, attrs(300., 1000.)), 1);
    // No output progress: don't consume the interval against the hidden clock.
    drop(frame(&mut t, at(1)));
    let begin = frame(&mut t, at(300));
    verify(&begin, 40);
    begin.size_frame.observe(at(300));
    drop(begin);
    let half = frame(&mut t, at(800));
    half.size_frame.observe(at(800));
    verify(&half, 170);
    let lost = frame(&mut t, at(1100));
    verify(&lost, 248);
    update(&mut p, &mut t, set(2, 4, attrs(450., 1000.)), 1100);
    verify(&frame(&mut t, at(1100)), 170);
    update(&mut p, &mut t, set(2, 4, attrs(300., 1000.)), 1100);
    let second = frame(&mut t, at(1100));
    second.size_frame.observe(at(1100));
    drop(second);
    update(&mut p, &mut t, set(2, 4, attrs(300., 2000.)), 1100);
    verify(&frame(&mut t, at(1600)), 235);
    let terminal = frame(&mut t, at(2100));
    verify(&terminal, 300);
    assert!(t.motion_active());
    terminal.size_frame.observe(at(2100));
    assert!(!t.motion_active());
    verify(&half, 170);
    verify(&first, 40);
}
#[test]
fn unsupported_change_or_unqualified_source_never_replaces_the_accepted_width() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let wire = row(attrs(40., 100.));
    p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
    let s = frame(&mut t, start);
    s.size_frame.observe(start);
    let mut d = Tree::default();
    d.upload(&wire).unwrap();
    let saved = d.encode();
    let width = policy("width", 100., "linear");
    for bad in [
        block(&[
            [vec![1, 4, 0, 2], 80f64.to_be_bytes().to_vec()].concat(),
            width.clone(),
        ]),
        block(&[px(1, 1.), policy("height", 100., "linear")]),
        block(&[px(1, 1.), policy("width", f64::NAN, "linear")]),
        block(&[px(1, 1.), policy("width", 1., "invalid")]),
        block(&[px(1, 1.), width.clone(), width.clone()]),
        block(&[px(1, 1e30), width.clone()]),
        block(&[px(1, 4.), vec![7, 1], width.clone()]),
        block(&[
            px(1, 1.),
            width.clone(),
            // An independent paint translation is legal; a layout turn is not.
            scalar_spec(79, &[0., 2.], 100., "linear", &[0]),
        ]),
    ] {
        for w in [
            set(2, 4, bad.clone()),
            patch(2, 2, &[node(2, 4, bad.clone(), &[])]),
            upload(&[node(1, 4, bad, &[])]),
        ] {
            assert!(p.apply(&w, 1.).is_err());
            assert!(d.patch(&w).is_err());
            assert_eq!(d.encode(), saved);
        }
    }
    verify(&s, 40);
    let plain = set(
        2,
        4,
        block(&[px(1, 80.), px(2, 20.), color([255, 0, 0]), vec![40, 1]]),
    );
    p.apply(&plain, 1.).unwrap().install_at(&mut t, start);
    d.patch(&plain).unwrap();
    assert!(!t.motion_active());
    verify(&frame(&mut t, start), 80);
    let bad = set(2, 4, attrs(90., 100.));
    assert!(d.patch(&bad).is_err());
    assert!(p.apply(&bad, 1.).is_err());
    let bounded = [
        vec![1, 4, 2],
        80f64.to_be_bytes().to_vec(),
        vec![2],
        90f64.to_be_bytes().to_vec(),
    ]
    .concat();
    let plain = set(2, 4, block(&[bounded, px(2, 20.)]));
    p.apply(&plain, 1.).unwrap();
    d.patch(&plain).unwrap();
    let equal = set(2, 4, attrs(80., 100.));
    assert!(d.patch(&equal).is_err());
    assert!(p.apply(&equal, 1.).is_err());
}

#[test]
fn five_width_scenes_are_independent_and_a_remount_cannot_consume_an_old_receipt() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&row(attrs(20., 100.)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    frame(&mut t, start).size_frame.observe(start);
    p.apply(&set(2, 4, attrs(120., 100.)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let pins = [0, 20, 40, 60, 80].map(|ms| {
        let s = frame(&mut t, at(ms));
        s.size_frame.observe(at(ms));
        s
    });
    t.sample_motion(at(100));
    t.layout(600., 20., 1.).unwrap();
    assert!(!t.collect_if_available() || t.seal().is_none());
    let [a, b, c, d, old] = pins;
    for (s, w) in [(&a, 20), (&b, 40), (&c, 60), (&d, 80), (&old, 100)] {
        verify(s, w);
    }
    drop((a, b, c, d));
    let end = frame(&mut t, at(100));
    verify(&end, 120);
    p.apply(&order(1, 1, &[3]), 1.)
        .unwrap()
        .install_at(&mut t, at(100));
    let discarded = end;
    p.apply(&super::super::at(row(attrs(75., 100.)), 1), 1.)
        .unwrap()
        .install_at(&mut t, at(101));
    discarded.size_frame.observe(at(102));
    assert!(t.motion_active());
    let fresh = frame(&mut t, at(102));
    verify(&fresh, 75);
    fresh.size_frame.observe(at(102));
    assert!(!t.motion_active());
    verify(&old, 100);
}

#[test]
fn width_policy_rechecks_its_source_envelope_after_display_or_ancestor_scale_growth() {
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = Instant::now();
    let hi = 2f64.powi(64);
    p.apply(&row(attrs(hi, 100.)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    frame(&mut t, start).size_frame.observe(start);
    p.apply(&set(2, 4, attrs(40., 100.)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    // The *new* declaration is tiny. Its previous presentation is not.
    let scale = 2f32.powi(65);
    assert!(
        t.refresh(600., 20., scale)
            .unwrap_err()
            .contains("scaled length")
    );
    assert!(
        p.apply(
            &set(
                1,
                1,
                block(&[number(78, f64::from(scale)), px(1, 600.), px(2, 20.)])
            ),
            1.
        )
        .is_err()
    );
}

#[test]
fn width_change_preserves_fractional_peer_allocation_and_withdrawal_is_immediate() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for withdraw in [false, true] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&row(attrs(40., 1000.)), 1.)
            .unwrap()
            .install_at(&mut t, start);
        frame(&mut t, start).size_frame.observe(start);
        let update = |p: &mut Publisher, t: &mut Tree, a, ms| {
            p.apply(&set(2, 4, a), 1.).unwrap().install_at(t, at(ms))
        };
        update(&mut p, &mut t, attrs(300., 1000.), 0);
        if withdraw {
            frame(&mut t, start).size_frame.observe(start);
            frame(&mut t, at(250)).size_frame.observe(at(250));
            update(&mut p, &mut t, attrs(300., 5000.), 250);
            verify(&frame(&mut t, at(500)), 170);
            update(
                &mut p,
                &mut t,
                block(&[px(1, 300.), px(2, 20.), color([255, 0, 0]), vec![40, 1]]),
                500,
            );
            verify(&frame(&mut t, at(500)), 300);
            assert!(!t.motion_active());
        } else {
            let s = frame(&mut t, at(250));
            verify(&s, 40);
            s.size_frame.observe(at(250));
            let s = frame(&mut t, at(500));
            verify(&s, 105);
            s.size_frame.observe(at(500));
            update(&mut p, &mut t, attrs(50., 1000.), 500);
            frame(&mut t, at(500)).size_frame.observe(at(500));
            let mid = frame(&mut t, at(1000));
            assert_eq!(t.layers.frames[t.elements.ids[&2]].width, 77.5);
            assert_eq!(t.layers.frames[t.elements.ids[&3]].width, 522.5);
            assert_eq!(
                mid.hits
                    .target_at(mid.viewport, 78., 2.)
                    .map(|(_, id, x, _)| (id, x)),
                Some((3, 0.5))
            );
            let end = frame(&mut t, at(1500));
            verify(&end, 50);
            end.size_frame.observe(at(1500));
            assert!(!t.motion_active());
        }
    }
}

#[test]
fn a_shared_width_policy_keeps_separate_presentations_across_workspace_growth() {
    use super::super::attribute_table::{record, table};
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let root = block(&[px(1, 600.), px(2, 20.)]);
    let wire = table(
        0,
        1,
        &[(1, root), (4, attrs(20., 100.))],
        &[
            record(1, 0, 1, &[2, 3]),
            record(2, 1, 4, &[]),
            record(3, 1, 4, &[]),
        ],
    );
    p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
    frame(&mut t, start).size_frame.observe(start);
    p.apply(&set(2, 4, attrs(60., 100.)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    frame(&mut t, start).size_frame.observe(start);
    frame(&mut t, at(50)).size_frame.observe(at(50));
    let new = upload(&[
        node(1, 1, block(&[px(1, 600.), px(2, 20.)]), &[2, 3, 4]),
        node(2, 4, attrs(60., 100.), &[]),
        node(3, 4, attrs(60., 100.), &[]),
        node(4, 5, text("new allocation"), &[]),
    ]);
    p.apply(&super::super::at(new, 1), 1.)
        .unwrap()
        .install_at(&mut t, at(50));
    frame(&mut t, at(50)).size_frame.observe(at(50));
    let _s = frame(&mut t, at(75));
    for (id, w) in [(2, 50.), (3, 30.)] {
        assert_eq!(t.layers.frames[t.elements.ids[&id]].width, w);
    }
}

#[test]
fn pixel_height_retargets_from_installed_height_and_reflows_the_following_click() {
    let attrs = |h| {
        block(&[
            vec![1, 0],
            px(2, h),
            color([255, 0, 0]),
            policy("height", 100., "linear"),
        ])
    };
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let at = Instant::now();
    let now = |n| at + Duration::from_millis(n);
    p.apply(
        &upload(&[
            node(1, 3, block(&[px(1, 20.), px(2, 100.)]), &[2, 3]),
            node(2, 4, attrs(10.), &[]),
            node(
                3,
                4,
                block(&[vec![1, 0], vec![2, 0], vec![40, 1], color([0, 0, 255])]),
                &[],
            ),
        ]),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    let draw = |t: &mut Tree, ms, h: usize, install| {
        t.sample_motion(now(ms));
        t.refresh(20., 100., 1.).unwrap();
        let s = t.seal().unwrap();
        let p = s.rasterize().unwrap();
        assert_eq!(&p[80 * h..80 * h + 4], &[0, 0, 255, 255]);
        assert_eq!(&p[80 * h - 4..80 * h], &[255, 0, 0, 255]);
        assert_eq!(
            s.hits.target_at(s.viewport, 1., h as f32 + 2.).unwrap().3,
            2.
        );
        if install {
            s.size_frame.observe(now(ms));
        }
    };
    draw(&mut t, 0, 10, true);
    p.apply(&set(2, 4, attrs(90.)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    draw(&mut t, 0, 10, true);
    draw(&mut t, 50, 50, true);
    draw(&mut t, 75, 70, false);
    p.apply(&set(2, 4, attrs(10.)), 1.)
        .unwrap()
        .install_at(&mut t, now(75));
    draw(&mut t, 75, 50, true);
    draw(&mut t, 125, 30, true);
    draw(&mut t, 175, 10, true);
    assert!(!t.motion_active());
}

#[test]
fn pixel_and_weighted_fill_use_the_joint_row_allocation_not_a_tween_of_weights() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let at = Instant::now();
    let now = |n| at + Duration::from_millis(n);
    let fields = |width| {
        block(&[
            width,
            px(2, 20.),
            color([255, 0, 0]),
            vec![40, 1],
            policy("width", 1000., "linear"),
        ])
    };
    p.apply(&row(fields(px(1, 40.))), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let first = frame(&mut t, at);
    verify(&first, 40);
    first.size_frame.observe(at);
    p.apply(&set(2, 4, fields(vec![1, 0])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let mut activation = None;
    for ms in (0..=1000).step_by(50) {
        let s = frame(&mut t, now(ms));
        let w = 40 + ms as usize * 260 / 1000;
        verify(&s, w);
        if activation.is_none() && s.hits.target_at(s.viewport, 200., 10.).unwrap().1 == 2 {
            activation = Some(ms);
        }
        s.size_frame.observe(now(ms));
    }
    assert!((600..=750).contains(&activation.unwrap()));
    assert!(!t.motion_active());
    let w3 = [vec![1, 3], 3f64.to_be_bytes().to_vec()].concat();
    p.apply(&set(2, 4, fields(w3)), 1.)
        .unwrap()
        .install_at(&mut t, now(1000));
    let s = frame(&mut t, now(1000));
    verify(&s, 300);
    s.size_frame.observe(now(1000));
    let mid = frame(&mut t, now(1500));
    verify(&mid, 375);
    mid.size_frame.observe(now(1500));
    let lost = frame(&mut t, now(2000));
    verify(&lost, 450);
    p.apply(&set(2, 4, fields(px(1, 75.))), 1.)
        .unwrap()
        .install_at(&mut t, now(2000));
    let reverse = frame(&mut t, now(2000));
    verify(&reverse, 375);
    reverse.size_frame.observe(now(2000));
    drop(reverse);
    verify(&frame(&mut t, now(2500)), 225);
    verify(&first, 40);
}

#[test]
fn two_fill_goals_hold_the_earlier_allocation_without_sharing_a_clock() {
    let at = Instant::now();
    let now = |n| at + Duration::from_millis(n);
    for axis in [1u8, 2] {
        let (w, h, kind, name) = if axis == 1 {
            (600., 20., 1, "width")
        } else {
            (20., 600., 3, "height")
        };
        let frame = |t: &mut Tree, now| {
            t.sample_motion(now);
            t.refresh(w, h, 1.).unwrap();
            t.seal().unwrap()
        };
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let doc = |to_fill: bool| {
            let a = |rgb, ms| {
                block(&[
                    if to_fill {
                        vec![axis, 0]
                    } else {
                        px(axis, 40.)
                    },
                    px(3 - axis, 20.),
                    color(rgb),
                    policy(name, ms, "linear"),
                    vec![40, 1],
                ])
            };
            upload(&[
                node(1, kind, block(&[px(1, w as f64), px(2, h as f64)]), &[2, 3]),
                node(2, 4, a([255, 0, 0], 1000.), &[]),
                node(3, 4, a([0, 0, 255], 2000.), &[]),
            ])
        };
        p.apply(&doc(false), 1.).unwrap().install_at(&mut t, at);
        frame(&mut t, at).size_frame.observe(at);
        p.apply(&super::super::at(doc(true), 1), 1.)
            .unwrap()
            .install_at(&mut t, at);
        let check = |s: &paint::Scene, a: usize, b: usize| {
            let pixels = s.rasterize().unwrap();
            for x in 0..600 {
                let (rgb, id) = if x < a {
                    ([255, 0, 0, 255], Some(2))
                } else if x < a + b {
                    ([0, 0, 255, 255], Some(3))
                } else {
                    ([0; 4], None)
                };
                let (px, py) = if axis == 1 { (x, 2) } else { (2, x) };
                let i = 4 * (py * w as usize + px);
                assert_eq!(&pixels[i..i + 4], rgb);
                assert_eq!(
                    s.hits
                        .target_at(s.viewport, px as f32 + 0.5, py as f32 + 0.5)
                        .map(|r| r.1),
                    id
                );
            }
        };
        let show = |t: &mut Tree, ms, a, b, active| {
            let s = frame(t, now(ms));
            check(&s, a, b);
            s.size_frame.observe(now(ms));
            assert_eq!(t.motion_active(), active);
            s
        };
        show(&mut t, 0, 40, 40, true);
        show(&mut t, 500, 170, 105, true);
        let held = show(&mut t, 1000, 300, 170, true);
        show(&mut t, 1500, 300, 235, true);
        check(&frame(&mut t, now(2000)), 300, 300);
        assert!(t.motion_active());
        check(&held, 300, 170);
        show(&mut t, 2000, 300, 300, false);
        show(&mut t, 2500, 300, 300, false);
        assert!(t.layers.trace.is_empty());

        // The next edit starts from both installed goals, not a held source.
        p.apply(&super::super::at(doc(false), 1), 1.)
            .unwrap()
            .install_at(&mut t, now(2500));
        show(&mut t, 2500, 300, 300, true);
        show(&mut t, 3000, 170, 235, true);
        show(&mut t, 3500, 40, 170, true);
        show(&mut t, 4500, 40, 40, false);
        check(&held, 300, 170);
    }
}

#[test]
fn changing_two_pixel_axes_keeps_field_clocks_and_installed_sources_independent() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let pair = |w, h, rev| {
        let a = policy("width", 100., "linear");
        let b = policy("height", 200., "linear");
        let rows = if rev { [b, a] } else { [a, b] };
        let body = [&[0, 2][..], &rows[0][7..], &rows[1][7..]].concat();
        let p = [&[84][..], &(body.len() as u32).to_be_bytes(), &body].concat();
        block(&[px(1, w), px(2, h), color([255, 0, 0]), vec![40, 1], p])
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(
        &upload(&[
            node(1, 1, block(&[px(1, 100.), px(2, 100.)]), &[2, 3]),
            node(2, 4, pair(20., 20., false), &[]),
            node(
                3,
                4,
                block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ]),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    let check = |t: &mut Tree, n, w: usize, h: usize, ack| {
        let now = ms(n);
        t.sample_motion(now);
        t.refresh(100., 100., 1.).unwrap();
        let s = t.seal().unwrap();
        let px = s.rasterize().unwrap();
        for y in 0..100 {
            for x in 0..100 {
                let (ink, id) = if x >= w {
                    ([0, 0, 255, 255], Some(3))
                } else if y < h {
                    ([255, 0, 0, 255], Some(2))
                } else {
                    ([0; 4], None)
                };
                assert_eq!(
                    &px[4 * (100 * y + x)..4 * (100 * y + x + 1)],
                    ink,
                    "t={n} x{x} y{y}"
                );
                assert_eq!(
                    s.hits
                        .target_at(s.viewport, x as f32 + 0.5, y as f32 + 0.5)
                        .map(|p| p.1),
                    id
                );
            }
        }
        if ack {
            s.size_frame.observe(now);
        }
        s
    };
    let first = check(&mut t, 0, 20, 20, true);
    p.apply(&set(2, 4, pair(100., 100., true)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    check(&mut t, 1, 20, 20, true);
    let shown = check(&mut t, 51, 60, 40, true);
    check(&mut t, 76, 80, 50, false);
    // Width reverses from displayed 60, not discarded 80. The unchanged
    // height keeps its original start and reaches 80 at t=151.
    p.apply(&set(2, 4, pair(20., 100., false)), 1.)
        .unwrap()
        .install_at(&mut t, ms(101));
    check(&mut t, 101, 60, 60, true);
    check(&mut t, 151, 40, 80, true);
    check(&mut t, 201, 20, 100, true);
    assert!(!t.motion_active());
    assert_ne!(first.rasterize().unwrap(), shown.rasterize().unwrap());
}

#[test]
fn a_mixed_change_samples_each_field_once_and_reverses_only_replaced_fields() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let names = [
        "width", "height", "move_x", "move_y", "rotate", "scale", "alpha",
    ];
    let attrs = |values: [f64; 7], tracked| {
        let [w, h, x, y, turn, zoom, alpha] = values;
        let mut f = vec![
            px(1, w),
            px(2, h),
            number(31, x),
            number(32, y),
            number(33, turn),
            number(34, zoom),
            number(35, alpha),
            color([255, 0, 0]),
            vec![40, 1],
        ];
        if tracked {
            let data = names
                .into_iter()
                .zip([100., 200., 200., 200., 200., 200., 200.])
                .fold(vec![0, 7], |mut b, (name, d)| {
                    b.extend_from_slice(&policy(name, d, "linear")[7..]);
                    b
                });
            f.push([&[84][..], &(data.len() as u32).to_be_bytes(), &data].concat());
        }
        block(&f)
    };
    let a = [20., 10., 0., 0., 0., 1., 1.];
    let b = [60., 50., 20., 10., 90., 1.5, 0.2];
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&row(attrs(a, true)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let check = |t: &mut Tree, time, values, ack| {
        let mut d = Tree::default();
        d.upload(&row(attrs(values, false))).unwrap();
        let now = ms(time);
        t.sample_motion(now);
        t.refresh(160., 80., 1.).unwrap();
        d.refresh(160., 80., 1.).unwrap();
        let s = t.seal().unwrap();
        let want = d.seal().unwrap();
        assert!(
            s.rasterize().unwrap() == want.rasterize().unwrap(),
            "at {time}"
        );
        for x in (0..160).step_by(2) {
            for y in (0..80).step_by(2) {
                let hit = |s: &paint::Scene| {
                    s.hits
                        .target_at(s.viewport, x as f32 + 0.5, y as f32 + 0.5)
                        .map(|p| (p.1, p.2, p.3))
                };
                assert_eq!(hit(&s), hit(&want));
            }
        }
        if ack {
            s.size_frame.observe(now);
        }
        s
    };
    let v = |phase: f64| {
        std::array::from_fn(|i| {
            a[i] + (b[i] - a[i]) * if i == 0 { (phase * 2.).min(1.) } else { phase }
        })
    };
    check(&mut t, 0, a, true);
    p.apply(&set(2, 4, attrs(b, true)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    check(&mut t, 1, a, true);
    let shown = check(&mut t, 51, v(0.25), true);
    check(&mut t, 101, v(0.5), false);
    let mut reversed = b;
    reversed[0] = 20.;
    reversed[6] = 1.;
    p.apply(&set(2, 4, attrs(reversed, true)), 1.)
        .unwrap()
        .install_at(&mut t, ms(101));
    let mut start = v(0.5);
    start[0] = 40.;
    start[6] = 0.8;
    check(&mut t, 101, start, true);
    let mut half = v(0.75);
    half[0] = 30.;
    half[6] = 0.85;
    check(&mut t, 151, half, true);
    check(&mut t, 301, reversed, true);
    assert!(!t.motion_active());
    assert!(shown.rasterize().is_ok());
}

#[test]
fn regular_pixel_and_weighted_row_keys_interpolate_allocations_not_weights() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let weight = |v: f64| [vec![1, 3], v.to_be_bytes().to_vec()].concat();
    let a = |from, to| {
        block(&[
            px(1, 10.),
            px(2, 20.),
            color([255, 0, 0]),
            vec![40, 1],
            keyframes(&[block(&[from]), block(&[to])], 100., "linear", &[1]),
        ])
    };
    for (from, to, start, mid) in [
        (px(1, 40.), vec![1, 0], 40, 170),
        (vec![1, 0], weight(3.), 300, 375),
        (weight(3.), px(1, 50.), 450, 250),
    ] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let attrs = a(from, to);
        p.apply(&row(attrs.clone()), 1.)
            .unwrap()
            .install_at(&mut t, at);
        let pin = frame(&mut t, ms(0));
        verify(&pin, start);
        t.motion_endpoints().observe(at);
        verify(&frame(&mut t, ms(50)), mid);
        p.apply(&set(2, 4, attrs), 1.)
            .unwrap()
            .install_at(&mut t, ms(51));
        verify(&frame(&mut t, ms(100)), start);
        verify(&frame(&mut t, ms(150)), mid);
        verify(&pin, start);
    }
}

#[test]
fn a_column_uses_the_installed_height_and_redistributes_the_residual_each_frame() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let weight = |v: f64| [vec![2, 3], v.to_be_bytes().to_vec()].concat();
    let a = |length| {
        block(&[
            px(1, 20.),
            length,
            color([255, 0, 0]),
            vec![40, 1],
            policy("height", 100., "linear"),
        ])
    };
    let col = upload(&[
        node(1, 3, block(&[px(1, 20.), px(2, 600.)]), &[2, 3]),
        node(2, 4, a(px(2, 40.)), &[]),
        node(
            3,
            4,
            block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
            &[],
        ),
    ]);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let check = |t: &mut Tree, time, h, show| {
        let now = ms(time);
        t.sample_motion(now);
        t.refresh(20., 600., 1.).unwrap();
        let s = t.seal().unwrap();
        let buf = s.rasterize().unwrap();
        for y in 0..600 {
            let (rgb, id, origin) = if y < h {
                ([255, 0, 0, 255], 2, 0)
            } else {
                ([0, 0, 255, 255], 3, h)
            };
            assert_eq!(&buf[y * 80..y * 80 + 4], rgb, "{time} {h} {y}");
            assert_eq!(
                s.hits
                    .target_at(s.viewport, 1., y as f32 + 0.5)
                    .map(|(_, i, x, y)| (i, x, y)),
                Some((id, 1., (y - origin) as f64 + 0.5))
            );
        }
        if show {
            s.size_frame.observe(now);
        }
        s
    };
    p.apply(&col, 1.).unwrap().install_at(&mut t, at);
    check(&mut t, 0, 40, true);
    p.apply(&set(2, 4, a(vec![2, 0])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    check(&mut t, 0, 40, true);
    check(&mut t, 50, 170, true);
    check(&mut t, 100, 300, true);
    p.apply(&set(2, 4, a(weight(3.))), 1.)
        .unwrap()
        .install_at(&mut t, ms(101));
    check(&mut t, 101, 300, true);
    let pin = check(&mut t, 151, 375, true);
    check(&mut t, 201, 450, false);
    p.apply(&set(2, 4, a(px(2, 75.))), 1.)
        .unwrap()
        .install_at(&mut t, ms(201));
    check(&mut t, 201, 375, true);
    check(&mut t, 251, 225, true);
    check(&mut t, 301, 75, true);
    assert!(!t.motion_active());
    assert_eq!(pin.hits.target_at(pin.viewport, 2., 376.).unwrap().3, 1.);
}

#[test]
fn a_regular_column_recomputes_its_two_allocations_at_a_new_inner_height_without_restarting() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let weight = [vec![2, 3], 3f64.to_be_bytes().to_vec()].concat();
    let spec = keyframes(
        &[block(&[vec![2, 0]]), block(&[weight])],
        100.,
        "linear",
        &[0],
    );
    let parent = |h| block(&[px(1, 20.), px(2, h)]);
    let wire = upload(&[
        node(1, 3, parent(160.), &[2, 3]),
        node(
            2,
            4,
            block(&[
                px(1, 20.),
                px(2, 20.),
                color([255, 0, 0]),
                vec![40, 1],
                spec,
            ]),
            &[],
        ),
        node(
            3,
            4,
            block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
            &[],
        ),
    ]);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
    let check = |t: &mut Tree, time, edge, outer| {
        t.sample_motion(ms(time));
        t.refresh(20., 160., 1.).unwrap();
        let s = t.seal().unwrap();
        let ink = s.rasterize().unwrap();
        for y in 0..160 {
            let (rgba, hit) = if y < edge {
                ([255, 0, 0, 255], Some((2, y)))
            } else if y < outer {
                ([0, 0, 255, 255], Some((3, y - edge)))
            } else {
                ([0; 4], None)
            };
            assert_eq!(&ink[80 * y..80 * y + 4], rgba, "{time}/{y}");
            assert_eq!(
                s.hits
                    .target_at(s.viewport, 1., y as f32 + 0.5)
                    .map(|(_, i, _, v)| (i, v)),
                hit.map(|(i, y)| (i, y as f64 + 0.5))
            );
        }
        s
    };
    let pin = check(&mut t, 0, 80, 160);
    t.motion_endpoints().observe(at);
    check(&mut t, 50, 100, 160);
    p.apply(&set(1, 3, parent(80.)), 1.)
        .unwrap()
        .install_at(&mut t, ms(50));
    check(&mut t, 50, 50, 80);
    check(&mut t, 75, 55, 80);
    check(&mut t, 100, 60, 80);
    t.motion_endpoints().observe(ms(101));
    assert!(!t.motion_active());
    assert_eq!(pin.hits.target_at(pin.viewport, 2., 81.).unwrap().3, 1.);
}

#[test]
fn natural_length_keys_read_changed_child_demand_not_the_last_allocated_sample() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for axis in [1u8, 2] {
        let (w, h, kind) = if axis == 1 {
            (600, 20, 1)
        } else {
            (20, 600, 3)
        };
        let b = |v| block(&[px(axis, v), px(3 - axis, 10.), color([0, 255, 0])]);
        let make = |len, child, extra: Option<Bytes>| {
            let fields = [len, px(3 - axis, 20.), color([255, 0, 0]), vec![40, 1]]
                .into_iter()
                .chain(extra)
                .collect::<Vec<_>>();
            upload(&[
                node(1, kind, block(&[px(1, w as f64), px(2, h as f64)]), &[2, 3]),
                node(2, 4, block(&fields), &[4]),
                node(4, 4, b(child), &[]),
                node(
                    3,
                    4,
                    block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                    &[],
                ),
            ])
        };
        let reg = keyframes(
            &[block(&[vec![axis, 0]]), block(&[vec![axis, 1]])],
            100.,
            "linear",
            &[0],
        );
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        p.apply(&make(vec![axis, 1], 20., Some(reg)), 1.)
            .unwrap()
            .install_at(&mut t, at);
        let check = |t: &mut Tree, time, edge, child| {
            t.sample_motion(ms(time));
            t.refresh(w as f32, h as f32, 1.).unwrap();
            let s = t.seal().unwrap();
            let mut d = Tree::default();
            d.upload(&make(px(axis, edge), child, None)).unwrap();
            d.refresh(w as f32, h as f32, 1.).unwrap();
            let plain = d.seal().unwrap();
            assert_eq!(
                s.rasterize().unwrap(),
                plain.rasterize().unwrap(),
                "axis {axis}, ms {time}"
            );
            for n in 0..600 {
                let (x, y) = if axis == 1 {
                    (n as f32 + 0.5, 12.)
                } else {
                    (12., n as f32 + 0.5)
                };
                let hit = |s: &paint::Scene| {
                    s.hits
                        .target_at(s.viewport, x, y)
                        .map(|(_, i, u, v)| (i, u, v))
                };
                assert_eq!(hit(&s), hit(&plain));
            }
            s
        };
        check(&mut t, 0, 300., 20.);
        t.motion_endpoints().observe(at);
        let pin = check(&mut t, 50, 160., 20.);
        let saved = pin.rasterize().unwrap();
        let reads_its_offer = block(&[vec![axis, 0], px(3 - axis, 10.)]);
        assert!(p.apply(&set(4, 4, reads_its_offer), 1.).is_err());
        check(&mut t, 50, 160., 20.);
        p.apply(&set(4, 4, b(100.)), 1.)
            .unwrap()
            .install_at(&mut t, ms(50));
        check(&mut t, 50, 200., 100.);
        check(&mut t, 75, 150., 100.);
        check(&mut t, 100, 100., 100.);
        t.motion_endpoints().observe(ms(100));
        assert!(!t.motion_active());
        p.apply(&set(4, 4, b(60.)), 1.)
            .unwrap()
            .install_at(&mut t, ms(101));
        check(&mut t, 200, 60., 60.);
        assert!(!t.motion_active());
        assert_eq!(pin.rasterize().unwrap(), saved);
    }
}

#[test]
fn mixed_length_table_jumps_to_each_segment_and_clamps_the_last_cycle() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let weight = [vec![1, 3], 3f64.to_be_bytes().to_vec()].concat();
    let rows = [px(1, 44.), vec![1, 0], weight, vec![1, 1], px(1, 16.)].map(|l| block(&[l]));
    let attrs = |keys: &[Bytes]| {
        block(&[
            px(1, 10.),
            px(2, 20.),
            color([255, 0, 0]),
            vec![40, 1],
            keyframes(keys, 400., "ease_in_out", &[2, 0, 0, 0, 2]),
        ])
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&row(attrs(&rows)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    verify(&frame(&mut t, at), 44);
    t.motion_endpoints().observe(at);
    let pin = frame(&mut t, ms(25));
    verify(&pin, 60);
    // The limit counts rows rather than assuming a fixed byte stride. An
    // invalid tail in a sparse replacement must leave this clock untouched.
    let mut many = vec![block(&[vec![1, 0]]); 32];
    many.push(block(&[px(1, 300.)]));
    assert!(p.apply(&set(2, 4, attrs(&many)), 1.).is_err());
    for (n, w) in [
        (150, 375),
        (250, 225),
        (350, 8),
        (400, 44),
        (725, 1),
        (800, 16),
    ] {
        verify(&frame(&mut t, ms(n)), w);
    }
    t.motion_endpoints().observe(ms(800));
    assert!(!t.motion_active());
    verify(&pin, 60);
    // First and last mask bits, including a wide row at index 31.
    many.remove(1);
    many[0] = block(&[px(1, 60.)]);
    many[31] = block(&[px(1, 72.)]);
    p.apply(&set(2, 4, attrs(&many)), 1.)
        .unwrap()
        .install_at(&mut t, ms(900));
    verify(&frame(&mut t, ms(900)), 60);
    t.motion_endpoints().observe(ms(900));
    verify(&frame(&mut t, ms(1700)), 72);
}

#[test]
fn static_piecewise_peers_bound_the_endpoint_and_resplit_each_sample() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for (axis, w, h, kind, name) in [(1, 600., 20., 1, "width"), (2, 20., 600., 3, "height")] {
        let fill = || vec![axis, 0];
        let style = |l, rgb, spec: Option<Bytes>| {
            let fields = [l, px(3 - axis, 20.), color(rgb), vec![40, 1]]
                .into_iter()
                .chain(spec)
                .collect::<Vec<_>>();
            block(&fields)
        };
        // min(max(3u,80px),max(cap,u)): this needs the ordinary piecewise
        // evaluator and its original wire offsets, not just a folded clamp.
        let peer = |cap: f64| {
            [
                vec![axis, 4, 5, 3],
                3f64.to_be_bytes().to_vec(),
                vec![2],
                80f64.to_be_bytes().to_vec(),
                vec![5, 2],
                cap.to_be_bytes().to_vec(),
                vec![0],
            ]
            .concat()
        };
        let doc = |owner, cap| {
            upload(&[
                node(1, kind, block(&[px(1, w), px(2, h)]), &[2, 3, 4]),
                node(2, 4, owner, &[]),
                node(3, 4, style(peer(cap), [0, 255, 0], None), &[]),
                node(4, 4, style(fill(), [0, 0, 255], None), &[]),
            ])
        };
        for change in [false, true] {
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            let owner = |l| {
                style(
                    l,
                    [255, 0, 0],
                    Some(if change {
                        policy(name, 100., "linear")
                    } else {
                        keyframes(
                            &[block(&[px(axis, 20.)]), block(&[fill()])],
                            100.,
                            "linear",
                            &[0],
                        )
                    }),
                )
            };
            let check = |t: &mut Tree, n, extent, cap| {
                t.sample_motion(ms(n));
                t.refresh(w as f32, h as f32, 1.).unwrap();
                let s = t.seal().unwrap();
                let mut d = Tree::default();
                d.upload(&doc(style(px(axis, extent), [255, 0, 0], None), cap))
                    .unwrap();
                d.refresh(w as f32, h as f32, 1.).unwrap();
                let plain = d.seal().unwrap();
                assert!(
                    s.rasterize().unwrap() == plain.rasterize().unwrap(),
                    "axis {axis}, ms {n}, change={change}"
                );
                for i in 0..600 {
                    let (x, y) = if axis == 1 {
                        (i as f32 + 0.5, 2.)
                    } else {
                        (2., i as f32 + 0.5)
                    };
                    let hit = |s: &paint::Scene| {
                        s.hits
                            .target_at(s.viewport, x, y)
                            .map(|(_, i, u, v)| (i, u, v))
                    };
                    assert_eq!(hit(&s), hit(&plain));
                }
                s
            };
            p.apply(&doc(owner(px(axis, 20.)), 240.), 1.)
                .unwrap()
                .install_at(&mut t, at);
            let first = check(&mut t, 0, 20., 240.);
            let saved = first.rasterize().unwrap();
            first.size_frame.observe(at);
            t.motion_endpoints().observe(at);
            if change {
                p.apply(&set(2, 4, owner(fill())), 1.)
                    .unwrap()
                    .install_at(&mut t, at);
                check(&mut t, 0, 20., 240.).size_frame.observe(at);
            }
            check(&mut t, 50, 100., 240.).size_frame.observe(ms(50));
            let reads_content = style(vec![axis, 4, 0, 1], [0, 255, 0], None);
            assert!(p.apply(&set(3, 4, reads_content), 1.).is_err());
            if !change {
                p.apply(&set(3, 4, style(peer(160.), [0, 255, 0], None)), 1.)
                    .unwrap()
                    .install_at(&mut t, ms(50));
                check(&mut t, 50, 110., 160.);
                check(&mut t, 100, 200., 160.);
            } else {
                check(&mut t, 100, 180., 240.);
            }
            assert_eq!(first.rasterize().unwrap(), saved);
        }
    }
}

#[test]
fn finite_regular_siblings_hold_the_joint_goal_while_passive_fill_keeps_its_reservation() {
    let at = Instant::now();
    for axis in [1, 2] {
        let dim = |w: f32, h: f32| if axis == 1 { (w, h) } else { (h, w) };
        let (w, h) = dim(600., 12.);
        let row = if axis == 1 { 1 } else { 3 };
        let px40 = || px(axis, 40.);
        let fill = || vec![axis, 0];
        let weight = |w: f64| [vec![axis, 3], w.to_be_bytes().to_vec()].concat();
        // Compare both endpoint allocations, with and without a passive fill peer.
        for (from, to, [from_a, from_b], [wa, wb], passive) in [
            (
                [px40(), px40()],
                [fill(), fill()],
                [40., 40.],
                [300., 300.],
                false,
            ),
            (
                [px40(), px40()],
                [weight(3.), fill()],
                [40., 40.],
                [360., 120.],
                true,
            ),
            (
                [weight(1.), px40()],
                [weight(3.), fill()],
                [560., 40.],
                [450., 150.],
                false,
            ),
            (
                [weight(1.), px40()],
                [weight(3.), fill()],
                [280., 40.],
                [360., 120.],
                true,
            ),
            (
                [weight(3.), fill()],
                [fill(), weight(3.)],
                [450., 150.],
                [150., 450.],
                false,
            ),
        ] {
            let part = |i: usize, active| {
                let goal = to.get(i).cloned().unwrap_or_else(fill);
                let rgb = [[255, 0, 0], [0, 255, 0], [0, 0, 255]][i];
                let fields = [goal.clone(), px(3 - axis, 12.), color(rgb), vec![40, 1]]
                    .into_iter()
                    .chain((active && i < 2).then(|| {
                        keyframes(
                            &[block(std::slice::from_ref(&from[i])), block(&[goal])],
                            1000. * (i + 1) as f64,
                            "linear",
                            &[0],
                        )
                    }))
                    .collect::<Vec<_>>();
                block(&fields)
            };
            let ids = if passive { vec![2, 3, 4] } else { vec![2, 3] };
            let doc = |active| {
                upload(
                    &std::iter::once(node(
                        1,
                        row,
                        block(&[px(1, w as f64), px(2, h as f64)]),
                        &ids,
                    ))
                    .chain(
                        ids.iter()
                            .enumerate()
                            .map(|(i, id)| node(*id, 4, part(i, active), &[])),
                    )
                    .collect::<Vec<_>>(),
                )
            };
            for scale in [0.5, 1., 2.] {
                for hz in [30u32, 60, 120] {
                    let mut t = Tree::for_session(0);
                    let mut p = Publisher::new(0);
                    p.apply(&doc(true), scale).unwrap().install_at(&mut t, at);
                    let frame = |t: &mut Tree, n| {
                        t.sample_motion(at + Duration::from_secs_f64(n));
                        t.refresh(w * scale, h * scale, scale).unwrap();
                        t.seal().unwrap()
                    };
                    let solves = shapes::FillShares::take_endpoint_groups;
                    solves();
                    let first = frame(&mut t, 0.);
                    let old = first.rasterize().unwrap();
                    t.motion_endpoints().observe(at);
                    assert_eq!(solves(), 1);
                    let samples = (0..2 * hz)
                        .map(|step| f64::from(step) / f64::from(hz))
                        .chain([1.999999, 2.]);
                    for time in samples {
                        let a = from_a + (wa - from_a) * (time as f32).min(1.);
                        let b = from_b + (wb - from_b) * time as f32 / 2.;
                        let sizes = [a, b, 600. - a - b];
                        let s = frame(&mut t, time);
                        if time < 2. {
                            assert_eq!(solves(), 0, "unchanged sibling goals");
                        }
                        let mut edge = 0.;
                        for (&id, v) in ids.iter().zip(sizes) {
                            let f = t.layers.frames[t.elements.ids[&id]];
                            let (start, length) = if axis == 1 {
                                (f.x, f.width)
                            } else {
                                (f.y, f.height)
                            };
                            assert!(
                                (start - edge * scale).abs() < 0.001
                                    && (length - v * scale).abs() < 0.001
                            );
                            let (x, y) = dim(start + 1., 2.);
                            let (_, i, u, v) = s.hits.target_at(s.viewport, x, y).unwrap();
                            assert_eq!(i, id);
                            assert!(
                                ((if axis == 1 { u } else { v }) - 1.0 / f64::from(scale)).abs()
                                    < 0.001,
                                "scale {scale} axis {axis} point {x},{y} start {start} id {i} hit {u},{v}"
                            );
                            edge += length / scale;
                        }
                        if time == 1. {
                            let (x, y) = dim(wa * scale - 1., 2.);
                            let pixels = s.rasterize().unwrap();
                            let offset = 4 * (y as usize * (w * scale) as usize + x as usize);
                            assert_eq!(&pixels[offset..offset + 4], &[255, 0, 0, 255]);
                            if (from_a, wa) == (560., 450.) {
                                // Releasing A as a weight now would paint red to 505, not 450.
                                let (x, y) = dim(500. * scale, 2.);
                                let off = 4 * (y as usize * (w * scale) as usize + x as usize);
                                assert_eq!(&pixels[off..off + 4], &[0, 255, 0, 255]);
                                let (_, id, u, v) = s.hits.target_at(s.viewport, x, y).unwrap();
                                assert_eq!(id, 3);
                                assert_eq!(if axis == 1 { u } else { v }, 50.);
                            }
                        }
                        let now = at + Duration::from_secs_f64(time);
                        if time == 2. {
                            drop(t.motion_endpoints());
                            assert!(t.motion_active());
                            let retry = frame(&mut t, time);
                            assert!(retry.rasterize().unwrap() == s.rasterize().unwrap());
                        }
                        t.motion_endpoints().observe(now);
                        assert_eq!(t.motion_active(), time < 2.);
                    }
                    let mut d = Tree::default();
                    d.upload(&doc(false)).unwrap();
                    d.refresh(w * scale, h * scale, scale).unwrap();
                    for (id, rect) in d.frames() {
                        assert_eq!(t.layers.frames[t.elements.ids[&id]], rect);
                    }
                    let end = frame(&mut t, 4.).rasterize().unwrap();
                    assert!(end == d.seal().unwrap().rasterize().unwrap());
                    // An equal publication must not recreate a completed hold.
                    p.apply(&super::super::at(doc(true), 1), scale)
                        .unwrap()
                        .install_at(&mut t, at + Duration::from_secs(4));
                    assert!(frame(&mut t, 5.).rasterize().unwrap() == end);
                    assert!(!t.motion_active());
                    frame(&mut t, 6.);
                    assert!(t.layers.trace.is_empty());
                    assert_eq!(old, first.rasterize().unwrap());
                }
            }
        }
    }
}

#[test]
fn a_fill_pool_reads_the_independent_viewport_offer_through_cross_axis_wrappers() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for (axis, pool, cross) in [(1, 1, 3), (2, 3, 1)] {
        let full = || block(&[vec![1, 0], vec![2, 0]]);
        let main = || block(&[vec![axis, 0], px(3 - axis, 12.)]);
        let moving = |duration, rgb| {
            block(&[
                vec![axis, 0],
                px(3 - axis, 12.),
                color(rgb),
                vec![40, 1],
                keyframes(
                    &[block(&[px(axis, 40.)]), block(&[vec![axis, 0]])],
                    duration,
                    "linear",
                    &[0],
                ),
            ])
        };
        let doc = upload(&[
            node(1, 4, full(), &[5]),
            node(5, cross, main(), &[6]),
            node(6, pool, main(), &[2, 3]),
            node(2, 4, moving(100., [255, 0, 0]), &[]),
            node(3, 4, moving(200., [0, 0, 255]), &[]),
        ]);
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        p.apply(&doc, 1.).unwrap().install_at(&mut t, at);
        let check = |t: &mut Tree, n, offer, a, b| {
            t.sample_motion(ms(n));
            let (w, h) = if axis == 1 {
                (offer, 12.)
            } else {
                (12., offer)
            };
            t.refresh(w, h, 1.).unwrap();
            let s = t.seal().unwrap();
            let data = s.rasterize().unwrap();
            for i in 0..offer as usize {
                let (rgb, id, start) = if i < a {
                    ([255, 0, 0, 255], 2, 0)
                } else if i < a + b {
                    ([0, 0, 255, 255], 3, a)
                } else {
                    ([0, 0, 0, 0], 0, 0)
                };
                let (x, y) = if axis == 1 { (i, 2) } else { (2, i) };
                let off = 4 * (w as usize * y + x);
                assert_eq!(&data[off..off + 4], &rgb);
                assert_eq!(
                    s.hits
                        .target_at(s.viewport, x as f32 + 0.5, y as f32 + 0.5)
                        .map(|(_, i, x, y)| (i, if axis == 1 { x } else { y })),
                    (id != 0).then(|| (id, (i - start) as f64 + 0.5))
                );
            }
            s
        };
        let old = check(&mut t, 0, 600., 40, 40);
        t.motion_endpoints().observe(at);
        check(&mut t, 50, 600., 170, 105);
        check(&mut t, 50, 800., 220, 130);
        let dependent = block(&[vec![axis, 1], px(3 - axis, 12.)]);
        assert!(
            p.apply(&set(1, 4, dependent), 1.).is_err(),
            "closed move lost its independent offer"
        );
        let to_overlay = nearby::mounted(edges(1, 4, &[]), &[(6, 5)]);
        let err = p
            .apply(&patch(1, 1, &[to_overlay]), 1.)
            .err()
            .expect("closed branch changed from ordinary to Nearby");
        assert_eq!(
            err,
            "regular length pool requires an independently offered linear main axis"
        );
        check(&mut t, 100, 800., 400, 220);
        t.motion_endpoints().observe(ms(100));
        check(&mut t, 200, 600., 300, 300);
        t.motion_endpoints().observe(ms(200));
        assert!(!t.motion_active());
        assert!(old.hits.target_at(old.viewport, 2., 2.).is_some());
    }
}

#[test]
fn a_completed_fill_child_follows_its_pixel_parent_through_wrap_without_a_new_clock() {
    let at = Instant::now();
    for (axis, shape) in [(1, 1), (2, 3)] {
        let pool = |end: f64| {
            block(&[
                vec![axis, 0],
                px(3 - axis, 12.),
                keyframes(
                    &[block(&[px(axis, 200.)]), block(&[px(axis, end)])],
                    2000.,
                    "linear",
                    &[1],
                ),
            ])
        };
        let doc = upload(&[
            node(1, shape, pool(600.), &[2, 3]),
            node(
                2,
                4,
                block(&[
                    vec![axis, 0],
                    px(3 - axis, 12.),
                    color([255, 0, 0]),
                    vec![40, 1],
                    keyframes(
                        &[block(&[px(axis, 40.)]), block(&[vec![axis, 0]])],
                        1000.,
                        "ease_in",
                        &[0],
                    ),
                ]),
                &[],
            ),
            node(
                3,
                4,
                block(&[
                    vec![axis, 0],
                    px(3 - axis, 12.),
                    color([0, 0, 255]),
                    vec![40, 1],
                ]),
                &[],
            ),
        ]);
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&doc, 1.).unwrap().install_at(&mut t, at);
        let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
        let (w, h) = xy(600., 12.);
        let check = |t: &mut Tree, ms, room: f32, child: f32| {
            let now = at + Duration::from_millis(ms);
            t.sample_motion(now);
            t.refresh(w, h, 1.).unwrap();
            let s = t.seal().unwrap();
            let f = t.layers.frames[t.elements.ids[&3]];
            assert_eq!(xy(f.x, f.y).0, child);
            assert_eq!(xy(f.width, f.height).0, room - child);
            let (x, y) = xy(child + 1., 2.);
            let (_, id, lx, ly) = s.hits.target_at(s.viewport, x, y).unwrap();
            assert_eq!(id, 3);
            assert_eq!(if axis == 1 { lx } else { ly }, 1.);
            let pixels = s.rasterize().unwrap();
            let off = 4 * (w as usize * y as usize + x as usize);
            assert_eq!(&pixels[off..off + 4], &[0, 0, 255, 255]);
            let (x, y) = xy(room + 1., 2.);
            assert!(s.hits.target_at(s.viewport, x, y).is_none());
            t.motion_endpoints().observe(now);
            s
        };
        let first = check(&mut t, 0, 200., 40.);
        check(&mut t, 500, 300., 53.75);
        check(&mut t, 1000, 400., 200.);
        assert!(p.apply(&set(1, shape, pool(65537.)), 1.).is_err());
        check(&mut t, 1500, 500., 250.);
        check(&mut t, 2000, 200., 100.);
        assert!(t.motion_active());
        let (x, y) = xy(60., 2.);
        assert_eq!(first.hits.target_at(first.viewport, x, y).unwrap().1, 3);
    }
}

#[test]
fn a_nested_terminal_fill_uses_the_new_400px_constraint_not_its_old_200px_box() {
    // main: layout/tests/animation_groups.rs::nested_fill_endpoint_needs_current_parent_constraint_not_its_original_box
    let parent = |w| block(&[px(1, w), px(2, 12.)]);
    let doc = upload(&[
        node(1, 1, parent(600.), &[2]),
        node(2, 1, parent(200.), &[3]),
        node(
            3,
            4,
            block(&[
                vec![1, 0],
                px(2, 12.),
                color([255, 0, 0]),
                vec![40, 1],
                keyframes(
                    &[block(&[px(1, 40.)]), block(&[vec![1, 0]])],
                    100.,
                    "linear",
                    &[0],
                ),
            ]),
            &[],
        ),
    ]);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let at = Instant::now();
    let end = at + Duration::from_millis(100);
    p.apply(&doc, 1.).unwrap().install_at(&mut t, at);
    let frame = |t: &mut Tree, now| {
        t.sample_motion(now);
        t.refresh(600., 12., 1.).unwrap();
        let s = t.seal().unwrap();
        t.motion_endpoints().observe(now);
        s
    };
    frame(&mut t, at);
    let old = frame(&mut t, end);
    assert!(!t.motion_active());
    p.apply(&set(2, 1, parent(400.)), 1.)
        .unwrap()
        .install_at(&mut t, end);
    let new = frame(&mut t, end);
    assert!(!t.motion_active());
    for (s, w) in [(old, 200usize), (new, 400)] {
        let pixels = s.rasterize().unwrap();
        assert_eq!(
            &pixels[(w - 1) * 4..(w + 1) * 4],
            &[255, 0, 0, 255, 0, 0, 0, 0]
        );
        assert_eq!(
            s.hits
                .target_at(s.viewport, w as f32 - 1., 2.)
                .map(|(_, i, x, _)| (i, x)),
            Some((3, w as f64 - 1.))
        );
        assert!(s.hits.target_at(s.viewport, w as f32 + 1., 2.).is_none());
    }
}

#[test]
fn a_sparse_passive_cap_edit_reprices_both_joint_keys_at_the_installed_phase() {
    use crate::tree::tests::attribute_table::{record, table};
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let cap = |v: f64| {
        block(&[
            [vec![1, 4, 0, 2], v.to_be_bytes().to_vec()].concat(),
            px(2, 8.),
            color([0, 0, 255]),
            vec![40, 1],
        ])
    };
    let owner = |from: Bytes, to: Bytes, duration, rgb, repeat| {
        block(&[
            to.clone(),
            px(2, 8.),
            color(rgb),
            vec![40, 1],
            keyframes(
                &[block(&[from]), block(&[to])],
                duration,
                "linear",
                &[repeat],
            ),
        ])
    };
    let weight = |v: f64| [vec![1, 3], v.to_be_bytes().to_vec()].concat();
    let fast = |repeat| owner(weight(1.), weight(3.), 1000., [0, 255, 0], repeat);
    let doc = table(
        0,
        1,
        &[
            (1, block(&[px(1, 600.), px(2, 8.)])),
            (4, owner(px(1, 40.), vec![1, 0], 2000., [255, 0, 0], 0)),
            (4, fast(0)),
            (4, cap(80.)),
        ],
        &[
            record(1, 0, 1, &[2, 3, 4]),
            record(2, 1, 4, &[]),
            record(3, 2, 4, &[]),
            record(4, 3, 4, &[]),
        ],
    );
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&doc, 1.).unwrap().install_at(&mut t, at);
    let frame = |t: &mut Tree, n, widths: [f32; 2]| {
        t.sample_motion(ms(n));
        t.refresh(600., 8., 1.).unwrap();
        let s = t.seal().unwrap();
        for (i, w) in [2, 3].into_iter().zip(widths) {
            assert_eq!(t.layers.frames[t.elements.ids[&i]].width, w);
        }
        t.motion_endpoints().observe(ms(n));
        s
    };
    let preparations = shapes::FillShares::take_endpoint_groups;
    preparations();
    frame(&mut t, 0, [40., 480.]);
    assert_eq!(preparations(), 1);
    let old = frame(&mut t, 500, [62.5, 435.]);
    assert_eq!(preparations(), 0);
    p.apply(&set(4, 4, cap(60.)), 1.)
        .unwrap()
        .install_at(&mut t, ms(500));
    let new = frame(&mut t, 500, [63.75, 452.5]);
    assert_eq!(preparations(), 1);
    let hit = |s: &paint::Scene| {
        s.hits
            .target_at(s.viewport, 510., 2.)
            .map(|(_, i, x, _)| (i, x))
    };
    assert_eq!(hit(&old), Some((4, 12.5)));
    assert_eq!(hit(&new), Some((3, 446.25)));
    let off = 4 * (2 * 600 + 510);
    assert_eq!(&old.rasterize().unwrap()[off..off + 4], &[0, 0, 255, 255]);
    assert_eq!(&new.rasterize().unwrap()[off..off + 4], &[0, 255, 0, 255]);
    // A looping replacement still cannot join this finite group.
    assert!(p.apply(&set(3, 4, fast(1)), 1.).is_err());
    frame(&mut t, 1000, [87.5, 405.]);
    frame(&mut t, 2000, [135., 405.]);
    assert_eq!(preparations(), 0);
    assert!(!t.motion_active());
    assert_eq!(hit(&old), Some((4, 12.5)));
}

#[test]
fn detached_disjoint_policy_validates_both_orders_without_a_change_clock() {
    use super::super::attribute_table::{record, table};
    for reverse in [false, true] {
        let fields = |change: Bytes, regular: Bytes| {
            let attrs = if reverse {
                [regular, change]
            } else {
                [change, regular]
            };
            block(&[&[vec![1, 0], px(2, 8.), color([255, 0, 0])][..], &attrs].concat())
        };
        let rows = |tag, last| {
            keyframes(
                &[block(&[number(tag, 0.5)]), block(&[number(tag, last)])],
                100.,
                "linear",
                &[0],
            )
        };
        let base = fields(policy("width", 500., "linear"), rows(35, 1.));
        let doc = |b| {
            upload(&[
                node(1, 1, block(&[px(1, 80.), px(2, 8.)]), &[2, 3]),
                node(2, 4, b, &[]),
                node(
                    3,
                    4,
                    block(&[vec![1, 0], px(2, 8.), color([0, 0, 255])]),
                    &[],
                ),
            ])
        };
        let mut t = Tree::default();
        t.upload(&doc(base.clone())).unwrap();
        let sparse = table(2, 2, &[(4, base.clone())], &[record(2, 0, 4, &[])]);
        t.patch(&sparse).unwrap();
        assert!(
            Publisher::new(0)
                .apply(&upload(&[node(2, 4, base, &[])]), 1.)
                .is_err()
        ); // no live allocation at this site
        t.refresh(80., 8., 1.).unwrap();
        let pin = t.seal().unwrap();
        let pixels = pin.rasterize().unwrap();
        assert_eq!(&pixels[39 * 4..41 * 4], &[128, 0, 0, 128, 0, 0, 255, 255]);
        let saved = t.encode();
        for invalid in [
            fields(policy("width", -1., "linear"), rows(35, 1.)),
            fields(policy("width", 500., "linear"), rows(35, f64::NAN)),
            fields(policy("alpha", 500., "linear"), rows(35, 1.)),
            fields(
                policy("width", 500., "linear"),
                keyframes(
                    &[block(&[px(1, 8.)]), block(&[px(1, 40.)])],
                    100.,
                    "linear",
                    &[0],
                ),
            ),
        ] {
            assert!(t.patch(&set(2, 4, invalid)).is_err());
            assert!(t.encode() == saved && pin.rasterize().unwrap() == pixels);
        }
    }
}

#[test]
fn static_caps_and_floors_are_neither_clock_sources_nor_animation_keys() {
    for (axis, shape, field) in [(1, 1, "width"), (2, 3, "height")] {
        let dim = |w, h| if axis == 1 { (w, h) } else { (h, w) };
        let (w, h) = dim(120., 16.);
        let cap = [vec![axis, 4], number(2, 50.), vec![0]].concat();
        let floor = [vec![axis, 5, 1], number(2, 50.)].concat();
        let card = |length, run: Option<Bytes>| {
            block(
                &[length, px(3 - axis, 16.), color([255, 0, 0]), vec![40, 1]]
                    .into_iter()
                    .chain(run)
                    .collect::<Vec<_>>(),
            )
        };
        let change = || policy(field, 1000., "linear");
        let check = |t: &mut Tree, edge: f32| {
            t.refresh(w, h, 1.).unwrap();
            let s = t.seal().unwrap();
            s.size_frame.observe(Instant::now());
            assert!(!t.motion_active());
            let pixels = s.rasterize().unwrap();
            for i in 0..120 {
                let (x, y) = dim(i as f32, 3.);
                let (id, ink) = if (i as f32) < edge {
                    (2, [255, 0, 0, 255])
                } else {
                    (3, [0, 0, 255, 255])
                };
                assert_eq!(pixels.as_chunks::<4>().0[(y * w + x) as usize], ink);
                assert_eq!(
                    s.hits.target_at(s.viewport, x + 0.5, y + 0.5).unwrap().1,
                    id
                );
            }
        };
        for bound in [cap, floor] {
            let wire = upload(&[
                node(
                    1,
                    shape,
                    block(&[px(axis, 120.), px(3 - axis, 16.)]),
                    &[2, 3],
                ),
                node(2, 4, card(bound.clone(), None), &[]),
                node(
                    3,
                    4,
                    block(&[
                        vec![axis, 0],
                        px(3 - axis, 16.),
                        color([0, 0, 255]),
                        vec![40, 1],
                    ]),
                    &[],
                ),
            ]);
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            let mut detached = Tree::default();
            p.apply(&wire, 1.).unwrap().install(&mut t);
            detached.upload(&wire).unwrap();
            for tree in [&mut t, &mut detached] {
                check(tree, 50.);
            }
            let mut refuse = |attrs| {
                let edit = set(2, 4, attrs);
                let reason = p.apply(&edit, 1.).err().unwrap();
                assert!(
                    reason.contains("unchanged plain")
                        || reason.contains("expected pixel length")
                        || reason.starts_with("unsupported length"),
                    "{reason}"
                );
                assert_eq!(detached.patch(&edit).unwrap_err(), reason);
                for tree in [&mut t, &mut detached] {
                    assert!(tree.encode() == wire);
                    check(tree, 50.);
                }
            };
            // Also refuse the same resolved size: only a plain unchanged
            // literal is a valid source when first attaching a pixel change.
            refuse(card(px(axis, 50.), Some(change())));
            refuse(card(px(axis, 80.), Some(change())));
            for tag in [65, 66, 67] {
                let mut rows = [block(&[px(axis, 40.)]), block(std::slice::from_ref(&bound))];
                let bounded = block(&[vec![axis, bound[1], 0, 1]]);
                let mut both = keyframes(&[bounded.clone(), bounded], 1000., "linear", &[0]);
                both[0] = tag;
                refuse(card(px(axis, 80.), Some(both)));
                for _ in 0..2 {
                    let mut keys = keyframes(&rows, 1000., "linear", &[0]);
                    keys[0] = tag;
                    refuse(card(px(axis, 80.), Some(keys)));
                    rows.reverse();
                }
            }
            let plain = set(2, 4, card(px(axis, 80.), None));
            p.apply(&plain, 1.).unwrap().install(&mut t);
            detached.patch(&plain).unwrap();
            let reverse = set(2, 4, card(bound, Some(change())));
            assert!(p.apply(&reverse, 1.).is_err());
            assert!(detached.patch(&reverse).is_err());
            for tree in [&mut t, &mut detached] {
                check(tree, 80.);
            }
            let attach = set(2, 4, card(px(axis, 80.), Some(change())));
            p.apply(&attach, 1.).unwrap().install(&mut t);
            detached.patch(&attach).unwrap();
            for tree in [&mut t, &mut detached] {
                check(tree, 80.);
            }
        }
    }
}

#[test]
fn malformed_timing_neither_starts_a_length_track_nor_interrupts_an_installed_one() {
    let run = |ms, repeat: &[u8]| {
        block(&[
            vec![1, 0],
            px(2, 20.),
            color([255, 0, 0]),
            vec![40, 1],
            keyframes(
                &[block(&[px(1, 40.)]), block(&[vec![1, 0]])],
                ms,
                "linear",
                repeat,
            ),
        ])
    };
    let times = |n: u32| [vec![2], n.to_be_bytes().to_vec()].concat();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let mut d = Tree::default();
    let start = Instant::now();
    let valid = row(run(1000., &[0]));
    p.apply(&valid, 1.).unwrap().install_at(&mut t, start);
    d.upload(&valid).unwrap();
    let first = frame(&mut t, start);
    first.size_frame.observe(start);
    t.motion_endpoints().observe(start);
    let mut reject = |bad: Bytes| {
        let wire = row(bad.clone());
        assert!(Publisher::new(0).apply(&wire, 1.).is_err());
        assert!(Tree::default().upload(&wire).is_err());
        let edit = set(2, 4, bad);
        assert!(p.apply(&edit, 1.).is_err());
        assert!(d.patch(&edit).is_err());
        assert_eq!(d.encode(), valid);
        assert_eq!(t.encode(), valid);
    };
    for repeat in [vec![0], times(2), vec![1]] {
        for ms in [
            0.,
            -1.,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::MAX,
        ] {
            reject(run(ms, &repeat));
        }
    }
    for repeat in [vec![], vec![3], vec![2, 0, 0, 1], times(0), vec![1, 0]] {
        reject(run(1000., &repeat));
    }
    for repeat in [times(1), times(2), times(u32::MAX), vec![1]] {
        let wire = row(run(1000., &repeat));
        Publisher::new(0).apply(&wire, 1.).unwrap();
        Tree::default().upload(&wire).unwrap();
    }
    verify(&first, 40);
    verify(&frame(&mut t, start + Duration::from_millis(500)), 170);
    let end = start + Duration::from_secs(1);
    let terminal = frame(&mut t, end);
    verify(&terminal, 300);
    terminal.size_frame.observe(end);
    t.motion_endpoints().observe(end);
    assert!(!t.motion_active());
}

#[test]
fn timing_and_selected_ink_preserve_the_width_source_but_selected_metrics_move_the_peer() {
    use interaction::styles::{Inbox, Selection};
    let panel = |width, alpha, ms| {
        block(&[
            px(1, width),
            px(2, 40.),
            color([255, 0, 0]),
            number(35, alpha),
            policy("width", ms, "linear"),
        ])
    };
    let label = |size, underline, selected| {
        let fields = [number(16, size), vec![47, underline]];
        let style = if selected {
            vec![state(46, &fields)]
        } else {
            fields.to_vec()
        };
        block(&[vec![text("WWWW")[2..].to_vec(), vec![40, 1]], style].concat())
    };
    let doc = |a, b| {
        upload(&[
            node(1, 1, block(&[px(1, 300.), px(2, 40.)]), &[2, 3, 4]),
            node(2, 4, a, &[]),
            node(3, 5, b, &[]),
            node(4, 4, nearby::chip(20., 20., [0, 0, 255], true), &[]),
        ])
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let mut apply =
        |t: &mut Tree, ms, wire: Bytes| p.apply(&wire, 1.).unwrap().install_at(t, at(ms));
    apply(&mut t, 0, doc(panel(40., 0.75, 1000.), label(24., 1, true)));
    let draw = |t: &mut Tree, ms| {
        t.sample_motion(at(ms));
        t.refresh(300., 40., 1.).unwrap();
        let s = t.seal().unwrap();
        s.size_frame.observe(at(ms));
        s
    };
    let initial = draw(&mut t, 0);
    let mut selection = Selection::default();
    selection
        .over
        .push(initial.hits.target_at(initial.viewport, 42., 3.).unwrap().0);
    let inbox = Inbox::default();
    inbox.post(&selection);
    assert!(inbox.collect(&mut t, false));
    apply(&mut t, 100, set(2, 4, panel(120., 0.75, 1000.)));
    draw(&mut t, 100);
    let baseline = draw(&mut t, 350);
    let before = t.layers.text.shapes;
    let edge = |t: &Tree| t.layers.frames[t.elements.ids[&4]].x;
    let old = edge(&t);
    // Both alpha and underline were present at admission. Toggle the ink
    // within that budget, without conflating workspace growth with layout.
    apply(&mut t, 350, set(2, 4, panel(120., 0.5, 2000.)));
    for (ms, size, underline, width) in [
        (350, 24., 0, 60.),
        (350, 24., 1, 60.),
        (350, 25., 1, 60.),
        (600, 25., 1, 80.),
        (1100, 25., 1, 120.),
    ] {
        if ms == 350 {
            apply(&mut t, ms, set(3, 5, label(size, underline, true)));
            inbox.collect(&mut t, true);
        }
        let s = draw(&mut t, ms);
        let mut plain = Tree::default();
        plain
            .upload(&doc(
                panel(width, 0.5, 2000.),
                label(size, underline, false),
            ))
            .unwrap();
        plain.refresh(300., 40., 1.).unwrap();
        assert!(s.rasterize().unwrap() == plain.seal().unwrap().rasterize().unwrap());
        assert_eq!(edge(&t), edge(&plain));
        let (_, id, x, y) = s.hits.target_at(s.viewport, edge(&t) + 2., 3.).unwrap();
        assert_eq!((id, x, y), (4, 2., 3.));
        if size == 24. {
            assert!(s.rasterize().unwrap() != baseline.rasterize().unwrap());
            assert_eq!(edge(&t), old);
            assert_paint_only(&t);
        } else {
            assert!(edge(&t) > old);
        }
        assert_eq!(t.layers.text.shapes, before + usize::from(size == 25.));
        assert_eq!(t.motion_active(), ms < 1100);
    }
}
