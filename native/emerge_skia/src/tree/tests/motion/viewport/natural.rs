use super::*;

fn parent(axis: u8, n: f64) -> Bytes {
    block(&[
        px(axis, 8.),
        px(3 - axis, 10.),
        color([0, 0, 255]),
        vec![40, 1],
        keyframes(
            &[block(&[px(axis, n)]), block(&[vec![axis, 1]])],
            1000.,
            "linear",
            &[0],
        ),
    ])
}
fn leaf(axis: u8, n: f64, m: f64, d: f64, repeat: u8) -> Bytes {
    block(&[
        px(axis, 8.),
        px(3 - axis, 10.),
        color([255, 0, 0]),
        vec![40, 1],
        keyframes(
            &[block(&[px(axis, n)]), block(&[px(axis, m)])],
            d,
            "linear",
            &[repeat],
        ),
    ])
}
pub(in crate::tree::tests) fn doc(axis: u8, d: f64) -> Bytes {
    upload(&[
        node(1, if axis == 1 { 1 } else { 3 }, parent(axis, 200.), &[2]),
        node(2, 4, leaf(axis, 40., 120., d, 1), &[]),
    ])
}

#[test]
fn a_content_parent_samples_its_looping_pixel_child_before_the_parent_charge() {
    use super::super::attribute_table::{record, table};
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for (axis, kind) in [(1, 1), (2, 3)] {
        for scale in [0.5, 1., 2.] {
            let child = |n, m, d, repeat| leaf(axis, n, m, d, repeat);
            let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
            let slow = doc(axis, 2000.);
            let check = |t: &mut Tree, ms, outer: f32, inner: f32| {
                t.sample_motion(at(ms));
                let (w, h) = xy(240. * scale, 10. * scale);
                t.refresh(w, h, scale).unwrap();
                let s = t.seal().unwrap();
                for (id, expected) in [(1, outer), (2, inner)] {
                    let f = t.layers.frames[t.elements.ids[&id]];
                    assert!(
                        (xy(f.width, f.height).0 / scale - expected).abs() < 0.001,
                        "axis {axis}, ms {ms}, node {id}: {f:?} expected {expected}"
                    );
                }
                let pixels = s.rasterize().unwrap();
                for i in 0..(240. * scale) as usize {
                    let x = i as f32 + 0.5;
                    let (x, y) = xy(x, 2.);
                    let id = if i as f32 + 0.5 <= inner.min(outer) * scale {
                        Some(2)
                    } else if i as f32 + 0.5 <= outer * scale {
                        Some(1)
                    } else {
                        None
                    };
                    // The raster can blend at a fractional edge. Local picks still switch there.
                    let got = s.hits.target_at(s.viewport, x, y);
                    assert_eq!(
                        got.map(|v| v.1),
                        id,
                        "axis {axis} scale {scale} ms {ms} i {i} outer {outer} inner {inner}"
                    );
                    if let Some((_, _, u, v)) = got {
                        assert_eq!(
                            if axis == 1 { u } else { v },
                            (i as f64 + 0.5) / f64::from(scale)
                        );
                    }
                    if [outer, inner]
                        .iter()
                        .all(|n| (n * scale - (i as f32 + 0.5)).abs() >= 0.5)
                    {
                        let off = 4 * (w as usize * y as usize + x as usize);
                        assert_eq!(
                            &pixels[off..off + 4],
                            match id {
                                Some(2) => [255, 0, 0, 255],
                                Some(1) => [0, 0, 255, 255],
                                _ => [0; 4],
                            }
                        );
                    }
                }
                s
            };
            // Two observed child wraps; the second skips the exact boundary.
            // Until the parent's deadline it keeps the remaining eased interval.
            let fast = doc(axis, 400.);
            let mut t = Tree::for_session(0);
            Publisher::new(0)
                .apply(&fast, scale)
                .unwrap()
                .install_at(&mut t, at(0));
            for (ms, outer, inner) in [
                (0, 200., 40.),
                (250, 172.5, 90.),
                (390, 168.02, 118.),
                (400, 167.2, 40.),
                (500, 149.33333, 60.),
                (950, 68.933334, 70.),
                (1000, 80., 80.),
            ] {
                drop(check(&mut t, ms, outer, inner));
                t.motion_endpoints().observe(at(ms));
            }
            for edit in 0..3 {
                let mut t = Tree::for_session(0);
                let mut p = Publisher::new(0);
                p.apply(&slow, scale).unwrap().install_at(&mut t, at(0));
                drop(check(&mut t, 0, 200., 40.));
                let pin = check(&mut t, 100, 200., 40.);
                let old = pin.rasterize().unwrap();
                t.motion_endpoints().observe(at(100));
                drop(check(&mut t, 350, 162.5, 50.));
                drop(check(&mut t, 600, 130., 60.));
                if edit == 0 {
                    drop(check(&mut t, 1100, 80., 80.));
                    t.motion_endpoints().observe(at(1100));
                    drop(check(&mut t, 1600, 100., 100.));
                    drop(check(&mut t, 2100, 40., 40.));
                } else {
                    let (id, k, b, kids) = if edit == 1 {
                        (1, kind, parent(axis, 120.), &[2][..])
                    } else {
                        (2, 4, child(100., 140., 500., 1), &[][..])
                    };
                    let update = table(id, id, &[(k, b)], &[record(id, 0, k, kids)]);
                    p.apply(&update, scale).unwrap().install_at(&mut t, at(700));
                    let pairs = if edit == 1 {
                        [(120., 64.), (112.5, 70.), (104., 80.)]
                    } else {
                        [(116., 100.), (114.5, 112.), (132., 132.)]
                    };
                    for (ms, (a, b)) in [700, 850, 1100].into_iter().zip(pairs) {
                        drop(check(&mut t, ms, a, b));
                        t.motion_endpoints().observe(at(ms));
                    }
                }
                assert_eq!(pin.rasterize().unwrap(), old);
                let wrong = table(
                    2,
                    2,
                    &[(4, child(40., 120., 1000., 0))],
                    &[record(2, 0, 4, &[])],
                );
                assert!(p.apply(&wrong, scale).is_err());
            }
        }
    }
}
