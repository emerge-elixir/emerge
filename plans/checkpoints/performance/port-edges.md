# Price a fresh scroll image against the rows it would cover

**Advance improved most clearly on ledger. No general sweep win.** Compare
`04620f5e` against `c0628b53` with identical headless input, automatic
selection and default credit. The targets were Cards and ledger advance
and sweep, on all three PRIME layouts. Two independent 31-round series,
not a comparison with an uncached renderer.

## Decision by workload

- Advance (3 px per event): all six medians and p95s were lower in both
  series. The new arm won 163/186 medians both times, 127 then 137 tails,
  and both measures in 119 then 129 pairs. On ledger, median savings were
  9.8–16.4 µs (5.1–8.1%) and p95 savings 6.3–20.2 µs (2.7–9.2%). Tiled
  ledger alone won 28/31 medians twice and 28 then 29 of 31 tails.
- Cards advance saved 6.9–12.7 µs (2.9–5.8%) at median. Linear p95 saved
  10.7 and 10.3 µs. GL p95 is less convincing: 1.4 µs in the first run
  then 6.7 µs. **Do not count tiled Cards as a repeatable tail win**: the
  second summary fell 1.4 µs but won just 15/31 p95 pairs. Four missed
  deadlines on that VM across the two targeted traces deserve follow-up.
- Sweep (11 px per event then back): only 79/186 pairs improved both
  metrics, then 87/186. GL looks better, but tiled ledger split both times
  and linear Cards won only 15 then 18 median pairs. Additional stores
  on faster motion are not generally justified by these data.
- Controls: reverse (30/31 px) was mixed; the largest p95 regression was
  7.4 µs (3.5%) on tiled Cards in series one. Disjoint ledger jumps got
  cheaper even though **no** snapshot could help. The trial combines
  cheaper geometry dispatch with different renewal pricing. Don't assign
  the combined gains to either change alone.

Use `04620f5e` next, keeping `c0628b53` as the reference wherever faster.
Before extending admission, reduce unnecessary renewals on faster pans
and check the tails again. Keep caching disabled by default.

## First series: automatic arms in rotating trios

Times in µs, wheel input to matching frame receipt. B = baseline in the
heading; N = `04620f5e` automatic. Median of each arm's 31 run statistics.
Saved = (B − N) / B before rounding. Wins are counts of faster p50/p95
pairs, each out of 31. Tiled and linear are Vulkan; GL is linear OpenGL.
For the same-build batched reference in these trios see below.

### Ledger vs `c0628b53`

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 176.5 | 166.7 |   5.5% | 224.4 | 205.5 |   8.4% | 28/28 |
| Tiled  | Sweep   | 186.0 | 185.4 |   0.3% | 231.3 | 232.3 |  −0.4% | 17/17 |
| Tiled  | Reverse | 151.5 | 152.5 |  −0.6% | 183.2 | 183.5 |  −0.1% | 14/18 |
| Tiled  | Jumps   | 352.1 | 323.5 |   8.1% | 396.6 | 364.5 |   8.1% | 30/29 |
| Linear | Advance | 202.2 | 188.8 |   6.6% | 251.8 | 243.3 |   3.4% | 28/20 |
| Linear | Sweep   | 212.6 | 209.9 |   1.3% | 259.3 | 256.5 |   1.1% | 19/17 |
| Linear | Reverse | 170.2 | 167.4 |   1.6% | 223.6 | 219.8 |   1.7% | 23/16 |
| Linear | Jumps   | 386.3 | 357.5 |   7.5% | 441.7 | 421.8 |   4.5% | 31/23 |
| GL     | Advance | 198.7 | 188.5 |   5.1% | 251.9 | 235.1 |   6.7% | 28/22 |
| GL     | Sweep   | 210.0 | 206.0 |   1.9% | 259.8 | 249.5 |   4.0% | 23/20 |
| GL     | Reverse | 174.9 | 171.8 |   1.7% | 223.3 | 216.7 |   3.0% | 23/17 |
| GL     | Jumps   | 507.3 | 484.8 |   4.4% | 579.4 | 543.4 |   6.2% | 25/23 |

### Cards vs `c0628b53`

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 211.4 | 199.1 |   5.8% | 281.1 | 270.1 |   3.9% | 27/19 |
| Tiled  | Sweep   | 214.0 | 215.0 |  −0.5% | 301.3 | 294.2 |   2.4% | 17/19 |
| Tiled  | Reverse | 176.5 | 173.8 |   1.5% | 210.3 | 217.8 |  −3.5% | 19/16 |
| Tiled  | Jumps   | 365.2 | 361.7 |   1.0% | 416.1 | 410.2 |   1.4% | 23/23 |
| Linear | Advance | 235.9 | 227.8 |   3.5% | 316.5 | 305.8 |   3.4% | 25/20 |
| Linear | Sweep   | 238.1 | 236.5 |   0.7% | 333.3 | 326.5 |   2.0% | 15/19 |
| Linear | Reverse | 200.9 | 199.8 |   0.5% | 252.0 | 249.5 |   1.0% | 16/17 |
| Linear | Jumps   | 395.7 | 395.1 |   0.1% | 462.0 | 460.1 |   0.4% | 18/15 |
| GL     | Advance | 229.9 | 217.2 |   5.5% | 313.3 | 312.0 |   0.4% | 27/18 |
| GL     | Sweep   | 236.1 | 232.3 |   1.6% | 344.5 | 330.9 |   4.0% | 21/19 |
| GL     | Reverse | 199.1 | 195.0 |   2.1% | 242.3 | 242.8 |  −0.2% | 18/14 |
| GL     | Jumps   | 369.2 | 363.3 |   1.6% | 438.9 | 425.4 |   3.1% | 24/22 |

## Repeat: automatic arms only

[Repeat all workloads][repeat] without the batch-only arm. Same procedure,
GL then tiled then linear, new first on even rounds and previous first on
odd rounds. Keep the two series separate, including all slow runs.

### Ledger vs `c0628b53`

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 174.5 | 164.6 |   5.7% | 218.9 | 198.6 |   9.2% | 28/29 |
| Tiled  | Sweep   | 183.5 | 184.7 |  −0.6% | 231.0 | 229.8 |   0.6% | 14/16 |
| Tiled  | Reverse | 152.1 | 152.0 |   0.1% | 180.0 | 180.6 |  −0.3% | 12/13 |
| Tiled  | Jumps   | 348.6 | 320.4 |   8.1% | 387.2 | 359.5 |   7.1% | 31/30 |
| Linear | Advance | 202.9 | 186.4 |   8.1% | 248.0 | 239.7 |   3.3% | 27/19 |
| Linear | Sweep   | 214.2 | 210.0 |   2.0% | 256.9 | 253.7 |   1.2% | 20/20 |
| Linear | Reverse | 168.5 | 168.8 |  −0.2% | 220.1 | 219.0 |   0.5% | 15/15 |
| Linear | Jumps   | 384.6 | 354.1 |   7.9% | 438.6 | 399.6 |   8.9% | 30/25 |
| GL     | Advance | 194.1 | 181.9 |   6.3% | 232.1 | 225.8 |   2.7% | 26/25 |
| GL     | Sweep   | 202.4 | 198.9 |   1.7% | 245.0 | 242.8 |   0.9% | 23/18 |
| GL     | Reverse | 168.4 | 166.2 |   1.3% | 202.3 | 204.8 |  −1.2% | 19/17 |
| GL     | Jumps   | 500.1 | 463.0 |   7.4% | 553.8 | 500.5 |   9.6% | 28/27 |

### Cards vs `c0628b53`

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 207.9 | 199.5 |   4.1% | 274.3 | 272.9 |   0.5% | 26/15 |
| Tiled  | Sweep   | 212.6 | 210.4 |   1.1% | 297.0 | 285.3 |   4.0% | 19/23 |
| Tiled  | Reverse | 173.9 | 172.7 |   0.7% | 205.8 | 203.7 |   1.0% | 17/15 |
| Tiled  | Jumps   | 362.2 | 356.9 |   1.5% | 409.5 | 403.1 |   1.6% | 24/21 |
| Linear | Advance | 235.1 | 228.2 |   2.9% | 306.8 | 296.6 |   3.3% | 27/26 |
| Linear | Sweep   | 237.3 | 235.3 |   0.8% | 333.5 | 310.2 |   7.0% | 18/25 |
| Linear | Reverse | 198.7 | 196.4 |   1.2% | 245.2 | 242.4 |   1.1% | 19/18 |
| Linear | Jumps   | 395.0 | 390.5 |   1.1% | 448.4 | 445.0 |   0.8% | 22/18 |
| GL     | Advance | 221.9 | 213.7 |   3.7% | 302.9 | 296.2 |   2.2% | 29/23 |
| GL     | Sweep   | 226.1 | 221.1 |   2.2% | 317.2 | 315.7 |   0.5% | 24/22 |
| GL     | Reverse | 189.9 | 187.9 |   1.0% | 230.1 | 225.1 |   2.2% | 15/21 |
| GL     | Jumps   | 358.4 | 350.8 |   2.1% | 411.1 | 403.2 |   1.9% | 27/22 |

## Replacement cost and deadlines

Both automatic arms had 70,866 hits in each series. Typical per-session
counts for 128 inputs plus mount, 127 hits. Reuse is in millions of pixels.

| Fixture | Trace   | Stores B | Stores N | Reuse B | Reuse N |
| ------- | ------- | -------: | -------: | ------: | ------: |
| Ledger  | Advance |       10 |       20 |   26.79 |   27.48 |
| Ledger  | Sweep   |       33 |       63 |   26.35 |   27.13 |
| Cards   | Advance |        7 |        8 |   25.67 |   25.96 |
| Cards   | Sweep   |       22 |       29 |   25.11 |   25.84 |

Across all traces the first series spent 11,321 stores instead of 6,879
for 1.5% more reused pixels. The repeat spent 11,340 instead of 6,882.
Peak charge stayed 1,835,008 B for two generations, 917,504 B on reverse.
No capture failures. Renewal denials on GL sweep rose from two to seven,
then from zero to two. All affected runs retained 127 hits. First series
ledger round 8: candidate denial, 59 stores, p95 404.9 vs 321.0 µs previous.
On round 9 another denial, but p95 275.6 vs 360.9 µs previous. These are
not matched pressure events.

Misses above 1000/240 ms, 95,232 measured events per arm per series:

- First: none previous, one new on tiled Cards jumps, one batch-only on
  tiled ledger sweep. No misses in the [six interrupted trios][busy], kept
  separate and repeated in full after `rustc` activity.
- Repeat: one previous on linear ledger reverse, five new. One on GL
  ledger jumps; the other four on tiled Cards round 17, three on advance
  and one on sweep. The new arm's p95s there were 1.92 and 2.46 ms with
  normal hit and store counts and no denials. No observed compiler at the
  group boundaries. Cause unknown; no slow VM was replaced on timing alone.

## What do snapshots save after batching?

The secondary reference B below is batched replay of the whole visible
scene without snapshot selection or residency. This compares two modes of
the **new** build in the original trios. It is not incremental progress.
All 18 reuse workloads still save time on both measures, with 558/558
median and 556/558 tail wins. The largest savings here are on ledger
reverse, where one stored image suffices for the trace.

Jumps alternate 615/15 px. There were no stores or hits. Most snapshot
paths cost a little more than the no-selection control on jumps. Any
improvement in jumps over `c0628b53` is not additional image reuse.

### Ledger vs batch only

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 321.6 | 166.7 |  48.2% | 361.4 | 205.5 |  43.1% | 31/31 |
| Tiled  | Sweep   | 325.1 | 185.4 |  43.0% | 367.7 | 232.3 |  36.8% | 31/31 |
| Tiled  | Reverse | 317.8 | 152.5 |  52.0% | 356.2 | 183.5 |  48.5% | 31/31 |
| Tiled  | Jumps   | 321.1 | 323.5 |  −0.8% | 361.9 | 364.5 |  −0.7% | 13/14 |
| Linear | Advance | 355.3 | 188.8 |  46.9% | 407.7 | 243.3 |  40.3% | 31/31 |
| Linear | Sweep   | 358.0 | 209.9 |  41.4% | 419.5 | 256.5 |  38.9% | 31/31 |
| Linear | Reverse | 350.7 | 167.4 |  52.3% | 405.4 | 219.8 |  45.8% | 31/31 |
| Linear | Jumps   | 353.3 | 357.5 |  −1.2% | 419.2 | 421.8 |  −0.6% | 10/12 |
| GL     | Advance | 428.2 | 188.5 |  56.0% | 500.8 | 235.1 |  53.0% | 31/31 |
| GL     | Sweep   | 443.1 | 206.0 |  53.5% | 512.9 | 249.5 |  51.4% | 31/31 |
| GL     | Reverse | 428.0 | 171.8 |  59.8% | 490.4 | 216.7 |  55.8% | 31/31 |
| GL     | Jumps   | 436.7 | 484.8 | −11.0% | 520.5 | 543.4 |  −4.4% |   6/7 |

### Cards vs batch only

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 338.2 | 199.1 |  41.1% | 404.0 | 270.1 |  33.1% | 31/31 |
| Tiled  | Sweep   | 375.0 | 215.0 |  42.7% | 442.9 | 294.2 |  33.6% | 31/30 |
| Tiled  | Reverse | 323.7 | 173.8 |  46.3% | 363.8 | 217.8 |  40.1% | 31/31 |
| Tiled  | Jumps   | 358.9 | 361.7 |  −0.8% | 406.2 | 410.2 |  −1.0% | 10/13 |
| Linear | Advance | 372.7 | 227.8 |  38.9% | 454.2 | 305.8 |  32.7% | 31/30 |
| Linear | Sweep   | 408.3 | 236.5 |  42.1% | 482.2 | 326.5 |  32.3% | 31/31 |
| Linear | Reverse | 355.0 | 199.8 |  43.7% | 403.0 | 249.5 |  38.1% | 31/31 |
| Linear | Jumps   | 392.2 | 395.1 |  −0.8% | 455.5 | 460.1 |  −1.0% | 11/13 |
| GL     | Advance | 352.0 | 217.2 |  38.3% | 430.6 | 312.0 |  27.5% | 31/31 |
| GL     | Sweep   | 382.7 | 232.3 |  39.3% | 478.8 | 330.9 |  30.9% | 31/31 |
| GL     | Reverse | 335.5 | 195.0 |  41.9% | 394.4 | 242.8 |  38.4% | 31/31 |
| GL     | Jumps   | 365.3 | 363.3 |   0.6% | 435.3 | 425.4 |   2.3% | 20/22 |

### Investigating GL ledger jumps

A control exceeded the 5% investigation threshold: GL ledger jump median
was 48.1 µs (11.0%) higher than batch only, p95 23.0 µs (4.4%) higher.
Automatic won only 6 and 7 pairs respectively. This is not an increase
versus the previous automatic implementation.

[Isolate the jumps][jumps] with `SCROLL_JUMPS=1` on GL ledger in 31 fresh
alternating pairs after round zero. Use this same candidate with `batch`
versus `1`, automatic first on odd rounds. Start a single session per VM,
512 events, no earlier scroll sessions. Confirm 513 candidates versus zero,
no stores or charges in either arm. No late events in 15,872 inputs per arm.

The regression did not repeat. Median went the other way, 466.7 → 427.0 µs
(batch → automatic), as did p95, 509.8 → 470.3 µs. But paired wins were
only 17 and 14. Both arms have two clusters of run medians, below 435 µs
and above 465 µs. Batch has 15/31 in the faster cluster, automatic 19/31.
In 16 pairs the two arms landed in different clusters. Moving the middle
run across that gap can swing a summary by tens of µs. No runs removed;
the cause of the two timing clusters remains unknown. **No jump win over
batched replay.**

## One-image control

With no local room for a replacement, the old renewal policy remains in
force. Ledger advance and sweep median fell 4.2–6.7 µs (2.2–3.0%) and p95
20.5–27.4 µs (5.3–6.6%), winning 96 and 112 of 124 pairs. Cards results
were mixed, including 13/31 and 14/31 p95 wins on sweep. Zero deadline
misses in 63,488 events per arm. The charge never exceeded 917,504 B.
On GL, changes in retirement timing still affect store availability. Total
hits across both layouts went from 45,543 to 45,506, denials from 1,674
to 1,677. This cap tests policy, not physical GPU memory exhaustion.

### Ledger vs `c0628b53`

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 193.5 | 189.3 |   2.2% | 379.1 | 353.9 |   6.6% | 21/28 |
| Tiled  | Sweep   | 222.0 | 215.3 |   3.0% | 386.4 | 366.0 |   5.3% | 26/29 |
| Tiled  | Reverse | 154.1 | 153.9 |   0.1% | 196.8 | 200.3 |  −1.8% | 18/17 |
| Tiled  | Jumps   | 352.8 | 328.9 |   6.8% | 415.9 | 398.5 |   4.2% | 31/20 |
| GL     | Advance | 208.2 | 203.1 |   2.5% | 464.7 | 438.9 |   5.5% | 23/27 |
| GL     | Sweep   | 232.1 | 225.5 |   2.8% | 474.5 | 447.1 |   5.8% | 26/28 |
| GL     | Reverse | 167.7 | 168.6 |  −0.5% | 208.3 | 208.2 |   0.0% | 18/18 |
| GL     | Jumps   | 499.3 | 470.3 |   5.8% | 550.5 | 518.7 |   5.8% | 25/25 |

### Cards vs `c0628b53`

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 223.0 | 220.7 |   1.0% | 361.6 | 360.1 |   0.4% | 17/17 |
| Tiled  | Sweep   | 248.1 | 245.3 |   1.1% | 398.3 | 398.5 |  −0.1% | 18/13 |
| Tiled  | Reverse | 178.6 | 177.2 |   0.8% | 219.8 | 224.1 |  −1.9% | 20/12 |
| Tiled  | Jumps   | 370.2 | 363.9 |   1.7% | 436.9 | 425.3 |   2.6% | 19/17 |
| GL     | Advance | 229.7 | 228.4 |   0.6% | 349.0 | 343.9 |   1.5% | 19/21 |
| GL     | Sweep   | 255.0 | 249.5 |   2.1% | 386.7 | 383.3 |   0.9% | 24/14 |
| GL     | Reverse | 191.9 | 188.9 |   1.6% | 228.7 | 228.4 |   0.1% | 22/20 |
| GL     | Jumps   | 358.0 | 352.3 |   1.6% | 406.8 | 403.0 |   0.9% | 23/19 |

## What was measured

`534ab297` adds a diagnostic control. On PRIME, `EMERGE_BENCH_PORT=batch`
uses the same scene eligibility and warm glyph painter as automatic replay.
It does not select scrollports or consult residency, run a capture callback
or composite stored pixels. This is **not** the unbatched pixel oracle and
not `EMERGE_BENCH_PORT_BYTES=0`, which bypasses batching. The timed control
and new automatic arm use the exact same `04620f5e` binary. The earlier
[headless input improvement][input] is present in all arms.

`04620f5e` changes two costs, still only behind `bench-diagnostics`:

- A fixed table of 256 slots checks the complete bundled face, size bits
  and glyph id before falling back to the hash table. A collision, even
  between sizes of one glyph, is not a match. Slots share both geometry
  buffers with the outline FIFO, never pin a run or scene, and clear on
  eviction. Only a batching painter allocates the table. The fixed slot
  metadata is additional CPU memory, not GPU snapshot credit. The FIFO
  retains its existing 2 MiB geometry and 2,048-entry limits. Empty clips
  skip glyph dispatch. Both diagnostic arms already reject custom font
  catalogs, so neither needs per-run strike lookup for custom paths.
- On a verified hit during continuing motion away from an anchor, project
  one more step of the same size. Count rows still visible then, already
  fully captured on the advancing side if we renew **now**, but not fully
  covered by the old band. Previously the comparison used the overlap with
  the last frame, which can still exclude a row the current image covers.
  Rows only partly covered at the new edge still need direct drawing.

The GPU renewal trial prices each such row at 100 ns per glyph plus 650 ns
per command capped by glyph count. Require three uses to repay a 0.07 ns
per pixel copy (15.6 µs here). These are trial weights, **not** measured
GPU execution times or a calibrated model for other devices. In a short
instrumented tiled screen before the change, warm batched replay without
snapshots submitted about 1,189 glyphs in 84 runs on ledger advance, but
only 398 glyphs in 131 runs on Cards. The CPU paint callbacks averaged
about 168 and 151 µs respectively, including non-text work and diagnostic
logging. A glyph count alone does not capture dispatch cost.

This changes neither initial admission nor hit thresholds. The GPU trial
only applies if the owner limit could hold two generations. One-image
owners and CPU still price renewal as before. Prediction never authorizes
reuse: require matching ordered contributors and the actual clip on the
next hit. Replacement still has to claim credit, pass pressure checks and
retain the old charge until completion. No larger image, new wait or
change to lease ownership, input, overlays or the linear fallback.

## Correctness

On RX 7900 XTX and Raphael, each with tiled and linear Vulkan and linear
GL, [check the acquired exports][handoff] against an independent unbatched
painter. No producer readbacks. All 20,880 frame comparisons passed:

- 6,192 batch-only results with no candidates, hits or stores. Per GPU and
  layout: 31,128 combined runs on Cards and 42,293 on ledger, versus zero
  in the oracle.
- 12,384 automatic scroll results, including the one-image cap, plus 2,304
  edit, limit, reversal and pressure comparisons. Recheck all 12 pinned
  exports after teardown. No byte differences.

Both GPUs also passed the linear and tiled Vulkan counter regressions and
EGL import. Rust passed 1,130 default and 1,184 dual-API release tests.
Strict Clippy, formatting and individual API checks passed. Raster-only
diagnostics retain the unused `LayerCache::visible` warning. Mix passed
1,634/1,635, seed 61554. The existing `diagnostics_test.exs:68` assertion
does not accept the ambiguous two-device error on this host.

## Reproduction

Use the [wheel harness][wheel], [fixtures and modifiers][fixtures] and
[previous setup][input]. Matching release builds, locked, feature set
`wayland-all,presentation-probes,bench-diagnostics`:

```text
c0628b5329027006a8e6a4eecb94b4232bf5bd78  previous automatic
534ab2979ad3085c0cefe2c1a527070ab89d7b9f  control implementation
04620f5ea615c356a411bf75706e64f6a36d091a  new automatic and batch only
```

Under `scripts/performance-lock.sh exclusive` on a Ryzen 9 7950X, pin
fresh VMs to cores 4–7, `+S 4:4`. Use one PRIME credit on renderD128.
Match each output offer: `0200000028a01f04` tiled Vulkan, `0` linear Vulkan
or `0` GL. For each layout run ledger then Cards each round. Rotate the
first arm in this cycle: previous automatic, new batch only, new automatic.
Both automatic arms use `EMERGE_BENCH_PORT=1`. Leave the byte limit unset.
Repeat tiled and GL with `EMERGE_BENCH_PORT_BYTES=917504` in the two
automatic arms only, alternating order. Discard round zero. Sample `rustc`
before each group and after every VM. Rerun whole interrupted groups.

Each trace uses a fresh 584×506 session, 100,000 FPS ceiling and 128 events,
one outstanding. Time wheel input through actual PRIME receipt. Exclude
mount, descriptor checks, lease release and teardown. Counters include
mount. GL may deliver a fence before completion; Vulkan already waits.
These are not scanout measurements. Raw times in ns: [default][csv],
[repeat][repeat], [one image][single], [isolated jumps][jumps] and
[interrupted trios][busy]. Boundary sampling can miss short builds and
other system activity. The busy file has four rows per interrupted trio.

[input]: port-input.md
[fixtures]: port-gpu.md
[handoff]: ../../../native/emerge_skia/src/session/prime_output/scroll_test.rs
[wheel]: ../../../bench/scroll_frames.exs
[csv]: port-edges.csv
[single]: port-edges-single.csv
[repeat]: port-edges-repeat.csv
[jumps]: port-edges-jumps.csv
[busy]: port-edges-busy.csv
