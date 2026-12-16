# Reduce repeated width work in WrappedRow

**Implemented on `bench/layout-vs-taffy`.** See the [alternating release measurements](../native/layout_vs_taffy/README.md#wrappedrow-optimization). No line cache, new retained layout state or changes to paragraph wrapping, WrappedColumn packing, coordinate storage or rendering.

## Outcome

- The 1,000-chip row met all three targets: **542 → 425 µs first**, **257 → 141 µs resize**, **132 → 116 µs height shift**. The mixed, small, feed and nested controls showed no repeatable regression over 5%.
- Ordinary unweighted WrappedRows now stream one `line_measure` and one `assign_width` per child. A single short-circuiting scan checks effective width weights before publishing any offer. Independent measurement and weighted rows keep the general solver. The mixed-row control exposed a small cost for a late fill, so the slot builder now avoids reading preferred content that a non-fill would immediately discard. The wrap flag is a compile-time parameter, including for plain rows.
- Reprofiling after streaming, before changing Place, showed **42 µs** in Flow on resize, down from 138 µs. The height shift still spent **121 µs** in Place, **55 µs** in the host. The separate placement shortcut reuses the settled fit only for definite widths without box projection or height weights. All slots still go through zones, advancement and placement edges.
- [Differential tests](../native/emerge_skia/src/tree/tests/wrapped_width/stream.rs) compare offers, fits, placements and frames to the forced general path. At 960 px the 1,000-chip case now makes **1,000 width reads, 1,000 assignments and zero split attempts**. The first layout and repeated resizes after reservation make [zero heap calls](../native/emerge_skia/src/tree/tests/allocations.rs). Width-only changes still reuse shaped text, and [departing rows](../native/emerge_skia/src/tree/tests/motion/exit/spacing.rs) keep their visible geometry without restoring input.

## Baseline evidence

[Layout-only comparison](../native/layout_vs_taffy/README.md) at `7d64fc84` plus the timer, against Taffy `f921168cf`: 1,000 chips, widths 60–132 px, height 24, padding 8 and gaps 6. Emerge / Taffy medians in µs: **545 / 131 first**, **256 / 102 resize**, **131 / 79 height shift**. Taffy is a reference for the shared box cases, not the specification for fill or alignment.

A separate disposable release build timed each `Layers::drain` and counted jobs inside the same layout boundary. CPU 12, 16 warmups, 48 fresh or 160 retained samples, median of three process medians, rounded µs. Use this breakdown for attribution only; instrumentation changes totals. Jobs include the host.

| Transition | Context | Measure | Flow | Reflow | Place | Flow / Place jobs |
|---|---:|---:|---:|---:|---:|---:|
| First at 960 | 102 | 116 | 182 | 69 | 113 | 1,001 / 1,001 |
| 960 ↔ 1,280, 990 chips move | 0 | 0 | 138 | 6 | 112 | 1 / 991 |
| 960 ↔ 961, no chip moves | 0 | 0 | 136 | 6 | 39 | 1 / 1 |
| First chip height 24 ↔ 40 | 0 | 14 | 0 | 6 | 112 | 0 / 992 |
| First chip height 24 ↔ 16, only that chip changes | 0 | 14 | 0 | 6 | 39 | 0 / 2 |

Even with the whole row on **one line** (120,000 ↔ 128,000), Flow took 131 µs. The expensive part isn't how many lines break. And Flow cannot improve the height-only case: it doesn't run.

At width 960, a separate call-count probe found **5,114 `measured_width` calls for 1,000 assignments**. These read existing measurements, not 5,114 subtree measures:

- [`Groups::measured` and `Linear::offer_widths`](../native/emerge_skia/src/tree/shapes/linear.rs) ask for 1,000 widths plus 114 failed fits that become the next line's first item.
- [`FlowCx::assign_group`](../native/emerge_skia/src/tree/shapes/fill.rs) builds slots once for `FillShares::group` and once to publish offers. For each of these non-fills, `width_slot` reads the measured width, then `with_basis(line_measure(...))` reads it again and overwrites the first result. That's another 4,000 reads. The split returns `None` on every line.
- At 1,280 the same calculation gives 5,085 reads for 86 lines. With one fill at the end, 960 still costs 5,110 reads. Keep that as a mixed-row control.

## Original implementation plan

1. **Lock down the result and work counts.** Extend [the runner](../native/layout_vs_taffy/src/main.rs) with the 960 ↔ 961 and height-shrink controls above, a single-line case, and 8-, 64- and 4,096-chip rows. In native tests use the current general path as an independent comparison by forcing it on a second tree. Compare assigned edges (including `break_before` and projected height), fits and every frame after each edit and undo. Use test-only counters for width reads, splits and offers, not wall-clock assertions.

2. **Stream unweighted offers.** In `Linear::offer_widths`, only for WrappedRow, check the direct children's **effective** `sizing.width.weight()` before publishing anything. Start with a short-circuiting scan; a declaration-only summary is not proof during animation. If any weight is present, keep the current allocator. Otherwise:
   - Factor the greedy fit decision out of `Groups::measured` so there is one rule. Always accept the first item, even oversized. For the next item test `(used + authored_gap) + width <= inner` in that `f32` order. On failure start a new line with this same width, not a second lookup. Preserve zero widths, signed gaps and exact fits.
   - Read [`FlowCx::line_measure`](../native/emerge_skia/src/tree/layers.rs) once per child. That is exactly the final non-fill slot content, including auto Columns claiming the line and projected charges. Call `assign_width` once with the break bit, including **false** to clear obsolete breaks. Do not write frame or offer maps directly.
   - Keep [constrained measurement and edge replay](../native/emerge_skia/src/tree/layers/constrained.rs) intact. Start on `Basis::Offered`; keep `Independent` on the general path unless equivalence is demonstrated. Reflow and Place still consume saved breaks. No new retained fields, heap scratch, second child order or guessed previous-frame inputs.

   **Exit check:** on the ordinary chip row, 1,000 line measurements, 1,000 assignments, zero share solves and no extra child jobs. Count the eligibility scan in timing. If a late fill makes mixed rows slower, first remove the overwritten non-fill read in the general slot builder. Keep minimum and preferred content separate for weighted slots; do not change the allocator or animation endpoint partition. Recheck with the first and last child switching between pixel and fill on the same retained tree.

3. **Reprofile before changing Place.** On resize, about 51 of 112 µs in Place was the host positioning children; the rest includes real child moves. On the height shift there is no width work to remove. If still worthwhile, simplify `Linear::place_children`'s slot resolution for unprojected, definite-width children without height weights: use the settled fit and `Constraint::Natural` for WrappedRow. Keep `place_zones`, `advance`, cross-axis maxima, `cx.place` and translated-child propagation. Fall back for late widths, turns and assigned heights. Do not suppress Place just because the host size or line count is unchanged. Keep this as a separate change only if the shift case improves measurably.

## Acceptance

- Preserve [D1, D4, D7, D11–12, D25, D29, D31 and D41](../guides/internals/retained-decisions.md). Exercise 44/43 px fill thresholds, explicit zero floors, caps and weights, even spacing with authored break gaps, fractional scale, oversized and zero-width items, negative gaps, auto Columns, turned children, reorder and a fill added/removed at either end. For a break moving at unchanged host size, use 44 px of room and gap 4: `[20, 20 | 20]` becomes `[21 | 20, 20]` at equal chip heights. Check warm vs fresh, pixels and installed hits across failed and successful submissions; departing subtrees stay input-free.
- Extend [`wrapped_widths` heap checks](../native/emerge_skia/src/tree/tests/allocations.rs) for first layout after reservation and repeated fitting resizes. Require zero heap calls, no added workspace price and no text reshaping on width-only changes. Run `cargo test` in `native/emerge_skia` and `mix test` at the root, including wrapped fill/height, motion, zones and signed-spacing coverage.
- Use the [same release harness and exclusive lock](../native/layout_vs_taffy/README.md), same CPU, alternating baseline/candidate runs, at least three process medians each. Keep `layout-timing` but disable the extra probes. Compare Emerge to its own baseline; proposed goals are **≥25% lower resize** (~192 µs) and **≥10% lower first layout** (~491 µs). For the separate Place change aim for **≥10% lower shift** (~118 µs). Investigate repeatable regressions over 5% on mixed rows, small rows and the existing feed and nested controls. Do not trade correctness or allocations for a ratio. Cold Context and Measure alone are substantial; a remaining first-layout gap warrants a separate investigation, not more wrap-specific caching.
