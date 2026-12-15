use super::*;

// The old footprint test removed its held sample by hand. Drive the same edit
// through publication and inspect the released pixels, remaining owner and passive pick.
#[test]
fn withdrawing_a_held_weight_releases_470_to_the_passive_peer() {
    let at = Instant::now();
    let inks = [[255, 0, 0], [0, 255, 0], [0, 0, 255]];
    for axis in [1, 2] {
        let dim = |w, h| if axis == 1 { (w, h) } else { (h, w) };
        let (w, h) = dim(600., 12.);
        let leaf = |size: Bytes, i: usize, run: Option<Bytes>| {
            block(
                &[size, px(3 - axis, 12.), color(inks[i]), vec![40, 1]]
                    .into_iter()
                    .chain(run)
                    .collect::<Vec<_>>(),
            )
        };
        let fill = || vec![axis, 0];
        let weighted = [vec![axis, 3], 3f64.to_be_bytes().to_vec()].concat();
        let owner = |goal: Bytes, i, ms| {
            leaf(
                goal.clone(),
                i,
                Some(keyframes(
                    &[block(&[px(axis, 40.)]), block(&[goal])],
                    ms,
                    "linear",
                    &[0],
                )),
            )
        };
        let doc = |order: &[u64], attrs: [Bytes; 3]| {
            upload(&[
                node(
                    1,
                    if axis == 1 { 1 } else { 3 },
                    block(&[px(axis, 600.), px(3 - axis, 12.)]),
                    order,
                ),
                node(2, 4, attrs[0].clone(), &[]),
                node(3, 4, attrs[1].clone(), &[]),
                node(4, 4, attrs[2].clone(), &[]),
            ])
        };
        for (order, scale) in [([2, 3, 4], 1.), ([4, 3, 2], 2.)] {
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(
                &doc(
                    &order,
                    [
                        owner(weighted.clone(), 0, 1000.),
                        owner(fill(), 1, 2000.),
                        leaf(fill(), 2, None),
                    ],
                ),
                scale,
            )
            .unwrap()
            .install_at(&mut t, at);
            present_initial(&mut t, at, w * scale, h * scale, scale);
            let check = |t: &mut Tree, ms, sizes: [f64; 3]| {
                let now = at + Duration::from_millis(ms);
                t.sample_motion(now);
                t.refresh(w * scale, h * scale, scale).unwrap();
                let s = t.seal().unwrap();
                t.motion_endpoints().observe(now);
                let mut plain = Tree::default();
                plain
                    .upload_scaled(
                        &doc(
                            &order,
                            std::array::from_fn(|i| leaf(px(axis, sizes[i]), i, None)),
                        ),
                        scale,
                    )
                    .unwrap();
                plain.refresh(w * scale, h * scale, scale).unwrap();
                let d = plain.seal().unwrap();
                for (i, expected) in sizes.into_iter().enumerate() {
                    let f = t.layers.frames[t.elements.ids[&(2 + i as u64)]];
                    let v = if axis == 1 { f.width } else { f.height };
                    assert!(
                        (f64::from(v / scale) - expected).abs() < 0.001,
                        "{axis}/{ms} owner {i}: {v}, expected {expected}"
                    );
                }
                assert!(s.rasterize().unwrap() == d.rasterize().unwrap());
                for i in 0..(600. * scale) as usize {
                    let (x, y) = dim(i as f32 + 0.5, 2.);
                    let pick = |s: &paint::Scene| {
                        s.hits.target_at(s.viewport, x, y).map(|p| (p.1, p.2, p.3))
                    };
                    let (actual, u, v) = pick(&s).unwrap();
                    let (expected, x0, y0) = pick(&d).unwrap();
                    assert_eq!(actual, expected);
                    assert!((u - x0).abs() < 0.0001 && (v - y0).abs() < 0.0001);
                }
                s
            };
            check(&mut t, 500, [200., 60., 340.]);
            let pin = check(&mut t, 1000, [360., 80., 160.]);
            let old = pin.rasterize().unwrap();
            p.apply(&set(2, 4, leaf(px(axis, 50.), 0, None)), scale)
                .unwrap()
                .install_at(&mut t, at + Duration::from_secs(1));
            check(&mut t, 1000, [50., 80., 470.]);
            check(&mut t, 1250, [50., 128.75, 421.25]);
            if scale == 2. {
                p.apply(&set(2, 4, leaf(px(axis, 100.), 0, None)), scale)
                    .unwrap()
                    .install_at(&mut t, at + Duration::from_millis(1250));
                check(&mut t, 1250, [100., 128.75, 371.25]);
                check(&mut t, 1500, [100., 1015. / 6., 1985. / 6.]);
                check(&mut t, 2000, [100., 250., 250.]);
            } else {
                check(&mut t, 1500, [50., 177.5, 372.5]);
                check(&mut t, 2000, [50., 275., 275.]);
            }
            assert!(!t.motion_active());
            assert!(pin.rasterize().unwrap() == old);
        }
    }
}

#[test]
fn a_late_fill_and_an_escaping_paint_clock_release_only_their_own_owners() {
    use nearby::mounted;
    for cancel in [false, true] {
        for looping in [false, true] {
            let start = Instant::now();
            let ms = |n| start + Duration::from_millis(n);
            let run = |duration, goal| {
                keyframes(
                    &[block(&[px(1, 40.)]), block(&[goal])],
                    duration,
                    "linear",
                    &[0],
                )
            };
            let cell = |width: Bytes, ink| {
                block(
                    &(width[0] != 1)
                        .then_some(vec![1, 0])
                        .into_iter()
                        .chain([width, px(2, 12.), color(ink), vec![40, 1]])
                        .collect::<Vec<_>>(),
                )
            };
            let fill = || vec![1, 0];
            let paint = |duration| {
                scalar_spec(
                    31,
                    &[0., 20.],
                    duration,
                    "linear",
                    if looping { &[1] } else { &[2, 0, 0, 0, 3] },
                )
            };
            let overlay = |x| block(&[px(1, 20.), px(2, 8.), x, color([255, 0, 255]), vec![40, 1]]);
            let doc = |widths: [Bytes; 4], slot, ink| {
                let [a, b, c, foreign] = widths;
                upload(&[
                    node(10, 3, block(&[px(1, 600.), px(2, 60.)]), &[1, 6]),
                    node(1, 1, block(&[px(1, 600.), px(2, 24.)]), &[2, 3, 4]),
                    node(2, 4, cell(a, [255, 0, 0]), &[]),
                    node(3, 4, cell(b, [0, 0, 255]), &[]),
                    node(4, 4, cell(c, [0, 255, 0]), &[]),
                    mounted(
                        node(6, 4, block(&[px(1, 200.), px(2, 16.)]), &[7]),
                        &[(slot, 8)],
                    ),
                    node(7, 4, cell(foreign, [255, 255, 0]), &[]),
                    node(8, 4, overlay(ink), &[]),
                ])
            };
            let animated = |slot, join, stop| {
                doc(
                    [
                        run(1000., fill()),
                        if stop { fill() } else { run(2000., fill()) },
                        if join && !stop {
                            run(2000., fill())
                        } else {
                            fill()
                        },
                        run(5000., px(1, 140.)),
                    ],
                    slot,
                    paint(1000.),
                )
            };
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(&animated(2, false, false), 1.)
                .unwrap()
                .install_at(&mut t, start);
            let show = |t: &mut Tree, time, a, b, c, slot, elapsed| {
                let x = if !looping && elapsed >= 3000 {
                    20.
                } else {
                    (elapsed % 1000) as f64 / 50.
                };
                let widths = [a, b, c, 40. + elapsed as f64 / 50.].map(|n| px(1, n));
                let s = disjoint::ordinary_pose(
                    t,
                    ms(time),
                    doc(widths, slot, number(31, x)),
                    [600., 60.],
                );
                let y = if slot == 2 { 18. } else { 42. };
                let (tag, id, u, v) = s.hits.target_at(s.viewport, x as f32 + 2., y).unwrap();
                assert_eq!((id, u, v), (8, 2., 2.));
                s.size_frame.observe(ms(time));
                t.motion_endpoints().observe(ms(time));
                assert_eq!(t.motion_active(), looping || elapsed < 5000);
                let ticking = |id| t.elements.attrs.motion.ticking(t.elements.ids[&id]);
                assert_eq!(ticking(7), elapsed < 5000);
                assert_eq!(ticking(8), looping || elapsed < 3000);
                assert_eq!(ticking(3), time < 2000 && !(cancel && time >= 1750));
                assert_eq!(
                    ticking(4),
                    (1500..3500).contains(&time) && !(cancel && time >= 1750)
                );
                (s, tag)
            };
            show(&mut t, 0, 40., 40., 520., 2, 0);
            let (pin, tag) = show(&mut t, 1000, 200., 120., 280., 2, 1000);
            let saved = pin.rasterize().unwrap();
            for duration in [f64::INFINITY, f64::NAN] {
                assert!(p.apply(&set(8, 4, overlay(paint(duration))), 1.).is_err());
            }
            p.apply(&at(animated(4, true, false), 10), 1.)
                .unwrap()
                .install_at(&mut t, ms(1500));
            assert_eq!(show(&mut t, 1500, 200., 160., 40., 4, 1500).1, tag);
            if cancel {
                p.apply(&at(animated(4, false, true), 10), 1.)
                    .unwrap()
                    .install_at(&mut t, ms(1750));
                show(&mut t, 1750, 200., 200., 200., 4, 1750);
            }
            for time in [2000, 3000, 3500, 5000] {
                let c = if cancel {
                    200.
                } else {
                    40. + (time - 1500).min(2000) as f64 * 0.08
                };
                assert_eq!(show(&mut t, time, 200., 200., c, 4, time).1, tag);
            }
            p.apply(&order(10, 3, &[1]), 1.)
                .unwrap()
                .install_at(&mut t, ms(5000));
            p.apply(&at(animated(2, !cancel, cancel), 10), 1.)
                .unwrap()
                .install_at(&mut t, ms(5250));
            assert_ne!(show(&mut t, 5250, 200., 200., 200., 2, 0).1, tag);
            assert!(pin.rasterize().unwrap() == saved);
            assert_eq!(pin.hits.target_at(pin.viewport, 2., 18.).unwrap().0, tag);
        }
    }
}
