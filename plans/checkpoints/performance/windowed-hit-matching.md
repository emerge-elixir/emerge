# Seeking inside sealed hit windows

[Rollout and open gates](../../windowed-hit-matching.md) · [Packed-row differential tests](../../../native/emerge_skia/src/tree/paint/recording/local/member_tests.rs) · [Wire fixture](../../../native/emerge_skia/src/tree/tests/scrolling/window_lookup.rs)

**Decision:** seek only above one 32-member leaf. The first multi-page wire control (64 visible rows, some passive) halves back-hit time. This is a conservative structural cutoff, not a claim that 33 is the optimal crossover. Six-row windows still scan. No change to which rows are stored, the general matcher, callbacks, EMRG or quotas.

## Proof and price

During the existing page write, certify the emitted sequence, not child ordinals. With the installed vertical shift, starts must be finite and strictly increasing. Subtract the previous start from each start exactly as the final hit test does: the result must be at least the previous positive finite height. Subtract the start two back too: that result must **exceed** its height. Otherwise rounding can let three rows touch. Monotonic subtraction then excludes every earlier row. A changed shift without a fresh proof, an outer vertical translation, or failed certification means reverse scan.

Each fork stores the right side's first start instead of an ordinal. Descend once, partition the leaf, then test the last eligible row and, on a miss, its predecessor (possibly the right edge of a previous subtree). `Member::hit` still checks the mask, rectangle and exact local coordinates. On 64-bit hosts the remaining four bytes hold an independent capture discriminator. Use it only for strictly increasing tokens; reordered or repeated keys scan. It never grants a hit: compare the full installed attachment including generation, and check visibility even on off-shape capture. Ordinary arrays keep ordinal splits.

- x86-64 `Window`: **936 → 936 B**. Member: **48 B** with or without the three action bytes. Sharing just the rule would not shrink a page. No compression or general clip compiler shipped.
- Same page counts, no second index or scratch vector. The reservation test compares actual fork credits against ordinal pages for one/five readers at 0/80% headroom. The glibc heap test seals, pins, queries and releases five 512-member windows without allocating. The wire differential checks selected writes, row reads, hits and pixels against exhaustive rendering over jumps and reorder, then queries old scenes again.
- Synthetic checks cover 1 through 20,000 members including both sides of page splits, adjacent floats, gaps, action changes, reversed keys, collapsed starts, a three-way rounded edge and capture generation mismatch. The direct search is compared with `rfind` over the same pages and bounded to two exact probes.

## Paired release results

Linux x86-64, Ryzen 9 7950X, CPU 3, rustc 1.93.1, locked release test binaries, default features, same local GL Skia. Baseline `41a2acbc` with the timing fixture registered versus that revision with the working-tree changes in `tree/paint/{pages.rs,recording.rs,recording/local.rs}` and tests. Alternate process order for 31 pairs. Each cell is **baseline p50/p95 → candidate p50/p95** across process averages, rounded to ns. These are warm `HitFrame` calls, not end-to-end event times. Each process times 10,000 calls per sample and 40 alternating refresh/seal jumps. Rows alternate 3/5 px with variable widths, every 37th row starting at index 13 passive. Visible counts are nominal, before filtering.

| Document / visible | Front | Middle | Back | Side miss | Back capture | Jump, ns |
|---|---|---|---|---|---|---|
| 256 / 6 | 103/106 → 104/108 | 106/109 → 109/111 | 112/116 → 114/118 | 100/102 → 103/108 | 39/40 → 39/40 | 2807/2997 → 2819/3090 |
| 256 / 32 | 107/113 → 108/112 | 137/151 → 138/145 | 174/180 → 175/183 | 162/172 → 163/167 | 92/96 → 93/97 | 6013/6383 → 6065/6423 |
| 256 / 64 | 110/117 → 105/108 | 180/191 → 105/108 | 252/262 → 125/128 | 238/251 → 114/119 | 164/172 → 37/40 | 9720/10348 → 9671/10033 |
| 256 / 128 | 113/122 → 108/112 | 261/271 → 128/132 | 407/424 → 128/134 | 392/418 → 119/124 | 289/306 → 41/43 | 16154/18452 → 15789/16430 |
| 20k / 6 | 105/108 → 105/108 | 108/112 → 110/113 | 113/121 → 115/117 | 102/105 → 104/108 | 39/40 → 38/40 | 2359/2522 → 2431/2593 |
| 20k / 512 | 119/123 → 116/121 | 741/759 → 134/140 | 1369/1420 → 134/140 | 1320/1409 → 126/134 | 1098/1162 → 46/52 | 31788/34203 → 31009/32577 |

The 512-row gap miss was 1360/1442 → 127/135 ns. The gap sample at y=54 is outside six-row viewports, **not** a member miss. An earlier two-key version regressed the 512-row front median 114 → 129 ns. Inlining the exact test and replacing the two-item iterator with explicit last/predecessor checks removed that regression. The final version also keeps the original slice-copy fill for non-member arrays.

## Normal-limit control and limitations

Separate 31-pair release runs on the labeled control below, same CPU and process alternation. Time in ms except jump. Sparse and jump are percentiles of per-process medians over 100 updates. The full sweep advances by 176 px with the first scene pinned. The earlier generic iterator fill for unrelated arrays had a noisy sweep p95 increase (80.76 → 89.90 ms); it was dropped and that increase did not repeat.

| Operation | Baseline p50/p95 | Candidate p50/p95 |
|---|---:|---:|
| Accept | 141.39/145.69 | 141.19/144.76 |
| First refresh and seal | 190.04/197.84 | 189.01/196.35 |
| Sparse listener edit | 1.033/1.037 | 1.020/1.025 |
| End jump (µs) | 18.24/19.26 | 18.03/18.68 |
| Sweep and return | 73.82/76.17 | 73.65/75.27 |

Public [clickable rows](clickable-rows-memory.md) upload SHA-256 `cde3a89ab951cb771ce800cb068e05e5cda9585438bd967eab1e3f05c8061874`, 20k rows, 60,001 elements. Identical native baseline/candidate document credits (current/peak) 40,358,520 / 92,874,630 B, workspace 491,453,674 B, idle member payload 12,288 B. The `bench-diagnostics` release NIF delivered the first frame and both edits. The registry stayed shared (3,260,352 B); member pages accounted for 13,968 B. First-frame floor 11,347,069 B. Replacement floor 2 × 5,184,216 layout + 2,760,050 writer + 3,260,352 registry = **16,388,834 B (15.63 MiB)**. The historical 14.69 MiB measurement used smaller mount fields. Process peak above started RSS was 533.11 MiB (541.92 MiB with the earlier iterator fill), including non-listener memory.

**Inconclusive for the 20 MiB peak** (expected diagnostic exit 2). The floor excludes some shared fields, allocator slack and transient overlap. No claim about the separate [mixed Field Notes fixture](field-notes-memory.md), which was not remeasured. General geometry compilation, fixed-pitch storage compression and full gesture timing remain outside this slice.

## Reproduction

Recorded SHA-256 prefixes: baseline executable `80e2c2c68e798b76`, candidate `719a89dbfe38861c`, candidate wire-fixture source `48c290cb24aab37d`, `pages.rs` `e07d716d09c4d417`, `recording.rs` `ea4dd346fdc8a33c`, `recording/local.rs` `e40b9d90c05d3f9b`.

Build `cargo test --locked --release --lib --no-run` in `native/emerge_skia` and save the executable for each side. In a clean baseline checkout copy only the `document`, `frame` and ignored `profile_window_lookup` fixture (including `use super::*`) into the same test module, and register it in `tests/scrolling.rs`. Run the saved binaries alternately with `taskset -c 3 "$bin" --ignored profile_window_lookup --nocapture --test-threads=1`. `WINDOW` columns: document, nominal visible, front, middle, back, gap, side, capture, jump, window bytes.

For the labeled control generate the upload from the repository root with `MIX_ENV=test ROWS_PROFILE=content_edit_wires WIRE_PATH=/tmp/rows.emrg mix run --no-compile bench/clickable_rows_memory.exs`. Run `ROWS_WIRE=/tmp/rows.emrg ROWS_HIT_EDITS=1 taskset -c 3 "$bin" --ignored profile_retained_measurements --nocapture --test-threads=1`; use `ROWS_SWEEP=1` **instead of** the edit flag in a separate process (both sequences start at scroll serial 1). For the memory probe use the [normal-limit diagnostic instructions](clickable-rows-memory.md#normal-limit-combined-listener-check).
