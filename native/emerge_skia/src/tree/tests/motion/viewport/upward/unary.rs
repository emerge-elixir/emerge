//! The shared workload has no passive fill inside its Row. Exercise both
//! axes at a real cross offer, including either policy's sparse withdrawal.
use super::*;
fn cell(axis: u8, from: f64, run: bool, rgb: [u8; 3]) -> Bytes {
    let base = [px(axis, from), px(3 - axis, 10.), color(rgb), vec![40, 1]];
    block(
        &base
            .into_iter()
            .chain(run.then(|| {
                keyframes(
                    &[block(&[px(axis, 40.)]), block(&[vec![axis, 0]])],
                    2000.,
                    "linear",
                    &[1],
                )
            }))
            .collect::<Vec<_>>(),
    )
}
#[test]
fn a_cross_offered_unary_parent_consumes_its_only_childs_presentation() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for axis in [1, 2] {
        let kind = if axis == 1 { 1 } else { 3 };
        let outer = 4 - kind;
        let host = |v| block(&[px(axis, v), px(3 - axis, 10.)]);
        let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
        for scale in [0.5, 1., 2.] {
            for edit in 1..=8 {
                let mut p = Publisher::new(0);
                let mut t = Tree::for_session(0);
                p.apply(
                    &upload(&[
                        node(10, outer, host(240.), &[1, 11]),
                        node(11, 4, block(&[px(axis, 4.), px(3 - axis, 0.)]), &[]),
                        node(1, kind, parent(axis, 200., 1000., "linear"), &[2]),
                        node(2, 4, cell(axis, 4., true, [255, 0, 0]), &[]),
                    ]),
                    scale,
                )
                .unwrap()
                .install_at(&mut t, start);
                let check = |t: &mut Tree, ts, room: f32, looped: f32| {
                    let now = at(ts);
                    t.sample_motion(now);
                    let (w, h) = xy(
                        (if edit == 7 && ts >= 600 { 242. } else { 240. }) * scale,
                        10. * scale,
                    );
                    t.refresh(w, h, scale).unwrap();
                    let s = t.seal().unwrap();
                    for (id, width) in [(1, room), (2, looped)] {
                        let f = t.layers.frames[t.elements.ids[&id]];
                        assert!(
                            (xy(f.width, f.height).0 / scale - width).abs() < 0.002,
                            "axis {axis}, edit {edit}, {ts}: {id}: {f:?} vs {width}"
                        );
                    }
                    let pix = s.rasterize().unwrap();
                    for i in 0..(240. * scale) as usize {
                        let z = i as f32 + 0.5;
                        let u = z / scale;
                        let (x, y) = xy(z, 2.);
                        if [room, looped]
                            .iter()
                            .any(|v| ((u - v) * scale).abs() < 0.51)
                        {
                            continue;
                        }
                        let target = if u < looped {
                            Some(2)
                        } else if u < room {
                            Some(1)
                        } else {
                            None
                        };
                        let hit = s.hits.target_at(s.viewport, x, y);
                        assert_eq!(hit.map(|v| v.1), target);
                        if let Some((_, _, xx, yy)) = hit {
                            assert!(
                                ((if axis == 1 { xx } else { yy }) - f64::from(u)).abs() < 0.001
                            );
                        }
                        let off = 4 * (w as usize * y as usize + x as usize);
                        assert_eq!(
                            &pix[off..off + 4],
                            match target {
                                Some(2) => [255, 0, 0, 255],
                                Some(_) => [0, 255, 0, 255],
                                None => [0; 4],
                            }
                        );
                    }
                    t.motion_endpoints().observe(now);
                    s
                };
                let pin = check(&mut t, 0, 200., 40.);
                let old = pin.rasterize().unwrap();
                drop(check(&mut t, 250, 165., 60.));
                drop(check(&mut t, 500, 134.2857, 68.57143));
                let (id, k, b, trace) = match edit {
                    1 | 5 | 6 | 7 => (
                        if edit == 6 { 11 } else { 10 },
                        if edit == 6 { 4 } else { outer },
                        match edit {
                            1 => host(170.),
                            5 => block(&[px(axis, 240.), px(3 - axis, 11.)]),
                            6 => block(&[px(axis, 4.), px(3 - axis, 1.)]),
                            _ => host(240.),
                        },
                        [
                            [121.14285, 68.33333],
                            [100.54068, 66.203735],
                            [84.76246, 62.934223],
                            [56.42379; 2],
                            [42.31784; 2],
                            [28.211893; 2],
                            [40.; 2],
                        ],
                    ),
                    2 => (
                        2,
                        4,
                        cell(axis, 80., false, [255, 0, 0]),
                        [
                            [121.14285, 80.],
                            [105.71428, 80.],
                            [95.42857, 80.],
                            [80.; 2],
                            [80.; 2],
                            [80.; 2],
                            [80.; 2],
                        ],
                    ),
                    4 | 8 => (
                        10,
                        outer,
                        if edit == 8 {
                            host(240.)
                        } else {
                            block(&[px(axis, 240.), px(3 - axis, 10.), number(35, 1.)])
                        },
                        [
                            [121., 68.33333],
                            [99.6528, 66.203735],
                            [83.49257, 62.932438],
                            [56.41181; 2],
                            [42.30886; 2],
                            [28.205906; 2],
                            [40.; 2],
                        ],
                    ),
                    _ => (
                        1,
                        kind,
                        cell(axis, 170., false, [0, 255, 0]),
                        [
                            [170., 68.33333],
                            [170., 79.22619],
                            [170., 86.48809],
                            [170., 97.38095],
                            [170., 115.535706],
                            [170., 133.69048],
                            [170., 40.],
                        ],
                    ),
                };
                p.apply(&set(id, k, b), scale)
                    .unwrap()
                    .install_at(&mut t, at(600));
                for (ts, [room, child]) in [600, 750, 850, 1000, 1250, 1500, 2000]
                    .into_iter()
                    .zip(trace)
                {
                    drop(check(&mut t, ts, room, child));
                }
                assert!(pin.rasterize().unwrap() == old);
                assert_eq!(t.motion_active(), edit != 2);
                if edit == 1 {
                    assert!(
                        p.apply(
                            &set(10, outer, block(&[vec![axis, 1], px(3 - axis, 10.)])),
                            scale
                        )
                        .is_err()
                    );
                    drop(check(&mut t, 2500, 30., 30.));
                }
            }
        }
    }
}
