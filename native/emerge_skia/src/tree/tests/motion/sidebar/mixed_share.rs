use super::*;
use crate::tree::tests::weighted::weight;

#[derive(Clone, Copy)]
struct Lane(u8);
impl Lane {
    fn card(self, main: Bytes, cross: f64, change: bool) -> Bytes {
        self.timed(main, cross, change.then_some(1000.), change.then_some(500.))
    }
    fn timed(self, main: Bytes, cross: f64, m: Option<f64>, c: Option<f64>) -> Bytes {
        let fields = [main, px(3 - self.0, cross), color([255, 0, 0]), vec![40, 1]];
        let names = if self.0 == 1 {
            ["width", "height"]
        } else {
            ["height", "width"]
        };
        let clocks = names
            .into_iter()
            .zip([m, c])
            .filter_map(|(name, ms)| Some((name, ms?, "linear")))
            .collect::<Vec<_>>();
        block(
            &fields
                .into_iter()
                .chain((!clocks.is_empty()).then(|| policies(&clocks)))
                .collect::<Vec<_>>(),
        )
    }
    fn doc(self, card: Bytes) -> Bytes {
        upload(&[
            node(
                1,
                if self.0 == 1 { 1 } else { 3 },
                block(&[vec![1, 0], vec![2, 0]]),
                &[2, 3],
            ),
            node(2, 4, card, &[]),
            node(
                3,
                4,
                block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ])
    }
    fn edit(self, main: Bytes, cross: f64) -> Bytes {
        set(2, 4, self.card(main, cross, true))
    }
    fn draw(self, t: &mut Tree, at: Instant, room: f32, main: f64, cross: f64) -> paint::Scene {
        t.sample_motion(at);
        t.refresh(room, room, 1.).unwrap();
        let live = t.seal().unwrap();
        let mut ordinary = Tree::default();
        ordinary
            .upload(&self.doc(self.card(px(self.0, main), cross, false)))
            .unwrap();
        ordinary.refresh(room, room, 1.).unwrap();
        let expected = ordinary.seal().unwrap();
        let k = t.elements.ids[&2];
        assert_eq!(
            t.layers.frames[k],
            ordinary.layers.frames[ordinary.elements.ids[&2]]
        );
        assert!(live.rasterize().unwrap() == expected.rasterize().unwrap());
        for (u, v) in [
            (main - 0.25, cross - 0.25),
            (main + 0.25, 2.),
            (main - 0.25, cross + 0.25),
        ] {
            let (x, y) = if self.0 == 1 { (u, v) } else { (v, u) };
            let hit = |s: &paint::Scene| {
                s.hits
                    .target_at(s.viewport, x as f32, y as f32)
                    .map(|(_, id, a, b)| (id, a, b))
            };
            assert_eq!(hit(&live), hit(&expected));
        }
        live
    }
}

#[test]
fn a_fill_goal_and_a_pixel_cross_goal_keep_independent_installed_clocks() {
    for headroom in [0, 80] {
        for lane @ Lane(axis) in [Lane(1), Lane(2)] {
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let mut p = Publisher::new(headroom);
            let mut t = Tree::for_session(headroom);
            let wire = lane.doc(lane.card(px(axis, 20.), 8., true));
            p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
            let first = lane.draw(&mut t, start, 120., 20., 8.);
            first.size_frame.observe(start);
            drop(first);
            p.apply(&lane.edit(vec![axis, 0], 24.), 1.)
                .unwrap()
                .install_at(&mut t, start);
            let pinned = [
                (0, 20., 8.),
                (250, 30., 16.),
                (500, 40., 24.),
                (750, 50., 24.),
                (1000, 60., 24.),
            ]
            .map(|(ms, main, cross)| {
                let scene = lane.draw(&mut t, at(ms), 120., main, cross);
                scene.size_frame.observe(at(ms));
                let bytes = scene.rasterize().unwrap();
                (scene, bytes)
            });
            assert!(!t.motion_active());
            for (scene, bytes) in pinned {
                assert!(scene.rasterize().unwrap() == bytes);
            }
            p.apply(&lane.edit(weight(axis, 3.), 12.), 1.)
                .unwrap()
                .install_at(&mut t, at(1000));
            lane.draw(&mut t, at(1000), 120., 60., 24.)
                .size_frame
                .observe(at(1000));
            lane.draw(&mut t, at(1500), 120., 75., 12.)
                .size_frame
                .observe(at(1500));
            drop(lane.draw(&mut t, at(2000), 120., 90., 12.));
            p.apply(&lane.edit(px(axis, 35.), 20.), 1.)
                .unwrap()
                .install_at(&mut t, at(2100));
            lane.draw(&mut t, at(2200), 120., 75., 12.)
                .size_frame
                .observe(at(2200));
            lane.draw(&mut t, at(2700), 120., 55., 20.);
        }
    }
}

#[test]
fn mixed_change_reoffers_the_share_without_restarting_the_cross_axis() {
    for lane @ Lane(axis) in [Lane(1), Lane(2)] {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let wire = lane.doc(lane.card(vec![axis, 0], 8., true));
        let mut detached = Tree::default();
        detached.upload(&wire).unwrap();
        detached.refresh(120., 120., 1.).unwrap();
        let first = detached.seal().unwrap();
        assert_eq!(detached.encode(), wire);
        p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
        let live = lane.draw(&mut t, start, 120., 60., 8.);
        assert!(live.rasterize().unwrap() == first.rasterize().unwrap());
        live.size_frame.observe(start);
        assert!(!t.motion_active());
        p.apply(&lane.edit(weight(axis, 3.), 24.), 1.)
            .unwrap()
            .install_at(&mut t, start);
        lane.draw(&mut t, start, 120., 60., 8.)
            .size_frame
            .observe(start);
        lane.draw(&mut t, at(250), 120., 67.5, 16.)
            .size_frame
            .observe(at(250));
        // A timing-only edit must not adopt a new deadline on either axis.
        p.apply(
            &set(
                2,
                4,
                lane.timed(weight(axis, 3.), 24., Some(100.), Some(100.)),
            ),
            1.,
        )
        .unwrap()
        .install_at(&mut t, at(250));
        lane.draw(&mut t, at(250), 200., 82.5, 16.)
            .size_frame
            .observe(at(250));
        lane.draw(&mut t, at(500), 200., 105., 24.)
            .size_frame
            .observe(at(500));
        lane.draw(&mut t, at(1000), 200., 150., 24.)
            .size_frame
            .observe(at(1000));
        assert!(!t.motion_active());
        lane.draw(&mut t, at(1200), 120., 90., 24.);
        t.refresh(120., 120., 2.).unwrap();
        let rect = t.layers.frames[t.elements.ids[&2]];
        assert_eq!(
            (rect.width, rect.height),
            if axis == 1 { (90., 48.) } else { (48., 90.) }
        );
    }
}

#[test]
fn either_plain_axis_releases_immediately_without_resetting_the_other() {
    for lane @ Lane(axis) in [Lane(1), Lane(2)] {
        for keep_main in [false, true] {
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(&lane.doc(lane.card(px(axis, 20.), 8., true)), 1.)
                .unwrap()
                .install_at(&mut t, start);
            lane.draw(&mut t, start, 120., 20., 8.)
                .size_frame
                .observe(start);
            p.apply(&lane.edit(vec![axis, 0], 24.), 1.)
                .unwrap()
                .install_at(&mut t, start);
            lane.draw(&mut t, start, 120., 20., 8.)
                .size_frame
                .observe(start);
            lane.draw(&mut t, at(250), 120., 30., 16.)
                .size_frame
                .observe(at(250));
            assert!(p.apply(&lane.edit(vec![axis, 1], 36.), 1.).is_err());
            let single = lane.timed(
                vec![axis, 0],
                24.,
                keep_main.then_some(100.),
                (!keep_main).then_some(100.),
            );
            p.apply(&set(2, 4, single), 1.)
                .unwrap()
                .install_at(&mut t, at(250));
            let (main, cross) = if keep_main { (35., 24.) } else { (60., 20.) };
            lane.draw(&mut t, at(375), 120., main, cross)
                .size_frame
                .observe(at(375));
            if keep_main {
                assert!(p.apply(&lane.edit(vec![axis, 0], 6.), 1.).is_err());
                p.apply(&lane.edit(vec![axis, 0], 24.), 1.)
                    .unwrap()
                    .install_at(&mut t, at(375));
                lane.draw(&mut t, at(500), 120., 40., 24.)
                    .size_frame
                    .observe(at(500));
            }
            lane.draw(&mut t, at(1000), 120., 60., 24.)
                .size_frame
                .observe(at(1000));
            assert!(!t.motion_active());
        }
    }
}

#[test]
fn a_sparse_peer_edit_refits_both_boxes_in_one_ordinary_split() {
    for lane @ Lane(axis) in [Lane(1), Lane(2)] {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut p = Publisher::new(80);
        let mut t = Tree::for_session(80);
        let first = lane.card(vec![axis, 0], 8., true);
        let second = lane.timed(px(axis, 40.), 12., Some(500.), Some(1000.));
        let root = if axis == 1 { 1 } else { 3 };
        let host = |gap| block(&[px(1, 120.), px(2, 120.), number(4, gap)]);
        let wire = upload(&[
            node(1, root, host(0.), &[2, 3]),
            node(2, 4, first, &[]),
            node(3, 4, second, &[]),
        ]);
        let show = |t: &mut Tree, ms, boxes: [(f32, f32); 2]| {
            t.sample_motion(at(ms));
            t.refresh(120., 120., 1.).unwrap();
            let s = t.seal().unwrap();
            for (id, (main, cross)) in [2, 3].into_iter().zip(boxes) {
                let f = t.layers.frames[t.elements.ids[&id]];
                assert_eq!(
                    (f.width, f.height),
                    if axis == 1 {
                        (main, cross)
                    } else {
                        (cross, main)
                    },
                    "{ms} id {id}"
                );
            }
            s.size_frame.observe(at(ms));
        };
        p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
        show(&mut t, 0, [(80., 8.), (40., 12.)]);
        let update = lane.timed(weight(axis, 3.), 28., Some(500.), Some(1000.));
        p.apply(&set(3, 4, update), 1.)
            .unwrap()
            .install_at(&mut t, start);
        show(&mut t, 0, [(80., 8.), (40., 12.)]);
        show(&mut t, 500, [(55., 8.), (90., 20.)]);
        show(&mut t, 1000, [(30., 8.), (90., 28.)]);
        assert!(!t.motion_active());
        p.apply(&set(1, root, host(16.)), 1.)
            .unwrap()
            .install_at(&mut t, at(1000));
        show(&mut t, 1000, [(30., 8.), (90., 28.)]);
        show(&mut t, 1500, [(28., 8.), (78., 28.)]);
        show(&mut t, 2000, [(26., 8.), (78., 28.)]);
        assert!(!t.motion_active());
    }
}
