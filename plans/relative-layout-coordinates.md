# Stop placing unchanged descendants when a branch moves

**Proposed after `909f6867` on `bench/layout-vs-taffy`.** Keep layout relative to the site that placed each box. Moving a row should change its incoming offset, not solve the row and its children again. Keep absolute layout results for callers, and preserve the installed pixels and input coordinates. No EMRG, Elixir or NIF API change.

## Where it pays

First-leaf height increase, then undo, in the [native comparison](../native/layout_vs_taffy/README.md). Times are the final WrappedRow build vs Taffy `f921168cf`, µs, median of three process medians on CPU 12. Counts include the host.

| Scene | Nodes | Changed absolute / relative rectangles | Measure / Place jobs | Emerge / Taffy µs |
|---|---:|---:|---:|---:|
| Deep | 8,191 | 5,467 / 19 | 13 / 5,467 | 684.49 / 45.77 |
| Balanced | 11,111 | 10,103 / 23 | 5 / 10,103 | 1,164.85 / 122.97 |
| Wide | 10,101 | 10,002 / 102 | 3 / 10,002 | 1,122.41 / 879.69 |
| Feed | 6,001 | 5,997 / 1,002 | 3 / 5,997 | 721.75 / 584.42 |
| Chips | 1,001 | 992 / 992 | 2 / 992 | 116.31 / 79.08 |

The job counts are **measured separately**, not inferred from rectangle changes. Feed the runner's `emrg::encode` upload, edit and undo to a detached tree, enable stats and take `layout_cache.subtree_measure_stores` and `resolve_stores` after each layout ([counter definitions](../native/emerge_skia/src/session/stats.rs)). Undo matched the forward counts and restored all frames; a clean repeat did zero Measure/Place jobs. Do not use the detached call for timing.

Start with deep and balanced. Wide also tests whether moving a row still scans its 100 children. Chips are a negative control: every shifted chip actually changes its own edge. Relative storage won't close the cold-layout gap either.

## Implementation sequence

1. **Separate moving a box from laying out its contents.** [Placement::Box](../native/emerge_skia/src/tree/layers.rs) already stores a relative offset. `drain(Place)` adds the parent's `local_frames` origin; `place` sets `PlaceCx::translated`, so `offer_edge` wakes children even for identical offers. `local_frames` means *authored axes*, not *parent-relative*. First count full solves, origin-only updates, child edges scanned and downstream jobs separately. In `offer_edge`, distinguish an offset-only change on the same incoming box from a change to the effective height constraint (`for_height`). Coalesce reasons in the [existing queue](../native/emerge_skia/src/tree/queue.rs); any independent Place invalidation wins, including deferred mount ranks. Default [edit invalidations](../native/emerge_skia/src/tree/changes.rs) to full work. Never infer clean children from equal host extents: breaks, order, alignment, rotation and shares can change inside a fixed box.

2. **Make the settled geometry relative.** Reuse the placement and two rectangle stores, not a third world-frame map. Retain the incoming origin before centering, the resolved authored size and the occupied size. Ordinary offsets use the parent's authored border origin; the root uses the viewport. `Inline(host)` uses the paragraph's local site, `Occupied(host)` its occupied site, not necessarily the immediate owner. Nearby uses its host and slot in the existing rank order. A changed host, role, site or attachment generation is significant even at `(0,0)`. Keep late width/height resolution and saved breaks. An offset-only update must not call `shape.place_children`, walk `translate_children` or enqueue Place on untouched descendants. Preserve independently dirty descendants.

3. **Resolve absolute coordinates at the reader.** Use one root-to-site composition rule, preserving `coordinate(parent + offset)` in `f32` before the [rotation](../native/emerge_skia/src/tree/rotation.rs) centering step. Don't subtract rounded world origins to recover offsets or apply a delta to yesterday's rectangles. Keep [Tree::frames](../native/emerge_skia/src/tree/mod.rs) and [tree_layout](../native/emerge_skia/src/lib.rs) absolute, unscrolled and in the current public order, excluding private/detached occurrences. Prove a linear full export using one parent-first walk and already funded output/scratch; slot iteration is not topological. No per-frame export unless requested, no ancestor walk per exported node. Check [scroll ranges and nested target jumps](../native/emerge_skia/src/tree/scroll.rs), slider tracks and editor lines: direct offsets and descendant-to-port distances are different queries.

4. **Keep translated output correct and cheap.** `paint_context` currently relies on Place waking ordinary descendants. Explicitly propagate changed world inputs to readers that still need them. First retain the eager result as a test oracle. Then carry the origin through [projection](../native/emerge_skia/src/tree/layers/projection.rs) and reuse [local recordings](../native/emerge_skia/src/tree/paint/recording/local.rs) where the origin is the only change. Keep layout, paint offsets, scroll and pose separate. Move drawing and inverse hits together; honor stationary clips, [anchor visibility](../native/emerge_skia/src/tree/layers/anchors.rs), fractional glyph phase, focus reveal, capture and installed exit receipts. Recompute affected outputs when reuse isn't proven. Don't add a plane per node or hide a full descendant sweep after the layout timer.

## Acceptance

- Start with [the warm column test](../native/emerge_skia/src/tree/tests/warm_layout.rs): moving the column must still move its label's absolute frame, ink and hit without placing the label. Compare against eager and fresh results after edits, undo, reorder, reparent, root promotion and simultaneous move + child edit. Include fractional scale, large cancelling offsets, signed gaps, turns, inline sites, nested ports, Nearby and a fixed-size row whose breaks change.
- Compare frames, pixels, local picks and tab order across rejected and successful submissions with an older scene pinned. Departures remain visible with no input anywhere in the subtree. Preserve [D1, D4–5, D14–15 and D25–29](../guides/internals/retained-decisions.md). Extend [allocation tests](../native/emerge_skia/src/tree/tests/allocations.rs) for first layout, moves, undo and repeated export after reservation. No increased workspace price or warm heap calls. Run native `cargo test` with and without `layout-timing`, then `mix test`.
- **Proposed gates:** fewer than 64 Place jobs each on deep and balanced shifts, under 150 on wide and 1,100 on feed. Count offset-only updates too; separately report child scans. Aim for ≥50% less layout time on deep/balanced and ≥25% less on wide/feed. Repeat the locked comparison against `909f6867`, same CPU, alternating binaries, ≥3 process medians; no probes in timing runs. Keep the existing layout boundary. Separately time through `collect_output` on painted, clickable equivalents and report full export cost. Require real improvement through collection, not just fewer Place jobs. Investigate any repeatable regression over 5% on cold layout, resize, isolated edits, chips or scroll.

## Independent follow-ups

- **Cold chips:** profile Context and Measure again after the [WrappedRow changes](wrapped-row-layout-performance.md). Test whether repeated fixed-size, shared declarations can reuse pure sizing work without sharing occurrence geometry or inherited inputs. First layout still takes 425 vs 131 µs.
- **Sparse fills:** one fill anywhere currently sends the entire wrapped row through the general path (209–212 vs 104 µs on resize). Measure skipping share setup on lines proven unweighted during greedy grouping. Preserve minimum vs preferred content, animation endpoints and weighted redistribution. Keep this separate from coordinate work.
