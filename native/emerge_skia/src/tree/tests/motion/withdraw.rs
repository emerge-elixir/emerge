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
                for i in 0..3 {
                    let f = t.layers.frames[t.elements.ids[&(2 + i as u64)]];
                    let v = if axis == 1 { f.width } else { f.height };
                    assert!(
                        (f64::from(v / scale) - sizes[i]).abs() < 0.001,
                        "{axis}/{ms} owner {i}: {v}, expected {}",
                        sizes[i]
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
