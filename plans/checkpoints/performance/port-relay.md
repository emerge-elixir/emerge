# PRIME credit return before lease retirement

**Confirmed a way to lose a frame, not the cause of every timeout.**
`77e1dc8e` corrects a relay race in `d6ddb844`. This is a delivery
safeguard. It does not change rendering, reuse policy, frame pacing,
snapshot budgets, the number of exports or GPU synchronization.

## What failed

1. A consumer releases the last holder. `VideoInterop.LeaseOwner` queues
   the final callback and still counts the entry against `max_active`.
2. The release executor calls the dirty I/O NIF. It drops the export,
   its storage grant and its native credit, waking the display thread.
   The callback result has not necessarily reached the owner yet.
3. An accepted wheel input produces a fresh export. The native producer
   sends it to the relay on the now available credit. With one credit,
   if the reservation reaches the owner before the result, the owner
   correctly rejects it as `{:error, {:caller_owned, :capacity}}`.
4. Previously the relay explicitly released and discarded that export.
   The display had already drawn it. No further input or draw was due.
   The receiver could wait forever for an already rendered frame.

The [relay][relay] now keeps that **one caller-owned export** charged
on its existing native credit. No polling, timer or extra producer
credit. Enable successful retirement notifications and try to issue
that same frame when this owner frees capacity. A failed callback does
not count. Further arrivals while waiting follow `:drop_new`. Stop,
disconnect and owner failure discard the still unissued export. Never
retry a transfer or release an already transferred token from the relay.

## Evidence

- The [ExUnit regression][test] uses a real one-credit lease owner and
  suspends the release callback with a message barrier. No GPU required.
  Before the change the relay attempted to release the synthetic next
  token via the NIF. Now the callback can finish, the waiting frame is
  delivered exactly once and the second lease retires normally. A notice
  from a different owner cannot wake issuance.
- Tested on the RX 7900 XTX using the [ledger wheel workload][setup],
  default GL and tiled Vulkan at one-image credit. One export credit
  each. For the diagnostic build only, delay the callback by 3 ms after
  `Native.headless_prime_release_backend_token/1` returns `:ok`. Log the
  issue result on refusal. The old relay timed out on the **first**
  reversal on both APIs. The input returned `:ok`, the relay saw native
  sequence 2 and reservation returned `:capacity`. After five seconds
  the owner had issued only the mount lease, now retired. Both display
  threads reported two candidates. This isolates a delivery failure
  after native drawing, not a missing wheel or a failure to draw.
- With the same delay, both fixed relays deferred and delivered all 128
  successive changed frames. One late tiled interval at 240 Hz, none
  on GL. The deliberate wait dominates those timings. With a barrier
  instead of the delay, both APIs passed two scenarios: release the
  barrier and deliver exactly once; or stop while waiting, confirm the
  export is cleared during draining and finish shutdown only after
  the callback returns. No late delivery on stop.
- Without the delay, 150,000 consecutive ledger reversals per API on
  **each** version completed with no timeout or late receipt or release
  interval. Every session saw 150,001 candidates, 149,999 hits and one
  capture. No refusal was observed in the old diagnostic build during
  this stress run. The two-credit [hardware checks][credits] also passed
  on renderD128 and renderD129 with the unmodified fixed application.

The [two GL timeouts][ahead] and [tiled timeout][quiet] predate issue
tracing. Do not assign their cause retroactively. A long successful run
alone would not have exposed this race, even with the old relay.

## Matched release delivery

Both arms use the archived `d6ddb844` dual-API diagnostic NIF and
matching application. The only replacement in `new` is the production
relay module at `77e1dc8e`. No diagnostic delay, barrier, logging or
other test hook in either. `gated` is the previous implementation.

Use the [same wheel harness and fixtures][setup] and the same release
and input timing boundaries as the [previous retest][quiet]. One export
credit, `EMERGE_BENCH_PORT=1`, fresh VMs, 128 inputs per trace, ledger
then Cards. RX 7900 XTX renderD128, CPU 4–7, `+S 4:4`, exclusive lock.
Run GL, tiled, linear at [default budget][default] and tiled then GL at
[one-image credit][tight]. Alternate `gated new` for default, `new gated`
for tight. Discard round zero; 31 measured pairs per fixture and path.
Check for Rust builds and tests and Mix builds and tests before pairs
and after VMs. Rerun complete interrupted pairs, not individual arms.
Boundary checks cannot exclude all contention. Keep all slow sessions
and denials with no observed interference.

CSV times are ns; counters include mount. Tables give the difference
between median session p50s and between median session p95s, in µs
and as a percentage of `d6ddb844`. Negative savings mean slower.
Wins count lower p50 / lower p95 / both in each pair, out of 31.
L = ledger, C = Cards, Tile and Lin = Vulkan, GL = OpenGL.

**Not a speedup.** Keep the fix and keep `d6ddb844` as a performance
reference. Successful retirement now sends a notification even when the
relay is not waiting. The matched runs cannot isolate its cost from all
other variation. Do not lower the next optimization's target.

- Default advance and sweep: 160 / 182 / 113 wins out of 372 for wheel
  delivery, 160 / 181 / 113 for release intervals. GL Cards sweep cost
  4.1 µs median and 6.4 µs p95 (2.0% and 2.2%); tiled ledger advance
  saved 5.9 µs p95 with almost no median change. The largest relative
  p95 regression was 3.6% on linear ledger reverse.
- Both default arms had 70,866 hits. Stores 11,329 → 11,306, denials
  5 → 10, peak snapshot charge 1,835,008 B. GL used 22,880 of 23,066
  prepared outputs before and 22,859 of 23,045 after.
- One-image advance and sweep: 97 / 114 / 56 wins out of 248; release
  intervals 98 / 114 / 57. Tiled Cards advance p95 rose 8.8 µs (2.6%).
  Hits 45,425 → 45,482, stores 2,031 → 2,036, denials 1,682 → 1,681,
  peak 917,504 B and no early outputs. No failed captures, pressure
  trims or failed preparations in either series.
- No timeouts and no late receipts at 240 Hz in 95,232 default and
  63,488 one-image inputs per arm. One late release interval on the
  previous GL Cards reverse, default round 20. No late release intervals
  on the fixed build. Neither arm had the diagnostic delay or an issue
  trace. A completed run does not prove that the relay ever had to wait.

### Default budget vs `d6ddb844`

| Trace   | Target | P50 µs |  P50 % | P95 µs |  P95 % |     Wins |
| ------- | ------ | -----: | -----: | -----: | -----: | -------: |
| Sweep   | L/Tile |    1.4 |   0.8% |    2.8 |   1.2% | 15/18/12 |
| Sweep   | L/Lin  |   −1.1 |  −0.5% |   −0.0 |  −0.0% |  13/15/9 |
| Sweep   | L/GL   |   −0.7 |  −0.4% |    1.0 |   0.4% | 14/13/10 |
| Sweep   | C/Tile |   −1.5 |  −0.7% |   −4.8 |  −1.6% |  12/13/6 |
| Sweep   | C/Lin  |   −1.1 |  −0.5% |   −5.2 |  −1.7% |  14/11/7 |
| Sweep   | C/GL   |   −4.1 |  −2.0% |   −6.4 |  −2.2% |  11/13/6 |
| Advance | L/Tile |    0.0 |   0.0% |    5.9 |   2.8% | 16/18/12 |
| Advance | L/Lin  |   −0.1 |  −0.0% |    3.7 |   1.6% | 14/20/13 |
| Advance | L/GL   |    0.1 |   0.0% |    0.6 |   0.3% |  10/14/9 |
| Advance | C/Tile |   −0.6 |  −0.3% |    5.8 |   2.1% | 13/20/12 |
| Advance | C/Lin  |   −0.2 |  −0.1% |    4.1 |   1.4% |  14/14/9 |
| Advance | C/GL   |   −0.3 |  −0.2% |   −2.7 |  −1.0% |  14/13/8 |
| Reverse | L/Tile |   −2.0 |  −1.3% |    0.9 |   0.5% |  15/11/8 |
| Reverse | L/Lin  |   −1.2 |  −0.7% |   −7.5 |  −3.6% | 14/15/11 |
| Reverse | L/GL   |    0.6 |   0.3% |    4.0 |   2.0% |  12/14/8 |
| Reverse | C/Tile |   −1.3 |  −0.8% |   −4.5 |  −2.1% |  14/13/9 |
| Reverse | C/Lin  |   −3.0 |  −1.6% |   −1.6 |  −0.7% | 12/16/10 |
| Reverse | C/GL   |   −0.6 |  −0.3% |    3.9 |   1.7% | 13/17/10 |
| Jumps   | L/Tile |   −2.3 |  −0.7% |   −5.4 |  −1.5% |  10/11/5 |
| Jumps   | L/Lin  |    2.4 |   0.7% |    1.2 |   0.3% | 23/16/15 |
| Jumps   | L/GL   |   −2.0 |  −0.4% |   −6.7 |  −1.3% | 15/15/12 |
| Jumps   | C/Tile |   −1.4 |  −0.4% |   −3.1 |  −0.8% |  13/15/8 |
| Jumps   | C/Lin  |    0.4 |   0.1% |   −2.0 |  −0.5% |  11/16/8 |
| Jumps   | C/GL   |   −4.8 |  −1.3% |   −7.6 |  −1.9% |  11/12/8 |

### One image vs `d6ddb844`

| Trace   | Target | P50 µs |  P50 % | P95 µs |  P95 % |     Wins |
| ------- | ------ | -----: | -----: | -----: | -----: | -------: |
| Sweep   | L/Tile |   −1.7 |  −0.8% |   −2.3 |  −0.7% | 12/15/10 |
| Sweep   | L/GL   |   −0.9 |  −0.4% |    6.6 |   1.5% | 13/18/10 |
| Sweep   | C/Tile |   −3.5 |  −1.5% |   −1.1 |  −0.3% |  11/18/9 |
| Sweep   | C/GL   |   −3.8 |  −1.5% |   −5.0 |  −1.3% |   9/11/3 |
| Advance | L/Tile |   −0.5 |  −0.3% |   −2.0 |  −0.6% |  11/12/3 |
| Advance | L/GL   |    0.3 |   0.2% |    1.3 |   0.3% | 12/14/10 |
| Advance | C/Tile |    0.4 |   0.2% |   −8.8 |  −2.6% |  15/14/6 |
| Advance | C/GL   |    1.3 |   0.6% |   −0.4 |  −0.1% |  14/12/5 |
| Reverse | L/Tile |   −1.0 |  −0.6% |   −0.6 |  −0.3% |  14/13/9 |
| Reverse | L/GL   |    0.4 |   0.3% |    1.5 |   0.7% | 13/16/10 |
| Reverse | C/Tile |    0.6 |   0.3% |    0.7 |   0.4% | 15/16/13 |
| Reverse | C/GL   |   −2.2 |  −1.2% |   −0.1 |  −0.0% |  11/15/7 |
| Jumps   | L/Tile |    0.5 |   0.2% |    0.5 |   0.2% | 15/17/11 |
| Jumps   | L/GL   |    1.4 |   0.3% |    9.6 |   1.9% | 18/18/15 |
| Jumps   | C/Tile |   −0.8 |  −0.2% |    1.4 |   0.3% |  11/18/7 |
| Jumps   | C/GL   |   −0.5 |  −0.1% |   −2.6 |  −0.6% |  16/11/9 |

## Interrupted groups

- [default: 7 pairs][busy-default]
- [tight: 1 pair][busy-tight]

## Checks

- 18 focused ExUnit tests passed. `mix format --check-formatted` passed
  on the changed Elixir source and test. Full `mix test --max-cases 2`
  with `+S 4:4`, seed 361628: 1,635 of 1,636 passed, 49 excluded. The
  existing diagnostics assertion does not accept ambiguous selection
  across the two DRM devices on this host.
- `cargo test --locked`: 1,130 passed, 11 ignored. No Rust changes.
  The benchmark NIF was identical in the two applications (SHA-256
  `e9ea404ae32bed671a99306e5725a0249ff36a3546072dbf7f3b95b01f4880c0`).

[relay]: ../../../lib/emerge_skia/headless_prime_session.ex
[test]: ../../../test/emerge_skia/headless_prime_session_test.exs
[setup]: port-ahead.md#reproduction
[credits]: ../headless-prime.exs
[ahead]: port-ahead.md
[quiet]: port-quiet.md
[default]: port-relay-default.csv
[tight]: port-relay-tight.csv
[busy-default]: port-relay-default-busy.csv
[busy-tight]: port-relay-tight-busy.csv
