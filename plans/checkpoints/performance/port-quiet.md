# PRIME early allocation: Vulkan and one-image retest

**Default-budget Vulkan improved more consistently than before.** In two
31-round series against `04620f5e`, seven of eight advance and sweep cases
had lower median and p95 summaries both times. Not all are convincing
paired wins. Tiled ledger sweep still split on repeat. One-image results
remain inconsistent. No renderer or policy changes from this retest.

The host was **not** idle throughout. Other builds and tests resumed.
Set aside and repeated 22 interrupted trios and one pair. No 240 Hz
misses on either timing boundary across 984,064 measured inputs in
completed groups, all arms including the extra linear control. Separately,
**one timeout** on tiled Vulkan with the retained policy. Do not count
that attempt as a successful delivery or treat zero late intervals in
completed groups as a reliability pass.

## Default-budget Vulkan

`6f9bb72e` prepares a charged, unpainted output after the previous
credit returns. Compare to `04620f5e` for the incremental effect. Of
248 paired advance and sweep results per series, the trial won:

| Series | Timing           | Median | P95 | Both |
| ------ | ---------------- | -----: | --: | ---: |
| First  | Wheel to receipt |    201 | 172 |  152 |
| Repeat | Wheel to receipt |    199 | 151 |  132 |
| First  | Release interval |    201 | 170 |  151 |
| Repeat | Release interval |    199 | 151 |  132 |

- **Linear sweeps** improved on both fixtures twice. Ledger saved
  5.5 / 5.0 µs (median / p95), then 5.1 / 5.3 µs. Cards saved
  3.6 / 13.2 µs, then 5.7 / 17.4 µs. Cards advance median moved only
  1.1 and 1.9 µs, with 18 and 17 paired wins. Against the retained
  build in the first series it saved just 0.1 µs. Treat as uncertain.
- **Tiled ledger sweep** median fell 8.3 and 6.5 µs. The first p95
  saving of 10.9 µs became a 0.3 µs loss (239.5 → 239.9 µs) with
  16 p95 wins. Tiled ledger advance also won only 16 repeat tails.
  Tiled Cards sweep p95 saved 4.9 then 1.6 µs, 20 and 18 wins.
- Against `d6ddb844` in the first series: 201 / 176 / 154 wins. Against
  `c0628b53` in the second: 226 / 169 / 161. Both had higher summaries
  on all eight cases. The earlier reference also lacks edge pricing and
  the glyph index, so that comparison does not isolate allocation.
- Ledger jumps lost up to 1.5% p95 without preparing any targets.
  First-series linear Cards reversal split; repeat improved. Do not
  infer an across-the-board speedup from the advance and sweep results.

Both `04620f5e` and the trial had 47,244 hits, 7,564 stores and zero
credit denials per series. Peak snapshot charge 1,835,008 B. The trial
used 29,094 of 29,466 and 27,872 of 28,243 prepared outputs. No failed
preparations, capture failures or pressure trims. The gains were not
from additional pixel reuse. Neither retest supersedes the [earlier
mixed series][ahead] or establishes that other workers caused them.

## One-image budget

**No general win.** Against `04620f5e`, the unrestricted trial won 301
of 372 advance and sweep medians, 196 tails and both in 179 pairs. The
repeat won 285 / 192 / 167. Release cycles gave 302 / 197 / 180 and
285 / 190 / 165. Against `d6ddb844`: 301 / 205 / 182, then 292 / 187 / 165
for delivery. The median gains alone are not enough.

- Vulkan: 182 / 124 / 108 vs `04620f5e` out of 248, then 174 / 121 / 102.
  All eight advance and sweep p95 summaries rose on repeat. Ledger p95
  rose on both layouts and traces in both series. No change in snapshot
  behavior per layout per arm: 22,785 hits, 1,023 captures, 837 denials.
- GL: 119 / 72 / 71 out of 124, then 111 / 71 / 65. The previous 51–54%
  ledger tail regressions did **not** recur. But advance p95 still rose
  3.1 then 2.8 µs; sweep saved 0.2 then lost 4.3 µs. Cards sweep was a
  local positive: saved 10.4 then 11.3 µs median, 3.3 then 12.9 µs p95.
  Both metrics also fell against the retained build on Cards sweep.
- GL ledger sessions still split. With the trial, 10 of 62 advance and
  sweep sessions lost at least eight candidates in the first series and
  18 in the second. Against `04620f5e` the counts were 10 and 15. For
  these two arms every such session had p95 above 600 µs, no other did.
  This is consistent with the earlier cold bypass observation, not proof
  of a cause. No sessions were dropped for bypassing.
- Total hits `04620f5e` → trial: 68,241 → 68,225 and 68,076 → 68,111.
  Captures 3,053 → 3,059 and 3,044 → 3,043. Denials 2,520 → 2,519 and
  2,521 → 2,519. Trial used 45,111 / 45,486 and 44,732 / 45,108 prepared
  outputs. Peak 917,504 B. No preparation or capture failures or trims.
  No late deliveries or cycles in 95,232 completed inputs per arm per
  series. The failed trio below is separate.

### Linear Cards tail check

At one-image credit, advance p95 went from a 13.1 µs saving to a
27.4 µs loss (7.8%) vs `04620f5e`. In repeat rounds 24 and 25, all
three p95s exceeded 490 µs. In round 25 `d6ddb844` reached 1,024 µs.
All of these sessions still had 129 candidates, 123 hits, five captures
and four denials. Kept all observations. No demonstrated cause.

[Linear Cards alone][control], same budget and 31 alternating pairs
(`prev new`), found another split. Median fell 243.1 → 238.7 µs (1.8%),
p95 rose 367.9 → 382.2 µs (3.9%). Wins 25 / 20 / 17: a majority of
paired tail wins did not imply a lower median session p95. Sweep p95
also rose 8.0 µs (1.9%). Both arms recorded 11,470 hits, 434 stores and
341 denials, peak 917,504 B. Trial used 4,166 of 4,228 prepared outputs.
No late events or cycles in 15,872 inputs per arm. The earlier 7.8%
regression was not stable, but neither was the first series' gain.

## Delivery failure

[Failed trio][failures]: first one-image series, tiled Vulkan ledger
round 2, `d6ddb844`, reverse. Five seconds without a frame, after 40
candidates including mount, 38 hits and one store. No denials, trims or
capture failures. The trial and `04620f5e` finished. Preserved all three
attempts separately and reran the entire trio. Blank timing cells are
not zero. A timeout is a delivery failure, not a fast frame.

Unlike the [two previous timeouts][ahead], this one was not on GL.
Vulkan **never** prepares early in `d6ddb844`. Neither GL nor early
allocation is necessary for this symptom. That does not identify a
common cause. No relay or lease-reservation trace at failure; keep
rollout blocked.

[control]: port-quiet-tight-control.csv

## Paired results

Savings are baseline minus trial in µs, then as a percentage of the
baseline. Negative means slower. Compare the median of 31 session p50s
and the median of 31 session p95s separately. Wins count strictly lower
p50 / p95 / both in the same round, each out of 31. L = ledger, C =
Cards. Tile and Lin are Vulkan; GL is OpenGL. Jumps never prepared an
output. All completed slow runs and credit denials stay in the data.

### Default Vulkan vs `04620f5e`

| Trace   | Target | P50 µs |  P50 % | P95 µs |  P95 % |     Wins |
| ------- | ------ | -----: | -----: | -----: | -----: | -------: |
| Sweep   | L/Tile |    8.3 |   4.5% |   10.9 |   4.8% | 27/23/22 |
| Sweep   | L/Lin  |    5.5 |   2.6% |    5.0 |   2.0% | 27/21/19 |
| Sweep   | C/Tile |   10.1 |   4.7% |    4.9 |   1.7% | 28/20/20 |
| Sweep   | C/Lin  |    3.6 |   1.5% |   13.2 |   4.3% | 20/23/16 |
| Advance | L/Tile |    7.0 |   4.2% |   12.2 |   6.0% | 26/25/22 |
| Advance | L/Lin  |    4.4 |   2.4% |    6.4 |   2.7% | 26/17/17 |
| Advance | C/Tile |    9.7 |   4.8% |    6.0 |   2.2% | 29/21/20 |
| Advance | C/Lin  |    1.1 |   0.5% |    6.4 |   2.2% | 18/22/16 |
| Reverse | L/Tile |    6.0 |   4.0% |    3.2 |   1.8% | 29/24/23 |
| Reverse | L/Lin  |    2.4 |   1.5% |    7.7 |   3.6% | 23/16/13 |
| Reverse | C/Tile |    4.2 |   2.4% |    4.8 |   2.3% | 24/21/19 |
| Reverse | C/Lin  |   −0.9 |  −0.5% |    1.4 |   0.6% | 16/15/11 |
| Jumps   | L/Tile |   −1.3 |  −0.4% |   −5.5 |  −1.5% |  11/11/5 |
| Jumps   | L/Lin  |   −3.6 |  −1.0% |   −0.3 |  −0.1% | 14/15/11 |
| Jumps   | C/Tile |    0.9 |   0.3% |    2.6 |   0.6% | 19/12/10 |
| Jumps   | C/Lin  |    1.5 |   0.4% |    0.5 |   0.1% | 17/16/13 |

### Default Vulkan repeat vs `04620f5e`

| Trace   | Target | P50 µs |  P50 % | P95 µs |  P95 % |     Wins |
| ------- | ------ | -----: | -----: | -----: | -----: | -------: |
| Sweep   | L/Tile |    6.5 |   3.5% |   −0.3 |  −0.1% | 27/16/15 |
| Sweep   | L/Lin  |    5.1 |   2.4% |    5.3 |   2.0% | 19/20/17 |
| Sweep   | C/Tile |    8.4 |   3.9% |    1.6 |   0.5% | 29/18/17 |
| Sweep   | C/Lin  |    5.7 |   2.4% |   17.4 |   5.2% | 23/20/16 |
| Advance | L/Tile |    8.2 |   4.9% |    7.6 |   3.3% | 28/16/15 |
| Advance | L/Lin  |    8.2 |   4.3% |   10.1 |   4.0% | 29/19/19 |
| Advance | C/Tile |    6.0 |   2.9% |    2.9 |   1.0% | 27/21/19 |
| Advance | C/Lin  |    1.9 |   0.8% |   23.5 |   7.3% | 17/21/14 |
| Reverse | L/Tile |    6.6 |   4.4% |   23.7 |  11.0% | 28/19/18 |
| Reverse | L/Lin  |    3.9 |   2.3% |    6.5 |   2.8% | 22/16/13 |
| Reverse | C/Tile |    4.0 |   2.3% |    7.9 |   3.5% | 26/19/16 |
| Reverse | C/Lin  |    2.4 |   1.2% |    5.4 |   2.1% | 18/18/16 |
| Jumps   | L/Tile |   −3.6 |  −1.1% |   −4.4 |  −1.1% |   7/14/4 |
| Jumps   | L/Lin  |   −2.1 |  −0.6% |   −0.7 |  −0.2% | 16/14/10 |
| Jumps   | C/Tile |   −0.6 |  −0.2% |    7.5 |   1.7% | 15/16/11 |
| Jumps   | C/Lin  |    1.7 |   0.4% |   −1.5 |  −0.3% | 20/16/12 |

### One image vs `04620f5e`

| Trace   | Target | P50 µs |  P50 % | P95 µs |  P95 % |     Wins |
| ------- | ------ | -----: | -----: | -----: | -----: | -------: |
| Sweep   | L/Tile |   12.8 |   6.1% |   −3.3 |  −1.0% | 28/13/13 |
| Sweep   | L/Lin  |    3.1 |   1.4% |   −1.8 |  −0.5% |   21/8/6 |
| Sweep   | L/GL   |   11.0 |   4.9% |    0.2 |   0.1% | 29/20/20 |
| Sweep   | C/Tile |    6.4 |   2.7% |    2.5 |   0.6% | 27/16/16 |
| Sweep   | C/Lin  |    3.0 |   1.1% |    1.1 |   0.3% | 21/14/13 |
| Sweep   | C/GL   |   10.4 |   4.2% |    3.3 |   0.9% | 30/22/21 |
| Advance | L/Tile |    4.8 |   2.6% |   −2.5 |  −0.7% | 26/15/15 |
| Advance | L/Lin  |    1.6 |   0.8% |   −4.1 |  −1.1% |  16/12/9 |
| Advance | L/GL   |   11.7 |   5.8% |   −3.1 |  −0.7% | 31/14/14 |
| Advance | C/Tile |    9.0 |   4.1% |   18.0 |   5.3% | 26/23/21 |
| Advance | C/Lin  |    3.2 |   1.4% |   13.1 |   3.8% | 17/23/15 |
| Advance | C/GL   |   10.4 |   4.6% |    0.2 |   0.1% | 29/16/16 |
| Reverse | L/Tile |    5.8 |   3.8% |    1.8 |   1.0% | 23/18/16 |
| Reverse | L/Lin  |    0.8 |   0.5% |    1.3 |   0.6% | 20/19/16 |
| Reverse | L/GL   |    4.4 |   2.7% |    6.3 |   3.2% | 23/23/19 |
| Reverse | C/Tile |    5.3 |   3.0% |    3.7 |   1.8% | 24/18/17 |
| Reverse | C/Lin  |    2.5 |   1.3% |    0.9 |   0.4% | 14/18/10 |
| Reverse | C/GL   |   10.6 |   5.6% |    9.2 |   4.0% | 28/27/25 |
| Jumps   | L/Tile |   −3.9 |  −1.2% |    0.6 |   0.2% |   7/18/5 |
| Jumps   | L/Lin  |   −4.1 |  −1.2% |   −2.8 |  −0.7% |  13/13/9 |
| Jumps   | L/GL   |   −3.0 |  −0.6% |   −0.1 |  −0.0% | 15/17/13 |
| Jumps   | C/Tile |   −0.4 |  −0.1% |   −0.5 |  −0.1% | 16/17/13 |
| Jumps   | C/Lin  |   −0.2 |  −0.1% |    4.5 |   1.0% |  14/14/9 |
| Jumps   | C/GL   |   −0.5 |  −0.1% |   −3.3 |  −0.8% | 15/15/11 |

### One image repeat vs `04620f5e`

| Trace   | Target | P50 µs |  P50 % | P95 µs |  P95 % |     Wins |
| ------- | ------ | -----: | -----: | -----: | -----: | -------: |
| Sweep   | L/Tile |   10.2 |   4.8% |   −1.7 |  −0.5% | 26/16/13 |
| Sweep   | L/Lin  |    2.9 |   1.3% |   −0.3 |  −0.1% | 23/17/16 |
| Sweep   | L/GL   |   10.6 |   4.7% |   −4.3 |  −1.0% | 28/16/15 |
| Sweep   | C/Tile |    5.4 |   2.2% |   −1.8 |  −0.5% | 24/16/15 |
| Sweep   | C/Lin  |   −0.6 |  −0.2% |   −1.1 |  −0.3% | 18/15/12 |
| Sweep   | C/GL   |   11.3 |   4.5% |   12.9 |   3.3% | 29/22/20 |
| Advance | L/Tile |    4.4 |   2.4% |   −1.9 |  −0.5% | 22/16/13 |
| Advance | L/Lin  |    3.6 |   1.7% |   −0.6 |  −0.2% | 26/12/11 |
| Advance | L/GL   |   10.5 |   5.1% |   −2.8 |  −0.6% | 28/16/15 |
| Advance | C/Tile |    3.4 |   1.5% |   −7.3 |  −2.1% | 23/15/14 |
| Advance | C/Lin  |   −2.9 |  −1.2% |  −27.4 |  −7.8% |  12/14/8 |
| Advance | C/GL   |   10.3 |   4.5% |    8.3 |   2.4% | 26/17/15 |
| Reverse | L/Tile |    5.1 |   3.4% |    1.6 |   0.9% | 26/18/17 |
| Reverse | L/Lin  |    1.8 |   1.1% |   −0.7 |  −0.3% | 19/17/12 |
| Reverse | L/GL   |    5.8 |   3.5% |   13.9 |   6.7% | 24/26/20 |
| Reverse | C/Tile |    6.8 |   3.9% |    2.5 |   1.2% | 26/19/18 |
| Reverse | C/Lin  |    4.3 |   2.2% |    0.5 |   0.2% |  22/11/8 |
| Reverse | C/GL   |    9.8 |   5.1% |    8.4 |   3.7% | 28/23/22 |
| Jumps   | L/Tile |   −1.8 |  −0.6% |   −0.3 |  −0.1% | 14/16/12 |
| Jumps   | L/Lin  |   −0.2 |  −0.1% |    4.9 |   1.2% |  16/16/9 |
| Jumps   | L/GL   |   −4.3 |  −0.9% |  −11.2 |  −2.2% |  11/11/7 |
| Jumps   | C/Tile |   −1.5 |  −0.4% |   −5.5 |  −1.3% |   12/6/4 |
| Jumps   | C/Lin  |    0.8 |   0.2% |    1.7 |   0.4% | 16/14/10 |
| Jumps   | C/GL   |    0.1 |   0.0% |   −1.2 |  −0.3% | 16/18/12 |

## Interrupted groups

- [vk: 2 trios][busy-vk]
- [tight: 15 trios][busy-tight]
- [tight2: 4 trios][busy-tight2]
- [vk2: 1 trio][busy-vk2]
- [tight-control: 1 pair][busy-tight-control]

## Method

Retest only. No renderer, build, input or harness changes. Reused the
archived release NIFs from [the previous experiment][ahead], checked
SHA-256 identities and matching wrapper and relay modules. All arms
use the same [wheel harness][wheel] and `EMERGE_BENCH_PORT=1`.

| CSV arm | Revision   | Policy on the paths in this retest             |
| ------- | ---------- | ---------------------------------------------- |
| prev    | `04620f5e` | Previous automatic, allocate at draw time      |
| gated   | `d6ddb844` | Retained policy, no early allocation here      |
| prior   | `c0628b53` | Earlier automatic, before GPU edge pricing     |
| new     | `6f9bb72e` | Trial: prepare a fresh output on credit return |

`new` means the unrestricted trial, **not** the latest commit. No
arm reused a leased output. The 917,504 B cap fits one 891,520 B
snapshot after rounding, not two. This tests a local snapshot limit,
not physical GPU exhaustion. The separate output credit stayed at one.

- RX 7900 XTX renderD128, 584×506, 100,000 FPS cap, cores 4–7 on a
  Ryzen 9 7950X, `+S 4:4`, `scripts/performance-lock.sh exclusive`.
  Same offer per trio: `0200000028a01f04` tiled Vulkan, `0` linear
  Vulkan or `0` OpenGL. Same [Cards and ledger uploads][fixtures].
- Fresh VM per arm, fresh session per trace. Ledger then Cards. Discard
  round zero, measure 31 matched trios each time. Rotate the first arm
  by round. [Default][vk]: tiled then linear, `prev gated new`.
  [One image][tight]: GL, tiled, linear, same rotation. [Repeat one
  image][tight2] in reverse layout order with `new gated prev`.
  [Repeat default][vk2]: linear then tiled, `new prior prev`. Retain
  `04620f5e` in every trio to compare the same pair across series.
- 128 inputs per trace, one pending at a time. Wheel submission through
  actual receipt. No mount, descriptor checks, lease release or teardown
  in the primary timer. The `cycle_` columns include the checks and
  release calls. GL can deliver a pending sync file; Vulkan waits for
  completion. Neither measures scanout. Times in CSV are ns. Counters
  include mount. No pooling of events across VMs.
- Checked for `rustc` and Mix build/test activity before groups and after
  VMs. An unrelated Rust test executable outlived its compiler. Set aside
  the entire overlapping GL interval, including both fixtures for rounds
  13–18, and extended checks to Cargo and the Rust test runner. Repeated
  whole affected trios, not selected arms. This was not a guaranteed idle
  host: boundary checks can miss other activity. No timing-based exclusions.

[ahead]: port-ahead.md
[fixtures]: port-gpu.md
[wheel]: ../../../bench/scroll_frames.exs
[vk]: port-quiet-vk.csv
[vk2]: port-quiet-vk2.csv
[tight]: port-quiet-tight.csv
[tight2]: port-quiet-tight2.csv
[failures]: port-quiet-failures.csv
[busy-vk]: port-quiet-vk-busy.csv
[busy-tight]: port-quiet-tight-busy.csv
[busy-tight2]: port-quiet-tight2-busy.csv
[busy-vk2]: port-quiet-vk2-busy.csv
[busy-tight-control]: port-quiet-tight-control-busy.csv
