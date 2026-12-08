use super::*;

fn owner(axis: u8, from: Bytes, to: Bytes, ms: f64, ink: [u8; 3]) -> Bytes {
    block(&[
        to.clone(),
        px(3 - axis, 12.),
        color(ink),
        vec![40, 1],
        keyframes(&[block(&[from]), block(&[to])], ms, "linear", &[0]),
    ])
}
pub(in crate::tree::tests) fn heap_wire() -> Bytes {
    upload(&[
        node(1, 1, block(&[px(1, 600.), px(2, 12.)]), &[2, 3]),
        node(
            2,
            4,
            owner(1, vec![1, 0], px(1, 40.), 1000., [255, 0, 0]),
            &[],
        ),
        node(
            3,
            4,
            owner(1, vec![1, 0], px(1, 100.), 2000., [0, 0, 255]),
            &[],
        ),
    ])
}
#[test]
fn finite_fill_sources_can_release_to_pixel_goals_without_a_terminal_fill_split() {
    let at = Instant::now();
    let red = [255, 0, 0];
    let blue = [0, 0, 255];
    for axis in [1, 2] {
        let w3 = [vec![axis, 3], 3f64.to_be_bytes().to_vec()].concat();
        let root = |extent| block(&[px(axis, extent), px(3 - axis, 12.)]);
        for both in [false, true] {
            for (order, replace) in [[2, 3], [3, 2]]
                .into_iter()
                .flat_map(|k| [(k, false), (k, true)])
            {
                let scale = if order[0] == 2 { 1. } else { 2. };
                let scene = |extent, a, b| {
                    upload(&[
                        node(1, if axis == 1 { 1 } else { 3 }, root(extent), &order),
                        node(2, 4, a, &[]),
                        node(3, 4, b, &[]),
                    ])
                };
                let wire = scene(
                    600.,
                    owner(axis, w3.clone(), px(axis, 40.), 1000., red),
                    owner(
                        axis,
                        if both { vec![axis, 0] } else { px(axis, 40.) },
                        if both { px(axis, 100.) } else { vec![axis, 0] },
                        2000.,
                        blue,
                    ),
                );
                let mut t = Tree::for_session(0);
                let mut p = Publisher::new(0);
                p.apply(&wire, scale).unwrap().install_at(&mut t, at);
                let (w, h) = if axis == 1 {
                    (800. * scale, 12. * scale)
                } else {
                    (12. * scale, 800. * scale)
                };
                present_initial(&mut t, at, w, h, scale);
                let check = |t: &mut Tree, ms, extent, wa, wb| {
                    let now = at + Duration::from_millis(ms);
                    t.sample_motion(now);
                    t.refresh(w, h, scale).unwrap();
                    let s = t.seal().unwrap();
                    t.motion_endpoints().observe(now);
                    let leaf =
                        |v, ink| block(&[px(axis, v), px(3 - axis, 12.), color(ink), vec![40, 1]]);
                    let mut d = Tree::default();
                    d.upload_scaled(&scene(extent, leaf(wa, red), leaf(wb, blue)), scale)
                        .unwrap();
                    d.refresh(w, h, scale).unwrap();
                    let ordinary = d.seal().unwrap();
                    assert!(
                        s.rasterize().unwrap() == ordinary.rasterize().unwrap(),
                        "{axis} {both} {ms}: {wa}+{wb}"
                    );
                    for i in 0..(800. * scale) as usize {
                        let (x, y) = if axis == 1 {
                            (i as f32 + 0.5, 2.)
                        } else {
                            (2., i as f32 + 0.5)
                        };
                        let pick = |s: &paint::Scene| {
                            s.hits.target_at(s.viewport, x, y).map(|p| (p.1, p.2, p.3))
                        };
                        assert_eq!(pick(&s), pick(&ordinary));
                    }
                    s
                };
                let [a, b] = if both { [450., 150.] } else { [560., 40.] };
                let pin = check(&mut t, 0, 600., a, b);
                let initial = pin.rasterize().unwrap();
                let (ma, mb) = if both { (245., 137.5) } else { (300., 170.) };
                check(&mut t, 500, 600., ma, mb);
                if replace {
                    p.apply(
                        &set(2, 4, owner(axis, vec![axis, 0], px(axis, 120.), 500., red)),
                        scale,
                    )
                    .unwrap()
                    .install_at(&mut t, at + Duration::from_millis(500));
                    let start = 600. - mb;
                    for ms in [500, 625, 750, 1000, 1500, 2000] {
                        let u = (ms - 500) as f64 / 1500.;
                        check(
                            &mut t,
                            ms,
                            600.,
                            start + (120. - start) * (u * 3.).min(1.),
                            mb + ((if both { 100. } else { 480. }) - mb) * u,
                        );
                    }
                    assert!(pin.rasterize().unwrap() == initial);
                    continue;
                }
                p.apply(&set(1, if axis == 1 { 1 } else { 3 }, root(800.)), scale)
                    .unwrap()
                    .install_at(&mut t, at + Duration::from_millis(500));
                check(&mut t, 500, 800., ma, mb);
                let target = if both { 100. } else { 760. };
                for ms in [750, 1000, 1500, 2000] {
                    let u = (ms - 500) as f64 / 1500.;
                    let a = ma + (40. - ma) * (u * 3.).min(1.);
                    check(&mut t, ms, 800., a, mb + (target - mb) * u);
                }
                t.sample_motion(at + Duration::from_secs(3));
                assert!(!t.motion_active());
                assert!(pin.rasterize().unwrap() == initial);
            }
        }
    }
}
