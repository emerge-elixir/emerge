use super::*;
mod overflow;
mod rails;

pub(super) fn attrs(min: f64, max: f64, v: f64, step: f64) -> Bytes {
    block(&[
        number(80, min),
        number(81, max),
        number(82, v),
        number(83, step),
        vec![1, 0],
        px(2, 40.),
    ])
}
pub(super) fn tree(v: f64) -> Bytes {
    with_slots(attrs(0., 100., v, 1.))
}
fn with_slots(host: Bytes) -> Bytes {
    upload(&[
        node(1, 13, host, &[2, 3, 4]),
        node(2, 4, block(&[px(2, 8.), color([40, 40, 40])]), &[]),
        node(3, 4, block(&[px(2, 8.), color([0, 255, 0])]), &[]),
        node(
            4,
            4,
            block(&[px(1, 20.), px(2, 20.), color([255, 0, 0]), vec![40, 1]]),
            &[],
        ),
    ])
}
#[test]
fn rail_width_is_an_offer_not_an_intrinsic_and_real_viewport_changes_recompute_it() {
    let mut r = Raster::default();
    r.tree.upload(&tree(25.)).unwrap();
    r.draw(200., 40., 1.).unwrap();
    assert_eq!(bounds(&r, 3).width, 45.);
    r.tree.patch(&set(1, 13, attrs(0., 100., 75., 1.))).unwrap();
    r.draw(200., 40., 1.).unwrap();
    assert_eq!((bounds(&r, 3).width, bounds(&r, 4).x), (135., 135.));
    assert!(!(1..=4).any(|k| ran(&r, Measure, k)));
    for (w, scale, travel) in [
        (12., 1., 0.),
        (200., 1., 180.),
        (200., 2., 160.),
        (60., 1., 40.),
    ] {
        r.draw(w, 80., scale).unwrap();
        let t = bounds(&r, 2);
        assert_eq!((t.x, t.width), (10. * scale, travel));
        assert_eq!(bounds(&r, 4).x, travel * 0.75);
        assert_eq!(bounds(&r, 3).width, travel * 0.75);
    }
    // Moving a former rail outside the slider restores its automatic width.
    r.tree
        .patch(&patch(1, 5, &[node(5, 1, block(&[]), &[3])]))
        .unwrap();
    draw(&mut r);
    assert_eq!(bounds(&r, 3).width, 0.);
}
#[test]
fn invalid_slider_parameters_and_slot_edits_refuse_atomically_in_both_ingresses() {
    let mut writer = Publisher::new(0);
    let mut actor = Tree::for_session(0);
    let mut t = Tree::default();
    let wire = tree(25.);
    t.upload(&wire).unwrap();
    writer.apply(&wire, 1.).unwrap().install(&mut actor);
    let old = t.encode();
    actor.refresh(200., 40., 1.).unwrap();
    let pinned = actor.seal().unwrap();
    let before = pinned.rasterize().unwrap();
    let with_extra = |field: Bytes| {
        let mut a = attrs(0., 1., 0.5, 0.);
        a[1] += 1;
        a.extend(field);
        set(1, 13, a)
    };
    for bad in [
        set(1, 13, attrs(5., 5., 4., 0.)),
        set(1, 13, attrs(0., 1., f64::NAN, 0.)),
        set(1, 13, attrs(0., 1., 0., -1.)),
        set(1, 13, attrs(0., f64::INFINITY, 0., 0.)),
        with_extra(number(80, 0.)),
        with_extra(vec![88, 1]),
        with_extra(vec![56, 2]),
        set(1, 13, block(&[number(82, 5.)])),
        set(2, 4, block(&[vec![1, 1]])),
        order(1, 13, &[2, 4]),
        order(1, 13, &[4, 3, 2]),
        patch(3, 0, &[]),
        patch(2, 6, &[node(6, 4, block(&[px(1, 1.)]), &[])]),
    ] {
        let why = t.patch(&bad).unwrap_err();
        assert_eq!(writer.apply(&bad, 1.).err(), Some(why));
        assert_eq!(t.encode(), old);
    }
    // Values on the wire need not come from the normalizing Elixir helper.
    for (v, expected) in [(-100., 0.), (11.5, 45.), (16.9, 90.), (500., 180.)] {
        let edit = set(1, 13, attrs(10., 22., v, 3.));
        t.patch(&edit).unwrap();
        writer.apply(&edit, 1.).unwrap().install(&mut actor);
        for tree in [&mut t, &mut actor] {
            tree.refresh(200., 40., 1.).unwrap();
            assert_eq!(tree.layers.frames[tree.elements.ids[&3]].width, expected);
        }
    }
    assert_eq!(pinned.rasterize().unwrap(), before);
}

#[test]
fn turned_thumb_reserves_occupied_width_not_its_unturned_border_box() {
    let mut r = Raster::default();
    r.tree.upload(&tree(50.)).unwrap();
    for (angle, travel) in [(90., 192.), (0., 180.)] {
        let thumb = block(&[px(1, 20.), px(2, 8.), number(79, angle)]);
        r.tree.patch(&set(4, 4, thumb)).unwrap();
        r.draw(200., 40., 1.).unwrap();
        assert_eq!(bounds(&r, 2).width, travel);
        assert_eq!(bounds(&r, 2).x, (200. - travel) / 2.);
        assert_eq!(bounds(&r, 4).x, travel / 2.);
    }
}

#[test]
fn unfunded_slider_histories_refuse_the_whole_draft_before_changing_the_installed_grab() {
    use crate::tree::slider::{Edit, Inbox};
    let mut t = Tree::for_session(0);
    let mut w =
        Publisher::with_storage(0, storage::Storage::with_limits(1 << 20, 1 << 29, 1 << 20));
    w.apply(&tree(0.), 1.).unwrap().install(&mut t);
    t.refresh(200., 40., 1.).unwrap();
    let scene = t.seal().unwrap();
    let nav = scene.navigation.as_ref().unwrap();
    let k = nav.tab(None, false).unwrap().key;
    let (ep, _) = nav.slider(k).unwrap();
    let ids: Vec<_> = (0..32).map(|i| 10 + 4 * i).collect();
    let records = std::iter::once(node(500, 3, block(&[]), &ids))
        .chain(ids.iter().flat_map(|&id| {
            [
                node(id, 13, attrs(0., 100., 50., 5.), &[id + 1, id + 2, id + 3]),
                node(id + 1, 4, block(&[]), &[]),
                node(id + 2, 4, block(&[]), &[]),
                node(id + 3, 4, block(&[]), &[]),
            ]
        }))
        .collect::<Vec<_>>();
    assert_eq!(
        w.apply(&patch(1, 500, &records), 1.).err().as_deref(),
        Some(storage::LIMIT)
    );
    let inbox = Inbox::default();
    assert!(
        inbox
            .edit(
                k,
                ep,
                Edit::Point(0.5),
                Some(crate::tree::slider::DEFAULT_TTL),
                |v| assert_eq!(v, 50.)
            )
            .unwrap()
    );
    w.apply(&set(1, 13, attrs(0., 100., 50., 1.)), 1.)
        .unwrap()
        .install(&mut t);
    assert!(inbox.collect(&mut t));
    t.refresh(200., 40., 1.).unwrap();
    assert_eq!(t.layers.frames[t.elements.ids[&3]].width, 90.);
}

#[test]
fn imposed_rail_travel_wins_over_the_current_width_sample_after_a_resize() {
    use std::time::{Duration, Instant};
    let at = Instant::now();
    let sample = motion::keyframes(
        &[
            block(&[px(1, 10.), number(35, 1.)]),
            block(&[px(1, 210.), number(35, 0.)]),
        ],
        1000.,
        "linear",
        &[0],
    );
    let rail = |fields: &[Bytes]| {
        block(&[&[px(2, 8.), color([255, 0, 0]), vec![40, 1]][..], fields].concat())
    };
    let host = |w| {
        block(&[
            number(80, 0.),
            number(81, 100.),
            number(82, 0.),
            number(83, 1.),
            px(1, w),
            px(2, 40.),
        ])
    };
    let doc = |w, extra: &[Bytes]| {
        upload(&[
            node(1, 13, host(w), &[2, 3, 4]),
            node(2, 4, rail(extra), &[]),
            node(3, 4, block(&[px(2, 8.)]), &[]),
            node(4, 4, block(&[px(1, 40.), px(2, 40.)]), &[]),
        ])
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&doc(600., std::slice::from_ref(&sample)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let mut first = None;
    for (ms, width, opacity) in [
        (0, 600., 1.),
        (500, 600., 0.5),
        (500, 500., 0.5),
        (750, 500., 0.25),
    ] {
        let now = at + Duration::from_millis(ms);
        if ms == 500 && width == 500. {
            p.apply(&set(1, 13, host(width)), 1.)
                .unwrap()
                .install_at(&mut t, now);
        }
        t.sample_motion(now);
        t.refresh(600., 40., 1.).unwrap();
        let scene = t.seal().unwrap();
        let edge = width as f32 - 20.;
        let target = |x| {
            scene
                .hits
                .target_at(scene.viewport, x, 20.)
                .map(|(_, id, u, v)| (id, u, v))
        };
        assert_eq!(t.layers.frames[t.elements.ids[&2]].width, edge - 20.);
        assert_eq!(target(edge - 0.5), Some((2, f64::from(edge) - 20.5, 4.)));
        assert_ne!(target(edge + 0.5).map(|p| p.0), Some(2));
        let mut plain = Tree::default();
        plain.upload(&doc(width, &[number(35, opacity)])).unwrap();
        plain.refresh(600., 40., 1.).unwrap();
        assert_eq!(
            scene.rasterize().unwrap(),
            plain.seal().unwrap().rasterize().unwrap()
        );
        if ms == 0 {
            first = Some(scene);
            t.motion_endpoints().observe(at);
        }
    }
    let pin = first.unwrap();
    assert_eq!(pin.hits.target_at(pin.viewport, 579., 20.).unwrap().1, 2);
    assert!(
        p.apply(&set(2, 4, rail(&[px(1, 10.), sample])), 1.)
            .is_err()
    );
}

#[test]
fn a_turned_slider_paints_and_picks_the_same_travel_at_both_ends() {
    let slider = |value| {
        block(&[
            px(1, 180.),
            px(2, 38.),
            vec![5, 1],
            vec![6, 1],
            number(79, -90.),
            number(80, 0.),
            number(81, 100.),
            number(82, value),
            number(83, 1.),
        ])
    };
    let rail = |id, rgb| node(id, 4, block(&[px(2, 8.), color(rgb)]), &[]);
    let root = block(&[
        px(1, 96.),
        px(2, 228.),
        boundaries::uniform(3, 14.),
        color([10; 3]),
    ]);
    let wire = upload(&[
        node(1, 4, root, &[2]),
        node(2, 13, slider(0.), &[3, 4, 5]),
        rail(3, [68, 84, 92]),
        rail(4, [126, 204, 176]),
        node(5, 4, nearby::chip(24., 24., [228, 252, 242], false), &[]),
    ]);
    let mut t = Tree::for_session(0);
    let mut w = Publisher::new(0);
    w.apply(&wire, 1.).unwrap().install(&mut t);
    for (value, center) in [(0., 192), (50., 114), (100., 36), (0., 192)] {
        w.apply(&set(2, 13, slider(value)), 1.)
            .unwrap()
            .install(&mut t);
        t.refresh(96., 228., 1.).unwrap();
        let s = t.seal().unwrap();
        let pixels = s.rasterize().unwrap();
        let nav = s.navigation.as_ref().unwrap();
        let key = nav.tab(None, false).unwrap().key;
        assert_eq!(nav.slider(key).unwrap().1, [12., 156.]);
        // The 180 px logical x axis runs upward from y=204 to y=24.
        for y in 0..228 {
            let expected = if (center - 12..center + 12).contains(&y) {
                [228, 252, 242, 255]
            } else if !(36..192).contains(&y) {
                [10, 10, 10, 255]
            } else if y > center {
                [126, 204, 176, 255]
            } else {
                [68, 84, 92, 255]
            };
            assert_eq!(
                pixels.as_chunks::<4>().0[y * 96 + 48],
                expected,
                "value {value}, y={y}"
            );
            let point = y as f32 + 0.5;
            let listener = s.hits.listener_at(s.viewport, 48., point);
            if (24..204).contains(&y) {
                let l = listener.unwrap();
                assert_eq!((l.key, l.local), (key, [204. - f64::from(point), 19.]));
            } else {
                assert!(listener.is_none());
            }
        }
    }
}

#[test]
fn a_runtime_value_moves_the_thumb_and_fill_without_measuring_the_slots() {
    use crate::tree::slider::{Edit, Inbox};
    let fixed = |value| {
        with_slots(block(&[
            px(1, 200.),
            px(2, 40.),
            number(80, 0.),
            number(81, 100.),
            number(82, value),
            number(83, 1.),
        ]))
    };
    let mut t = Tree::for_session(0);
    Publisher::new(0)
        .apply(&fixed(25.), 1.)
        .unwrap()
        .install(&mut t);
    t.refresh(240., 60., 1.).unwrap();
    let initial = t.seal().unwrap();
    let first = initial.rasterize().unwrap();
    let nav = initial.navigation.as_ref().unwrap();
    let key = nav.tab(None, false).unwrap().key;
    let (ep, track) = nav.slider(key).unwrap();
    assert_eq!(track, [10., 180.]);
    let frame = |t: &Tree, id| t.layers.frames[t.elements.ids[&id]];
    let rail = frame(&t, 2);
    let inbox = Inbox::default();
    for (from, to, value) in [(45., 135., 75.), (135., 45., 25.)] {
        let propose = || {
            inbox
                .edit(key, ep, Edit::Point(value / 100.), None, |_| {
                    panic!("no change listener")
                })
                .unwrap()
        };
        assert!(propose());
        assert_eq!(frame(&t, 4).x, from);
        assert!(inbox.collect(&mut t));
        t.refresh(240., 60., 1.).unwrap();
        assert!(
            t.layers
                .trace
                .iter()
                .all(|&(pass, id, _)| pass != Measure && id != 2)
        );
        for id in [1, 3, 4] {
            assert!(t.layers.trace.contains(&(Place, id, Outputs::Both)));
        }
        let s = t.seal().unwrap();
        let pixels = s.rasterize().unwrap();
        assert_eq!(frame(&t, 2), rail);
        assert_eq!((frame(&t, 3).width, frame(&t, 4).x), (to, to));
        assert_eq!(s.navigation.as_ref().unwrap().slider(key).unwrap().1, track);
        let mut cold = Raster::default();
        cold.tree.upload(&fixed(value)).unwrap();
        assert_eq!(pixels, cold.draw(240., 60., 1.).unwrap());
        assert_eq!(pixels == first, value == 25.);
        assert_eq!(initial.rasterize().unwrap(), first);
        assert!(!propose());
        assert!(!inbox.collect(&mut t));
        t.refresh(240., 60., 1.).unwrap();
        assert!(t.layers.trace.is_empty());
    }
}

#[test]
fn a_looping_slider_imposes_both_rail_widths_through_the_finite_release() {
    use std::time::{Duration, Instant};
    let keys = |a, from, end, ms, repeat| {
        motion::keyframes(
            &[block(&[px(a, from)]), block(&[end])],
            ms,
            "linear",
            &[repeat],
        )
    };
    for axis in [1, 2] {
        let doc = |pose: Option<f64>| {
            let rail = |id, ink, from, ms, repeat| {
                let mut a = vec![px(2, 8.), color(ink), vec![40, 1]];
                if pose.is_none() {
                    a.push(keys(1, from, vec![1, 0], ms, repeat));
                }
                node(id, 4, block(&a), &[])
            };
            let mut host = vec![
                number(80, 0.),
                number(81, 100.),
                number(82, 50.),
                number(83, 1.),
                px(
                    1,
                    if axis == 1 {
                        pose.unwrap_or(600.)
                    } else {
                        600.
                    },
                ),
                px(2, if axis == 2 { pose.unwrap_or(600.) } else { 40. }),
            ];
            if pose.is_none() {
                host.push(keys(axis, 600., px(axis, 800.), 2000., 1));
            }
            upload(&[
                node(1, 13, block(&host), &[2, 3, 4]),
                rail(2, [255, 0, 0], 40., 1000., 0),
                rail(3, [0, 0, 255], 200., 2000., 1),
                node(4, 4, block(&[px(1, 40.), px(2, 40.)]), &[]),
            ])
        };
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        let start = Instant::now();
        p.apply(&doc(None), 1.).unwrap().install_at(&mut t, start);
        let h = if axis == 1 { 40. } else { 800. };
        for ms in [0, 250, 500, 750, 1000, 1500, 2100] {
            let at = start + Duration::from_millis(ms);
            let size = 600. + (ms % 2000) as f64 / 10.;
            let mut cold = Tree::default();
            cold.upload(&doc(Some(size))).unwrap();
            cold.refresh(800., h, 1.).unwrap();
            t.sample_motion(at);
            t.refresh(800., h, 1.).unwrap();
            let s = t.seal().unwrap();
            let travel = if axis == 1 { size as f32 - 40. } else { 560. };
            for (id, width) in [(2, travel), (3, travel * 0.5)] {
                let k = t.elements.ids[&id];
                let f = t.layers.frames[k];
                assert_eq!(f.width, width);
                assert_eq!(f, cold.layers.frames[cold.elements.ids[&id]]);
                let x = if id == 2 { travel - 1. } else { 24. };
                let (_, target, u, v) = s.hits.target_at(s.viewport, x, f.y + 4.).unwrap();
                assert_eq!((target, u, v), (id, f64::from(x) - 20., 4.));
            }
            assert!(s.rasterize().unwrap() == cold.seal().unwrap().rasterize().unwrap());
            if ms != 1000 {
                t.motion_endpoints().observe(at);
            }
            assert!(t.motion_active());
            assert_eq!(
                t.elements.attrs.motion.ticking(t.elements.ids[&2]),
                ms <= 1000
            );
            if ms == 500 {
                assert!(
                    p.apply(&set(2, 4, block(&[px(1, 90.), px(2, 8.)])), 1.)
                        .is_err()
                );
            }
        }
        let mut still = Tree::default();
        still.upload(&doc(None)).unwrap();
        still.refresh(800., h, 1.).unwrap();
        assert_eq!(still.layers.frames[still.elements.ids[&2]].width, 560.);
    }
}
