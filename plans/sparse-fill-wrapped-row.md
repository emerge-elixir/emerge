# Sparse-fill WrappedRow

**Implemented after [cold layout](cold-layout.md) on `bench/layout-vs-taffy`.** First-, middle- and last-fill resize took 97–98 µs instead of 160–164 µs, a 39–40% reduction against a 25% goal. Taffy took 103–104 µs. See the [matched release runs](../native/layout_vs_taffy/README.md#sparse-fills-in-wrappedrow) for first layout, dense controls and output collection. The baseline is the cold-layout snapshot `b2bfdf601a789d6dea4741a062dee33c246a235d` after `6985922a`, not that commit alone. With the same expanded runner, the measured source hashes were `72fe2cc2cd41ea76952513c5c4115209a3ba1200` (before) and `f3c2b8a14274bca67eeaf5a40653893c845027fd` (after). These are local source identifiers, not commits.

The [dense-fill follow-up](dense-fill-wrapped-row.md) keeps these line partitions but removes redundant basis reads and clean leaf jobs when distributing a new width. The counts below are from before that change.

## Why a single fill mattered

The old eligibility scan rejected the entire row as soon as it found an effective width weight. Each line then read every slot to form the group, again to price the split, and again to publish offers, even if the group had no weights. Just skipping the empty splits would not help a single long line with a fill at the start.

[Ordinary Flow](../native/emerge_skia/src/tree/shapes/linear.rs) now walks the children once for greedy membership. It publishes each non-fill immediately, accumulates the same [group charges](../native/emerge_skia/src/tree/shapes/fill.rs) as the general allocator, and keeps only the start index and first-to-last fill range for the current line. At a break or the end of the row it visits just that range, filtering out any intervening non-fills. No weights means no split. A single weight means only that slot is revisited, even on a line of 1,000 chips. There is no retained line list, per-child scratch or new workspace charge.

- Use effective lengths, not a declaration summary. An auto Column can claim the inner width without participating in distribution. Independent measurement can recursively fit a child during an offer, so it still uses the general path. Ordinary Row and motion endpoint partitioning keep their own scheduling.
- Keep the greedy cursor separate from the fixed debit. Greedy includes fill minima and signed break gaps in `f32` child order. The splitter subtracts the fixed sum and then the group's gap charge. Even spacing can use an authored break gap but charge zero. A fill at the beginning of a later line owns its break bit; all other offers clear obsolete breaks.
- Both paths use the same normalized weights, floors, caps and formula redistribution. Only a formula with a content operand needs a preferred width in addition to the local line minimum. Never substitute a turned slot's occupied width for that content.

## Work, not just time

Separate untimed probes, resizing 1,280 → 960 except the single-fill long line (128,000 → 120,000) and all-fill case below. `line_measure` and `measured_width` calls overlap; do not sum them. The split column counts lines sent to the general allocator before, and lines that need share computation now. The stream still closes every line, but a zero maximum weight returns immediately without scanning any slots. Every case still publishes 1,000 offers. Flow/Reflow/Place job counts matched the baseline in both directions.

| Fill positions | Line measurements | Preferred-width reads | Lines requiring a split pass | Flow / Reflow / Place |
|---|---:|---:|---:|---:|
| None | 1,000 → 1,000 | 1,000 → 1,000 | 0 → 0 | 1 / 1 / 991 |
| First | 3,114 → 1,001 | 3,113 → 999 | 115 → 1 | 2 / 2 / 1,001 |
| Middle | 3,114 → 1,001 | 3,113 → 999 | 115 → 1 | 2 / 2 / 991 |
| Last | 3,113 → 1,001 | 3,112 → 999 | 114 → 1 | 2 / 2 / 991 |
| Adjacent pair | 3,113 → 1,002 | 3,111 → 998 | 114 → 1 | 3 / 3 / 991 |
| Every 64th | 3,111 → 1,016 | 3,095 → 984 | 112 → 16 | 17 / 17 / 1,001 |
| Every 8th | 3,101 → 1,125 | 2,976 → 875 | 102 → 101 | 124 / 124 / 1,001 |
| First, one long line | 3,000 → 1,001 | 2,999 → 999 | 1 → 1 | 2 / 2 / 1,001 |
| All, one long line (70,010 → 38,010) | 3,000 → 2,000 | 2,000 → 0 | 1 → 1 | 1,001 / 1,001 / 1,001 |

A separate release probe timed each pass on 200 alternating resizes after 16 warmups. With the fill first, Flow dropped from 105.74 to 40.28 µs; with it last, 108.92 to 40.46 µs. The long line with a single fill dropped from 100.16 to 37.21 µs **despite both versions solving one split**. Without fills, Flow rose from 38.88 to 40.12 µs, Reflow from 6.19 to 7.38 µs and Place stayed near 47 µs. Use the paired runner without per-pass instrumentation for total timings, not the sum of pass medians.

## Checks

[Forced-general comparisons](../native/emerge_skia/src/tree/tests/wrapped_width/stream.rs) cover offers, fits, placements, absolute frames and pass counts on retained resizes. Edits and reorder also check pixels against fresh general layout with signed gaps, fractional scales, even spacing, turns, an auto Column and extreme weights. A fill moving to the next line at unchanged host size must leave both old pixels and hit routes installed after a refused handoff, then replace both on success. The [heap gate](../native/emerge_skia/src/tree/tests/allocations.rs) includes first layout, separate weighted lines, one shared line and undo after reservation.

Native tests passed both with and without `layout-timing` (1,235 passed, 9 ignored each). Headless ExUnit passed 1,718 tests with 49 excluded. Both crates passed Clippy with warnings denied and the formatting checks.

An earlier variant slowed the isolated 100-row feed edit from 0.55 to 0.58 µs. A trace of that edit and its undo found two Measure, two Reflow and one Place job, with no Flow or share allocation. The final implementation keeps gap accounting with the other group charges. Five alternating control pairs (32 warmups, 2,000 retained samples, no interleaved Taffy) measured 0.55 → 0.57 and 0.67 → 0.67 µs for 100 and 1,000 rows. Deep, balanced and wide resizes measured 0.85 → 0.86, 1.27 → 1.33 and 5.77 → 5.84 µs respectively.

The first three full rounds were noisy, so the benchmark table includes **all seven pairs**. No layout or frame export median regressed by more than 5%. The largest layout increase was 4.6% for a resize with unchanged line breaks. On the separate height-shift controls, collection appeared 5.6–6.5% slower for painted deep and wide trees and both chip variants. Nine more alternating pairs running only `--output` with the same binaries did not reproduce this: deep +0.5%, wide +1.3%, plain chips −0.2%, painted chips +0.1%. No collection control in the focused check slowed by more than 1.7%.
