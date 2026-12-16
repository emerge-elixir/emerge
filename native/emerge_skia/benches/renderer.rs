use criterion::{Criterion, criterion_group, criterion_main};
use emerge_skia::tree::renderer_bench::{CachedReplay, Frame};
use std::{hint::black_box, time::Duration};

fn renderer(c: &mut Criterion) {
    let mut group = c.benchmark_group("renderer");
    group.warm_up_time(Duration::from_millis(500));
    group.measurement_time(Duration::from_secs(2));
    group.sample_size(30);
    let load = |name: &str| std::fs::read(format!("../../bench/renderer/{name}")).unwrap();
    for case in [
        "counter",
        "label",
        "fade",
        "translate",
        "changing",
        "rectangle",
        "unchanged",
        "callback",
    ] {
        let base = if case == "rectangle" {
            "solid.emrg"
        } else {
            "panel.emrg"
        };
        let skip = matches!(case, "unchanged" | "callback");
        let full = load(base);
        let patch = load(&format!("{case}.patch"));
        let frames = if skip {
            Frame::sequence([&full, &patch])
        } else {
            let [a, b, reset] = Frame::sequence([&full, &patch, &load(&format!("{case}.undo"))]);
            assert!(reset.pixels() == a.pixels(), "inverse patch: {case}");
            [a, b]
        };
        let [a, b] = &frames;
        let changed = a
            .pixels()
            .chunks_exact(4)
            .zip(b.pixels().chunks_exact(4))
            .filter(|(x, y)| x != y)
            .count();
        eprintln!("{case}: {changed} pixels changed");
        assert_eq!(changed == 0, skip);
        assert_eq!(a.same_drawing(b), skip);
        if skip {
            group.bench_function(format!("same_drawing/{case}"), |bench| {
                bench.iter(|| black_box(a).same_drawing(black_box(b)))
            });
            continue;
        }
        let mut cached = CachedReplay::default();
        for frame in frames.iter().cycle().take(6) {
            assert!(
                cached.pixels(frame) == frame.pixels(),
                "layer pixels: {case}"
            );
        }
        let expected = if matches!(case, "counter" | "rectangle") {
            4
        } else {
            0
        };
        assert_eq!(cached.hits(), expected, "layer hits: {case}");
        group.bench_function(format!("layer_pair/{case}"), |bench| {
            bench.iter(|| {
                for frame in &frames {
                    black_box(cached.pixels(frame));
                }
            })
        });
        group.bench_function(format!("raster_pair/{case}"), |bench| {
            bench.iter(|| {
                for frame in &frames {
                    black_box(frame.pixels());
                }
            })
        });
        #[cfg(all(target_os = "linux", any(feature = "vulkan", feature = "opengl")))]
        if matches!(case, "counter" | "rectangle") {
            let mut record = emerge_skia::tree::renderer_bench::geometry_replay();
            group.bench_function(format!("geometry_pair/{case}"), |bench| {
                bench.iter(|| frames.iter().for_each(&mut record))
            });
        }
    }
    group.finish();
}

criterion_group!(benches, renderer);
criterion_main!(benches);
