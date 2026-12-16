use super::*;
mod public_hover;

fn owner(fields: &[Bytes]) -> Bytes {
    block(
        &[
            &[px(1, 40.), px(2, 20.), color([255, 0, 0]), vec![40, 1]][..],
            fields,
        ]
        .concat(),
    )
}
fn scene(attrs: Bytes) -> Bytes {
    upload(&[
        node(1, 1, block(&[px(1, 160.), px(2, 90.)]), &[2, 3]),
        node(2, 4, attrs, &[4]),
        node(
            3,
            4,
            block(&[px(1, 12.), px(2, 15.), color([0, 0, 255]), vec![40, 1]]),
            &[],
        ),
        node(
            4,
            4,
            block(&[px(1, 12.), px(2, 9.), color([0, 255, 0]), vec![40, 1]]),
            &[],
        ),
    ])
}
fn hit(s: &paint::Scene, x: f32, y: f32) -> Option<(u64, f64, f64)> {
    s.hits
        .target_at(s.viewport, x, y)
        .map(|(_, id, x, y)| (id, x, y))
}

#[test]
fn painted_controls_keep_their_local_picks_and_ink_when_a_slider_value_changes() {
    painted_controls(ControlPaint::Solid);
}

#[test]
fn gradients_and_shadows_follow_control_transforms_without_changing_slider_travel() {
    painted_controls(ControlPaint::Material);
}

#[test]
fn a_slider_value_edit_during_entrance_preserves_the_capture_and_installed_handoff() {
    painted_controls(ControlPaint::Entrance);
}

#[test]
fn control_paint_changes_preserve_slider_operands_and_installed_local_picks() {
    painted_controls(ControlPaint::Change);
}

#[test]
fn changing_a_control_pose_does_not_restart_the_regular_ink_clock() {
    painted_controls(ControlPaint::Paired);
}

#[test]
fn a_paired_gradient_can_grow_without_replacing_the_slider_step() {
    painted_controls(ControlPaint::PairedGradient);
}

enum ControlPaint {
    Solid,
    Entrance,
    Material,
    Change,
    Paired,
    PairedGradient,
}

fn painted_controls(mode: ControlPaint) {
    use interaction::styles;
    let enter = matches!(mode, ControlPaint::Entrance);
    let paired = matches!(mode, ControlPaint::Paired | ControlPaint::PairedGradient);
    let change = paired || matches!(mode, ControlPaint::Change);
    let fields = |step: u8, mask| {
        let u = f64::from(step) / 4.;
        let material = matches!(mode, ControlPaint::Material);
        let ink = match mode {
            ControlPaint::Change => 80,
            // Regular ink finishes halfway through the pose change.
            ControlPaint::Paired | ControlPaint::PairedGradient => 80 * step.min(2),
            _ => 40 * step,
        };
        let bg = if mask & 4 != 0 {
            color([0, 0, 200])
        } else if mask & 1 != 0 {
            color([200, 80, 0])
        } else if matches!(mode, ControlPaint::PairedGradient) && step > 0 {
            let ramp = materials::gradient(&[[ink, 0, 200, 255], [0, ink, 200, 255]], 90.);
            [&[12, 0][..], &ramp[1..]].concat()
        } else if material {
            let mut ramp = materials::gradient(&[[ink, 0, 200, 255], [0, 200, ink, 255]], 90. * u);
            ramp[0] = 12;
            ramp.insert(1, 0);
            ramp
        } else {
            color([ink, 0, 200])
        };
        let font = if mask & 2 != 0 {
            vec![17, 0, 30, 220, 0]
        } else if material {
            let mut ramp = materials::gradient(&[[30, ink, 0, 255], [ink, 20, 255, 255]], 45.);
            ramp[0] = 17;
            ramp
        } else {
            vec![17, 0, 30, ink, 0]
        };
        [
            bg,
            font,
            number(31, 16. * u),
            number(32, 4. * u),
            number(33, 90. * u),
            number(34, 1. - 0.5 * u),
            number(
                35,
                if change && mask & 4 != 0 {
                    0.25
                } else {
                    1. - 0.5 * u
                },
            ),
        ]
        .into_iter()
        .chain(material.then(|| materials::shadow(4. * u, 2., [0, 0, 0, 120])))
        .collect::<Vec<_>>()
    };
    let animated = [
        keyframes(
            &[block(&fields(0, 0)), block(&fields(4, 0))],
            100.,
            "linear",
            &[0],
        ),
        state(46, &[color([200, 80, 0])]),
        state(59, &[vec![17, 0, 30, 220, 0]]),
        if change {
            state(60, &[color([0, 0, 200]), number(35, 0.25)])
        } else {
            state(60, &[color([0, 0, 200])])
        },
    ];
    let changed = |step| {
        let timing = sidebar::policies(&[
            ("move_x", 100., "linear"),
            ("move_y", 100., "linear"),
            ("rotate", 100., "linear"),
            ("scale", 100., "linear"),
            ("alpha", 100., "linear"),
        ]);
        let target = fields(step, 0);
        let ink = if paired {
            vec![keyframes(
                &[block(&fields(0, 0)[..2]), block(&fields(4, 0)[..2])],
                50.,
                "linear",
                &[0],
            )]
        } else {
            target[..2].to_vec()
        };
        [&ink[..], &target[2..], &animated[1..], &[timing]].concat()
    };
    let mounted = if change {
        changed(0)
    } else if enter {
        let mut capture = keyframes(
            &[block(&fields(4, 0)), block(&fields(0, 0))],
            100.,
            "linear",
            &[0],
        );
        capture[0] = 66;
        [vec![capture], animated.to_vec()].concat()
    } else {
        animated.to_vec()
    };
    let control = |extra: &[Bytes], paint: &[Bytes]| {
        block(&[&[px(1, 80.), px(2, 40.)][..], extra, paint].concat())
    };
    let slider = |value, paint: &[Bytes]| {
        control(
            &[
                number(80, 0.),
                number(81, 100.),
                number(82, value),
                number(83, 5.),
            ],
            paint,
        )
    };
    let doc = |value, editor_paint: &[Bytes], slider_paint: &[Bytes]| {
        upload(&[
            node(1, 3, block(&[px(1, 100.), px(2, 100.)]), &[2, 3]),
            node(
                2,
                12,
                control(&[text("ab\ncd")[2..].to_vec()], editor_paint),
                &[],
            ),
            node(3, 13, slider(value, slider_paint), &[4, 5, 6]),
            node(4, 4, block(&[px(2, 4.), color([70; 3])]), &[]),
            node(5, 4, block(&[px(2, 4.), color([140; 3])]), &[]),
            node(6, 4, block(&[px(1, 12.), px(2, 12.), color([250; 3])]), &[]),
        ])
    };
    let at = Instant::now();
    for headroom in [0, 80] {
        let mut p = Publisher::new(headroom);
        let mut t = Tree::for_session(headroom);
        p.apply(&doc(24., &mounted, &mounted), 1.)
            .unwrap()
            .install_at(&mut t, at);
        if change {
            t.refresh(100., 100., 1.).unwrap();
            t.seal().unwrap().size_frame.observe(at);
            t.motion_endpoints().observe(at);
            let goal = changed(4);
            p.apply(&super::at(doc(24., &goal, &goal), 1), 1.)
                .unwrap()
                .install_at(&mut t, at);
        } else {
            present_initial(&mut t, at, 100., 100., 1.);
        }
        let [editor, slider_key] = [2, 3].map(|id| {
            let k = t.elements.ids[&id];
            Attachment(k, t.elements.slots[k].attachment)
        });
        let styles = styles::Inbox::default();
        let samples = if enter {
            // Prepare the release at 100ms, install at 150ms. The last sample
            // is halfway through the successor, not at its terminal key.
            [(0, 4, 0), (25, 3, 1), (50, 2, 3), (100, 0, 7), (200, 2, 0)]
        } else {
            [(0, 0, 0), (25, 1, 1), (50, 2, 3), (75, 3, 7), (100, 4, 0)]
        };
        let pins = samples.map(|(ms, step, mask)| {
            let time = at + Duration::from_millis(ms);
            let value = if ms < 50 { 25. } else { 75. };
            if ms == 50 {
                let goal = if change {
                    changed(4)
                } else {
                    animated.to_vec()
                };
                p.apply(&set(3, 13, slider(74., &goal)), 1.)
                    .unwrap()
                    .install_at(&mut t, time);
            }
            let mut active = styles::Selection::default();
            if mask & 1 != 0 {
                active.over.push(editor);
            }
            active.focus = (mask & 2 != 0).then_some(editor);
            active.down = (mask & 4 != 0).then_some(editor);
            styles.post(&active);
            styles.collect(&mut t, false);
            t.sample_motion(time);
            t.refresh(100., 100., 1.).unwrap();
            let mut plain = Tree::for_session(0);
            let reference = doc(value, &fields(step, mask), &fields(step, 0));
            Publisher::new(0)
                .apply(&reference, 1.)
                .unwrap()
                .install(&mut plain);
            plain.refresh(100., 100., 1.).unwrap();
            let frame = t.seal().unwrap();
            if change {
                frame.size_frame.observe(time);
                t.motion_endpoints().observe(time);
            }
            if enter && ms == 100 {
                t.motion_endpoints()
                    .observe(at + Duration::from_millis(150));
                assert!(t.motion_active());
            }
            (frame, plain.seal().unwrap())
        });
        if change {
            assert!(!t.motion_active());
            for invalid in [
                vec![
                    number(31, 65_537.),
                    sidebar::policy("move_x", 100., "linear"),
                ],
                vec![
                    number(35, 0.5),
                    sidebar::policies(&[("width", 100., "linear"), ("alpha", 100., "linear")]),
                ],
                vec![
                    number(33, 90.),
                    sidebar::policy("rotate", 100., "linear"),
                    animated[0].clone(),
                ],
                vec![
                    number(35, 0.5),
                    sidebar::policy("alpha", 100., "linear"),
                    keyframes(
                        &[0., 4.].map(|x| {
                            block(&[materials::shadow(x, 2., [0, 0, 0, 120]), number(4, x)])
                        }),
                        100.,
                        "linear",
                        &[0],
                    ),
                ],
            ] {
                assert!(p.apply(&set(3, 13, slider(75., &invalid)), 1.).is_err());
                assert!(Tree::default().upload(&doc(75., &[], &invalid)).is_err());
            }
        }
        if matches!(mode, ControlPaint::Material) {
            // Paint admission is not permission to resize a Slider, assign it
            // glyph metrics or exceed the control's transform envelope.
            for extra in [px(1, 42.), number(16, 12.), number(31, 65_537.)] {
                let row = block(&[materials::shadow(1., 2., [0, 0, 0, 120]), extra]);
                let bad = keyframes(&[row.clone(), row], 100., "linear", &[0]);
                assert!(
                    p.apply(&set(3, 13, slider(75., std::slice::from_ref(&bad))), 1.)
                        .is_err()
                );
                assert!(Tree::default().upload(&doc(75., &[], &[bad])).is_err());
            }
        }
        for (i, (frame, expected)) in pins.into_iter().enumerate() {
            assert!(
                frame.rasterize().unwrap() == expected.rasterize().unwrap(),
                "step {i}"
            );
            assert_eq!(
                frame
                    .navigation
                    .as_ref()
                    .unwrap()
                    .slider(slider_key)
                    .unwrap()
                    .1,
                [6., 68.]
            );
            let pick = |s: &paint::Scene, x, y| {
                s.hits
                    .listener_at(s.viewport, x, y)
                    .map(|h| (h.id, h.local))
            };
            for x in (0..100).step_by(3) {
                for y in (0..100).step_by(3) {
                    let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
                    assert_eq!(
                        pick(&frame, x, y),
                        pick(&expected, x, y),
                        "step {i} at {x},{y}"
                    );
                }
            }
        }
    }
}

#[test]
fn one_sample_composes_all_fields_like_one_direct_edit_even_when_rows_are_reordered() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for rotation in [33, 79] {
        let fields = |u| {
            [
                number(31, 20. * u),
                number(32, 12. * u),
                number(rotation, 90. * u),
                number(34, 1. - 2. * u),
                number(35, 1. - u),
            ]
        };
        let frames = |reverse| {
            [0., 1.].map(|u| {
                let mut f = fields(u);
                if reverse == (u == 0.) {
                    f.reverse();
                }
                block(&f)
            })
        };
        let spec = |reverse| owner(&[keyframes(&frames(reverse), 100., "linear", &[0])]);
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        p.apply(&scene(spec(false)), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let mut control = Tree::for_session(0);
        let mut direct = Publisher::new(0);
        direct
            .apply(&scene(owner(&fields(0.))), 1.)
            .unwrap()
            .install(&mut control);
        for (ms, u) in [
            (0, 0.),
            (25, 0.25),
            (50, 0.5),
            (75, 0.75),
            (100, 1.),
            (250, 1.),
        ] {
            // Same declaration with opposite physical field order. An edit at an
            // already sampled time cannot reset the clock or lose one component.
            if ms == 50 {
                p.apply(&set(2, 4, spec(true)), 1.)
                    .unwrap()
                    .install_at(&mut t, at(ms));
            }
            t.sample_motion(at(ms));
            direct
                .apply(&set(2, 4, owner(&fields(u))), 1.)
                .unwrap()
                .install(&mut control);
            for tree in [&mut t, &mut control] {
                tree.refresh(160., 90., 1.).unwrap();
            }
            let peer = |t: &Tree| t.layers.frames[t.elements.ids[&3]];
            assert_eq!(peer(&t), peer(&control));
            let a = t.seal().unwrap();
            let b = control.seal().unwrap();
            let mut fresh = Tree::for_session(0);
            Publisher::new(0)
                .apply(&scene(owner(&fields(u))), 1.)
                .unwrap()
                .install(&mut fresh);
            fresh.refresh(160., 90., 1.).unwrap();
            let fresh = fresh.seal().unwrap();
            assert!(b.rasterize().unwrap() == fresh.rasterize().unwrap());
            assert!(
                a.rasterize().unwrap() == b.rasterize().unwrap(),
                "tag {rotation}, {ms}ms"
            );
            for x in (0..100).step_by(2) {
                for y in (0..70).step_by(2) {
                    assert_eq!(
                        hit(&a, x as f32, y as f32),
                        hit(&b, x as f32, y as f32),
                        "tag {rotation}, {ms}ms at {x},{y}"
                    );
                }
            }
            t.motion_endpoints().observe(at(ms));
            assert_eq!(t.motion_active(), ms < 100);
        }
        // Removing the policy must restore the base even if its attrs equal frame zero.
        p.apply(&set(2, 4, owner(&fields(0.))), 1.)
            .unwrap()
            .install(&mut t);
        t.refresh(160., 90., 1.).unwrap();
        let a = t.seal().unwrap();
        assert_eq!(hit(&a, 2., 2.), Some((4, 2., 2.)));
    }
}

fn twins(spec: Bytes, width: f64) -> Bytes {
    upload(&[
        node(
            1,
            1,
            block(&[px(1, width), px(2, 10.), number(4, 10.)]),
            &[2, 3],
        ),
        node(
            2,
            4,
            block(&[
                px(1, 10.),
                px(2, 10.),
                color([255, 0, 0]),
                vec![40, 1],
                spec,
            ]),
            &[],
        ),
        node(
            3,
            4,
            block(&[px(1, 10.), px(2, 10.), color([0, 0, 255])]),
            &[],
        ),
    ])
}
#[test]
fn loop_move_and_finite_alpha_follow_reference_phase_without_affecting_the_next_sibling() {
    let start = Instant::now();
    for (tag, to, width, repeat) in [(31, 10., 50, &[1][..]), (35, 1., 40, &[0][..])] {
        let mut t = Tree::for_session(0);
        Publisher::new(0)
            .apply(
                &twins(
                    scalar_spec(tag, &[0., to], 100., "linear", repeat),
                    width as f64,
                ),
                1.,
            )
            .unwrap()
            .install_at(&mut t, start);
        for ms in [0, 50, 100, 150, 250] {
            let at = start + Duration::from_millis(ms);
            t.sample_motion(at);
            t.refresh(width as f32, 10., 1.).unwrap();
            let s = t.seal().unwrap();
            let data = s.rasterize().unwrap();
            let pixel = |x: usize| &data[(5 * width + x) * 4..(5 * width + x + 1) * 4];
            assert_eq!(pixel(25), [0, 0, 255, 255]);
            if tag == 31 {
                let x = if ms % 100 == 0 { 0 } else { 5 };
                assert_eq!(hit(&s, x as f32 + 2., 5.), Some((2, 2., 5.)));
                assert_eq!(pixel(x + 2), [255, 0, 0, 255]);
            } else {
                assert_eq!(hit(&s, 5., 5.), Some((2, 5., 5.)));
                let alpha = match ms {
                    0 => 0,
                    50 => 128,
                    _ => 255,
                };
                assert_eq!(pixel(5), [alpha, 0, 0, alpha]);
            }
            t.motion_endpoints().observe(at);
            assert_eq!(t.motion_active(), tag == 31 || ms < 100);
        }
    }
    let mut t = Tree::for_session(0);
    Publisher::new(0)
        .apply(
            &twins(scalar_spec(31, &[0., 10.], 100., "linear", &[0]), 50.),
            1.,
        )
        .unwrap()
        .install_at(&mut t, start);
    present_initial(&mut t, start, 50., 10., 1.);
    t.sample_motion(start + Duration::from_millis(100));
    t.refresh(50., 10., 1.).unwrap();
    let data = t.seal().unwrap().rasterize().unwrap();
    let pixel = |x: usize| &data[(250 + x) * 4..(251 + x) * 4];
    assert_eq!(pixel(15), [255, 0, 0, 255]);
    assert_eq!(pixel(25), [0, 0, 255, 255]);
    assert_eq!(pixel(35), [0, 0, 0, 0]);
}

#[test]
fn every_dormant_transform_is_checked_before_live_or_detached_replacement() {
    let f = |pairs: &[(u8, f64)]| {
        block(
            &pairs
                .iter()
                .map(|&(tag, v)| number(tag, v))
                .collect::<Vec<_>>(),
        )
    };
    let valid = f(&[(31, 0.), (34, 1.)]);
    let spec = |a, b| keyframes(&[a, b], 100., "linear", &[0]);
    let base = scene(owner(&[]));
    let mut t = Tree::default();
    t.upload(&base).unwrap();
    let previous = t.encode();
    let mut p = Publisher::new(0);
    p.apply(&base, 1.).unwrap();
    for next in [
        f(&[(31, 4.), (34, f64::MAX)]),
        f(&[(31, f64::NAN), (34, 1.)]),
        f(&[(31, 4.), (31, 2.)]),
        f(&[(32, 3.), (34, 2.)]),
    ] {
        let bad = set(2, 4, owner(&[spec(valid.clone(), next)]));
        assert!(t.patch(&bad).is_err());
        assert!(p.apply(&bad, 1.).is_err());
        assert_eq!(t.encode(), previous);
    }
    let big = owner(&[spec(f(&[(32, 0.)]), f(&[(32, -1e38)]))]);
    let wire = scene(big.clone());
    let patch = set(2, 4, big);
    assert!(p.apply(&patch, 4.).err().unwrap().contains("scaled length"));
    assert!(
        Tree::default()
            .upload_scaled(&wire, 4.)
            .unwrap_err()
            .contains("scaled length")
    );
    p.apply(&patch, 1.).unwrap();
    t.patch(&patch).unwrap();
}

#[test]
fn a_paint_track_on_a_fill_content_owner_uses_the_current_layout_offer_and_scale() {
    let attrs = |extra: &[Bytes]| {
        block(
            &[
                &[vec![1, 0], vec![2, 1], color([255, 0, 0]), vec![40, 1]][..],
                extra,
            ]
            .concat(),
        )
    };
    let declaration = |extra: &[Bytes]| {
        upload(&[
            node(1, 1, block(&[vec![1, 0], vec![2, 0]]), &[2, 3]),
            node(2, 4, attrs(extra), &[4]),
            node(
                3,
                4,
                block(&[px(1, 16.), px(2, 16.), color([0, 0, 255])]),
                &[],
            ),
            node(
                4,
                4,
                block(&[px(1, 12.), px(2, 10.), color([0, 255, 0])]),
                &[],
            ),
        ])
    };
    let spec = scalar_spec(32, &[0., 20.], 100., "linear", &[0]);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    Publisher::new(0)
        .apply(&declaration(&[spec]), 1.)
        .unwrap()
        .install_at(&mut t, start);
    present_initial(&mut t, start, 80., 100., 1.);
    for (ms, width, scale, dy) in [
        (0, 80., 1., 0.),
        (25, 80., 1., 5.),
        (50, 150., 2., 10.),
        (75, 90., 1., 15.),
    ] {
        t.sample_motion(start + Duration::from_millis(ms));
        t.refresh(width, 100., scale).unwrap();
        let live = t.seal().unwrap();
        let mut fresh = Tree::for_session(0);
        Publisher::new(0)
            .apply(&declaration(&[number(32, dy)]), scale)
            .unwrap()
            .install(&mut fresh);
        fresh.refresh(width, 100., scale).unwrap();
        let fresh = fresh.seal().unwrap();
        assert!(live.rasterize().unwrap() == fresh.rasterize().unwrap());
        let x = width - 17. * scale;
        let y = dy as f32 * scale + 3.;
        assert_eq!(hit(&live, x, y), hit(&fresh, x, y));
        assert_eq!(hit(&live, x, y).unwrap().0, 2);
    }
}

#[test]
fn a_child_starting_outside_the_scroll_clip_moves_into_its_pixels_and_hit_window() {
    let bytes = upload(&[
        node(
            1,
            3,
            block(&[px(1, 100.), px(2, 50.), color([0, 0, 0]), vec![7, 1]]),
            &[2, 3],
        ),
        node(2, 4, block(&[px(1, 20.), px(2, 80.)]), &[]),
        node(
            3,
            4,
            block(&[
                px(1, 20.),
                px(2, 10.),
                color([0, 255, 0]),
                vec![40, 1],
                scalar_spec(32, &[0., -40., 0.], 200., "linear", &[0]),
            ]),
            &[],
        ),
    ]);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    Publisher::new(0)
        .apply_at(&bytes, 1., Some(50.))
        .unwrap()
        .install_at(&mut t, start);
    present_initial(&mut t, start, 100., 50., 1.);
    for (ms, visible) in [(0, false), (100, true), (200, false)] {
        t.sample_motion(start + Duration::from_millis(ms));
        t.refresh(100., 50., 1.).unwrap();
        let s = t.seal().unwrap();
        let data = s.rasterize().unwrap();
        let n = 4 * (45 * 100 + 5);
        assert_eq!(
            &data[n..n + 4],
            if visible {
                &[0, 255, 0, 255]
            } else {
                &[0, 0, 0, 255]
            }
        );
        if visible {
            assert_eq!(hit(&s, 5., 45.), Some((3, 5., 5.)));
        } else {
            assert!(hit(&s, 5., 45.).is_none_or(|(id, _, _)| id != 3));
        }
    }
}

#[test]
fn a_warmed_alpha_row_edit_does_not_replay_stale_ink() {
    let attrs = |alpha| {
        block(&[
            px(1, 180.),
            px(2, 48.),
            color([248, 250, 252]),
            number(35, alpha),
        ])
    };
    let doc = |alpha| {
        upload(&[
            node(1, 1, attrs(alpha), &[2, 3]),
            node(2, 5, text("One"), &[]),
            node(3, 5, text("Two"), &[]),
        ])
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&doc(0.42), 1.).unwrap().install(&mut t);
    let frame = |t: &mut Tree| {
        t.refresh(800., 600., 1.).unwrap();
        t.seal().unwrap().rasterize().unwrap()
    };
    let initial = frame(&mut t);
    assert!(initial == frame(&mut t));
    p.apply(&set(1, 1, attrs(0.72)), 1.)
        .unwrap()
        .install(&mut t);
    let next = frame(&mut t);
    let mut fresh = Tree::for_session(0);
    Publisher::new(0)
        .apply(&doc(0.72), 1.)
        .unwrap()
        .install(&mut fresh);
    assert!(next == frame(&mut fresh));
    assert!(initial != next);
}

#[test]
fn moving_text_by_twelve_updates_the_installed_registry() {
    let attrs = |dx| {
        block(&[
            text("Hello")[2..].to_vec(),
            number(16, 16.),
            vec![40, 1],
            number(31, dx),
        ])
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(
        &upload(&[node(1, 3, block(&[]), &[2]), node(2, 5, attrs(0.), &[])]),
        1.,
    )
    .unwrap()
    .install(&mut t);
    t.refresh(800., 600., 1.).unwrap();
    let old = t.seal().unwrap();
    p.apply(&set(2, 5, attrs(12.)), 1.).unwrap().install(&mut t);
    t.refresh(800., 600., 1.).unwrap();
    let new = t.seal().unwrap();
    assert_eq!(hit(&old, 2., 4.), Some((2, 2., 4.)));
    assert_eq!(hit(&new, 2., 4.), None);
    assert_eq!(hit(&new, 14., 4.), Some((2, 2., 4.)));
}

#[test]
fn a_rounded_alpha_plateau_does_not_dirty_layout_or_acknowledge_the_end_early() {
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    Publisher::new(0)
        .apply(
            &scene(owner(&[scalar_spec(
                35,
                &[1., 0.999],
                100.,
                "linear",
                &[0],
            )])),
            1.,
        )
        .unwrap()
        .install_at(&mut t, start);
    t.refresh(160., 90., 1.).unwrap();
    let first = t.seal().unwrap();
    t.motion_endpoints().observe(start);
    for ms in [50, 100] {
        assert!(!t.sample_motion(at(ms)));
        t.refresh(160., 90., 1.).unwrap();
        assert!(t.layers.trace.is_empty());
        let s = t.seal().unwrap();
        assert!(s.rasterize().unwrap() == first.rasterize().unwrap());
        assert!(t.motion_active());
        t.motion_endpoints().observe(at(ms));
        assert_eq!(t.motion_active(), ms < 100);
    }
}

#[test]
fn a_stationary_point_beyond_the_host_stays_highlighted_until_the_target_wraps() {
    use crate::tree::{interaction::styles, tests::nearby::mounted};
    let target = block(&[
        px(2, 82.),
        vec![5, 1],
        vec![6, 1],
        vec![40, 1],
        color([70, 96, 148]),
        state(46, &[color([96, 132, 188])]),
        keyframes(
            &[
                block(&[px(1, 96.), number(31, -16.)]),
                block(&[px(1, 156.), number(31, 26.)]),
            ],
            1400.,
            "ease_in_out",
            &[1],
        ),
    ]);
    let wire = upload(&[
        mounted(
            node(1, 4, block(&[px(1, 128.), px(2, 82.)]), &[]),
            &[(6, 2)],
        ),
        node(2, 4, target, &[]),
    ]);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let at = Instant::now();
    p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
    present_initial(&mut t, at, 180., 82., 1.);
    let styles = styles::Inbox::default();
    let mut entered = None;
    for ms in (0..=1400).step_by(25) {
        t.sample_motion(at + Duration::from_millis(ms));
        t.refresh(180., 82., 1.).unwrap();
        let s = t.seal().unwrap();
        let hit = s.hits.target_at(s.viewport, 130., 41.);
        if let Some((a, 2, ..)) = hit {
            if entered.is_none() {
                assert!((500..=700).contains(&ms), "{ms}");
                let mut sel = styles::Selection::default();
                sel.over.push(a);
                styles.post(&sel);
                styles.collect(&mut t, false);
                entered = Some(ms);
            }
            t.refresh(180., 82., 1.).unwrap();
            let px = t.seal().unwrap().rasterize().unwrap();
            let i = (180 * 41 + 130) * 4;
            assert_eq!(&px[i..i + 4], [96, 132, 188, 255]);
        } else if entered.is_some() {
            assert_eq!(ms, 1400);
        }
    }
    assert!(entered.is_some());
}

#[test]
fn layout_and_paint_transforms_conflict_but_only_layout_moves_the_peer() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for (layout, paint, field, from, to, occupied) in [
        (78, 34, "scale", 1., 2., 60.),
        (79, 33, "rotate", 0., 180., 20.),
    ] {
        let regular = |tag| scalar_spec(tag, &[from, to], 1000., "linear", &[0]);
        for tag in [layout, paint] {
            let wire = scene(owner(&[regular(tag)]));
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(0);
            p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
            present_initial(&mut t, start, 160., 90., 1.);
            let accepted = t.encode();
            // Competing writes cannot replace the mounted clock. Also try a
            // second row which alone introduces the conflicting field.
            let change = sidebar::policy(field, 500., "linear");
            let late = keyframes(
                &[
                    block(&[number(35, 1.)]),
                    block(&[number(35, 0.5), number(layout, to)]),
                ],
                1000.,
                "linear",
                &[0],
            );
            for run in [regular(layout), regular(paint), late] {
                let mut fields = [run, number(paint, to), change.clone()];
                for _ in 0..2 {
                    assert!(p.apply(&set(2, 4, owner(&fields)), 1.).is_err());
                    fields.reverse();
                }
            }
            assert!(t.encode() == accepted);
            t.sample_motion(at(500));
            t.refresh(160., 90., 1.).unwrap();
            let x = if tag == layout { occupied } else { 40. };
            assert_eq!(t.layers.frames[t.elements.ids[&3]].x, x);
            let half = t.seal().unwrap();
            assert_eq!(hit(&half, x + 2., 3.), Some((3, 2., 3.)));
            let mut plain = Tree::default();
            plain
                .upload(&scene(owner(&[number(tag, (from + to) / 2.)])))
                .unwrap();
            plain.refresh(160., 90., 1.).unwrap();
            let cold = plain.seal().unwrap();
            assert!(half.rasterize().unwrap() == cold.rasterize().unwrap());
            for y in (1..61).step_by(3) {
                for x in 0..76 {
                    assert_eq!(
                        hit(&half, x as f32, y as f32),
                        hit(&cold, x as f32, y as f32)
                    );
                }
            }
            t.sample_motion(at(1000));
            t.refresh(160., 90., 1.).unwrap();
            let _end = t.seal().unwrap();
            t.motion_endpoints().observe(at(1000));
            assert!(!t.motion_active());
        }
    }
}

#[test]
fn a_cross_edit_transform_handoff_jumps_to_the_authored_first_key() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for (layout, paint, base, peak, first) in [(78, 34, 1., 2., 0.5), (79, 33, 0., 90., 30.)] {
        for (opening, regular) in [(layout, paint), (paint, layout)] {
            let card = |a| block(&[px(1, 40.), px(2, 20.), color([255, 0, 0]), vec![40, 1], a]);
            let doc = |a| {
                upload(&[
                    node(1, 1, block(&[px(1, 160.), px(2, 90.)]), &[2, 3]),
                    node(2, 4, card(a), &[]),
                    node(
                        3,
                        4,
                        block(&[px(1, 12.), px(2, 10.), color([0, 0, 255]), vec![40, 1]]),
                        &[],
                    ),
                ])
            };
            let mut entrance = scalar_spec(opening, &[base, peak], 1000., "linear", &[0]);
            entrance[0] = 66;
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(&doc(entrance), 1.)
                .unwrap()
                .install_at(&mut t, start);
            let show = |t: &mut Tree, ms, tag, value, install| {
                let s =
                    super::disjoint::ordinary_pose(t, at(ms), doc(number(tag, value)), [160., 90.]);
                if install {
                    s.size_frame.observe(at(ms));
                    t.motion_endpoints().observe(at(ms));
                }
                s
            };
            show(&mut t, 0, opening, base, true);
            show(&mut t, 250, opening, base + (peak - base) * 0.25, true);
            let next = scalar_spec(regular, &[first, peak], 1000., "linear", &[0]);
            p.apply(&set(2, 4, card(next)), 1.)
                .unwrap()
                .install_at(&mut t, at(250));
            let pin = show(&mut t, 750, opening, base + (peak - base) * 0.75, true);
            let old = pin.rasterize().unwrap();
            show(&mut t, 1000, regular, first, false);
            assert!(t.motion_active());
            show(&mut t, 1250, regular, first, true);
            assert!(t.motion_active());
            show(&mut t, 1750, regular, (first + peak) / 2., true);
            show(&mut t, 2250, regular, peak, true);
            assert!(!t.motion_active());
            assert!(old == pin.rasterize().unwrap());
        }
    }
}

#[test]
fn a_shared_fill_drops_layout_scale_at_its_own_paint_handoff() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let card = |attrs: Vec<Bytes>| {
        block(&[&[px(2, 20.), color([255, 0, 0]), vec![40, 1]][..], &attrs].concat())
    };
    let doc = |red, blue: Vec<Bytes>| {
        upload(&[
            node(1, 1, block(&[px(1, 600.), px(2, 50.)]), &[2, 3]),
            node(2, 4, card(red), &[]),
            node(
                3,
                4,
                block(&[&[px(2, 10.), color([0, 0, 255]), vec![40, 1]][..], &blue].concat()),
                &[],
            ),
        ])
    };
    let fill = || vec![1, 0];
    let mut opening = keyframes(
        &[
            block(&[number(78, 1.), px(1, 40.)]),
            block(&[fill(), number(78, 2.)]),
        ],
        1000.,
        "linear",
        &[0],
    );
    opening[0] = 66;
    let peer = keyframes(
        &[block(&[px(1, 40.)]), block(&[fill()])],
        2000.,
        "linear",
        &[0],
    );
    let wire = doc(vec![fill(), opening], vec![fill(), peer]);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
    let show = |t: &mut Tree, ms, red, layout, paint, blue, install| {
        let plain = doc(
            vec![
                px(1, red / layout),
                if layout == 1. {
                    number(34, paint)
                } else {
                    number(78, layout)
                },
            ],
            vec![px(1, blue)],
        );
        let s = super::disjoint::ordinary_pose(t, at(ms), plain, [600., 50.]);
        if install {
            s.size_frame.observe(at(ms));
            t.motion_endpoints().observe(at(ms));
        }
        s
    };
    show(&mut t, 0, 40., 1., 1., 40., true);
    show(&mut t, 250, 105., 1.25, 1., 72.5, true);
    let next = scalar_spec(34, &[1., 0.5], 1000., "linear", &[0]);
    p.apply(&set(2, 4, card(vec![fill(), next])), 1.)
        .unwrap()
        .install_at(&mut t, at(250));
    let prior = show(&mut t, 750, 235., 1.75, 1., 137.5, true);
    let ink = prior.rasterize().unwrap();
    show(&mut t, 1000, 300., 1., 1., 170., false);
    assert!(t.motion_active());
    show(&mut t, 1250, 300., 1., 1., 202.5, true);
    assert!(t.motion_active());
    show(&mut t, 1750, 300., 1., 0.75, 267.5, true);
    show(&mut t, 2000, 300., 1., 0.625, 300., true);
    assert!(t.motion_active());
    show(&mut t, 2250, 300., 1., 0.5, 300., true);
    assert!(!t.motion_active());
    assert!(ink == prior.rasterize().unwrap());
}
