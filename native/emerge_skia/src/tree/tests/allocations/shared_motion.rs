//! Retained equivalents of main's `shared_animation` paint, pixel and length-pool
//! fixtures. One case per process. Measures actor work, not presentation rate.
use super::*;
use crate::tree::tests::{
    attribute_table::{record, table},
    motion::{keyframes, scalar_spec},
};
use std::time::{Duration, Instant};

fn fixture(n: u64, owners: u64, kind: &str, plain: Option<f64>) -> Bytes {
    let attr = |l, h| block(&[l, h]);
    let moving = matches!(kind, "moving" | "mixed" | "independent");
    let independent = kind == "independent";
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
    let row = if moving {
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
            owner[0] = px(1, 40. + (end - 40.) * u.min(1.));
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
                1000.,
                "linear",
                &[0],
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
    .chain(independent.then(|| {
        let ink = color([30, 100, 200]);
        let style = if let Some(u) = plain {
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
                2 => record(2, 1, 1, &(4..4 + owners).collect::<Vec<_>>()),
                3 => record(
                    3,
                    2,
                    3,
                    &(4 + owners..=n - u64::from(independent)).collect::<Vec<_>>(),
                ),
                i if independent && i == n => record(i, 5, 4, &[]),
                i => record(i, if i < 4 + owners { 3 } else { 4 }, 4, &[]),
            })
            .collect::<Vec<_>>(),
    )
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
        "paint" | "pixel" | "length" | "moving" | "mixed" | "independent"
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
        "length" | "moving" | "mixed" | "independent"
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
        let now = at + Duration::from_secs_f64(u);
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
                .filter(|(_, id, _)| *id >= 4 + owners && !(kind == "independent" && *id == nodes))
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
    assert_eq!(t.motion_active(), moving);
    if moving {
        for u in [1.5, 2., 2.25] {
            assert!(t.sample_motion(at + Duration::from_secs_f64(u)));
            t.refresh(1024., 1024., 1.).unwrap();
            let s = t.seal().unwrap();
            assert_plain(nodes, owners, &kind, u, &s, &t);
        }
    } else {
        assert!(!t.sample_motion(now + Duration::from_secs(1)));
    }
    // Remove the foreign loop(s) just as in the pinned workload. The finite
    // children keep their terminal fill charge, with no remaining clock.
    if matches!(kind.as_str(), "mixed" | "independent") {
        let when = at + Duration::from_secs(3);
        let edit = set(2, 1, block(&[vec![1, 0], px(2, 4.)]));
        p.apply(&edit, 1.).unwrap().install_at(&mut t, when);
        if kind == "independent" {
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
        t.refresh(1024., 1024., 1.).unwrap();
        drop(t.seal().unwrap());
        assert_eq!(
            t.layers.frames[t.elements.ids[&4]].width,
            1024. / owners as f32
        );
        assert!(!t.motion_active());
    }
    times.sort_unstable();
    eprintln!(
        "case={kind} nodes={nodes} owners={owners} cold_us={cold_us} cold_calls={cold_calls:?} cold_requested={cold_bytes} warm_ns(p50,p95,max)={:?} warm_max_calls={max_warm:?} warm_max_requested={max_bytes} touched_max={touches} pass_visits_max={visits} passive_visits_max={passive_visits} cold_endpoint_groups={expected_groups} warm_endpoint_groups={more_groups} terminal_us={release_us} terminal_calls={release:?} terminal_requested={release_bytes} document_grants={:?} workspace_grants={:?}",
        [times[59], times[113], times[118]],
        store.document.bytes(),
        store.workspace.bytes()
    );
    assert_eq!(more_groups, if moving { 120 } else { 0 });
    assert!(touches <= owners as usize + usize::from(moving) + usize::from(kind == "independent"));
    assert_eq!(passive_visits, 0);
    assert_eq!(max_warm, [0; 3]);
}
fn assert_plain(n: u64, owners: u64, kind: &str, u: f64, s: &Scene, t: &Tree) {
    let mut d = Tree::default();
    d.upload(&fixture(n, owners, kind, Some(u))).unwrap();
    d.refresh(1024., 1024., 1.).unwrap();
    for id in (1..=2)
        .chain(4..4 + owners)
        .chain((kind == "independent").then_some(n))
    {
        let actual = t.layers.frames[t.elements.ids[&id]];
        let expected = d.layers.frames[d.elements.ids[&id]];
        assert_eq!(actual, expected, "{kind} phase {u}");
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
