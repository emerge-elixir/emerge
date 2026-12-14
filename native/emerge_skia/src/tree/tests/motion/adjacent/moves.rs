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
        let pixels = s.rasterize().unwrap();
        let stride = self.xy(600., 24.).0 as usize;
        for (lower, cross) in [(false, 4.), (true, 16.)] {
            let start = if moved == lower { a } else { 0 };
            let end = if lower { 400 } else { start + b };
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
    fn check_return(&self, t: &Tree, s: &paint::Scene, tag: Attachment) {
        let f = t.layers.frames[tag.0];
        let a = self.xy(f.width, f.height).0;
        let pixels = s.rasterize().unwrap();
        assert!((200. ..=300.).contains(&a));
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
    for axis in [1, 2] {
        let lanes = Lanes(axis);
        for held in [false, true] {
            for seal in [false, true] {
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
                    (show(&mut t, 1000, 300, 170), 1100)
                } else {
                    (show(&mut t, 500, 170, 430), 600)
                };
                p.apply(&lanes.shift(true), 1.)
                    .unwrap()
                    .install_at(&mut t, at(ms));
                if seal {
                    let lost = lanes.draw(&mut t, at(ms));
                    if held {
                        lanes.check(&lost, tag, true, 200, 183);
                    } else {
                        lanes.check(&lost, tag, true, 136, 600);
                    }
                    drop(t.motion_endpoints());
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
                    if seal {
                        // A measured move reprices both lanes. Check the original
                        // deadline and route agreement independently of whether
                        // an unshown allocation should anchor the return (§146).
                        for ms in [1200, 1500] {
                            let s = lanes.draw(&mut t, at(ms));
                            lanes.check_return(&t, &s, tag);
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
