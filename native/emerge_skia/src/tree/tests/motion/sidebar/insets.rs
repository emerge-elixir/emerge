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
