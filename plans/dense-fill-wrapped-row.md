# Dense-fill WrappedRow

**Implemented against `a51415d4`**, after [sparse-fill streaming](sparse-fill-wrapped-row.md). The target was at least 25% less retained layout time for 1,000 fills, a gain through plain and painted collection, and investigation of unrelated slowdowns over 5%. See the [matched release measurements](../native/layout_vs_taffy/README.md#dense-fills-in-wrappedrow). With the same expanded runner the baseline and candidate source hashes were `91cd0327dea7c61a3e3341ab0cf80eaaed72ed07` and `4a10d25f04a369797a97ec08632a08991e03f528` (local identifiers, not commits).

## What changed

A whole line of fills already needed just **one split**. But every width change still scheduled another Flow and Reflow for each child, before solving the child's box again in Place.

- [WrappedRow](../native/emerge_skia/src/tree/shapes/linear.rs) still groups by the local minimum. If the line has no positive minimum, bound or formula, the normalized share is the final offer. Publish it without reconstructing the slot and reading the minimum again. Bounded lines, extreme weight normalization and independent measurement keep the [shared allocator](../native/emerge_skia/src/tree/shapes/fill.rs).
- [Flow](../native/emerge_skia/src/tree/layers.rs) can settle a changed assignment for a clean, unturned fill leaf with a literal height. Keep the final outer width and padded inner width, invalidate mismatched constrained results, and update the local and occupied fit widths. Row needs placement; WrappedRow needs Reflow even if the new width also changed a break. First offers, competing Flow or Reflow work, ordinary children, prose sites, turns and motion-dependent sizing keep the general solve.
- Place still visits **every changed box**. A resize reads the final parent-relative offset, installs the width, and uses the same exit, scroll, world-coordinate and paint notifications as a full solve. A queued resize or full solve already consumes a subsequent offset change. Other placement reasons force a full solve, as does a Nearby attachment that can read the host size. Width and placement offers update their retained slots without a second lookup. Unchanged inline and occupied offers still compare the paragraph site.
- No new retained map, per-child scratch, protocol or public API. The new job uses the existing queue entry. The test build's `Layers::base_bytes` at 11,111 keys, 11,111 owners and eight mounts stayed at 11,229,824 unrounded / 16,609,280 funded bytes.

## Work counts

Untimed retained resizes in both directions. Flow and Reflow had identical counts in each case. The split count is shown at the narrow / wide viewport. Each side published one offer per child and visited the same number of Place and PaintContext jobs. The control with no fills still ran 991 Place jobs (one solve, 990 moves).

| Fills among 1,000 chips | Line measurements | Split lines | Flow jobs and Reflow jobs, each | Final Place: solve / resize / move |
|---|---:|---:|---:|---:|
| First | 1,001 → 1,000 | 1 / 1 | 2 → 1 | 1 / 1 / 999 |
| Every 64th | 1,016 → 1,000 | 16 / 16 | 17 → 1 | 1 / 16 / 984 |
| Every 8th | 1,125 → 1,000 | 101 / 74 | 124 → 1 | 1 / 123 / 877 |
| Every 4th | 1,250 → 1,000 | 87 / 64 | 251 → 1 | 1 / 250 / 750 |
| Every 2nd | 1,500 → 1,000 | 60 / 45 | 501 → 1 | 1 / 500 / 500 |
| All | 2,000 → 1,000 | 1 / 1 | 1,001 → 1 | 1 / 1,000 / 0 |

Two of the 125 fills in the one-in-eight case kept their width but moved. All 18 directional probes (including 64 and 4,096 fills) recovered the original frames on undo, and every clean repeat ran zero jobs.

## Pass timings and controls

Separate release instrumentation, median µs over 200 alternating resizes after 16 warmups. These probe builds time each pass; use the [seven paired runs](../native/layout_vs_taffy/README.md#dense-fills-in-wrappedrow) without these probes for total times, not sums of pass medians.

| Fills among 1,000 chips | Flow | Reflow | Place |
|---|---:|---:|---:|
| None | 40.30 → 40.50 | 7.45 → 7.38 | 47.12 → 45.64 |
| Every 8th | 50.32 → 43.09 | 13.46 → 7.38 | 50.99 → 46.97 |
| Every 4th | 57.55 → 43.82 | 19.70 → 7.42 | 55.13 → 47.47 |
| Every 2nd | 70.66 → 43.51 | 31.65 → 7.34 | 62.04 → 48.07 |
| All | 95.99 → 41.84 | 55.72 → 7.16 | 76.00 → 49.15 |

The 1,000-fill case went from 229.60 to 98.23 µs for layout, 342.52 to 210.30 µs through plain collection and 737.90 to 617.72 µs through painted collection. Taffy took 98.82 µs for layout. Emerge was faster in four of the seven processes; this is not a decisive lead. All rounds are included. Cold all-fill layout still took 3.2× as long as Taffy at this point: the first offers cannot reuse a settled leaf fit. The [cold WrappedRow follow-up](cold-wrapped-row.md) measures that path separately.

No layout, collection or export median regressed by more than 5%. The largest layout increase was 0.3% on one unweighted line; the largest collection increase was 3.1% on a painted balanced-tree height shift. Seven focused control pairs (32 warmups, 2,000 retained samples, no interleaved Taffy) measured isolated edits at 0.57 → 0.59 and 0.66 → 0.68 µs for 100 and 1,000 feed rows. Deep, balanced and wide resize took 0.86 → 0.87, 1.34 → 1.28 and 5.89 → 5.49 µs respectively.

## Checks

[Forced-general comparisons](../native/emerge_skia/src/tree/tests/wrapped_width/stream.rs) check retained offers, widths, fits, placements, sites and absolute frames. They include changed line breaks, simultaneous height and padding edits, fractional scaling, turns, nested and Nearby children, bounded shares, formulas and fixed-height prose. A rejected weight edit keeps the old pixels and hit coordinates until a successful handoff. A [departing wrapped row](../native/emerge_skia/src/tree/tests/motion/exit/shares.rs) retains the displayed shares rather than a later prepared width, with no hits on the ghost or either child. The [heap gate](../native/emerge_skia/src/tree/tests/allocations.rs) covers first layout, changing lines and undo with all, half and one in 64 fills.

Native tests passed with and without `layout-timing` (1,240 passed, 9 ignored each), including the zero-heap check. Headless ExUnit passed 1,718 tests with 49 excluded. Both crates passed Clippy with warnings denied and the formatting checks.
