use super::*;

#[test]
fn a_fill_entrance_shares_the_row_until_releasing_to_the_latest_plain_width() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let mut ent = keyframes(
        &[block(&[px(1, 20.)]), block(&[vec![1, 0]])],
        1000.,
        "linear",
        &[0],
    );
    ent[0] = 66;
    let initial = block(&[
        vec![1, 0],
        px(2, 20.),
        color([255, 0, 0]),
        vec![40, 1],
        ent.clone(),
    ]);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&row(initial), 1.).unwrap().install_at(&mut t, at);
    verify(&frame(&mut t, at), 20);
    verify(&frame(&mut t, ms(250)), 20);
    t.motion_endpoints().observe(ms(250));
    let pin = frame(&mut t, ms(500));
    verify(&pin, 90);
    // A competing height change cannot consume this symbolic release.
    assert!(
        p.apply(
            &set(
                2,
                4,
                block(&[px(1, 100.), px(2, 20.), policy("height", 1000., "linear")])
            ),
            1.
        )
        .is_err()
    );
    p.apply(
        &set(
            2,
            4,
            block(&[px(1, 70.), px(2, 20.), color([255, 0, 0]), vec![40, 1]]),
        ),
        1.,
    )
    .unwrap()
    .install_at(&mut t, ms(500));
    let overlay = nearby::mounted(edges(1, 1, &[3]), &[(6, 2)]);
    assert_eq!(
        p.apply(&patch(1, 1, &[overlay]), 1.).err().as_deref(),
        Some("fill entrance requires an ordinary Row allocation")
    );
    verify(&frame(&mut t, ms(750)), 160);
    verify(&frame(&mut t, ms(1000)), 230);
    verify(&frame(&mut t, ms(1250)), 300);
    let boundary = t.motion_endpoints();
    assert!(t.motion_active());
    verify(&frame(&mut t, ms(1280)), 300);
    boundary.observe(ms(1280));
    assert!(t.motion_active());
    verify(&frame(&mut t, ms(1300)), 70);
    boundary.observe(ms(1300));
    assert!(t.motion_active());
    t.motion_endpoints().observe(ms(1300));
    assert!(!t.motion_active());
    verify(&pin, 90);
    p.apply(
        &set(
            2,
            4,
            block(&[px(1, 70.), px(2, 20.), color([255, 0, 0]), vec![40, 1], ent]),
        ),
        1.,
    )
    .unwrap()
    .install_at(&mut t, ms(1400));
    verify(&frame(&mut t, ms(1400)), 70);
    assert!(!t.motion_active());
}

#[test]
fn a_sparse_row_reoffer_keeps_the_entrance_charge_then_follows_the_remaining_curve() {
    use crate::tree::tests::attribute_table::{record, table};
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for (curve, mid, later) in [("linear", 160., 280.), ("ease_in", 55., 172.0535714)] {
        let parent = |w| block(&[px(1, w), px(2, 20.)]);
        let mut enter = keyframes(
            &[block(&[px(1, 20.)]), block(&[vec![1, 0]])],
            1000.,
            curve,
            &[0],
        );
        enter[0] = 66;
        let owner = block(&[
            vec![1, 0],
            px(2, 20.),
            color([255, 0, 0]),
            vec![40, 1],
            enter,
        ]);
        let peer = block(&[vec![1, 0], px(2, 20.), color([0, 0, 255]), vec![40, 1]]);
        let wire = table(
            0,
            1,
            &[(1, parent(600.)), (4, owner), (4, peer)],
            &[
                record(1, 0, 1, &[2, 3]),
                record(2, 1, 4, &[]),
                record(3, 2, 4, &[]),
            ],
        );
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        let sample = |t: &mut Tree, n, scale: f32, w: f64| {
            t.sample_motion(ms(n));
            t.refresh(800. * scale, 20. * scale, scale).unwrap();
            let s = t.seal().unwrap();
            let pos = (w.ceil() + 2.) as f32;
            let (_, id, x, _) = s
                .hits
                .target_at(s.viewport, pos * scale, 2. * scale)
                .unwrap();
            assert_eq!(id, 3);
            assert!(
                (x - (f64::from(pos) - w)).abs() < 0.001,
                "{x} at {pos} expected {w}"
            );
            let rgba = s.rasterize().unwrap();
            let split = (w * scale as f64) as usize;
            assert_eq!(&rgba[4 * (split - 1)..4 * split], &[255, 0, 0, 255]);
            assert_eq!(&rgba[4 * (split + 1)..4 * (split + 2)], &[0, 0, 255, 255]);
            s
        };
        let groups = shapes::FillShares::take_endpoint_groups;
        groups();
        sample(&mut t, 0, 1., 20.);
        t.motion_endpoints().observe(at);
        assert_eq!(groups(), 1);
        let pin = sample(&mut t, 500, 1., mid);
        let before = pin.rasterize().unwrap();
        assert_eq!(groups(), 0);
        p.apply(
            &table(1, 1, &[(1, parent(800.))], &[record(1, 0, 1, &[2, 3])]),
            2.,
        )
        .unwrap()
        .install_at(&mut t, ms(500));
        sample(&mut t, 500, 2., mid);
        assert_eq!(groups(), 1);
        assert!(
            p.apply(&set(1, 1, block(&[vec![1, 0], px(2, 20.)])), 2.)
                .is_err()
        );
        sample(&mut t, 750, 2., later);
        assert_eq!(groups(), 0);
        sample(&mut t, 1000, 2., 400.);
        t.motion_endpoints().observe(ms(1000));
        assert!(!t.motion_active());
        assert_eq!(pin.rasterize().unwrap(), before);
    }
}

#[test]
fn a_rebound_plain_width_cannot_use_an_old_fill_boundary_receipt() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let mut enter = keyframes(
        &[block(&[px(1, 20.)]), block(&[vec![1, 0]])],
        1000.,
        "linear",
        &[0],
    );
    enter[0] = 66;
    let attrs = |w, policy: Option<Bytes>| {
        block(
            &[px(1, w), px(2, 20.), color([255, 0, 0]), vec![40, 1]]
                .into_iter()
                .chain(policy)
                .collect::<Vec<_>>(),
        )
    };
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&row(attrs(70., Some(enter))), 1.)
        .unwrap()
        .install_at(&mut t, at);
    verify(&frame(&mut t, at), 20);
    t.motion_endpoints().observe(at);
    let pin = frame(&mut t, ms(1000));
    verify(&pin, 300);
    let retired = t.motion_endpoints();
    p.apply(&set(2, 4, attrs(90., None)), 1.)
        .unwrap()
        .install_at(&mut t, ms(1010));
    retired.observe(ms(1100));
    assert!(t.motion_active());
    verify(&frame(&mut t, ms(1200)), 300);
    t.motion_endpoints().observe(ms(1200));
    assert!(t.motion_active());
    verify(&frame(&mut t, ms(1210)), 90);
    t.motion_endpoints().observe(ms(1210));
    assert!(!t.motion_active());
    verify(&pin, 300);
}

#[test]
fn a_fill_entrance_uses_the_inner_offer_gaps_and_bounded_peer_of_ordinary_layout() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let doc = |width, active| {
        let mut fields = vec![width, px(2, 8.), color([255, 0, 0]), vec![40, 1]];
        if active {
            let mut enter = keyframes(
                &[block(&[px(1, 40.)]), block(&[vec![1, 0]])],
                1000.,
                "linear",
                &[0],
            );
            enter[0] = 66;
            fields.push(enter);
        }
        upload(&[
            node(
                1,
                1,
                block(&[
                    px(1, 600.),
                    px(2, 28.),
                    [vec![3, 0], 10f64.to_be_bytes().to_vec()].concat(),
                    number(4, 10.),
                ]),
                &[2, 3, 4],
            ),
            node(2, 4, block(&fields), &[]),
            node(
                3,
                4,
                block(&[
                    [vec![1, 4, 0, 2], 80f64.to_be_bytes().to_vec()].concat(),
                    px(2, 8.),
                    color([0, 255, 0]),
                    vec![40, 1],
                ]),
                &[],
            ),
            node(
                4,
                4,
                block(&[
                    [vec![1, 3], 2f64.to_be_bytes().to_vec()].concat(),
                    px(2, 8.),
                    color([0, 0, 255]),
                    vec![40, 1],
                ]),
                &[],
            ),
        ])
    };
    let mut t = Tree::for_session(0);
    Publisher::new(0)
        .apply(&doc(vec![1, 0], true), 2.)
        .unwrap()
        .install_at(&mut t, at);
    for (n, w) in [(0, 40.), (500, 100.), (1000, 160.)] {
        t.sample_motion(ms(n));
        t.refresh(1200., 56., 2.).unwrap();
        let s = t.seal().unwrap();
        let mut d = Tree::default();
        d.upload(&doc(if n == 1000 { vec![1, 0] } else { px(1, w) }, false))
            .unwrap();
        d.refresh(1200., 56., 2.).unwrap();
        let plain = d.seal().unwrap();
        assert_eq!(s.rasterize().unwrap(), plain.rasterize().unwrap());
        let x = (110. + w) * 2. + 4.;
        let (_, id, u, v) = s.hits.target_at(s.viewport, x as f32, 24.).unwrap();
        assert_eq!((id, u, v), (4, 2., 2.));
        t.motion_endpoints().observe(ms(n));
    }
    assert!(!t.motion_active());
}

mod handoff;
