use super::*;

fn weight(axis: u8, w: f64) -> Bytes {
    [vec![axis, 3], w.to_be_bytes().to_vec()].concat()
}
fn participant(from: Bytes, to: Bytes, period: f64, curve: &str, count: u8, ink: [u8; 3]) -> Bytes {
    block(&[
        px(3 - to[0], 8.),
        to.clone(),
        color(ink),
        vec![40, 1],
        keyframes(
            &[block(&[from]), block(&[to])],
            period,
            curve,
            &[2, 0, 0, 0, count],
        ),
    ])
}
const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];
fn pair(axis: u8, a: Bytes, b: Bytes, order: [u64; 2]) -> Bytes {
    upload(&[
        node(
            1,
            if axis == 1 { 1 } else { 3 },
            block(&[px(axis, 600.), px(3 - axis, 8.)]),
            &order,
        ),
        node(2, 4, a, &[]),
        node(3, 4, b, &[]),
    ])
}
fn start(doc: &[u8], scale: f32, at: Instant) -> (Publisher, Tree) {
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(doc, scale).unwrap().install_at(&mut t, at);
    (p, t)
}
fn orient<T>(axis: u8, main: T, cross: T) -> (T, T) {
    if axis == 1 {
        (main, cross)
    } else {
        (cross, main)
    }
}
// Expected lengths and local hits are logical; the sealed viewport/ink are in device pixels.
fn step(
    t: &mut Tree,
    now: Instant,
    axis: u8,
    room: f32,
    scale: f32,
    expected: &[f32],
) -> paint::Scene {
    t.sample_motion(now);
    let (w, h) = orient(axis, room * scale, 8. * scale);
    t.refresh(w, h, scale).unwrap();
    let s = t.seal().unwrap();
    for (id, &len) in (2..).zip(expected) {
        let f = t.layers.frames[t.elements.ids[&id]];
        assert!(
            (orient(axis, f.width, f.height).0 / scale - len).abs() < 0.001,
            "{id}: {f:?} expected {len}"
        );
    }
    s
}

#[test]
fn a_fill_repeat_reads_the_continuing_charge_at_the_first_sample_of_its_cycle() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for axis in [1, 2] {
        let doc = pair(
            axis,
            participant(weight(axis, 1.), weight(axis, 3.), 1000., "linear", 3, RED),
            participant(px(axis, 40.), vec![axis, 0], 3000., "linear", 1, BLUE),
            [3, 2],
        );
        for (reset, first, mid, other) in [
            (1000, 523.3333, 486.66666, 76.66667),
            (1200, 502.8, 483., 84.),
            (1500, 477.5, 477.5, 95.),
        ] {
            let (_p, mut t) = start(&doc, 1., at);
            let frame = |t: &mut Tree, n, a: f32, b: f32| {
                let s = step(t, ms(n), axis, 600., 1., &[a, b]);
                let (w, _) = orient(axis, 600, 8);
                let rgba = s.rasterize().unwrap();
                let pos = b.ceil() + 1.;
                let (x, y) = orient(axis, pos, 2.);
                let offset = 4 * (y as usize * w + x as usize);
                assert_eq!(&rgba[offset..offset + 4], &[255, 0, 0, 255]);
                let (_, id, u, v) = s.hits.target_at(s.viewport, x, y).unwrap();
                assert_eq!(id, 2);
                assert!((orient(axis, u, v).0 - (pos - b) as f64).abs() < 0.001);
                if a + b < 598. {
                    let (x, y) = orient(axis, (a + b).ceil() + 1., 2.);
                    let tail = 4 * (y as usize * w + x as usize);
                    assert_eq!(&rgba[tail..tail + 4], &[0; 4]);
                    assert!(s.hits.target_at(s.viewport, x, y).is_none());
                }
                t.motion_endpoints().observe(ms(n));
                s
            };
            let groups = shapes::FillShares::take_endpoint_groups;
            groups();
            let pin = frame(&mut t, 0, 560., 40.);
            assert_eq!(groups(), 1);
            let saved = pin.rasterize().unwrap();
            frame(&mut t, 500, 505., 58.333336);
            assert_eq!(groups(), 0);
            frame(&mut t, reset, first, other);
            assert_eq!(groups(), 1);
            frame(&mut t, 1500, mid, 95.);
            assert_eq!(groups(), 0);
            frame(&mut t, 2000, 486.66666, 113.333336);
            assert_eq!(groups(), 1);
            frame(&mut t, 3000, 450., 150.);
            assert!(!t.motion_active());
            assert_eq!(pin.rasterize().unwrap(), saved);
        }
    }
}

#[test]
fn repeating_fill_peers_share_coincident_starts_but_freeze_distinct_intervals_before_solving() {
    let at = Instant::now();
    // The last two schedules have the same declarations, but only the last
    // jumps across *both* distinct boundaries without seeing either one.
    for (period, schedule) in [
        (
            1000.,
            &[
                (500, 300., 300.),
                (1000, 150., 450.),
                (1500, 300., 300.),
                (2000, 450., 150.),
            ][..],
        ),
        (
            1300.,
            &[
                (500, 300., 334.6154),
                (1000, 380.76923, 219.23076),
                (1300, 401.53845, 198.46155),
                (1500, 415.3846, 191.00592),
                (2000, 427.63312, 172.36687),
                (2600, 441.05325, 150.),
            ][..],
        ),
        (
            1300.,
            &[
                (500, 300., 334.6154),
                (1500, 300., 327.69232),
                (2000, 353.07693, 246.92307),
                (2600, 411.23077, 150.),
            ][..],
        ),
    ] {
        for order in [[2, 3], [3, 2]] {
            let doc = pair(
                1,
                participant(weight(1, 1.), weight(1, 3.), 1000., "linear", 3, RED),
                participant(weight(1, 3.), vec![1, 0], period, "linear", 2, BLUE),
                order,
            );
            let (_p, mut t) = start(&doc, 2., at);
            present_initial(&mut t, at, 1200., 16., 2.);
            for &(ms, a, b) in schedule {
                let now = at + Duration::from_millis(ms);
                step(&mut t, now, 1, 600., 2., &[a, b]);
                t.motion_endpoints().observe(now);
            }
        }
    }
}

#[test]
fn a_sparse_offer_change_keeps_current_fill_intervals_and_reprices_the_next_reset() {
    use crate::tree::tests::attribute_table::{record, table};
    let at = Instant::now();
    let ms = |v| at + Duration::from_millis(v);
    let parent = |w| block(&[px(1, w), px(2, 8.)]);
    let doc = table(
        0,
        1,
        &[
            (1, parent(600.)),
            (
                4,
                participant(weight(1, 1.), weight(1, 3.), 1000., "linear", 3, RED),
            ),
            (
                4,
                participant(px(1, 40.), vec![1, 0], 3000., "linear", 1, BLUE),
            ),
        ],
        &[
            record(1, 0, 1, &[2, 3]),
            record(2, 1, 4, &[]),
            record(3, 2, 4, &[]),
        ],
    );
    let (mut p, mut t) = start(&doc, 1., at);
    let frame = |t: &mut Tree, n, widths: [f32; 2]| {
        let s = step(t, ms(n), 1, 800., 1., &widths);
        let pos = widths[0].ceil() + 4.;
        let (_, id, x, _) = s.hits.target_at(s.viewport, pos, 2.).unwrap();
        assert_eq!(id, 3);
        assert!((x - (pos - widths[0]) as f64).abs() < 0.001);
        t.motion_endpoints().observe(ms(n));
        s
    };
    frame(&mut t, 0, [560., 40.]);
    frame(&mut t, 1000, [523.3333, 76.66667]);
    let pin = frame(&mut t, 1500, [486.66666, 95.]);
    let saved = pin.rasterize().unwrap();
    p.apply(&set(1, 1, parent(800.)), 1.)
        .unwrap()
        .install_at(&mut t, ms(1500));
    frame(&mut t, 1500, [486.66666, 95.]);
    frame(&mut t, 1750, [543.3333, 112.5]);
    frame(&mut t, 2000, [670., 130.]);
    frame(&mut t, 2500, [635., 165.]);
    frame(&mut t, 3000, [600., 200.]);
    assert!(!t.motion_active());
    assert_eq!(pin.rasterize().unwrap(), saved);
}

#[test]
fn replacing_a_pixel_run_with_a_fill_repeat_waits_for_its_own_installed_zero() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let doc = pair(
        1,
        participant(px(1, 40.), vec![1, 0], 1000., "linear", 1, RED),
        participant(px(1, 40.), vec![1, 0], 3000., "linear", 1, BLUE),
        [2, 3],
    );
    let (mut p, mut t) = start(&doc, 1., at);
    let frame = |t: &mut Tree, n, widths: [f32; 2]| step(t, ms(n), 1, 600., 1., &widths);
    frame(&mut t, 0, [40., 40.]);
    t.motion_endpoints().observe(at);
    let pin = frame(&mut t, 500, [170., 83.333336]);
    frame(&mut t, 1000, [300., 126.66667]);
    let retired = t.motion_endpoints();
    p.apply(
        &set(
            2,
            4,
            participant(weight(1, 1.), weight(1, 3.), 1000., "linear", 2, RED),
        ),
        1.,
    )
    .unwrap()
    .install_at(&mut t, ms(1000));
    frame(&mut t, 1000, [473.3333, 126.66667]);
    retired.observe(ms(1100));
    frame(&mut t, 1500, [473.3333, 132.5]);
    t.motion_endpoints().observe(ms(1500));
    frame(&mut t, 2000, [461.66666, 138.33333]);
    frame(&mut t, 2500, [455.83333, 144.16667]);
    frame(&mut t, 3500, [450., 150.]);
    t.motion_endpoints().observe(ms(3500));
    assert!(!t.motion_active());
    assert_eq!(
        pin.hits
            .target_at(pin.viewport, 175., 2.)
            .map(|(_, i, x, _)| (i, x)),
        Some((3, 5.))
    );
}

#[test]
fn a_fill_restart_preserves_a_passive_cap_and_the_remaining_cubic_intervals() {
    let at = Instant::now();
    let ms = |v| at + Duration::from_millis(v);
    let cap = |v: f64| {
        block(&[
            [vec![1, 4, 0, 2], v.to_be_bytes().to_vec()].concat(),
            px(2, 8.),
            color(BLUE),
            vec![40, 1],
        ])
    };
    let doc = upload(&[
        node(1, 1, block(&[px(1, 600.), px(2, 8.)]), &[2, 3, 4]),
        node(
            2,
            4,
            participant(vec![1, 0], weight(1, 3.), 1000., "ease_out", 2, RED),
            &[],
        ),
        node(
            3,
            4,
            participant(px(1, 40.), vec![1, 0], 2000., "ease_in", 1, BLUE),
            &[],
        ),
        node(4, 4, cap(80.), &[]),
    ]);
    let (mut p, mut t) = start(&doc, 2., at);
    let frame = |t: &mut Tree, n, expected: [f32; 3]| {
        let s = step(t, ms(n), 1, 600., 2., &expected);
        let pos = (expected[0] + expected[1]) * 2. + 4.;
        let (_, id, x, _) = s.hits.target_at(s.viewport, pos, 2.).unwrap();
        assert_eq!(id, 4);
        assert!((x - 2.).abs() < 0.001);
        t.motion_endpoints().observe(ms(n));
    };
    frame(&mut t, 0, [480., 40., 80.]);
    frame(&mut t, 500, [401.25, 41.40625, 80.]);
    frame(&mut t, 1000, [468.75, 51.25, 80.]);
    frame(&mut t, 1500, [399.84375, 77.96875, 80.]);
    p.apply(&set(4, 4, cap(60.)), 2.)
        .unwrap()
        .install_at(&mut t, ms(1500));
    frame(&mut t, 1500, [399.84375, 77.96875, 60.]);
    let b = 77.96875
        + (135. - 77.96875) * (0.875f32.powi(3) - 0.75f32.powi(3)) / (1. - 0.75f32.powi(3));
    frame(&mut t, 1750, [404.35547, b, 60.]);
    frame(&mut t, 2000, [405., 135., 60.]);
    assert!(!t.motion_active());
}
