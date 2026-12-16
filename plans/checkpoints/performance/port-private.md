# One-image GL scroll refresh

`ff07ab40` improved wheel-to-frame delivery at both percentiles on
Cards and ledger, for 3 px advances and 11 px sweeps. This recovers the
[retirement safeguard][relay] cost **on these one-image GL traces**.
It does not establish a default-budget or Vulkan speedup. The safeguard
stays in place. The cache remains off by default.

## Matched release results

Each value is the median of 31 per-VM percentiles, in microseconds.
B is `77e1dc8e` (fixed relay); N is `ff07ab40`. L = ledger, C = Cards.
Wins count lower medians / lower p95s out of 31 matched rounds.

| Trace   | Target | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------- | ------ | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Sweep   | L/GL   | 226.2 | 196.7 |  13.0% | 451.6 | 238.4 |  47.2% | 31/31 |
| Sweep   | C/GL   | 252.6 | 223.0 |  11.7% | 379.8 | 293.2 |  22.8% | 29/31 |
| Advance | L/GL   | 203.3 | 183.2 |   9.9% | 436.9 | 220.8 |  49.5% | 31/31 |
| Advance | C/GL   | 230.2 | 216.5 |   5.9% | 344.0 | 277.8 |  19.3% | 29/31 |
| Reverse | L/GL   | 166.4 | 167.4 |  −0.6% | 202.8 | 197.9 |   2.4% | 15/20 |
| Reverse | C/GL   | 192.6 | 192.0 |   0.3% | 227.9 | 223.6 |   1.9% | 16/18 |
| Jumps   | L/GL   | 468.0 | 470.3 |  −0.5% | 506.1 | 512.8 |  −1.3% | 13/16 |
| Jumps   | C/GL   | 355.3 | 356.4 |  −0.3% | 399.6 | 403.5 |  −1.0% | 13/14 |

Savings in µs and percent against `77e1dc8e`. Negative means slower.
The last column adds the number winning both metrics in the same round.

| Trace   | Target | P50 µs |  P50 % | P95 µs |  P95 % |     Wins |
| ------- | ------ | -----: | -----: | -----: | -----: | -------: |
| Sweep   | L/GL   |   29.5 |  13.0% |  213.1 |  47.2% | 31/31/31 |
| Sweep   | C/GL   |   29.5 |  11.7% |   86.6 |  22.8% | 29/31/29 |
| Advance | L/GL   |   20.0 |   9.9% |  216.1 |  49.5% | 31/31/31 |
| Advance | C/GL   |   13.7 |   5.9% |   66.3 |  19.3% | 29/31/29 |
| Reverse | L/GL   |   −1.0 |  −0.6% |    4.9 |   2.4% | 15/20/13 |
| Reverse | C/GL   |    0.5 |   0.3% |    4.3 |   1.9% | 16/18/13 |
| Jumps   | L/GL   |   −2.4 |  −0.5% |   −6.8 |  −1.3% | 13/16/10 |
| Jumps   | C/GL   |   −1.1 |  −0.3% |   −3.9 |  −1.0% |  13/14/9 |

Same runs, now against `d6ddb844` (before the relay fix):

| Trace   | Target | P50 µs |  P50 % | P95 µs |  P95 % |     Wins |
| ------- | ------ | -----: | -----: | -----: | -----: | -------: |
| Sweep   | L/GL   |   31.3 |  13.7% |  209.7 |  46.8% | 31/31/31 |
| Sweep   | C/GL   |   26.4 |  10.6% |   89.6 |  23.4% | 29/31/29 |
| Advance | L/GL   |   19.4 |   9.6% |  217.3 |  49.6% | 31/31/31 |
| Advance | C/GL   |   10.3 |   4.5% |   68.4 |  19.8% | 26/31/26 |
| Reverse | L/GL   |   −0.6 |  −0.4% |    4.1 |   2.0% | 16/20/15 |
| Reverse | C/GL   |   −0.4 |  −0.2% |    6.2 |   2.7% | 16/21/14 |
| Jumps   | L/GL   |    1.0 |   0.2% |    1.9 |   0.4% | 14/20/11 |
| Jumps   | C/GL   |   −2.5 |  −0.7% |   −2.0 |  −0.5% |  12/13/7 |

Advance and sweep won 120/124 medians, 124 tails and 120 jointly against
`77e1dc8e`. Against `d6ddb844`: 117, 124 and 117. The candidate ran
first, second or third in the rotation. Joint wins by position against
the fixed relay were 36/40, 44/44 and 40/40; against the earlier build,
34/40, 44/44 and 39/40. Those are subsets, not independent repeats.
Reversal and disjoint jumps did not reliably improve. The largest
control regression was 1.3% on ledger jump p95 against the fixed relay.

Consecutive release intervals include descriptor checks and release
calls; release itself can be asynchronous. This boundary also improved
on all four targets: 119 median, 124 tail and 119 joint wins against
`77e1dc8e`; 117, 124 and 117 against `d6ddb844`. Here B is `d6ddb844`:

| Trace   | Target | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------- | ------ | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Sweep   | L/GL   | 228.3 | 197.0 |  13.7% | 448.5 | 239.1 |  46.7% | 31/31 |
| Sweep   | C/GL   | 249.9 | 223.4 |  10.6% | 383.1 | 293.6 |  23.4% | 29/31 |
| Advance | L/GL   | 203.0 | 184.4 |   9.1% | 438.4 | 221.5 |  49.5% | 31/31 |
| Advance | C/GL   | 227.1 | 217.1 |   4.4% | 346.4 | 278.2 |  19.7% | 26/31 |
| Reverse | L/GL   | 167.1 | 167.7 |  −0.4% | 202.4 | 198.5 |   1.9% | 16/20 |
| Reverse | C/GL   | 191.9 | 192.4 |  −0.2% | 230.5 | 224.1 |   2.8% | 16/21 |
| Jumps   | L/GL   | 471.7 | 470.7 |   0.2% | 515.4 | 513.2 |   0.4% | 14/20 |
| Jumps   | C/GL   | 354.3 | 356.7 |  −0.7% | 402.1 | 404.0 |  −0.5% | 12/13 |

No timeouts or late receipts in 31,744 measured events per build. One
late release interval at 240 Hz on the new ledger reversal, round 25;
none on either reference. No inference about the historical timeouts.

## Work and credit

| Revision   | Hits   | Stores | Denials | Reused Mpx | Peak bytes |
| ---------- | -----: | -----: | ------: | ---------: | ---------: |
| `77e1dc8e` | 22,700 |  1,014 |     843 |    4,577.9 |    917,504 |
| `d6ddb844` | 22,641 |  1,007 |     843 |    4,566.4 |    917,504 |
| `ff07ab40` | 23,622 |  3,782 |       0 |    5,051.1 |    917,504 |

Stores include in-place overwrites, not just allocations. A ledger sweep
typically went from 11 stores and 117 hits to 63 stores and 127 hits.
Cards sweep went from 8 and 120 to 29 and 127. All reuse traces reached
127 hits with the private texture. No arm prepared outputs early, failed
a capture or trimmed under pressure. Peak reported texture size was
891,520 bytes. The rounded account is not a measurement of total VRAM.

Six of 62 ledger advance and sweep sessions on `77e1dc8e` and 15 on
`d6ddb844` lost at least eight candidates. All of these had p95 above
600 µs; no other ledger advance or sweep session did. No session on
`ff07ab40` lost candidates. No hits or stores on jumps.

## Measurement boundaries

Use the [previous fixtures and harness][setup], RX 7900 XTX, OpenGL
linear AB24, one export credit, `EMERGE_BENCH_PORT=1` and
`EMERGE_BENCH_PORT_BYTES=917504`. Same release flags, bounded input,
584 × 506 output and CPUs 4–7, four schedulers. One wheel outstanding;
fresh VM per fixture and arm, four sessions of 128 inputs. Measure from
wheel submission through actual frame receipt, not GPU completion or
monitor presentation. Discard round zero. For each round run ledger
then Cards. Rotate left by round modulo three from fixed, gated, new.

[Raw results][raw] contain nanoseconds, late counts and counters for
fixed (`77e1dc8e`), gated (`d6ddb844`) and new (`ff07ab40`). Kept all
slow completed groups. Even with the exclusive lock, other jobs started.
Check for Cargo, rustc, native tests and Mix builds/tests before groups
and after each VM. Set aside [11 interrupted trios][busy] and rerun each
whole trio. Boundary checks cannot guarantee an idle machine.

## Independent repeat and controls

Resumed the [older comparison][older], then ran a [default control][full]
and an independent [one-image repeat][repeat]. Same immutable builds,
harness, limits and stopping rule. Rotate prev/prior/new for older and
gated/fixed/new for the other two. Preserve and repeat four [older][ob],
five [default][fb] and one [repeat][rb] interrupted trios, including the
initial interruption before resuming. No failed VMs or late receipts in
285,696 measured inputs across these nine arms. Two late release intervals
on new default Cards reversal (rounds 6 and 11), none elsewhere.

Against `77e1dc8e` the repeat won **124/124** advance and sweep pairs at
both percentiles, including the release interval. Savings in µs and %:

| Trace   | Scene  |    P50 |   P50 % |    P95 |   P95 % |
| ------- | ------ | -----: | ------: | -----: | ------: |
| Sweep   | Ledger |   25.8 |   11.5% |  209.4 |   46.7% |
| Sweep   | Cards  |   29.3 |   11.6% |   79.8 |   21.2% |
| Advance | Ledger |   20.3 |   10.0% |  214.2 |   49.4% |
| Advance | Cards  |   14.3 |    6.3% |   74.2 |   21.1% |

Against gated `d6ddb844`, prev `04620f5e` and prior `c0628b53` the tight
runs won 121, 122 and 121 medians respectively and all 124 tails each.
Same wins on release intervals. Median savings were 11.1–26.5 µs
(4.9–11.7%), 11.7–29.0 µs (5.1–12.7%) and 10.0–35.8 µs (4.4–15.3%);
p95 savings 66.6–219.9 µs (19.4–50.1%), 68.5–216.7 µs (19.9–49.2%) and
70.9–240.8 µs (20.5–51.8%). Reversals and jumps remained mixed; ledger
jump p95 rose 10.6 µs (2.1%) against fixed in the repeat.

Both tight series reproduced 23,622 hits, 3,782 stores and no denial
at 917,504 B. References: 22,660–22,739 hits, 1,008–1,019 stores and
839–841 denials. No tight arm prepared outputs early.

**No default recovery.** New won 68 medians, 60 tails and 42 jointly
against fixed, 46/65/33 against gated; release intervals 68/62/43 and
45/65/32. Ledger sweep lost 2.1/0.6 µs (1.1/0.2%) against fixed and
0.4/4.0 µs (0.2/1.7%) against gated. All default arms had 23,622 hits
and 1,835,008 B peak. Gated/fixed/new stores 3,746/3,731/3,754, denials
13/13/9, early outputs used 22,832/22,807/22,802 with 185 unused each.
No capture or preparation failures or trims. Narrow GL state resets
and glyph matrix shortcuts had mixed exploratory results and were reverted.

[setup]: port-ahead.md#reproduction
[raw]: port-private-tight.csv
[busy]: port-private-tight-busy.csv
[older]: port-private-tight-older.csv
[ob]: port-private-tight-older-busy.csv
[full]: port-private-default.csv
[fb]: port-private-default-busy.csv
[repeat]: port-private-tight-repeat.csv
[rb]: port-private-tight-repeat-busy.csv

## What changed

In the [previous policy][relay], a one-image owner could composite a
verified anchor after a renewal denial. Eventually it had to drop that
anchor and draw a frame from scratch. If the last GL read was still
pending at the next draw, the cold denial could cost another eight
direct draws. The [retest][quiet] found that these bypasses coincided
with a large increase in ledger tail time.

`ff07ab40` changes the backing only for a GL port that can fit one
rounded image but not two. Allocate a private, renderable surface of the
exact port size under the original charge. Verify a temporary image's
size, texture backing and texture bytes, then drop the view. Don't retain
snapshots of the private surface: writes must not force a second backing.

Both the fresh EGLImage export and this surface are textures on the same
Ganesh context. On a hit, draw the proved band, then repaint both exposed
edges. On a roll, copy the complete port back into the private texture
with nearest sampling and `Src`, before live chrome. The destination
bounds crop the copy. The ordered reads and writes never require the
relay to return a leased allocation for painting. Never paint into the
previous output. Update the contributor evidence with the refreshed
pixels. A size mismatch discards the old surface even at equal price.

The account stays charged until proof of final use, including on resize
or trim. Failed capture still backs off. Keep the existing shared pool,
owner caps, retirement fences and cold-denial bypass. No early GL output
allocation on this budget. Use the existing projected GPU edge price on
in-place refreshes too. This tests that combination, not storage alone.
Vulkan can wrap a render-target-only export: sampling it could copy an
entire frame. Keep its subset snapshots and denied-renewal policy.

## Correctness

`prime_port_after_handoff` on the RX 7900 XTX and Raphael compared
20,880 exported frames with independent direct replay after acquisition:
6,192 batch-only, 12,384 ordinary automatic at both budgets and 2,304
edit, pressure and limit cases. All matched, including reversal before
an edit. All 16 pinned rechecks after teardown matched. Four of those
hold GL outputs from refreshes across later writes to the private cache.
After acquisition, without a flush, the GL test also checks that the
private texture name stays fixed through every roll within a trace.

The two Vulkan counter checks, tiled EGL import and two-credit PRIME
negotiation passed on both devices. These are correctness checks only.
Default Rust: 1,130 passed, 11 ignored. Dual-API diagnostic release:
1,187 passed, 26 ignored. Formatting, strict Clippy and individual API
checks passed. Raster diagnostics retain the unused `visible` warning.
Mix seed `393750`: 1,635/1,636 passed, 49 excluded. The known failure at
`test/emerge_skia/diagnostics_test.exs:68` rejects ambiguous selection
between two DRM devices.

[relay]: port-relay.md
[quiet]: port-quiet.md
