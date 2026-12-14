//! A departing subtree keeps installed pixel allocations, not live fill clocks.
use super::*;

struct Lane {
    axis: u8,
    kind: u8,
    scale: f32,
}

impl Lane {
    fn xy(&self, x: f32, y: f32) -> (f32, f32) {
        if self.axis == 1 { (x, y) } else { (y, x) }
    }
    fn draw(&self, t: &mut Tree, now: Instant) -> paint::Scene {
        t.sample_motion(now);
        let (w, h) = self.xy(600. * self.scale, 12. * self.scale);
        t.refresh(w, h, self.scale).unwrap();
        t.seal().unwrap()
    }
    fn plain(&self, wire: Bytes) -> paint::Scene {
        let mut t = Tree::default();
        t.upload_scaled(&wire, self.scale).unwrap();
        self.draw(&mut t, Instant::now())
    }
    fn compare(&self, ghost: &paint::Scene, control: &paint::Scene) {
        assert!(ghost.rasterize().unwrap() == control.rasterize().unwrap());
        for i in 0..(600. * self.scale) as u32 {
            let (x, y) = self.xy(i as f32 + 0.5, 2.);
            let hit = |s: &paint::Scene| {
                s.hits
                    .target_at(s.viewport, x, y)
                    .map(|(_, id, u, v)| (id, u, v))
            };
            // Only the live follower (3) may still answer.
            assert_eq!(hit(ghost), hit(control).filter(|p| p.0 == 3));
        }
    }
    fn weighted(&self) -> Bytes {
        let key = |v: f64| block(&[[vec![self.axis, 3], v.to_be_bytes().to_vec()].concat()]);
        keyframes(&[key(1.), key(3.)], 1000., "linear", &[0])
    }
    fn clean(&self, p: &mut Publisher, t: &mut Tree, now: Instant) {
        assert!(p.has_finished_exit());
        let mut d = p.cleanup(self.scale, None).unwrap();
        while !d.apply_slice() {}
        d.check_extent().unwrap();
        let release = d.publish();
        p.release(d, true);
        release.install_at(t, now);
        p.collected();
        let s = self.draw(t, now);
        assert!(!p.has_finished_exit());
        assert!(!t.motion_active());
        assert!(!t.elements.attrs.motion.has_tracks());
        let f = t.layers.frames[t.elements.ids[&3]];
        assert_eq!(self.xy(f.width, f.height).0, 600. * self.scale);
        assert_eq!(s.hits.target_at(s.viewport, 2., 2.).unwrap().1, 3);
    }
}

#[test]
fn a_fade_keeps_the_installed_descendant_split_but_neither_childs_hit() {
    for (axis, kind) in [(1, 1), (2, 3)] {
        for scale in [0.5, 1., 2.] {
            let lane = Lane { axis, kind, scale };
            let cross = px(3 - axis, 12.);
            let fill = vec![axis, 0];
            let doc = |live: bool, alpha| {
                let a = if live {
                    block(&[
                        fill.clone(),
                        cross.clone(),
                        color([255, 0, 0]),
                        vec![40, 1],
                        lane.weighted(),
                    ])
                } else {
                    block(&[
                        px(axis, 125.),
                        cross.clone(),
                        color([255, 0, 0]),
                        vec![40, 1],
                    ])
                };
                let policy = if live {
                    exit(scalar_spec(35, &[1., 0.], 1000., "linear", &[0]))
                } else {
                    number(35, alpha)
                };
                let peer = |rgb| block(&[fill.clone(), cross.clone(), color(rgb), vec![40, 1]]);
                upload(&[
                    node(
                        1,
                        lane.kind,
                        block(&[px(axis, 600.), cross.clone()]),
                        &[2, 3],
                    ),
                    node(
                        2,
                        lane.kind,
                        block(&[px(axis, 200.), cross.clone(), policy]),
                        &[4, 5],
                    ),
                    node(3, 4, peer([0, 255, 0]), &[]),
                    node(4, 4, a, &[]),
                    node(5, 4, peer([0, 0, 255]), &[]),
                ])
            };
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(0);
            p.apply(&doc(true, 1.), scale)
                .unwrap()
                .install_at(&mut t, start);
            lane.draw(&mut t, start);
            t.motion_endpoints().observe(start);
            let shown = lane.draw(&mut t, at(500));
            t.motion_endpoints().observe(at(500));
            let old = shown.rasterize().unwrap();
            for (u, id) in [(123., 4), (127., 5)] {
                let (x, y) = lane.xy(u * scale, 2.);
                assert_eq!(shown.hits.target_at(shown.viewport, x, y).unwrap().1, id);
            }
            assert!(lane.draw(&mut t, at(750)).rasterize().unwrap() != old);
            p.apply_with_frame(&patch(2, 0, &[]), scale, None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, at(750));
            for (ms, alpha) in [(750, 1.), (1000, 0.75), (1250, 0.5), (1750, 0.)] {
                let ghost = lane.draw(&mut t, at(ms));
                lane.compare(&ghost, &lane.plain(doc(false, alpha)));
                assert!(!p.has_finished_exit());
                t.motion_endpoints().observe(at(ms));
            }
            lane.clean(&mut p, &mut t, at(1750));
            assert!(shown.rasterize().unwrap() == old);
        }
    }
}
