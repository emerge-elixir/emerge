# Make retained frame work proportional to changed inputs

**Implemented for finite sampled text and retained scroll-window projection/recording.** Ordinary edits, animation ticks and interaction styles share these paths. Scrolling, reordering and resizing still change the inputs that depend on them; layout dependencies still apply offscreen. There is no second layout tree, demo classifier or change to public APIs or admission limits. See [D1, D4, D5, D27 and D31](../guides/internals/retained-decisions.md).

## What the readers need

**Text.** `Strike::shape` uses advances for positions, raw ink and overhang for ordinary width/fragment bounds, and vertical metrics for baseline/height. An inline paragraph also consumes a synthetic separator. Finite readers retain their cmap IDs until the text/face or separator demand changes. A real missing character uses glyph zero; an unrelated label no longer asks for `.notdef` or a space on every tick. Readers sharing a strike still union demand. Editors retain full prediction metrics for input not yet in the tree.

Below and at 256 device pixels, keep the exact ordinary, styled font: linear advances are not a promise of linearly scaling hinted ink. In the **existing ordinary path above 256**, the metric font itself is identical (64 pixels, no bitmaps or hinting). Reuse available raw advance, bounds and vertical values from that same face/catalog/device font, then apply the ordinary arithmetic at the actual size. Never interpolate two strikes. Context moves can borrow the previous strike through preparation; the group drops that reference when consumed. No fractional-size history, change to hinting, or mutation of a pinned scene. A catalog change invalidates both the cmap and metric sources. See [samples](../native/emerge_skia/src/tree/text/strikes/samples.rs) and [metric construction](../native/emerge_skia/src/tree/text/strikes/samples/glyphs.rs).

**Projection.** An unchanged projected context is neither proof of unchanged ink nor a reason to reopen every child. [The queue](../native/emerge_skia/src/tree/layers/projection.rs) distinguishes composition-only jobs from exposure jobs; exposure wins on coalescing. Compose reports changed draw/hit sides deep-first. Group the affected children by final parent in the drained, already funded touch buffer. Project and [window recording](../native/emerge_skia/src/tree/paint/recording.rs) read that same list. No per-mount index, allocation on overflow, or scan of passive siblings to discover the list. If the scratch cannot be borrowed or filled, use the ordinary traversal instead.

| Changed input | Consumer |
| --- | --- |
| Local draw/hit content, stable selection | Replace only changed selected ordinals on the requested side; packed hit membership keeps its own path. In a banded order, follow changed coupled branches, exports and fixed attachments. A dirty descendant remains reachable through its composition edges. |
| Child pose, clip, exposure, anchor reveal or structural role | Refresh the owner's output and propagate the inherited inputs. Reordering invalidates the affected order, not all other projecting ports. Paragraphs own their children's inline positions. |
| New aperture, selected range, coverage or recording mode | Recompute ordinary selection/differences; a scroll may expose bindings without changing the set of rows. A composition-only job at a stable window doesn't walk those bindings. Hidden changed rows must still be correct on reveal. |

## Results and reproduction

Export `SHOWCASE_LAYOUT_WIRE` using the [real Layout probe](checkpoints/animation/layout_card.exs). From `native/emerge_skia`:

```sh
SHOWCASE_LAYOUT_WIRE=/tmp/showcase.emrg RETAINED_WORK_TRACE=1 \
  cargo test --release showcase_layout_glyph_workload -- --ignored --nocapture
cargo test --release fractional_metric_components -- --ignored --nocapture
```

The first command times 23 warm samples at 1440×900, then optionally traces **one separate untimed tick**: metric components/unique IDs/reuse, enqueue caller and reason, draw/hit composition, window selection, changes to projected contexts, recordings and ordinals. It checks an identical timestamp and measures a same-byte-length label edit separately. The second runs alone: it clears Skia's font cache between variants. Counters and diagnostics are test-only.

Same 3,449-node capture/build profile/display scale, processes pinned to the same CPU (1). Times are µs, p50/p95. The reference already has the [first finite-glyph fix](general-animation.md#evidence); the middle measurement uses the new metric path with the old projection path.

| Implementation | Exact calls / glyphs per tick | Project jobs | Warm tree layout | Collect + seal |
| --- | ---: | ---: | ---: | ---: |
| Reference | 2 / 21 | 88 | 460 / 488 | 78 / 85 |
| Metric change only | 2 / 18 | 88 | 344 / 355 | 78 / 83 |
| Metrics + projection/recording | 2 / 18 | 7 | 299 / 324 | 80 / 90 |

16 boxes moved. On the final trace all 7 jobs were composition-only: 5 changed edges examined, no full ordinary/export scans, no folded-band probes or binding visits. Two windows examined one recording ordinal each; 15 local draws and no local hits were rerecorded. That work matters even though none of the seven stored contexts changed. Compose still has its own ordinary-child reads (37 draw, 16 hit); this is **not** five total tree edges. Cold apply/install and layout were 23.5/13.8 ms before, 23.1/13.5 ms after. For the isolated `+` → `!` edit, apply/install and layout were 98/100 µs before, 74/50 µs after: two queries for one glyph each across publication and layout. The same timestamp without an edit made no new queries. Single cold/edit observations are not percentiles.

For ten unique label glyphs at 128 fractional sizes on CPU 1, median advances-only / ink-only / combined / combined with a reused font handle were **104 / 99 / 99 / 99 µs**. Keep the combined query for a consumer needing both results. The 10- and 8-glyph device-size queries on the Showcase tick are real remaining work, not charged to seal or deferred to drawing. Absolute timings depend on CPU: the same three layout medians pinned to CPU 10 were 692 / 517 / 451 µs. No Vulkan, submit, display FPS or missed-refresh conclusion follows from these numbers.

## Regression gates

- [Sampled-layout oracles](../native/emerge_skia/src/tree/tests/motion/sampled_layout.rs): fractional sizes on either side of 256 vs independent ordinary geometry and full pixels, repeated timestamps, shared/fallback glyphs, fixed-size edits, custom outlines and pinned scenes, rewrapping text, caret and selection. Above the boundary another canonical-compatible sample needs no new glyph queries. Open-ended predictions remain separate.
- [Visibility controls](../native/emerge_skia/src/tree/tests/scrolling/visibility.rs): paint-only and listener-only edits at 8 and 128 banded branches, with varying visible **and** hidden counts. Compare full RGBA and installed local hits/misses against exhaustive projection. A simultaneous branch reorder and an offscreen edit leave unrelated branches asleep; scrolling reveals the edited hit. For plain windows at 8 and 96 visible rows, replacing two rows examines two recording ordinals. Existing controls cover stationary headers, coverage, escaping Nearby, reordering and discarded/pinned scenes.
- Default-limit 320×176 / 20k keyed rows presented. All eight `coupled`/`upward` × 256/5000 × 1/32 workloads: zero warm allocation calls and passive-leaf visits. First fitting 20k content edit: 2,088 requested bytes in preparation; no allocation calls in apply, commit, install or refresh/seal. These are allocation/work gates, not RSS or a guarantee for every font edit.
- Native suite: 716 passed, 7 ignored; both external release probes ran separately. Strict library Clippy (default and minimal), fmt and Wayland Vulkan check passed. Optional `clippy --tests -- -D warnings` still reports the same 19 test-code lints on the reference. Full Mix seed 17: 1,306/1,321 passed, same 15 failing test names as the baseline. Focused public tests: 26 passed; private Wayland: 16; demo animation suites: 27. The real Layout, Todo dismissal and selector probes passed. Installation and raster comparisons are not physical refresh measurements.
