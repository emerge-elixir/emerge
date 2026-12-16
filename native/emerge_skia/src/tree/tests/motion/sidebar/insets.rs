use super::*;

fn port(sides: [f64; 4], duration: Option<f64>) -> Bytes {
    let padding = [3, 1]
        .into_iter()
        .chain(sides.into_iter().flat_map(f64::to_be_bytes))
        .collect();
    let fields = [
        vec![1, 0],
        vec![2, 0],
        vec![7, 1],
        padding,
        color([220, 0, 0]),
        vec![40, 1],
    ];
    block(
        &fields
            .into_iter()
            .chain(duration.map(|ms| policy("padding", ms, "linear")))
            .collect::<Vec<_>>(),
    )
}
fn lane(w: f64, sides: [f64; 4], duration: Option<f64>) -> Bytes {
    let width = block(
        &[px(1, w), vec![2, 0]]
            .into_iter()
            .chain(duration.map(|ms| policy("width", ms, "linear")))
            .collect::<Vec<_>>(),
    );
    upload(&[
        node(1, 1, block(&[vec![1, 0], vec![2, 0]]), &[2, 5]),
        node(2, 3, width, &[3]),
        node(3, 3, port(sides, duration), &[4]),
        node(
            4,
            4,
            block(&[vec![1, 0], px(2, 96.), color([0, 255, 0]), vec![40, 1]]),
            &[],
        ),
        node(
            5,
            4,
            block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
            &[],
        ),
    ])
}
#[test]
fn a_linear_sidebar_and_its_scrolling_insets_interrupt_from_installed_geometry() {
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let pose = |t: &mut Tree, ms, w, sides, shown| {
        let s = disjoint::ordinary_pose(t, at(ms), lane(w, sides, None), [140., 64.]);
        let [top, right, _, left] = sides;
        let child = t.layers.frames[t.elements.ids[&4]];
        assert_eq!(
            (child.x, child.y, child.width),
            (left as f32, top as f32, (w - left - right) as f32)
        );
        let (_, id, x, y) = s
            .hits
            .target_at(s.viewport, child.x + 2., child.y + 3.)
            .unwrap();
        assert_eq!((id, x, y), (4, 2., 3.));
        if shown {
            s.size_frame.observe(at(ms));
            t.motion_endpoints().observe(at(ms));
        }
        s
    };
    let compact = [2., 4., 2., 4.];
    let open = [6., 12., 10., 8.];
    let midway = [4., 8., 6., 6.];
    p.apply(&lane(40., compact, Some(1000.)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    pose(&mut t, 0, 40., compact, true);
    assert!(!t.motion_active());
    p.apply(&super::super::at(lane(100., open, Some(1000.)), 1), 1.)
        .unwrap()
        .install_at(&mut t, start);
    pose(&mut t, 0, 40., compact, true);
    let pin = pose(&mut t, 500, 70., midway, true);
    let pixels = pin.rasterize().unwrap();
    p.apply(&set(3, 3, port(open, Some(100.))), 1.)
        .unwrap()
        .install_at(&mut t, at(600));
    pose(&mut t, 750, 85., [5., 10., 8., 7.], false);
    p.apply(&super::super::at(lane(40., compact, Some(1000.)), 1), 1.)
        .unwrap()
        .install_at(&mut t, at(800));
    pose(&mut t, 800, 70., midway, false);
    pose(&mut t, 900, 70., midway, true);
    pose(&mut t, 1400, 55., [3., 6., 4., 5.], true);
    pose(&mut t, 1900, 40., compact, false);
    assert!(t.motion_active());
    pose(&mut t, 2000, 40., compact, true);
    assert!(!t.motion_active());
    assert!(pin.rasterize().unwrap() == pixels);
}

#[test]
fn padding_retargets_from_installed_edges_while_state_colors_change_independently() {
    for shape in [1, 3, 4] {
        let layout = |pad: f64| {
            let inset = [3, 0].into_iter().chain(pad.to_be_bytes()).collect();
            vec![px(1, 80.), px(2, 48.), vec![7, 1], inset]
        };
        let doc = |root| {
            upload(&[
                node(1, shape, root, &[2]),
                node(2, 4, block(&[vec![1, 0], px(2, 54.), vec![40, 1]]), &[3]),
                node(3, 5, text("Ink"), &[]),
            ])
        };
        styled_change(
            shape,
            "padding",
            [2., 4., 6., 8., 10.],
            layout,
            doc,
            |pad| (2, pad + 2., pad + 3.),
        );
    }
}

#[test]
fn a_styled_cross_axis_change_moves_the_fill_sibling_from_the_installed_size() {
    for (shape, parent, axis, name) in [(1, 3, 2, "height"), (3, 1, 1, "width")] {
        let layout = |size| vec![px(axis, size), vec![3 - axis, 0]];
        let doc = |owner| {
            upload(&[
                node(4, parent, block(&[vec![1, 0], vec![2, 0]]), &[1, 3]),
                node(1, shape, owner, &[2]),
                node(2, 5, text("Ink"), &[]),
                node(
                    3,
                    4,
                    block(&[vec![1, 0], vec![2, 0], color([0, 180, 0]), vec![40, 1]]),
                    &[],
                ),
            ])
        };
        styled_change(
            shape,
            name,
            [24., 32., 40., 48., 56.],
            layout,
            doc,
            |size| {
                if axis == 1 {
                    (3, size + 2., 3.)
                } else {
                    (3, 2., size + 3.)
                }
            },
        );
    }
}

fn styled_change(
    shape: u8,
    field: &str,
    [start, quarter, half, late, end]: [f64; 5],
    layout: impl Fn(f64) -> Vec<Bytes>,
    doc: impl Fn(Bytes) -> Bytes,
    probe: impl Fn(f32) -> (u64, f32, f32),
) {
    use interaction::styles::{Inbox, Selection};
    let at = Instant::now();
    let time = |ms| at + Duration::from_millis(ms);
    let attrs = |value, mask: u8, extra: &[Bytes]| {
        let fields = [
            vec![40, 1],
            color(if mask & 1 == 0 {
                [0, 0, 180]
            } else {
                [160, 0, 0]
            }),
            number(35, if mask & 2 == 0 { 1. } else { 0.5 }),
            if mask & 4 == 0 {
                vec![17, 0, 255, 255, 255]
            } else {
                vec![17, 0, 0, 240, 40]
            },
        ];
        block(&[&layout(value)[..], &fields[..], extra].concat())
    };
    let target = |value| {
        attrs(
            value,
            0,
            &[
                policy(field, 100., "linear"),
                state(46, &[color([160, 0, 0])]),
                state(59, &[number(35, 0.5)]),
                state(60, &[vec![17, 0, 0, 240, 40], vec![15, 0, 255, 0, 0]]),
            ],
        )
    };
    for headroom in [0, 80] {
        let mut t = Tree::for_session(headroom);
        let mut p = Publisher::new(headroom);
        p.apply(&doc(target(start)), 1.)
            .unwrap()
            .install_at(&mut t, at);
        let k = t.elements.ids[&1];
        let owner = Attachment(k, t.elements.slots[k].attachment);
        let inbox = Inbox::default();
        let pose = |t: &mut Tree, ms, value, mask: u8, shown| {
            let mut selected = Selection::default();
            if mask & 1 != 0 {
                selected.over.push(owner);
            }
            selected.focus = (mask & 2 != 0).then_some(owner);
            selected.down = (mask & 4 != 0).then_some(owner);
            inbox.post(&selected);
            inbox.collect(t, true);
            let s = disjoint::ordinary_pose(t, time(ms), doc(attrs(value, mask, &[])), [96., 64.]);
            let (expected, x, y) = probe(value as f32);
            let (_, id, u, v) = s.hits.target_at(s.viewport, x, y).unwrap();
            assert_eq!((id, u, v), (expected, 2., 3.));
            if shown {
                s.size_frame.observe(time(ms));
                t.motion_endpoints().observe(time(ms));
            }
            let bytes = s.rasterize().unwrap();
            (s, bytes)
        };
        pose(&mut t, 0, start, 1, true);
        p.apply(&set(1, shape, target(end)), 1.)
            .unwrap()
            .install_at(&mut t, at);
        pose(&mut t, 0, start, 1, true);
        let focused = pose(&mut t, 25, quarter, 3, true);
        let pressed = pose(&mut t, 50, half, 7, true);
        let discarded = pose(&mut t, 75, late, 1, false);
        p.apply(&set(1, shape, target(start)), 1.)
            .unwrap()
            .install_at(&mut t, time(80));
        let retarget = pose(&mut t, 80, half, 1, true);
        let cleared = pose(&mut t, 130, quarter, 0, true);
        let invalid = attrs(
            start,
            0,
            &[policy(field, 100., "linear"), state(46, &[number(31, 2.)])],
        );
        assert!(p.apply(&set(1, shape, invalid), 1.).is_err());
        for (s, bytes) in [focused, pressed, discarded, retarget, cleared] {
            assert!(s.rasterize().unwrap() == bytes);
        }
        pose(&mut t, 180, start, 0, true);
        assert!(!t.motion_active());
    }
}

#[test]
fn a_fill_width_row_changes_height_while_an_inner_box_changes_uniform_padding() {
    let doc = |h, pad, animate: bool| {
        let owner = |fields: [Bytes; 2], name| {
            block(
                &fields
                    .into_iter()
                    .chain(animate.then(|| policy(name, 1000., "linear")))
                    .collect::<Vec<_>>(),
            )
        };
        let padding = [3, 0].into_iter().chain(f64::to_be_bytes(pad)).collect();
        upload(&[
            node(1, 1, owner([vec![1, 0], px(2, h)], "height"), &[2]),
            node(2, 4, owner([vec![1, 0], padding], "padding"), &[3]),
            node(
                3,
                4,
                block(&[vec![1, 0], px(2, 10.), color([0, 255, 0]), vec![40, 1]]),
                &[],
            ),
        ])
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let now = Instant::now();
    p.apply(&doc(20., 2., true), 1.)
        .unwrap()
        .install_at(&mut t, now);
    let show = |t: &mut Tree, ms, h, pad| {
        let time = now + Duration::from_millis(ms);
        let s = disjoint::ordinary_pose(t, time, doc(h, pad, false), [80., 64.]);
        s.size_frame.observe(time);
        t.motion_endpoints().observe(time);
    };
    show(&mut t, 0, 20., 2.);
    p.apply(&super::super::at(doc(60., 10., true), 1), 1.)
        .unwrap()
        .install_at(&mut t, now);
    show(&mut t, 0, 20., 2.);
    for pad in [-1., 65_537.] {
        assert!(
            p.apply(&super::super::at(doc(60., pad, true), 1), 1.)
                .is_err()
        );
    }
    show(&mut t, 500, 40., 6.);
    show(&mut t, 1000, 60., 10.);
    assert!(!t.motion_active());
}
