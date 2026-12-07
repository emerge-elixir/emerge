use super::*;

// Reference: finite_repeat_resets_source_at_cycle_boundary_without_releasing_the_group.
// A resets its own literal source, not the joint allocation or B's clock.
#[test]
fn a_finite_repeat_resets_one_pixel_charge_while_the_other_child_continues() {
    let at = Instant::now();
    for (axis, shape) in [(1, 1), (2, 3)] {
        let dim = |w, h| if axis == 1 { (w, h) } else { (h, w) };
        let fill = || vec![axis, 0];
        let repeat = |n: u32| [vec![2], n.to_be_bytes().to_vec()].concat();
        let child = |rgb, from, goal: Bytes, ms, repeat: &[u8]| {
            block(&[
                goal.clone(),
                px(3 - axis, 12.),
                color(rgb),
                vec![40, 1],
                keyframes(&[block(&[from]), block(&[goal])], ms, "linear", repeat),
            ])
        };
        let doc = upload(&[
            node(
                1,
                shape,
                block(&[px(axis, 600.), px(3 - axis, 12.)]),
                &[2, 3],
            ),
            node(
                2,
                4,
                child([255, 0, 0], px(axis, 40.), fill(), 1000., &repeat(2)),
                &[],
            ),
            node(
                3,
                4,
                child([0, 0, 255], px(axis, 40.), fill(), 3000., &[0]),
                &[],
            ),
        ]);
        for scale in [0.5, 1., 2.] {
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(&doc, scale).unwrap().install_at(&mut t, at);
            let frame = |t: &mut Tree, us, a: f32, b: f32| {
                let now = at + Duration::from_micros(us);
                t.sample_motion(now);
                let (w, h) = dim(600. * scale, 12. * scale);
                t.refresh(w, h, scale).unwrap();
                let s = t.seal().unwrap();
                let pixels = s.rasterize().unwrap();
                for (i, extent) in [(2, a), (3, b)] {
                    let f = t.layers.frames[t.elements.ids[&i]];
                    assert!(
                        (dim(f.width, f.height).0 - extent * scale).abs() < 0.001,
                        "{us}/{i}"
                    );
                }
                let pos = (a * scale).ceil() + 1.;
                let (x, y) = dim(pos, 2.);
                let index = (y as usize * w as usize + x as usize) * 4;
                assert_eq!(&pixels[index..index + 4], &[0, 0, 255, 255]);
                let (_, id, u, v) = s.hits.target_at(s.viewport, x, y).unwrap();
                assert_eq!(id, 3);
                assert!(((if axis == 1 { u } else { v }) - (pos / scale - a) as f64).abs() < 0.001);
                if a + b < 596. {
                    let (x, y) = dim(((a + b) * scale).ceil() + 1., 2.);
                    let index = (y as usize * w as usize + x as usize) * 4;
                    assert_eq!(&pixels[index..index + 4], &[0; 4]);
                    assert!(s.hits.target_at(s.viewport, x, y).is_none());
                }
                s
            };
            let groups = shapes::FillShares::take_endpoint_groups;
            groups();
            let pin = frame(&mut t, 0, 40., 40.);
            assert_eq!(groups(), 1);
            // A fill source at a later wrap depends on the other child at that
            // boundary. Do not silently repeat its original joint source.
            let weight = |w: f64| [vec![axis, 3], w.to_be_bytes().to_vec()].concat();
            let invalid = child([255, 0, 0], weight(1.), weight(3.), 1000., &repeat(2));
            let error = p.apply(&set(2, 4, invalid), scale).err().unwrap();
            assert!(
                error.contains("requires passive allocation peers"),
                "{error}"
            );
            let old = pin.rasterize().unwrap();
            t.motion_endpoints().observe(at);
            for (us, a, b) in [
                (500000, 170., 83.333336),
                (999999, 299.99973, 126.66657),
                (1000000, 40., 126.66667),
                (1500000, 170., 170.),
                (2000000, 300., 213.33334),
                (2500000, 300., 256.66666),
                (3000000, 300., 300.),
            ] {
                frame(&mut t, us, a, b);
                t.motion_endpoints().observe(at + Duration::from_micros(us));
                assert_eq!(groups(), 0);
                assert_eq!(t.motion_active(), us < 3000000);
            }
            assert_eq!(pin.rasterize().unwrap(), old);
        }
    }
}

#[test]
fn finite_sibling_cycles_can_miss_different_wraps_without_restarting_each_other() {
    use crate::tree::tests::attribute_table::{record, table};
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let owner = |n, period, ink| {
        block(&[
            vec![1, 0],
            px(2, 8.),
            color(ink),
            vec![40, 1],
            keyframes(
                &[block(&[px(1, 40.)]), block(&[vec![1, 0]])],
                period,
                "linear",
                &[2, 0, 0, 0, n],
            ),
        ])
    };
    let doc = table(
        0,
        1,
        &[
            (1, block(&[px(1, 600.), px(2, 8.)])),
            (4, owner(3, 1000., [255, 0, 0])),
            (4, owner(2, 1300., [0, 0, 255])),
        ],
        &[
            record(1, 0, 1, &[2, 3]),
            record(2, 1, 4, &[]),
            record(3, 2, 4, &[]),
        ],
    );
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&doc, 1.).unwrap().install_at(&mut t, at);
    let frame = |t: &mut Tree, n, widths: [f32; 2]| {
        t.sample_motion(ms(n));
        t.refresh(600., 8., 1.).unwrap();
        let s = t.seal().unwrap();
        for (id, w) in [2, 3].into_iter().zip(widths) {
            assert_eq!(t.layers.frames[t.elements.ids[&id]].width, w, "{n}");
        }
        let pos = widths[0] + 1.;
        assert_eq!(
            s.hits
                .target_at(s.viewport, pos, 2.)
                .map(|(_, i, x, _)| (i, x)),
            Some((3, 1.))
        );
        s
    };
    frame(&mut t, 0, [40., 40.]);
    t.motion_endpoints().observe(at);
    let pin = frame(&mut t, 500, [170., 140.]);
    // Jump over A's first reset to B's exact wrap, then over A's second.
    frame(&mut t, 1300, [118., 40.]);
    frame(&mut t, 2600, [196., 300.]);
    let retired = t.motion_endpoints();
    // B's replacement is a different policy. A discarded terminal frame of
    // its predecessor must not start the replacement; A still holds at 300.
    p.apply(&set(3, 4, owner(3, 1300., [0, 0, 255])), 1.)
        .unwrap()
        .install_at(&mut t, ms(2601));
    retired.observe(ms(2700));
    frame(&mut t, 3000, [300., 40.]);
    t.motion_endpoints().observe(ms(3000));
    frame(&mut t, 3650, [300., 170.]);
    frame(&mut t, 5600, [300., 40.]);
    frame(&mut t, 6900, [300., 300.]);
    t.motion_endpoints().observe(ms(6900));
    assert!(!t.motion_active());
    assert_eq!(
        pin.hits
            .target_at(pin.viewport, 175., 2.)
            .map(|(_, i, x, _)| (i, x)),
        Some((3, 5.))
    );
}
