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
            .chunks_exact(4)
            .position(|rgba| rgba == plain)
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
