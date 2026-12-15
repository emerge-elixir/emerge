use super::super::nearby::{chip, mounted};
use super::*;

// No opaque sibling to hide overflow. Compare the whole intermediate frame
// against a crop of the *unconstrained* text, not just its leading stroke.
#[test]
fn changing_width_reveals_only_the_allocated_slice_of_descendant_ink_and_hits() {
    for port in [false, true] {
        for nested in [false, true] {
            let owner = |w, animate: bool| {
                block(
                    &[px(1, w), px(2, 30.)]
                        .into_iter()
                        .chain(animate.then(|| sidebar::policy("width", 100., "linear")))
                        .collect::<Vec<_>>(),
                )
            };
            let doc = |w, animate| {
                let mut rows = Vec::new();
                if port {
                    rows.push(node(
                        1,
                        3,
                        block(&[px(1, 200.), px(2, 30.), vec![7, 1]]),
                        &[2, 6],
                    ));
                }
                rows.push(node(
                    2,
                    4,
                    owner(w, animate),
                    if nested { &[3] } else { &[4] },
                ));
                if nested {
                    rows.push(node(3, 3, block(&[]), &[4]));
                }
                rows.push(node(
                    4,
                    5,
                    block(&[
                        text(if nested { "Workspace" } else { "Live Preview" })[2..].to_vec(),
                        vec![40, 1],
                    ]),
                    &[],
                ));
                if port {
                    rows.push(node(6, 4, block(&[px(2, 120.)]), &[]));
                }
                upload(&rows)
            };
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            let now = Instant::now();
            let at = |ms| now + Duration::from_millis(ms);
            let render = |t: &mut Tree, ms| {
                let at = at(ms);
                t.sample_motion(at);
                t.refresh(200., 30., 1.).unwrap();
                let s = t.seal().unwrap();
                s.size_frame.observe(at);
                s
            };
            // Static unadorned El intentionally permits ordinary overflow.
            p.apply(&doc(0., false), 1.)
                .unwrap()
                .install_at(&mut t, now);
            let plain = render(&mut t, 0);
            let full = plain.rasterize().unwrap();
            assert!(
                full.as_chunks::<4>()
                    .0
                    .iter()
                    .enumerate()
                    .any(|(i, p)| i % 200 > 40 && i % 200 < 100 && p[3] > 0)
            );
            p.apply(&set(2, 4, owner(0., true)), 1.)
                .unwrap()
                .install_at(&mut t, now);
            let closed = render(&mut t, 0);
            p.apply(&set(2, 4, owner(100., true)), 1.)
                .unwrap()
                .install_at(&mut t, now);
            drop(render(&mut t, 0));
            for (w, scene) in [
                (0, closed),
                (24, render(&mut t, 24)),
                (65, render(&mut t, 65)),
            ] {
                let pixels = scene.rasterize().unwrap();
                for i in 0..pixels.len() / 4 {
                    let x = i % 200;
                    if x >= 120 {
                        continue;
                    } // port chrome
                    assert_eq!(
                        &pixels[i * 4..i * 4 + 4],
                        if x < w {
                            &full[i * 4..i * 4 + 4]
                        } else {
                            &[0; 4]
                        },
                        "at ({x}, {}) width {w}, port={port}, nested={nested}",
                        i / 200
                    );
                }
                for x in [8, 36, 68] {
                    let target = scene
                        .hits
                        .target_at(scene.viewport, x as f32, 6.)
                        .map(|(_, id, _, _)| id);
                    assert_eq!(target == Some(4), x < w);
                }
            }
            // Withdraw at the same sampled width: cached child references must
            // lose the clip even when neither host nor Text moves.
            p.apply(&set(2, 4, owner(65., false)), 1.)
                .unwrap()
                .install_at(&mut t, at(65));
            assert_eq!(render(&mut t, 65).rasterize().unwrap(), full);
            assert_eq!(plain.rasterize().unwrap(), full);
        }
    }
}

#[test]
fn a_reveal_does_not_opt_its_nearby_panel_into_clipping() {
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = Instant::now();
    let host = |w, clip| {
        block(&[
            px(1, w),
            px(2, 30.),
            vec![77, u8::from(clip)],
            sidebar::policy("width", 100., "linear"),
        ])
    };
    let doc = upload(&[
        mounted(node(1, 4, host(40., false), &[]), &[(3, 2)]),
        node(2, 4, chip(12., 20., [255, 0, 0], true), &[]),
    ]);
    for (ms, change, edge, visible) in [
        (0, Some(doc), 40, true),
        (0, Some(set(1, 4, host(80., false))), 40, true),
        (50, None, 60, true),
        (50, Some(set(1, 4, host(80., true))), 60, false),
    ] {
        let at = start + Duration::from_millis(ms);
        if let Some(wire) = change {
            p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        }
        t.sample_motion(at);
        t.refresh(120., 30., 1.).unwrap();
        let s = t.seal().unwrap();
        s.size_frame.observe(at);
        let pixels = s.rasterize().unwrap();
        for x in edge - 2..edge + 15 {
            let shown = visible && (edge..edge + 12).contains(&x);
            let off = 4 * (5 * 120 + x);
            assert_eq!(
                &pixels[off..off + 4],
                if shown { &[255, 0, 0, 255] } else { &[0; 4] }
            );
            assert_eq!(
                s.hits.target_at(s.viewport, x as f32 + 0.5, 5.).is_some(),
                shown
            );
        }
    }
}
