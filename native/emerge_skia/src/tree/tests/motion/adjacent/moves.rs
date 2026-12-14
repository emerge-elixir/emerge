//! Two independent offers. A sparse move can change lanes without changing identity.
use super::*;

struct Lanes(u8);
impl Lanes {
    fn xy(&self, main: f32, cross: f32) -> (f32, f32) {
        if self.0 == 1 {
            (main, cross)
        } else {
            (cross, main)
        }
    }
    fn kind(&self) -> u8 {
        if self.0 == 1 { 1 } else { 3 }
    }
    fn peer(&self, ink: [u8; 3]) -> Bytes {
        block(&[
            vec![self.0, 0],
            px(3 - self.0, 12.),
            color(ink),
            vec![40, 1],
        ])
    }
    fn doc(&self, a: Bytes, b: Bytes) -> Bytes {
        let kind = self.kind();
        upload(&[
            node(
                20,
                4 - kind,
                block(&[px(self.0, 600.), px(3 - self.0, 24.)]),
                &[1, 10],
            ),
            node(1, kind, parent(self.0, 600.), &[2, 3]),
            node(2, 4, a, &[]),
            node(3, 4, b, &[]),
            node(10, kind, parent(self.0, 400.), &[11]),
            node(11, 4, self.peer([0, 255, 0]), &[]),
        ])
    }
    fn shift(&self, moved: bool) -> Bytes {
        let kind = self.kind();
        let (first, second): (&[u64], &[u64]) = if moved {
            (&[3], &[2, 11])
        } else {
            (&[2, 3], &[11])
        };
        patch(
            20,
            20,
            &[
                edges(20, 4 - kind, &[1, 10]),
                edges(1, kind, first),
                edges(10, kind, second),
            ],
        )
    }
    fn draw(&self, t: &mut Tree, at: Instant) -> paint::Scene {
        let (w, h) = self.xy(600., 24.);
        t.sample_motion(at);
        t.refresh(w, h, 1.).unwrap();
        t.seal().unwrap()
    }
    fn check(&self, s: &paint::Scene, owner: Attachment, moved: bool, a: usize, b: usize) {
        self.check_lanes(s, owner, moved, [a, b, 400]);
    }
    fn check_lanes(
        &self,
        s: &paint::Scene,
        owner: Attachment,
        moved: bool,
        [a, b, lower_end]: [usize; 3],
    ) {
        let pixels = s.rasterize().unwrap();
        let stride = self.xy(600., 24.).0 as usize;
        for (lower, cross) in [(false, 4.), (true, 16.)] {
            let start = if moved == lower { a } else { 0 };
            let end = if lower { lower_end } else { start + b };
            for i in 0..600 {
                let (x, y) = self.xy(i as f32 + 0.5, cross + 0.5);
                let pixel = pixels.as_chunks::<4>().0[y as usize * stride + x as usize];
                let hit = s.hits.target_at(s.viewport, x, y);
                let (rgb, id, origin) = if i < start {
                    ([255, 0, 0, 255], 2, 0)
                } else if i >= end {
                    assert_eq!((pixel, hit), ([0; 4], None));
                    continue;
                } else if lower {
                    ([0, 255, 0, 255], 11, start)
                } else {
                    ([0, 0, 255, 255], 3, start)
                };
                assert_eq!(pixel, rgb, "at {x},{y}, expected {a}/{b}");
                let (key, target, u, v) = hit.unwrap();
                if id == 2 {
                    assert_eq!(key, owner);
                }
                let local = self.xy((i - origin) as f32 + 0.5, 4.5);
                assert_eq!((target, u, v), (id, local.0 as f64, local.1 as f64));
            }
        }
    }
    fn check_return(&self, t: &Tree, s: &paint::Scene, tag: Attachment, a: f32, b: f32) {
        for (id, expected) in [(2, a), (3, b)] {
            let f = t.layers.frames[t.elements.ids[&id]];
            assert!((self.xy(f.width, f.height).0 - expected).abs() < 0.001);
        }
        let pixels = s.rasterize().unwrap();
        for u in [a - 2., 250., a + 2.] {
            let (x, y) = self.xy(u, 4.);
            let stride = self.xy(600., 24.).0 as usize;
            let i = y as usize * stride + x as usize;
            let (key, id, lx, ly) = s.hits.target_at(s.viewport, x, y).unwrap();
            let (rgb, expected, local) = if u < a {
                assert_eq!(key, tag);
                ([255, 0, 0, 255], 2, u)
            } else {
                ([0, 0, 255, 255], 3, u - a)
            };
            assert_eq!(pixels.as_chunks::<4>().0[i], rgb);
            let (x, y) = self.xy(local, 4.);
            assert_eq!((id, lx, ly), (expected, x as f64, y as f64));
        }
    }
}

#[test]
fn a_refused_or_discarded_lane_detour_keeps_the_running_and_held_pair_on_time() {
    enum Move {
        Refused,
        Dropped,
        Installed,
    }
    for axis in [1, 2] {
        let lanes = Lanes(axis);
        for held in [false, true] {
            for attempt in [Move::Refused, Move::Dropped, Move::Installed] {
                let a = two_keys(
                    axis,
                    px(axis, 40.),
                    vec![axis, 0],
                    if held { 500. } else { 1000. },
                    [255, 0, 0],
                );
                let b = if held {
                    owner(axis, false, 2000., "linear", &[0])
                } else {
                    lanes.peer([0, 0, 255])
                };
                let mut t = Tree::for_session(0);
                let mut p = Publisher::new(0);
                let start = Instant::now();
                let at = |ms| start + Duration::from_millis(ms);
                p.apply(&lanes.doc(a, b), 1.)
                    .unwrap()
                    .install_at(&mut t, start);
                let k = t.elements.ids[&2];
                let tag = Attachment(k, t.elements.slots[k].attachment);
                let show = |t: &mut Tree, ms, a, b| {
                    let s = lanes.draw(t, at(ms));
                    lanes.check(&s, tag, false, a, b);
                    s.size_frame.observe(at(ms));
                    t.motion_endpoints().observe(at(ms));
                    s
                };
                show(&mut t, 0, 40, if held { 40 } else { 560 });
                let (old, ms) = if held {
                    show(&mut t, 500, 300, 105);
                    assert!(t.motion_active()); // retire A's own clock before the move
                    (show(&mut t, 1000, 300, 170), 1100)
                } else {
                    (show(&mut t, 500, 170, 430), 600)
                };
                p.apply(&lanes.shift(true), 1.)
                    .unwrap()
                    .install_at(&mut t, at(ms));
                if !matches!(attempt, Move::Refused) {
                    let moved = lanes.draw(&mut t, at(ms));
                    if held {
                        lanes.check(&moved, tag, true, 200, 183);
                    } else {
                        lanes.check(&moved, tag, true, 136, 600);
                    }
                    let receipt = t.motion_endpoints();
                    if matches!(attempt, Move::Installed) {
                        moved.size_frame.observe(at(ms));
                        receipt.observe(at(ms));
                    } else {
                        // Another opportunity away from home cannot replace the original pair.
                        drop(lanes.draw(&mut t, at(ms + 50)));
                        drop(t.motion_endpoints());
                    }
                } else {
                    t.sample_motion(at(ms));
                    let (w, h) = lanes.xy(600., 24.);
                    assert!(t.layout(w, h, f32::MAX).is_err());
                }
                let restore = if held { 1200 } else { 750 };
                p.apply(&lanes.shift(false), 1.)
                    .unwrap()
                    .install_at(&mut t, at(restore));
                if held {
                    if matches!(attempt, Move::Installed) {
                        // Only a displayed split sends B towards 600 for 100ms.
                        for (ms, a, b) in
                            [(1200, 200., 229. + 1. / 3.), (1500, 237.5, 255. + 5. / 6.)]
                        {
                            let s = lanes.draw(&mut t, at(ms));
                            lanes.check_return(&t, &s, tag, a, b);
                            s.size_frame.observe(at(ms));
                            t.motion_endpoints().observe(at(ms));
                            assert!(t.motion_active());
                        }
                    } else {
                        show(&mut t, 1200, 300, 196);
                        show(&mut t, 1500, 300, 235);
                    }
                    show(&mut t, 2000, 300, 300);
                    lanes.check(&old, tag, false, 300, 170);
                } else {
                    show(&mut t, 750, 235, 365);
                    show(&mut t, 1000, 300, 300);
                    lanes.check(&old, tag, false, 170, 430);
                }
                assert!(!t.motion_active());
            }
        }
    }
}

#[test]
fn a_return_refits_both_intervals_but_cannot_restore_a_replaced_run() {
    enum Edit {
        Resize,
        Restart,
        Remount,
    }
    for axis in [1, 2] {
        let lanes = Lanes(axis);
        let kind = lanes.kind();
        let a = |from| two_keys(axis, px(axis, from), vec![axis, 0], 500., [255, 0, 0]);
        for edit in [Edit::Resize, Edit::Restart, Edit::Remount] {
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(0);
            let wire = lanes.doc(a(40.), owner(axis, false, 2000., "linear", &[0]));
            p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
            let installed = |t: &mut Tree, ms| {
                let s = lanes.draw(t, at(ms));
                s.size_frame.observe(at(ms));
                t.motion_endpoints().observe(at(ms));
                s
            };
            installed(&mut t, 0);
            let pin = installed(&mut t, 1000);
            let old = t.elements.ids[&2];
            let tag = Attachment(old, t.elements.slots[old].attachment);
            assert!(t.motion_active());
            p.apply(&lanes.shift(true), 1.)
                .unwrap()
                .install_at(&mut t, at(1100));
            drop(lanes.draw(&mut t, at(1100)));
            let stale = t.motion_endpoints();
            if matches!(edit, Edit::Remount) {
                p.apply(&patch(2, 0, &[]), 1.)
                    .unwrap()
                    .install_at(&mut t, at(1150));
                drop(lanes.draw(&mut t, at(1150)));
            }
            let home = match edit {
                Edit::Resize => patch(
                    20,
                    20,
                    &[
                        edges(20, 4 - kind, &[1, 10]),
                        node(1, kind, parent(axis, 500.), &[2, 3]),
                        edges(10, kind, &[11]),
                    ],
                ),
                Edit::Restart | Edit::Remount => patch(
                    20,
                    20,
                    &[
                        edges(20, 4 - kind, &[1, 10]),
                        edges(1, kind, &[2, 3]),
                        node(2, 4, a(80.), &[]),
                        edges(10, kind, &[11]),
                    ],
                ),
            };
            p.apply(&home, 1.).unwrap().install_at(&mut t, at(1200));
            let fresh = t.elements.ids[&2];
            assert_eq!(fresh != old, matches!(edit, Edit::Remount));
            let returned = installed(&mut t, 1200);
            if matches!(edit, Edit::Resize) {
                lanes.check(&returned, tag, false, 300, 196);
                lanes.check(&installed(&mut t, 1600), tag, false, 275, 223);
                lanes.check(&installed(&mut t, 2000), tag, false, 250, 250);
            } else {
                let current = Attachment(fresh, t.elements.slots[fresh].attachment);
                lanes.check_return(&t, &returned, current, 80., 229. + 1. / 3.);
                lanes.check(&installed(&mut t, 2000), current, false, 300, 300);
            }
            assert!(!t.motion_active());
            drop(stale);
            lanes.check(&pin, tag, false, 300, 170);
        }
    }
}

#[test]
fn a_late_move_receipt_cannot_commit_a_second_separation_of_the_same_runs() {
    let lanes = Lanes(1);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let wire = lanes.doc(
        two_keys(1, px(1, 40.), vec![1, 0], 500., [255, 0, 0]),
        owner(1, false, 2000., "linear", &[0]),
    );
    p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
    let k = t.elements.ids[&2];
    let tag = Attachment(k, t.elements.slots[k].attachment);
    let draw = |t: &mut Tree, ms| {
        let s = lanes.draw(t, at(ms));
        (s, t.motion_endpoints())
    };
    draw(&mut t, 0).1.observe(start);
    let (early, receipt) = draw(&mut t, 200);
    lanes.check(&early, tag, false, 144, 66);
    receipt.observe(at(200));
    let mut shift = |t: &mut Tree, away, ms| {
        p.apply(&lanes.shift(away), 1.)
            .unwrap()
            .install_at(t, at(ms));
        draw(t, ms)
    };
    let (_, first) = shift(&mut t, true, 300);
    let (returned, home) = shift(&mut t, false, 400);
    lanes.check(&returned, tag, false, 248, 92);
    // The first move is still in flight when the next two scenes are ready.
    let (_, second) = shift(&mut t, true, 450);
    first.observe(at(460));
    home.observe(at(470));
    drop(second);
    let (s, receipt) = shift(&mut t, false, 600);
    lanes.check(&s, tag, false, 300, 118);
    receipt.observe(at(600));
    assert!(t.motion_active());
    let (end, receipt) = draw(&mut t, 2000);
    lanes.check(&end, tag, false, 300, 300);
    receipt.observe(at(2000));
    assert!(!t.motion_active());
}

#[test]
fn a_displayed_move_keeps_the_original_deadline_and_repeat_phase_in_the_new_lane() {
    for axis in [1, 2] {
        let lanes = Lanes(axis);
        let twice = [2, 0, 0, 0, 2];
        for (repeat, shift) in [
            (&[0][..], 600),
            (&twice, 1000),
            (&twice, 1100),
            (&[1], 1000),
            (&[1], 1100),
        ] {
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(0);
            let a = block(&[
                vec![axis, 0],
                px(3 - axis, 12.),
                color([255, 0, 0]),
                vec![40, 1],
                keyframes(
                    &[block(&[px(axis, 40.)]), block(&[vec![axis, 0]])],
                    1000.,
                    "linear",
                    repeat,
                ),
            ]);
            p.apply(&lanes.doc(a, lanes.peer([0, 0, 255])), 1.)
                .unwrap()
                .install_at(&mut t, start);
            let key = t.elements.ids[&2];
            let tag = Attachment(key, t.elements.slots[key].attachment);
            let frame = |t: &mut Tree, ms, a, install| {
                let s = lanes.draw(t, at(ms));
                let moved = ms >= shift;
                lanes.check(&s, tag, moved, a, if moved { 600 } else { 600 - a });
                let receipt = t.motion_endpoints();
                if install {
                    s.size_frame.observe(at(ms));
                    receipt.observe(at(ms));
                }
                s
            };
            frame(&mut t, 0, 40, true);
            let once = repeat == [0];
            let looping = repeat == [1];
            let (before, len) = if once { (500, 170) } else { (750, 235) };
            let old = frame(&mut t, before, len, true);
            p.apply(&lanes.shift(true), 1.)
                .unwrap()
                .install_at(&mut t, at(shift));
            // New goal 200, at the original 60%, 0% or 10% phase.
            frame(
                &mut t,
                shift,
                match shift {
                    600 => 136,
                    1000 => 40,
                    _ => 56,
                },
                true,
            );
            let end = if once { 1000 } else { 2000 };
            frame(
                &mut t,
                if once { 750 } else { 1500 },
                if once { 160 } else { 120 },
                true,
            );
            let last = if looping { 40 } else { 200 };
            frame(&mut t, end, last, false);
            assert!(t.motion_active());
            frame(&mut t, end, last, true);
            assert_eq!(t.motion_active(), looping);
            frame(&mut t, end + 250, if looping { 80 } else { 200 }, true);
            assert_eq!(t.motion_active(), looping);
            lanes.check(&old, tag, false, len, 600 - len);
        }
    }
}

#[test]
fn a_width_change_on_the_move_uses_the_previous_lanes_installed_share() {
    let lanes = Lanes(1);
    let changed = |width| {
        block(&[
            width,
            px(2, 12.),
            color([255, 0, 0]),
            vec![40, 1],
            sidebar::policy("width", 1000., "linear"),
        ])
    };
    for (regular, delay) in [(true, 0), (false, 0), (false, 200)] {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let a = if regular {
            two_keys(1, px(1, 40.), vec![1, 0], 1000., [255, 0, 0])
        } else {
            changed(px(1, 40.))
        };
        p.apply(&lanes.doc(a, lanes.peer([0, 0, 255])), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let k = t.elements.ids[&2];
        let tag = Attachment(k, t.elements.slots[k].attachment);
        let show = |t: &mut Tree, ms, moved, a, deliver| {
            let s = lanes.draw(t, at(ms));
            lanes.check(&s, tag, moved, a, if moved { 600 } else { 600 - a });
            if deliver {
                s.size_frame.observe(at(ms));
                t.motion_endpoints().observe(at(ms));
            } else {
                drop(t.motion_endpoints());
            }
            s
        };
        show(&mut t, 0, false, 40, true);
        if !regular {
            p.apply(&set(2, 4, changed(vec![1, 0])), 1.)
                .unwrap()
                .install_at(&mut t, start);
            show(&mut t, 0, false, 40, true);
        }
        let old = show(&mut t, 500, false, 170, true);
        show(&mut t, 600, false, 196, false);
        let edit = patch(
            20,
            20,
            &[
                edges(20, 3, &[1, 10]),
                edges(1, 1, &[3]),
                edges(10, 1, &[2, 11]),
                node(2, 4, changed(px(1, 100.)), &[]),
            ],
        );
        if regular {
            assert_eq!(
                p.apply(&edit, 1.).err().as_deref(),
                Some("attach pixel-width change at the unchanged plain width before retargeting")
            );
            show(&mut t, 600, false, 196, true);
            show(&mut t, 1000, false, 300, true);
            assert!(!t.motion_active());
            continue;
        }
        p.apply(&edit, 1.).unwrap().install_at(&mut t, at(600));
        if delay != 0 {
            show(&mut t, 600, true, 170, false);
        }
        show(&mut t, 600 + delay, true, 170, true);
        show(&mut t, 1100 + delay, true, 135, true);
        assert!(t.motion_active());
        show(&mut t, 1600 + delay, true, 100, true);
        assert!(!t.motion_active());
        lanes.check(&old, tag, false, 170, 430);
    }
}

#[test]
fn a_repriced_hold_keeps_its_deadline_in_the_new_lane() {
    moved_hold(None);
}

#[test]
fn a_late_peer_can_join_and_withdraw_before_or_at_the_migrated_release() {
    for arrival in [1400, 2000] {
        for cancel in [false, true] {
            moved_hold(Some((arrival, cancel)));
        }
    }
}

fn moved_hold(join: Option<(u64, bool)>) {
    for axis in [1, 2] {
        let lanes = Lanes(axis);
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let a = two_keys(axis, px(axis, 40.), vec![axis, 0], 500., [255, 0, 0]);
        let b = owner(axis, false, 2000., "linear", &[0]);
        p.apply(&lanes.doc(a, b), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let k = t.elements.ids[&2];
        let tag = Attachment(k, t.elements.slots[k].attachment);
        let deadline = join.map_or(2000, |(arrival, cancel)| {
            2000.max(arrival + if cancel { 400 } else { 2000 })
        });
        let show = |t: &mut Tree, ms, a, b, deliver| {
            let s = lanes.draw(t, at(ms));
            let lower_end = match join {
                Some((arrival, cancel)) if ms >= arrival && !(cancel && ms >= arrival + 400) => {
                    a + 40 + (ms - arrival).min(2000) as usize * 160 / 2000
                }
                _ => 400,
            };
            lanes.check_lanes(&s, tag, ms >= 1200, [a, b, lower_end]);
            let end = t.motion_endpoints();
            if deliver {
                s.size_frame.observe(at(ms));
                end.observe(at(ms));
            }
            assert_eq!(t.motion_active(), ms < deadline || !deliver);
            s
        };
        show(&mut t, 0, 40, 40, true);
        show(&mut t, 500, 300, 105, true);
        show(&mut t, 1000, 300, 170, true);
        p.apply(&set(1, lanes.kind(), parent(axis, 520.)), 1.)
            .unwrap()
            .install_at(&mut t, at(1000));
        let pin = show(&mut t, 1000, 300, 170, true);
        show(&mut t, 1100, 296, 179, true);
        p.apply(&lanes.shift(true), 1.)
            .unwrap()
            .install_at(&mut t, at(1200));
        let mut last = show(&mut t, 1200, 292, 188, true);
        for (ms, a, b) in [
            (1400, 269, 271),
            (1600, 246, 354),
            (1800, 223, 437),
            (2000, 200, 520),
            (2200, 200, 520),
            (2400, 200, 520),
        ] {
            if let Some((arrival, cancel)) = join {
                if ms == arrival {
                    let green = two_keys(axis, px(axis, 40.), vec![axis, 0], 2000., [0, 255, 0]);
                    p.apply(&set(11, 4, green), 1.)
                        .unwrap()
                        .install_at(&mut t, at(ms));
                    t.sample_motion(at(ms));
                    let (w, h) = lanes.xy(600., 24.);
                    assert!(t.layout(w, h, f32::MAX).is_err());
                    let (prev_a, prev_b) = if ms == 1400 { (292, 188) } else { (223, 437) };
                    lanes.check(&last, tag, true, prev_a, prev_b);
                    show(&mut t, ms, a, b, false);
                } else if cancel && ms == arrival + 400 {
                    p.apply(&set(11, 4, lanes.peer([0, 255, 0])), 1.)
                        .unwrap()
                        .install_at(&mut t, at(ms));
                }
            }
            if ms == 2000 && join.is_none() {
                show(&mut t, ms, a, b, false);
            }
            last = show(&mut t, ms, a, b, true);
        }
        if deadline > 2400 {
            show(&mut t, deadline, 200, 520, false);
            show(&mut t, deadline, 200, 520, true);
        }
        show(&mut t, deadline + 600, 200, 520, true);
        lanes.check(&pin, tag, false, 300, 170);
    }
}

#[test]
fn a_structural_edit_cannot_qualify_a_symbolic_source_by_equal_pixel_width() {
    enum Source {
        Moving,
        Capped,
        Plain,
    }
    let lanes = Lanes(1);
    let cell = |width, armed: bool| {
        block(
            &[width, px(2, 12.), color([255, 0, 0]), vec![40, 1]]
                .into_iter()
                .chain(armed.then(|| sidebar::policy("width", 1000., "linear")))
                .collect::<Vec<_>>(),
        )
    };
    let plain = |w| cell(px(1, w), true);
    for reverse in [false, true] {
        for source in [Source::Moving, Source::Capped, Source::Plain] {
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            let blue = || lanes.peer([0, 0, 255]);
            let (a, b) = match source {
                Source::Moving => (
                    two_keys(1, px(1, 40.), vec![1, 0], 1000., [255, 0, 0]),
                    owner(1, false, 2000., "linear", &[0]),
                ),
                Source::Capped => (cell(bounded::bound(1, 4, 170., None, false), false), blue()),
                Source::Plain => (cell(px(1, 170.), false), blue()),
            };
            let original = lanes.doc(a, b);
            p.apply(&original, 1.).unwrap().install_at(&mut t, start);
            let k = t.elements.ids[&2];
            let tag = Attachment(k, t.elements.slots[k].attachment);
            let show = |t: &mut Tree, ms, moved, a, b| {
                let s = lanes.draw(t, at(ms));
                lanes.check(&s, tag, moved, a, b);
                s.size_frame.observe(at(ms));
                t.motion_endpoints().observe(at(ms));
                s
            };
            let moving = matches!(source, Source::Moving);
            let (a, b) = if moving { (40, 40) } else { (170, 430) };
            show(&mut t, 0, false, a, b);
            let width = if moving { 105 } else { 430 };
            let pin = show(&mut t, 500, false, 170, width);
            let mut fields = [attr_record(2, 4, plain(170.)), attr_record(3, 4, blue())];
            if reverse {
                fields.reverse();
            }
            let [first, last] = fields;
            let edit = patch(
                20,
                20,
                &[
                    edges(20, 3, &[1, 10]),
                    edges(1, 1, &[3]),
                    edges(10, 1, &[2, 11]),
                    first,
                    last,
                ],
            );
            if matches!(source, Source::Plain) {
                p.apply(&edit, 1.).unwrap().install_at(&mut t, at(500));
                show(&mut t, 500, true, 170, 600);
                p.apply(&set(2, 4, plain(100.)), 1.)
                    .unwrap()
                    .install_at(&mut t, at(500));
                show(&mut t, 500, true, 170, 600);
                show(&mut t, 1000, true, 135, 600);
                show(&mut t, 1500, true, 100, 600);
            } else {
                assert_eq!(
                    p.apply(&edit, 1.).err().as_deref(),
                    Some(
                        "attach pixel-width change at the unchanged plain width before retargeting"
                    )
                );
                assert!(t.encode() == original);
                show(&mut t, 500, false, 170, width);
                if moving {
                    show(&mut t, 1000, false, 300, 170);
                    assert!(t.motion_active());
                    show(&mut t, 2000, false, 300, 300);
                }
            }
            assert!(!t.motion_active());
            lanes.check(&pin, tag, false, 170, width);
        }
    }
}
