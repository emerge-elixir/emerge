use super::*;
use nearby::mounted;

fn size(w: f64, h: f64) -> Bytes {
    block(&[px(1, w), px(2, h)])
}
fn tile(w: f64, h: f64, ink: u8) -> Bytes {
    block(&[
        px(1, w),
        px(2, h),
        color([ink, 80, 90]),
        vec![40, 1],
        vec![61, 1],
    ])
}
fn frames(t: &Tree) -> Vec<(u64, Rect)> {
    t.frames().collect()
}
fn same(warm: &Raster, reference: &Raster) {
    assert_eq!(warm.pixels(), reference.pixels());
    for (id, rect) in reference.tree.frames() {
        assert_eq!(bounds(warm, id), rect, "frame {id}");
    }
    for y in (1..169).step_by(4) {
        for x in (1..179).step_by(5) {
            let (x, y) = (x as f32 + 0.25, y as f32 + 0.5);
            assert_eq!(warm.hit_at(x, y), reference.hit_at(x, y), "pick {x},{y}");
        }
    }
}

// Deliberately submit children before their hosts.
pub(super) fn passive() -> Bytes {
    patch(
        0,
        1,
        &[
            node(5, 4, size(10., 6.), &[]),
            node(4, 3, block(&[number(4, 2.)]), &[6, 5]),
            node(6, 4, size(10., 5.), &[]),
            node(1, 3, block(&[]), &[2, 3]),
            node(2, 4, size(10., 8.), &[]),
            node(3, 3, block(&[]), &[4]),
        ],
    )
}

#[test]
fn a_layout_only_move_stops_at_the_edge_and_export_is_optional() {
    let mut r = Raster::default();
    r.tree.upload(&passive()).unwrap();
    draw(&mut r);
    let original = frames(&r.tree);
    let ids = original.iter().map(|(id, _)| *id).collect::<Vec<_>>();
    for h in [20., 8., 21.] {
        r.tree.patch(&set(2, 4, size(10., h))).unwrap();
        draw(&mut r);
        assert!(r.tree.layers.trace.iter().all(|&(_, id, _)| id < 4));
        let work = &r.tree.layers.placement_work;
        assert_eq!((work.solves, work.moves, work.edges), (2, 1, 2));
        assert!(r.tree.layers.pending_origins.get());
        if h != 21. {
            let values = frames(&r.tree);
            assert!(!r.tree.layers.pending_origins.get());
            assert_eq!(values, frames(&r.tree));
            assert!(values.iter().map(|(id, _)| *id).eq(ids.iter().copied()));
            assert_eq!(bounds(&r, 5).y, h as f32 + 7.);
            if h == 8. {
                assert_eq!(values, original);
            }
        }
    }
    // Adding the first output needn't touch layout or depend on an intervening
    // call to frames(). A geometry-only cache must not stand in for paint.
    r.tree.patch(&set(5, 4, tile(10., 6., 120))).unwrap();
    draw(&mut r);
    assert_paint_only(&r.tree);
    assert_eq!(r.hit_at(2., 29.), Some((5, 2., 1.)));
    check_fresh(&r);
    draw(&mut r);
    assert!(r.tree.layers.trace.is_empty());
}

#[test]
fn a_reparented_branch_can_be_promoted_without_replacing_its_descendants() {
    let mut r = Raster::default();
    let wire = upload(&[
        node(1, 1, block(&[]), &[2, 3]),
        node(2, 3, size(50., 90.), &[4]),
        node(3, 3, size(50., 90.), &[]),
        node(4, 3, size(24., 24.), &[5]),
        node(5, 4, tile(16., 16., 150), &[]),
    ]);
    r.tree.upload(&wire).unwrap();
    draw(&mut r);
    let key = r.target_at(1., 1.).unwrap().0;
    for (change, x) in [
        (
            patch(
                1,
                1,
                &[edges(1, 1, &[2, 3]), edges(2, 3, &[]), edges(3, 3, &[4])],
            ),
            50.,
        ),
        (patch(1, 4, &[]), 0.),
    ] {
        r.tree.patch(&change).unwrap();
        draw(&mut r);
        assert_eq!(bounds(&r, 5).x, x);
        assert_eq!(r.target_at(x + 1., 1.).unwrap().0, key);
        assert!(!ran(&r, Place, 5));
        check_fresh(&r);
    }
    assert_eq!(r.tree.frames().count(), 2);
}

#[test]
fn a_full_job_beats_a_move_even_in_a_deferred_mount_rank() {
    let host = |left| {
        block(&[
            px(1, 80.),
            px(2, 30.),
            [3, 0].into_iter().chain(f64::to_be_bytes(left)).collect(),
        ])
    };
    let wire = upload(&[
        mounted(node(1, 4, size(160., 130.), &[]), &[(6, 2)]),
        node(2, 3, block(&[]), &[3, 4]),
        node(3, 4, size(10., 8.), &[]),
        node(4, 1, host(1.), &[5, 6]),
        node(5, 4, tile(12., 10., 90), &[]),
        node(6, 4, tile(16., 10., 110), &[]),
    ]);
    let mut r = Raster::default();
    r.tree.upload(&wire).unwrap();
    draw(&mut r);
    for (h, pad, order) in [(20., 4., [6, 5]), (8., 1., [5, 6])] {
        r.tree
            .patch(&patch(
                2,
                2,
                &[
                    edges(2, 3, &[3, 4]),
                    attr_record(3, 4, size(10., h)),
                    node(4, 1, host(pad), &order),
                ],
            ))
            .unwrap();
        draw(&mut r);
        assert_eq!(bounds(&r, order[0]).x, pad as f32);
        assert_eq!(bounds(&r, order[0]).y, (h + pad) as f32);
        assert_eq!(r.hit_at(5., h as f32 + 5.).unwrap().0, order[0]);
        assert_eq!(
            r.tree
                .layers
                .trace
                .iter()
                .filter(|&&(p, id, _)| p == Place && id == 4)
                .count(),
            1
        );
        check_fresh(&r);
    }
}

#[test]
fn turns_inline_sites_and_nearby_follow_their_own_origins_on_move_and_undo() {
    let wire = upload(&[
        node(1, 3, block(&[number(4, -1.25)]), &[2, 3]),
        node(2, 4, size(5., 8.), &[]),
        node(3, 3, block(&[px(1, 110.), number(79, 7.)]), &[4, 7]),
        node(4, 7, block(&[px(1, 85.)]), &[5]),
        node(5, 4, block(&[number(79, 15.)]), &[6]),
        node(
            6,
            5,
            block(&[
                text("ink again")[2..].to_vec(),
                number(79, -15.),
                vec![40, 1],
            ]),
            &[],
        ),
        mounted(node(7, 4, tile(25., 15., 30), &[]), &[(3, 8)]),
        node(8, 4, tile(10., 12., 80), &[]),
    ]);
    let mut warm = Raster::default();
    let mut eager = Raster::default();
    eager.tree.layers.eager_placement = true;
    for r in [&mut warm, &mut eager] {
        r.tree.upload(&wire).unwrap();
        r.draw(180., 170., 1.25).unwrap();
    }
    let initial = frames(&warm.tree);
    for h in [24.375, 12.125, 8.] {
        let change = set(2, 4, size(5., h));
        for r in [&mut warm, &mut eager] {
            r.tree.patch(&change).unwrap();
            r.draw(180., 170., 1.25).unwrap();
        }
        assert!((4..=8).all(|id| !ran(&warm, Place, id)));
        assert!(ran(&eager, Place, 6));
        same(&warm, &eager);
        let mut fresh = Raster::default();
        fresh.tree.upload(&warm.tree.encode()).unwrap();
        fresh.draw(180., 170., 1.25).unwrap();
        same(&warm, &fresh);
    }
    assert_eq!(frames(&warm.tree), initial);
}

#[test]
fn a_small_offset_survives_a_large_rounded_parent_and_cancellation() {
    let big = 16_777_216.;
    let mut t = Tree::default();
    t.upload(&upload(&[
        node(1, 3, block(&[]), &[2, 3]),
        node(2, 4, size(10., big), &[]),
        node(3, 3, block(&[]), &[4, 5]),
        node(4, 4, size(10., 0.5), &[]),
        node(5, 3, block(&[number(4, -big)]), &[6, 7]),
        node(6, 4, size(10., 0.), &[]),
        node(7, 4, size(10., 4.), &[]),
    ]))
    .unwrap();
    for h in [big, 3., big, 0.] {
        t.patch(&set(2, 4, size(10., h))).unwrap();
        t.layout(80., 100., 1.).unwrap();
        let y = h as f32 + 0.5;
        assert_eq!(t.frame_by_id(5).y, y);
        assert_eq!(t.frame_by_id(7).y, y - big as f32);
    }
}

#[test]
fn an_installed_scene_keeps_its_picks_and_focus_after_a_branch_moves() {
    let wire = upload(&[
        node(1, 3, block(&[]), &[2, 3]),
        node(2, 4, size(10., 5.), &[]),
        node(3, 3, block(&[]), &[4, 5]),
        node(4, 4, tile(12., 6., 45), &[]),
        node(5, 4, tile(14., 6., 90), &[]),
    ]);
    let mut writer = Publisher::new(0);
    let mut t = Tree::for_session(0);
    writer.apply(&wire, 1.).unwrap().install(&mut t);
    let seal = |t: &mut Tree| {
        t.layout(100., 100., 1.).unwrap();
        assert!(t.collect_if_available());
        t.seal().unwrap()
    };
    let first = seal(&mut t);
    let pixels = first.rasterize().unwrap();
    let check = |s: &paint::Scene, h: f32| {
        let nav = s.navigation.as_ref().unwrap();
        let stop = nav.tab(None, false).unwrap();
        assert_eq!((stop.id, stop.bounds.y), (4, h));
        assert_eq!(nav.tab(None, true).unwrap().id, 5);
        let (_, id, x, y) = s.hits.target_at(s.viewport, 1., h + 1.).unwrap();
        assert_eq!((id, x, y), (4, 1., 1.));
    };
    let edit = set(2, 4, size(10., 25.));
    writer.apply(&edit, 1.).unwrap().install(&mut t);
    let second = seal(&mut t);
    check(&first, 5.);
    check(&second, 25.);
    assert_eq!(pixels, first.rasterize().unwrap());
    assert_ne!(pixels, second.rasterize().unwrap());
    let mut r = Raster::default();
    r.tree.upload(&wire).unwrap();
    let old = draw(&mut r).to_vec();
    r.tree.patch(&edit).unwrap();
    r.prepare(180., 170., 1.)
        .unwrap()
        .submit(|_, _| Err("rejected".into()))
        .unwrap_err();
    assert_eq!(r.pixels(), old);
    assert_eq!(r.hit_at(1., 6.), Some((4, 1., 1.)));
    assert_eq!(r.hit_at(1., 26.), None);
    draw(&mut r);
    assert_eq!(r.hit_at(1., 6.), None);
    assert_eq!(r.hit_at(1., 26.), Some((4, 1., 1.)));
    check_fresh(&r);
}
