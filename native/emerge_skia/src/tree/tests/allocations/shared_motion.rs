//! Retained equivalents of main's `shared_animation` paint, pixel and length
//! fixtures. One case per process. Measures actor work, not presentation rate.
use super::*;
use crate::tree::tests::{
    attribute_table::{record, table},
    motion::{keyframes, scalar_spec},
};
use std::time::{Duration, Instant};

fn fixture(n: u64, owners: u64, kind: &str, plain: Option<f64>) -> Bytes {
    let attr = |l, h| block(&[l, h]);
    let mut owner = vec![px(1, 4.), px(2, 4.), color([30, 100, 200])];
    if let Some(u) = plain {
        if kind == "paint" {
            owner.push(number(35, 1. - 0.6 * u));
        } else {
            let end = if kind == "pixel" {
                80.
            } else {
                f64::from(1024f32 / owners as f32)
            };
            owner[0] = px(1, 40. + (end - 40.) * u);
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
    table(
        0,
        1,
        &[
            (3, attr(vec![1, 0], vec![2, 0])),
            (1, attr(vec![1, 0], px(2, 4.))),
            (3, attr(vec![1, 0], vec![2, 1])),
            (4, block(&owner)),
            (4, passive),
        ],
        &(1..=n)
            .map(|i| match i {
                1 => record(1, 0, 3, &[2, 3]),
                2 => record(2, 1, 1, &(4..4 + owners).collect::<Vec<_>>()),
                3 => record(3, 2, 3, &(4 + owners..=n).collect::<Vec<_>>()),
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
    assert!(matches!(kind.as_str(), "paint" | "pixel" | "length"));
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
    let expected_groups = usize::from(kind == "length");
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
                .filter(|(_, id, _)| *id >= 4 + owners)
                .count(),
        );
        if n == 60 {
            assert_plain(nodes, owners, &kind, u, &scene);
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
    assert_plain(nodes, owners, &kind, 1., &end);
    assert!(!t.motion_active());
    assert!(!t.sample_motion(now + Duration::from_secs(1)));
    let more_groups = shapes::FillShares::take_endpoint_groups();
    times.sort_unstable();
    eprintln!(
        "case={kind} nodes={nodes} owners={owners} cold_us={cold_us} cold_calls={cold_calls:?} cold_requested={cold_bytes} warm_ns(p50,p95,max)={:?} warm_max_calls={max_warm:?} warm_max_requested={max_bytes} touched_max={touches} pass_visits_max={visits} passive_visits_max={passive_visits} cold_endpoint_groups={expected_groups} warm_endpoint_groups={more_groups} terminal_us={release_us} terminal_calls={release:?} terminal_requested={release_bytes} document_grants={:?} workspace_grants={:?}",
        [times[59], times[113], times[118]],
        store.document.bytes(),
        store.workspace.bytes()
    );
    assert_eq!(more_groups, 0);
    assert!(touches <= owners as usize);
    assert_eq!(passive_visits, 0);
    assert_eq!(max_warm, [0; 3]);
}
fn assert_plain(n: u64, owners: u64, kind: &str, u: f64, s: &Scene) {
    let mut d = Tree::default();
    d.upload(&fixture(n, owners, kind, Some(u))).unwrap();
    d.refresh(1024., 1024., 1.).unwrap();
    assert!(
        s.rasterize().unwrap() == d.seal().unwrap().rasterize().unwrap(),
        "{kind} phase {u}"
    );
}
