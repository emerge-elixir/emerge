mod emrg;
mod flex;
mod scene;

use emerge_skia::tree::{BenchPublisher, Rect, Tree};
use emrg::Mode;
use flex::{Flex, Frames};
use scene::{Node, Scene};
use std::time::Duration;

const HEIGHT: f32 = 100_000.; // All scenes fit without clipping.

fn upload(live: bool, bytes: &[u8]) -> (Tree, Option<BenchPublisher>) {
    if live {
        let (mut tree, mut publisher) = BenchPublisher::session();
        publisher.apply(&mut tree, bytes).unwrap();
        (tree, Some(publisher))
    } else {
        let mut tree = Tree::default();
        tree.upload(bytes).unwrap();
        (tree, None)
    }
}

fn patch(tree: &mut Tree, publisher: &mut Option<BenchPublisher>, bytes: &[u8]) {
    match publisher {
        Some(writer) => writer.apply(tree, bytes).unwrap(),
        None => tree.patch(bytes).unwrap(),
    }
}

fn changes(before: &Frames, after: &Frames) -> (usize, usize) {
    let count = |a: &[Rect], b: &[Rect]| a.iter().zip(b).filter(|(x, y)| x != y).count();
    (
        count(&before.absolute, &after.absolute),
        count(&before.relative, &after.relative),
    )
}

fn samples(
    label: &str,
    (absolute, relative): (usize, usize),
    count: usize,
    mut e: impl FnMut(usize) -> Duration,
    mut t: impl FnMut(usize) -> Duration,
) {
    // Change order every pair so each engine goes first in both directions.
    assert!(count.is_multiple_of(4) && absolute > 0);
    let (mut emerge, mut taffy): (Vec<_>, Vec<_>) = (0..count + 12)
        .map(|i| {
            let (a, b) = if i % 4 < 2 {
                (e(i % 2), t(i % 2))
            } else {
                let b = t(i % 2);
                (e(i % 2), b)
            };
            (a.as_secs_f64() * 1e6, b.as_secs_f64() * 1e6)
        })
        .skip(12)
        .unzip();
    emerge.sort_by(f64::total_cmp);
    taffy.sort_by(f64::total_cmp);
    let median = |v: &[f64]| (v[count / 2 - 1] + v[count / 2]) / 2.;
    let stats = |v: &[f64]| {
        format!(
            "{:9.2} [{:9.2}, {:9.2}]",
            median(v),
            v[count / 4],
            v[count * 3 / 4]
        )
    };
    println!(
        "{label:8} {absolute:5}/{relative:<5}  {}  {}  {:6.3}x",
        stats(&emerge),
        stats(&taffy),
        median(&emerge) / median(&taffy)
    );
}

fn bench(live: bool, name: &str, scene: Scene, [width, wide]: [f32; 2], edits: &[(&str, u16)]) {
    let n = scene.0.len();
    println!("\n{name} ({n} nodes)");
    let wire = emrg::encode(&scene.0, None, Mode::Layout);
    let (mut e, mut publisher) = upload(live, &wire);
    let mut t = Flex::new(&scene);
    let check = |e: &mut Tree, t: &mut Flex, w| {
        e.timed_layout(w, HEIGHT).unwrap();
        t.layout(w, HEIGHT);
        let expected = t.frames(&scene);
        assert_eq!(e.frames().count(), n);
        for (id, frame) in e.frames() {
            assert_eq!(
                frame,
                expected.absolute[id as usize - 1],
                "{name} node {id}"
            );
        }
        expected
    };
    let base = check(&mut e, &mut t, width);
    let resized = check(&mut e, &mut t, wide);
    assert_eq!(check(&mut e, &mut t, width).absolute, base.absolute);
    samples(
        "first",
        (n, n),
        32,
        |_| upload(live, &wire).0.timed_layout(width, HEIGHT).unwrap(),
        |_| Flex::new(&scene).layout(width, HEIGHT),
    );
    samples(
        "resize",
        changes(&base, &resized),
        100,
        |i| e.timed_layout([wide, width][i], HEIGHT).unwrap(),
        |i| t.layout([wide, width][i], HEIGHT),
    );
    for &(label, changed) in edits {
        let leaf = scene.0[0].style;
        let heights = [changed, leaf.height.unwrap()];
        let patches = heights.map(|h| {
            let style = scene::BoxStyle {
                height: Some(h),
                ..leaf
            };
            emrg::encode(
                &[Node {
                    style,
                    children: vec![],
                }],
                Some(1),
                Mode::Layout,
            )
        });
        let [edited, restored] = [0, 1].map(|i| {
            patch(&mut e, &mut publisher, &patches[i]);
            t.resize_leaf(heights[i]);
            check(&mut e, &mut t, width)
        });
        assert_eq!(restored.absolute, base.absolute);
        samples(
            label,
            changes(&base, &edited),
            100,
            |i| {
                patch(&mut e, &mut publisher, &patches[i]);
                e.timed_layout(width, HEIGHT).unwrap()
            },
            |i| {
                t.resize_leaf(heights[i]);
                t.layout(width, HEIGHT)
            },
        );
    }
}

fn output(live: bool, name: &str, scene: Scene, width: f32, changed: Option<u16>) {
    for (label, mode) in [("plain", Mode::Layout), ("paint", Mode::Painted)] {
        let name = format!("{name}-{label}");
        let Some(changed) = changed else {
            collect(live, &name, &scene, mode, Update::Cold, width);
            continue;
        };
        let patches = [changed, scene.0[0].style.height.unwrap()].map(|h| {
            let style = scene::BoxStyle {
                height: Some(h),
                ..scene.0[0].style
            };
            emrg::encode(
                &[Node {
                    style,
                    children: vec![],
                }],
                Some(1),
                mode,
            )
        });
        collect(live, &name, &scene, mode, Update::Patch(patches), width);
    }
}

fn scroll(live: bool) {
    let mut feed = Scene::feed(1000);
    feed.0.last_mut().unwrap().style.height = Some(240);
    let patches = [0.5, 0.].map(|position| {
        emrg::encode(
            &feed.0[feed.0.len() - 1..],
            Some(feed.0.len() as u64),
            Mode::Scroll(position),
        )
    });
    collect(
        live,
        "feed-scroll",
        &feed,
        Mode::Scroll(0.),
        Update::Patch(patches),
        960.,
    );
}

enum Update {
    Cold,
    Patch([Vec<u8>; 2]),
    Resize(f32),
}

fn collect(live: bool, name: &str, scene: &Scene, mode: Mode, update: Update, width: f32) {
    use std::{hint::black_box, time::Instant};
    let wire = emrg::encode(&scene.0, None, mode);
    let (mut tree, mut publisher) = upload(live, &wire);
    tree.bench_collect(width, HEIGHT).unwrap();
    let original = tree.frames().collect::<Vec<_>>();
    let mut frames = Vec::with_capacity(scene.0.len());
    let cold = matches!(update, Update::Cold);
    let count = if cold { 32 } else { 100 };
    let (mut full, mut export): (Vec<_>, Vec<_>) = (0..count + 12)
        .map(|i| {
            let mut viewport = width;
            match &update {
                Update::Cold => (tree, publisher) = upload(live, &wire),
                Update::Patch(edits) => patch(&mut tree, &mut publisher, &edits[i % 2]),
                Update::Resize(wide) => viewport = [*wide, width][i % 2],
            }
            let start = Instant::now();
            tree.bench_collect(viewport, HEIGHT).unwrap();
            let full = start.elapsed();
            frames.clear();
            let start = Instant::now();
            frames.extend(tree.frames());
            black_box(&frames);
            let export = start.elapsed();
            assert_eq!(frames.len(), original.len());
            if i < 2 {
                assert_eq!(
                    frames == original,
                    cold || i == 1 || matches!(mode, Mode::Scroll(_))
                );
            }
            (full, export)
        })
        .skip(12)
        .unzip();
    let median = |times: &mut [Duration]| {
        times.sort_unstable();
        let mid = times.len() / 2;
        (times[mid - 1] + times[mid]).as_secs_f64() * 5e5
    };
    println!(
        "{name:24} {:6} {:9.2} {:9.2}",
        frames.len(),
        median(&mut full),
        median(&mut export)
    );
}

fn mixed_rows() -> impl Iterator<Item = (&'static str, Scene, [f32; 2])> {
    let normal = [960., 1280.];
    [
        ("chips-fill-first", 0..1, 1, normal),
        ("chips-fill-last", 999..1000, 1, normal),
        ("chips-fill-middle", 500..501, 1, normal),
        ("chips-fill-pair", 500..502, 1, normal),
        ("chips-fill-spaced", 0..1000, 64, normal),
        ("chips-fill-dense", 0..1000, 8, normal),
        // Nearby viewports where both splitters produce bit-exact frames.
        ("chips-fill-quarter", 0..1000, 4, [961., 1279.]),
        ("chips-fill-half", 0..1000, 2, [960., 1282.]),
        ("chips-fill-line", 0..1, 1, [120_000., 128_000.]),
    ]
    .into_iter()
    .map(|(name, range, stride, widths)| {
        let mut scene = Scene::chips(1000);
        for i in range.step_by(stride) {
            scene.0[i].style.width = scene::Width::Fill;
        }
        (name, scene, widths)
    })
    .chain(
        [
            ("chips-fill-all-64", 64),
            ("chips-fill-all", 1000),
            ("chips-fill-all-4096", 4096),
        ]
        .into_iter()
        .map(|(name, count)| {
            let mut scene = Scene::chips(count);
            for chip in &mut scene.0[..count] {
                chip.style.width = scene::Width::Fill;
            }
            // After padding and gaps, each fill gets an exact 32 or 64 px.
            let widths = [32., 64.].map(|w| 16. + 6. * (count - 1) as f32 + w * count as f32);
            (name, scene, widths)
        }),
    )
}

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    let live = args.next_if(|s| s == "--live").is_some();
    let arg = args.next();
    assert!(
        args.next().is_none(),
        "usage: layout_vs_taffy [--live] [--cold-output | --resize-output | --output]"
    );
    eprintln!("Emerge: {}", if live { "live session" } else { "detached" });
    if arg.as_deref() == Some("--resize-output") {
        println!("Resize                    nodes   collect    export (us)");
        for (name, scene, [width, wide]) in mixed_rows() {
            for (label, mode) in [("plain", Mode::Layout), ("paint", Mode::Painted)] {
                collect(
                    live,
                    &format!("{name}-{label}"),
                    &scene,
                    mode,
                    Update::Resize(wide),
                    width,
                );
            }
        }
        return;
    }
    if let Some(mode @ ("--output" | "--cold-output")) = arg.as_deref() {
        let shift = mode == "--output";
        let label = if shift { "Shift" } else { "First" };
        println!("{label:24}  nodes   collect    export (us)");
        for (name, fanout, depth) in [("deep", 2, 12), ("balanced", 10, 4), ("wide", 100, 2)] {
            output(
                live,
                name,
                Scene::nested(fanout, depth),
                2000.,
                shift.then_some(20),
            );
        }
        output(live, "feed", Scene::feed(1000), 960., shift.then_some(48));
        output(live, "chips", Scene::chips(1000), 960., shift.then_some(40));
        if shift {
            scroll(live);
        } else {
            for (name, scene, [width, _]) in mixed_rows() {
                output(live, name, scene, width, None);
            }
        }
        return;
    }
    assert!(arg.is_none(), "unknown output mode");
    println!(
        "Change   abs/relative   Emerge us median [Q1, Q3]         Taffy us median [Q1, Q3]           E/T"
    );
    for rows in [100, 1000] {
        bench(
            live,
            "feed",
            Scene::feed(rows),
            [960., 1280.],
            &[("local", 24), ("shift", 48)],
        );
    }
    for count in [8, 64, 1000, 4096] {
        let widths = if count == 8 {
            [320., 640.]
        } else {
            [960., 1280.]
        };
        bench(
            live,
            "chips",
            Scene::chips(count),
            widths,
            &[("shift", 40), ("shrink", 16)],
        );
    }
    bench(live, "chips-stable", Scene::chips(1000), [960., 961.], &[]);
    bench(
        live,
        "chips-one-line",
        Scene::chips(1000),
        [120_000., 128_000.],
        &[],
    );
    for (name, scene, widths) in mixed_rows() {
        bench(live, name, scene, widths, &[]);
    }
    for (name, fanout, depth) in [("wide", 100, 2), ("balanced", 10, 4), ("deep", 2, 12)] {
        bench(
            live,
            name,
            Scene::nested(fanout, depth),
            [2000., 2500.],
            &[("shift", 20)],
        );
    }
}
