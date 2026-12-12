use super::*;
use crate::tree::tests::boundaries::{corners, uniform};

#[test]
fn changing_each_inset_moves_only_the_corresponding_fill_boundary() {
    let host = |stroke, pad| block(&[px(1, 200.), px(2, 100.), stroke, pad]);
    let fill = block(&[vec![1, 0], vec![2, 0], vec![40, 1], color([255, 0, 0])]);
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 4, demand(200., 100.), &[2]),
            node(2, 4, fill, &[]),
        ]))
        .unwrap();
    for (stroke, pad, [x, y, width, height]) in [
        (uniform(14, 5.), uniform(3, 0.), [5., 5., 190., 90.]),
        (uniform(14, 5.), uniform(3, 10.), [15., 15., 170., 70.]),
        (
            corners(14, [2., 4., 6., 8.]),
            uniform(3, 0.),
            [8., 2., 188., 92.],
        ),
        (
            corners(14, [2., 4., 6., 8.]),
            corners(3, [7., 1., 3., 5.]),
            [13., 9., 182., 82.],
        ),
        (uniform(14, 5.), uniform(3, 0.), [5., 5., 190., 90.]),
    ] {
        r.tree.patch(&set(1, 4, host(stroke, pad))).unwrap();
        r.draw(200., 100., 1.).unwrap();
        assert_eq!(
            bounds(&r, 2),
            Rect {
                x,
                y,
                width,
                height
            }
        );
        for (i, p) in r.pixels().as_chunks::<4>().0.iter().enumerate() {
            let u = (i % 200) as f32 + 0.5;
            let v = (i / 200) as f32 + 0.5;
            let inside = (x..x + width).contains(&u) && (y..y + height).contains(&v);
            assert_eq!(*p, if inside { [255, 0, 0, 255] } else { [0; 4] });
            assert_eq!(
                r.hit_at(u, v),
                inside.then_some((2, (u - x).into(), (v - y).into()))
            );
        }
    }
}

#[test]
fn intrinsic_text_boxes_pay_the_outer_insets_once_and_the_row_gap_once() {
    let label = |id, s| node(id, 5, block(&[number(16, 16.), text(s)[2..].to_vec()]), &[]);
    let measure = |s| {
        let mut r = Raster::default();
        r.tree.upload(&upload(&[label(1, s)])).unwrap();
        draw(&mut r);
        bounds(&r, 1)
    };
    for row in [false, true] {
        let a = measure(if row { "Hi" } else { "Hello" });
        let b = if row { measure("Lo") } else { Rect::default() };
        let gap = if row { 4. } else { 0. };
        let kind = if row { 1 } else { 4 };
        let root = number(4, gap);
        let nodes = if row {
            vec![
                node(1, kind, block(std::slice::from_ref(&root)), &[2, 3]),
                label(2, "Hi"),
                label(3, "Lo"),
            ]
        } else {
            vec![node(1, kind, block(&[]), &[2]), label(2, "Hello")]
        };
        let mut r = Raster::default();
        r.tree.upload(&upload(&nodes)).unwrap();
        let edge = if row { 3. } else { 5. };
        for (stroke, pad, [t, right, bottom, l]) in [
            (uniform(14, edge), uniform(3, 0.), [edge as f32; 4]),
            (
                corners(14, [2., 4., 6., 8.]),
                corners(3, [7., 1., 3., 5.]),
                [9., 5., 9., 13.],
            ),
            (uniform(14, 0.), uniform(3, 0.), [0.; 4]),
        ] {
            r.tree
                .patch(&set(1, kind, block(&[root.clone(), stroke, pad])))
                .unwrap();
            draw(&mut r);
            assert_eq!(
                bounds(&r, 1),
                Rect {
                    x: 0.,
                    y: 0.,
                    width: l + a.width + gap as f32 + b.width + right,
                    height: t + a.height.max(b.height) + bottom
                }
            );
            assert_eq!(bounds(&r, 2), Rect { x: l, y: t, ..a });
            if row {
                assert_eq!(
                    bounds(&r, 3),
                    Rect {
                        x: l + a.width + 4.,
                        y: t,
                        ..b
                    }
                );
            }
            check_fresh(&r);
        }
    }
}

#[test]
fn an_overflowing_label_cannot_enlarge_its_fixed_parent_or_move_the_next_sibling() {
    for kind in [1, 3] {
        for explicit in [false, true] {
            for (w, h) in [(28., 28.), (40., 18.)] {
                check_fixed_child(kind, explicit, w, h);
            }
        }
    }
}

fn check_fixed_child(kind: u8, explicit: bool, w: f64, h: f64) {
    let wrap = [uniform(3, 12.), uniform(14, 1.)]
        .into_iter()
        .chain(explicit.then_some(vec![1, 1]))
        .chain(explicit.then_some(vec![2, 1]))
        .collect::<Vec<_>>();
    let fixed = block(&[px(1, w), px(2, h), uniform(14, 1.), vec![5, 1], vec![6, 1]]);
    let page = upload(&[
        node(1, kind, demand(300., 160.), &[2, 5]),
        node(2, 4, block(&wrap), &[3]),
        node(3, 4, fixed, &[4]),
        node(4, 5, text(""), &[]),
        node(5, 4, nearby::chip(20., 20., [255, 0, 0], true), &[]),
    ]);
    for scale in [1., 1.5, 2.] {
        let mut r = Raster::default();
        r.tree.upload_scaled(&page, scale).unwrap();
        let inner = Rect {
            x: 13. * scale,
            y: 13. * scale,
            width: w as f32 * scale,
            height: h as f32 * scale,
        };
        let outer = Rect {
            width: inner.width + 26. * scale,
            height: inner.height + 26. * scale,
            ..Rect::default()
        };
        let (x, y) = if kind == 1 {
            (outer.width, 0.)
        } else {
            (0., outer.height)
        };
        let long = "content wider than the fixed child";
        for label in ["", "x", long, ""] {
            r.tree.patch(&set(4, 5, text(label))).unwrap();
            for repeat in [false, true] {
                r.draw(300. * scale, 160. * scale, scale).unwrap();
                assert_eq!(bounds(&r, 2), outer);
                assert_eq!(bounds(&r, 3), inner);
                assert_eq!(bounds(&r, 4).width > inner.width, label == long);
                let follower = bounds(&r, 5);
                assert_eq!((follower.x, follower.y), (x, y));
                assert_eq!(r.hit_at(x + scale, y + scale), Some((5, 1., 1.)));
                if repeat {
                    assert!(r.tree.layers.trace.is_empty());
                }
            }
        }
    }
}
