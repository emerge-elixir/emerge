# Cold WrappedRow layout

**Baseline:** [dense-fill layout](dense-fill-wrapped-row.md), source `4a10d25f04a369797a97ec08632a08991e03f528` after `a51415d4`. The target was at least 25% less first-layout time for 1,000 fills, a gain on ordinary rows and improvements through plain and painted output collection. Check unrelated regressions over 5% separately. With the same expanded `--cold-output` runner, the baseline and candidate identifiers are `9104236fb935db8308350dd3589b7a18d4b1673d` and `d450ba74736b70e755e7a84445b245bb051c13b7` (local native diffs, not commits).

## What changed

On the first layout of 1,000 fills, the small-box memo scored **999 hits and one miss**. But building and hashing the key cost more than resolving an empty box's padding and lengths. Unlike a retained resize, the first offer has no settled width or fit to reuse.

- [Measure](../native/emerge_skia/src/tree/layers.rs) resolves empty plain boxes from zero content with the same outer-size calculation used after a shape measurement. Keep the two-pixel shortcut and the memo for nonempty boxes. A new unturned leaf with definite width, pixel height and no authored line floor can bind the same local and occupied demand. Shapes with their own intrinsic work still run it, including glyph and editor measurements.
- [Flow](../native/emerge_skia/src/tree/shapes/linear.rs) passes the effective width policy to the line and slot calculations rather than fetching it for each use. A fill's assigned width already includes the allocator's bounds and content. Non-fill charges, including turned extents, do not become local width constraints. [Independent heights](../native/emerge_skia/src/tree/layers/constrained.rs) require no child attribute lookup. Still apply constrained row charges and the content Column's special width rules.
- Context reads the effective declaration and inherited spacing and alignment once. [Motion](../native/emerge_skia/src/tree/motion.rs) keeps the common empty checks inline without inlining both map lookups. A distributed sample still wins over an ordinary track, which still wins over the selected declaration.
- Skip duplicate requests for an already queued break reader, first placement or paint context. A warm parent, a former Nearby root or an unscheduled paint reader can still need that job. The [queue](../native/emerge_skia/src/tree/queue.rs) keeps sibling pops separate from the search for the next depth. No changes to layout order, upload, wire format, NIF APIs, storage or workspace prices.

## Work counts

Across eight fresh-tree probes, each of Context, Measure, Flow, Reflow, Place and PaintContext still visited **every occurrence once**. For 1,000 chips both builds ran 1,001 placement solves, offered 1,000 edges and published 1,000 widths. All clean repeats ran no jobs, all resizes undid exactly, and `Layers::base_bytes` for 11,111 keys, 11,111 owners and eight mounts stayed at 11,229,824 unrounded / 16,609,280 funded bytes in tests.

| Fills among 1,000 chips | Preferred reads | Split lines | Memo lookups | Enqueue requests during Flow | During Place |
|---|---:|---:|---:|---:|---:|
| None | 1,000 | 0 | 0 → 0 | 114 → 0 | 2,001 → 0 |
| First | 999 | 1 | 1 → 0 | 114 → 0 | 2,001 → 0 |
| Every 8th | 875 | 101 | 125 → 0 | 101 → 0 | 2,001 → 0 |
| Every 4th | 750 | 87 | 250 → 0 | 86 → 0 | 2,001 → 0 |
| Every 2nd | 500 | 60 | 500 → 0 | 59 → 0 | 2,001 → 0 |
| All | 0 | 1 | 1,000 → 0 | 0 → 0 | 2,001 → 0 |

## Pass timings

Separate release probes, µs, 41 fresh samples after ten warmups. Each pass has its own median; do not sum them. The [matched comparison](../native/layout_vs_taffy/README.md#cold-wrappedrow-layout) runs without pass probes.

| Fills among 1,000 chips | Context | Measure | Flow | Reflow | Place |
|---|---:|---:|---:|---:|---:|
| None | 36.87 → 23.74 | 34.96 → 26.97 | 59.42 → 35.71 | 33.78 → 29.37 | 64.45 → 46.04 |
| Every 8th | 36.81 → 23.75 | 47.45 → 27.21 | 60.14 → 36.53 | 33.77 → 29.56 | 64.41 → 46.03 |
| Every 2nd | 36.75 → 24.17 | 83.85 → 27.93 | 59.83 → 35.50 | 33.56 → 29.41 | 64.79 → 45.80 |
| All | 36.80 → 24.00 | 130.32 → 29.58 | 56.27 → 33.46 | 33.69 → 29.47 | 63.35 → 45.61 |

A separate session probe installed the same native wire via `Publisher` into `Tree::for_session` **before** timing. It checked the first frames against Taffy too. Unlike the standalone benchmark's detached trees, the live tree resolves versioned declarations. First layout improved from 527 to 373 µs for 1,000 ordinary chips and 661 to 366 µs for all fills. This is a diagnostic pair, not part of the detached comparison. In the live all-fill case Reflow and Place alone still took 82 and 115 µs, versus 29 and 46 detached. The [versioned layout follow-up](versioned-layout.md) profiles those reads and adds a reproducible `--live` comparison.

## Release results and controls

First layout improved **50.1%** on 1,000 fills (312.62 → 156.08 µs) and **29.6%** on ordinary chips (230.42 → 162.16 µs). The all-fill gain persisted through plain collection (594.86 → 425.80 µs) and painted collection (874.99 → 692.25 µs). Taffy still led cold wrapping but Emerge led all 38 retained comparisons. Resizing 1,000 fills improved from 99.58 to 79.44 µs, versus 98.55 for Taffy. Through collection the same resize improved 13.5% plain and 7.3% painted.

One run slowed markedly for **both** engines partway through: on all-fill resize the first candidate process measured 140.62 µs for Emerge and 173.89 for Taffy. The other six Emerge processes measured 79.16–80.21. Keep all seven alternating pairs. All 23 cold and 38 retained layout medians improved, as did all 34 cold, 24 resize and 11 shift/scroll collection medians. The largest export increase was 0.6% on the painted wide tree. Seven focused control pairs without interleaved Taffy (32 warmups, 2,000 samples) measured isolated edits at 0.57 → 0.46 and 0.70 → 0.54 µs for 100 and 1,000 feed rows. Deep, balanced and wide resize took 0.89 → 0.71, 1.31 → 1.03 and 5.51 → 4.30 µs respectively.

## Correctness

[Cold comparisons](../native/emerge_skia/src/tree/tests/cold_layout.rs) force incremental mount notifications, exhaustive intrinsic measurement and general line allocation. They check pass traces, retained contexts, demands, offers, widths, fits, placements, sites and absolute frames. Empty Rows, Columns, Els and Empty nodes exercise padding, caps, formulas, line floors, fractional scales, turns and signed gaps against fresh pixels and local hits. Published trees must render the same pixels. Existing tests cover independent measurement, prose, Nearby, rejected output handoff, exit ghosts without input and [allocation-free](../native/emerge_skia/src/tree/tests/allocations.rs) first layout, resize and undo.

Both native configurations passed (1,241 tests, 9 ignored each), as did Clippy with warnings denied and both format checks. One headless run timed out waiting 100 ms for a raw button press in `BoundedFillTest` after the pixel assertion passed. Both axis cases passed three isolated runs. The full rerun with the original seed `699318` passed all 1,718 tests, 49 excluded, without changing code or timeouts.
