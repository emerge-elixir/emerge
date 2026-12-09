//! `layout/tests/animation_groups.rs` on main: a nested natural parent reads
//! its actual child, and a fill branch reads the resulting residual. Neither
//! unanimated parent acquires a clock.
use super::*;

fn owner(axis: u8, size: Bytes, rgb: [u8; 3]) -> Bytes {
    block(&[size, px(3 - axis, 40.), color(rgb), vec![40, 1]])
}
fn scene(axis: u8, size: Bytes, peer: bool) -> Bytes {
    let linear = if axis == 1 { 1 } else { 3 };
    let host = |len| block(&[len, px(3 - axis, 40.)]);
    let mut nodes = vec![
        node(
            1,
            linear,
            host(px(axis, 600.)),
            if peer { &[2, 3] } else { &[2] },
        ),
        node(2, linear, host(vec![axis, 1]), &[4]),
        node(4, 4, owner(axis, size, [255, 0, 0]), &[]),
    ];
    if peer {
        nodes.extend([
            node(3, linear, host(vec![axis, 0]), &[5]),
            node(5, 4, owner(axis, vec![axis, 0], [0, 0, 255]), &[]),
        ]);
    }
    upload(&nodes)
}

#[test]
fn unanimated_ancestors_exchange_sampled_child_demand_and_residual_offer() {
    let start = Instant::now();
    for axis in [1, 2] {
        let xy = |a, b| if axis == 1 { (a, b) } else { (b, a) };
        for scale in [0.5, 1., 2.] {
            for peer in [false, true] {
                let mut t = Tree::for_session(0);
                let mut p = Publisher::new(0);
                let goal = if peer { 200. } else { 120. };
                let (w, h) = xy(620. * scale, 40. * scale);
                let refresh = |t: &mut Tree| {
                    t.refresh(w, h, scale).unwrap();
                    t.seal().unwrap()
                };
                p.apply(&scene(axis, px(axis, 40.), peer), scale)
                    .unwrap()
                    .install_at(&mut t, start);
                let pin = refresh(&mut t);
                let old = pin.rasterize().unwrap();
                let motion = keyframes(
                    &[block(&[px(axis, 40.)]), block(&[px(axis, goal)])],
                    1000.,
                    "linear",
                    &[0],
                );
                p.apply(&set(4, 4, owner(axis, motion, [255, 0, 0])), scale)
                    .unwrap()
                    .install_at(&mut t, start);
                for ms in [0, 250, 500, 750, 1000] {
                    let now = start + Duration::from_millis(ms);
                    t.sample_motion(now);
                    let s = refresh(&mut t);
                    let n = 40. + (goal - 40.) * ms as f64 / 1000.;
                    let mut plain = Tree::default();
                    plain
                        .upload_scaled(&scene(axis, px(axis, n), peer), scale)
                        .unwrap();
                    assert!(s.rasterize().unwrap() == refresh(&mut plain).rasterize().unwrap());
                    let size = |id| {
                        let f = t.layers.frames[t.elements.ids[&id]];
                        xy(f.width, f.height).0 / scale
                    };
                    assert_eq!((size(2), size(4)), (n as f32, n as f32));
                    if peer {
                        assert_eq!((size(3), size(5)), (600. - n as f32, 600. - n as f32));
                    }
                    for i in 0..(620. * scale) as usize {
                        let u = (i as f32 + 0.5) / scale;
                        let (x, y) = xy(u * scale, 2. * scale);
                        let hit = s
                            .hits
                            .target_at(s.viewport, x, y)
                            .map(|(_, id, a, b)| (id, if axis == 1 { a } else { b }));
                        let want = if f64::from(u) < n {
                            Some((4, f64::from(u)))
                        } else if peer && u < 600. {
                            Some((5, f64::from(u) - n))
                        } else {
                            None
                        };
                        assert_eq!(hit, want);
                    }
                    t.motion_endpoints().observe(now);
                }
                assert!(!t.motion_active());
                if !peer {
                    // Reference negative control: a retained 40px parent box
                    // is not the 120px content demand of its current child.
                    let linear = if axis == 1 { 1 } else { 3 };
                    for (field, expected) in [
                        (px(axis, 40.), 40.),   // stale box
                        (vec![axis, 1], 120.),  // ordinary current demand
                        (px(axis, 120.), 120.), // replay the refreshed extent
                    ] {
                        p.apply(&set(2, linear, block(&[field, px(3 - axis, 40.)])), scale)
                            .unwrap()
                            .install_at(&mut t, start + Duration::from_secs(1));
                        drop(refresh(&mut t));
                        let f = t.layers.frames[t.elements.ids[&2]];
                        assert_eq!(xy(f.width, f.height).0 / scale, expected);
                    }
                }
                assert!(pin.rasterize().unwrap() == old);
            }
        }
    }
}
