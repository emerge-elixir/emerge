//! Feed the actual public upload and patches to a controlled display clock.
//! Keep the live actor tests for notification delivery; this checks the ink
//! and hit routes on the exact frames their wall-clock waits cannot specify.
use super::*;
use crate::tree::interaction::{Actions, styles};
use std::path::PathBuf;

#[derive(Clone, Copy)]
enum Pointer {
    Still,
    ElementEdit,
    Travel,
}

#[test]
fn public_hover_wires() {
    use Pointer::*;
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/animated_hover");
    let epoch = Instant::now();
    for (name, w, h, pointer, lookahead) in [
        ("full", 180, 82, Still, 0),
        ("placeholder", 180, 82, Still, 0),
        ("page", 180, 82, Still, 0),
        ("wrapped", 760, 260, Still, 0),
        ("nested", 320, 260, Still, 0),
        ("nested", 320, 260, Travel, 0),
        ("nested", 320, 260, ElementEdit, 0),
        ("nested", 320, 260, Still, 16),
    ] {
        let mut p = Publisher::new(0);
        let mut tree = Tree::for_session(0);
        let patch = |p: &mut Publisher, t: &mut Tree, i, at| {
            let wire = std::fs::read(dir.join(format!("{name}.{i}.emrg"))).unwrap();
            p.apply(&wire, 1.).unwrap().install_at(t, at);
        };
        let scene = |t: &mut Tree| {
            t.refresh(w as f32, h as f32, 1.).unwrap();
            t.seal().unwrap()
        };
        patch(&mut p, &mut tree, 0, epoch);
        if name != "full" {
            drop(scene(&mut tree));
            tree.motion_endpoints().observe(epoch);
            patch(&mut p, &mut tree, 1, epoch);
        }
        let first = scene(&mut tree);
        tree.motion_endpoints().observe(epoch);
        let plain = [70, 96, 148, 255];
        let highlighted = [96, 132, 188, 255];
        let origin = first
            .rasterize()
            .unwrap()
            .as_chunks::<4>()
            .0
            .iter()
            .position(|rgba| *rgba == plain)
            .unwrap();
        let (x, y) = (origin % w + 130, origin / w + 41);
        let hit = |s: &paint::Scene, x: usize| {
            s.hits
                .match_at(s.viewport, x as f32, y as f32, Actions::HOVER)
                .map(|l| l.key)
        };
        let target = hit(&first, origin % w + 48).unwrap();
        assert_ne!(hit(&first, x), Some(target));
        let styles = styles::Inbox::default();
        let mut entered = None;
        for ms in (0..=2800).step_by(50) {
            let now = epoch + Duration::from_millis(ms + lookahead);
            let dx = match pointer {
                Travel if ms <= 300 => 60 - 20 * (ms as usize / 100),
                ElementEdit if ms <= 250 => 50,
                _ => 0,
            };
            tree.sample_motion(now);
            let mut s = scene(&mut tree);
            let edit = match pointer {
                Travel if ms <= 300 && ms % 100 == 0 => Some(2 + ms / 100),
                ElementEdit if ms == 250 => {
                    assert_eq!(
                        s.hits
                            .match_at(s.viewport, (x - dx) as f32, y as f32, Actions::MOUSE_MOVE)
                            .unwrap()
                            .key,
                        target
                    );
                    Some(2)
                }
                _ => None,
            };
            if let Some(i) = edit {
                let prior = hit(&s, x - dx);
                patch(&mut p, &mut tree, i, now);
                s = scene(&mut tree);
                assert_eq!(hit(&s, x - dx), prior);
            }
            let over = hit(&s, x - dx) == Some(target);
            let mut sel = styles::Selection::default();
            if over {
                sel.over.push(target);
            }
            styles.post(&sel);
            styles.collect(&mut tree, false);
            let pixels = scene(&mut tree).rasterize().unwrap();
            let i = (w * y + x - dx) * 4;
            if over {
                assert_eq!(&pixels[i..i + 4], highlighted);
            } else {
                assert_ne!(&pixels[i..i + 4], highlighted);
            }
            if dx == 0 {
                let phase = ms % 1400;
                if phase < 500 {
                    assert!(!over, "early hit at {ms} in {name}");
                }
                if (700..=1350).contains(&phase)
                    || entered.is_some_and(|first| ms >= first && ms < 1400)
                {
                    assert!(over, "missing hit at {ms} in {name}");
                }
                if over && entered.is_none() {
                    entered = Some(ms);
                }
            }
            tree.motion_endpoints()
                .observe(epoch + Duration::from_millis(ms));
        }
        assert!(
            (500..=700).contains(&entered.unwrap()),
            "{name}: {entered:?}"
        );
    }
}

#[test]
fn centered_front_panel_moves_both_installed_edges_and_pointer_winners_on_retry() {
    use crate::tree::tests::nearby::mounted;
    let target = block(&[
        px(1, 128.),
        px(2, 82.),
        vec![5, 1],
        vec![6, 1],
        vec![40, 1],
        vec![45, 1],
        color([255, 0, 0]),
        state(46, &[color([0, 255, 0])]),
        keyframes(
            &[
                block(&[px(1, 96.), number(31, -16.)]),
                block(&[px(1, 156.), number(31, 26.)]),
            ],
            1000.,
            "linear",
            &[0],
        ),
    ]);
    for competing in [false, true] {
        let base = block(&[
            px(1, 128.),
            px(2, 82.),
            vec![40, 1],
            vec![45, 1],
            color([0, 0, 255]),
        ]);
        let host = mounted(
            node(
                210,
                4,
                block(&[px(1, 128.), px(2, 82.)]),
                if competing { &[211] } else { &[] },
            ),
            &[(6, 212)],
        );
        let wire = upload(
            &std::iter::once(host)
                .chain(competing.then(|| node(211, 4, base, &[])))
                .chain([node(212, 4, target.clone(), &[])])
                .collect::<Vec<_>>(),
        );
        let start = Instant::now();
        let mut r = Raster::with_tree(Tree::for_session(0));
        let mut p = Publisher::new(0);
        p.apply(&wire, 1.).unwrap().install_at(&mut r.tree, start);
        let check = |r: &Raster, left: usize, right: usize| {
            for x in 0..180 {
                let ink = if (left..right).contains(&x) {
                    [255, 0, 0, 255]
                } else if competing && x < 128 {
                    [0, 0, 255, 255]
                } else {
                    [0; 4]
                };
                assert_eq!(r.pixels().as_chunks::<4>().0[41 * 180 + x], ink, "x={x}");
                // Screen points include the exact outer edge; pixel centers do not.
                for u in [x as f32, x as f32 + 0.5] {
                    let hit = if (left as f32..=right as f32).contains(&u) {
                        Some((212, (u - left as f32).into(), 41.))
                    } else if competing && u <= 128. {
                        Some((211, u.into(), 41.))
                    } else {
                        None
                    };
                    assert_eq!(r.mouse_move_at(u, 41.), hit, "move x={u}");
                    assert_eq!(r.hit_at(u, 41.), hit, "click x={u}");
                }
            }
        };
        let mut previous = None;
        for (ms, x, width, left, right) in [
            (0, 16., 96., 0, 96),
            (500, 1., 126., 6, 132),
            (1000, -14., 156., 12, 168),
        ] {
            let at = start + Duration::from_millis(ms);
            r.tree.sample_motion(at);
            if let Some((a, b)) = previous {
                let result = r.prepare(180., 82., 1.).unwrap().submit(|_, reuse| {
                    assert!(!reuse);
                    Err("lost handoff".into())
                });
                assert_eq!(result.unwrap_err(), "lost handoff");
                drop(r.tree.motion_endpoints());
                check(&r, a, b);
                assert!(r.tree.motion_active());
            }
            r.draw(180., 82., 1.).unwrap();
            let frame = bounds(&r, 212);
            assert_eq!((frame.x, frame.width), (x, width));
            check(&r, left, right);
            r.tree.motion_endpoints().observe(at);
            assert_eq!(r.tree.motion_active(), ms < 1000);
            previous = Some((left, right));
        }
    }
}
