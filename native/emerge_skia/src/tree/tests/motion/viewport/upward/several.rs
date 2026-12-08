//! A natural endpoint consumes visible extents, while a loop's next fill
//! endpoint reserves against the *other* loops' old charges.
use super::*;
fn looper(axis: u8, start: f64, ms: f64, rgb: [u8; 3]) -> Bytes {
    block(&[
        px(axis, 4.),
        px(3 - axis, 10.),
        color(rgb),
        vec![40, 1],
        keyframes(
            &[block(&[px(axis, start)]), block(&[vec![axis, 0]])],
            ms,
            "linear",
            &[1],
        ),
    ])
}
// Pinned main driver: 40→fill/2s beside 120→fill/800ms. The second
// child wraps between opportunities, or is replaced at .6 by 80→fill/500ms.
#[test]
fn competing_upward_loops_reserve_from_one_frozen_set() {
    let epoch = Instant::now();
    let at = |ms| epoch + Duration::from_secs(2) + Duration::from_millis(ms);
    for axis in [1, 2] {
        let kind = if axis == 1 { 1 } else { 3 };
        let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
        for scale in [0.5, 1., 2.] {
            for replace in [false, true] {
                for reverse in [false, true] {
                    let mut p = Publisher::new(0);
                    let mut t = Tree::for_session(0);
                    let [red, blue] = [[255, 0, 0], [0, 0, 255]];
                    let ids = if reverse { [3, 2] } else { [2, 3] };
                    p.apply(
                        &upload(&[
                            node(1, kind, parent(axis, 600., 1000., "linear"), &ids),
                            node(2, 4, looper(axis, 40., 2000., red), &[]),
                            node(3, 4, looper(axis, 120., 800., blue), &[]),
                        ]),
                        scale,
                    )
                    .unwrap()
                    .install_at(&mut t, epoch);
                    // Sealing a first candidate cannot start any of the three clocks.
                    let (w, h) = xy(600. * scale, 10. * scale);
                    t.refresh(w, h, scale).unwrap();
                    drop(t.seal().unwrap());
                    let trace = if replace { REPLACED } else { UNCHANGED };
                    let mut pinned = None;
                    for (ms, [room, w1, w2]) in [0, 250, 500, 600, 750, 850, 1000, 1250, 1500, 2000]
                        .into_iter()
                        .zip(trace)
                    {
                        if ms == 600 && replace {
                            p.apply(&set(3, 4, looper(axis, 80., 500., blue)), scale)
                                .unwrap()
                                .install_at(&mut t, at(ms));
                        }
                        t.sample_motion(at(ms));
                        let (w, h) = xy(600. * scale, 10. * scale);
                        t.refresh(w, h, scale).unwrap();
                        let s = t.seal().unwrap();
                        for (id, width) in [(1, room), (2, w1), (3, w2)] {
                            let f = t.layers.frames[t.elements.ids[&id]];
                            assert!(
                                (xy(f.width, f.height).0 / scale - width).abs() < 0.002,
                                "axis={axis} rev={reverse} replace={replace} ms={ms} id={id} {f:?} expected {width}"
                            );
                        }
                        let pixels = s.rasterize().unwrap();
                        let mut offset = 0.;
                        for id in ids {
                            let width = if id == 2 { w1 } else { w2 };
                            let u = offset + width / 2.;
                            let (x, y) = xy(u * scale, 2.);
                            let hit = s.hits.target_at(s.viewport, x, y).unwrap();
                            assert_eq!(hit.1, id);
                            assert!((xy(hit.2 as f32, hit.3 as f32).0 - width / 2.).abs() < 0.003);
                            let off = 4 * (w as usize * y as usize + x as usize);
                            assert_eq!(&pixels[off..off + 3], if id == 2 { red } else { blue });
                            offset += width;
                        }
                        for (u, id, rgba) in [
                            (offset + 2., Some(1), [0, 255, 0, 255]),
                            (room + 2., None, [0; 4]),
                        ] {
                            if (id.is_none() && u < 600.) || (id.is_some() && u < room - 1.) {
                                let (x, y) = xy(u * scale, 2.);
                                assert_eq!(s.hits.target_at(s.viewport, x, y).map(|p| p.1), id);
                                let off = 4 * (w as usize * y as usize + x as usize);
                                assert_eq!(&pixels[off..off + 4], rgba);
                            }
                        }
                        t.motion_endpoints().observe(at(ms));
                        if ms == 0 {
                            pinned = Some((s, pixels));
                        }
                    }
                    let (pin, pix) = pinned.unwrap();
                    assert!(pin.rasterize().unwrap() == pix);
                    assert!(t.motion_active());
                }
            }
        }
    }
}
const UNCHANGED: [[f32; 3]; 10] = [
    [600., 40.0, 120.0],
    [538.125, 95.0, 257.5],
    [490.72647, 106.33929, 275.11365],
    [448.88116, 104.458336, 243.67696],
    [349.05597, 99.0522, 166.35574],
    [315.59677, 92.40888, 114.381714],
    [181.70932, 84.18244, 97.52687],
    [120.02751, 63.136833, 56.890675],
    [58.3457, 42.09122, 16.254478],
    [100., 40.0, 60.0],
];
const REPLACED: [[f32; 3]; 10] = [
    [600., 40.0, 120.0],
    [538.125, 95.0, 257.5],
    [490.72647, 106.33929, 275.11365],
    [468.87177, 104.458336, 80.0],
    [371.08496, 109.932304, 98.17461],
    [295.00583, 105.15332, 85.532974],
    [142.1283, 93.96059, 48.16771],
    [126.47044, 70.47044, 56.0],
    [62.980293, 46.980293, 16.0],
    [56., 40.0, 16.0],
];
