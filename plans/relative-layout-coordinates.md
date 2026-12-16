# Stop placing unchanged descendants when a branch moves

**Implemented on `bench/layout-vs-taffy` against `909f6867`.** Moving a row changes its incoming offset without solving the row or placing its unchanged descendants. Callers still see absolute results. No EMRG, Elixir or NIF API change.

## Result

The [paired measurements](../native/layout_vs_taffy/README.md#parent-relative-placement) show 89–99.6% less layout time on the four nested shifts, and 15–18% less time through collection with painted, clickable leaves. The latter still require absolute coordinates. The first export from a purely passive tree is more expensive, even though collection plus export is substantially cheaper.

Work counts below are from separate, untimed runs of the runner's encoded scenes. `layout_with_work` supplies the same Measure and total Place counts used by detached stats. Test-only counters split Place into full solves and offset-only moves; edges count actual child offers, not changed rectangles. The last columns count downstream jobs from the pass trace. Both directions gave the same counts, undo restored all frames, and clean repeats ran no passes.

| Scene | Measure | Place: full + move | Child offers | Plain PaintContext | Painted PaintContext / Compose |
|---|---:|---:|---:|---:|---:|
| Deep | 13 | 13 + 6 | 24 | 19 | 5,473 / 5,468 |
| Balanced | 5 | 5 + 18 | 40 | 23 | 10,121 / 10,112 |
| Wide | 3 | 3 + 99 | 200 | 102 | 10,101 / 10,101 |
| Feed | 3 | 3 + 999 | 1,003 | 1,002 | 5,999 / 5,998 |
| Chips | 2 | 2 + 990 | 1,000 | 992 | 1,001 / 1,001 |

Plain composition and both variants' Project counts were zero on these shifts. The scroll control is separate. All Place gates include moves. A full invalidation overrides a move in either queue order, including after deferred mount jobs are promoted.

The allocation test covers first layout, moves, undo, collection and repeated export into a reserved vector. The test-build `Layers::base_bytes` check at 11,111 keys/owners and eight mounts was identical before and after: 11,229,824 bytes unrounded, 16,609,280 funded (including the test trace). `PaintContext`, `DrawTopology`, `ProjectionSlot` and `Subtree` remained 160, 16, 488 and 160 bytes respectively on this target.

- `sites` stores the incoming, pre-centering offset and authored extents. `frames` holds occupied extents and memoized world origins. [Coordinates](../native/emerge_skia/src/tree/layers/coordinates.rs) resolves the actual host, including a paragraph above a span wrapper. It performs the rounded addition before centering, never an update by delta.
- Active readers project shallow-first. A passive branch can defer geometry until explicit export or until an edit introduces a reader. Export fills the existing cells parent-first, then returns public slot order. No new per-occurrence map or per-node plane.
- Scroll recordings can keep an unchanged local shell or leaf program; reach, world bindings and parents' child calls still update. Other edits coalesce to full work. The [differential tests](../native/emerge_skia/src/tree/tests/relative.rs) exercise eager and fresh placement, skipped paint, mount ranks, topology, rounding and pinned scenes.

## Original baseline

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

## Original implementation sequence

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
