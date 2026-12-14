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
// Parent: lerp(200, 40, t). The looping child's fill endpoint is half the
// current offer; the ordinary blue sibling receives exactly the residual.
fn sizes(room: f32, from: f32, phase: f32) -> [f32; 3] {
    let child = from + (room * 0.5 - from) * phase;
    [room, child, (room - child).max(0.)]
}
#[test]
fn the_parent_offer_is_authoritative_at_every_sampling_rate_and_after_missed_wraps() {
    for axis in [1, 2] {
        for scale in [0.5, 1., 2.] {
            for reverse in [false, true] {
                let at = Instant::now();
                let order = if reverse { [3, 2] } else { [2, 3] };
                for hz in [1u64, 30, 60, 120] {
                    let mut t = Tree::for_session(0);
                    let mut p = Publisher::new(0);
                    p.apply(&doc(axis, order, 1000., 2000., ["linear"; 2]), scale)
                        .unwrap()
                        .install_at(&mut t, at);
                    let first = check(&mut t, axis, reverse, at, scale, [200., 40., 160.]);
                    let pin = first.rasterize().unwrap();
                    t.motion_endpoints().observe(at);
                    for us in (1..=hz).map(|i| i * 1_000_000 / hz).chain([
                        1_500_000,
                        2_000_000,
                        2_001_100_000,
                    ]) {
                        let x = (us as f64 / 1e6).min(1.) as f32;
                        let y = (us % 2_000_000) as f32 / 2_000_000.;
                        let now = at + Duration::from_micros(us);
                        drop(check(
                            &mut t,
                            axis,
                            reverse,
                            now,
                            scale,
                            sizes(200. - 160. * x, 40., y),
                        ));
                        t.motion_endpoints().observe(now);
                    }
                    assert!(t.motion_active());
                    assert!(first.rasterize().unwrap() == pin);
                }
            }
        }
    }
}
#[test]
fn parent_and_child_ease_their_own_allocations() {
    // At 500ms: parent is halfway through 1s, child a quarter through 2s.
    for (curves, x, y) in [
        (["ease_in", "ease_out"], 0.125, 0.578125),
        (["ease_out", "ease_in_out"], 0.875, 0.0625),
        (["ease_in_out", "ease_in"], 0.5, 0.015625),
    ] {
        for axis in [1, 2] {
            let at = Instant::now();
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(0);
            p.apply(&doc(axis, [2, 3], 1000., 2000., curves), 1.)
                .unwrap()
                .install_at(&mut t, at);
            drop(check(&mut t, axis, false, at, 1., [200., 40., 160.]));
            t.motion_endpoints().observe(at);
            drop(check(
                &mut t,
                axis,
                false,
                at + Duration::from_millis(500),
                1.,
                sizes(200. - 160. * x, 40., y),
            ));
        }
    }
}
#[test]
fn a_sparse_replacement_only_starts_its_clock_on_display() {
    for axis in [1, 2] {
        for rev in [false, true] {
            let at = Instant::now();
            let ms = |m| at + Duration::from_millis(m);
            let order = if rev { [3, 2] } else { [2, 3] };
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(&doc(axis, order, 1000., 2000., ["linear"; 2]), 1.)
                .unwrap()
                .install_at(&mut t, at);
            drop(check(&mut t, axis, rev, at, 1., [200., 40., 160.]));
            t.motion_endpoints().observe(at);
            let pin = check(&mut t, axis, rev, ms(500), 1., sizes(120., 40., 0.25));
            let old = pin.rasterize().unwrap();
            p.apply(&set(2, 4, child_run(axis, 80., 500., "linear")), 1.)
                .unwrap()
                .install_at(&mut t, ms(600));
            // A real first-key edit changes content demand from 40 to 80. The
            // parent finishes in its original remaining 400ms from 104px.
            for (m, room, phase) in [
                (600, 104., 0.),
                (700, 98., 0.),
                (800, 92., 0.2),
                (1000, 80., 0.6),
                (1200, 80., 0.),
            ] {
                drop(check(&mut t, axis, rev, ms(m), 1., sizes(room, 80., phase)));
                if m == 700 {
                    t.motion_endpoints().observe(ms(m));
                    assert!(
                        p.apply(&set(3, 4, child_run(axis, 80., 500., "linear")), 1.)
                            .is_err()
                    );
                }
            }
            assert!(pin.rasterize().unwrap() == old);
        }
    }
}
mod several;
mod unary;

#[test]
fn a_natural_parent_releases_without_advancing_or_restarting_its_looping_child() {
    for axis in [1, 2] {
        for scale in [0.5, 1., 2.] {
            for curve in ["linear", "ease_in", "ease_out", "ease_in_out"] {
                let run = |duration: u64, samples: &[u64]| {
                    let mut t = Tree::for_session(0);
                    let start = Instant::now();
                    let wire = doc(axis, [2, 3], duration as f64 / 1000., 2000., [curve; 2]);
                    Publisher::new(0)
                        .apply(&wire, scale)
                        .unwrap()
                        .install_at(&mut t, start);
                    for &us in samples {
                        let now = start + Duration::from_micros(us);
                        let u = eased(curve, (us as f64 / duration as f64).min(1.));
                        let v = eased(curve, (us % 2_000_000) as f64 / 2e6);
                        let expected = sizes((200. - 160. * u) as f32, 40., v as f32);
                        check(&mut t, axis, false, now, scale, expected);
                        t.motion_endpoints().observe(now);
                        assert!(t.motion_active());
                    }
                };
                for hz in [30, 60, 120] {
                    let times = (0..=hz).map(|i| i * 1_000_000 / hz).collect::<Vec<_>>();
                    run(1_000_000, &times);
                }
                for end in [1_000_000, 1_100_000] {
                    run(1_000_000, &[0, 500_000, end, end + 100_000]);
                }
                for end in [2_000_000, 2_100_000, 2_001_100_000] {
                    run(2_000_000, &[0, 500_000, 1_750_000, end, end + 100_000]);
                }
                for wrap in [2_000_000, 2_100_000] {
                    run(
                        4_000_000,
                        &[
                            0, 500_000, 1_750_000, wrap, 2_500_000, 3_000_000, 4_000_000, 4_100_000,
                        ],
                    );
                }
            }
        }
    }
}
