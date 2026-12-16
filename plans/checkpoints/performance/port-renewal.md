# Keep a verified scroll snapshot on denied renewal

**Faster under a one-image cap.** The [previous GPU slice][batch] could
store a snapshot but not replace it under this limit. On each denial it
lost eight draws of possible reuse. `b25489e3` suppresses new stores for
the same eight draws but continues to test the original image for hits.
Both versions use the same peak credit, 917,504 B. This is diagnostic only.

## Target: advance and sweep with room for one snapshot

Against `cbe484e6`, all 12 target cases improved in both delivered median
and p95 across 31 matched rounds. On tiled Vulkan Cards sweep, median fell
140.8 µs and p95 fell 133.0 µs. On ledger sweep the savings were 592.4 and
525.1 µs. Cards advance had the smallest median savings, about 5–6 µs,
but saved 133–181 µs at p95. The new arm won 354/372 median pairs,
367/372 p95 pairs and both in 350 pairs. This passes the [slice rule][plan]
for these workloads, not a claim about scrolling with ample credit.

Typical counts across 128 inputs plus mount. No capture failures. A denial
is one rejected reservation, not the subsequent suppressed draws.

| Fixture | Trace   | Hits B | Hits N | Stores B/N | Denied B/N |
| ------- | ------- | -----: | -----: | ---------: | ---------: |
| Cards   | Advance |     87 |    123 |        5/5 |        4/4 |
| Cards   | Sweep   |     57 |    120 |        8/8 |        7/7 |
| Ledger  | Advance |     67 |    121 |        7/7 |        6/6 |
| Ledger  | Sweep   |     41 |    117 |       9/11 |       9/10 |

Ledger sweep stored two more snapshots but saved far more drawing than they
cost. It reused 21.53 million pixels instead of 8.43 million. In 11 of 124
single-image GL target runs the new arm still bypassed at least one draw:
a cold reservation can be denied while the last use of the retired image
is pending. Ledger sweep round 20 had 99 hits and a 797.0 µs p95. No extra
wait or speculative reuse of the credit. Keep these runs in the comparison.

All tables: B = previous, N = new. Times are µs, the medians of the 31
per-run statistics. Saved = (B − N) / B before rounding. Wins are counts
of faster p50/p95 pairs, each out of 31. Tiled and linear are Vulkan; GL
is linear OpenGL. Reverse (one store) and jumps (no stores) are controls,
not denied renewals.

### Ledger · one-image budget

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 229.2 | 203.9 |  11.0% | 911.8 | 382.5 |  58.0% | 31/30 |
| Tiled  | Sweep   | 820.4 | 228.0 |  72.2% | 912.5 | 387.4 |  57.5% | 31/30 |
| Tiled  | Reverse | 160.0 | 162.6 |  −1.7% | 198.2 | 196.9 |   0.7% | 13/10 |
| Tiled  | Jumps   | 365.7 | 363.8 |   0.5% | 412.4 | 409.5 |   0.7% | 16/16 |
| Linear | Advance | 246.6 | 220.2 |  10.7% | 908.8 | 386.8 |  57.4% | 31/31 |
| Linear | Sweep   | 862.4 | 242.2 |  71.9% | 947.7 | 405.4 |  57.2% | 31/31 |
| Linear | Reverse | 173.8 | 170.6 |   1.8% | 227.5 | 221.2 |   2.8% | 21/17 |
| Linear | Jumps   | 390.9 | 390.9 |   0.0% | 439.8 | 436.9 |   0.7% | 13/16 |
| GL     | Advance | 243.4 | 216.8 |  10.9% | 794.4 | 478.9 |  39.7% | 30/31 |
| GL     | Sweep   | 724.8 | 244.9 |  66.2% | 811.4 | 487.8 |  39.9% | 31/31 |
| GL     | Reverse | 171.6 | 170.8 |   0.4% | 211.5 | 211.2 |   0.1% | 14/14 |
| GL     | Jumps   | 507.8 | 514.4 |  −1.3% | 560.3 | 569.5 |  −1.6% | 11/12 |

### Cards · one-image budget

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 235.7 | 230.8 |   2.1% | 515.3 | 366.4 |  28.9% | 25/30 |
| Tiled  | Sweep   | 397.0 | 256.2 |  35.5% | 533.1 | 400.1 |  24.9% | 31/30 |
| Tiled  | Reverse | 187.1 | 186.5 |   0.4% | 225.2 | 234.4 |  −4.1% | 14/15 |
| Tiled  | Jumps   | 374.5 | 377.6 |  −0.8% | 423.3 | 428.9 |  −1.3% |  9/16 |
| Linear | Advance | 253.3 | 247.3 |   2.4% | 546.9 | 365.6 |  33.2% | 26/31 |
| Linear | Sweep   | 419.2 | 277.1 |  33.9% | 557.2 | 420.4 |  24.6% | 31/31 |
| Linear | Reverse | 203.6 | 205.5 |  −1.0% | 250.7 | 250.5 |   0.1% | 16/12 |
| Linear | Jumps   | 403.1 | 404.0 |  −0.2% | 462.2 | 465.0 |  −0.6% | 12/13 |
| GL     | Advance | 246.3 | 240.4 |   2.4% | 497.4 | 364.5 |  26.7% | 25/31 |
| GL     | Sweep   | 388.7 | 265.3 |  31.7% | 514.4 | 397.4 |  22.7% | 31/30 |
| GL     | Reverse | 202.7 | 201.8 |   0.4% | 243.0 | 240.1 |   1.2% | 17/19 |
| GL     | Jumps   | 368.1 | 370.8 |  −0.7% | 425.5 | 423.6 |   0.5% | 13/14 |

## Controls and deadline misses

**No repeatable default-budget speedup.** The default can fund the old
image through retirement and the replacement at once. Most comparisons
exercise identical choices. The largest default median loss was 1.8%
(Cards tiled reverse); the largest p95 loss was 3.2% (Cards linear
reverse). GL Cards sweep won only 8/31 medians and 12/31 tails, slower by
0.9% and 2.0%. Across both budgets the largest control regression was
4.1% at p95 on single-image tiled Cards reverse. Keep `cbe484e6` as a
second reference for controls where it was faster.

Three default GL Cards sweeps had a denied renewal. On rounds 1 and 2,
the new arm kept all 127 hits and made 19 stores instead of 22, but lost
both tails: 322.8 vs 321.5 µs and 338.5 vs 309.5 µs. On round 21 the
previous arm fell to 117 hits and took 462.0 µs at p95 vs 356.3 µs new.
These are not matched denials. Don't infer a transient-denial speedup
from them. Peak credit remained 1,835,008 B for rolling snapshots.

Each budget has 95,232 measured events per arm. Three previous-arm events
exceeded 1000/240 ms, all in single-image GL Cards round 28: two on sweep
and one on jumps. None in the new arm. Neither arm missed a deadline at
the default budget. We repeated [one interrupted pair][busy] and kept
it separate (default GL Cards round 22, `rustc` after N). No late events in
that attempt. Isolated slow runs with no observed build remain included.

### Ledger · default budget

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 184.5 | 182.3 |   1.2% | 234.9 | 229.9 |   2.1% | 17/21 |
| Tiled  | Sweep   | 193.8 | 192.5 |   0.7% | 244.0 | 241.9 |   0.9% | 14/16 |
| Tiled  | Reverse | 158.9 | 157.0 |   1.2% | 191.8 | 192.4 |  −0.3% | 15/14 |
| Tiled  | Jumps   | 363.5 | 364.0 |  −0.1% | 407.1 | 401.9 |   1.3% | 17/19 |
| Linear | Advance | 204.6 | 206.4 |  −0.9% | 254.3 | 254.1 |   0.1% | 13/13 |
| Linear | Sweep   | 214.0 | 216.3 |  −1.1% | 260.9 | 256.6 |   1.7% | 14/18 |
| Linear | Reverse | 170.6 | 171.0 |  −0.2% | 217.8 | 213.0 |   2.2% | 15/17 |
| Linear | Jumps   | 389.7 | 388.8 |   0.2% | 434.7 | 431.7 |   0.7% | 19/16 |
| GL     | Advance | 199.3 | 198.4 |   0.4% | 242.3 | 238.4 |   1.6% | 20/21 |
| GL     | Sweep   | 210.6 | 211.4 |  −0.4% | 257.9 | 259.0 |  −0.4% | 15/14 |
| GL     | Reverse | 166.5 | 168.2 |  −1.0% | 205.9 | 203.2 |   1.3% | 14/16 |
| GL     | Jumps   | 506.8 | 506.4 |   0.1% | 550.8 | 554.0 |  −0.6% | 16/13 |

### Cards · default budget

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 219.7 | 218.3 |   0.6% | 288.1 | 284.7 |   1.2% | 20/17 |
| Tiled  | Sweep   | 222.7 | 223.2 |  −0.2% | 311.8 | 307.1 |   1.5% | 12/19 |
| Tiled  | Reverse | 179.7 | 182.9 |  −1.8% | 222.8 | 225.0 |  −1.0% | 16/15 |
| Tiled  | Jumps   | 374.4 | 376.5 |  −0.6% | 424.3 | 425.3 |  −0.2% | 11/13 |
| Linear | Advance | 235.9 | 236.1 |  −0.1% | 305.2 | 306.0 |  −0.3% | 18/17 |
| Linear | Sweep   | 238.4 | 241.7 |  −1.4% | 324.1 | 327.3 |  −1.0% | 11/12 |
| Linear | Reverse | 199.8 | 201.9 |  −1.1% | 240.7 | 248.5 |  −3.2% | 13/11 |
| Linear | Jumps   | 398.1 | 401.2 |  −0.8% | 454.1 | 457.8 |  −0.8% | 12/11 |
| GL     | Advance | 229.7 | 229.8 |  −0.1% | 306.1 | 305.2 |   0.3% | 12/18 |
| GL     | Sweep   | 233.0 | 235.2 |  −0.9% | 325.5 | 332.0 |  −2.0% |  8/12 |
| GL     | Reverse | 195.7 | 194.5 |   0.6% | 234.8 | 234.5 |   0.1% | 18/13 |
| GL     | Jumps   | 364.2 | 368.8 |  −1.2% | 414.8 | 416.3 |  −0.4% |  8/14 |

## Why this helps

Timing only hits would miss the problem. A snapshot can cover less and
less of a moving document. When repainting exposed rows gets expensive,
the [selector][port] tries to capture the completed result before chrome.
An 891,520 B image uses 917,504 B of rounded credit. Replacing it in the
same draw needs 1,835,008 B even though the cache holds only one entry:
the GPU may still be reading the first image when writing the second.

Previously, after a denied renewal, the owner dropped the image and
bypassed the whole port path for eight draws. This also lost the [glyph
batching][batch] attached to that path. The new [owner][owner] still
suppresses **all new stores for eight draws**. A denied renewal now leaves
the original pixels and their matching evidence together. Every later hit
still needs the full ordered contributor comparison and profitability
check against that original image. Never relabel it with a newer origin.
The speed difference includes both saved replay and keeping batches on
the path. This comparison does not separate their contributions.

- Transient denial: let the next eligible renewal try after the delay.
  No extra fence wait, capture, or pool lock to retry on intervening hits.
- If two generations cannot fit the owner cap and a roll is still warranted
  on the last suppressed draw, retire the anchor **after** that hit. A
  later frame can store its directly drawn result only if credit is free.
  A reversal with no roll needn't evict. A miss requesting a new image
  during the delay cannot keep an unrelated anchor in its place.
- A denied cold store still bypasses for eight draws. Pressure still trims;
  a failed transfer still discards and backs off 120 draws. [Residency and
  completion rules][credits] have not changed. A delayed or unknown fence
  can prevent a new capture even when no image is left in the cache.

The single-image limit is a reproducible admission constraint. It does not
simulate driver exhaustion or show how often real clients compete for a
slot. The default control allows both generations. The 16 MiB shared pool,
4 MiB owner ceiling, two viewport limit, pressure veto and PRIME lease
contract remain in force. No new public setting or default caching.

## Checks

The [handoff test][hardware] now compares exported pixels at both budgets
on renderD128 and renderD129, for GL, tiled Vulkan and linear Vulkan. It
compares against separate unbatched direct replay after acquisition, not
against the producer's intermediate surface. All 12,384 scroll frames and
2,304 repeated edit/limit/pressure frames matched byte for byte. All 12
pinned exports were unchanged after teardown. [Account tests][tests] cover
the difference between a transient denial, an unfundable replacement and
a miss, and hold the final use fence pending through eviction.

The test-only follow-up `7561c09a` changes the first six steps of the
synthetic edit sequence. After a denied renewal with room for one 340×200
image, reversing from 101 to 61 px must hit the original snapshot while
stores are deferred. The next frame edits a visible nested label and must
not hit. Counts above are for this final suite, not a sum of both runs.

Both GPUs also passed the linear and tiled Vulkan counter regressions and
EGL tiled import. Default Rust: 1,130 passed; dual-API release: 1,182
passed. Clippy, format and single-API checks passed. Raster diagnostics
still warn about unused `LayerCache::visible`. Mix: 1,633/1,634. The
existing assertion at
`diagnostics_test.exs:68` rejects the two-device ambiguity error.

## Reproduction

Follow the [previous fixture and device setup][setup] and use its release
NIF for the baseline. Both versions use `wayland-all`, `presentation-probes`
and `bench-diagnostics` together, locked dependencies and identical Elixir
modules. These are separate immutable builds:

```text
B  cbe484e6c4f88a135805e2e041a4c39537f2d234
N  b25489e33f99655191e5d85d64726cd02cdb71a3
```

Under `scripts/performance-lock.sh exclusive` on the RX 7900 XTX, run the
same [wheel script][wheel] with `EMERGE_BENCH_PORT=1` in every VM. Set
`EMERGE_BENCH_PORT_BYTES=917504` in both arms for the single-image test.
Unset the byte override in both arms for the default controls. Match the
output offer in each pair: `0200000028a01f04` tiled Vulkan, `0` linear
Vulkan and `0` GL. The two Vulkan layouts are never compared to each other.

Fresh VM per arm on cores 4–7, `+S 4:4`. Each round pairs both ledger arms,
then both Cards arms. Discard round zero; run N first on odd rounds and B
first on even ones through round 31. Check for `rustc` before each pair and
after each VM; repeat the entire pair if a build is observed. Boundary
sampling cannot detect every disturbance. Keep slow and denied runs in
the results; do not filter on frame times.

Each trace uses a new 584×506 session, one PRIME credit and 128 wheel
events, one outstanding at a time. Time dispatch to actual frame receipt,
including selection, backoff, drawing, capture and producer handoff. Omit
mount, descriptor checks, lease release and teardown. GL can return a
fence before completion. Vulkan already waits. This isn't scanout latency.
[Raw measurements][csv] are in ns. Cache counters include mount.

[plan]: ../../retained-render-cache.md
[batch]: port-glyph-batch.md
[setup]: port-glyph-batch.md#measurement-and-reproduction
[port]: ../../../native/emerge_skia/src/tree/paint/recording/local/port.rs
[owner]: ../../../native/emerge_skia/src/session/prime_output/residency.rs
[tests]:
  ../../../native/emerge_skia/src/session/prime_output/residency/tests.rs
[hardware]:
  ../../../native/emerge_skia/src/session/prime_output/scroll_test.rs
[credits]: port-residency.md
[wheel]: ../../../bench/scroll_frames.exs
[csv]: port-renewal.csv
[busy]: port-renewal-busy.csv
