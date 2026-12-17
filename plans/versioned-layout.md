# Versioned layout reads

Baseline: [cold WrappedRow](cold-wrapped-row.md), native source `d450ba74736b70e755e7a84445b245bb051c13b7` after `a51415d4`. The diagnostic session run took 373 µs for 1,000 plain chips and 366 µs for fills, versus 163 and 165 µs detached.

- Make versioned layout reproducible on the same scenes. Use actual native publication and installation outside the layout and collection timers. Profile reads of the persistent directory. Target at least 25% less first-layout time on 1,000 ordinary and all-fill chips, plus improvements through plain and painted collection. Check retained updates, sparse publication, detached controls and any regressions above 5%.
- Preserve full generational identity, old and private records, exact frame order and values, immutable pinned scenes, output handoff, workspace prices and allocation gates. No per-owner cache, extra tree sweep, unbounded apply work, protocol or NIF change.
- Exercise cancellation, replacement, quota accounting, projection, motion, hit coordinates, resize, edits, undo and no-op repeats. Validate both native configurations, headless ExUnit, formatting and Clippy.

## Why change the directory?

On 1,000 fills the first five passes reached a public declaration leaf **22,031** times. Of those, 11,023 immediately repeated the previous key in the same pass. Each lookup followed 15 pointers from the root to a leaf, including 13 levels common to the entire version. A faster width splitter alone would miss most of that work. Reflow and Place accounted for 14,015 of the lookups.

- [Records](../native/emerge_skia/src/tree/declaration.rs) still uses the complete 64-bit generational key. Keep only the hexadecimal digits that separate children. A miss can descend through matching digits, so check **all** high bits at the leaf before indexing by the last digit. The stored representative need not be a current member: only its common prefix matters. Iteration follows the same digit order and reconstructs keys from leaf prefixes. Projected records still override public ones; selection, frozen styles, distributed and ordinary motion samples are unchanged.
- A write that diverges in a skipped digit puts one new fork above the old subtree. Removing the penultimate child promotes the survivor without copying it. Copy only shared pages on the edited path. Reserve the uncompressed prefix bound from the highest differing digit in the union of the old version and all edits. Sorted neighboring paths need new pages only below their first difference. A collapsed private page immediately returns to the reserve. Shared pages still retire through the provisioner. [Apply](../native/emerge_skia/src/tree/wire/publisher.rs) stays bounded at 32 records per slice and at most 16 pages per path.
- [Layout](../native/emerge_skia/src/tree/layers.rs) passes the effective declaration through fit, rotation and box changes, reading again after a motion operand changes it. Equal height offers need no policy query. [Linear placement](../native/emerge_skia/src/tree/shapes/linear.rs) resolves a child's zone, allocation and cross alignment from one read. A contiguous run of equal unbounded fill weights needs only one final share, computed by the same splitter. A fixed sibling inside the run, unequal weights, floors, caps or formulas keep the general offers. No change to scheduling or arithmetic.

## Work counts

A disposable release probe counted public directory lookups and pages visited **inside Context through Place**, not invalidation, painting or output packing. These are reads, not jobs or unique occurrences. All seven live scenes checked exact frames against Taffy on first layout, resize, undo and repeat. Repeats had no reads in the five passes.

| Scene | Operation | Directory reads | Pages visited |
|---|---|---:|---:|
| 1,000 chips | First | 21,259 → 12,020 | 340,144 → 36,060 |
| 1,000 chips | Resize | 8,175 → 5,003 | 130,800 → 15,009 |
| Every eighth fills | First | 21,526 → 12,337 | 344,416 → 37,011 |
| Half fill | First | 22,089 → 13,020 | 353,424 → 39,060 |
| 1,000 fills | First | 22,031 → 12,021 | 352,496 → 36,063 |
| 1,000 fills | Resize | 11,024 → 7,014 | 176,384 → 21,042 |
| 4,096 fills | First | 90,143 → 49,173 | 1,442,288 → 188,436 |
| Feed, 6,001 nodes | First | 171,790 → 98,780 | 2,748,640 → 395,120 |
| Wide, 10,101 nodes | First | 243,831 → 112,421 | 3,901,296 → 449,684 |

First layout of 1,000 fills went from 1,001 / 3,007 / 4,008 / 6,007 / 8,008 reads to 1,001 / 2,006 / 2,007 / 3,004 / 4,003. That is **45% fewer reads and 90% fewer page visits**. Subsequent paint and composition still reached 12,010 leaves, now three pages away instead of sixteen.

## Live pass timings

Separate release builds without counters, median of three alternating process medians, µs. First layout used 41 fresh samples after ten warmups. Resize used 200 alternating widths after 16 warmups. Each pass has its own median; do not sum them or use them in place of the [matched results](../native/layout_vs_taffy/README.md#live-session-layout).

| Scene | Operation | Context | Measure | Flow | Reflow | Place |
|---|---|---:|---:|---:|---:|---:|
| 1,000 chips | First | 33.57 → 26.55 | 55.75 → 31.36 | 65.54 → 38.34 | 80.21 → 31.59 | 112.69 → 45.60 |
| 1,000 fills | First | 33.52 → 26.44 | 58.00 → 33.50 | 66.24 → 32.87 | 79.96 → 31.35 | 110.43 → 44.76 |
| 4,096 fills | First | 137.82 → 115.02 | 237.46 → 148.18 | 272.26 → 143.63 | 326.55 → 140.83 | 462.71 → 209.26 |
| Feed, 6,001 nodes | First | 251.90 → 209.37 | 620.41 → 423.52 | 538.86 → 369.98 | 518.62 → 241.36 | 990.19 → 425.96 |
| 1,000 chips | Resize | — | — | 29.76 → 20.36 | 15.23 → 9.03 | 92.57 → 40.11 |
| 1,000 fills | Resize | — | — | 62.62 → 38.17 | 15.05 → 8.82 | 96.73 → 41.03 |

## Release results and controls

The [live comparison](../native/layout_vs_taffy/README.md#live-session-layout) used the same `--live` runner on both sides. Baseline `f7a86f87b31bfef378f9de47ed29737ea1754ba2` adds the runner and benchmark-only publisher to the preceding implementation. Candidate `e42886207a25341904f0bf22f0b8048c6acf00cb` includes the lookup and layout changes. These are local native diff identities against `a51415d4`, not commits. Neither build included profiling counters. The restored release build matched the measured candidate's machine code for all 16 checked benchmark, layout and declaration functions.

Seven alternating release pairs **in each mode**, pinned to CPU 12 under the exclusive lock. Each process discarded 12 warmups, then measured 32 fresh layouts or 100 retained changes per case. All 28 layout runs checked exact frames against Taffy, including undo. Each side also ran all 34 cold, 24 resize and 11 shift/scroll collection cases with separate absolute export. Numbers are medians of process medians, µs.

| 1,000 chips | First layout | Taffy first | Resize | Taffy resize | Plain first collection | Painted first collection |
|---|---:|---:|---:|---:|---:|---:|
| Live, ordinary | 351.53 → 174.74 | 129.75 | 138.98 → 71.25 | 100.35 | 813.80 → 520.66 | 1,232.54 → 831.73 |
| Live, all fill | 353.35 → 169.69 | 96.26 | 179.43 → 90.25 | 97.10 | 814.10 → 517.32 | 1,232.60 → 821.27 |
| Detached, ordinary | 155.92 → 137.21 | 129.93 | 63.37 → 55.14 | 100.92 | 420.23 → 403.80 | 682.08 → 661.42 |
| Detached, all fill | 153.38 → 132.57 | 96.09 | 78.77 → 68.85 | 97.43 | 417.28 → 401.28 | 678.05 → 658.36 |

- Live first layout improved 40.6–53.3% over all 23 scenes. Both 1,000-chip targets more than doubled the planned 25% reduction. All 38 live retained medians improved and beat Taffy. Emerge led in all seven processes for 4,096-fill resize (408.64 vs 419.15) and six of seven for 6,001-node feed resize (996.73 vs 1,031.29). On that feed a local edit took 1.02 → 0.83 vs Taffy's 88.52; a height shift took 134.24 → 68.23 vs 563.26.
- The first live candidate process for cold collection was unusually slow: painted 1,000 fills took 1,475.69 vs 818.10–863.32 in the other six. Export also slowed in that process. We kept all seven pairs. The apparent 6.0% export increase for a painted last fill after five pairs fell to 3.2% (6.82 → 7.04) after seven. All 69 live collection medians improved. No export increase exceeded 3.4%.
- Detached layout improved across all 61 cases, as did 66 of 69 collections. Three painted resize controls took up to 0.2% longer; the largest export increase was 2.2%. No control median regressed over 5% in either mode.
- A separate runner without interleaved Taffy used 32 warmups and 2,000 retained samples in each of seven pairs. Local live layout on the 601- and 6,001-node feeds took 0.74 → 0.48 and 0.77 → 0.58. Deep, balanced and wide resize took 0.91 → 0.69, 1.79 → 1.20 and 10.88 → 5.89. The same five detached controls improved 5.6–15.8%. **Outside layout**, publishing and installing the one-leaf feed patch took 8.26 → 7.76 and 50.06 → 50.20 (+0.3% on the large feed). These are native calls, not scheduler or transport latency.

The remaining gap is first layout of wrapped boxes. Live 1,000-fill layout still takes 1.76× Taffy; even detached takes 1.38×. The live versus detached difference is now about 37 µs rather than 200 µs. Profile the work common to both modes before further changes to publication.

## Storage and correctness

The trade-off is one 64-bit representative per directory page, **not per occurrence**. On x86-64 the grant per page went from 216 to 224 bytes including overhead. Record (264 bytes), version (24 bytes) and test-build workspace price for 11,111 owners and keys, eight mounts (11,229,824 unrounded / 16,609,280 funded) did not change. No quota was increased. A fresh ordinary chip row used the following document credit for directory pages alone, excluding spare pages:

| Chips | Pages | Directory bytes |
|---:|---:|---:|
| 64 | 20 → 6 | 4,320 → 1,344 |
| 1,000 | 81 → 68 | 17,496 → 15,232 |
| 4,096 | 289 → 275 | 62,424 → 61,600 |
| 11,111 | 755 → 743 | 163,080 → 166,432 |

In the largest dense case the extra 3,352 bytes raised total resident document credit from 4,791,667 to 4,795,019 (+0.07%). Sparse paths can save much more. The [full-depth heap gate](../native/emerge_skia/src/tree/tests/allocations.rs) forces a fork at every possible digit, then collapses them in a permuted key order with a version pinned. Both prepared applications made zero allocations, reallocations or frees. [Publication tests](../native/emerge_skia/src/tree/tests/publication.rs) check partial cancellation, slot reuse across generations, enumeration, hits in pinned and current scenes, exact frames, pixels, clean repeats and credit release. [Wrapping tests](../native/emerge_skia/src/tree/tests/wrapped_width/stream.rs) compare extreme equal weights, interruptions by fixed or differently weighted children, fractional scaling and resize/undo against fresh general allocation.

Both native configurations passed (1,244 tests, 9 ignored each), including projected exits without input. Both crates passed formatting and Clippy with warnings denied. The first headless run timed out on a raw press at `(6, 90)` in `BoundedFillTest` after the expected pixels arrived. Both axis cases passed three isolated runs. The full rerun with the original seed `699318` passed all 1,718 tests, 49 excluded. No timeout or test change.
