# Emerge vs Taffy: box layout only

This standalone binary uses the Emerge worktree and a sibling `../taffy` checkout. It does not add Taffy to the renderer. From Emerge's root:

```sh
scripts/performance-lock.sh shared cargo build --locked --release --manifest-path native/layout_vs_taffy/Cargo.toml
scripts/performance-lock.sh exclusive taskset -c 12 native/layout_vs_taffy/target/release/layout_vs_taffy
```

Pick an available logical CPU or omit `taskset`. The build has the same Skia prerequisites as `native/emerge_skia`. No display, BEAM or GPU is used for measurement.

## Live session layout

The default command measures a detached tree. Add `--live` to measure a session tree pinned to an immutable native declaration version. Both use the same scenes and [layout timer](#timing-boundary). The live runner keeps the native publisher between edits. Decoding, admission, publication, installation and writer reclamation are **outside** the timers. This tests the layout path used by sessions, not actor latency or NIF calls.

```sh
bench=native/layout_vs_taffy/target/release/layout_vs_taffy
scripts/performance-lock.sh exclusive taskset -c 12 "$bench" --live
scripts/performance-lock.sh exclusive taskset -c 12 "$bench" --live --cold-output
scripts/performance-lock.sh exclusive taskset -c 12 "$bench" --live --resize-output
scripts/performance-lock.sh exclusive taskset -c 12 "$bench" --live --output
```

The three Emerge-only controls measure first refresh, retained resize, and height shifts or scrolling through output collection. `plain` uses the benchmark boxes; `paint` gives every leaf a fill and click action. Neither includes sealing or rasterization. `export` separately copies absolute frames into reserved storage.

**Live first layout took 50.3% less time for 1,000 ordinary chips and 52.0% less for 1,000 fills.** Layout reuses the effective declaration within each operation, and the immutable directory now visits only the digits that distinguish keys. This cut [directory page visits](../../plans/versioned-layout.md#work-counts) by 90% on the all-fill case without adding a per-node cache.

Median of seven process medians, **µs**, alternating the [cold WrappedRow baseline](#cold-wrappedrow-layout) and the versioned lookup change under the exclusive lock. Identical `--live` runners, Linux x86-64, Ryzen 9 7950X, CPU 12, rustc 1.93.1. Taffy `f921168cf` times are from the candidate runs. All 23 scenes passed exact frame and undo checks in all 14 processes.

| Live scene | First layout before → after | Taffy first | Resize before → after | Taffy resize |
|---|---:|---:|---:|---:|
| 1,000 ordinary chips | 351.53 → 174.74 | 129.75 | 138.98 → 71.25 | 100.35 |
| 1,000 chips, first fills | 350.48 → 174.89 | 130.22 | 138.14 → 72.65 | 101.13 |
| 1,000 chips, every 8th fills | 357.54 → 177.59 | 130.21 | 149.36 → 78.39 | 103.57 |
| 1,000 chips, half fill | 357.98 → 177.77 | 112.84 | 165.18 → 88.38 | 98.03 |
| 64 fills | 23.62 → 11.02 | 6.43 | 12.07 → 5.63 | 6.10 |
| 1,000 fills | 353.35 → 169.69 | 96.26 | 179.43 → 90.25 | 97.10 |
| 4,096 fills | 1,454.39 → 761.82 | 421.86 | 738.24 → 408.64 | 419.15 |
| Feed, 6,001 nodes | 2,937.26 → 1,670.76 | 2,466.72 | 1,862.18 → 996.73 | 1,031.29 |
| Wide, 10,101 nodes | 3,966.69 → 1,973.93 | 2,718.34 | 11.19 → 6.33 | 776.14 |

Live Emerge went from **14 to 38 of 38 retained updates** faster than Taffy by median. The margins were small on 4,096-fill resize and large-feed resize. On first layout Emerge led on both feeds and all three nested trees, up from two of 23 scenes. Taffy still led on all 18 cold wrapping scenes.

The gains held through collection. For 1,000 fills, first refresh fell from 814.10 to 517.32 µs plain (−36.5%) and 1,232.60 to 821.27 µs painted (−33.4%). Retained resize through collection fell from 341.46 to 208.53 µs plain and 949.40 to 663.07 µs painted. All 69 live collection medians improved. The largest increase in separate frame export was 3.4%.

In [matched detached runs](../../plans/versioned-layout.md#release-results-and-controls), first layout fell from 155.92 to 137.21 µs for 1,000 ordinary chips and 153.38 to 132.57 µs for 1,000 fills. Detached Emerge also led on 38 of 38 retained updates and five of 23 first layouts. The sections below report earlier stages, measured on detached trees.

## Cold WrappedRow layout

First layout of 1,000 fills took **156.08 µs instead of 312.62 µs** (−50.1%). Ordinary chips improved **29.6%**. Emerge still measures and places every chip. Sizing an empty box directly costs less than looking up its intrinsic size, even on a memo hit.

The default benchmark times only layout on detached native trees. To check **first refresh through collection** on the same chips, including mixed widths and all fills:

```sh
scripts/performance-lock.sh exclusive taskset -c 12 native/layout_vs_taffy/target/release/layout_vs_taffy --cold-output
```

This Emerge-only control uploads each fresh tree before timing. `collect` includes invalidation, layout, paint contexts, composition, projection and output packing, not sealing or rasterization. `plain` uses the benchmark boxes; `paint` gives every leaf a fill and click action. `export` separately copies absolute frames into reserved storage. See the [pass timings and work counts](../../plans/cold-wrapped-row.md) for a separate check on versioned session trees.

Median of seven process medians, **µs**, alternating the [dense-fill baseline](#dense-fills-in-wrappedrow) and the cold-layout change under the exclusive lock. Identical runners, Linux x86-64, Ryzen 9 7950X, CPU 12, rustc 1.93.1. Taffy `f921168cf` times are from the candidate runs. All 23 scenes passed exact frame and undo checks in all 14 processes.

| Chips | Fills | First layout before → after | Reduction | Taffy first | Plain first collection before → after | Painted first collection before → after |
|---:|---|---:|---:|---:|---:|---:|
| 1,000 | None | 230.42 → 162.16 | 29.6% | 132.38 | 518.46 → 430.97 | 790.22 → 696.05 |
| 1,000 | First | 229.70 → 158.77 | 30.9% | 132.19 | 515.46 → 432.78 | 795.62 → 694.80 |
| 1,000 | Every 8th | 242.68 → 159.54 | 34.3% | 130.88 | 527.26 → 430.85 | 811.46 → 696.28 |
| 1,000 | Every 4th | 253.81 → 159.64 | 37.1% | 127.49 | 539.29 → 429.62 | 822.90 → 695.49 |
| 1,000 | Every 2nd | 274.40 → 158.69 | 42.2% | 113.91 | 560.02 → 429.54 | 844.67 → 695.37 |
| 64 | All | 21.23 → 10.59 | 50.1% | 6.27 | 39.79 → 28.53 | 57.71 → 45.81 |
| 1,000 | All | 312.62 → 156.08 | 50.1% | 96.84 | 594.86 → 425.80 | 874.99 → 692.25 |
| 4,096 | All | 1,475.36 → 825.03 | 44.1% | 423.52 | 2,813.80 → 2,127.28 | 4,143.03 → 3,365.78 |

For 1,000 fills, first refresh through collection improved **28.4% plain and 20.9% painted**. Absolute export took 6.93 and 6.95 µs respectively. On first layout Emerge led on both feeds and all three nested trees. Taffy still led on every cold wrapping scene.

Emerge had lower medians than Taffy on **all 38 retained updates**. Resizing 1,000 ordinary chips took 64.50 µs vs 102.17; resizing 1,000 fills took 79.44 vs 98.55. All layout and collection medians improved against the dense-fill baseline. No frame-export median changed by more than 1%. Results below predate this change.

## Dense fills in WrappedRow

Resizing 1,000 fills took **98.23 µs**, down from **229.60 µs** (−57.2%). Taffy took 98.82 µs. That's effectively a tie: the two engines traded places across runs. Emerge still places every changed box, but [only the row runs Flow and Reflow](../../plans/dense-fill-wrapped-row.md#work-counts) when the assigned widths are final and the leaves' fixed heights are clean.

The default command measures layout only. To time the same width changes through output collection in Emerge:

```sh
scripts/performance-lock.sh exclusive taskset -c 12 native/layout_vs_taffy/target/release/layout_vs_taffy --resize-output
```

This mode alternates the two viewport widths on a retained tree. `collect` includes layout, paint contexts, composition, projection and output packing, not sealing or rasterization. `plain` uses the benchmark boxes; `paint` gives every leaf a fill and click action. `export` separately copies absolute frames into reserved storage and checks undo. All cases discard 12 warmups, then take 32 first-layout or 100 retained samples.

Median of seven process medians, **µs**, alternating `a51415d4` and the dense-fill change with identical expanded runners under the exclusive lock. Linux x86-64, Ryzen 9 7950X, CPU 12, rustc 1.93.1. Taffy `f921168cf` times are from the candidate runs. All 23 scenes passed exact frame and undo checks in all 14 runs.

| Chips | Fills | First layout before → after | Resize before → after | Reduction | Taffy resize | Plain collection before → after | Painted collection before → after |
|---:|---|---:|---:|---:|---:|---:|---:|
| 1,000 | Every 8th | 253.82 → 241.88 | 116.70 → 99.14 | 15.0% | 105.45 | 225.56 → 209.11 | 626.63 → 621.36 |
| 1,000 | Every 4th | 266.08 → 253.65 | 134.53 → 101.64 | 24.4% | 106.72 | 244.91 → 211.73 | 648.25 → 629.10 |
| 1,000 | Every 2nd | 290.27 → 274.51 | 166.17 → 100.46 | 39.5% | 99.52 | 276.49 → 211.44 | 670.21 → 618.55 |
| 64 | All | 22.59 → 20.95 | 15.07 → 6.71 | 55.5% | 6.15 | 22.33 → 14.01 | 48.14 → 40.41 |
| 1,000 | All | 339.69 → 314.00 | 229.60 → 98.23 | 57.2% | 98.82 | 342.52 → 210.30 | 737.90 → 617.72 |
| 4,096 | All | 1,575.61 → 1,471.31 | 949.40 → 405.03 | 57.3% | 426.48 | 1,415.31 → 867.54 | 3,046.88 → 2,565.18 |

For 1,000 fills the improvement through collection was **38.6% plain and 16.3% painted**. Absolute export stayed at 6.99 µs in both cases. Unweighted resize took 95.63 µs instead of 96.39, and one fill at either end or the middle took 95.64–95.87 instead of 97.01–97.19. Those single-fill rows took 2.0–2.8% longer through painted collection. No control median regressed over 5%.

Emerge had lower medians in **36 of 38 retained comparisons**. Taffy led on 64 fills and on half of 1,000 chips filling. At this stage first layout favored Taffy on all wrapping workloads, notably 97.92 vs 314.00 µs on 1,000 fills. Emerge led on both cold feeds and all three cold nested trees. The results below predate this change.

## Sparse fills in WrappedRow

A single fill used to send every line through share allocation. On 1,000 chips, resizing with a fill at the first, middle or last position took **97–98 µs**, down from 160–164. Taffy took 103–104 µs. The [work counts and correctness checks](../../plans/sparse-fill-wrapped-row.md) distinguish the reduction in repeated width reads from the child placements that are still necessary.

Median of seven process medians, **µs**, alternating the [cold-layout baseline](#first-layout-after-relative-placement) and sparse-fill change with the same expanded runner under the exclusive lock. Linux x86-64, Ryzen 9 7950X, CPU 12, rustc 1.93.1. Taffy `f921168cf` times are from the candidate runs. All 19 scenes passed exact geometry and undo checks.

| 1,000 chips | First before → after | Resize before → after | Resize reduction | Taffy resize | Painted through collection before → after |
|---|---:|---:|---:|---:|---:|
| First fills | 299.63 → 235.81 | 160.12 → 97.56 | 39.1% | 103.33 | 674.09 → 608.62 |
| Middle fills | 301.56 → 235.31 | 161.72 → 97.06 | 40.0% | 103.19 | 677.18 → 609.41 |
| Last fills | 303.30 → 235.60 | 163.70 → 97.89 | 40.2% | 103.65 | 676.55 → 609.34 |
| Adjacent pair | 301.60 → 235.85 | 162.24 → 97.16 | 40.1% | 103.67 | 678.51 → 610.39 |
| Every 64th | 302.03 → 237.89 | 162.68 → 100.26 | 38.4% | 103.82 | 678.56 → 611.25 |
| Every 8th | 310.66 → 250.26 | 175.69 → 116.74 | 33.6% | 105.89 | 690.65 → 635.72 |
| One long line, first fills | 295.47 → 232.14 | 153.11 → 91.63 | 40.2% | 105.62 | 660.86 → 609.09 |
| One long line, all fill | 359.54 → 338.62 | 253.14 → 229.37 | 9.4% | 97.58 | 765.97 → 738.21 |

For one fill at either end or the middle, time through collection fell 24.5–25.7% on plain trees and 9.7–10.0% on painted trees. Frame export stayed around 7 µs. Without fills, 1,000-chip resize went from 93.36 to 97.26 µs (+4.2%), still below Taffy's 102.99 µs.

Emerge took less time on **30 of 34 retained updates** in these rounds. Taffy still leads on cold wrapping and the two densest resize cases. The other two retained differences were small: 8-chip height shift (1.17 vs 1.15 µs) and 6,001-node feed resize (1,056.90 vs 1,054.27 µs). The comparisons below predate sparse-fill streaming.

## First layout after relative placement

The default command above still measures only layout. To check a fresh tree **through output collection** as well, run:

```sh
scripts/performance-lock.sh exclusive taskset -c 12 native/layout_vs_taffy/target/release/layout_vs_taffy --cold-output
```

This Emerge-only control builds and uploads a new tree outside each timer. `collect` measures the first refresh from invalidation through packing, including layout, paint contexts, composition and projection. Sealing and rasterization are excluded. `export` separately copies absolute frames into reserved storage. `plain` uses the benchmark boxes; `paint` gives every leaf a fill and click action. Both discard 12 warmups and take 32 samples.

Linux x86-64, Ryzen 9 7950X, CPU 12, rustc 1.93.1. Median of three process medians in **µs** under the exclusive lock, reversing baseline/candidate order each round. Both used the same runner, comparing `6985922a` against the [cold layout changes](../../plans/cold-layout.md). Taffy `f921168cf` times are from the candidate runs. All 13 workloads passed exact geometry checks, including undo.

| Scene (nodes) | Layout before → after | Reduction | Taffy layout | Painted through collection before → after |
|---|---:|---:|---:|---:|
| Feed (601) | 316.17 → 212.23 | 32.9% | 246.14 | — |
| Feed (6,001) | 3,177.75 → 2,075.79 | 34.7% | 2,488.68 | 6,776.82 → 5,653.73 |
| Wide (10,101) | 4,456.23 → 2,458.82 | 44.8% | 2,813.82 | 11,299.10 → 9,264.01 |
| Balanced (11,111) | 5,082.99 → 2,960.60 | 41.8% | 8,792.26 | 12,679.22 → 10,475.97 |
| Deep (8,191) | 4,345.53 → 2,837.83 | 34.7% | 12,305.43 | 10,198.61 → 8,687.97 |
| Chips (9) | 4.24 → 2.56 | 39.6% | 1.55 | — |
| Chips (65) | 26.91 → 15.62 | 42.0% | 8.51 | — |
| Chips (1,001) | 410.04 → 233.35 | 43.1% | 132.49 | 975.53 → 791.25 |
| Chips (4,097) | 1,865.34 → 1,146.98 | 38.5% | 558.58 | — |
| Chips, same breaks (1,001) | 409.50 → 233.44 | 43.0% | 132.32 | — |
| Chips, one line (1,001) | 407.02 → 231.15 | 43.2% | 132.84 | — |
| Chips, first fills (1,001) | 478.99 → 299.83 | 37.4% | 133.68 | — |
| Chips, last fills (1,001) | 480.11 → 303.10 | 36.9% | 132.75 | — |

Emerge now takes less time than Taffy for first layout on both feeds and all three nested trees. Taffy still leads on cold wrapping: 1,000 ordinary chips take Emerge 1.76× as long. First refresh through collection improved 14.8–18.9% on painted trees and 17.3–25.5% on plain trees. Median export times changed by at most 1.5%.

Emerge took less time on **24 of 28 retained updates**. Resizing 1,000 chips took 93.19 µs vs Taffy's 103.19. With one fill at either end it took 160.05–163.23 vs 102.88–102.99. On the 6,001-node feed, resize was 1,053.60 vs 1,031.08, local edit 0.90 vs 86.76 and shift 76.03 vs 559.22. Neither retained layout nor collection regressed by more than 2% against `6985922a` in these rounds. The comparisons below predate the cold layout changes.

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
- **Wrapping controls:** 1,000 chips. `chips-stable` resizes 960 ↔ 961 and `chips-one-line` 120,000 ↔ 128,000; only the host rectangle changes.
- **Mixed widths:** 1,000 chips, 960 ↔ 1,280 unless noted. `chips-fill-first`, `-middle`, `-last` and `-pair` replace pixel widths at zero-based indices 0, 500, 999 and 500–501 respectively. `-spaced` and `-dense` start at 0 and repeat every 64 or 8 chips. `-quarter` and `-half` repeat every 4 or 2 chips at 961 ↔ 1,279 and 960 ↔ 1,282 respectively. These nearby widths keep both engines' `f32` geometry identical without tolerances. `-line` puts a single fill at index 0 at 120,000 ↔ 128,000.
- **All fills:** `chips-fill-all-64`, `chips-fill-all` and `chips-fill-all-4096` keep 64, 1,000 or 4,096 fills on one line. Each gets exactly 32 ↔ 64 px after padding and gaps (38,010 ↔ 70,010 for 1,000).
- **Wide, balanced, deep:** alternating columns/rows with 1 px padding and 10 × 10 leaves. Fanout/depth 100/2, 10/4, 2/12 follow `taffy/benches/benches/relayout.rs`. Width 2,000 ↔ 2,500 changes only the root rectangle; the inner containers fit content. First leaf height 10 ↔ 20 moves whole branches. These are matched variants, not a run of Taffy's own benchmark suite.

Each process discards 12 warmups per case and reports median [Q1, Q3] in microseconds over 32 first layouts or 100 retained layouts. Execution order reverses every pair so each engine runs first in both directions. `E/T` is Emerge time divided by Taffy time; less than one favors Emerge.
