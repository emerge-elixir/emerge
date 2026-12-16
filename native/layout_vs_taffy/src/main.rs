mod emrg;
mod flex;
mod scene;

use emerge_skia::tree::{Rect, Tree};
use flex::{Flex, Frames};
use scene::{Node, Scene};
use std::time::Duration;

const HEIGHT: f32 = 100_000.; // All scenes fit without clipping.

fn upload(bytes: &[u8]) -> Tree {
    let mut tree = Tree::default();
    tree.upload(bytes).unwrap();
    tree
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

fn bench(name: &str, scene: Scene, [width, wide]: [f32; 2], edits: &[(&str, u16)]) {
    let n = scene.0.len();
    println!("\n{name} ({n} nodes)");
    let wire = emrg::encode(&scene.0, false);
    let mut e = upload(&wire);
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
        |_| upload(&wire).timed_layout(width, HEIGHT).unwrap(),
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
                true,
            )
        });
        let [edited, restored] = [0, 1].map(|i| {
            e.patch(&patches[i]).unwrap();
            t.resize_leaf(heights[i]);
            check(&mut e, &mut t, width)
        });
        assert_eq!(restored.absolute, base.absolute);
        samples(
            label,
            changes(&base, &edited),
            100,
            |i| {
                e.patch(&patches[i]).unwrap();
                e.timed_layout(width, HEIGHT).unwrap()
            },
            |i| {
                t.resize_leaf(heights[i]);
                t.layout(width, HEIGHT)
            },
        );
    }
}

fn main() {
    println!(
        "Change   abs/relative   Emerge us median [Q1, Q3]         Taffy us median [Q1, Q3]           E/T"
    );
    for rows in [100, 1000] {
        bench(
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
            "chips",
            Scene::chips(count),
            widths,
            &[("shift", 40), ("shrink", 16)],
        );
    }
    bench("chips-stable", Scene::chips(1000), [960., 961.], &[]);
    bench(
        "chips-one-line",
        Scene::chips(1000),
        [120_000., 128_000.],
        &[],
    );
    for (name, index) in [("chips-fill-first", 0), ("chips-fill-last", 999)] {
        let mut scene = Scene::chips(1000);
        scene.0[index].style.width = scene::Width::Fill;
        bench(name, scene, [960., 1280.], &[]);
    }
    for (name, fanout, depth) in [("wide", 100, 2), ("balanced", 10, 4), ("deep", 2, 12)] {
        bench(
            name,
            Scene::nested(fanout, depth),
            [2000., 2500.],
            &[("shift", 20)],
        );
    }
}
