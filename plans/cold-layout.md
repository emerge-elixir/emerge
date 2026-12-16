# Cold layout: avoid invalidating already scheduled work

**Implemented against `6985922a` on `bench/layout-vs-taffy`.** [Matched native measurements](../native/layout_vs_taffy/README.md#first-layout-after-relative-placement) show 43% less time for first layout on 1,000 chips, 35% less on the large feed and 45% less on wide. The improvement survives output collection with painted, clickable leaves. The goal was at least 20% on chips without shifting work out of the timer.

## What was expensive

Fixed boxes already cost only two scale products in the pure sizing kernel. A lookup keyed by declaration **and** scale would not remove the need for occurrence-specific geometry, inherited inputs or a binding for each owner. Instead, [mount](../native/emerge_skia/src/tree/layers.rs) had already scheduled every pass, then first Context and Measure treated every value as a change to a previously installed result.

A separate probe counted calls to `enqueue` during each pass, **not** jobs run. On 1,000 chips, Context made 6,004 requests, Measure 6,004 and Reflow 2,001. Now those passes make zero. There are still 1,001 Measure and 1,001 Place jobs, the same pass trace and a clean repeat. No new cache, workspace charge or precomputation during upload.

Separate release probe on CPU 12: 41 fresh samples after 10 warmups, µs per pass, before → after. This profile predates the empty-queue change below; all five queues are nonempty on a fresh tree. Use the uninstrumented comparison for totals, not the sum of these independent medians.

| Scene | Context | Measure | Flow | Reflow | Place |
|---|---:|---:|---:|---:|---:|
| 1,000 chips | 89 → 38 | 106 → 35 | 86 → 57 | 60 → 32 | 70 → 70 |
| 4,096 chips | 420 → 198 | 469 → 171 | 379 → 256 | 279 → 159 | 324 → 318 |
| Feed, 6,001 | 637 → 315 | 900 → 533 | 561 → 443 | 533 → 268 | 617 → 620 |
| Wide, 10,101 | 1,045 → 499 | 1,206 → 437 | 828 → 590 | 781 → 350 | 960 → 943 |

## Invariants

- Use the initial schedule only when **no occurrence** has a retained context and no existing track can reopen work during Measure. A new root can adopt warm descendants. Consume later Nearby ranks normally. Settle inherited inputs, strike samples, exit receipts, measurements and fits before omitting notifications.
- The first width offer and width already have pending Flow and Reflow jobs. The parent can still need a new line break. A leaf has no ordinary child offers. A new, unprojected leaf with two literal axes and no authored floor still runs its own intrinsic kernel, including glyph and editor work.
- Resolve a fixed height from the **current** effective declaration, not a cached Measure result. An early experiment reused the latter and failed the [accordion tests](../native/emerge_skia/src/tree/tests/motion/accordion.rs): a content animation can acquire its first pixel operand between Measure and Reflow. Paragraphs and text columns still produce fragments and sites even at fixed height.
- [Differential tests](../native/emerge_skia/src/tree/tests/cold_layout.rs) compare with incremental notification, including shared declarations at different scales, inherited text, rotation, Nearby, publication, pixels, local hits, wrapping minima and insertion above retained children. Keep the existing allocation and work counters, native tests with and without `layout-timing`, and headless ExUnit as gates.

## Retained controls

An intermediate build increased deep resize from 0.88 to 0.94 µs in the extended control. That update changes only the root rectangle and needs neither Context nor Measure. Skip empty layout queues before calling `drain`, not the sample preparation and constrained-measure bookkeeping between passes.

Five alternating process pairs on CPU 12, 32 warmups then 2,000 retained samples per case without interleaved Taffy runs. Medians of the process medians, µs:

| Update | `6985922a` | Final |
|---|---:|---:|
| Feed, 601 nodes, local | 0.59 | 0.54 |
| Feed, 6,001 nodes, local | 0.70 | 0.64 |
| Deep resize | 0.90 | 0.84 |
| Balanced resize | 1.36 | 1.29 |
| Wide resize | 5.86 | 5.79 |

The three paired benchmark rounds showed no retained layout or collection regression over 2%, below the 5% investigation threshold. The 6,001-node feed's scroll through collection went from 4.75 to 4.69 µs. First layout and retained edits still use the same pass boundaries and the same allocation gates.

Cold wrapping still trails Taffy. The separate [sparse-fill WrappedRow change](sparse-fill-wrapped-row.md) addresses the extra distribution work caused by a single fill during both first layout and resize.
