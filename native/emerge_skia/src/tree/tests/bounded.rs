use super::{
    weighted::{host, panel, size, span, weight},
    *,
};

pub(super) fn bound(axis: u8, tag: u8, px: f64, w: Option<f64>, reverse: bool) -> Bytes {
    let px = number(2, px);
    let fill = w.map_or_else(|| vec![0], |w| number(3, w));
    let operands = if reverse { [fill, px] } else { [px, fill] };
    [axis, tag]
        .into_iter()
        .chain(operands.into_iter().flatten())
        .collect()
}

#[test]
fn cap_only_edits_move_the_peer_even_at_equal_intrinsic_and_weight() {
    for axis in [1, 2] {
        let mut r = Raster::default();
        let attrs = |n, w, rev| panel(axis, 3, bound(axis, 4, n, w, rev));
        let doc = |a| {
            upload(&[
                node(1, host(axis), size(axis, px(axis, 120.)), &[3, 2]),
                node(3, 4, a, &[]),
                node(2, 4, panel(axis, 2, vec![axis, 0]), &[4]),
                node(4, 5, text("Pay"), &[]),
            ])
        };
        r.tree.upload(&doc(attrs(20., None, false))).unwrap();
        let old = draw(&mut r).to_vec();
        let (x, y) = if axis == 1 { (25., 5.) } else { (5., 25.) };
        let pressed = r.target_at(x, y).unwrap();
        assert_eq!((pressed.1, pressed.2, pressed.3), (2, 5., 5.));
        let edit = |n, w, rev| set(3, 4, attrs(n, w, rev));
        r.tree.patch(&edit(20., Some(1.), true)).unwrap();
        assert_eq!(
            r.tree.encode(),
            doc(attrs(20., Some(1.), true)),
            "preserve spelling and operand order"
        );
        assert_eq!(draw(&mut r), old);
        assert!(r.tree.layers.trace.is_empty());
        r.tree.patch(&edit(30., None, false)).unwrap();
        assert!(r.tree.layers.worksets_empty());
        let err = r
            .prepare(180., 170., 1.)
            .unwrap()
            .submit(|_, _| Err("refused cap edit".into()))
            .unwrap_err();
        assert_eq!(err, "refused cap edit");
        assert_eq!(span(&r, axis, 2), (30., 90.));
        assert!(!ran(&r, Measure, 2) && !ran(&r, Measure, 4));
        assert_eq!(r.pixels(), old);
        assert_eq!(r.target_at(x, y), Some(pressed));
        assert_ne!(draw(&mut r), old);
        assert_eq!(r.target_at(x, y).unwrap().1, 3);
        for p in [edit(40., Some(2.), true), edit(30., None, false)] {
            r.tree.patch(&p).unwrap();
        }
        draw(&mut r);
        assert!(r.tree.layers.trace.is_empty());
        for w in [f64::MAX, f64::from_bits(1)] {
            r.tree.patch(&edit(20., Some(w), false)).unwrap();
            r.tree
                .patch(&set(2, 4, panel(axis, 2, weight(axis, w))))
                .unwrap();
            draw(&mut r);
            assert_eq!(span(&r, axis, 2), (20., 100.));
        }
        assert_eq!(r.tree.layers.text.shapes, 1);
    }
}

#[test]
fn the_parent_reads_a_childs_scaled_bound_even_when_both_measured_extents_stay_zero() {
    for axis in [1, 2] {
        let mut r = Raster::default();
        let a = |s| block(&[bound(axis, 4, 12., Some(3.), false), number(78, s)]);
        r.tree
            .upload(&upload(&[
                node(1, host(axis), size(axis, px(axis, 120.)), &[2, 3]),
                node(2, 6, a(1.), &[]),
                node(3, 4, panel(axis, 3, vec![axis, 0]), &[]),
            ]))
            .unwrap();
        for (s, extent) in [(1., 12.), (1.5, 18.), (0.5, 6.), (1., 12.)] {
            r.tree.patch(&set(2, 6, a(s))).unwrap();
            draw(&mut r);
            assert_eq!(span(&r, axis, 3), (extent, 120. - extent));
            if s != 1. {
                assert!(
                    !ran(&r, Measure, 1),
                    "not propagated via a changed intrinsic box"
                );
            }
        }
    }
}

#[test]
fn proportional_fill_redistributes_across_multiple_bounds_in_either_order() {
    for axis in [1, 2] {
        let mut r = Raster::default();
        let cap = |n, w| bound(axis, 4, n, Some(w), false);
        let floor = |n, w| bound(axis, 5, n, Some(w), true);
        let fill = |w| weight(axis, w);
        let tiny = f64::from_bits(1);
        let huge = f64::MAX;
        // Later limits may bind only after an earlier one does. Conversely,
        // a provisional floor and cap must not both freeze if one can relax.
        for (lengths, expected) in [
            ([cap(10., 1.), cap(45., 1.), fill(1.)], [10., 45., 65.]),
            ([cap(20., 2.), fill(1.), fill(3.)], [20., 25., 75.]),
            ([floor(50., 1.), cap(10., 1.), fill(1.)], [55., 10., 55.]),
            ([cap(36., 1.), floor(60., 1.), fill(1.)], [30., 60., 30.]),
            ([cap(10., 1.), cap(20., 2.), cap(30., 3.)], [10., 20., 30.]),
            ([floor(80., 0.5), floor(90., 1.5), fill(1.)], [80., 90., 0.]),
            (
                [cap(10., huge), fill(tiny), fill(3. * tiny)],
                [10., 27.5, 82.5],
            ),
            (
                [floor(20., tiny), cap(40., huge), fill(tiny)],
                [40., 40., 40.],
            ),
            ([cap(0., huge), cap(5., tiny), fill(tiny)], [0., 5., 115.]),
        ] {
            for ids in [[2, 3, 4], [4, 3, 2]] {
                let mut doc = vec![node(1, host(axis), size(axis, px(axis, 120.)), &ids)];
                doc.extend(
                    lengths
                        .iter()
                        .enumerate()
                        .map(|(i, l)| node(i as u64 + 2, 4, size(axis, l.clone()), &[])),
                );
                let bytes = upload(&doc);
                if r.tree.root.is_none() {
                    r.tree.upload(&bytes).unwrap();
                } else {
                    r.tree.patch(&at(bytes, 1)).unwrap();
                }
                r.tree.refresh(180., 170., 1.).unwrap();
                let mut origin = 0.;
                for id in ids {
                    let extent = expected[id as usize - 2];
                    assert_eq!(
                        span(&r, axis, id),
                        (origin, extent),
                        "axis {axis}: {expected:?}"
                    );
                    origin += extent;
                }
            }
        }
    }
}

#[test]
fn bounded_roots_nested_hosts_and_content_bases_use_their_own_extent() {
    for axis in [1, 2] {
        let mut r = Raster::default();
        let root = |length| size(axis, length);
        r.tree
            .upload(&upload(&[
                node(
                    1,
                    host(axis),
                    root(bound(axis, 4, 80., Some(7.), true)),
                    &[2, 3],
                ),
                node(
                    2,
                    host(axis),
                    size(axis, bound(axis, 4, 20., Some(3.), false)),
                    &[4, 5],
                ),
                node(3, 4, size(axis, vec![axis, 0]), &[6]),
                node(4, 4, size(axis, vec![axis, 0]), &[7]),
                node(5, 4, size(axis, weight(axis, 3.)), &[8]),
                node(6, 6, size(axis, px(axis, 12.)), &[]),
                node(7, 6, size(axis, px(axis, 10.)), &[]),
                node(8, 6, size(axis, px(axis, 30.)), &[]),
            ]))
            .unwrap();
        for (policy, viewport, outer, a, b) in [
            (bound(axis, 4, 80., Some(7.), true), 120., 80., 20., 60.),
            (bound(axis, 4, 80., Some(7.), true), 16., 16., 12., 4.),
            (bound(axis, 5, 140., Some(7.), false), 120., 140., 20., 120.),
            (vec![axis, 1], 120., 32., 20., 12.),
        ] {
            r.tree.patch(&set(1, host(axis), root(policy))).unwrap();
            r.tree.refresh(viewport, viewport, 1.).unwrap();
            assert_eq!(span(&r, axis, 1), (0., outer));
            assert_eq!(span(&r, axis, 2), (0., a));
            assert_eq!(span(&r, axis, 3), (a, b));
            assert_eq!(span(&r, axis, 4), (0., a / 4.));
            assert_eq!(span(&r, axis, 5), (a / 4., 3. * a / 4.));
        }
    }
}

#[test]
fn a_floor_can_exceed_its_share_even_after_a_nonfill_sibling_wraps_or_uses_all_the_room() {
    let mut r = Raster::default();
    let root = |w| block(&[px(1, w), vec![2, 0], number(4, 4.)]);
    let chip = || block(&[px(1, 48.), px(2, 20.)]);
    r.tree
        .upload(&upload(&[
            node(1, 3, root(100.), &[2, 3, 4]),
            node(2, 2, block(&[vec![1, 0], number(4, 4.)]), &[5, 6]),
            node(5, 4, chip(), &[]),
            node(6, 4, chip(), &[]),
            node(3, 4, panel(2, 3, bound(2, 5, 18., None, true)), &[]),
            node(4, 4, panel(2, 4, weight(2, 3.)), &[]),
        ]))
        .unwrap();
    for (w, h, wrap, b) in [
        (100., 100., 20., 54.),
        (80., 100., 44., 30.),
        (80., 40., 44., 0.),
        (100., 100., 20., 54.),
    ] {
        r.tree.patch(&set(1, 3, root(w))).unwrap();
        r.tree.refresh(100., h, 1.).unwrap();
        assert_eq!(span(&r, 2, 2), (0., wrap));
        assert_eq!(span(&r, 2, 3), (wrap + 4., 18.));
        assert_eq!(span(&r, 2, 4), (wrap + 26., b));
    }
}

#[test]
fn admission_proves_the_bounded_leaf_at_its_final_site_before_publishing_anything() {
    for axis in [1, 2] {
        let mut r = Raster::default();
        let line = host(axis);
        let (cross, root) = weighted::wrapped_lanes(axis);
        r.tree
            .upload(&upload(&[
                node(1, cross, root, &[2, 3]),
                node(2, line, size(axis, px(axis, 90.)), &[10, 20]),
                node(
                    3,
                    line,
                    block(&[px(axis, 30.), px(3 - axis, 12.), number(78, 2.)]),
                    &[30],
                ),
                node(10, 4, panel(axis, 10, vec![axis, 0]), &[11]),
                node(11, 5, text("Pay"), &[]),
                node(20, 4, size(axis, vec![axis, 0]), &[]),
                node(30, 4, size(axis, vec![axis, 0]), &[]),
            ]))
            .unwrap();
        let old = draw(&mut r).to_vec();
        let pressed = r.target_at(5., 5.).unwrap().0;
        let attrs = |l| set(10, 4, panel(axis, 10, l));
        r.tree
            .patch(&attrs(bound(axis, 4, 2e38, Some(3.), false)))
            .unwrap();
        let pending = r.tree.encode();
        let transfer = patch(
            1,
            1,
            &[
                edges(1, cross, &[2, 3]),
                edges(2, line, &[20]),
                edges(3, line, &[30, 10]),
            ],
        );
        assert_eq!(
            r.tree.patch(&transfer).unwrap_err(),
            "scaled length exceeds device range"
        );
        assert_eq!(
            r.tree.refresh(180., 170., 2.).unwrap_err(),
            "scaled length exceeds device range"
        );
        let wrapped = patch(1, 90, &[node(90, 2, block(&[number(78, 2.)]), &[10])]);
        assert_eq!(
            r.tree.patch(&wrapped).unwrap_err(),
            "scaled length exceeds device range"
        );
        for (l, err) in [
            (vec![axis, 4, 0, 6], "unsupported length 6"),
            (vec![axis, 5, 0, 255], "unsupported length 255"),
            (vec![axis, 4, 5, 0, 0], "truncated EMRG data"),
            (vec![axis, 5, 0], "truncated EMRG data"),
            (
                bound(axis, 4, f64::NAN, None, false),
                "expected finite non-negative size",
            ),
            (
                bound(axis, 5, 20., Some(0.), true),
                "fill weight must be finite and positive",
            ),
        ] {
            // Put the malformed value last: a missing operand cannot read
            // the next attribute as a length tag.
            assert_eq!(r.tree.patch(&set(10, 4, block(&[l]))).unwrap_err(), err);
        }
        assert_eq!(r.tree.encode(), pending);
        assert!(r.tree.layers.worksets_empty());
        assert_eq!(r.pixels(), old);
        assert_eq!(r.target_at(5., 5.).unwrap().0, pressed);
        r.tree
            .patch(&attrs(bound(axis, 4, 10., Some(3.), true)))
            .unwrap();
        r.tree.patch(&transfer).unwrap();
        draw(&mut r);
        assert_eq!(span(&r, axis, 10), (40., 20.));
        let (x, y) = if axis == 1 { (45., 17.) } else { (17., 45.) };
        assert_eq!(r.target_at(x, y), Some((pressed, 10, 2.5, 2.5)));
        r.tree.patch(&patch(1, 10, &[])).unwrap();
        draw(&mut r);
        assert_eq!(span(&r, axis, 10), (0., 10.)); // same cap, back at scale 1
    }
}

#[test]
fn replaying_bounded_endpoints_preserves_the_ports_pixels_picks_and_scroll_region() {
    // These are static endpoint declarations, not new animated min/max keys.
    // main: dimension_samples::endpoint_replay_preserves_clipped_pixels_hits_and_scroll_geometry.
    for axis in [1, 2] {
        let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
        let kind = host(axis);
        let attrs = |floor| {
            block(&[
                if floor {
                    bound(axis, 5, 700., Some(1.), false)
                } else {
                    bound(axis, 4, 50., Some(1.), false)
                },
                px(3 - axis, 40.),
                color([255, 0, 0]),
                vec![40, 1],
            ])
        };
        let doc = |floor| {
            upload(&[
                node(
                    1,
                    kind,
                    block(&[
                        px(axis, 600.),
                        px(3 - axis, 40.),
                        vec![if axis == 1 { 8 } else { 7 }, 1],
                    ]),
                    &[2, 3],
                ),
                node(2, 4, attrs(floor), &[]),
                node(
                    3,
                    4,
                    block(&[
                        vec![axis, 0],
                        px(3 - axis, 40.),
                        color([0, 0, 255]),
                        vec![40, 1],
                    ]),
                    &[],
                ),
            ])
        };
        let (w, h) = xy(620., 40.);
        let refresh = |t: &mut Tree| {
            t.refresh(w, h, 1.).unwrap();
            t.seal().unwrap()
        };
        let route = |s: &paint::Scene, x, y| {
            let pick = s
                .hits
                .target_at(s.viewport, x, y)
                .map(|(_, id, u, v)| (id, u, v));
            let scroll = s
                .hits
                .region_at(s.viewport, x, y)
                .map(|(p, axis)| (p.id, p.view.range, p.frame, axis));
            (pick, scroll)
        };
        let probe = |s: &paint::Scene, floor: bool| {
            let (x, y) = xy(610., 20.); // inside the viewport, beyond the port
            assert_eq!(route(s, x, y), (None, None));
            let (x, y) = xy(550., 20.);
            let (pick, region) = route(s, x, y);
            let (u, v) = xy(if floor { 550. } else { 500. }, 20.);
            assert_eq!(
                pick,
                Some((if floor { 2 } else { 3 }, f64::from(u), f64::from(v)))
            );
            assert_eq!(
                region.map(|(id, range, ..)| (id, range[usize::from(axis - 1)])),
                floor.then_some((1, 100.))
            );
        };
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&doc(false), 1.).unwrap().install(&mut t);
        let pin = refresh(&mut t);
        let old = pin.rasterize().unwrap();
        let mut floor_pin = None;
        for floor in [true, false, true] {
            p.apply(&set(2, 4, attrs(floor)), 1.)
                .unwrap()
                .install(&mut t);
            let s = refresh(&mut t);
            let mut plain = Tree::default();
            plain.upload(&doc(floor)).unwrap();
            let fresh = refresh(&mut plain);
            assert!(s.rasterize().unwrap() == fresh.rasterize().unwrap());
            let view = |t: &Tree| t.layers.scroll.view(t.elements.ids[&1]);
            assert_eq!(view(&t).range, view(&plain).range);
            for id in 1..=3 {
                assert_eq!(
                    t.layers.frames[t.elements.ids[&id]],
                    plain.layers.frames[plain.elements.ids[&id]]
                );
            }
            for i in 0..620 {
                for cross in [1., 20., 39.] {
                    let (x, y) = xy(i as f32 + 0.5, cross);
                    assert_eq!(route(&s, x, y), route(&fresh, x, y));
                }
            }
            probe(&s, floor);
            probe(&pin, false);
            assert!(pin.rasterize().unwrap() == old);
            if floor_pin.is_none() {
                floor_pin = Some((s, fresh.rasterize().unwrap()));
            }
            let (prior, pixels) = floor_pin.as_ref().unwrap();
            probe(prior, true);
            assert!(prior.rasterize().unwrap() == *pixels);
        }
    }
}
