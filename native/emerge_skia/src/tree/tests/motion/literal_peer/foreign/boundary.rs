use super::*;

#[test]
fn a_finite_fill_releases_at_a_literal_reset_even_when_the_opportunity_is_lost() {
    for (axis, shape) in [(1, 1), (2, 3)] {
        let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
        let parent = |extent| block(&[px(axis, extent), px(3 - axis, 12.)]);
        let finite = block(&[
            vec![axis, 0],
            px(3 - axis, 12.),
            color([255, 0, 0]),
            vec![40, 1],
            keyframes(
                &[block(&[px(axis, 40.)]), block(&[vec![axis, 0]])],
                1000.,
                "ease_in",
                &[0],
            ),
        ]);
        let wire = upload(&[
            node(1, shape, parent(600.), &[2, 3]),
            node(2, 4, finite, &[]),
            node(3, 4, looping(axis, 40., 140., 1000., "linear"), &[]),
        ]);
        for sparse in [false, true] {
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(0);
            p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
            let check = |t: &mut Tree, ms, room: f32, peer: f32, install| {
                let now = at(ms);
                t.sample_motion(now);
                let (w, h) = xy(room, 12.);
                t.refresh(w, h, 1.).unwrap();
                let s = t.seal().unwrap();
                let target = room - peer;
                let red = 40. + (target - 40.) * (ms as f32 / 1000.).min(1.).powi(3);
                let expected = [red, peer];
                let pixels = s.rasterize().unwrap();
                let mut left = 0.;
                for ((id, width), rgba) in [2, 3]
                    .into_iter()
                    .zip(expected)
                    .zip([[255, 0, 0, 255], [0, 0, 255, 255]])
                {
                    let f = t.layers.frames[t.elements.ids[&id]];
                    let actual = xy(f.width, f.height).0;
                    assert!(
                        (actual - width).abs() < 0.002,
                        "{axis} {ms} {id}: {actual} != {width}"
                    );
                    for pos in [left + 2., left + width - 2.] {
                        let (x, y) = xy(pos, 3.);
                        let (_, hit, u, v) = s.hits.target_at(s.viewport, x, y).unwrap();
                        assert_eq!(hit, id);
                        assert!((xy(u as f32, v as f32).0 - (pos - left)).abs() < 0.002);
                        assert_eq!(
                            pixels.as_chunks::<4>().0[y as usize * w as usize + x as usize],
                            rgba
                        );
                    }
                    left += width;
                }
                if install {
                    t.motion_endpoints().observe(now);
                }
                s
            };
            check(&mut t, 0, 600., 40., true);
            let pinned = check(&mut t, 500, 600., 90., true);
            let before = pinned.rasterize().unwrap();
            if !sparse {
                check(&mut t, 999, 600., 139.9, true);
            }
            p.apply(&set(1, shape, parent(800.)), 1.)
                .unwrap()
                .install_at(&mut t, at(1000));
            if !sparse {
                check(&mut t, 1000, 800., 40., false);
            }
            check(&mut t, 1001, 800., 40.1, true);
            check(&mut t, 1250, 800., 65., true);
            p.apply(&set(3, 4, static_owner(axis, 100., [0, 0, 255])), 1.)
                .unwrap()
                .install_at(&mut t, at(1250));
            check(&mut t, 1250, 800., 100., true);
            assert!(!t.motion_active());
            assert!(pinned.rasterize().unwrap() == before);
        }
    }
}
