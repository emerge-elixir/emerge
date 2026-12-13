use super::*;
use interaction::Actions;

fn primary(s: &Scene, x: f32, y: f32) -> Option<(u64, [f64; 2], bool)> {
    s.hits
        .match_at(s.viewport, x, y, Actions::PRIMARY_PRESS)
        .map(|l| (l.id, l.local, l.actions.has(Actions::MOUSE_DOWN)))
}

#[test]
fn changing_a_listener_above_or_beside_a_deep_branch_keeps_clean_routes() {
    let attrs = |w, h, down: bool| {
        block(&[
            px(1, w),
            px(2, h),
            vec![40, u8::from(!down)],
            vec![41, u8::from(down)],
        ])
    };
    let nodes = std::iter::once(node(1, 3, attrs(160., 120., true), &[2, 34, 36]))
        .chain((2..33).map(|id| node(id, 3, block(&[px(1, 100.), px(2, 40.)]), &[id + 1])))
        .chain([
            node(33, 4, attrs(80., 40., true), &[]),
            mounted(node(34, 4, attrs(80., 20., false), &[]), &[(3, 35)]),
            node(35, 4, attrs(40., 20., true), &[]),
            node(36, 4, attrs(80., 40., false), &[]),
        ])
        .collect::<Vec<_>>();
    let seal = |t: &mut Tree| {
        t.refresh(180., 170., 1.).unwrap();
        t.seal().unwrap()
    };
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&upload(&nodes), 1.).unwrap().install(&mut t);
    let old = seal(&mut t);
    let check = |s: &Scene, flags: [bool; 4]| {
        for (x, y, id, local, down) in [
            (140., 70., 1, [140., 70.], flags[0]),
            (12., 17., 33, [12., 17.], flags[1]),
            (12., 48., 34, [12., 8.], false),
            (107., 48., 35, [27., 8.], flags[2]),
            (14., 65., 36, [14., 5.], flags[3]),
        ] {
            assert_eq!(primary(s, x, y), Some((id, local, down)));
            // Down alone does not capture click. Ordinary children can defer
            // to the root, but the escaped panel blocks that fallback.
            assert_eq!(
                s.hits
                    .target_at(s.viewport, x, y)
                    .map(|(_, i, x, y)| (i, [x, y])),
                if !down {
                    Some((id, local))
                } else if !flags[0] && id != 35 {
                    Some((1, [f64::from(x), f64::from(y)]))
                } else {
                    None
                }
            );
        }
    };
    let original = [true, true, true, false];
    check(&old, original);
    let mut flags = original;
    for i in [0, 3, 2, 1, 1, 2, 3, 0] {
        let (id, kind, w, h) = [
            (1, 3, 160., 120.),
            (33, 4, 80., 40.),
            (35, 4, 40., 20.),
            (36, 4, 80., 40.),
        ][i];
        flags[i] = !flags[i];
        p.apply(&set(id, kind, attrs(w, h, flags[i])), 1.)
            .unwrap()
            .install(&mut t);
        let live = seal(&mut t);
        check(&live, flags);
        check(&old, original);
        let path = match id {
            33 => (1..=33).rev().collect::<Vec<_>>(),
            35 => vec![35, 34, 1],
            36 => vec![36, 1],
            _ => vec![1],
        };
        assert_eq!(
            t.layers.trace,
            path.into_iter()
                .map(|k| (Compose, k, Outputs::Hit))
                .collect::<Vec<_>>()
        );
        let mut cold = Tree::for_session(0);
        Publisher::new(0)
            .apply(&t.encode(), 1.)
            .unwrap()
            .install(&mut cold);
        check(&seal(&mut cold), flags);
    }
    // Withdraw the last listener in the chain, then recreate the entire path.
    for enabled in [false, true] {
        let attrs = block(&[px(1, 80.), px(2, 40.), vec![41, u8::from(enabled)]]);
        p.apply(&set(33, 4, attrs), 1.).unwrap().install(&mut t);
        let live = seal(&mut t);
        assert_eq!(
            primary(&live, 12., 17.),
            Some((if enabled { 33 } else { 1 }, [12., 17.], true))
        );
        assert_eq!(primary(&live, 107., 48.), primary(&old, 107., 48.));
        assert!(!t.layers.trace.iter().any(|(_, id, _)| *id >= 34));
        check(&old, original);
    }
}

#[test]
fn a_transparent_listener_can_be_picked_only_inside_its_visible_geometry() {
    let mut r = Raster::default();
    let leaf = |x, alpha| {
        block(&[
            px(1, 80.),
            px(2, 40.),
            number(31, x),
            number(35, alpha),
            color([255, 0, 0]),
            vec![40, 1],
        ])
    };
    r.tree
        .upload(&upload(&[
            node(1, 3, block(&[px(1, 60.), px(2, 40.)]), &[2]),
            node(2, 4, leaf(0., 1.), &[]),
        ]))
        .unwrap();
    for (x, alpha) in [
        (0., 1.),
        (0., 0.),
        (100., 0.),
        (100., 1.),
        (0., 0.),
        (0., 1.),
    ] {
        r.tree.patch(&set(2, 4, leaf(x, alpha))).unwrap();
        draw(&mut r);
        for i in 0..180 {
            let visible = x == 0. && i < 60;
            assert_eq!(
                pixel(&r, i, 10),
                if visible && alpha == 1. {
                    [255, 0, 0, 255]
                } else {
                    [0; 4]
                }
            );
            assert_eq!(
                r.hit_at(i as f32 + 0.5, 10.),
                visible.then_some((2, i as f64 + 0.5, 10.))
            );
        }
        fresh(&r, &[(1., 10.), (59., 10.), (61., 10.), (120., 10.)]);
    }
}
