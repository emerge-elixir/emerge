use super::*;
use crate::tree::motion::Property;
use std::time::{Duration, Instant};
pub(super) mod accordion;
pub(super) mod adjacent;
mod disjoint;
mod enter;
mod exit;
pub(super) mod feedback;
mod labels;
pub(super) mod literal_peer;
pub(super) mod materials;
mod nested_demand;
mod ordinary_endpoints;
mod paint_peer;
pub(super) mod pixel_goal;
mod pixels;
mod repeats;
mod reveal;
mod sampled_layout;
pub(super) mod sidebar;
mod transforms;
pub(super) mod viewport;
mod withdraw;
mod wrapped;
// Display progress is explicit in the fixed-clock tests, just as on the backend.
fn present_initial(t: &mut Tree, at: Instant, w: f32, h: f32, scale: f32) {
    t.refresh(w, h, scale).unwrap();
    let _scene = t.seal().unwrap();
    t.motion_endpoints().observe(at);
}
fn tree(start: Instant, extra: &[Bytes]) -> Tree {
    let mut t = Tree::for_session(0);
    let a = block(
        &[
            &[px(1, 8.), px(2, 8.), color([255, 0, 0]), vec![40, 1]][..],
            extra,
        ]
        .concat(),
    );
    let wire = upload(&[
        node(1, 1, block(&[px(1, 96.), px(2, 12.)]), &[2]),
        node(2, 4, a, &[]),
    ]);
    Publisher::new(0)
        .apply(&wire, 1.)
        .unwrap()
        .install_at(&mut t, start);
    t.refresh(96., 12., 1.).unwrap();
    t
}
#[test]
fn absolute_samples_move_pixels_and_hits_together_without_an_authored_revision() {
    let start = Instant::now();
    let mut t = tree(start, &[scalar_spec(31, &[0., 48.], 48., "linear", &[0])]);
    let key = t.elements.ids[&2];
    let version = t
        .elements
        .attrs
        .version
        .as_ref()
        .unwrap()
        .get(key)
        .unwrap()
        .clone();
    let installed = t.seal().unwrap();
    t.motion_endpoints().observe(start);
    for ms in [16, 16, 48] {
        t.sample_motion(start + Duration::from_millis(ms));
        t.refresh(96., 12., 1.).unwrap();
        let next = t.seal().unwrap();
        assert!(std::sync::Arc::ptr_eq(
            &version,
            t.elements.attrs.version.as_ref().unwrap().get(key).unwrap()
        ));
        assert!(!t.layers.trace.iter().any(|&(p, _, _)| p == Measure));
        let x = ms as usize;
        assert_eq!(
            &next.rasterize().unwrap()[4 * x..4 * x + 4],
            &[255, 0, 0, 255]
        );
        assert!(
            next.hits
                .target_at(next.viewport, x as f32 + 1., 2.)
                .is_some()
        );
        assert!(
            installed
                .hits
                .target_at(installed.viewport, x as f32 + 1., 2.)
                .is_none()
        );
    }
    let lost = t.motion_endpoints();
    drop(lost);
    assert!(t.motion_active());
    let observed = t.motion_endpoints();
    let at = start + Duration::from_millis(60);
    observed.observe(at);
    observed.observe(at + Duration::from_secs(1));
    assert!(!t.motion_active());
}
#[test]
fn an_unsampled_frame_cannot_acknowledge_either_endpoint() {
    let start = Instant::now();
    let mut t = tree(start, &[]);
    let key = t.elements.ids[&2];
    t.linear(key, Property::Width(12., 32.), start, Duration::ZERO, true);
    t.motion_endpoints().observe(start); // An authored frame, before the first sample.
    assert!(t.sample_motion(start));
    t.refresh(96., 12., 1.).unwrap();
    assert_eq!(t.layers.frames[key].width, 12.);
    assert!(!t.sample_motion(start + Duration::from_secs(1)));
    let first = t.motion_endpoints();
    first.observe(start);
    assert!(t.motion_active());
    assert!(t.sample_motion(start));
    t.refresh(96., 12., 1.).unwrap();
    assert_eq!(t.layers.frames[key].width, 32.);
    first.observe(start);
    assert!(t.motion_active());
    t.motion_endpoints().observe(start);
    assert!(!t.motion_active());
}
#[test]
fn first_pose_anchors_only_at_progress_and_width_not_background_reads_measure() {
    let start = Instant::now();
    for (property, layout) in [
        (Property::Width(8., 32.), true),
        (
            Property::Background([255, 0, 0, 255], [0, 0, 255, 255]),
            false,
        ),
    ] {
        let mut t = tree(start, &[]);
        let key = t.elements.ids[&2];
        t.linear(key, property, start, Duration::from_millis(24), true);
        t.sample_motion(start);
        t.refresh(96., 12., 1.).unwrap();
        let first = t.motion_endpoints();
        assert!(!t.sample_motion(start + Duration::from_secs(1)));
        first.observe(start + Duration::from_secs(2));
        first.observe(start + Duration::from_secs(3));
        t.sample_motion(start + Duration::from_millis(2012));
        t.refresh(96., 12., 1.).unwrap();
        assert_eq!(t.layers.trace.iter().any(|&(p, _, _)| p == Measure), layout);
        if layout {
            assert_eq!(t.layers.frames[key].width, 20.);
        } else {
            assert_eq!(t.elements.attrs[key].background, Some(0x800080ff));
        }
    }
}

pub(super) fn scalar_spec(tag: u8, degrees: &[f64], ms: f64, curve: &str, repeat: &[u8]) -> Bytes {
    keyframes(
        &degrees
            .iter()
            .map(|&d| block(&[number(tag, d)]))
            .collect::<Vec<_>>(),
        ms,
        curve,
        repeat,
    )
}
pub(super) fn keyframes(rows: &[Bytes], ms: f64, curve: &str, repeat: &[u8]) -> Bytes {
    let body: Bytes = (rows.len() as u16)
        .to_be_bytes()
        .into_iter()
        .chain(rows.iter().flat_map(|frame| {
            (frame.len() as u32)
                .to_be_bytes()
                .into_iter()
                .chain(frame.iter().copied())
        }))
        .chain(ms.to_be_bytes())
        .chain((curve.len() as u16).to_be_bytes())
        .chain(curve.bytes())
        .chain(repeat.iter().copied())
        .collect();
    [65].into_iter()
        .chain((body.len() as u32).to_be_bytes())
        .chain(body)
        .collect()
}
fn rotor(field: Bytes) -> Bytes {
    block(&[
        px(1, 100.),
        px(2, 40.),
        field,
        color([255, 0, 0]),
        vec![40, 1],
    ])
}
fn rotation_row(field: Bytes) -> Bytes {
    upload(&[
        node(1, 1, block(&[]), &[2, 3]),
        node(2, 4, rotor(field), &[]),
        node(
            3,
            4,
            block(&[px(1, 12.), px(2, 8.), color([0, 0, 255]), vec![40, 1]]),
            &[],
        ),
    ])
}
#[test]
fn rotating_child_matches_direct_edit_in_pixels_peer_slot_and_local_hits() {
    let start = Instant::now();
    for tag in [33, 79] {
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        let spec = scalar_spec(tag, &[0., 90.], 100., "linear", &[0]);
        p.apply(&rotation_row(spec.clone()), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let mut control = Tree::for_session(0);
        let mut direct = Publisher::new(0);
        direct
            .apply(&rotation_row(number(tag, 0.)), 1.)
            .unwrap()
            .install(&mut control);
        for (ms, d) in [(0, 0.), (50, 45.), (75, 67.5), (100, 90.), (500, 90.)] {
            let at = start + Duration::from_millis(ms);
            if ms == 75 {
                // Replace the block (but not the spec) without restarting.
                let a = block(&[
                    color([255, 0, 0]),
                    px(2, 40.),
                    spec.clone(),
                    vec![40, 1],
                    px(1, 100.),
                ]);
                p.apply(&set(2, 4, a), 1.).unwrap().install_at(&mut t, at);
            }
            t.sample_motion(at);
            direct
                .apply(&set(2, 4, rotor(number(tag, d))), 1.)
                .unwrap()
                .install(&mut control);
            for tree in [&mut t, &mut control] {
                tree.refresh(300., 300., 1.).unwrap();
            }
            let peer = |t: &Tree| t.layers.frames[t.elements.ids[&3]].x;
            assert_eq!(peer(&t), peer(&control));
            if ms == 50 {
                let k = t.elements.ids[&2];
                let diagonal = 140. * std::f32::consts::FRAC_1_SQRT_2;
                let frame = t.layers.frames[k];
                let local = t.layers.paint[k].frame;
                let (w, h) = if tag == 79 {
                    (diagonal, diagonal)
                } else {
                    (100., 40.)
                };
                assert!((frame.width - w).abs() < 0.001 && (frame.height - h).abs() < 0.001);
                assert_eq!((local.width, local.height), (100., 40.));
                assert!((peer(&t) - w).abs() < 0.001);
            }
            let a = t.seal().unwrap();
            let b = control.seal().unwrap();
            assert!(
                a.rasterize().unwrap() == b.rasterize().unwrap(),
                "tag {tag} at {ms}ms"
            );
            let hit = |s: &paint::Scene, x, y| {
                s.hits
                    .target_at(s.viewport, x, y)
                    .map(|(_, id, lx, ly)| (id, lx, ly))
            };
            for y in (0..110).step_by(4) {
                for x in (0..130).step_by(3) {
                    assert_eq!(hit(&a, x as f32, y as f32), hit(&b, x as f32, y as f32));
                }
            }
            if ms == 0 {
                t.motion_endpoints().observe(at);
            }
            if ms == 100 {
                assert!(t.motion_active());
                t.motion_endpoints().observe(at);
                assert!(!t.motion_active());
            }
        }
        p.apply(&set(2, 4, rotor(number(tag, 0.))), 1.)
            .unwrap()
            .install(&mut t);
        t.refresh(300., 300., 1.).unwrap();
        assert_eq!(t.layers.frames[t.elements.ids[&3]].x, 100.);
    }
}

#[test]
fn regular_turn_frames_follow_segment_curves_cycles_and_terminal_phase() {
    let run = |spec: Bytes, samples: &[(u64, f64, bool)]| {
        let mut t = Tree::for_session(0);
        let start = Instant::now();
        Publisher::new(0)
            .apply(&rotation_row(spec), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let k = t.elements.ids[&2];
        present_initial(&mut t, start, 300., 300., 1.);
        for &(ms, angle, active) in samples {
            let at = start + Duration::from_millis(ms);
            t.sample_motion(at);
            assert!(
                (f64::from(t.elements.attrs[k].pose.degrees) - angle).abs() < 0.0001,
                "{ms}ms"
            );
            t.motion_endpoints().observe(at);
            assert_eq!(t.motion_active(), active);
        }
    };
    for (name, u) in [
        ("linear", 0.25),
        ("ease_in", 0.015625),
        ("ease_out", 0.578125),
        ("ease_in_out", 0.0625),
    ] {
        run(
            scalar_spec(33, &[-12., 12., -28.], 800., name, &[0]),
            &[
                (0, -12., true),
                (100, -12. + 24. * u, true),
                (400, 12., true),
                (500, 12. - 40. * u, true),
                (800, -28., false),
            ],
        );
    }
    let spec = |repeat: &[u8]| scalar_spec(33, &[0., 30., 60., 90.], 900., "linear", repeat);
    run(
        spec(&[0]),
        &[
            (0, 0., true),
            (300, 30., true),
            (899, 89.9, true),
            (900, 90., false),
            (10000, 90., false),
        ],
    );
    run(
        spec(&[2, 0, 0, 0, 2]),
        &[(900, 0., true), (1800, 90., false)],
    );
    run(
        spec(&[1]),
        &[(1800, 0., true), (900 * 864000 + 150, 15., true)],
    );
}

#[test]
fn refused_turn_edits_leave_the_accepted_run_and_one_shot_pose_alone() {
    let spec = scalar_spec(79, &[0., 90.], 100., "linear", &[0]);
    let wire = rotation_row(spec.clone());
    let start = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
    present_initial(&mut t, start, 300., 300., 1.);
    let mut detached = Tree::default();
    detached.upload(&wire).unwrap();
    let accepted = detached.encode();
    let bad = |angles: &[f64], ms, curve, repeat: &[u8]| {
        rotor(scalar_spec(79, angles, ms, curve, repeat))
    };
    let mut truncated = spec.clone();
    truncated.pop();
    let mut mixed = spec.clone();
    mixed[5 + 2 + 15 + 6] = 33;
    let mut trailing = spec.clone();
    let n = trailing.len() - 5;
    trailing[1..5].copy_from_slice(&((n + 1) as u32).to_be_bytes());
    trailing.push(0);
    for raw in [
        bad(&[0.], 100., "linear", &[0]),
        bad(&[0., f64::NAN], 100., "linear", &[0]),
        bad(&[0., 90.], 0., "linear", &[0]),
        bad(&[0., 90.], f64::MAX, "linear", &[1]),
        bad(&[0., 90.], 100., "unknown", &[0]),
        bad(&[0., 90.], 100., "linear", &[2, 0, 0, 0, 0]),
        rotor(truncated),
        rotor(mixed),
        rotor(trailing),
        block(&[px(1, 100.), px(2, 40.), spec.clone(), spec.clone()]),
        block(&[px(1, 100.), px(2, 40.), spec.clone(), number(33, 0.)]),
        block(&[
            px(1, 100.),
            px(2, 40.),
            spec.clone(),
            state(46, &[number(33, 10.)]),
        ]),
        block(&[px(1, 100.), spec]),
    ] {
        use super::attribute_table::{record, table};
        for full in [
            upload(&[node(1, 4, raw.clone(), &[])]),
            table(0, 1, &[(4, raw.clone())], &[record(1, 0, 4, &[])]),
        ] {
            assert!(Tree::default().upload(&full).is_err());
            assert!(Publisher::new(0).apply(&full, 1.).is_err());
        }
        for invalid in [
            set(2, 4, raw.clone()),
            table(2, 2, &[(4, raw)], &[record(2, 0, 4, &[])]),
        ] {
            assert!(detached.patch(&invalid).is_err());
            assert!(p.apply(&invalid, 1.).is_err());
            assert_eq!(detached.encode(), accepted);
        }
    }
    t.sample_motion(start + Duration::from_millis(50));
    assert_eq!(t.elements.attrs[t.elements.ids[&2]].pose.degrees, 45.);
    assert_eq!(
        detached.elements.attrs[detached.elements.ids[&2]]
            .pose
            .degrees,
        0.
    );
}

#[test]
fn five_rotation_scenes_keep_their_own_hit_geometry_through_blocked_completion_and_remount() {
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = Instant::now();
    let wire = rotation_row(scalar_spec(79, &[0., 90.], 100., "linear", &[0]));
    p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
    let hit = |s: &paint::Scene| {
        s.hits
            .target_at(s.viewport, 48., 18.)
            .map(|(_, id, x, y)| (id, x, y))
    };
    let pins: Vec<_> = [0, 20, 40, 60, 80]
        .map(|ms| {
            t.sample_motion(start + Duration::from_millis(ms));
            t.layout(300., 300., 1.).unwrap();
            assert!(t.collect_if_available());
            let scene = t.seal().unwrap();
            if ms == 0 {
                t.motion_endpoints().observe(start);
            }
            let pixels = scene.rasterize().unwrap();
            let local = hit(&scene);
            (scene, pixels, local, t.motion_endpoints())
        })
        .into_iter()
        .collect();
    let end = start + Duration::from_millis(100);
    t.sample_motion(end);
    t.layout(300., 300., 1.).unwrap();
    assert!(!t.collect_if_available());
    for (scene, pixels, local, receipt) in &pins {
        receipt.observe(end);
        assert!(scene.rasterize().unwrap() == *pixels);
        assert_eq!(hit(scene), *local);
    }
    assert!(t.motion_active());
    drop(pins);
    assert!(t.collect_if_available());
    let retired = t.seal().unwrap();
    let receipt = t.motion_endpoints();
    let removed = order(1, 1, &[]);
    p.apply(&removed, 1.).unwrap().install_at(&mut t, end);
    p.apply(&at(wire, 1), 1.).unwrap().install_at(&mut t, end);
    present_initial(&mut t, end, 300., 300., 1.);
    receipt.observe(end);
    assert!(t.motion_active());
    t.sample_motion(end + Duration::from_millis(50));
    t.refresh(300., 300., 1.).unwrap();
    assert_eq!(t.elements.attrs[t.elements.ids[&2]].pose.degrees, 45.);
    assert_eq!(hit(&retired), None);
}

#[test]
fn sharing_a_turn_definition_does_not_share_the_mount_clock_on_workspace_growth() {
    use super::attribute_table::{record, table};
    let defs = [
        (1, block(&[])),
        (4, rotor(scalar_spec(79, &[0., 90.], 100., "linear", &[0]))),
    ];
    let wire = |target, kids: &[u64]| {
        table(
            target,
            1,
            &defs,
            &std::iter::once(record(1, 0, 1, kids))
                .chain(kids.iter().map(|&id| record(id, 1, 4, &[])))
                .collect::<Vec<_>>(),
        )
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&wire(0, &[2]), 1.)
        .unwrap()
        .install_at(&mut t, start);
    present_initial(&mut t, start, 300., 300., 1.);
    t.sample_motion(at(25));
    t.refresh(300., 300., 1.).unwrap();
    p.apply(&wire(1, &[2, 3]), 1.)
        .unwrap()
        .install_at(&mut t, at(50));
    for (ms, angles) in [
        (50, [45., 0.]),
        (100, [90., 45.]),
        (125, [90., 67.5]),
        (150, [90., 90.]),
    ] {
        t.sample_motion(at(ms));
        t.refresh(300., 300., 1.).unwrap();
        assert_eq!(
            [2, 3].map(|id| t.elements.attrs[t.elements.ids[&id]].pose.degrees),
            angles
        );
        t.motion_endpoints().observe(at(ms));
        assert_eq!(t.motion_active(), ms < 150);
    }
}

#[test]
fn a_regular_replacement_waits_for_its_own_displayed_zero_not_a_retired_ready_pose() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let spec = |to| scalar_spec(31, &[0., to], 100., "linear", &[0]);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&rotation_row(spec(40.)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let frame = |t: &mut Tree, time, offset: usize| {
        t.sample_motion(ms(time));
        t.refresh(300., 300., 1.).unwrap();
        let s = t.seal().unwrap();
        let x = offset + 1;
        assert_eq!(&s.rasterize().unwrap()[4 * x..4 * x + 4], &[255, 0, 0, 255]);
        assert_eq!(
            s.hits
                .target_at(s.viewport, x as f32, 2.)
                .map(|(_, i, u, v)| (i, u, v)),
            Some((2, 1., 2.))
        );
        s
    };
    let pin = frame(&mut t, 1000, 0);
    let stale = t.motion_endpoints();
    p.apply(&set(2, 4, rotor(spec(80.))), 1.)
        .unwrap()
        .install_at(&mut t, ms(1001));
    stale.observe(ms(1001));
    frame(&mut t, 2000, 0);
    t.motion_endpoints().observe(ms(2000));
    frame(&mut t, 2050, 40);
    let done = frame(&mut t, 2150, 80);
    drop(t.motion_endpoints());
    assert!(t.motion_active());
    assert_ne!(pin.rasterize().unwrap(), done.rasterize().unwrap());
    t.motion_endpoints().observe(ms(2200));
    assert!(!t.motion_active());
}
