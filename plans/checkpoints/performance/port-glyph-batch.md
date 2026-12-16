# Batch warm glyphs while replaying GPU scroll frames

**Faster than both automatic predecessors.** Under the [slice rule][plan],
use `cbe484e6` as the next GPU port baseline. Keep the residency controls.
The speedup is from cheaper geometry replay, not more snapshot hits. This
is still opt-in `bench-diagnostics` code, not a default renderer change.

## Against the previous slice

The primary cases were ledger advance and sweep. On tiled Vulkan, advance
saved 45.7 µs at median and 60.4 µs at p95. Sweep saved 38.6 and 61.9 µs.
Across both motions and all three paths the median improved 12.8–19.7%
and p95 improved 13.9–20.9%. Each case won at least 30/31 median pairs
and 29/31 tail pairs. The Cards source view improved too.

Across all 18 reuse cases, median and p95 both fell in every case. The new
slice won 549/558 median pairs and 511/558 p95 pairs versus `73490564`.
Disjoint jumps are separate: median fell 18.2–57.6% and p95 14.5–55.8%
without a single snapshot store. These frames execute the most glyphs.

All tables use µs from one wheel event to receipt of the actual frame.
B = baseline in the heading, N = new. Take the median of each arm's 31
run statistics and divide time saved by baseline time. Wins are separate
counts of faster p50/p95 pairs, each out of 31. Tiled and linear are
Vulkan; GL is linear OpenGL. Compare within rows only.

### Ledger vs `73490564`

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 231.9 | 186.2 |  19.7% | 298.6 | 238.2 |  20.2% | 31/29 |
| Tiled  | Sweep   | 234.9 | 196.3 |  16.4% | 306.3 | 244.4 |  20.2% | 31/30 |
| Tiled  | Reverse | 171.6 | 160.4 |   6.6% | 216.8 | 194.9 |  10.1% | 29/24 |
| Tiled  | Jumps   | 861.0 | 364.8 |  57.6% | 922.8 | 408.1 |  55.8% | 31/31 |
| Linear | Advance | 247.8 | 207.2 |  16.4% | 322.1 | 254.9 |  20.9% | 31/29 |
| Linear | Sweep   | 251.3 | 216.8 |  13.7% | 322.5 | 258.3 |  19.9% | 30/29 |
| Linear | Reverse | 185.4 | 171.5 |   7.5% | 236.8 | 214.2 |   9.5% | 30/27 |
| Linear | Jumps   | 894.6 | 389.1 |  56.5% | 945.4 | 433.7 |  54.1% | 31/30 |
| GL     | Advance | 238.5 | 204.7 |  14.2% | 292.1 | 251.4 |  13.9% | 31/29 |
| GL     | Sweep   | 245.9 | 214.4 |  12.8% | 304.5 | 261.5 |  14.1% | 31/30 |
| GL     | Reverse | 182.7 | 172.1 |   5.8% | 229.9 | 216.2 |   6.0% | 28/27 |
| GL     | Jumps   | 770.8 | 506.4 |  34.3% | 837.9 | 558.8 |  33.3% | 31/31 |

### Cards vs `73490564`

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 247.4 | 221.9 |  10.3% | 325.6 | 289.9 |  11.0% | 31/31 |
| Tiled  | Sweep   | 249.3 | 225.0 |   9.7% | 345.8 | 310.7 |  10.1% | 31/29 |
| Tiled  | Reverse | 210.2 | 181.7 |  13.5% | 253.1 | 223.4 |  11.7% | 31/30 |
| Tiled  | Jumps   | 475.1 | 375.4 |  21.0% | 521.2 | 429.6 |  17.6% | 31/31 |
| Linear | Advance | 263.6 | 235.4 |  10.7% | 337.0 | 303.7 |   9.9% | 31/27 |
| Linear | Sweep   | 264.6 | 240.4 |   9.1% | 357.7 | 324.5 |   9.3% | 30/30 |
| Linear | Reverse | 225.2 | 201.9 |  10.4% | 266.1 | 245.3 |   7.8% | 31/27 |
| Linear | Jumps   | 499.4 | 401.2 |  19.7% | 546.6 | 452.3 |  17.2% | 31/30 |
| GL     | Advance | 257.1 | 230.7 |  10.2% | 340.1 | 312.0 |   8.3% | 31/28 |
| GL     | Sweep   | 258.9 | 236.9 |   8.5% | 360.2 | 331.4 |   8.0% | 31/28 |
| GL     | Reverse | 222.0 | 199.3 |  10.2% | 257.5 | 243.9 |   5.3% | 30/27 |
| GL     | Jumps   | 449.2 | 367.4 |  18.2% | 494.5 | 422.5 |  14.5% | 31/30 |

## Against the earlier, lighter slice

The [residency slice][delta] had been slower in 10 of 12 Vulkan reuse
medians. Rerunning `c4737219` alongside both versions confirms the new
code recovers those losses. It also improves both percentiles on all six
GL reuse cases. Against this earlier reference it won 542/558 median and
512/558 p95 pairs. This is the same candidate sample, not a second run.

### Ledger vs `c4737219`

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 233.8 | 186.2 |  20.3% | 296.8 | 238.2 |  19.7% | 31/29 |
| Tiled  | Sweep   | 236.6 | 196.3 |  17.0% | 303.4 | 244.4 |  19.4% | 31/30 |
| Tiled  | Reverse | 171.1 | 160.4 |   6.3% | 218.3 | 194.9 |  10.7% | 28/25 |
| Tiled  | Jumps   | 863.2 | 364.8 |  57.7% | 919.1 | 408.1 |  55.6% | 31/31 |
| Linear | Advance | 247.0 | 207.2 |  16.1% | 320.5 | 254.9 |  20.5% | 31/29 |
| Linear | Sweep   | 247.7 | 216.8 |  12.5% | 318.6 | 258.3 |  18.9% | 30/29 |
| Linear | Reverse | 185.4 | 171.5 |   7.5% | 239.5 | 214.2 |  10.5% | 28/25 |
| Linear | Jumps   | 891.9 | 389.1 |  56.4% | 945.9 | 433.7 |  54.1% | 31/30 |
| GL     | Advance | 237.7 | 204.7 |  13.9% | 293.8 | 251.4 |  14.4% | 30/30 |
| GL     | Sweep   | 242.2 | 214.4 |  11.5% | 304.8 | 261.5 |  14.2% | 31/31 |
| GL     | Reverse | 183.0 | 172.1 |   6.0% | 229.1 | 216.2 |   5.6% | 24/25 |
| GL     | Jumps   | 759.2 | 506.4 |  33.3% | 831.1 | 558.8 |  32.8% | 31/31 |

### Cards vs `c4737219`

| Path   | Trace   | P50 B | P50 N |  Saved | P95 B | P95 N |  Saved |  Wins |
| ------ | ------- | ----: | ----: | -----: | ----: | ----: | -----: | ----: |
| Tiled  | Advance | 247.3 | 221.9 |  10.2% | 328.0 | 289.9 |  11.6% | 31/31 |
| Tiled  | Sweep   | 248.8 | 225.0 |   9.5% | 344.9 | 310.7 |   9.9% | 31/25 |
| Tiled  | Reverse | 210.7 | 181.7 |  13.8% | 248.3 | 223.4 |  10.0% | 31/31 |
| Tiled  | Jumps   | 474.4 | 375.4 |  20.9% | 523.7 | 429.6 |  18.0% | 31/31 |
| Linear | Advance | 261.4 | 235.4 |   9.9% | 341.9 | 303.7 |  11.2% | 31/30 |
| Linear | Sweep   | 268.1 | 240.4 |  10.3% | 361.0 | 324.5 |  10.1% | 31/28 |
| Linear | Reverse | 224.9 | 201.9 |  10.2% | 268.4 | 245.3 |   8.6% | 31/29 |
| Linear | Jumps   | 498.9 | 401.2 |  19.6% | 541.4 | 452.3 |  16.5% | 31/30 |
| GL     | Advance | 253.7 | 230.7 |   9.1% | 339.5 | 312.0 |   8.1% | 31/30 |
| GL     | Sweep   | 258.3 | 236.9 |   8.3% | 356.2 | 331.4 |   7.0% | 31/27 |
| GL     | Reverse | 219.7 | 199.3 |   9.3% | 262.0 | 243.9 |   6.9% | 30/28 |
| GL     | Jumps   | 450.2 | 367.4 |  18.4% | 498.7 | 422.5 |  15.3% | 31/31 |

## Controls and remaining costs

No intervals exceeded 1000/240 ms among the 95,232 measured events per
arm. Keep the four [interrupted attempts][busy] separate: one on linear
Cards and three on GL. One previous-arm event exceeded the deadline in
those attempts. Each of the four entire three-arm comparisons was repeated
because another Rust build was observed, regardless of which arm won.

The previous and new slices each had 70,856 hits across the reuse runs.
Peak snapshot reservation on renewal remained 1,835,008 B. Both arms had
one denied GL renewal in round six, on different documents. The previous
arm's ledger sweep took 747.7 µs at p95 versus 259.5 µs new. On Cards the
**new** arm hit the limit: 478.0 µs at p95 versus 364.5 µs previous. Include
both in the tables. These individual losses matter even when the medians
of the per-run tails improve. Keep retirement proof and the memory limits
when testing how to retain a still-useful anchor on denied renewal.

## What changed

[Port replay][port] still composites one proven band and paints exposed
edges directly. A partly exposed row still invokes its original drawing
program. On GPU the [glyph painter][painter] used to save, translate, draw
one mesh and restore for every nonempty glyph. Ganesh may combine draws
later, but the CPU has already paid for those calls.

The [new path][batch] packs a warm run of 2–64 bundled glyphs in order,
using the same tessellation. Keep the device clip. Only use opaque,
unfiltered solid SrcOver paint with translation alone. Combine the canvas
and glyph translations **before** adding a vertex to preserve rounding.
Skip geometry outside the rectangular bound of the clip plus a pixel.
Reset the canvas matrix only for this one device-space vertex draw and
restore it afterwards. No sorting, text remeasurement, bitmap glyphs or
coalescing across paint runs. No change to hit programs or output leases.

A missing outline, unsupported transform, synthetic style, custom font,
shader, nonfinite offset or excessive index/vertex count stays on the
original path. Decide on the entire run before drawing any prefix. Bound
both counts by 65,535, so rebased triangle indices still fit in `u16`.
The span list is stack bounded. A combined mesh is transient, not another
retained layer. The extra point and index arrays share the existing FIFO's
2 MiB outline payload allowance with the original SkVertices. This reduces
how much distinct geometry fits; it is not a bound on total driver memory.

This is a drawing optimization on the opt-in port path, **not an increase
in pixel reuse**. It applies to eligible glyph runs across the replay,
including content outside the port and direct misses. A zero-hit jump can
therefore improve. The unbatched drawing path remains the pixel oracle.
Do not credit future cache work for the same saving. Reprice the remaining
direct work before expanding automatic admission.

## Correctness

The [hardware test][hardware] uses distinct painters for direct and cached
frames, so one painter cannot prime the other's outline table. A separate
Vulkan reader acquires each actual DMA-BUF, including its synchronization,
and checks all RGBA bytes. Both GPUs passed linear GL, linear Vulkan and
native tiled Vulkan. The reference combined zero runs. Each candidate path
combined 12,092 runs in the Cards test and 12,841 in the ledger test,
including the edit and pressure controls. These are counts of draws
combining multiple glyphs, not cache hits or timing samples.

All 6,192 scroll comparisons, 12 pinned export rechecks after teardown
and 2,304 additional comparisons on the repeated [edit and pressure
sequences][pressure] matched. Unit tests cover the combined outline charge,
a missing final glyph, canvas restoration, opacity and scale fallback.
The hardware checks are separate from timing. They don't qualify other
hardware, transforms, glyph working sets or presentation paths.

Both GPUs also passed the linear and tiled Vulkan counter regressions and
EGL tiled import. Default Rust: 1,130 passed. Dual-API release: 1,181
passed. Clippy, single-API checks and formatting passed. Mix: 1,633/1,634;
the existing `diagnostics_test.exs:68` assertion does not accept the
ambiguous two-device error when no render node is specified.

## Measurement and reproduction

Use the [previous fixture hashes, hardware and output offers][gpu] and
[build procedure][setup]. Use the same [wheel harness][harness] for all
three release NIFs, compatible Elixir modules, identical flags and exactly
one modifier per device. The two references are the release builds used
in the [previous comparison][delta]. All arms use automatic replay, not an
uncached reference:

```text
c47372196bc791f2c1db79cf953bc21d1900bbfe  earlier, no residency controls
7349056465d8e6e939be6695391e34b9764b14fa  previous, residency controls
cbe484e6c4f88a135805e2e041a4c39537f2d234  new, controls plus glyph batches
```

Ryzen 9 7950X, Radeon RX 7900 XTX, renderD128. Use `+S 4:4`, CPU cores
4–7, `wayland-all,presentation-probes,bench-diagnostics`, release, locked.
Under the exclusive performance lock, start a fresh VM per arm with
`EMERGE_BENCH_PORT=1`. Leave the byte override and isolated jump mode
unset. For each of tiled Vulkan, linear Vulkan and linear GL, run ledger
then Cards in each round. Rotate the first arm in the order listed above,
keeping the other two in cyclic order. Discard round zero; measure 31
rounds. If a VM boundary shows a concurrent `rustc`, repeat the **whole**
three-arm round for that fixture, never an individual slow arm. This
sampling cannot rule out every source of interference.

Time 128 events per trace in a fresh 584×506 session, one input outstanding
and one PRIME credit. Advance moves 3 px each event; sweep travels 11 px
and reverses. Reverse alternates offsets 30/31; jumps alternate 615/15.
Time wheel dispatch through frame receipt, including selection, stores,
batch preparation, drawing and handoff. Exclude mount, descriptor checks,
release and teardown. GL can return a fence before completion. Vulkan
already waits. No monitor, scanout or consumer sampling latency is claimed.

[Raw samples][csv] are in ns. Counters include mount. `peak_bytes` is
single-image RGBA payload. `peak_charged` includes rounded reservations and
retiring snapshots. Blank fields mean the older build didn't report them.

[plan]: ../../retained-render-cache.md
[delta]: port-slice-delta.md
[pressure]: port-residency.md
[gpu]: port-gpu.md
[setup]: port-gpu.md#reproduction
[port]: ../../../native/emerge_skia/src/tree/paint/recording/local/port.rs
[painter]: ../../../native/emerge_skia/src/tree/paint/gpu.rs
[batch]: ../../../native/emerge_skia/src/tree/paint/gpu/batch.rs
[hardware]:
  ../../../native/emerge_skia/src/session/prime_output/scroll_test.rs
[harness]: ../../../bench/scroll_frames.exs
[csv]: port-glyph-batch.csv
[busy]: port-glyph-batch-busy.csv
