//! Cold Skia CPU experiment, not a different renderer. Run one arm per fresh
//! process. The full-table oracle runs *after* all clocks (including warm).
use super::*;
use std::{
    hint::black_box,
    time::{Duration, Instant},
};

enum Batch {
    Face,
    Used,
    Scalar,
}

struct Case {
    face: Face,
    size: f32,
    used: Vec<u16>,
}
struct Sample {
    ids: Vec<u16>,
    widths: Vec<f32>,
    bounds: Vec<skia_safe::Rect>,
    calls: usize,
    skia: Duration,
    reduction: Duration,
}

// Plain labels, not lexer tokens. Change the number of readers independently
// of the number of font strikes. Include missing glyphs and the separator
// which paragraph layout can request independently of a run.
fn fixture(rows: usize, n: usize) -> Vec<Vec<String>> {
    let labels = ["Room", "Τιμή", "Склад", "café", "目録", "→", "e\u{301}"];
    (0..n)
        .map(|k| {
            (k..rows)
                .step_by(n)
                .map(|i| format!("{} {:05}", labels[i % labels.len()], i))
                .collect()
        })
        .collect()
}
fn face(i: usize) -> Face {
    Face {
        family: if i % 3 == 2 {
            Family::Mono
        } else {
            Family::Sans
        },
        weight: if i.is_multiple_of(2) {
            Weight::Regular
        } else {
            Weight::Bold
        },
        italic: i % 4 == 3,
    }
}
fn demand(i: usize, count: usize, lines: &[String]) -> Case {
    let face = face(i);
    let cmap = face.cmap();
    let mut used = vec![false; count];
    used[0] = true;
    for c in std::iter::once(' ').chain(lines.iter().flat_map(|s| s.chars())) {
        let id = cmap.map(c).map_or(0, |id| id.to_u32()) as usize;
        used[id] = true;
    }
    Case {
        face,
        size: size(i),
        used: used
            .iter()
            .enumerate()
            .filter_map(|(id, &set)| set.then_some(id as u16))
            .collect(),
    }
}
fn size(i: usize) -> f32 {
    10. + i as f32 * 1.25
}
fn run(case: &Case, mode: &Batch) -> Sample {
    let font = case.face.font(case.size);
    let ids = match mode {
        Batch::Face => (0..font.typeface().count_glyphs())
            .map(|i| i as u16)
            .collect(),
        _ => case.used.clone(),
    };
    let mut widths = vec![0.; ids.len()];
    let mut bounds = vec![skia_safe::Rect::default(); ids.len()];
    let chunk = if matches!(mode, Batch::Scalar) {
        1
    } else {
        ids.len()
    };
    let at = Instant::now();
    for ((id, w), b) in ids
        .chunks(chunk)
        .zip(widths.chunks_mut(chunk))
        .zip(bounds.chunks_mut(chunk))
    {
        font.get_widths_bounds(id, Some(w), Some(b), None);
    }
    let skia = at.elapsed();
    let (_, m) = font.metrics();
    let at = Instant::now();
    // The Rust reduction following get_widths_bounds in Strike::new. Avoid
    // timing a loop LLVM discarded or vectorising across dependent glyph pens.
    let overhang = bounds.iter().zip(&widths).fold(0f32, |pad, (r, w)| {
        pad.max(-r.left)
            .max(r.right - w)
            .max(m.ascent - r.top)
            .max(r.bottom - m.descent)
    });
    black_box(overhang);
    let reduction = at.elapsed();
    Sample {
        calls: ids.len().div_ceil(chunk),
        ids,
        widths,
        bounds,
        skia,
        reduction,
    }
}
fn pass(cases: &[Case], batch: &Batch, workers: usize) -> Vec<Sample> {
    if workers == 1 {
        return cases.iter().map(|c| run(c, batch)).collect();
    }
    std::thread::scope(|s| {
        cases
            .chunks(cases.len().div_ceil(workers))
            .map(|chunk| s.spawn(move || chunk.iter().map(|c| run(c, batch)).collect::<Vec<_>>()))
            .collect::<Vec<_>>()
            .into_iter()
            .flat_map(|t| t.join().unwrap())
            .collect()
    })
}

#[test]
#[ignore = "cold/warm metric experiment; run one arm per fresh release process"]
fn cold_metric_batches() {
    let env = |name, default: usize| std::env::var(name).map_or(default, |s| s.parse().unwrap());
    let n = env("METRIC_STRIKES", 10);
    let rows = env("METRIC_LABELS", 4096);
    let workers = env("METRIC_WORKERS", 1);
    assert!((1..=64).contains(&n) && rows >= n && (1..=4).contains(&workers));
    let mode = std::env::var("METRIC_BATCH").unwrap_or_else(|_| "face".into());
    let batch = match mode.as_str() {
        "face" => Batch::Face,
        "used" => Batch::Used,
        "scalar" => Batch::Scalar,
        _ => panic!("METRIC_BATCH must be face, used, or scalar"),
    };
    let labels = fixture(rows, n);
    let at = Instant::now();
    let counts = (0..n)
        .map(|i| face(i).font(size(i)).typeface().count_glyphs())
        .collect::<Vec<_>>();
    let setup = at.elapsed();
    let at = Instant::now();
    let cases = labels
        .iter()
        .enumerate()
        .map(|(i, lines)| demand(i, counts[i], lines))
        .collect::<Vec<_>>();
    let collect = at.elapsed();
    let [cold, repeat] = ["cold", "repeat"].map(|turn| {
        let at = Instant::now();
        let samples = pass(&cases, &batch, workers);
        let wall = at.elapsed();
        eprintln!(
            "metric arm={mode} workers={workers} labels={rows} strikes={n} turn={turn} typefaces_us={} collect_us={} distinct={} asked={} calls={} wall_us={} skia_sum_us={} reduce_sum_us={}",
            setup.as_micros(), collect.as_micros(),
            cases.iter().map(|c| c.used.len()).sum::<usize>(),
            samples.iter().map(|s| s.ids.len()).sum::<usize>(),
            samples.iter().map(|s| s.calls).sum::<usize>(),
            wall.as_micros(),
            samples.iter().map(|s| s.skia).sum::<Duration>().as_micros(),
            samples
                .iter()
                .map(|s| s.reduction)
                .sum::<Duration>()
                .as_micros()
        );
        samples
    });
    for ((case, cold), repeat) in cases.iter().zip(&cold).zip(&repeat) {
        let full = run(case, &Batch::Face);
        assert_eq!(cold.ids, repeat.ids);
        for &id in &case.used {
            let i = cold.ids.binary_search(&id).unwrap();
            for sample in [cold, repeat] {
                assert_eq!(
                    sample.widths[i].to_bits(),
                    full.widths[id as usize].to_bits()
                );
                assert_eq!(sample.bounds[i], full.bounds[id as usize]);
            }
        }
    }
}
