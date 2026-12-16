use super::*;

#[test]
fn sparse_listener_changes_fund_each_continuation_and_keep_old_readers() {
    let source = |active| block(&[text(&"W ".repeat(80))[2..].to_vec(), vec![40, active]]);
    let full = upload(&[
        node(1, 3, block(&[px(1, 48.), px(2, 120.), vec![7, 1]]), &[2]),
        node(2, 7, host(24., 0), &[3]),
        node(3, 4, block(&[]), &[4]),
        node(4, 5, source(0), &[]),
    ]);
    let mut t = Tree::for_session(0);
    let mut writer = Publisher::new(0);
    let mut install = |wire: Bytes, hits, decorations| {
        writer.apply(&wire, 1.).unwrap().install(&mut t);
        t.refresh(48., 120., 1.).unwrap();
        assert_eq!(
            t.layers.paragraphs.demand,
            paragraph::Demand {
                words: 80,
                hits,
                decorations
            }
        );
        t.seal().unwrap()
    };
    let frames = [
        (install(full, 0, 0), 2),
        (install(set(3, 4, wrapper(90)), 80, 160), 3),
        (install(set(4, 5, source(1)), 160, 160), 4),
        (install(set(3, 4, block(&[])), 80, 0), 4),
        (install(set(4, 5, source(0)), 0, 0), 2),
    ];
    for (scene, id) in &frames {
        assert_eq!(scene.hits.target_at(scene.viewport, 8., 8.).unwrap().1, *id);
    }
    assert_eq!(
        frames[0].0.rasterize().unwrap(),
        frames[4].0.rasterize().unwrap()
    );
}

#[test]
fn a_sparse_parent_rule_change_funds_all_bare_fragments() {
    let full = upload(&[
        node(1, 7, block(&[px(1, 30.)]), &[2]),
        node(2, 5, text(&"W ".repeat(200)), &[]),
    ]);
    let mut writer = Publisher::new(0);
    let mut t = Tree::for_session(0);
    for (wire, commands) in [
        (full, 200),
        (
            set(1, 7, block(&[px(1, 30.), vec![47, 1], vec![48, 1]])),
            600,
        ),
    ] {
        writer.apply(&wire, 1.).unwrap().install(&mut t);
        t.refresh(30., 6000., 1.).unwrap();
        assert_eq!(t.layers.paragraphs.demand.hits, 0);
        assert_eq!(t.seal().unwrap().packed_counts()[0], commands);
    }
}

// Use a saved full upload without adding application assets to the repo.
#[test]
#[ignore = "set ROWS_WIRE to a full Showcase EMRG upload"]
fn workspace_4k_readers() {
    let wire = std::fs::read(std::env::var_os("ROWS_WIRE").unwrap()).unwrap();
    let mount = |headroom| {
        let storage = storage::Storage::default();
        let mut writer = Publisher::with_storage(headroom, storage.clone());
        let mut t = Tree::for_session(0);
        writer
            .apply_at(&wire, 1., Some(2160.))
            .unwrap()
            .install(&mut t);
        t.refresh(3840., 2160., 1.).unwrap();
        let scene = t.seal().unwrap();
        eprintln!(
            "{headroom}%: credits={:?}, packed={:?}, prose={:?}",
            storage.workspace.bytes(),
            scene.packed_counts(),
            t.layers.paragraphs.demand
        );
        scene
    };
    let a = mount(0);
    let b = mount(80);
    assert!(a.rasterize().unwrap() == b.rasterize().unwrap());
    let mut matched = 0;
    for y in (0..2160).step_by(8) {
        for x in (0..3840).step_by(8) {
            let hit = |s: &paint::Scene| {
                s.hits
                    .match_at(s.viewport, x as f32, y as f32, u32::MAX)
                    .map(|h| (h.id, h.local))
            };
            let expected = hit(&a);
            matched += usize::from(expected.is_some());
            assert_eq!(expected, hit(&b), "at ({x}, {y})");
        }
    }
    eprintln!("{matched} hits on the 8-pixel grid");
}

// Include the live stream, staging, publication and release. No layout,
// rasterization or BEAM work can hide regressions in the reservation path.
#[test]
#[ignore = "exclusive release measurement; no wall-clock CI assertion"]
fn workspace_writer_cost() {
    use std::{hint::black_box, time::Instant};
    for count in [16u64, 1024] {
        let ids: Vec<_> = (0..count).map(|i| 2 + i * 2).collect();
        let spans = ids.iter().flat_map(|&id| {
            [
                node(id, 4, block(&[]), &[id + 1]),
                node(id + 1, 5, text("one two three "), &[]),
            ]
        });
        let full = upload(
            &std::iter::once(node(1, 7, host(320., 0), &ids))
                .chain(spans)
                .collect::<Vec<_>>(),
        );
        let mut writer = Publisher::new(80);
        for (case, n) in [
            ("cold", if count == 16 { 300 } else { 30 }),
            ("label", 10000),
            ("wrapper", 10000),
            ("batch", if count == 16 { 1000 } else { 100 }),
        ] {
            let wires = [false, true].map(|b| {
                let content = if b {
                    "one two three "
                } else {
                    "one six three "
                };
                match case {
                    "cold" => full.clone(),
                    "label" => set(3, 5, text(content)),
                    "wrapper" => set(2, 4, block(&[color([20, 10, b as u8])])),
                    _ => patch(
                        1,
                        1,
                        &std::iter::once(edges(1, 7, &ids))
                            .chain(ids.iter().flat_map(|&id| {
                                [
                                    edges(id, 4, &[id + 1]),
                                    attr_record(id + 1, 5, text(content)),
                                ]
                            }))
                            .collect::<Vec<_>>(),
                    ),
                }
            });
            // Keep the last cold publication for the three patch workloads.
            let mut run = |i: usize| {
                if case == "cold" {
                    writer = Publisher::new(80);
                }
                black_box(writer.apply(&wires[i % 2], 1.).unwrap());
            };
            for i in 0..6 {
                run(i);
            }
            let start = Instant::now();
            for i in 0..n {
                run(i);
            }
            eprintln!(
                "writer {count} {case} {:.3} us",
                start.elapsed().as_secs_f64() * 1e6 / n as f64
            );
        }
    }
}
