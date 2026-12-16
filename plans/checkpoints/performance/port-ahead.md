# Preparing a fresh PRIME output after credit return

**Faster completed GL frames, not a rollout pass.** Three sets of matched
runs support preparing an unpainted output during rapid GL reuse. Keep
that optimization only when the owner can fund two snapshot generations.
Vulkan and tighter budgets did not reliably improve at both percentiles.
Two VMs timed out, including one on the retained path. Do not enable this
by default. Resolve delivery reliability before extending the optimization.

## Retained policy: `d6ddb844`

[31 rotating trios][gated] on OpenGL, default budget, after restricting
`6f9bb72e` based on the two series below. No changes to input, snapshot
pricing or capture. This saves **delivery time**, not additional drawing.
Compare the same automatic renderer and same output layout in all arms.

- Against `04620f5e`, the 11 px sweeps saved 13.9 µs median and 10.6 µs
  p95 on ledger; 16.8 and 23.9 µs on Cards. Won 60/62 medians, 49 tails
  and 48 jointly. Including lease release still saved 13.7 and 10.7 µs
  on ledger, 16.7 and 23.8 µs on Cards, with the same win counts.
- The 3 px advances saved 11.7–12.8 µs median, 12.1–19.5 µs p95. Won
  58/62 medians, 54 tails and 52 jointly. Across both traces, 118/124
  medians, 103 tails and 100 jointly. Against the other reference,
  `c0628b53`, won 122, 111 and 110. Reversals improved; jumps did not
  reliably improve against the latest reference. No jump prepared early.
- `04620f5e` and N: 23,622 hits each, 3,748 → 3,750 captures, ten denials
  each, no capture failures. Peak charge 1,835,008 B as before. Used
  22,525 of 22,711 prepared outputs. No preparation failures. No late
  deliveries among 31,744 events per arm in the **completed** trios.
  One N ledger reverse release interval exceeded 4.167 ms.
- [One-image control][guard] vs `04620f5e`: **zero** early allocations,
  22,257 → 22,283 hits, 865 → 872 denials, 917,504 B peak. No misses in
  31,744 events per arm. On advance and sweep 64/124 medians, 62 tails,
  43 jointly: not a win. Ledger tails swung the other way. Cards sweep
  p95 rose 29.5 µs (7.0%); 10 → 14 sessions skipped at least eight
  candidates and every such session exceeded 425 µs p95. Even with all
  129 candidates, mean session p95 rose 410.0 → 417.4 µs. No evidence
  of preparation on that path. Pending retirement needs separate work.

### Delivery failure

The first GL ledger round 28 ran `c0628b53` then `d6ddb844`. N timed out
waiting five seconds for a sweep frame. It reported 82 candidates, 80
hits, 40 stores, 76 early allocations, 75 used, no denial or allocation
failure. Its completed reverse and advance were 164.2/202.9 and
175.2/233.5 µs median/p95. Count one failed VM **in addition** to the
completed results; restarted the whole trio. The unrestricted trial also
timed out once on a jump with zero preparations. See [attempts][failures].

One possible drop is reproducible in isolation. `VideoInterop` 0.1.3
executes release on a separate process. A native credit can return before
`LeaseOwner` removes the releasing lease. With one credit, hold the release
callback just before returning: stats show zero holders but one active
lease. A new `issue` returns `{:error, {:caller_owned, :capacity}}` and
succeeds after callback retirement. The [relay][relay] currently releases
an unissued token on that error. Neither timeout traced the reservation
reply, so this does **not** establish their cause. Next trace the receipt,
publication, credit return and issue result together. Do not bypass
ownership or increase capacity to conceal a drop.

### Reading the tables

Wheel input to matching frame receipt in µs. B is the named baseline,
N is `d6ddb844` in the next three tables. Wins = lower median / lower
p95 in matched rounds out of 31. L = ledger, C = Cards. Use `d6ddb844`
for the next GL default-budget comparison; keep `04620f5e` and
`c0628b53` wherever faster. A dropped frame is not a speedup.

### Retained GL policy vs `04620f5e`

| Trace   | Target | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------- | ------ | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Sweep   | L/GL   | 206.4 | 192.6 |   6.7% | 261.3 | 250.7 |   4.0% | 30/23 |
| Sweep   | C/GL   | 235.8 | 219.1 |   7.1% | 336.6 | 312.8 |   7.1% | 30/26 |
| Advance | L/GL   | 191.9 | 180.2 |   6.1% | 240.9 | 228.7 |   5.0% | 29/26 |
| Advance | C/GL   | 223.5 | 210.6 |   5.7% | 312.7 | 293.3 |   6.2% | 29/28 |
| Reverse | L/GL   | 174.9 | 164.4 |   6.0% | 223.7 | 210.5 |   5.9% | 26/23 |
| Reverse | C/GL   | 198.8 | 191.7 |   3.6% | 246.7 | 240.1 |   2.7% | 23/22 |
| Jumps   | L/GL   | 485.2 | 491.0 |  −1.2% | 565.4 | 558.1 |   1.3% | 12/18 |
| Jumps   | C/GL   | 367.9 | 368.3 |  −0.1% | 433.8 | 439.6 |  −1.3% | 10/16 |

### Retained GL policy vs `c0628b53`

| Trace   | Target | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------- | ------ | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Sweep   | L/GL   | 214.5 | 192.6 |  10.2% | 268.3 | 250.7 |   6.6% | 31/27 |
| Sweep   | C/GL   | 236.5 | 219.1 |   7.4% | 338.8 | 312.8 |   7.7% | 29/26 |
| Advance | L/GL   | 203.3 | 180.2 |  11.3% | 256.9 | 228.7 |  11.0% | 31/29 |
| Advance | C/GL   | 230.2 | 210.6 |   8.5% | 320.2 | 293.3 |   8.4% | 31/29 |
| Reverse | L/GL   | 174.8 | 164.4 |   6.0% | 221.4 | 210.5 |   4.9% | 29/23 |
| Reverse | C/GL   | 198.8 | 191.7 |   3.6% | 248.8 | 240.1 |   3.5% | 26/21 |
| Jumps   | L/GL   | 519.1 | 491.0 |   5.4% | 602.2 | 558.1 |   7.3% | 29/24 |
| Jumps   | C/GL   | 372.8 | 368.3 |   1.2% | 451.0 | 439.6 |   2.5% | 17/16 |

### Retained GL policy, one image vs `04620f5e`

| Trace   | Target | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------- | ------ | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Sweep   | L/GL   | 241.5 | 241.2 |   0.1% | 751.9 | 502.2 |  33.2% | 17/15 |
| Sweep   | C/GL   | 265.0 | 262.3 |   1.0% | 419.8 | 449.3 |  −7.0% | 16/12 |
| Advance | L/GL   | 215.9 | 215.0 |   0.4% | 744.7 | 480.3 |  35.5% | 15/18 |
| Advance | C/GL   | 239.1 | 239.6 |  −0.2% | 380.6 | 374.4 |   1.6% | 16/17 |
| Reverse | L/GL   | 176.4 | 177.2 |  −0.5% | 230.6 | 226.1 |   1.9% | 14/14 |
| Reverse | C/GL   | 199.7 | 198.4 |   0.6% | 251.2 | 246.6 |   1.8% | 19/19 |
| Jumps   | L/GL   | 486.8 | 463.0 |   4.9% | 570.5 | 553.0 |   3.1% | 19/21 |
| Jumps   | C/GL   | 367.7 | 366.7 |   0.3% | 441.5 | 436.8 |   1.1% | 15/14 |

## Why restrict the experiment?

The primary target was 11 px sweeps on Cards and ledger against `04620f5e`.
Keep `c0628b53` wherever faster. Also test 3 px advances, reversals, jumps
and a one-image budget. Two default-budget series, each with 31 measured
rounds. Positive savings favour the candidate `6f9bb72e`.

- **GL sweeps:** against `04620f5e`, median won 59/62 pairs both times,
  p95 and both metrics together won 49 then 46. Against `c0628b53` in
  the first series: 61 medians, 48 tails and 48 joint wins. The gains
  persisted when including lease release in the timing boundary.
- **GL advances:** 58/62 medians, 51 tails and 48 joint wins; repeat
  53, 51 and 45. Reversals also improved. Do not extrapolate to jumps:
  the new path never allocated ahead without overlap hits.
- **Vulkan sweeps:** the medians moved down, but neither layout passed
  the paired tail check on both fixtures. Linear ledger p95 *increased*
  by 9.4 then 2.5 µs. Tiled ledger p95 saved 2.4 then 35.7 µs, but won
  only 16 then 18 pairs and lost 2.4 µs against `c0628b53`. Tiled Cards
  p95 won 15 then 16. No general Vulkan win.
- **Vulkan advances:** the best evidence is tiled Cards, saving 11.1
  then 11.0 µs median and 17.9 then 21.9 µs p95. Even there only 17
  then 15 pairs won both. Linear Cards p95 regressed in the first
  series and reversed in the repeat. Keep the earlier references.

Absolute GL savings against `04620f5e`, in µs. Each cell compares the
medians of the 31 session percentiles within **one** series:

| Scene  | Trace   | P50  | P95  | Repeat P50 | Repeat P95 |
| ------ | ------- | ---: | ---: | ---------: | ---------: |
| Cards  | Sweep   | 11.8 | 16.3 |       14.1 |       36.0 |
| Ledger | Sweep   | 13.5 | 20.7 |       17.2 |       10.7 |
| Cards  | Advance | 15.0 | 32.5 |       12.3 |       27.4 |
| Ledger | Advance | 12.4 |  9.9 |       14.3 |       18.6 |

Across all six default-budget sweeps, the new arm won 155/186 medians,
117 tails and 102 jointly. Repeat: 150, 109 and 100. Including advances:
302/372, 237 and 206; repeat 287, 231 and 197. These totals do not turn
split workloads into wins. `6f9bb72e` is the unrestricted trial, **not**
the retained policy. Investigate Vulkan tail costs separately from
allocation timing.

## Unrestricted trial: delivered times

µs from wheel input to matching frame receipt. B is the comparison in
each heading, N is `6f9bb72e`. Savings are `100 × (1 − N / B)` before
rounding. Wins are strictly lower median / strictly lower p95 out of 31.
L = ledger, C = Cards, Tile and Lin = tiled and linear Vulkan.

### First series vs `04620f5e`

| Trace   | Target | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------- | ------ | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Sweep   | L/Tile | 192.8 | 185.0 |   4.1% | 336.0 | 333.6 |   0.7% | 25/16 |
| Sweep   | L/Lin  | 216.9 | 210.9 |   2.8% | 333.1 | 342.5 |  −2.8% | 23/17 |
| Sweep   | L/GL   | 210.9 | 197.4 |   6.4% | 282.1 | 261.4 |   7.3% | 30/23 |
| Sweep   | C/Tile | 225.5 | 217.5 |   3.5% | 375.1 | 373.0 |   0.6% | 28/15 |
| Sweep   | C/Lin  | 244.3 | 240.8 |   1.4% | 395.9 | 386.0 |   2.5% | 20/20 |
| Sweep   | C/GL   | 234.4 | 222.6 |   5.0% | 337.0 | 320.7 |   4.8% | 29/26 |
| Advance | L/Tile | 175.0 | 166.0 |   5.1% | 315.6 | 301.3 |   4.5% | 26/18 |
| Advance | L/Lin  | 194.4 | 187.6 |   3.5% | 337.3 | 342.3 |  −1.5% | 19/18 |
| Advance | L/GL   | 193.9 | 181.6 |   6.4% | 244.4 | 234.5 |   4.1% | 28/23 |
| Advance | C/Tile | 212.6 | 201.5 |   5.2% | 371.2 | 353.3 |   4.8% | 25/20 |
| Advance | C/Lin  | 233.5 | 232.2 |   0.5% | 362.6 | 390.6 |  −7.7% | 19/13 |
| Advance | C/GL   | 228.6 | 213.5 |   6.6% | 327.3 | 294.8 |   9.9% | 30/28 |
| Reverse | L/Tile | 156.2 | 150.4 |   3.7% | 289.5 | 283.7 |   2.0% | 24/17 |
| Reverse | L/Lin  | 175.9 | 172.9 |   1.7% | 291.2 | 267.1 |   8.3% | 22/20 |
| Reverse | L/GL   | 175.3 | 167.9 |   4.2% | 222.0 | 217.2 |   2.1% | 26/20 |
| Reverse | C/Tile | 183.0 | 177.7 |   2.9% | 346.2 | 328.5 |   5.1% | 22/19 |
| Reverse | C/Lin  | 203.8 | 203.0 |   0.4% | 326.5 | 332.1 |  −1.7% | 16/15 |
| Reverse | C/GL   | 201.0 | 191.3 |   4.8% | 258.3 | 241.6 |   6.5% | 28/25 |
| Jumps   | L/Tile | 335.0 | 338.1 |  −0.9% | 483.9 | 452.0 |   6.6% | 11/21 |
| Jumps   | L/Lin  | 361.4 | 363.2 |  −0.5% | 488.0 | 490.1 |  −0.4% | 14/10 |
| Jumps   | L/GL   | 492.2 | 497.1 |  −1.0% | 578.3 | 576.5 |   0.3% | 12/18 |
| Jumps   | C/Tile | 370.7 | 370.3 |   0.1% | 488.2 | 479.1 |   1.9% | 12/16 |
| Jumps   | C/Lin  | 400.5 | 398.1 |   0.6% | 529.2 | 531.1 |  −0.4% | 19/16 |
| Jumps   | C/GL   | 371.3 | 370.7 |   0.1% | 443.9 | 448.3 |  −1.0% | 15/11 |

### Repeat vs `04620f5e`

| Trace   | Target | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------- | ------ | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Sweep   | L/Tile | 194.5 | 184.5 |   5.2% | 338.6 | 302.9 |  10.5% | 28/18 |
| Sweep   | L/Lin  | 219.0 | 215.2 |   1.7% | 322.2 | 324.7 |  −0.8% | 24/14 |
| Sweep   | L/GL   | 210.6 | 193.4 |   8.2% | 271.8 | 261.1 |   3.9% | 30/20 |
| Sweep   | C/Tile | 222.5 | 219.1 |   1.5% | 362.9 | 353.6 |   2.6% | 19/16 |
| Sweep   | C/Lin  | 245.9 | 240.1 |   2.4% | 367.8 | 363.1 |   1.3% | 20/15 |
| Sweep   | C/GL   | 235.8 | 221.8 |   6.0% | 348.9 | 312.9 |  10.3% | 29/26 |
| Advance | L/Tile | 174.4 | 168.5 |   3.4% | 303.5 | 284.4 |   6.3% | 23/15 |
| Advance | L/Lin  | 194.4 | 191.9 |   1.3% | 345.3 | 330.9 |   4.2% | 20/19 |
| Advance | L/GL   | 197.1 | 182.8 |   7.3% | 254.2 | 235.6 |   7.3% | 27/25 |
| Advance | C/Tile | 215.3 | 204.3 |   5.1% | 354.1 | 332.2 |   6.2% | 25/18 |
| Advance | C/Lin  | 235.3 | 231.4 |   1.7% | 365.1 | 345.3 |   5.4% | 16/19 |
| Advance | C/GL   | 225.5 | 213.2 |   5.5% | 316.4 | 289.0 |   8.7% | 26/26 |
| Reverse | L/Tile | 158.0 | 153.4 |   2.9% | 277.3 | 246.3 |  11.2% | 24/17 |
| Reverse | L/Lin  | 174.4 | 172.5 |   1.1% | 281.2 | 266.1 |   5.4% | 18/20 |
| Reverse | L/GL   | 177.3 | 168.1 |   5.2% | 228.7 | 221.5 |   3.2% | 29/20 |
| Reverse | C/Tile | 180.7 | 174.1 |   3.7% | 324.0 | 277.9 |  14.2% | 30/20 |
| Reverse | C/Lin  | 204.5 | 201.6 |   1.4% | 311.5 | 299.5 |   3.8% | 20/20 |
| Reverse | C/GL   | 200.3 | 191.1 |   4.6% | 250.6 | 239.8 |   4.3% | 23/19 |
| Jumps   | L/Tile | 335.5 | 338.6 |  −0.9% | 441.7 | 453.2 |  −2.6% | 14/13 |
| Jumps   | L/Lin  | 357.8 | 363.6 |  −1.6% | 469.0 | 473.6 |  −1.0% |  5/15 |
| Jumps   | L/GL   | 489.7 | 490.1 |  −0.1% | 568.4 | 575.4 |  −1.2% | 15/17 |
| Jumps   | C/Tile | 372.9 | 372.8 |   0.0% | 490.2 | 495.3 |  −1.0% | 13/15 |
| Jumps   | C/Lin  | 401.0 | 399.9 |   0.3% | 513.2 | 524.8 |  −2.3% | 17/12 |
| Jumps   | C/GL   | 371.9 | 373.0 |  −0.3% | 447.5 | 448.7 |  −0.3% | 14/14 |

### First series vs `c0628b53`

| Trace   | Target | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------- | ------ | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Sweep   | L/Tile | 193.9 | 185.0 |   4.6% | 331.2 | 333.6 |  −0.7% | 28/18 |
| Sweep   | L/Lin  | 219.9 | 210.9 |   4.1% | 348.9 | 342.5 |   1.8% | 27/16 |
| Sweep   | L/GL   | 216.1 | 197.4 |   8.7% | 271.8 | 261.4 |   3.8% | 31/23 |
| Sweep   | C/Tile | 226.8 | 217.5 |   4.1% | 400.0 | 373.0 |   6.7% | 28/17 |
| Sweep   | C/Lin  | 247.8 | 240.8 |   2.8% | 408.5 | 386.0 |   5.5% | 23/21 |
| Sweep   | C/GL   | 239.9 | 222.6 |   7.2% | 350.9 | 320.7 |   8.6% | 30/25 |
| Advance | L/Tile | 184.4 | 166.0 |  10.0% | 350.8 | 301.3 |  14.1% | 29/23 |
| Advance | L/Lin  | 210.3 | 187.6 |  10.8% | 334.9 | 342.3 |  −2.2% | 29/13 |
| Advance | L/GL   | 205.1 | 181.6 |  11.5% | 257.4 | 234.5 |   8.9% | 31/27 |
| Advance | C/Tile | 221.2 | 201.5 |   8.9% | 371.4 | 353.3 |   4.9% | 31/18 |
| Advance | C/Lin  | 242.2 | 232.2 |   4.1% | 357.3 | 390.6 |  −9.3% | 25/12 |
| Advance | C/GL   | 233.0 | 213.5 |   8.4% | 326.2 | 294.8 |   9.6% | 31/27 |
| Reverse | L/Tile | 157.9 | 150.4 |   4.7% | 268.2 | 283.7 |  −5.8% | 27/16 |
| Reverse | L/Lin  | 174.0 | 172.9 |   0.6% | 283.9 | 267.1 |   5.9% | 18/21 |
| Reverse | L/GL   | 177.4 | 167.9 |   5.4% | 230.5 | 217.2 |   5.8% | 28/23 |
| Reverse | C/Tile | 181.3 | 177.7 |   2.0% | 310.6 | 328.5 |  −5.8% | 25/14 |
| Reverse | C/Lin  | 207.7 | 203.0 |   2.3% | 322.8 | 332.1 |  −2.9% | 21/16 |
| Reverse | C/GL   | 202.9 | 191.3 |   5.7% | 252.5 | 241.6 |   4.3% | 28/23 |
| Jumps   | L/Tile | 363.3 | 338.1 |   6.9% | 459.5 | 452.0 |   1.6% | 30/21 |
| Jumps   | L/Lin  | 390.8 | 363.2 |   7.0% | 511.0 | 490.1 |   4.1% | 30/15 |
| Jumps   | L/GL   | 520.4 | 497.1 |   4.5% | 590.9 | 576.5 |   2.4% | 23/19 |
| Jumps   | C/Tile | 374.8 | 370.3 |   1.2% | 474.8 | 479.1 |  −0.9% | 20/16 |
| Jumps   | C/Lin  | 403.5 | 398.1 |   1.3% | 539.6 | 531.1 |   1.6% | 22/16 |
| Jumps   | C/GL   | 374.8 | 370.7 |   1.1% | 450.8 | 448.3 |   0.6% | 14/16 |

## Did the cost just move outside the timer?

On GL, the interval from one release return to the next also improved.
For sweeps the first series saved 11.8–13.5 µs median and 16.5–21.2 µs
p95. Repeat: 13.9–17.0 µs and 10.8–36.1 µs. Both series won 59/62
medians, with 49 then 46 tail wins. Across all layouts the release cycle
won 155 medians, 117 tails, 102 jointly on sweeps; repeat 150, 108 and
99. This measures the pipeline, not the cost of a driver allocation.

## Targets, snapshots and misses

- First series: 48,994 of 49,551 prepared targets consumed. Repeat:
  48,882 of 49,439. No preparation failed. There were 558 reuse sessions
  per series; about one unused allocation per session, **not** per hit.
  Jumps made no offers. These are fresh exports, not additional cached
  images. Budget one output at a time even when no lease is outstanding.
- Typical targets consumed per 128-event sweep, ledger/Cards: GL 122/122
  then 122/123, Tile 94/92 then 94/95, Lin 56/59 then 57/58. This is how
  often an early allocation was used, not how much work ran in parallel.
- Both automatic arms had 70,866 hits per series. Stores `04620f5e` → N:
  11,203 → 11,184 then 11,186 → 11,223. Denials 38 → 46 then 41 → 34,
  all GL. No capture failures. Peak charge 1,835,008 B for two generations;
  peak texture estimate 891,520 B. Neither includes the output target,
  driver overhead or other clients. Vulkan ledger still stored 63 times
  per typical sweep. We did **not** solve excessive fast-pan copying.
- No new late advances or sweeps. Each first-series arm missed one
  240 Hz deadline in 95,232 events: `c0628b53` tiled Cards sweep,
  `04620f5e` GL ledger reverse and N linear ledger reverse. Repeat:
  none in B, one in N on GL Cards jumps, where no preparation occurred.
  An additional tiled Cards reverse release cycle in N ran late while
  the input interval did not. All slow sessions remain in the results.

### Tail investigation

Linear Cards advance p95 rose 28.0 µs (7.7%) against `04620f5e` and
33.4 µs (9.3%) against `c0628b53`. No snapshot denial, failed capture
or missed deadline there. Including release also lost 7.7%. Below the
first series median of 51 prepared targets used, N won 4/15 p95 pairs
against `04620f5e`, versus 9/16 at or above it. This association did not
repeat: 10/14 and 9/17 using the same split. Repeat p95 fell 19.8 µs
(5.4%), only 12/31 joint wins. Do not select on that split.

Tiled reverse p95 also lost 5.8% on both fixtures against `c0628b53`,
but improved against `04620f5e` both times. On disjoint jumps the largest
repeat median loss versus `04620f5e` was 1.6% on linear ledger, only 5/31
wins. All six jump p95 summaries rose on repeat (0.3–2.6%). No evidence
that allocation timing alone explains the tails or the [earlier][edges]
tiled Cards outlier. Next separate late publication, idle time waiting
for credit and driver submission/completion at the frame level.

## One-image control: why exclude tight budgets?

[One snapshot credit][single], `04620f5e` vs `6f9bb72e`. 214/248 median
wins on advances and sweeps, but only 119 tails and 107 joint wins. The
GL ledger median improved while the p95 jumped 252.3 µs on advance and
263.9 µs on sweep. The first run of GL ledger round 7 is discussed below.

The distribution split around cold bypass. On GL ledger, **every**
advance or sweep with at most 121 candidates out of 129 observations had
p95 above 600 µs. No other session in those traces did. Advance had 13
such sessions before and 19 after; sweep 11 before and 18 after. Crossing
16 of 31 shifts the reported median from one cluster to the other. When
replacement cannot fit, a retiring image may still be charged on the next
cold request. Denial bypasses eight draws, including batching. Reducing
time between submissions could expose more pending fences. Counts show
association, not a causal proof. Don't advance allocation on this path.
Do not release the retiring charge early.

Overall hits fell 45,098 → 44,982. Denials 1,709 → 1,706, peak credit
917,504 B. Consumed 34,576 of 34,830 early targets. In the 31 completed
rounds there were no late deliveries in 63,488 events per arm. One GL
ledger reverse cycle ran late per arm when release was included.

**Separate failure, not a slow sample:** the first attempt at GL ledger
round 7 timed out waiting five seconds for a jump frame on `6f9bb72e`,
the first arm. The session reported 101 candidates including mount, no
hits, stores or prepared targets. No build was detected. Before timeout,
its reverse, advance and sweep median/p95 were 169.8/215.4, 193.8/730.8
and 226.5/754.7 µs. Each completed 128 events without a late interval.
Retain this as a failed VM outside the numeric table. Restarted the
entire pair. A separate [isolated jump check][jumps] using the same two
builds, API, fixture and limit with `SCROLL_JUMPS=1` did not reproduce
it: 31 alternating pairs of 512 inputs, no misses in 15,872 events per
arm. Median 486.9 → 492.4 µs, p95 553.8 → 559.8 µs. No jump win. The
failure remains unexplained; successful repeats do not erase it.

| Trace   | Target | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------- | ------ | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Sweep   | L/Tile | 219.5 | 213.9 |   2.6% | 391.0 | 388.4 |   0.7% | 28/14 |
| Sweep   | L/GL   | 238.8 | 227.4 |   4.8% | 489.9 | 753.9 | −53.9% | 30/16 |
| Sweep   | C/Tile | 251.9 | 246.1 |   2.3% | 433.6 | 435.7 |  −0.5% | 21/16 |
| Sweep   | C/GL   | 262.7 | 248.3 |   5.5% | 421.1 | 400.5 |   4.9% | 31/19 |
| Advance | L/Tile | 192.8 | 188.4 |   2.3% | 369.0 | 381.7 |  −3.4% | 26/11 |
| Advance | L/GL   | 214.5 | 199.9 |   6.8% | 495.0 | 747.3 | −51.0% | 31/13 |
| Advance | C/Tile | 226.0 | 222.0 |   1.8% | 398.3 | 407.9 |  −2.4% | 20/13 |
| Advance | C/GL   | 238.3 | 227.4 |   4.5% | 377.3 | 388.1 |  −2.9% | 27/17 |
| Reverse | L/Tile | 156.8 | 151.3 |   3.5% | 277.3 | 249.8 |   9.9% | 26/18 |
| Reverse | L/GL   | 174.6 | 166.8 |   4.5% | 223.1 | 220.8 |   1.1% | 26/18 |
| Reverse | C/Tile | 180.2 | 175.7 |   2.5% | 309.8 | 295.4 |   4.7% | 19/17 |
| Reverse | C/GL   | 198.9 | 188.3 |   5.3% | 246.9 | 238.4 |   3.5% | 30/23 |
| Jumps   | L/Tile | 333.2 | 337.2 |  −1.2% | 441.4 | 449.6 |  −1.9% |  4/17 |
| Jumps   | L/GL   | 485.9 | 489.5 |  −0.7% | 557.0 | 560.0 |  −0.5% | 11/16 |
| Jumps   | C/Tile | 369.3 | 370.9 |  −0.4% | 473.9 | 454.8 |   4.0% | 10/17 |
| Jumps   | C/GL   | 366.8 | 368.9 |  −0.6% | 435.7 | 440.6 |  −1.1% | 14/15 |

## Correctness and coverage

Each of `6f9bb72e` and `d6ddb844` passed [20,880 exported byte
comparisons][handoff] on RX 7900 XTX and Raphael: 6,192 batch-only,
12,384 ordinary automatic at two budgets and 2,304 edits, limits and
pressure cases. Rechecked 12 pinned exports per build after teardown.
Exercise early allocation and idle discard on alternate frames in the
hardware test, independent of live prediction. The final implementation
only does this on GL. Check that the ordinary single-image budget never
qualifies. The two-credit negotiation checks, tiled EGL import and linear
and tiled Vulkan counter regressions passed on both GPUs.

Rust: 1,130 default, 1,186 dual-API release passed. Strict Clippy, format
and single-API checks passed. Raster diagnostics retain the existing
unused `LayerCache::visible` warning. Mix: 1,634/1,635, seed 198544.
`diagnostics_test.exs:68` does not accept the two-device ambiguity error.

Raw measurements: [first series][csv], [repeat][repeat], [one image][single],
[isolated jumps][jumps], [restricted GL][gated] and [tight GL][guard].
Retain eight [interrupted trios][busy] and twelve [pairs][busy-repeat]
separately, including warmup. The [failed VM attempts][failures] are
GL ledger only. Blank timing means no complete 128-event
trace; the earlier build did not count prepared targets. No timing-based
replacements. The completed distributions are conditional on delivery.

[failures]: port-ahead-failures.csv
[relay]: ../../../lib/emerge_skia/headless_prime_session.ex

## What changed

[The previous slice][edges] renewed ledger sweep snapshots 63 times in a
normal session, versus 33 before edge pricing. I tried requiring three,
four or five equal steps of travel before renewal. This cut those 63
stores to 43, 31 or 25. On Cards, 29 became 25, 26 or 21. Seven-round
screens did not show consistent improvements at both percentiles. More
edge drawing can offset fewer transfers. I reverted that experiment,
a compact internal relay message and a clip shortcut. No change here to
renewal prices, batched geometry, contributor checks or input dispatch.

Instead, `6f9bb72e` changes **when a fresh output is allocated**. Unlike
[preparation triggered by input][input], this can start on credit return,
before the next input. Still experimental, `bench-diagnostics` only:

- Only a one-credit PRIME stream with two consecutive actual overlap
  hits less than 2 ms apart and a still-resident image can offer work.
  `d6ddb844` further requires GL and enough local snapshot credit to
  hold two generations of the current image. This is a capacity test,
  not a reservation or permission to replace it. The display loop first
  handles controls and any immediately drawable frame. Nothing new runs
  on the lease release thread.
- If idle, require the holder count to be zero. The display thread is the
  sole issuer. Refill its empty startup slot with at most one **unpainted**
  fresh allocation, never a previously exported DMA-BUF. No speculative
  draw, publication, queue, credit increase or forced redraw.
- Cap that allocation at 2 MiB. Claim the real media reader grant before
  allocation, declining an armed writer retry and leaving half the media
  account available at admission. This is separate from snapshot credits.
  Check actual allocation size as on the ordinary path. If preparation
  fails, don't retry that offer. The next frame can allocate normally.
- Use the existing display deadline to discard an idle target 2 ms after
  the qualifying export, without another attempt. The deadline isn't a
  hard real-time bound: a ready draw takes priority and can consume the
  target on a late wakeup. Stop also drops any unused target. A burst can
  waste its final allocation. This is not a policy for slow or 4K output.
- The next actual draw uses the same negotiated layout, pressure check,
  submission and completion path as before. No change to snapshot charge
  retirement, sync files, Vulkan wait, linear composition or lease lifetime.

## Reproduction

Use the [wheel harness][wheel] at `6f9bb72e` for **all** arms. Use the
[fixtures][fixtures] and [matching input wrappers][input]. Locked release
NIFs with `wayland-all,presentation-probes,bench-diagnostics`:

```text
04620f5ea615c356a411bf75706e64f6a36d091a  prev, previous automatic
c0628b5329027006a8e6a4eecb94b4232bf5bd78  prior, earlier automatic
6f9bb72ebea85b482b709914ef1e75e7cc8f2dc4  new, unrestricted trial
d6ddb8440ae5a15c77deeafe2a755c588bb18775  new, retained GL policy
```

Run under `scripts/performance-lock.sh exclusive` on Ryzen 9 7950X, cores
4–7, `+S 4:4`, RX 7900 XTX renderD128. Use `EMERGE_BENCH_PORT=1` in
fresh VMs. Same offer per group: `0200000028a01f04` tiled Vulkan (Tile),
`0` linear Vulkan (Lin) or `0` OpenGL (GL). One credit, 100,000 FPS cap,
fresh 584×506 session per trace. Run ledger then Cards each round. Discard
round zero, keep 31 matched rounds per layout and fixture. Rotate the
first arm in `prev prior new`. Repeat with `new prev`, alternating. Both
series use default budgets. Separately run `prev new` on Tile and GL with
`EMERGE_BENCH_PORT_BYTES=917504` in both arms. Check for `rustc` and Mix
build/test activity before groups and after each VM. Rerun an interrupted
group in full, never replace an arm based on timing. Boundary sampling
can miss other contention. Repeat the rotating trio and one-image pair
on GL with `d6ddb844` as `new`. No change to harness or timing boundary.

Per session, 128 inputs, one outstanding. Primary timing from wheel
submission through matching frame receipt. Also measure intervals between
returns from lease release, including descriptor checks and event setup.
The first interval starts after mount release. Release can be asynchronous;
the next frame still needs the sole credit. Neither measure covers setup,
teardown or final GPU retirement. GL can hand off a pending sync file.
These are not scanout measurements. Counters include mount. Raw CSV times
are nanoseconds. Compare within each series, not across runs.

[edges]: port-edges.md
[input]: port-input.md
[fixtures]: port-gpu.md
[handoff]: ../../../native/emerge_skia/src/session/prime_output/scroll_test.rs
[wheel]: ../../../bench/scroll_frames.exs
[csv]: port-ahead.csv
[repeat]: port-ahead-repeat.csv
[single]: port-ahead-single.csv
[jumps]: port-ahead-jumps.csv
[gated]: port-ahead-gated.csv
[guard]: port-ahead-guard.csv
[busy]: port-ahead-busy.csv
[busy-repeat]: port-ahead-repeat-busy.csv
