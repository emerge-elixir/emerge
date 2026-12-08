use super::*;

#[test]
fn a_paint_only_peer_uses_ordinary_residual_space_beyond_a_finite_deadline() {
    let at = Instant::now();
    let sizes = [
        (400, 56., 0.5),
        (800, 72., 0.),
        (1000, 80., 0.25),
        (1200, 80., 0.5),
        (1600, 80., 0.),
    ];
    for axis in [1, 2] {
        let paint = |u| {
            vec![
                number(31, 8. * u),
                number(32, 2. * u),
                number(33, 30. * u),
                number(35, 1. - 0.5 * u),
            ]
        };
        let leaf = |clock: bool, u| {
            let fields = if clock {
                vec![keyframes(
                    &[block(&paint(0.)), block(&paint(1.))],
                    800.,
                    "linear",
                    &[1],
                )]
            } else {
                paint(u)
            };
            block(
                &[
                    vec![
                        vec![axis, 0],
                        px(3 - axis, 16.),
                        color([0, 0, 255]),
                        vec![40, 1],
                    ],
                    fields,
                ]
                .concat(),
            )
        };
        let owner = |w, clock| {
            let mut f = vec![
                px(axis, w),
                px(3 - axis, 16.),
                color([255, 0, 0]),
                vec![40, 1],
            ];
            if clock {
                f.push(keyframes(
                    &[block(&[px(axis, 40.)]), block(&[vec![axis, 0]])],
                    1000.,
                    "linear",
                    &[0],
                ))
            }
            block(&f)
        };
        let doc = |order: &[u64], a, b| {
            upload(&[
                node(
                    1,
                    if axis == 1 { 1 } else { 3 },
                    block(&[px(axis, 160.), px(3 - axis, 16.)]),
                    order,
                ),
                node(2, 4, a, &[]),
                node(3, 4, b, &[]),
            ])
        };
        for order in [[2, 3], [3, 2]] {
            for scale in [0.5, 2.] {
                let mut t = Tree::for_session(0);
                let mut p = Publisher::new(0);
                p.apply(&doc(&order, owner(40., true), leaf(true, 0.)), scale)
                    .unwrap()
                    .install_at(&mut t, at);
                let (w, h) = if axis == 1 {
                    (160. * scale, 16. * scale)
                } else {
                    (16. * scale, 160. * scale)
                };
                present_initial(&mut t, at, w, h, scale);
                shapes::FillShares::take_endpoint_groups();
                let pins = sizes.map(|(ms, charge, phase)| {
                    let now = at + Duration::from_millis(ms);
                    t.sample_motion(now);
                    t.refresh(w, h, scale).unwrap();
                    let s = t.seal().unwrap();
                    t.motion_endpoints().observe(now);
                    let mut d = Tree::default();
                    d.upload_scaled(
                        &doc(&order, owner(charge, false), leaf(false, phase)),
                        scale,
                    )
                    .unwrap();
                    d.refresh(w, h, scale).unwrap();
                    (s, d.seal().unwrap())
                });
                assert_eq!(shapes::FillShares::take_endpoint_groups(), 0);
                assert!(t.motion_active());
                for (s, ordinary) in pins {
                    assert!(s.rasterize().unwrap() == ordinary.rasterize().unwrap());
                    for x in (0..w as usize).step_by(2) {
                        for y in (0..h as usize).step_by(2) {
                            let pick = |s: &paint::Scene| {
                                s.hits
                                    .target_at(s.viewport, x as f32 + 0.5, y as f32 + 0.5)
                                    .map(|p| (p.1, p.2, p.3))
                            };
                            assert_eq!(pick(&s), pick(&ordinary));
                        }
                    }
                }
                assert!(
                    p.apply(
                        &set(
                            3,
                            4,
                            block(&[
                                vec![axis, 0],
                                px(3 - axis, 16.),
                                scalar_spec(79, &[0., 30.], 800., "linear", &[1])
                            ])
                        ),
                        scale
                    )
                    .is_err()
                );
                p.apply(&set(3, 4, leaf(false, 0.)), scale)
                    .unwrap()
                    .install_at(&mut t, at + Duration::from_secs(2));
                t.sample_motion(at + Duration::from_secs(2));
                assert!(!t.motion_active());
            }
        }
    }
}
