//! Regular pixel keys describe logical lengths, even across a move.
use super::*;

fn frame(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(200., 240., 1.).unwrap();
    t.seal().unwrap()
}

fn compare(t: &Tree, s: &paint::Scene, wire: Bytes, tag: Attachment) {
    let mut cold = Tree::default();
    cold.upload(&wire).unwrap();
    let plain = frame(&mut cold, Instant::now());
    for (&id, &k) in &cold.elements.ids {
        assert_eq!(
            t.layers.frames[t.elements.ids[&id]], cold.layers.frames[k],
            "owner {id}"
        );
    }
    assert!(s.rasterize().unwrap() == plain.rasterize().unwrap());
    let mut found = false;
    for x in (0..200).step_by(3) {
        for y in (0..240).step_by(3) {
            let pick = |scene: &paint::Scene| {
                scene
                    .hits
                    .target_at(scene.viewport, x as f32 + 0.5, y as f32 + 0.5)
            };
            let hit = pick(s);
            if let Some((key, 2, ..)) = hit {
                assert_eq!(key, tag);
                found = true;
            }
            assert_eq!(
                hit.map(|(_, id, u, v)| (id, u, v)),
                pick(&plain).map(|(_, id, u, v)| (id, u, v))
            );
        }
    }
    assert!(found);
}

#[test]
fn a_numeric_move_rebases_the_live_extent_before_turning_and_charging_its_new_lane() {
    for (axis, kind) in [(1, 1), (2, 3)] {
        for (before, after) in [(0.5, 2.), (2., 0.5)] {
            for angle in [0., 15.] {
                let doc = |moved: bool, length| {
                    let host = |scale| block(&[px(1, 100.), px(2, 96.), number(78, scale)]);
                    let peer = |id, rgb| {
                        node(
                            id,
                            4,
                            block(&[vec![1, 0], vec![2, 0], color(rgb), vec![40, 1]]),
                            &[],
                        )
                    };
                    upload(&[
                        node(1, 3, block(&[px(1, 200.), px(2, 240.)]), &[10, 20]),
                        node(10, kind, host(before), if moved { &[3] } else { &[2, 3] }),
                        node(20, kind, host(after), if moved { &[2, 4] } else { &[4] }),
                        node(
                            2,
                            4,
                            block(&[
                                length,
                                px(3 - axis, 40.),
                                number(79, angle),
                                color([255, 0, 0]),
                                vec![40, 1],
                            ]),
                            &[],
                        ),
                        peer(3, [0, 0, 255]),
                        peer(4, [0, 255, 0]),
                    ])
                };
                let mut p = Publisher::new(0);
                let mut t = Tree::for_session(0);
                let start = Instant::now();
                let at = |ms| start + Duration::from_millis(ms);
                p.apply(&doc(false, pixel_spec(axis, &[40., 80.])), 1.)
                    .unwrap()
                    .install_at(&mut t, start);
                let k = t.elements.ids[&2];
                let tag = Attachment(k, t.elements.slots[k].attachment);
                let check = |t: &mut Tree, ms, len: f64, install| {
                    let moved = ms >= 600;
                    let scale = if moved { after } else { before } as f32;
                    let s = frame(t, at(ms));
                    let (sin, cos) = (angle as f32).to_radians().sin_cos();
                    let size = t.layers.frames[k];
                    let main = if axis == 1 { size.width } else { size.height };
                    assert!((main - scale * (len as f32 * cos + 40. * sin)).abs() < 0.001);
                    compare(t, &s, doc(moved, px(axis, len)), tag);
                    if install {
                        s.size_frame.observe(at(ms));
                        t.motion_endpoints().observe(at(ms));
                    }
                    s
                };
                let solves = shapes::FillShares::take_endpoint_groups;
                solves();
                check(&mut t, 0, 40., true);
                let old = check(&mut t, 500, 60., true);
                let pixels = old.rasterize().unwrap();
                let edit = patch(
                    1,
                    1,
                    &[
                        edges(1, 3, &[10, 20]),
                        edges(10, kind, &[3]),
                        edges(20, kind, &[2, 4]),
                    ],
                );
                p.apply(&edit, 1.).unwrap().install_at(&mut t, at(600));
                check(&mut t, 600, 64., false);
                check(&mut t, 600, 64., true);
                check(&mut t, 800, 72., true);
                check(&mut t, 1000, 80., true);
                assert!(!t.motion_active());
                assert_eq!(solves(), 0);
                assert!(old.rasterize().unwrap() == pixels);
                assert!(old.hits.has_target(tag));
            }
        }
    }
}
