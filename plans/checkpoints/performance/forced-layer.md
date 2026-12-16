# How much changed-frame time can one retained layer save?

**Benchmark only.** Against optimized direct replay, forcing one stable panel
saved 0.88 ms per counter edit on OpenGL. Replaying a moving marker over a
stable 4K Interaction page saved 2.24 ms on GL and 2.68 ms on Vulkan. These
are median paired differences in warm mean delivery time, not projections
from hit counts. Every one of the 31 pairs improved in each case.

Do **not** enable this as a policy. A cheap rectangle lost, GL had more late
4K intervals, and Vulkan failed a separate pixel test. The [Vulkan fix][vk]
postdates these timings. The next comparison must include selection and
invalidation on mixed edits, not just ideal hits.
See the [plan][plan] and [per-run samples][samples].

## Live delivery

Milliseconds, direct → forced. Each cell is a median of 31 run statistics,
not a pooled percentile. Savings compare the two columns of run means.

| Workload         | Mean          | p50           | p95           | Saved |
| ---------------- | ------------- | ------------- | ------------- | ----- |
| 4K GL marker     | 2.498 → 0.246 | 2.484 → 0.230 | 2.640 → 0.275 |   90% |
| 4K Vulkan marker | 3.086 → 0.399 | 3.070 → 0.389 | 3.237 → 0.461 |   87% |
| GL counter       | 1.072 → 0.186 | 1.056 → 0.178 | 1.138 → 0.211 |   83% |
| GL nested label  | 1.030 → 1.024 | 1.017 → 1.015 | 1.085 → 1.092 |    1% |
| GL fade          | 0.994 → 0.988 | 0.986 → 0.980 | 1.055 → 1.053 |    1% |
| GL translation   | 1.028 → 1.035 | 1.021 → 1.023 | 1.078 → 1.090 |   −1% |
| GL all labels    | 1.175 → 1.187 | 1.166 → 1.178 | 1.226 → 1.248 |   −1% |
| GL rectangle     | 0.157 → 0.164 | 0.152 → 0.159 | 0.181 → 0.191 |   −5% |

- **4K:** [Showcase Interaction][showcase], 80% tree headroom, one PRIME
  credit, 48 warmup frames and 128 measured delivery intervals. A moving
  16×8 sibling changes output. `CAP=5000` avoids the old 1 ms pacing floor.
  The mean is 1000 divided by reported FPS. This is not typing, scrolling,
  live video, Wayland scanout or latency from an input event.
- **Edits:** [the Criterion scenes][fixtures], 1200×960. Measure just before
  submitting a pre-encoded native patch through receipt of its PRIME frame.
  Release it before submitting the inverse. No BEAM diff, queue of future
  edits or whole-frame skips. Warm up 12 pairs, time 32 more. The first
  and second edit are reported separately from the warm distribution.
- **Build:** GL counter first edit 1.401 → 2.094 ms; next 1.133 → 0.256 ms.
  The first hit repaid the observed extra cost. This includes cold driver
  work, not an isolated store timer. Rectangle first edit 0.283 → 1.065 ms;
  even warm p95 regressed 5.8%. Don't allocate a full target for cheap ink.
- **No reuse:** label, fade, translation and all-label changes produced 89
  direct draws and no stores per run. Alpha and position are still baked.
  Both counter and rectangle produced one direct, one store and 87 hits.
  These controls test invalidation, not optimized alpha or motion.
- **Tail risk:** over 4.167 ms, GL 1 → 9 and Vulkan 3 → 0 of 3,968 intervals
  each. All nine GL misses occurred in runs 2–11 with pending GPU queries.
  The cause remains open. Faster p95 is not a guarantee of smoother pacing.

### Draw and GPU time

Median of run averages in ms. Draw includes target setup, recording, flush
and export. Device samples overlap host work; do not add these columns.

| Workload         | Draw          | GPU elapsed   | GPU samples   |
| ---------------- | ------------- | ------------- | ------------- |
| 4K GL marker     | 2.386 → 0.153 | 0.270 → 0.141 | 3,968 → 3,109 |
| 4K Vulkan marker | 2.974 → 0.312 | 1.020 → 0.218 | 3,998 → 3,999 |
| GL counter       | 0.989 → 0.119 | 0.086 → 0.036 | 1,953 → 1,297 |
| GL rectangle     | 0.110 → 0.116 | 0.012 → 0.027 | 1,640 → 1,674 |

Vulkan waits for device completion. GL can export a fence; the consumer
releases without waiting. GPU queries can lag, miss samples or include the
starting frame. The GL hit samples in particular are incomplete.

### Sealed raster control

Criterion point estimates at `b545632d`, ms per **two** fresh targets. The
counter changed 95 pixels; 1.639 → 1.541 ms, only 6% faster. Changing all
labels changed 141,217 pixels; 1.614 → 1.656 ms. The rectangle control
changed 95 pixels outside the rectangle; 0.074 → 1.490 ms, about 20× worse.
This forced full-viewport composite is not a general raster win. The live
GPU result cannot be extrapolated to CPU surfaces.

## What was substituted and checked

[The probe][probe] marks one ordinary root child during existing packing.
It compares flat command and data ranges against the previous generation
and checks the binding picture and destination. This is a conservative
experiment, **not** incremental production invalidation. It never uses the
[Compose counts][trace] to prove validity. One repeated visible version can
build one same-context image. The payload is 33,177,600 bytes at 4K or
4,608,000 at 1200×960, capped at 32 MiB. This is not measured VRAM or a cap
on pending work, driver allocations or transient surfaces.

The original verification runs read the actual export target, clear it, replay
the entire direct drawing on that target and compare every RGBA byte. No
readback is enabled while timing. At `5c81d671`:

- GL and Vulkan each matched 304 substituted 4K Interaction frames, including
  the build. Here the cached range starts at command zero and replaces the
  clear with a source copy, then the live marker is drawn.
- GL matched 280 substitutions each for counter and rectangle. The panel
  follows a disjoint clock, so this path draws over existing ink.
- **Rejected:** on Vulkan the counter differed at two pixels on substitution
  40. At (62, 495) transparent replaced `[241, 245, 249, 255]`. Direct replay
  repeated identically. The failure was intermittent. No Vulkan timings for
  this path are accepted here. `585b951b` temporarily restricted this case
  to OpenGL. [The fix and post-handoff regression test][vk] supersede that
  restriction and the original Vulkan verification procedure.
- Criterion checks changed pixels, inverse patch pixels, actual hits and
  equality with direct raster through six alternating replays. Unchanged
  and callback-only frames still use the skip predicate, not a layer hit.

## Reproduction

Ryzen 9 7950X, Navi 31 `/dev/dri/renderD128`, Linux, Skia 0.157.0. The
4K source matches `93e8432e` (built immediately before commit), same demo
checkout as the [4K checkpoint][showcase]. Live edits used `5c81d671`;
fixture directory Git tree `cc13cb358015e98e81d00faed084d618e6e127df`.
Compare modes in fresh VMs, off first in odd pairs, layer first in even
pairs. Use the same binary for both modes and the [benchmark lock][bench].

Build a matching dual-API Elixir application and release NIF with Cargo
features `wayland-all,presentation-probes,bench-diagnostics`. Set `EBIN` to
that application's `emerge/ebin` directory with the matching NIF under
`emerge/priv/native`. Use the compiled sibling only for dependencies.

```sh
export ERL_LIBS="$PWD/../emerge_demo/_build/dev/lib" ERL_FLAGS='+S 4:4'
export EMERGE_DRM_TEST_RENDER_NODE=/dev/dri/renderD128 API=opengl
scripts/performance-lock.sh exclusive env PAIRS=32 \
  EMERGE_BENCH_LAYER=1 EMERGE_BENCH_DISJOINT_PREFIX=1 \
  elixir -pa "$EBIN" bench/renderer_frames.exs
scripts/performance-lock.sh exclusive env CAP=5000 FRAMES=128 \
  SHOWCASE_PAGE=interaction EMERGE_BENCH_LAYER=0 \
  elixir -pa "$EBIN" bench/showcase_frames.exs
```

Unset **both** `EMERGE_BENCH_*` variables for direct replay. `0` is a child
ordinal, not off. Repeat the marker with `API=vulkan`. For validation only,
add `EMERGE_BENCH_VERIFY=1` with `PAIRS=128` or `FRAMES=256`. To count
opportunities without storing, use `EMERGE_BENCH_TRACE_ONLY=1` instead.
The CSV contains one row per run and case; blank fields were not collected.

[plan]: ../../retained-render-cache.md
[vk]: vulkan-prime-composition.md
[samples]: forced-layer.csv
[showcase]: showcase-4k.md
[fixtures]: ../../../bench/renderer.exs
[probe]: ../../../native/emerge_skia/src/tree/paint/layer_probe.rs
[trace]: ../../../native/emerge_skia/src/tree/tests/layer_probe.rs
[bench]: ../../../bench/README.md#performance-isolation
