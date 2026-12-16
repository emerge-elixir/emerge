# Emerge vs Taffy: box layout only

This standalone binary uses the Emerge worktree and a sibling `../taffy` checkout. It does not add Taffy to the renderer. From Emerge's root:

```sh
scripts/performance-lock.sh shared cargo build --locked --release --manifest-path native/layout_vs_taffy/Cargo.toml
scripts/performance-lock.sh exclusive taskset -c 12 native/layout_vs_taffy/target/release/layout_vs_taffy
```

Pick an available logical CPU or omit `taskset`. The build has the same Skia prerequisites as `native/emerge_skia`. No display, BEAM or GPU is used for measurement.

## Parent-relative placement

The default comparison still times **layout only**. To check for work pushed past the timer, also run:

```sh
scripts/performance-lock.sh exclusive taskset -c 12 native/layout_vs_taffy/target/release/layout_vs_taffy --output
```

This second run is Emerge-only. It times a retained height edit and undo **after patching through `collect_output`**, including invalidation, layout, paint contexts, composition, projection and packing, but not sealing or rasterization. `plain` uses the original scene. `paint` gives every leaf a solid fill and click action. `feed-scroll` alternates the vertical fraction 0 ↔ 0.5 in a 240 px viewport. `export` separately copies absolute, unscrolled frames into a reserved vector after each collection. It is not included in either timer. Each case discards 12 warmups and takes the median of 100 samples.

Linux x86-64, Ryzen 9 7950X, CPU 12, rustc 1.93.1. Median of three process medians, µs, alternating `909f6867` and relative placement under the exclusive lock. Both used the same runner and `layout-timing` collection entry point. All 13 default workloads passed the exact Taffy `f921168cf` comparisons, including undo.

| Height shift | Layout before → after | Taffy layout | Painted through collection before → after | Reduction through collection |
|---|---:|---:|---:|---:|
| Deep, 8,191 | 663.21 → 5.91 | 42.75 | 4,287.36 → 3,631.84 | 15.3% |
| Balanced, 11,111 | 1,133.28 → 4.71 | 102.42 | 6,721.79 → 5,631.64 | 16.2% |
| Wide, 10,101 | 1,084.06 → 14.85 | 792.79 | 6,334.24 → 5,225.46 | 17.5% |
| Feed, 6,001 | 693.14 → 76.28 | 554.22 | 3,870.78 → 3,282.43 | 15.2% |
| Chips, 1,001 | 110.94 → 66.24 | 78.62 | 618.04 → 573.97 | 7.1% |

| Scene | Plain through collection before → after | Plain export before → after | Painted export before → after |
|---|---:|---:|---:|
| Deep | 1,342.52 → 10.24 | 56.21 → 183.05 | 56.54 → 56.36 |
| Balanced | 2,297.07 → 8.63 | 76.64 → 206.88 | 76.43 → 76.44 |
| Wide | 2,208.88 → 27.35 | 69.83 → 179.99 | 69.63 → 69.73 |
| Feed | 1,405.00 → 187.15 | 41.47 → 124.92 | 41.45 → 41.32 |
| Chips | 219.80 → 175.60 | 6.86 → 6.84 | 6.85 → 6.85 |

**Trade-off:** the first explicit export of a translated, unpainted branch costs more. Its descendants had no world-coordinate readers, so the exporter fills their origins in one parent-first walk. A repeat reuses the result. Painted leaves still require absolute clips and hit coordinates, so the layout win is much larger than the end-to-end win. In a flat chip row most offsets change; the gain there comes from updating each offset without solving the chip.

The 6,001-node feed's first layout was 3,209.58 → 3,107.48 µs, resize 1,116.10 → 1,057.32, isolated edit 0.96 → 0.94 and scroll through collection 4.62 → 4.64. No default cold, resize, isolated edit or chip control regressed by more than 5% in these rounds.

An earlier build added 50–70 ns to some single-rectangle updates. The final queue merges any distinct job reasons to full work, and leaves skip the context and row-basis loads for child placement. A focused check (five alternating process pairs, 2,000 retained samples per case, no interleaved Taffy runs) found feed local edits at 0.61 → 0.57 and 0.69 → 0.67 µs for 100 and 1,000 rows. Deep, balanced and wide resizes were 0.86 → 0.88, 1.33 → 1.32 and 5.76 → 5.76 µs respectively.

The evidence below predates relative placement.

## WrappedRow optimization

Linux x86-64, Ryzen 9 7950X, CPU 12, rustc 1.93.1. Three rounds under the exclusive lock, running separate **baseline → Flow only → Flow + Place** release binaries in each round. Each binary used the same expanded runner and Taffy `f921168cf` (0.16.1). The table shows medians of the three process medians in **µs**, with Taffy from the final variant. All 13 scenes passed exact geometry checks, including undo. Only the layout timer was enabled, not the profiling or test counters.

Baseline is `7d64fc84` plus the timer. Flow streams unweighted offers and avoids a redundant non-fill read in mixed rows. Place additionally uses the settled fit for eligible slots. The reduction compares the final Emerge variant to its own baseline in these rounds, not the earlier measurements below.

| Chips | Transition | Baseline | Flow only | Flow + Place | Reduction | Taffy |
|---:|---|---:|---:|---:|---:|---:|
| 1,000 | First | 542.25 | 444.11 | 425.20 | 21.6% | 130.87 |
| | Resize | 257.00 | 159.02 | 140.94 | 45.2% | 102.71 |
| | Height shift | 132.27 | 133.67 | 116.31 | 12.1% | 79.08 |
| | Height shrink | 59.18 | 59.80 | 41.95 | 29.1% | 78.74 |
| | Resize, same breaks | 181.79 | 83.98 | 65.69 | 63.9% | 103.61 |
| | Resize, one line | 175.49 | 82.25 | 64.57 | 63.2% | 104.21 |
| | Resize, first fills | 258.75 | 226.86 | 209.37 | 19.1% | 104.45 |
| | Resize, last fills | 258.51 | 229.89 | 211.67 | 18.1% | 103.91 |
| 8 | Resize | 2.39 | 1.61 | 1.43 | 40.2% | 1.27 |
| 64 | Resize | 16.27 | 9.99 | 8.78 | 46.0% | 6.65 |
| 4,096 | Resize | 1,060.15 | 653.09 | 585.73 | 44.8% | 444.21 |

Width changes with no chip movement now favor Emerge. When 990 chips move, Emerge still takes **1.37×** Taffy's time; first layout takes **3.25×**. Height edits do not run Flow. The separate Place change reduced the shift from 133.67 to 116.31 µs without skipping child moves.

Feed and nested controls were within 3.5% of baseline. An earlier build with a runtime wrapping flag showed 0.05–0.10 µs increases on some single-rectangle updates. The final slot builder specializes on the layout's existing compile-time wrap flag. A focused rerun (five alternating process pairs, 2,000 retained samples per case) found no repeatable slowdown: 6,001-node feed local 0.99 → 0.97 µs, balanced resize 1.39 → 1.38 µs, deep resize 0.91 → 0.89 µs.

## Original comparison before optimization

Emerge `7d64fc84` plus the timer in this worktree vs Taffy `f921168cf` (0.16.1). Same machine, compiler and CPU as above, same release binary for both engines. Median of three independent process medians, in **µs**. Lower is better. All geometry checks passed.

| Scene | Nodes | Layout | Changed abs / relative | Emerge | Taffy | E/T |
|---|---:|---|---:|---:|---:|---:|
| Feed | 601 | first | 601 / 601 | 330.09 | 255.18 | 1.29 |
| | | resize | 401 / 401 | 110.85 | 105.49 | 1.05 |
| | | local | 1 / 1 | 0.64 | 9.79 | 0.065 |
| | | shift | 597 / 102 | 68.35 | 57.39 | 1.19 |
| Feed | 6,001 | first | 6,001 / 6,001 | 3,293.05 | 2,556.14 | 1.29 |
| | | resize | 4,001 / 4,001 | 1,129.73 | 1,067.53 | 1.06 |
| | | local | 1 / 1 | 0.99 | 88.58 | 0.011 |
| | | shift | 5,997 / 1,002 | 700.50 | 565.50 | 1.24 |
| Chips | 1,001 | first | 1,001 / 1,001 | 545.10 | 131.16 | 4.16 |
| | | resize | 991 / 991 | 255.60 | 101.84 | 2.51 |
| | | shift | 992 / 992 | 131.05 | 78.91 | 1.66 |
| Wide | 10,101 | first | 10,101 / 10,101 | 4,693.42 | 2,819.34 | 1.66 |
| | | resize | 1 / 1 | 6.03 | 776.57 | 0.008 |
| | | shift | 10,002 / 102 | 1,084.97 | 803.51 | 1.35 |
| Balanced | 11,111 | first | 11,111 / 11,111 | 5,298.13 | 8,771.38 | 0.60 |
| | | resize | 1 / 1 | 1.42 | 14.71 | 0.097 |
| | | shift | 10,103 / 23 | 1,143.12 | 107.77 | 10.61 |
| Deep | 8,191 | first | 8,191 / 8,191 | 4,514.26 | 12,311.81 | 0.37 |
| | | resize | 1 / 1 | 0.94 | 1.93 | 0.49 |
| | | shift | 5,467 / 19 | 677.91 | 44.64 | 15.19 |

On the feeds, Emerge took ~29% longer for first layout but only 5–6% longer on width changes. An isolated edit stayed near 1 µs even at 1,000 rows. Changing the same avatar enough to push later rows down reversed the advantage.

Coordinate storage matters most on nested shifts: the deep edit changed 5,467 absolute frames but only 19 parent-relative ones. A consumer needing absolute positions from Taffy would have additional work not timed here. Wrapping is a separate gap: both representations changed 991 rectangles on chip resize, and Emerge took 2.51× as long.

## Timing boundary

- **Emerge:** the `layout-timing` feature measures viewport offers through the last Place pass in `Layers::recompute` (Context, Measure, Flow, Reflow, Place). PaintContext, Compose and Project still run **after** the clock stops so the next update sees the usual retained state. Scheduling done inside layout is included.
- **Taffy:** `TaffyTree::compute_layout` with Flexbox and rounding disabled, as in Taffy's relayout benchmark. The scene uses start alignment and no shrinking. Fill maps to root width 100%, cross-axis stretch or main-axis grow with zero basis.
- Tree creation, decoding, patching, style changes, dirty marking, geometry checks and teardown are outside both timers. No text shaping, painting, input, or pixel readback is timed. These are box placeholders, not actual text or image content.
- Both engines consume the same scene. Before timing a transition, the runner compares **every** `(x, y, width, height)` exactly, including the return to baseline. Taffy stores parent-relative offsets; converting to absolute positions for these checks is untimed. `abs/relative` counts changed rectangles, **not** engine visits.

## Workloads

- **First** uses a fresh tree with empty layout caches each sample. **Resize** alternates viewport widths on a retained tree. **Local** and **shift** alternate the first leaf's height on a retained tree. All roots fill width and fit height, with 100,000 px available vertically.
- **Feed:** 100 or 1,000 padded rows with an avatar, flexible two-line body and badge. Width 960 ↔ 1,280. The 36 px body sets the row height when the avatar changes 32 ↔ 24 (local); 32 ↔ 48 moves later rows (shift).
- **Chips:** 8, 64, 1,000 or 4,096 boxes cycling through widths 60–132 px, padding 8 and gaps 6 on the wrapping row. Width 960 ↔ 1,280 (320 ↔ 640 for 8 chips). First chip height 24 ↔ 40 moves subsequent lines; 24 ↔ 16 changes only that chip.
- **Wrapping controls:** 1,000 chips. `chips-stable` resizes 960 ↔ 961 and `chips-one-line` 120,000 ↔ 128,000; only the host rectangle changes. `chips-fill-first` and `chips-fill-last` replace just that chip's pixel width with fill at 960 ↔ 1,280.
- **Wide, balanced, deep:** alternating columns/rows with 1 px padding and 10 × 10 leaves. Fanout/depth 100/2, 10/4, 2/12 follow `taffy/benches/benches/relayout.rs`. Width 2,000 ↔ 2,500 changes only the root rectangle; the inner containers fit content. First leaf height 10 ↔ 20 moves whole branches. These are matched variants, not a run of Taffy's own benchmark suite.

Each process discards 12 warmups per case and reports median [Q1, Q3] in microseconds over 32 first layouts or 100 retained layouts. Execution order reverses every pair so each engine runs first in both directions. `E/T` is Emerge time divided by Taffy time; less than one favors Emerge.
