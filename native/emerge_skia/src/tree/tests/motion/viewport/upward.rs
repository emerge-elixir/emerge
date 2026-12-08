use super::*;

fn child_run(axis: u8, n: f64, d: f64, curve: &str) -> Bytes {
    block(&[
        px(3 - axis, 10.),
        color([255, 0, 0]),
        vec![40, 1],
        keyframes(
            &[block(&[px(axis, n)]), block(&[vec![axis, 0]])],
            d,
            curve,
            &[1],
        ),
    ])
}
fn parent(axis: u8, n: f64, d: f64, curve: &str) -> Bytes {
    block(&[
        px(axis, 200.),
        px(3 - axis, 10.),
        color([0, 255, 0]),
        vec![40, 1],
        keyframes(
            &[block(&[px(axis, n)]), block(&[vec![axis, 1]])],
            d,
            curve,
            &[0],
        ),
    ])
}
pub(in crate::tree::tests) fn doc(
    axis: u8,
    order: [u64; 2],
    d: f64,
    c: f64,
    curves: [&str; 2],
) -> Bytes {
    upload(&[
        node(
            1,
            if axis == 1 { 1 } else { 3 },
            parent(axis, 200., d, curves[0]),
            &order,
        ),
        node(2, 4, child_run(axis, 40., c, curves[1]), &[]),
        node(
            3,
            4,
            block(&[
                vec![axis, 0],
                px(3 - axis, 10.),
                color([0, 0, 255]),
                vec![40, 1],
            ]),
            &[],
        ),
    ])
}
fn check(
    t: &mut Tree,
    axis: u8,
    reverse: bool,
    at: Instant,
    scale: f32,
    sizes: [f32; 3],
) -> paint::Scene {
    let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
    let (w, h) = xy(240. * scale, 10. * scale);
    t.sample_motion(at);
    t.refresh(w, h, scale).unwrap();
    let s = t.seal().unwrap();
    let starts = if reverse {
        [0., sizes[2], 0.]
    } else {
        [0., 0., sizes[1]]
    };
    for (i, (x, n)) in starts.into_iter().zip(sizes).enumerate() {
        let f = t.layers.frames[t.elements.ids[&(1 + i as u64)]];
        assert!(
            (xy(f.x, f.y).0 / scale - x).abs() < 0.001
                && (xy(f.width, f.height).0 / scale - n).abs() < 0.001,
            "{axis} {reverse} {i} {f:?} expected ({x},{n}), {sizes:?}"
        );
    }
    let pixels = s.rasterize().unwrap();
    for i in 0..(240. * scale) as u32 {
        let v = i as f32 + 0.5;
        let u = v / scale;
        let (x, y) = xy(v, 2.);
        if starts
            .iter()
            .zip(sizes)
            .any(|(a, b)| ((u - a) * scale).abs() < 0.51 || ((u - a - b) * scale).abs() < 0.51)
        {
            continue;
        }
        let id = if u >= sizes[0] {
            None
        } else if (starts[1]..starts[1] + sizes[1]).contains(&u) {
            Some(2)
        } else if (starts[2]..starts[2] + sizes[2]).contains(&u) {
            Some(3)
        } else {
            Some(1)
        };
        let off = 4 * (w as usize * y as usize + x as usize);
        assert_eq!(
            &pixels[off..off + 4],
            match id {
                Some(2) => [255, 0, 0, 255],
                Some(3) => [0, 0, 255, 255],
                Some(1) => [0, 255, 0, 255],
                _ => [0; 4],
            }
        );
        let got = s.hits.target_at(s.viewport, x, y);
        assert_eq!(got.map(|v| v.1), id);
        if let Some((_, id, xx, yy)) = got {
            assert!(
                ((if axis == 1 { xx } else { yy }) - (u - starts[id as usize - 1]) as f64).abs()
                    < 0.001
            );
        }
    }
    s
}
#[test]
fn a_content_parent_releases_to_the_frozen_fill_child_without_releasing_its_clock() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for axis in [1, 2] {
        for order in [[2, 3], [3, 2]] {
            for scale in [0.5, 1., 2.] {
                let mut t = Tree::for_session(0);
                let mut p = Publisher::new(0);
                p.apply(&doc(axis, order, 1000., 2000., ["linear"; 2]), scale)
                    .unwrap()
                    .install_at(&mut t, at);
                let frame = |t: &mut Tree, n, sz| check(t, axis, order[0] == 3, ms(n), scale, sz);
                let pin = frame(&mut t, 0, [200., 40., 160.]);
                let old = pin.rasterize().unwrap();
                t.motion_endpoints().observe(at);
                drop(frame(&mut t, 500, [127.5, 55., 36.25]));
                drop(frame(&mut t, 1000, [140. / 3., 140. / 3., 0.]));
                t.motion_endpoints().observe(ms(1000));
                drop(frame(&mut t, 1500, [70. / 3., 70. / 3., 0.]));
                drop(frame(&mut t, 2000, [40., 40., 0.]));
                drop(frame(&mut t, 2500, [30., 30., 0.]));
                assert_eq!(pin.rasterize().unwrap(), old);
            }
        }
    }
}

#[test]
fn a_sparse_opportunity_schedule_preserves_the_distinct_visible_and_reserved_child_charges() {
    use super::super::attribute_table::{record, table};
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    for axis in [1, 2] {
        for rev in [false, true] {
            let order = if rev { [3, 2] } else { [2, 3] };
            for scenario in 0..5 {
                let mut p = Publisher::new(0);
                let mut t = Tree::for_session(0);
                let curves = if scenario == 4 {
                    ["ease_in", "ease_out"]
                } else {
                    ["linear"; 2]
                };
                let d = if scenario == 0 { 400. } else { 2000. };
                p.apply(&doc(axis, order, 1000., d, curves), 1.)
                    .unwrap()
                    .install_at(&mut t, at);
                let sizes = match scenario {
                    0 => [
                        [169.375, 77.5, 68.90625],
                        [138.75, 38.671875, 45.703125],
                        [118.46875, 37.34375, 25.5125],
                        [82.96797, 27.185938, 6.167774],
                        [20., 20., 0.],
                    ],
                    1 => [
                        [161.875, 47.5, 85.78125],
                        [124.64285, 49.285713, 36.25],
                        [109.57142, 80., 11.828567],
                        [91.947495, 62.574284, 4.8779445],
                        [26.671413, 26.671413, 0.],
                    ],
                    2 => [
                        [161.875, 47.5, 85.78125],
                        [124.64285, 49.285713, 36.25],
                        [140., 48.0625, 87.20833],
                        [123.20242, 50.412945, 55.71069],
                        [95.152374, 50.304745, 19.583935],
                    ],
                    3 => [
                        [161.875, 47.5, 85.78125],
                        [124.64285, 49.285713, 36.25],
                        [109.57142, 48.0625, 22.711899],
                        [85.45497, 45.260906, 8.112413],
                        [38.371365, 38.371365, 0.],
                    ],
                    _ => [
                        [197.80945, 59.804688, 135.84843],
                        [184.20667, 73.653366, 96.234245],
                        [172.95868, 74.80874, 74.9137],
                        [146.3208, 72.76043, 38.350502],
                        [58.015617, 58.015617, 0.],
                    ],
                };
                let first = check(&mut t, axis, rev, ms(0), 1., [200., 40., 160.]);
                t.motion_endpoints().observe(at);
                for (m, sz) in [250, 500, 600, 750, 1000].into_iter().zip(sizes) {
                    if m == 600 && (scenario == 1 || scenario == 2) {
                        let (id, k, b, kids) = if scenario == 1 {
                            (2, 4, child_run(axis, 80., 500., "linear"), &[][..])
                        } else {
                            (
                                1,
                                if axis == 1 { 1 } else { 3 },
                                parent(axis, 140., 800., "linear"),
                                &order[..],
                            )
                        };
                        let update = table(id, id, &[(k, b)], &[record(id, 0, k, kids)]);
                        p.apply(&update, 1.).unwrap().install_at(&mut t, ms(m));
                    }
                    let scale = if scenario == 3 && m >= 600 { 2. } else { 1. };
                    drop(check(&mut t, axis, rev, ms(m), scale, sz));
                    t.motion_endpoints().observe(ms(m));
                }
                assert!(first.hits.target_at(first.viewport, 1., 1.).is_some());
            }
        }
    }
}
#[test]
fn delayed_content_releases_at_the_actual_child_for_all_curves_and_scales() {
    let start = Instant::now();
    let ms = |m| start + Duration::from_millis(m);
    for (curve, expected) in [
        ("linear", [140. / 3., 45., 40., 38., 18.]),
        ("ease_in", [45.13889, 46.728214, 40., 39.995, 33.345]),
        ("ease_out", [24.76852, 19.072502, 40., 34.295, 3.6450005]),
        ("ease_in_out", [37.333332, 35.346, 40., 39.98, 14.58]),
    ] {
        for axis in [1, 2] {
            for scale in [0.5, 1., 2.] {
                for (deadline, n) in [1000, 1100, 2000, 2100, 2_001_100]
                    .into_iter()
                    .zip(expected)
                {
                    let mut t = Tree::for_session(0);
                    let mut p = Publisher::new(0);
                    let d = if deadline >= 2000 { 2000. } else { 1000. };
                    p.apply(&doc(axis, [2, 3], d, 2000., [curve; 2]), scale)
                        .unwrap()
                        .install_at(&mut t, start);
                    let pulse = |t: &mut Tree, m| {
                        t.sample_motion(ms(m));
                        t.refresh(240. * scale, 240. * scale, scale).unwrap();
                        drop(t.seal().unwrap());
                    };
                    pulse(&mut t, 0);
                    t.motion_endpoints().observe(start);
                    pulse(&mut t, 500);
                    if deadline >= 2000 {
                        pulse(&mut t, 1750);
                    }
                    let s = check(&mut t, axis, false, ms(deadline), scale, [n, n, 0.]);
                    t.motion_endpoints().observe(ms(deadline));
                    assert!(t.motion_active());
                    drop(s);
                }
            }
        }
    }
}

#[test]
fn a_foreign_child_reservation_tracks_each_sampling_opportunity_not_the_screen_width() {
    let at = Instant::now();
    for axis in [1, 2] {
        for hz in [30u64, 60, 120] {
            let mut t = Tree::for_session(0);
            Publisher::new(0)
                .apply(&doc(axis, [3, 2], 1000., 2000., ["linear"; 2]), 1.)
                .unwrap()
                .install_at(&mut t, at);
            drop(check(&mut t, axis, true, at, 1., [200., 40., 160.]));
            t.motion_endpoints().observe(at);
            let mut visible = 40.;
            let mut debit = 40.;
            let mut goal = 100.;
            let mut nominal = 100.;
            let mut last = 0.;
            let mut demand = 40.;
            for i in 1..=hz {
                let us = 1_000_000 * i / hz;
                let x = us as f64 / 1e6;
                let y = x / 2.;
                let prior = 200. + (demand - 200.) * x;
                let remaining = (y - last) / (1. - last);
                visible += (goal - visible) * remaining;
                debit += (nominal - debit) * remaining;
                demand = visible;
                let root = 200. + (demand - 200.) * x;
                let peer = (root - debit).max(0.) * (1. - x);
                drop(check(
                    &mut t,
                    axis,
                    true,
                    at + Duration::from_micros(us),
                    1.,
                    [root as f32, visible as f32, peer as f32],
                ));
                last = y;
                nominal = prior / 2.;
                goal = nominal * (1. - x);
            }
        }
    }
}
#[test]
fn only_the_shown_run_starts_a_replaced_upward_loop_and_a_rejected_peer_cannot_steal_it() {
    let epoch = Instant::now();
    let at = |ms| epoch + Duration::from_millis(ms);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let axis = 1;
    p.apply(&doc(axis, [2, 3], 1000., 2000., ["linear"; 2]), 1.)
        .unwrap()
        .install_at(&mut t, epoch);
    let first = check(&mut t, axis, false, epoch, 1., [200., 40., 160.]);
    t.motion_endpoints().observe(epoch);
    drop(check(&mut t, axis, false, at(500), 1., [127.5, 55., 36.25]));
    p.apply(&set(2, 4, child_run(axis, 80., 500., "linear")), 1.)
        .unwrap()
        .install_at(&mut t, at(600));
    // Freeze the old parent trajectory at .6; 200 + (55 - 200)*.6 = 113.
    let before = check(&mut t, axis, false, at(600), 1., [113., 80., 13.2]);
    drop(before);
    let installed = check(&mut t, axis, false, at(700), 1., [104.75, 80., 7.425]);
    t.motion_endpoints().observe(at(700));
    assert!(
        p.apply(&set(3, 4, child_run(axis, 80., 500., "linear")), 1.)
            .is_err()
    );
    // The new loop is 20% through its cycle at .8, not 40%. Its last
    // visible goal was 104.75/2*.3 while its reservation goal was 104.75/2.
    let child = 80. + (104.75 / 2. * 0.3 - 80.) * 0.2;
    let charge = 80. + (104.75 / 2. - 80.) * 0.2;
    let room = 113. + (child - 113.) * 0.5;
    drop(check(
        &mut t,
        axis,
        false,
        at(800),
        1.,
        [room, child, (room - charge) * 0.2],
    ));
    // At .8 the child saw the old 96.5 root, not the new room. Miss the
    // parent's terminal presentation: the child keeps its own .7 start.
    let end = child + (96.5 * 0.5 * 0.2 - child) * 0.5;
    drop(check(&mut t, axis, false, at(1000), 1., [end, end, 0.]));
    drop(check(
        &mut t,
        axis,
        false,
        at(1100),
        1.,
        [end * 0.5, end * 0.5, 0.],
    ));
    t.motion_endpoints().observe(at(1100));
    assert!(t.motion_active());
    drop(check(&mut t, axis, false, at(1200), 1., [80., 80., 0.]));
    assert_eq!(
        installed
            .hits
            .target_at(installed.viewport, 85., 2.)
            .unwrap()
            .1,
        3
    );
    assert_eq!(first.hits.target_at(first.viewport, 85., 2.).unwrap().1, 3);
}
#[test]
fn withdrawing_a_forecast_does_not_restart_the_other_owner_or_forget_its_distinct_debit() {
    let epoch = Instant::now();
    let at = |ms| epoch + Duration::from_millis(ms);
    for axis in [1, 2] {
        for (withdraw, fixed) in [(1, 300.), (1, 60.), (2, 80.)] {
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(&doc(axis, [2, 3], 1000., 2000., ["linear"; 2]), 1.)
                .unwrap()
                .install_at(&mut t, epoch);
            drop(check(&mut t, axis, false, epoch, 1., [200., 40., 160.]));
            t.motion_endpoints().observe(epoch);
            drop(check(&mut t, axis, false, at(500), 1., [127.5, 55., 36.25]));
            let (kind, width, rgb, trace) = if fixed == 60. {
                (
                    if axis == 1 { 1 } else { 3 },
                    fixed,
                    [0, 255, 0],
                    [
                        [60., 53.333332, 4.666668],
                        [60., 50.833332, 7.3809547],
                        [60., 46.666664, 11.904762],
                        [60., 38.333332, 20.952381],
                        [60., 40., 20.],
                    ],
                )
            } else if withdraw == 1 {
                (
                    if axis == 1 { 1 } else { 3 },
                    300.,
                    [0, 255, 0],
                    [
                        [300., 53.333332, 244.66667],
                        [300., 63.690475, 234.5238],
                        [300., 80.952385, 217.61905],
                        [300., 115.4762, 183.80952],
                        [300., 40., 260.],
                    ],
                )
            } else {
                (
                    4,
                    80.,
                    [255, 0, 0],
                    [
                        [113., 80., 13.2],
                        [100.625, 80., 5.15625],
                        [80., 80., 0.],
                        [80., 80., 0.],
                        [80., 80., 0.],
                    ],
                )
            };
            p.apply(
                &set(
                    withdraw,
                    kind,
                    block(&[px(axis, width), px(3 - axis, 10.), color(rgb), vec![40, 1]]),
                ),
                1.,
            )
            .unwrap()
            .install_at(&mut t, at(600));
            for (ts, sizes) in [600, 750, 1000, 1500, 2000].into_iter().zip(trace) {
                drop(check(&mut t, axis, false, at(ts), 1., sizes));
                t.motion_endpoints().observe(at(ts));
            }
            assert_eq!(t.motion_active(), withdraw == 1);
        }
    }
}
mod unary;

mod several;
