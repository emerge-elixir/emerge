use super::*;

fn owner(width: Bytes, height: Bytes, policy: bool) -> Bytes {
    block(
        &[width, height, color([255, 0, 0]), vec![40, 1]]
            .into_iter()
            .chain(policy.then(|| sidebar::policy("height", 1000., "linear")))
            .collect::<Vec<_>>(),
    )
}
fn driver() -> Bytes {
    keyframes(
        &[block(&[px(1, 80.)]), block(&[vec![1, 0]])],
        2000.,
        "linear",
        &[1],
    )
}
fn doc(kind: u8, card: Bytes) -> Bytes {
    let cells = (3..11).collect::<Vec<_>>();
    upload(
        &[
            node(1, 1, block(&[px(1, 600.), px(2, 240.)]), &[2]),
            node(2, kind, card, &cells),
        ]
        .into_iter()
        .chain(cells.iter().map(|&id| {
            node(
                id,
                4,
                block(&[px(1, 40.), px(2, 20.), color([0, 0, 255]), vec![40, 1]]),
                &[],
            )
        }))
        .collect::<Vec<_>>(),
    )
}
fn compare(t: &mut Tree, kind: u8, at: Instant, scale: f32, w: f64, h: f64) -> paint::Scene {
    let mut plain = Tree::default();
    plain
        .upload_scaled(&doc(kind, owner(px(1, w), px(2, h), false)), scale)
        .unwrap();
    let view = (600. * scale, 240. * scale);
    plain.refresh(view.0, view.1, scale).unwrap();
    t.sample_motion(at);
    t.refresh(view.0, view.1, scale).unwrap();
    for (id, r) in plain.frames() {
        assert_eq!(
            t.layers.frames[t.elements.ids[&id]], r,
            "{kind} {scale} {id} {w} {h}"
        );
    }
    let s = t.seal().unwrap();
    let reference = plain.seal().unwrap();
    assert!(s.rasterize().unwrap() == reference.rasterize().unwrap());
    for y in 0..view.1 as usize {
        for x in [5., 39., 42., 165., 310.] {
            let hit = |s: &paint::Scene| {
                s.hits
                    .target_at(s.viewport, x * scale, y as f32 + 0.5)
                    .map(|(_, id, u, v)| (id, u, v))
            };
            assert_eq!(hit(&s), hit(&reference));
        }
    }
    s
}
fn show(t: &Tree, s: &paint::Scene, at: Instant) {
    s.size_frame.observe(at);
    t.motion_endpoints().observe(at);
}
#[test]
fn slider_parameters_survive_the_reflow_mask_and_an_independent_change_clock() {
    use crate::tree::slider::{Edit, Inbox};
    let attrs = |height, step| {
        block(&[
            driver(),
            number(82, 18.),
            number(80, 10.),
            px(2, height),
            sidebar::policy("height", 1000., "linear"),
            number(83, step),
            number(81, 30.),
        ])
    };
    let rail = |id, rgb| node(id, 4, block(&[px(2, 2.), color(rgb)]), &[]);
    let wire = upload(&[
        node(1, 1, block(&[px(1, 160.), px(2, 60.)]), &[2]),
        node(2, 13, attrs(20., 4.), &[3, 4, 5]),
        rail(3, [0; 3]),
        rail(4, [0, 0, 200]),
        node(5, 4, block(&[px(1, 10.), px(2, 10.), color([200; 3])]), &[]),
    ]);
    let at = Instant::now();
    for headroom in [0, 80] {
        let mut p = Publisher::new(headroom);
        let mut t = Tree::for_session(headroom);
        p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        let k = t.elements.ids[&2];
        let key = Attachment(k, t.elements.slots[k].attachment);
        let pins = [0, 0, 250, 500, 1000]
            .into_iter()
            .enumerate()
            .map(|(i, ms)| {
                let now = at + Duration::from_millis(ms);
                if i == 1 {
                    assert!(p.apply(&set(2, 13, attrs(40., -1.)), 1.).is_err());
                    p.apply(&set(2, 13, attrs(40., 4.)), 1.)
                        .unwrap()
                        .install_at(&mut t, now);
                }
                t.sample_motion(now);
                t.refresh(160., 60., 1.).unwrap();
                let s = t.seal().unwrap();
                let travel = 70. + ms as f32 * 0.04;
                assert_eq!(t.layers.frames[t.elements.ids[&5]].x, 0.4 * travel);
                assert_eq!(t.layers.frames[k].height, 20. + ms as f32 * 0.02);
                show(&t, &s, now);
                (s, travel)
            })
            .collect::<Vec<_>>();
        for (s, travel) in &pins {
            assert_eq!(
                s.navigation.as_ref().unwrap().slider(key).unwrap().1,
                [5., f64::from(*travel)]
            );
        }
        let (endpoint, _) = pins[0].0.navigation.as_ref().unwrap().slider(key).unwrap();
        let inbox = Inbox::default();
        assert!(
            inbox
                .edit(key, endpoint, Edit::Steps(1.), None, |_| unreachable!())
                .unwrap()
        );
        assert!(inbox.collect(&mut t));
        t.refresh(160., 60., 1.).unwrap();
        assert_eq!(t.layers.frames[t.elements.ids[&5]].x, 66.);
    }
}

#[test]
fn a_width_loop_reflows_the_current_content_goal_without_restarting_either_clock() {
    for scale in [0.5, 1., 2.] {
        for kind in [2, 3] {
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            let initial = doc(kind, owner(driver(), px(2, 200.), true));
            p.apply(&initial, scale).unwrap().install_at(&mut t, start);
            let old = compare(&mut t, kind, start, scale, 80., 200.);
            show(&t, &old, start);
            let pin = old.rasterize().unwrap();
            p.apply(&set(2, kind, owner(driver(), vec![2, 1], true)), scale)
                .unwrap()
                .install_at(&mut t, start);
            let first = compare(&mut t, kind, start, scale, 80., 200.);
            let receipt = first.size_frame.single_run();
            show(&t, &first, start);
            for (ms, lines) in [
                (250, 3.),
                (500, 2.),
                (750, 2.),
                (1000, 1.),
                (1500, 1.),
                (2000, 4.),
                (2500, 2.),
            ] {
                let w = 80. + 520. * (ms % 2000) as f64 / 2000.;
                let target = if kind == 2 { lines * 20. } else { 160. };
                let h = 200. + (target - 200.) * (ms as f64 / 1000.).min(1.);
                let s = compare(&mut t, kind, at(ms), scale, w, h);
                assert!(receipt.ptr_eq(&s.size_frame.single_run()));
                show(&t, &s, at(ms));
                assert!(t.motion_active());
            }
            assert!(old.rasterize().unwrap() == pin);
            let mut still = Tree::default();
            still
                .upload_scaled(&doc(kind, owner(driver(), vec![2, 1], true)), scale)
                .unwrap();
            compare(
                &mut still,
                kind,
                start,
                scale,
                80.,
                if kind == 2 { 80. } else { 160. },
            );
        }
    }
}

#[test]
fn a_refused_reflow_and_a_dropped_drawing_cannot_advance_or_replace_the_height_receipt() {
    let mut r = Raster::with_tree(Tree::for_session(0));
    let mut p = Publisher::new(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&doc(2, owner(driver(), px(2, 200.), true)), 1.)
        .unwrap()
        .install_at(&mut r.tree, start);
    let initial = compare(&mut r.tree, 2, start, 1., 80., 200.);
    show(&r.tree, &initial, start);
    p.apply(&set(2, 2, owner(driver(), vec![2, 1], true)), 1.)
        .unwrap()
        .install_at(&mut r.tree, start);
    let first = compare(&mut r.tree, 2, start, 1., 80., 200.);
    r.draw(600., 240., 1.).unwrap();
    show(&r.tree, &first, start);
    let receipt = first.size_frame.single_run();
    let pinned = r.pixels().to_vec();
    let hit = r.hit_at(64., 180.).unwrap();
    assert_eq!(hit.0, 2);
    assert!(
        p.apply(&set(3, 4, block(&[vec![1, 0], px(2, 20.)])), 1.)
            .is_err()
    );
    r.tree.sample_motion(at(500));
    assert!(r.tree.layout(600., 240., f32::MAX).is_err());
    let result = r.prepare(600., 240., 1.).unwrap().submit(|candidate, _| {
        assert!(candidate != pinned);
        Err("refused reflow".into())
    });
    assert_eq!(result.unwrap_err(), "refused reflow");
    drop(r.tree.motion_endpoints());
    assert_eq!(r.hit_at(64., 180.), Some(hit));
    assert!(r.pixels() == pinned);
    let lost = compare(&mut r.tree, 2, at(500), 1., 210., 120.);
    assert!(lost.hits.target_at(lost.viewport, 64., 180.).is_none());
    for (ms, w, h, install) in [
        (750, 275., 80., true),
        (1000, 340., 20., false),
        (1100, 366., 20., true),
    ] {
        let scene = compare(&mut r.tree, 2, at(ms), 1., w, h);
        assert!(receipt.ptr_eq(&scene.size_frame.single_run()));
        if install {
            show(&r.tree, &scene, at(ms));
        }
        assert_eq!(receipt.upgrade().unwrap().finished(), ms == 1100);
    }
    assert!(first.rasterize().unwrap() == pinned);
}

#[derive(Clone, Copy, Debug)]
struct History {
    kind: u8,
    axis: u8,
    cross: bool,
    curve: &'static str,
    looping: bool,
    scale: f32,
}
impl History {
    fn lanes(self, target: Bytes, ms: f64, driver: Option<Bytes>) -> (Bytes, Bytes) {
        let Self {
            kind,
            axis,
            cross,
            curve,
            looping,
            ..
        } = self;
        let policy = sidebar::policy(if axis == 1 { "height" } else { "width" }, ms, curve);
        let keys = keyframes(
            &[
                block(&[px(axis, 80.)]),
                block(&[vec![axis, 0]]),
                block(&[px(axis, 40.)]),
                block(&[vec![axis, 0]]),
            ],
            2000.,
            curve,
            if looping { &[1] } else { &[2, 0, 0, 0, 3] },
        );
        let mut row = vec![px(axis, 600.), vec![40, 1]];
        let mut child = vec![driver.unwrap_or(keys), color([255, 0, 0])];
        if cross {
            row.push(target);
            if ms > 0. {
                row.push(policy);
            }
            child.push(vec![3 - axis, 1]);
        } else {
            row.push(px(3 - axis, 600.));
            child.push(target);
            if ms > 0. {
                child.push(policy);
            }
        }
        if kind == 13 {
            child.extend([
                number(80, 0.),
                number(81, 100.),
                number(82, 50.),
                number(83, 1.),
            ]);
        }
        (block(&row), block(&child))
    }
    fn doc(self, target: Bytes, ms: f64, driver: Option<Bytes>) -> Bytes {
        let (row, child) = self.lanes(target, ms, driver);
        let ids = (3..if self.kind == 13 { 6 } else { 11 }).collect::<Vec<_>>();
        let cells = ids.iter().map(|&id| {
            let mut fields = if self.kind == 13 && id < 5 {
                vec![px(2, 10.)]
            } else {
                vec![px(self.axis, 40.), px(3 - self.axis, 20.)]
            };
            if self.kind == 7 {
                fields.push(vec![5, 0]);
            }
            fields.push(color([0, 0, 255]));
            node(id, 4, block(&fields), &[])
        });
        upload(
            &[node(1, 1, row, &[2]), node(2, self.kind, child, &ids)]
                .into_iter()
                .chain(cells)
                .collect::<Vec<_>>(),
        )
    }
    fn edit(self, target: Bytes, ms: f64) -> Bytes {
        let (row, child) = self.lanes(target, ms, None);
        if self.cross {
            set(1, 1, row)
        } else {
            set(2, self.kind, child)
        }
    }
    fn check(self) {
        let Self {
            axis, curve, scale, ..
        } = self;
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let start = Instant::now();
        let at = |us| start + Duration::from_micros(us);
        let publish = |p: &mut Publisher, t: &mut Tree, data: Bytes, us| {
            p.apply(&data, scale)
                .unwrap_or_else(|e| panic!("{self:?} {us}: {e}"))
                .install_at(t, at(us))
        };
        publish(&mut p, &mut t, self.doc(px(3 - axis, 200.), 4500., None), 0);
        let coord = |t: &Tree, id, dim| {
            let f = t.layers.frames[t.elements.ids[&id]];
            if dim == 1 {
                f.width / scale
            } else {
                f.height / scale
            }
        };
        let state = |t: &Tree| coord(t, if self.cross { 1 } else { 2 }, 3 - axis);
        let draw = |t: &mut Tree, us| {
            t.sample_motion(at(us));
            t.refresh(600. * scale, 600. * scale, scale).unwrap();
            let s = t.seal().unwrap();
            let phase = (us % 2_000_000) as f64 / 2_000_000. * 3.;
            let j = phase.floor() as usize;
            let values = [80., 600., 40., 600.];
            let width =
                values[j] + (values[j + 1] - values[j]) * viewport::eased(curve, phase.fract());
            let withdraw = scale == 0.5;
            let width = if withdraw && us >= 3_100_000 || !self.looping && us >= 6_000_000 {
                600.
            } else {
                width
            };
            let actual = coord(t, 2, axis);
            assert!(
                (f64::from(actual) - width).abs() < 0.001,
                "{self:?} {us} width={actual} expected={width}"
            );
            s
        };
        let s = draw(&mut t, 0);
        show(&t, &s, start);
        drop(s);
        publish(&mut p, &mut t, self.edit(vec![3 - axis, 1], 4500.), 0);
        let first = draw(&mut t, 0);
        show(&t, &first, start);
        let receipt = first.size_frame.single_run();
        for us in [
            250_000, 500_000, 666_667, 900_000, 1_333_334, 1_500_000, 2_000_000, 2_100_000,
        ] {
            let s = draw(&mut t, us);
            assert!(
                receipt.ptr_eq(&s.size_frame.single_run()),
                "{self:?} {us} changed run"
            );
            if curve == "linear" && !self.looping && scale == 0.5 {
                let literal = |target| {
                    let mut plain = Tree::default();
                    let data = self.doc(target, 0., Some(px(axis, coord(&t, 2, axis).into())));
                    plain.upload_scaled(&data, scale).unwrap();
                    plain.refresh(600. * scale, 600. * scale, scale).unwrap();
                    plain
                };
                let goal = state(&literal(vec![3 - axis, 1]));
                let expected = 200. + (f64::from(goal) - 200.) * us as f64 / 4_500_000.;
                assert!(
                    (f64::from(state(&t)) - expected).abs() < 0.001,
                    "{self:?} {us} {} vs {expected} goal={goal}",
                    state(&t)
                );
                let mut reference = literal(px(3 - axis, state(&t).into()));
                for (id, r) in reference.frames() {
                    assert_eq!(
                        t.layers.frames[t.elements.ids[&id]], r,
                        "{self:?} {us} {id}"
                    );
                }
                let plain = reference.seal().unwrap();
                assert!(
                    s.rasterize().unwrap() == plain.rasterize().unwrap(),
                    "{self:?} {us}"
                );
                for i in 0..300 {
                    let hit = |s: &paint::Scene| {
                        s.hits
                            .target_at(s.viewport, i as f32 + 0.5, i as f32 + 0.5)
                            .map(|(_, id, u, v)| (id, u, v))
                    };
                    assert_eq!(hit(&s), hit(&plain));
                }
            }
            show(&t, &s, at(us));
        }
        let old = draw(&mut t, 2_150_000);
        show(&t, &old, at(2_150_000));
        let from = state(&t);
        assert_ne!(from, 200., "{self:?}");
        publish(
            &mut p,
            &mut t,
            self.edit(px(3 - axis, 240.), 800.),
            2_250_000,
        );
        t.sample_motion(at(2_250_000));
        assert!(t.layout(600., 600., f32::MAX).is_err());
        let dropped = draw(&mut t, 2_250_000);
        let next = dropped.size_frame.single_run();
        assert!(!receipt.ptr_eq(&next));
        assert_eq!(state(&t), from);
        for us in [
            2_400_000, 2_666_667, 2_950_000, 3_050_000, 3_100_000, 3_200_000,
        ] {
            if us == 3_100_000 && scale == 0.5 {
                let (_, child) = self.lanes(px(3 - axis, 240.), 800., Some(vec![axis, 0]));
                publish(&mut p, &mut t, set(2, self.kind, child), us);
            }
            let s = draw(&mut t, us);
            let expected = f64::from(from)
                + (240. - f64::from(from))
                    * viewport::eased(curve, (us - 2_400_000) as f64 / 800_000.);
            let value = state(&t);
            assert!(
                (f64::from(value) - expected).abs() < 0.001,
                "{self:?} {us} {value} vs {expected}"
            );
            assert!(next.ptr_eq(&s.size_frame.single_run()));
            show(&t, &s, at(us));
            assert_eq!(next.upgrade().unwrap().finished(), us == 3_200_000);
        }
        assert_eq!(t.motion_active(), scale != 0.5);
        if scale != 0.5 {
            let end = draw(&mut t, 6_000_000);
            show(&t, &end, at(6_000_000));
            assert_eq!(t.motion_active(), self.looping);
        }
    }
}
#[test]
fn a_four_key_repeat_interrupts_from_the_last_install_and_retries_with_no_time_spent() {
    for kind in [2, 7, 8, 13] {
        for axis in [1, 2] {
            for cross in [false, true] {
                for looping in [false, true] {
                    for curve in ["linear", "ease_in", "ease_out", "ease_in_out"] {
                        for scale in [0.5, 2.] {
                            History {
                                kind,
                                axis,
                                cross,
                                curve,
                                looping,
                                scale,
                            }
                            .check();
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn detached_reflow_keeps_the_parent_change_and_renders_the_childs_first_pixel_key() {
    for (kind, axis) in [
        (2, 1),
        (2, 2),
        (3, 1),
        (7, 1),
        (7, 2),
        (8, 1),
        (8, 2),
        (13, 1),
        (13, 2),
    ] {
        let history = History {
            kind,
            axis,
            cross: true,
            curve: "linear",
            looping: true,
            scale: 1.,
        };
        let goal = || vec![3 - axis, 1];
        let wire = history.doc(goal(), 500., None);
        let ordinary = history.doc(goal(), 0., Some(px(axis, 80.)));
        let at = Instant::now();
        let mut p = Publisher::new(80);
        let mut live = Tree::for_session(80);
        p.apply(&wire, 1.).unwrap().install_at(&mut live, at);
        live.sample_motion(at);
        live.refresh(600., 600., 1.).unwrap();
        let shown = live.seal().unwrap();
        let mut reference = Tree::default();
        reference.upload(&ordinary).unwrap();
        reference.refresh(600., 600., 1.).unwrap();
        let expected = reference.seal().unwrap().rasterize().unwrap();
        assert!(shown.rasterize().unwrap() == expected);
        let mut d = Tree::default();
        d.upload(&wire)
            .unwrap_or_else(|e| panic!("{history:?}: {e}"));
        d.refresh(600., 600., 1.).unwrap();
        assert_eq!(d.encode(), wire);
        assert!(!d.motion_active());
        assert!(d.seal().unwrap().rasterize().unwrap() == expected);
        // An invalid edit to a grandchild must invalidate the parent's proof.
        let bad_cell = set(3, 4, block(&[vec![2, 0]]));
        assert!(d.patch(&bad_cell).is_err());
        assert_eq!(d.encode(), wire);
        let (row, child) = history.lanes(goal(), 500., None);
        d.patch(&set(1, 1, row)).unwrap();
        d.patch(&set(2, kind, child)).unwrap();
        d.refresh(600., 600., 1.).unwrap();
        assert!(d.seal().unwrap().rasterize().unwrap() == expected);
        // The same first key is also usable without a parent clock.
        let (plain, _) = history.lanes(goal(), 0., None);
        d.patch(&set(1, 1, plain)).unwrap();
        assert_eq!(d.encode(), history.doc(goal(), 0., None));
        d.refresh(600., 600., 1.).unwrap();
        assert!(d.seal().unwrap().rasterize().unwrap() == expected);
        assert!(shown.rasterize().unwrap() == expected);
    }
}

#[test]
fn a_sparse_edit_cannot_strand_a_reflow_driver_or_change_its_offer_axis() {
    for axis in [1, 2] {
        let history = History {
            kind: 2,
            axis,
            cross: true,
            curve: "linear",
            looping: true,
            scale: 1.,
        };
        let target = || px(3 - axis, 200.);
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let start = Instant::now();
        p.apply(&history.doc(target(), 4500., None), 1.)
            .unwrap()
            .install_at(&mut t, start);
        t.sample_motion(start);
        t.refresh(600., 600., 1.).unwrap();
        let first = t.seal().unwrap();
        show(&t, &first, start);
        let pin = first.rasterize().unwrap();
        let opposite = History {
            axis: 3 - axis,
            ..history
        };
        let (_, wrong_axis) = opposite.lanes(px(axis, 200.), 4500., None);
        let stationary = block(&[px(axis, 600.), target()]);
        for patch in [set(1, 1, stationary), set(2, 2, wrong_axis)] {
            assert!(
                matches!(p.apply(&patch,1.),Err(e) if e=="a reflow change needs an independent pixel Row")
            );
        }
        let now = start + Duration::from_millis(500);
        t.sample_motion(now);
        t.refresh(600., 600., 1.).unwrap();
        let f = t.layers.frames[t.elements.ids[&2]];
        assert_eq!(if axis == 1 { f.width } else { f.height }, 470.);
        assert!(first.rasterize().unwrap() == pin);
    }
}
