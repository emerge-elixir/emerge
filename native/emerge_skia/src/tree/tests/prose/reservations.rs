use super::*;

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
