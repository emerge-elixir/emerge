use super::*;

const WORDS: &str = "Content can grow, wrap, or disappear. The row below follows its height.";
fn owner(height: Bytes, policy: bool) -> Bytes {
    block(
        &[vec![1, 0], height, color([48, 64, 104]), vec![40, 1]]
            .into_iter()
            .chain(policy.then(|| sidebar::policy("height", 1000., "linear")))
            .collect::<Vec<_>>(),
    )
}
fn body(open: bool) -> Vec<Bytes> {
    if open {
        vec![
            node(
                4,
                7,
                block(&[
                    vec![1, 0],
                    [vec![3, 0], 8f64.to_be_bytes().to_vec()].concat(),
                    number(16, 14.),
                ]),
                &[5],
            ),
            node(5, 5, text(WORDS), &[]),
        ]
    } else {
        vec![node(6, 6, block(&[]), &[])]
    }
}
pub(in crate::tree::tests) fn panel(open: bool, height: Option<f64>) -> Bytes {
    preview(open, height, false)
}
fn preview(open: bool, height: Option<f64>, viewport_host: bool) -> Bytes {
    let mut nodes = if viewport_host {
        vec![
            node(7, 4, block(&[vec![1, 0], vec![2, 0]]), &[1]),
            node(1, 3, block(&[vec![1, 0], vec![6, 1]]), &[2, 3]),
        ]
    } else {
        vec![node(1, 3, block(&[vec![1, 0]]), &[2, 3])]
    };
    nodes.push(node(
        2,
        if height.is_some() { 3 } else { 4 },
        owner(height.map_or(vec![2, 1], |h| px(2, h)), height.is_none()),
        &[if open { 4 } else { 6 }],
    ));
    nodes.extend(body(open));
    nodes.push(node(
        3,
        4,
        block(&[vec![1, 0], px(2, 12.), color([0, 0, 255]), vec![40, 1]]),
        &[],
    ));
    upload(&nodes)
}
pub(in crate::tree::tests) fn toggle(open: bool) -> Bytes {
    // Replace just the ordinary child. The owner declaration stays resident.
    let mut nodes = vec![edges(2, 4, &[if open { 4 } else { 6 }])];
    nodes.extend(body(open));
    patch(2, 2, &nodes)
}
fn natural(w: f32, scale: f32) -> f32 {
    let mut d = Tree::default();
    d.upload(&panel(true, None)).unwrap();
    d.refresh(w, 400. * scale, scale).unwrap();
    d.layers.frames[d.elements.ids[&2]].height
}
fn verify(t: &mut Tree, at: Instant, scale: f32, w: f32, open: bool, h: f32) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(w, 400. * scale, scale).unwrap();
    let host = t.layers.frames[t.elements.ids[&2]];
    let follower = t.layers.frames[t.elements.ids[&3]];
    assert!(
        (host.height - h).abs() < 0.001 && (follower.y - h).abs() < 0.001,
        "scale {scale} width {w} expected {h}, host={host:?} following={follower:?}"
    );
    let s = t.seal().unwrap();
    let mut d = Tree::default();
    d.upload(&panel(open, Some(f64::from(h / scale)))).unwrap();
    d.refresh(w, 400. * scale, scale).unwrap();
    let cold = d.seal().unwrap();
    assert!(
        s.rasterize().unwrap() == cold.rasterize().unwrap(),
        "raster differs at {h}"
    );
    for y in 0..(h.ceil() as usize + 20) {
        let hit = |s: &paint::Scene| {
            s.hits
                .target_at(s.viewport, 5., y as f32 + 0.5)
                .map(|(_, id, x, y)| (id, x, y))
        };
        assert_eq!(hit(&s), hit(&cold));
    }
    s
}
#[test]
fn a_wrapping_paragraph_charges_sampled_height_and_reverses_from_displayed_geometry() {
    for scale in [0.5, 1., 2.] {
        let w = 160. * scale;
        let dest = natural(w, scale);
        assert!(dest > natural(w * 2., scale));
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&panel(false, None), scale)
            .unwrap()
            .install_at(&mut t, start);
        let first = verify(&mut t, start, scale, w, false, 0.);
        first.size_frame.observe(start);
        p.apply(&toggle(true), scale)
            .unwrap()
            .install_at(&mut t, at(100));
        verify(&mut t, at(100), scale, w, true, 0.)
            .size_frame
            .observe(at(100));
        let half = verify(&mut t, at(600), scale, w, true, dest / 2.);
        half.size_frame.observe(at(600));
        let pin = half.rasterize().unwrap();
        drop(verify(&mut t, at(850), scale, w, true, dest * 0.75));
        p.apply(&toggle(false), scale)
            .unwrap()
            .install_at(&mut t, at(850));
        verify(&mut t, at(850), scale, w, false, dest / 2.)
            .size_frame
            .observe(at(850));
        verify(&mut t, at(1350), scale, w, false, dest / 4.)
            .size_frame
            .observe(at(1350));
        verify(&mut t, at(1850), scale, w, false, 0.)
            .size_frame
            .observe(at(1850));
        assert!(!t.motion_active());
        assert_eq!(half.rasterize().unwrap(), pin);
    }
}

#[test]
fn a_display_width_change_retargets_the_wrapped_height_without_a_model_edit() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&panel(true, None), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let a = natural(160., 1.);
    let b = natural(320., 1.);
    assert!(a > b);
    let first = verify(&mut t, start, 1., 160., true, a);
    first.size_frame.observe(start);
    assert!(!t.motion_active());
    let pin = first.rasterize().unwrap();
    let source = verify(&mut t, at(100), 1., 320., true, a);
    source.size_frame.observe(at(100));
    let attrs = |change: bool| {
        block(
            &[vec![1, 0], vec![2, 1], color([48, 64, 104]), vec![40, 1]]
                .into_iter()
                .chain(change.then(|| sidebar::policy("height", 2000., "linear")))
                .collect::<Vec<_>>(),
        )
    };
    p.apply(&set(2, 4, attrs(true)), 1.)
        .unwrap()
        .install_at(&mut t, at(350));
    let mid = (a + b) / 2.;
    let half = verify(&mut t, at(600), 1., 320., true, mid);
    half.size_frame.observe(at(600));
    // Withdrawal (at the very same time) restores the plain, wrapped height.
    p.apply(&set(2, 4, attrs(false)), 1.)
        .unwrap()
        .install_at(&mut t, at(600));
    verify(&mut t, at(600), 1., 320., true, b);
    assert!(!t.motion_active());
    assert!(p.apply(&set(2, 4, attrs(true)), 1.).is_err());
    // New attachment: no displayed source from the removed owner's receipt.
    p.apply(&patch(1, 1, &[edges(1, 3, &[])]), 1.)
        .unwrap()
        .install_at(&mut t, at(610));
    p.apply(&super::super::at(panel(false, None), 1), 1.)
        .unwrap()
        .install_at(&mut t, at(620));
    verify(&mut t, at(620), 1., 160., false, 0.);
    assert_eq!(first.rasterize().unwrap(), pin);
}

#[test]
fn refused_accordion_body_and_ancestor_edits_preserve_the_displayed_run() {
    use super::super::attribute_table::{record, table};
    let good = panel(true, None);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let mut d = Tree::default();
    d.upload(&good).unwrap();
    let saved = d.encode();
    let now = Instant::now();
    let at = |ms| now + Duration::from_millis(ms);
    let a = natural(160., 1.);
    let b = natural(320., 1.);
    p.apply(&good, 1.).unwrap().install_at(&mut t, now);
    verify(&mut t, now, 1., 160., true, a)
        .size_frame
        .observe(now);
    let source = verify(&mut t, at(100), 1., 320., true, a);
    source.size_frame.observe(at(100));
    let pin = source.rasterize().unwrap();
    let bad_text = block(&[number(78, 2.), text(WORDS)[2..].to_vec()]);
    for bad in [
        set(4, 7, block(&[vec![1, 0], vec![2, 0]])),
        set(5, 5, bad_text.clone()),
        table(5, 5, &[(5, bad_text)], &[record(5, 0, 5, &[])]),
        set(1, 3, block(&[vec![1, 1]])),
        set(1, 3, block(&[vec![1, 0], number(78, 131072.)])),
        set(2, 4, owner(px(2, 36.), true)),
        upload(&[
            node(8, 4, owner(vec![2, 1], true), &[7]),
            node(7, 6, block(&[]), &[]),
        ]),
        table(
            0,
            8,
            &[(4, owner(vec![2, 1], true)), (6, block(&[]))],
            &[record(8, 0, 4, &[7]), record(7, 1, 6, &[])],
        ),
    ] {
        assert!(p.apply(&bad, 1.).is_err());
        assert!(d.patch(&bad).is_err());
        assert_eq!(d.encode(), saved);
    }
    verify(&mut t, at(600), 1., 320., true, (a + b) / 2.)
        .size_frame
        .observe(at(600));
    verify(&mut t, at(1100), 1., 320., true, b)
        .size_frame
        .observe(at(1100));
    assert!(!t.motion_active());
    assert_eq!(source.rasterize().unwrap(), pin);
}

#[test]
fn five_readers_keep_their_own_reflow_across_a_scale_and_width_change() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&panel(true, None), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let a = natural(160., 1.);
    verify(&mut t, start, 1., 160., true, a)
        .size_frame
        .observe(start);
    assert!(t.layout(640., 800., 131072.).is_err());
    let from = 2. * a;
    let to = natural(640., 2.);
    assert!(from > to);
    let pins: Vec<_> = [(100, 0.), (350, 0.25), (600, 0.5), (850, 0.75), (1100, 1.)]
        .into_iter()
        .map(|(ms, f)| {
            let s = verify(&mut t, at(ms), 2., 640., true, from + (to - from) * f);
            s.size_frame.observe(at(ms));
            let pixels = s.rasterize().unwrap();
            (s, pixels)
        })
        .collect();
    assert!(!t.motion_active());
    for (s, pixels) in pins {
        assert_eq!(s.rasterize().unwrap(), pixels);
    }
}

#[test]
fn a_viewport_height_host_repositions_the_following_row_without_restarting_reflow() {
    let start = Instant::now();
    for scale in [0.5, 1., 2.] {
        let w = 160. * scale;
        let goal = natural(w, scale);
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&preview(false, None, true), scale)
            .unwrap()
            .install_at(&mut t, start);
        let mut pin = None;
        for (ms, room, open, portion) in [
            (0, 240., false, 0.),
            (100, 240., true, 0.),
            (600, 240., true, 0.5),
            (850, 320., true, 0.75),
            (975, 24., true, 0.875), // child demand exceeds the viewport
            (1100, 320., true, 1.),
            (1200, 320., false, 1.),
            (1700, 240., false, 0.5),
            (2200, 240., false, 0.),
        ] {
            let at = start + Duration::from_millis(ms);
            if ms == 100 || ms == 1200 {
                p.apply(&toggle(open), scale)
                    .unwrap()
                    .install_at(&mut t, at);
            } else if ms == 850 {
                // Losing the host proof must recheck the kept Column and body.
                let overlay = nearby::mounted(edges(7, 4, &[]), &[(6, 1)]);
                for invalid in [
                    set(7, 4, block(&[vec![1, 0], vec![2, 1]])),
                    patch(7, 7, &[overlay]),
                ] {
                    let error = p.apply(&invalid, scale).err().expect("lost accordion host");
                    assert!(error.contains("content height change"), "{error}");
                }
            }
            t.sample_motion(at);
            t.refresh(w, room * scale, scale).unwrap();
            let s = t.seal().unwrap();
            let h = goal * portion;
            let rect = |id| t.layers.frames[t.elements.ids[&id]];
            assert_eq!(rect(7).height, room * scale);
            assert_eq!(rect(2).height, h);
            assert_eq!(rect(3).y, (room * scale - 12. * scale + h) / 2.);
            let mut plain = Tree::default();
            plain
                .upload_scaled(&preview(open, Some(f64::from(h / scale)), true), scale)
                .unwrap();
            plain.refresh(w, room * scale, scale).unwrap();
            let expected = plain.seal().unwrap();
            let pixels = s.rasterize().unwrap();
            assert!(pixels == expected.rasterize().unwrap());
            for i in 0..(room * scale) as usize {
                let hit = |scene: &paint::Scene| {
                    scene
                        .hits
                        .target_at(scene.viewport, 2., i as f32 + 0.5)
                        .map(|(_, id, x, y)| (id, x, y))
                };
                assert_eq!(hit(&s), hit(&expected));
            }
            s.size_frame.observe(at);
            if ms == 600 {
                pin = Some((s, pixels));
            }
        }
        assert!(!t.motion_active());
        let (s, pixels) = pin.unwrap();
        assert!(pixels == s.rasterize().unwrap());
    }
}

#[test]
fn changing_a_closed_columns_host_rechecks_the_content_height_policy() {
    let host = |height| block(&[vec![1, 0], height]);
    let full = upload(&[
        node(1, 4, host(px(2, 150.)), &[2]),
        node(2, 3, block(&[vec![1, 0]]), &[3]),
        node(3, 4, owner(vec![2, 1], true), &[4]),
        node(4, 6, block(&[]), &[]),
    ]);
    let mut p = Publisher::new(0);
    let mut d = Tree::default();
    d.upload(&full).unwrap();
    p.apply(&full, 1.).unwrap();
    let bad = set(1, 4, host(vec![2, 1]));
    let saved = d.encode();
    assert!(p.apply(&bad, 1.).is_err());
    assert!(d.patch(&bad).is_err());
    assert_eq!(d.encode(), saved);
}

#[test]
fn two_panels_in_one_column_charge_their_independent_display_clocks() {
    let host = owner(vec![2, 1], true);
    let empty = block(&[]);
    let initial = upload(&[
        node(1, 3, block(&[vec![1, 0]]), &[2, 12, 3]),
        node(2, 4, host.clone(), &[6]),
        node(6, 6, empty.clone(), &[]),
        node(12, 4, host, &[16]),
        node(16, 6, empty, &[]),
        node(
            3,
            4,
            block(&[vec![1, 0], px(2, 10.), color([0, 0, 255]), vec![40, 1]]),
            &[],
        ),
    ]);
    let first = toggle(true);
    let second = patch(
        12,
        12,
        &[
            edges(12, 4, &[14]),
            node(14, 7, block(&[vec![1, 0]]), &[15]),
            node(15, 5, text("One line"), &[]),
        ],
    );
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = Instant::now();
    let a = natural(160., 1.);
    let mut cold = Tree::default();
    cold.upload(&initial).unwrap();
    cold.patch(&second).unwrap();
    cold.refresh(160., 400., 1.).unwrap();
    let b = cold.layers.frames[cold.elements.ids[&12]].height;
    assert!(b > 0.);
    let mut step = |wire: Option<&Bytes>, ms, ha: f32, hb: f32| {
        let at = start + Duration::from_millis(ms);
        if let Some(w) = wire {
            p.apply(w, 1.).unwrap().install_at(&mut t, at);
        }
        t.sample_motion(at);
        t.refresh(160., 400., 1.).unwrap();
        let rect = |id| t.layers.frames[t.elements.ids[&id]];
        assert!(
            (rect(2).height - ha).abs() < 0.001
                && (rect(12).height - hb).abs() < 0.001
                && (rect(3).y - ha - hb).abs() < 0.001
        );
        let y = rect(3).y + 3.;
        let s = t.seal().unwrap();
        assert_eq!(s.hits.target_at(s.viewport, 1., y).unwrap().1, 3);
        s.size_frame.observe(at);
    };
    step(Some(&initial), 0, 0., 0.);
    step(Some(&first), 100, 0., 0.);
    step(Some(&second), 600, a / 2., 0.);
    step(None, 1100, a, b / 2.);
    step(None, 1600, a, b);
    assert!(!t.motion_active());
}

#[test]
fn regular_content_height_key_reads_the_current_wrap_at_an_unchanged_phase() {
    let at = Instant::now();
    let half = at + Duration::from_millis(50);
    let reg = keyframes(
        &[block(&[px(2, 10.)]), block(&[vec![2, 1]])],
        100.,
        "linear",
        &[0],
    );
    let make = |height: Option<f64>| {
        let fields = [
            vec![1, 0],
            height.map_or(vec![2, 1], |v| px(2, v)),
            color([48, 64, 104]),
            vec![40, 1],
        ]
        .into_iter()
        .chain(height.is_none().then(|| reg.clone()))
        .collect::<Vec<_>>();
        let mut nodes = vec![
            node(1, 3, block(&[vec![1, 0], px(2, 400.)]), &[2, 3]),
            node(2, 4, block(&fields), &[4]),
        ];
        nodes.extend(body(true));
        nodes.push(node(
            3,
            4,
            block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
            &[],
        ));
        upload(&nodes)
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&make(None), 1.).unwrap().install_at(&mut t, at);
    for (time, w, u) in [
        (at, 320., 0.),
        (half, 320., 0.5),
        (half, 160., 0.5),
        (at + Duration::from_millis(100), 160., 1.),
    ] {
        t.sample_motion(time);
        t.refresh(w, 400., 1.).unwrap();
        let s = t.seal().unwrap();
        let h = 10. + (natural(w, 1.) - 10.) * u;
        assert_eq!(t.layers.frames[t.elements.ids[&3]].y, h, "width {w} u={u}");
        let mut d = Tree::default();
        d.upload(&make(Some(h as f64))).unwrap();
        d.refresh(w, 400., 1.).unwrap();
        let plain = d.seal().unwrap();
        assert!(s.rasterize().unwrap() == plain.rasterize().unwrap());
        for y in 0..400 {
            let hit = |s: &paint::Scene| {
                s.hits
                    .target_at(s.viewport, 5., y as f32 + 0.5)
                    .map(|(_, i, x, y)| (i, x, y))
            };
            assert_eq!(hit(&s), hit(&plain));
        }
        t.motion_endpoints().observe(time);
    }
}

mod column;
