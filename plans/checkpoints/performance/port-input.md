# Remove a scheduler switch from headless input

**Default-budget frame delivery improved, not GPU rendering.** The new
slice `c0628b53` submits bounded raw events without a dirty CPU scheduler
round trip. The same display thread still handles them. No GPU cache or
reader policy changed. Use this build for the next [slice comparison][plan].

## Against the previous slice

The targets were advance and sweep on both documents and all three GPU
paths. Against `b25489e3` both median and p95 fell on all 12 cases. Across
372 matched pairs, the new arm won 320 medians, 282 p95s and both in 257.
Median savings ranged from 3.0 to 11.4 µs (1.3–5.1%); p95 savings ranged
from 4.5 to 15.4 µs (1.4–5.2%). Tiled Cards sweep saved 11.4 µs at median
and 13.2 µs at p95. This is a smaller change than the one-image fix and
not every tail is decisive. Linear ledger sweep won only 19/31 tail pairs.

Reverse and jumps are controls. GL ledger reverse **did not improve**:
median fell 2.5 µs but p95 rose 1.1 µs. Do not count that split as a win.
No intervals exceeded 1000/240 ms among 95,232 measured events per arm.

Times in µs from wheel input to receipt of the actual frame. B = baseline
in the heading; N = new. Take the median of each arm's 31 run statistics.
Saved = (B − N) / B before rounding. Wins are counts of faster p50/p95
pairs, each out of 31. Tiled and linear are Vulkan; GL is linear OpenGL.

### Ledger vs `b25489e3`

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 182.0 | 176.5 |   3.0% | 228.8 | 222.3 |   2.8% | 28/24 |
| Tiled  | Sweep   | 195.9 | 187.2 |   4.4% | 241.1 | 235.0 |   2.5% | 29/24 |
| Tiled  | Reverse | 162.8 | 156.7 |   3.7% | 195.0 | 187.3 |   4.0% | 25/19 |
| Tiled  | Jumps   | 362.1 | 348.6 |   3.7% | 402.0 | 390.6 |   2.8% | 31/25 |
| Linear | Advance | 204.0 | 193.7 |   5.1% | 253.6 | 240.5 |   5.2% | 26/26 |
| Linear | Sweep   | 213.9 | 209.6 |   2.0% | 257.7 | 251.4 |   2.4% | 22/19 |
| Linear | Reverse | 169.6 | 167.0 |   1.6% | 215.6 | 208.3 |   3.4% | 20/20 |
| Linear | Jumps   | 387.3 | 379.4 |   2.0% | 432.2 | 423.3 |   2.1% | 26/23 |
| GL     | Advance | 199.5 | 193.0 |   3.2% | 242.6 | 233.7 |   3.7% | 24/22 |
| GL     | Sweep   | 209.6 | 201.6 |   3.8% | 253.9 | 244.9 |   3.6% | 27/24 |
| GL     | Reverse | 169.0 | 166.5 |   1.5% | 202.4 | 203.4 |  −0.5% | 20/17 |
| GL     | Jumps   | 506.6 | 496.2 |   2.1% | 549.1 | 543.2 |   1.1% | 22/20 |

### Cards vs `b25489e3`

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 221.3 | 213.0 |   3.7% | 289.2 | 277.6 |   4.0% | 29/21 |
| Tiled  | Sweep   | 226.1 | 214.7 |   5.1% | 310.0 | 296.8 |   4.3% | 30/27 |
| Tiled  | Reverse | 182.7 | 175.2 |   4.1% | 219.0 | 211.1 |   3.6% | 28/25 |
| Tiled  | Jumps   | 376.0 | 364.0 |   3.2% | 419.8 | 409.1 |   2.6% | 31/26 |
| Linear | Advance | 234.0 | 231.0 |   1.3% | 308.9 | 293.5 |   5.0% | 24/26 |
| Linear | Sweep   | 238.3 | 232.9 |   2.2% | 323.9 | 319.4 |   1.4% | 28/23 |
| Linear | Reverse | 202.2 | 195.4 |   3.4% | 246.1 | 235.4 |   4.3% | 23/22 |
| Linear | Jumps   | 398.3 | 390.5 |   2.0% | 449.8 | 443.7 |   1.4% | 26/24 |
| GL     | Advance | 228.0 | 219.8 |   3.6% | 303.9 | 299.1 |   1.6% | 26/22 |
| GL     | Sweep   | 231.3 | 226.3 |   2.2% | 322.5 | 313.3 |   2.8% | 27/24 |
| GL     | Reverse | 193.7 | 190.6 |   1.6% | 234.3 | 227.2 |   3.0% | 23/22 |
| GL     | Jumps   | 366.5 | 357.8 |   2.4% | 414.0 | 404.7 |   2.2% | 28/24 |

## Against the earlier reference

To check the cases where earlier [glyph batching][setup] was faster than
[denied renewal][renewal], include `cbe484e6` in the same rounds. On the
12 targets both percentiles again fell. The new arm won 332/372 medians,
283/372 p95s and both in 265 pairs. GL ledger reverse had a slightly
higher median and p95. This is the same candidate sample, not a repeat.

### Ledger vs `cbe484e6`

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 186.4 | 176.5 |   5.4% | 234.1 | 222.3 |   5.0% | 28/21 |
| Tiled  | Sweep   | 195.4 | 187.2 |   4.2% | 244.0 | 235.0 |   3.7% | 26/24 |
| Tiled  | Reverse | 161.7 | 156.7 |   3.1% | 188.7 | 187.3 |   0.8% | 26/18 |
| Tiled  | Jumps   | 361.1 | 348.6 |   3.4% | 398.1 | 390.6 |   1.9% | 30/24 |
| Linear | Advance | 206.9 | 193.7 |   6.4% | 257.5 | 240.5 |   6.6% | 30/26 |
| Linear | Sweep   | 215.3 | 209.6 |   2.6% | 260.0 | 251.4 |   3.3% | 24/25 |
| Linear | Reverse | 170.7 | 167.0 |   2.2% | 219.2 | 208.3 |   5.0% | 25/21 |
| Linear | Jumps   | 387.8 | 379.4 |   2.2% | 429.1 | 423.3 |   1.4% | 25/21 |
| GL     | Advance | 199.8 | 193.0 |   3.4% | 241.6 | 233.7 |   3.3% | 27/23 |
| GL     | Sweep   | 210.7 | 201.6 |   4.3% | 258.8 | 244.9 |   5.4% | 31/29 |
| GL     | Reverse | 166.3 | 166.5 |  −0.1% | 202.8 | 203.4 |  −0.3% | 15/20 |
| GL     | Jumps   | 507.0 | 496.2 |   2.1% | 558.5 | 543.2 |   2.7% | 24/23 |

### Cards vs `cbe484e6`

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 223.4 | 213.0 |   4.7% | 287.8 | 277.6 |   3.6% | 27/20 |
| Tiled  | Sweep   | 224.9 | 214.7 |   4.5% | 303.4 | 296.8 |   2.2% | 28/24 |
| Tiled  | Reverse | 186.2 | 175.2 |   5.9% | 221.9 | 211.1 |   4.9% | 27/23 |
| Tiled  | Jumps   | 373.9 | 364.0 |   2.7% | 417.8 | 409.1 |   2.1% | 31/25 |
| Linear | Advance | 237.8 | 231.0 |   2.8% | 301.8 | 293.5 |   2.8% | 28/23 |
| Linear | Sweep   | 242.1 | 232.9 |   3.8% | 327.2 | 319.4 |   2.4% | 26/21 |
| Linear | Reverse | 201.3 | 195.4 |   3.0% | 246.3 | 235.4 |   4.5% | 24/22 |
| Linear | Jumps   | 398.3 | 390.5 |   2.0% | 450.4 | 443.7 |   1.5% | 27/23 |
| GL     | Advance | 230.1 | 219.8 |   4.5% | 303.9 | 299.1 |   1.6% | 29/21 |
| GL     | Sweep   | 232.8 | 226.3 |   2.8% | 329.5 | 313.3 |   4.9% | 28/26 |
| GL     | Reverse | 196.6 | 190.6 |   3.1% | 237.6 | 227.2 |   4.4% | 25/21 |
| GL     | Jumps   | 365.1 | 357.8 |   2.0% | 415.1 | 404.7 |   2.5% | 26/22 |

## Snapshot accounting

The new and previous arms each had 70,866 hits. Typical stores per 128
events plus mount remained 7 and 22 on Cards advance and sweep, 10 and
33 on ledger advance and sweep. Reverse stored once. Jumps never stored.
Peak rounded charge remained 1,835,008 B for two generations, 917,504 B
for one. No capture failures or pressure trims.

Each build had two denied GL renewals. Both newer builds kept 127 hits
on the affected sweeps. On Cards round 3, the candidate had a denial and
a slower p95 (325.7 vs 322.5 µs previous); on round 15 it had a denial but
a faster p95 (302.1 vs 331.3 µs). The earlier build without preservation
fell to 117 hits on Cards round 16 and ledger round 31. Include these
results. The timing of fence completion isn't controlled by the input NIF.

## Isolated input control

[Measure the public call][ack] with no installed frame, no observer and
no drawing. Use the same `+S 4:4` and taskset as the main runs, unset the
cache variables and start fresh VMs with each matching NIF and wrapper.
Compare `b25489e3` and `c0628b53` only. Discard round zero; run N first on
odd rounds and B first on even ones. Per event type and VM warm 32 calls,
then time 512 calls including the disposable reply process. Use a fixed
wheel event and a 64 KiB valid UTF-8 commit with all four modifiers.

| Event  | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Wheel  |  5.39 |  3.48 |  35.4% |  8.32 |  5.83 |  29.9% | 27/22 |
| Commit | 29.94 | 26.40 |  11.8% | 32.13 | 28.50 |  11.3% | 28/26 |

The [longest observed call][ack-csv] in the new arm was 66.0 µs (commit).
This is a distribution of complete calls, not a scheduler occupancy bound.
The worker and BEAM can overlap on a live scroll. Do not subtract these
numbers from the delivery measurements to estimate drawing time.

## Secondary control: uncached tiled Vulkan

Repeat the same wheel-to-frame comparison using `b25489e3` and `c0628b53`
with `EMERGE_BENCH_PORT` **unset** in both VMs. Same release builds, so
this also disables diagnostic glyph batching. Two independent 31-pair
series, alternating the first arm each round, N first on odd rounds in
series 1 and even rounds in series 2. Discard round zero each time. The
[direct CSV][direct] keeps one interrupted ledger pair (series 1, round 17)
separate from its rerun after another Rust build was observed.

- Cards improved in both series. Sweep p95 fell from 708.8 to 545.1 µs
  and from 714.5 to 547.6 µs, both 25/31 wins. Don't attribute the full
  difference to scheduler time: the isolated wheel control is much smaller.
- Direct ledger did **not** show a repeatable gain. The first run lost all
  four medians (0.8–1.9%) and tails (0.2–1.2%). In the repeat, advance,
  sweep and jumps split or tied. Reverse still lost 0.8% at median and
  0.6% at p95 (9 and 12 wins).
- Across 63,488 events per arm, five intervals exceeded 1000/240 ms in N,
  zero in B. Three on ledger sweep in series 1 round 16, two on Cards
  sweep in series 2 round 13. Both slow runs are included. The cause of
  these outliers is not established. No such misses in the main three-way
  automatic comparison. Don't generalize its improvements to all input.

## What improved

`EmergeSkia.send_input/2` used to submit through the same dirty CPU NIF as
configuration and detached statistics. The call had to switch schedulers
even to post four wheel coordinates. The [new native entry][mailbox] only
checks the session and capacity, decodes a bounded event, tries to enqueue
it and signals the headless owner. It runs on a normal scheduler. No new
queue, synchronous native wait or change to how many events can be pending.
Other controls still use dirty CPU scheduling. No new public API.

The [Elixir wrapper][native] still bounds the envelope before copying it
to the disposable reply process. The [native decoder][decoder] checks
fixed tuple shapes and finite coordinates, validates names and actions,
reads at most four modifiers and checks text length before UTF-8 validation
and ownership. A commit can hold 65,536 bytes; preedit stops at 4,000.
Only owned event data, timestamp, local reply PID and correlation id cross
the queue. The owner still dispatches against the installed scene and
returns the result, not a premature enqueue acknowledgement. Busy and
stopped errors, the timeout and late-reply isolation are unchanged.

The gain applies to injected headless events. Platform seat input does not
go through this call. There is no change to rendering, admission, frame
leases, completion checks or cache defaults. Compare future cache changes
with this input path on **both** sides. Do not count this time again as
saved rasterization or GPU time.

## Correctness

[Admission tests][tests] cover an overflowing coordinate, invalid UTF-8,
duplicate modifiers, a full-size commit, a wheel event and delivery to the
observer before acknowledgement. The focused set passed 23/23. Rust passed
1,130 default and 1,182 dual-API release tests. Formatting, strict Clippy
and both headless single-API checks passed. The full Mix run passed
1,634/1,635; the known `diagnostics_test.exs:68` failure rejects the
ambiguous two-device error on this host.

The independent PRIME handoff test on both GPUs passed all 14,688 exported
pixel comparisons at the two budgets and across edit and pressure cases,
plus 12 pinned export rechecks after teardown. That test drives sealed
scenes, not the NIF. It checks that rendering still matches direct replay;
the live input runs separately exercised the actual delivery path.

## Experiments not kept

Before changing input admission, two exploratory release screens used the
same 128-event traces. Neither qualified as a slice. Both were reverted:

- Price renewal at 0.06 instead of 0.14 ns/pixel, remove the transfer term
  entirely, or request a roll on every verified continuing pan. In eight
  measured rotating rounds on tiled Vulkan and GL, removing that term
  raised Cards sweep stores from 22 to 47. Tiled p95 went from about 307
  to 318 µs. More reused pixels did not consistently repay the copy.
- Prepare a fresh, charged export on the display thread after a scroll
  change while waiting for the sealed scene. Tried before and after the
  frame check in seven measured alternating rounds each. Preparing before
  the check reduced tiled ledger sweep median by about 8 µs but increased
  GL ledger sweep median by about 7 µs. No speculative targets retained.

These are short screening results, not part of the paired comparison.

## Reproduction

Use the [previous release procedure][setup], [fixtures and modifiers][gpu]
and the unchanged [wheel harness][wheel]. Use the **matching** Elixir and
Rust builds in every VM. The two references use the exact binaries from
[denied renewal][renewal]. Rebuild `EmergeSkia.Native` for the candidate;
keep the dual-API build configuration, dependencies and other modules fixed.

```text
cbe484e6c4f88a135805e2e041a4c39537f2d234  earlier glyph batches
b25489e33f99655191e5d85d64726cd02cdb71a3  previous renewal policy
c0628b5329027006a8e6a4eecb94b4232bf5bd78  bounded input submission
```

Release, locked, `wayland-all,presentation-probes,bench-diagnostics`.
Under `scripts/performance-lock.sh exclusive` on the Ryzen 9 7950X, pin
fresh VMs to cores 4–7, `+S 4:4`. Use `EMERGE_BENCH_PORT=1` on all three
with the default budget. Use one RX 7900 XTX PRIME credit on renderD128.
Match each output offer: `0200000028a01f04` tiled Vulkan, `0` linear Vulkan
or `0` GL. In each round run the three ledger arms then the three Cards
arms, rotating the first version in the order above. Discard round zero.
Check for `rustc` before each trio and after each VM; repeat whole trios
on detection. No builds detected in the main comparison. Boundary sampling
cannot identify every source of noise.

Each trace uses a fresh 584×506 session and 128 inputs, one outstanding.
Advance moves 3 px each time; sweep moves 11 px then reverses direction.
Reverse alternates 30/31 px. Jumps alternate 615/15 px. Time from before
`send_input/2` to receipt of the actual PRIME frame, including dispatch,
selection, drawing and handoff. Exclude mount, descriptor checks, lease
release and teardown. GL can return a fence before completion. Vulkan
already waits. This is not scanout latency. [Raw measurements][csv] are
in ns. Counters include mount.

[plan]: ../../retained-render-cache.md
[mailbox]: ../../../native/emerge_skia/src/session/mailbox.rs
[native]: ../../../lib/emerge_skia/native.ex
[decoder]: ../../../native/emerge_skia/src/session/dispatch.rs
[tests]: ../../../test/emerge_skia/live_admission_test.exs
[setup]: port-glyph-batch.md#measurement-and-reproduction
[gpu]: port-gpu.md
[renewal]: port-renewal.md
[wheel]: ../../../bench/scroll_frames.exs
[ack]: ../../../bench/input_receipt.exs
[ack-csv]: port-input-ack.csv
[csv]: port-input.csv
[direct]: port-input-direct.csv
