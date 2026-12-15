use super::*;

fn owner(width: Bytes, height: Bytes, policy: bool) -> Bytes {
    block(
        &[width, height, color([255, 0, 0]), vec![40, 1]]
            .into_iter()
            .chain(policy.then(|| sidebar::policy("height", 1000., "linear")))
            .collect::<Vec<_>>(),
    )
}
fn driver() -> Bytes {
    keyframes(
        &[block(&[px(1, 80.)]), block(&[vec![1, 0]])],
        2000.,
        "linear",
        &[1],
    )
}
fn doc(kind: u8, card: Bytes) -> Bytes {
    let cells = (3..11).collect::<Vec<_>>();
    upload(
        &[
            node(1, 1, block(&[px(1, 600.), px(2, 240.)]), &[2]),
            node(2, kind, card, &cells),
        ]
        .into_iter()
        .chain(cells.iter().map(|&id| {
            node(
                id,
                4,
                block(&[px(1, 40.), px(2, 20.), color([0, 0, 255]), vec![40, 1]]),
                &[],
            )
        }))
        .collect::<Vec<_>>(),
    )
}
fn compare(t: &mut Tree, kind: u8, at: Instant, scale: f32, w: f64, h: f64) -> paint::Scene {
    let mut plain = Tree::default();
    plain
        .upload_scaled(&doc(kind, owner(px(1, w), px(2, h), false)), scale)
        .unwrap();
    let view = (600. * scale, 240. * scale);
    plain.refresh(view.0, view.1, scale).unwrap();
    t.sample_motion(at);
    t.refresh(view.0, view.1, scale).unwrap();
    for (id, r) in plain.frames() {
        assert_eq!(
            t.layers.frames[t.elements.ids[&id]], r,
            "{kind} {scale} {id} {w} {h}"
        );
    }
    let s = t.seal().unwrap();
    let reference = plain.seal().unwrap();
    assert!(s.rasterize().unwrap() == reference.rasterize().unwrap());
    for y in 0..view.1 as usize {
        for x in [5., 39., 42., 165., 310.] {
            let hit = |s: &paint::Scene| {
                s.hits
                    .target_at(s.viewport, x * scale, y as f32 + 0.5)
                    .map(|(_, id, u, v)| (id, u, v))
            };
            assert_eq!(hit(&s), hit(&reference));
        }
    }
    s
}
fn show(t: &Tree, s: &paint::Scene, at: Instant) {
    s.size_frame.observe(at);
    t.motion_endpoints().observe(at);
}
#[test]
fn a_width_loop_reflows_the_current_content_goal_without_restarting_either_clock() {
    for scale in [0.5, 1., 2.] {
        for kind in [2, 3] {
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            let initial = doc(kind, owner(driver(), px(2, 200.), true));
            p.apply(&initial, scale).unwrap().install_at(&mut t, start);
            let old = compare(&mut t, kind, start, scale, 80., 200.);
            show(&t, &old, start);
            let pin = old.rasterize().unwrap();
            p.apply(&set(2, kind, owner(driver(), vec![2, 1], true)), scale)
                .unwrap()
                .install_at(&mut t, start);
            let first = compare(&mut t, kind, start, scale, 80., 200.);
            let receipt = first.size_frame.single_run();
            show(&t, &first, start);
            for (ms, lines) in [
                (250, 3.),
                (500, 2.),
                (750, 2.),
                (1000, 1.),
                (1500, 1.),
                (2000, 4.),
                (2500, 2.),
            ] {
                let w = 80. + 520. * (ms % 2000) as f64 / 2000.;
                let target = if kind == 2 { lines * 20. } else { 160. };
                let h = 200. + (target - 200.) * (ms as f64 / 1000.).min(1.);
                let s = compare(&mut t, kind, at(ms), scale, w, h);
                assert!(receipt.ptr_eq(&s.size_frame.single_run()));
                show(&t, &s, at(ms));
                assert!(t.motion_active());
            }
            assert!(old.rasterize().unwrap() == pin);
            let mut still = Tree::default();
            still
                .upload_scaled(&doc(kind, owner(driver(), vec![2, 1], true)), scale)
                .unwrap();
            compare(
                &mut still,
                kind,
                start,
                scale,
                80.,
                if kind == 2 { 80. } else { 160. },
            );
        }
    }
}
