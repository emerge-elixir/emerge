use super::*;

fn owner(axis: u8, from: f64, to: Option<f64>, ms: f64, ink: [u8; 3]) -> Bytes {
    let goal = to.map_or(vec![axis, 0], |v| px(axis, v));
    block(&[
        goal.clone(),
        px(3 - axis, 12.),
        color(ink),
        vec![40, 1],
        keyframes(
            &[block(&[px(axis, from)]), block(&[goal])],
            ms,
            "linear",
            &[0],
        ),
    ])
}
fn static_owner(axis: u8, w: f64, ink: [u8; 3]) -> Bytes {
    block(&[px(axis, w), px(3 - axis, 12.), color(ink), vec![40, 1]])
}
pub(in crate::tree::tests) fn heap_wire() -> Bytes {
    doc(
        1,
        [2, 3],
        owner(1, 40., None, 1000., [255, 0, 0]),
        owner(1, 40., Some(140.), 2000., [0, 0, 255]),
    )
}
fn doc(axis: u8, order: [u64; 2], a: Bytes, b: Bytes) -> Bytes {
    upload(&[
        node(
            1,
            if axis == 1 { 1 } else { 3 },
            block(&[px(axis, 600.), px(3 - axis, 12.)]),
            &order,
        ),
        node(2, 4, a, &[]),
        node(3, 4, b, &[]),
    ])
}
#[test]
fn a_finite_literal_peer_contributes_its_goal_not_its_current_pixel_charge() {
    let at = Instant::now();
    let red = [255, 0, 0];
    let blue = [0, 0, 255];
    for axis in [1, 2] {
        for order in [[2, 3], [3, 2]] {
            for (duration, edit) in [(800., false), (2000., false), (2000., true)] {
                let scale = if order[0] == 2 { 1. } else { 2. };
                let (w, h) = if axis == 1 {
                    (600. * scale, 12. * scale)
                } else {
                    (12. * scale, 600. * scale)
                };
                let mut p = Publisher::new(0);
                let mut t = Tree::for_session(0);
                let wire = doc(
                    axis,
                    order,
                    owner(axis, 40., None, 1000., red),
                    owner(axis, 40., Some(140.), duration, blue),
                );
                p.apply(&wire, scale).unwrap().install_at(&mut t, at);
                present_initial(&mut t, at, w, h, scale);
                shapes::FillShares::take_endpoint_groups();
                let check = |t: &mut Tree, n, wa, wb, ack| {
                    let now = at + Duration::from_millis(n);
                    t.sample_motion(now);
                    t.refresh(w, h, scale).unwrap();
                    let s = t.seal().unwrap();
                    if ack {
                        t.motion_endpoints().observe(now);
                    }
                    let mut plain = Tree::default();
                    plain
                        .upload_scaled(
                            &doc(
                                axis,
                                order,
                                static_owner(axis, wa, red),
                                static_owner(axis, wb, blue),
                            ),
                            scale,
                        )
                        .unwrap();
                    plain.refresh(w, h, scale).unwrap();
                    let d = plain.seal().unwrap();
                    assert!(
                        s.rasterize().unwrap() == d.rasterize().unwrap(),
                        "{axis},{order:?} {n}: {wa}+{wb}"
                    );
                    for i in 0..(600. * scale) as u32 {
                        let (x, y) = if axis == 1 {
                            (i as f32 + 0.5, 2.)
                        } else {
                            (2., i as f32 + 0.5)
                        };
                        let pick = |s: &paint::Scene| {
                            s.hits.target_at(s.viewport, x, y).map(|p| (p.1, p.2, p.3))
                        };
                        assert_eq!(pick(&s), pick(&d));
                    }
                    s
                };
                let pin = check(&mut t, 500, 250., 40. + 100. * 500. / duration, true);
                let old = pin.rasterize().unwrap();
                if !edit {
                    for n in [800, 1000, 1500, 2000] {
                        check(
                            &mut t,
                            n,
                            40. + 420. * (n as f64 / 1000.).min(1.),
                            40. + 100. * (n as f64 / duration).min(1.),
                            true,
                        );
                    }
                    assert_eq!(shapes::FillShares::take_endpoint_groups(), 0);
                } else {
                    check(&mut t, 1000, 460., 90., true);
                    check(&mut t, 1500, 460., 115., true);
                    p.apply(&set(3, 4, owner(axis, 80., Some(240.), 200., blue)), scale)
                        .unwrap()
                        .install_at(&mut t, at + Duration::from_millis(1500));
                    let delay = if order[0] == 3 { 250 } else { 0 };
                    check(&mut t, 1500, 460., 80., false);
                    for (n, a, b) in [
                        (1500, 460., 80.),
                        (1550, 435., 120.),
                        (1600, 410., 160.),
                        (1700, 360., 240.),
                    ] {
                        check(&mut t, n + delay, a, b, true);
                    }
                }
                t.sample_motion(at + Duration::from_secs(3));
                assert!(!t.motion_active());
                assert!(pin.rasterize().unwrap() == old);
            }
        }
    }
}

#[test]
fn withdrawing_a_literal_peer_preserves_the_unfinished_fill_interval() {
    let at = Instant::now();
    let red = [255, 0, 0];
    let blue = [0, 0, 255];
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(
        &doc(
            1,
            [2, 3],
            owner(1, 40., None, 1000., red),
            owner(1, 40., Some(140.), 2000., blue),
        ),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    present_initial(&mut t, at, 600., 12., 1.);
    let widths = |t: &mut Tree, ms| {
        let now = at + Duration::from_millis(ms);
        t.sample_motion(now);
        t.refresh(600., 12., 1.).unwrap();
        let s = t.seal().unwrap();
        t.motion_endpoints().observe(now);
        assert!(s.rasterize().is_ok());
        [2, 3].map(|id| t.layers.frames[t.elements.ids[&id]].width)
    };
    assert_eq!(widths(&mut t, 500), [250., 65.]);
    p.apply(&set(3, 4, static_owner(1, 240., blue)), 1.)
        .unwrap()
        .install_at(&mut t, at + Duration::from_millis(500));
    for (ms, w) in [(500, 250.), (750, 305.), (1000, 360.)] {
        assert_eq!(widths(&mut t, ms), [w, 240.]);
    }
}

pub(in crate::tree::tests) mod foreign;
