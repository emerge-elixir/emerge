# PRIME scroll snapshot residency

[Cache plan][plan], source `7349056465d8e6e939be6695391e34b9764b14fa`.
Follow up the [GPU scroll experiment][gpu]. Charge overlapping generations,
include completion and pressure handling in live delivery, and isolate the
zero-hit jump control. This is still opt-in `bench-diagnostics` code.

This checkpoint measures against uncached replay. See the [paired comparison
with the previous slice][delta] for the cost of adding residency controls.

## What the limit covers

The [PRIME owner][owner] still holds just one replayable image. Before
asking Ganesh for a strict subset, reserve its RGBA8 bytes rounded up to
64 KiB. Check the returned texture, size and `Image::texture_size()` against
that credit. The Skia value is an estimate, **not** physical VRAM usage.
Never read the destination to choose a candidate. Keep the existing limit
of one composite and one capture in a frame; neither is free on renewal.

- Per owner: at most two viewport color buffers, 4 MiB and the diagnostic
  `EMERGE_BENCH_PORT_BYTES` ceiling, whichever is smallest. Zero bypasses
  selection. The single-image ceiling remains 2 MiB of RGBA. No changes to
  PRIME export credits, media or tree admission, or public configuration.
- Across owners: a shared 16 MiB ceiling and 16 fixed slots in this NIF,
  even across APIs or different devices. Charge before capture under a
  short lock. No driver query under that lock. An ordinary resident hit
  doesn't take it. Retiring generations still count. On denial, finish the
  frame without the capture and defer new attempts for eight draws. Back
  off 120 draws on a failed or incompatible snapshot. No second replay.
- Vulkan PRIME already waits for completion. Implicit GL already finishes
  before handoff. For explicit GL, duplicate the existing sync file, not
  the export. Poll retirement with zero timeout. Don't move a retirement
  fence forward on each subsequent hit. No third generation while an old
  one is still retiring. On owner teardown a slot can outlive its context;
  reclaim it at a later reservation only on proven completion. Unknown
  completion can strand a slot rather than silently erase its charge.
- The [Vulkan monitor][pressure] checks the actual drawing device for
  `VK_EXT_memory_budget` and a single device-local heap. No new required
  extension. Check at most every 100 ms on active draws. Subtract usage and
  the larger of 64 MiB or four export allocations from the heap budget.
  Require **the entire shared pool** to fit within 1/16 of that remainder.
  This is a conservative veto, not a way to increase the cap. It avoids
  separate spending of the same sampled allowance by different owners.
  Stop and trim below 256 MiB spare; resume after three consecutive samples
  at or above 512 MiB. Missing data doesn't reopen a closed gate. GL and
  devices without an unambiguous sample use the fixed caps and backoff.

The 560×398 image had an 891,520 B Skia estimate, 917,504 B reserved, and
**1,835,008 B** peak reservation when rolling to another anchor. Never
interpret a retired credit as proof the driver returned that memory. These
limits don't bound Ganesh scratch, internal caching, allocator padding or
other GPU clients. The thresholds are experimental, not calibrated for
Wayland, direct DRM, different heaps or a production multi-entry cache.

## Post-handoff and pressure checks

Use the [previous fixtures and hardware][gpu], both devices, GL, tiled
Vulkan and linear Vulkan. The [external reader][hardware] matched all
6,192 scroll frames again, and all 12 pinned exports after teardown.
Also compare 48 changed scenes on each path under each of four limits.
These synthetic scenes are the same in both fixture runs: 1,152 additional
comparisons across devices and paths, repeated twice. All matched. No
readbacks or extra device waits in the timed producer.

[Edits][edits] change a visible nested label, inherited font size, insert
and remove a row, swap two rows, change the opaque background and switch
to 1.25 scale. Each edit starts a six-frame block. Require zero hits on
those edit frames; compare every frame against direct, including on CPU.
Use a 340×200 port on the same 584×506 target. Its 272,000 B RGBA payload
needs 327,680 B of credit. At 1.25 scale it needs 458,752 B.

| Limit (B) | Hits | Stores | Denials | Peak charged (B) | Control            |
| --------: | ---: | -----: | ------: | ---------------: | ------------------ |
|         0 |    0 |      0 |       0 |                0 | Bypass             |
|   327,679 |    0 |      0 |       5 |                0 | One byte short     |
|   327,680 |    8 |      3 |       4 |          327,680 | One image only     |
|   Default |   27 |      8 |       0 |          786,432 | One injected pause |

The pause trims a live image after a real hit and bypasses two draws.
[Test controls][tests] separately hold synthetic completion descriptors
unsignaled through renewal and teardown, exhaust shared credits and reject
a non-texture capture. Simulate oscillating pressure, missing samples and
recovery. Both real devices reported a local heap and ample room. No claim
of sustained physical memory pressure, device loss or allocator exhaustion.

## Live delivery

[Raw samples][csv] are in ns. Same fixtures, GPU, clock boundary and CPU
affinity as [before][gpu]. Time one wheel input to receipt of the actual
frame; no consumer sampling or physical presentation. GL may still have
GPU work pending. Fresh VMs and one outstanding event, identical modifier
and credit limit one in both arms. Exclude mount, setup, descriptor checks
and lease release. Include selection, stores, accounting and completion
handling. Compare optimized direct without diagnostics to automatic. For
tiled Cards rotate a third arm, the diagnostic build without selection.
Otherwise alternate order. Discard round zero; 31 rounds × 128 events per
arm per case. Medians of run statistics in µs; wins are p50/p95 counts
out of 31. Positive percentages indicate lower time. Tiled and linear
are Vulkan. GL is linear OpenGL.

Against **direct replay**, including completion and residency accounting,
all 18 reuse cases were faster. On Cards, median savings ranged from
0.176 to 0.255 ms (40.8–53.2%), p95 from 30.9 to 50.9%. On the ledger,
median savings ranged from 0.499 to 0.702 ms (66.8–79.7%), p95 from 63.0
to 75.4%. Automatic won 558/558 median and 557/558 p95 pairs. Across the
six jump controls p50 and p95 were within 2.1% of optimized direct.

No interval exceeded 1000/240 ms among 95,232 events per main arm. One
of 15,872 events in the third, diagnostic direct arm exceeded it (sweep).
No concurrent rustc observed at VM boundaries. D = direct, A = automatic.

### Cards

| Path   | Trace   | p50 D | p50 A |  Saved |  p95 D | p95 A |  Saved | Wins  |
| ------ | ------- | ----: | ----: | -----: | -----: | ----: | -----: | ----- |
| GL     | Reverse | 438.1 | 223.3 |  49.0% |  493.6 | 265.3 |  46.3% | 31/31 |
| GL     | Advance | 432.3 | 256.1 |  40.8% |  518.1 | 353.7 |  31.7% | 31/31 |
| GL     | Sweep   | 458.9 | 259.4 |  43.5% |  530.8 | 366.8 |  30.9% | 31/30 |
| GL     | Jumps   | 448.9 | 451.8 |  −0.6% |  502.5 | 509.5 |  −1.4% | 18/14 |
| Tiled  | Reverse | 458.6 | 214.5 |  53.2% |  522.3 | 256.5 |  50.9% | 31/31 |
| Tiled  | Advance | 457.6 | 250.8 |  45.2% |  544.0 | 340.7 |  37.4% | 31/31 |
| Tiled  | Sweep   | 485.2 | 253.1 |  47.8% |  658.5 | 365.4 |  44.5% | 31/31 |
| Tiled  | Jumps   | 475.0 | 476.9 |  −0.4% |  531.6 | 542.7 |  −2.1% | 12/10 |
| Linear | Reverse | 480.9 | 226.1 |  53.0% |  532.5 | 274.4 |  48.5% | 31/31 |
| Linear | Advance | 479.0 | 267.2 |  44.2% |  557.5 | 340.9 |  38.9% | 31/31 |
| Linear | Sweep   | 503.5 | 269.4 |  46.5% |  574.7 | 363.9 |  36.7% | 31/31 |
| Linear | Jumps   | 499.5 | 501.0 |  −0.3% |  544.7 | 550.1 |  −1.0% | 10/16 |

### Ledger

| Path   | Trace   | p50 D | p50 A |  Saved |  p95 D | p95 A |  Saved | Wins  |
| ------ | ------- | ----: | ----: | -----: | -----: | ----: | -----: | ----- |
| GL     | Reverse | 746.9 | 185.2 |  75.2% |  822.3 | 235.2 |  71.4% | 31/31 |
| GL     | Advance | 739.1 | 238.3 |  67.8% |  813.6 | 295.6 |  63.7% | 31/31 |
| GL     | Sweep   | 746.8 | 247.9 |  66.8% |  831.8 | 307.6 |  63.0% | 31/31 |
| GL     | Jumps   | 773.3 | 768.7 |   0.6% |  845.2 | 846.9 |  −0.2% | 15/16 |
| Tiled  | Reverse | 873.6 | 177.0 |  79.7% |  939.6 | 230.7 |  75.4% | 31/31 |
| Tiled  | Advance | 842.0 | 237.5 |  71.8% |  938.0 | 314.6 |  66.5% | 31/31 |
| Tiled  | Sweep   | 862.0 | 240.2 |  72.1% |  961.0 | 321.4 |  66.6% | 31/31 |
| Tiled  | Jumps   | 860.8 | 861.1 | −0.04% |  930.2 | 932.4 |  −0.2% | 15/13 |
| Linear | Reverse | 890.7 | 188.3 |  78.9% |  950.8 | 245.5 |  74.2% | 31/31 |
| Linear | Advance | 868.9 | 246.1 |  71.7% |  950.7 | 322.4 |  66.1% | 31/31 |
| Linear | Sweep   | 900.3 | 251.0 |  72.1% |  988.5 | 328.5 |  66.8% | 31/31 |
| Linear | Jumps   | 887.1 | 888.5 |  −0.2% |  948.8 | 954.0 |  −0.5% | 16/16 |

### Churn and denials

Normally 127 hits per reuse trace. Stores including renewals: Cards 1/7/22,
ledger 1/10/33 on reverse/advance/sweep. There were **two real denials**
on GL sweeps. Neither was a failed texture capture. Both stayed within the
same 1,835,008 B peak, backed off eight events and delivered every frame.
With these limits and only one owner, one retirement still outstanding
blocks a third generation. Keep the affected runs in the timing series:

| Document | Round | Hits | Stores | Direct p95 | Auto p95 |
| -------- | ----: | ---: | -----: | ---------: | -------: |
| Cards    |    13 |  117 |     22 |   519.1 µs | 534.9 µs |
| Ledger   |    12 |  117 |     31 |   847.3 µs | 823.1 µs |

A small charge and a high hit count don't guarantee a faster tail in every
run. Try keeping a still-useful anchor on denied renewal before increasing
any cap. Jumps never stored, hit or reserved image bytes.

## Isolate tiled Cards jumps

A [previous run][gpu] showed an 18.4% p95 regression across fresh VMs,
with no stores. In this series, also compare within one VM, renderer,
context, tree and GPU clock history. The benchmark selects the replay path
only after publication. This controls for diagnostic metadata but doesn't
measure its cost. Mount uses direct replay. Alternate 16-event blocks in
ABBA order on even rounds and BAAB on odd rounds, eight cycles per session.
A means automatic and B means direct. Each arm gets 256 events, evenly
split between both jump directions. Discard round zero; use 32 rounds to
balance order. Compare actual paired statistics, not subtracted stages.

Repeat with a zero-byte control in separate VMs. Alternate which VM runs
first every two rounds, independent of the block order. The zero-byte arm
enters the same owner path and checks pressure but draws directly without
examining a port. It should not be mistaken for production direct replay.

| Within session | p50 B | p50 A | p95 B | p95 A | Saved p95 | A wins p95 |
| -------------- | ----: | ----: | ----: | ----: | --------: | ---------: |
| Interleaved    | 474.8 | 476.4 | 563.2 | 590.8 |    −4.90% |       6/32 |
| Repeat         | 474.8 | 477.9 | 518.6 | 519.2 |    −0.12% |      16/32 |
| Zero bytes     | 474.4 | 474.7 | 516.5 | 513.3 |     0.62% |      16/32 |

Times in µs. No late intervals in these 49,152 events. The first run
found a real difference in many pairs: the median paired p95 penalty was
4.64%. It wasn't stable: the repeat's paired penalty was 0.03%. The two
runs' mean times rose 1.08% and 0.87%; the zero-byte control rose 0.10%.
Compare within each row. Neither the absolute tail nor the size of the
penalty stayed constant across runs.

Across fresh VMs on tiled Cards, automatic jumps lost 2.09% at p95 versus
production direct and 0.08% versus diagnostic direct. The three reuse
traces also cleared the target against diagnostic direct (45.5–53.4%
median, 38.9–50.8% p95). Diagnostic direct itself had a 7.95% higher
sweep p95 than optimized direct (711 vs 659 µs). It lost 19/31 tail pairs,
with a median paired penalty of 2.12% and a 0.35% difference at p50.
That gap exists without running the selector. Don't attribute all
cross-build variation to snapshot work or assume diagnostic metadata is
free. The earlier large jump regression didn't reproduce here, but the
source of the tail variance remains unresolved.

## Decision

Keep selection disabled by default. This qualifies a bounded experiment,
not general reuse or physical presentation. Test real contention and the
cost of preserving a useful anchor during retirement. Fit GPU-specific
work prices and measure changing documents in live delivery, not only
in differential pixel tests. Compare the next change with this implementation
and report diagnostic direct variance separately.

## Reproduce

Follow the [earlier instructions][repro] at this revision, including the
separate release NIFs, hardware test, exact modifier and performance lock.
The hardware test now runs the edit and trim controls too. Leave
`EMERGE_BENCH_PORT_BYTES` unset in the main timing runs. Use the same
[wheel harness][harness] for both diagnostic controls. For example, with
Cards on the discrete GPU, after setting up the environment:

```bash
export API=vulkan PRIME_MODIFIER=0200000028a01f04 SCROLL_JUMPS=1
run=(taskset -c 4-7 elixir -pa "$AUTO_EBIN" bench/scroll_frames.exs)
EMERGE_BENCH_PORT=abba "$lock" exclusive "${run[@]}"
EMERGE_BENCH_PORT=baab EMERGE_BENCH_PORT_BYTES=0 \
  "$lock" exclusive "${run[@]}"
```

Interleaving is only for the zero-reuse control. Require 256 candidates
in the enabled runs, zero in the bypass runs and no stores/hits in either.
The CSV records the two disjoint 256-event subsets, not the combined
summary or its four component blocks. Direct counters are zero by
construction. Ordinary trace counters include mount. Don't mix sample
sizes or compare different output layouts as cache savings.

[plan]: ../../retained-render-cache.md
[gpu]: port-gpu.md
[delta]: port-slice-delta.md
[repro]: port-gpu.md#reproduction
[owner]: ../../../native/emerge_skia/src/session/prime_output/residency.rs
[pressure]:
  ../../../native/emerge_skia/src/session/prime_output/residency/pressure.rs
[tests]:
  ../../../native/emerge_skia/src/session/prime_output/residency/tests.rs
[hardware]:
  ../../../native/emerge_skia/src/session/prime_output/scroll_test.rs
[edits]: ../../../native/emerge_skia/src/tree/tests/layer_probe/port.rs
[harness]: ../../../bench/scroll_frames.exs
[csv]: port-residency.csv
