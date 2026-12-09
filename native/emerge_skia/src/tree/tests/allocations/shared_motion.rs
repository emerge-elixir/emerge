//! Retained equivalents of main's `shared_animation` paint, pixel and length-pool
//! fixtures. One case per process. Measures actor work, not presentation rate.
use super::*;
use crate::tree::tests::{
    attribute_table::{record, table},
    motion::{keyframes, scalar_spec},
};
use std::time::{Duration, Instant};

fn natural_row() -> Bytes {
    block(&[
        vec![1, 0],
        px(2, 4.),
        keyframes(
            &[block(&[px(1, 600.)]), block(&[vec![1, 1]])],
            1000.,
            "linear",
            &[0],
        ),
    ])
}
fn looping_leaf(from: f64, ms: f64) -> Bytes {
    motion_leaf(from, ms, true)
}
fn motion_leaf(from: f64, ms: f64, looping: bool) -> Bytes {
    block(&[
        px(1, 4.),
        px(2, 4.),
        color([30, 100, 200]),
        keyframes(
            &[block(&[px(1, from)]), block(&[vec![1, 0]])],
            ms,
            "linear",
            &[u8::from(looping)],
        ),
    ])
}
fn fixture(n: u64, owners: u64, kind: &str, plain: Option<f64>) -> Bytes {
    let attr = |l, h| block(&[l, h]);
    let moving = matches!(kind, "moving" | "mixed" | "independent");
    let independent = kind == "independent";
    let coupled = kind == "coupled";
    let upward = kind == "upward";
    let mixed = kind == "mixed" || independent;
    let period = if kind == "mixed" { 1. } else { 2. };
    let room = if moving {
        if mixed {
            600. + 424. * (plain.unwrap_or(0.) / period).fract()
        } else {
            600. + 200. * ((plain.unwrap_or(0.) / 2.) % 1.)
        }
    } else {
        1024.
    };
    let row = if upward {
        if let Some(u) = plain {
            attr(px(1, upward_widths(owners, u)[0]), px(2, 4.))
        } else {
            natural_row()
        }
    } else if moving {
        if plain.is_some() {
            attr(px(1, room), px(2, 4.))
        } else {
            block(&[
                vec![1, 0],
                px(2, 4.),
                keyframes(
                    &[
                        block(&[px(1, 600.)]),
                        block(&[if mixed { vec![1, 0] } else { px(1, 800.) }]),
                    ],
                    period * 1000.,
                    "linear",
                    &[1],
                ),
            ])
        }
    } else {
        attr(vec![1, 0], px(2, 4.))
    };
    let mut owner = vec![px(1, 4.), px(2, 4.), color([30, 100, 200])];
    if let Some(u) = plain {
        if kind == "paint" {
            owner.push(number(35, 1. - 0.6 * u));
        } else {
            let end = if kind == "pixel" {
                80.
            } else {
                f64::from(room as f32 / owners as f32)
            };
            owner[0] = px(
                1,
                if coupled {
                    copresented(owners, u)[0]
                } else if upward {
                    upward_widths(owners, u)[1]
                } else {
                    40. + (end - 40.) * u.min(1.)
                },
            );
        }
    } else {
        owner.push(if kind == "paint" {
            scalar_spec(35, &[1., 0.4], 1000., "linear", &[0])
        } else {
            keyframes(
                &[
                    block(&[px(1, 40.)]),
                    block(&[if kind == "pixel" {
                        px(1, 80.)
                    } else {
                        vec![1, 0]
                    }]),
                ],
                if upward { 2000. } else { 1000. },
                "linear",
                &[u8::from(upward)],
            )
        });
    }
    let passive = block(&[px(1, 4.), px(2, 4.), color([30, 100, 200])]);
    let defs = [
        (3, attr(vec![1, 0], vec![2, 0])),
        (1, row),
        (3, attr(vec![1, 0], vec![2, 1])),
        (4, block(&owner)),
        (4, passive),
    ]
    .into_iter()
    .chain((independent || coupled).then(|| {
        let ink = color([30, 100, 200]);
        let style = if coupled {
            if let Some(u) = plain {
                block(&[px(1, copresented(owners, u)[1]), px(2, 4.), ink])
            } else {
                block(&[
                    px(1, 4.),
                    px(2, 4.),
                    ink,
                    keyframes(
                        &[block(&[px(1, 200.)]), block(&[vec![1, 0]])],
                        2000.,
                        "linear",
                        &[1],
                    ),
                ])
            }
        } else if let Some(u) = plain {
            block(&[px(1, 300. + 724. * (u / 3.).fract()), px(2, 4.), ink])
        } else {
            block(&[
                px(1, 4.),
                px(2, 4.),
                ink,
                keyframes(
                    &[block(&[px(1, 300.)]), block(&[vec![1, 0]])],
                    3000.,
                    "linear",
                    &[1],
                ),
            ])
        };
        (4, style)
    }))
    .collect::<Vec<_>>();
    table(
        0,
        1,
        &defs,
        &(1..=n)
            .map(|i| match i {
                1 if independent => record(1, 0, 3, &[2, 3, n]),
                1 => record(1, 0, 3, &[2, 3]),
                2 => record(
                    2,
                    1,
                    1,
                    &(4..4 + owners)
                        .chain(coupled.then_some(n))
                        .collect::<Vec<_>>(),
                ),
                3 => record(
                    3,
                    2,
                    3,
                    &(4 + owners..=n - u64::from(independent || coupled)).collect::<Vec<_>>(),
                ),
                i if (independent || coupled) && i == n => record(i, 5, 4, &[]),
                i => record(i, if i < 4 + owners { 3 } else { 4 }, 4, &[]),
            })
            .collect::<Vec<_>>(),
    )
}

// Frame 60 and the finite deadline in main@1807828's actual 120Hz
// workload. Re-solving just the midpoint from the initial declarations is
// observably wrong. Other participant counts need their own oracle.
fn copresented(owners: u64, phase: f64) -> [f64; 2] {
    match (owners, phase) {
        (1, 0.5) => [356.7502, 350.49957],
        (1, 1.) => [615.7522, 408.24783],
        (32, 0.5) => [33.65625, 150.],
        (32, 1.) => [28.385416, 115.6667],
        _ => panic!("no reference capture for {owners} owners at {phase}"),
    }
}

fn upward_widths(owners: u64, phase: f64) -> [f64; 2] {
    let room = 600. + (40. * owners as f64 - 600.) * phase.min(1.);
    [
        room,
        40. + (room / owners as f64 - 40.) * (phase / 2.).fract(),
    ]
}

#[test]
fn shared_motion_workload() {
    heap_test(run)
}
fn run(c: Counter) {
    let nodes = std::env::var("MOTION_NODES").map_or(128, |v| v.parse().unwrap());
    let owners = std::env::var("MOTION_OWNERS").map_or(8, |v| v.parse().unwrap());
    let kind = std::env::var("MOTION_CASE").unwrap_or_else(|_| "length".into());
    assert!(nodes > owners + 4 && owners > 0 && nodes <= 65000);
    assert!(matches!(
        kind.as_str(),
        "paint" | "pixel" | "length" | "moving" | "mixed" | "independent" | "coupled" | "upward"
    ));
    let wire = fixture(nodes, owners, &kind, None);
    let store = storage::Storage::default();
    let mut p = Publisher::with_storage(80, store.clone());
    let mut t = Tree::for_session(0);
    let at = Instant::now();
    let begin = Instant::now();
    let (_, cold_calls) = c.measure(|| {
        p.apply_at(&wire, 1., Some(1024.))
            .unwrap()
            .install_at(&mut t, at);
        t.refresh(1024., 1024., 1.).unwrap();
        drop(t.seal().unwrap());
        t.motion_endpoints().observe(at);
    });
    let cold_us = begin.elapsed().as_micros();
    let cold_bytes = (c.requested)();
    let expected_groups = usize::from(matches!(
        kind.as_str(),
        "length" | "moving" | "mixed" | "independent" | "coupled" | "upward"
    ));
    assert_eq!(shapes::FillShares::take_endpoint_groups(), expected_groups);
    let mut times = [0u128; 119];
    let mut touches = 0;
    let mut visits = 0;
    let mut passive_visits = 0;
    let mut max_warm = [0; 3];
    let mut max_bytes = 0;
    for (i, elapsed) in times.iter_mut().enumerate() {
        let n = i + 1;
        let u = n as f64 / 120.;
        let now = at + Duration::from_micros(n as u64 * 1_000_000 / 120);
        let begin = Instant::now();
        let (scene, calls) = c.measure(|| {
            t.sample_motion(now);
            touches = touches.max(t.elements.touched.len());
            t.refresh(1024., 1024., 1.).unwrap();
            let s = t.seal().unwrap();
            t.motion_endpoints().observe(now);
            s
        });
        *elapsed = begin.elapsed().as_nanos();
        if n >= 4 {
            for (v, c) in max_warm.iter_mut().zip(calls) {
                *v = (*v).max(c);
            }
            max_bytes = max_bytes.max((c.requested)());
        }
        visits = visits.max(t.layers.trace.len());
        passive_visits = passive_visits.max(
            t.layers
                .trace
                .iter()
                .filter(|(_, id, _)| {
                    *id >= 4 + owners
                        && !(matches!(kind.as_str(), "independent" | "coupled") && *id == nodes)
                })
                .count(),
        );
        if n == 60 {
            assert_plain(nodes, owners, &kind, u, &scene, &t);
        }
    }
    let now = at + Duration::from_secs(1);
    let begin = Instant::now();
    let (end, release) = c.measure(|| {
        t.sample_motion(now);
        t.refresh(1024., 1024., 1.).unwrap();
        let s = t.seal().unwrap();
        t.motion_endpoints().observe(now);
        s
    });
    let release_us = begin.elapsed().as_micros();
    let release_bytes = (c.requested)();
    assert_plain(nodes, owners, &kind, 1., &end, &t);
    let more_groups = shapes::FillShares::take_endpoint_groups();
    let moving = matches!(kind.as_str(), "moving" | "mixed" | "independent");
    let coupled = kind == "coupled";
    let upward = kind == "upward";
    assert_eq!(t.motion_active(), moving || coupled || upward);
    if moving {
        for u in [1.5, 2., 2.25] {
            assert!(t.sample_motion(at + Duration::from_secs_f64(u)));
            t.refresh(1024., 1024., 1.).unwrap();
            let s = t.seal().unwrap();
            assert_plain(nodes, owners, &kind, u, &s, &t);
        }
    } else if !coupled && !upward {
        assert!(!t.sample_motion(now + Duration::from_secs(1)));
    }
    // Remove the foreign loop(s) just as in the pinned workload. The finite
    // children keep their terminal fill charge, with no remaining clock.
    if matches!(kind.as_str(), "mixed" | "independent" | "coupled") {
        let when = if coupled {
            now + Duration::from_micros(1)
        } else {
            at + Duration::from_secs(3)
        };
        let edit = set(2, 1, block(&[vec![1, 0], px(2, 4.)]));
        p.apply(&edit, 1.).unwrap().install_at(&mut t, when);
        if kind == "independent" || coupled {
            p.apply(
                &set(
                    nodes,
                    4,
                    block(&[px(1, 4.), px(2, 4.), color([30, 100, 200])]),
                ),
                1.,
            )
            .unwrap()
            .install_at(&mut t, when);
        }
        t.sample_motion(when);
        t.refresh(1024., 1024., 1.).unwrap();
        drop(t.seal().unwrap());
        assert_eq!(
            t.layers.frames[t.elements.ids[&4]].width,
            (if coupled { 1020. } else { 1024. }) / owners as f32
        );
        assert!(!t.motion_active());
        if coupled {
            measure_retarget(&c, &mut p, &mut t, nodes, owners, when);
            if owners == 32 {
                measure_active_retarget(
                    &c,
                    &mut p,
                    &mut t,
                    nodes,
                    owners,
                    when + Duration::from_secs(3),
                    false,
                );
            }
        }
    }
    if upward {
        let when = now + Duration::from_micros(1);
        let edit = table(
            2,
            2,
            &[
                (1, block(&[vec![1, 0], px(2, 4.)])),
                (4, block(&[px(1, 4.), px(2, 4.), color([30, 100, 200])])),
            ],
            &std::iter::once(record(2, 0, 1, &(4..4 + owners).collect::<Vec<_>>()))
                .chain((4..4 + owners).map(|id| record(id, 1, 4, &[])))
                .collect::<Vec<_>>(),
        );
        p.apply(&edit, 1.).unwrap().install_at(&mut t, when);
        t.sample_motion(when);
        t.refresh(1024., 1024., 1.).unwrap();
        drop(t.seal().unwrap());
        assert_eq!(t.layers.frames[t.elements.ids[&2]].width, 1024.);
        assert_eq!(t.layers.frames[t.elements.ids[&4]].width, 4.);
        assert!(!t.motion_active());
        measure_active_retarget(&c, &mut p, &mut t, nodes, owners, when, true);
    }
    times.sort_unstable();
    eprintln!(
        "case={kind} nodes={nodes} owners={owners} cold_us={cold_us} cold_calls={cold_calls:?} cold_requested={cold_bytes} warm_ns(p50,p95,max)={:?} warm_max_calls={max_warm:?} warm_max_requested={max_bytes} touched_max={touches} pass_visits_max={visits} passive_visits_max={passive_visits} cold_endpoint_groups={expected_groups} warm_endpoint_groups={more_groups} terminal_us={release_us} terminal_calls={release:?} terminal_requested={release_bytes} document_grants={:?} workspace_grants={:?}",
        [times[59], times[113], times[118]],
        store.document.bytes(),
        store.workspace.bytes()
    );
    assert_eq!(
        more_groups,
        if moving || coupled || upward { 120 } else { 0 }
    );
    assert!(
        touches
            <= owners as usize
                + usize::from(moving || upward)
                + usize::from(kind == "independent" || coupled)
    );
    assert_eq!(passive_visits, 0);
    assert_eq!(max_warm, [0; 3]);
}
// Repeat at a sparse opportunity schedule, not the 120Hz measurement above.
fn measure_active_retarget(
    c: &Counter,
    p: &mut Publisher,
    t: &mut Tree,
    nodes: u64,
    owners: u64,
    epoch: Instant,
    natural: bool,
) {
    let at = |ms| epoch + Duration::from_secs(1) + Duration::from_millis(ms);
    let ids = (4..4 + owners).collect::<Vec<_>>();
    let cells = ids.iter().map(|&id| record(id, 0, 4, &[]));
    let restore = if natural {
        table(
            2,
            2,
            &[(4, looping_leaf(40., 2000.)), (1, natural_row())],
            &cells.chain([record(2, 1, 1, &ids)]).collect::<Vec<_>>(),
        )
    } else {
        // Clear the earlier finite specs before remounting the active trace;
        // resubmitting an identical terminal spec must *not* restart it.
        let kids = ids.iter().copied().chain([nodes]).collect::<Vec<_>>();
        let row = block(&[vec![1, 0], px(2, 4.)]);
        p.apply(
            &table(
                2,
                2,
                &[(4, block(&[px(1, 4.), px(2, 4.)])), (1, row.clone())],
                &std::iter::once(record(2, 1, 1, &kids))
                    .chain(cells.clone())
                    .chain([record(nodes, 0, 4, &[])])
                    .collect::<Vec<_>>(),
            ),
            1.,
        )
        .unwrap()
        .install_at(t, epoch);
        t.refresh(1024., 1024., 1.).unwrap();
        drop(t.seal().unwrap());
        t.motion_endpoints().observe(epoch);
        table(
            2,
            2,
            &[
                (4, motion_leaf(40., 1000., false)),
                (4, looping_leaf(200., 2000.)),
                (1, row),
            ],
            &std::iter::once(record(2, 2, 1, &kids))
                .chain(cells)
                .chain([record(nodes, 1, 4, &[])])
                .collect::<Vec<_>>(),
        )
    };
    p.apply(&restore, 1.).unwrap().install_at(t, at(0));
    let changed = if !natural {
        nodes
    } else if owners == 1 {
        4
    } else {
        5
    };
    let trace = if !natural {
        [
            [1024., 40., 200.],
            [1024., 33.65625, 150.],
            [1024., 32.3875, 80.],
            [1024., 31.364063, 40.],
            [1024., 30.649693, 43.20984],
        ]
    } else {
        let n = owners as f64;
        [0., 0.5, 0.6, 0.85, 1.].map(|s| {
            let mut room = upward_widths(owners, s)[0];
            if s >= 0.6 {
                room += 40. * (s - 0.6) / 0.4;
            }
            let unchanged = 40. + (room / n - 40.) * s / 2.;
            let changed = if s >= 0.6 {
                80. + (room / n - 80.) * (s - 0.6) / 0.5
            } else {
                unchanged
            };
            [
                room as f32,
                if owners == 1 { changed } else { unchanged } as f32,
                changed as f32,
            ]
        })
    };
    let show = |t: &mut Tree, ts, expected: [f32; 3]| {
        t.sample_motion(at(ts));
        t.refresh(1024., 1024., 1.).unwrap();
        let s = t.seal().unwrap();
        t.motion_endpoints().observe(at(ts));
        for (id, w) in [2, 4, changed].into_iter().zip(expected) {
            assert!((t.layers.frames[t.elements.ids[&id]].width - w).abs() < 0.002);
        }
        s
    };
    let pin = show(t, 0, trace[0]);
    let old = pin.rasterize().unwrap();
    drop(show(t, 500, trace[1]));
    let edit = set(changed, 4, looping_leaf(80., 500.));
    let begin = Instant::now();
    let (_, calls) = c.measure(|| {
        p.apply(&edit, 1.).unwrap().install_at(t, at(600));
        drop(show(t, 600, trace[2]));
    });
    let bytes = (c.requested)();
    let us = begin.elapsed().as_micros();
    let visits = t.layers.trace.len();
    assert!(
        !t.layers
            .trace
            .iter()
            .any(|(_, id, _)| *id >= 4 + owners && *id != changed)
    );
    drop(show(t, 850, trace[3]));
    drop(show(t, 1000, trace[4]));
    assert!(pin.rasterize().unwrap() == old);
    eprintln!(
        "separate active loop retarget natural={natural} nodes={nodes} patch_through_checked_seal_us={us} calls={calls:?} requested={bytes} pass_visits={visits}"
    );
}
// Separate from the 120-sample workload: restore the foreign loop beside
// the already released finite owners, then replace only that loop. A pinned
// scene must remain usable while this new run starts at its displayed zero.
fn measure_retarget(
    c: &Counter,
    p: &mut Publisher,
    t: &mut Tree,
    n: u64,
    owners: u64,
    epoch: Instant,
) {
    let style = |start, ms| set(n, 4, looping_leaf(start, ms));
    let frame = |t: &mut Tree, ts, loop_width: f32| {
        t.sample_motion(ts);
        t.refresh(1024., 1024., 1.).unwrap();
        let s = t.seal().unwrap();
        t.motion_endpoints().observe(ts);
        let width = |id| t.layers.frames[t.elements.ids[&id]].width;
        assert!(
            (width(n) - loop_width).abs() < 0.002
                && (width(4) - (1024. - loop_width) / owners as f32).abs() < 0.002,
            "{loop_width}: {}/{}",
            width(4),
            width(n)
        );
        s
    };
    let share = 1024. / (owners + 1) as f32;
    let start = epoch + Duration::from_secs(1);
    p.apply(&style(200., 2000.), 1.)
        .unwrap()
        .install_at(t, start);
    let pin = frame(t, start, 200.);
    let old = pin.rasterize().unwrap();
    drop(frame(
        t,
        start + Duration::from_millis(250),
        200. + (share - 200.) * 0.125,
    ));
    let at = start + Duration::from_millis(350);
    let edit = style(80., 500.);
    let begin = Instant::now();
    let (_, calls) = c.measure(|| {
        p.apply(&edit, 1.).unwrap().install_at(t, at);
        drop(frame(t, at, 80.));
    });
    let bytes = (c.requested)();
    let us = begin.elapsed().as_micros();
    let visits = t.layers.trace.len();
    assert!(
        !t.layers
            .trace
            .iter()
            .any(|(_, id, _)| *id >= 4 + owners && *id != n)
    );
    drop(frame(
        t,
        at + Duration::from_millis(250),
        (80. + share) * 0.5,
    ));
    assert!(pin.rasterize().unwrap() == old);
    eprintln!(
        "separate loop replacement nodes={n} owners={owners} patch_through_checked_seal_us={us} calls={calls:?} requested={bytes} pass_visits={visits}"
    );
}
fn assert_plain(n: u64, owners: u64, kind: &str, u: f64, s: &Scene, t: &Tree) {
    let mut d = Tree::default();
    d.upload(&fixture(n, owners, kind, Some(u))).unwrap();
    d.refresh(1024., 1024., 1.).unwrap();
    for id in (1..=2)
        .chain(4..4 + owners)
        .chain(matches!(kind, "independent" | "coupled" | "upward").then_some(n))
    {
        let actual = t.layers.frames[t.elements.ids[&id]];
        let expected = d.layers.frames[d.elements.ids[&id]];
        if matches!(kind, "coupled" | "upward") {
            assert!(
                (actual.x - expected.x).abs() < 0.002
                    && (actual.width - expected.width).abs() < 0.002
                    && actual.y == expected.y
                    && actual.height == expected.height,
                "{id}: {actual:?} != {expected:?} at {u}"
            );
        } else {
            assert_eq!(actual, expected, "{kind} phase {u}");
        }
    }
    assert!(
        s.rasterize().unwrap() == d.seal().unwrap().rasterize().unwrap(),
        "{kind} phase {u}"
    );
}

#[test]
fn a_full_fill_restart_pool_has_no_warm_heap_calls_even_on_staggered_wraps() {
    heap_test(|counter| {
        let at = Instant::now();
        let weight = |v: f64| [vec![1, 3], v.to_be_bytes().to_vec()].concat();
        let nodes = std::iter::once(node(
            1,
            1,
            block(&[px(1, 600.), px(2, 8.)]),
            &[2, 3, 4, 5, 6, 7, 8, 9],
        ))
        .chain((2..9).map(|id| {
            let repeat = keyframes(
                &[block(&[weight(1.)]), block(&[weight(id as f64)])],
                100. + id as f64,
                "ease_in_out",
                &[2, 0, 0, 0, 20],
            );
            node(
                id,
                4,
                block(&[vec![1, 0], px(2, 8.), repeat, color([128, 0, 0])]),
                &[],
            )
        }))
        .chain([node(
            9,
            4,
            block(&[
                [vec![1, 4, 0, 2], 40f64.to_be_bytes().to_vec()].concat(),
                px(2, 8.),
            ]),
            &[],
        )])
        .collect::<Vec<_>>();
        let mut t = Tree::for_session(0);
        Publisher::new(0)
            .apply(&upload(&nodes), 1.)
            .unwrap()
            .install_at(&mut t, at);
        let frame = |t: &mut Tree, ms| {
            let now = at + Duration::from_millis(ms);
            t.sample_motion(now);
            t.refresh(600., 8., 1.).unwrap();
            drop(t.seal().unwrap());
            t.motion_endpoints().observe(now);
        };
        frame(&mut t, 0);
        frame(&mut t, 15);
        frame(&mut t, 30);
        shapes::FillShares::take_endpoint_groups();
        for ms in [50, 120, 125, 240, 620] {
            counter.zero("warm fill starts through seal", || frame(&mut t, ms));
        }
        assert_eq!(shapes::FillShares::take_endpoint_groups(), 3);
    });
}
