# Automatic overlap on PRIME and raster

[Cache plan][plan], source `c47372196bc791f2c1db79cf953bc21d1900bbfe`.
Opt-in experiment only. Does the [CPU result][cpu] carry over to GPU
geometry and a second document? Compare wheel input to actual frame receipt,
not warm drawing time. Keep output layout fixed within each pair.

## What changes on a GPU?

At the [existing window boundary][selector], use the same sealed row reach,
ordered contributing programs, opaque overwrite, rectangular clip and integer
vertical translation proof as on CPU. Keep the CPU price model fixed as an
experimental control. Its constants do **not** estimate GPU time. Only one
eligible window, at most 64 selected rows, one composite and one capture in
a changed frame. No visibility observer, forced layer, extra tree traversal
or destination scan for eligibility.

The [PRIME owner][owner] lends its drawing surface to replay. Capture a
**strict subset** after the content draw and before live chrome. Ganesh's
`SkSurface_Ganesh::onNewImageSnapshot` copies a subset to an independent
texture. An entire-surface snapshot could share the export: reject it, as
well as non-texture or wrong-size results. A failed capture leaves the
completed port on the target. On a hit, use nearest `Src` only for the
validated band, draw exposed edges with the original geometry painter and
renew from the completed result if the predicted savings pay for it.

Keep the texture on the producing context; drop it before the device. No
CPU readback, extra explicit flush, submit or wait in the timed path. The
linear Vulkan case captures from the private composition surface, not the
linear export. Preserve its final full-frame `Src` copy, tiled Vulkan's
direct rendering, GL's linear target and the existing lease and sync rules.

One cached 560×398 image accounts for 891,520 RGBA bytes, below the 2 MiB
payload ceiling. This **isn't a VRAM bound**. Dropping the previous image
before replacement doesn't retire queued GPU uses. Scratch, allocator
rounding, pending textures and device pressure still need separate budgets.

## Pixel checks

Use [Cards source view][cards] (195 paragraphs) and the [ledger][ledger]
(240 rows with distinct invoice labels, three text columns and alternating
solid backgrounds). Same 584×506 destination, 560×398 port and 80% tree
headroom. Full EMRG SHA-256, Cards then ledger:

```text
54560712bc2e54f7ed0ef6e14f415a912a4a7ba834aed862557e65cab1c0b507
a36cd8a9eeb3a69f244bc0d4806d1115f16e3644776f095af2829b239592bc1a
```

[Hardware test][hardware]: draw the same sealed sequence directly and with
selection. On a separate Vulkan device on the same GPU, acquire each actual
DMA-BUF with its sync file and exact modifier and compare every RGBA byte.
No readback on the producer. Keep a hit export pinned through the remaining
draws and recheck after producer teardown. Both GPUs passed all three paths
on both documents: **6,192 frame comparisons**, plus 12 pinned rechecks.
Raster also matched on all 1,032 delivered binary frames in separate VMs.
No readbacks or file comparisons in performance samples.

| Device                | Render node | Tiled AB24 modifier  |
| --------------------- | ----------- | -------------------- |
| Radeon RX 7900 XTX    | renderD128  | `0x0200000028a01f04` |
| Radeon Raphael        | renderD129  | `0x0200000000401b03` |

These are local qualifications, not portable offers. GL and linear Vulkan
use explicit modifier `0`. Only the discrete GPU was timed.

## Timing boundary

Ryzen 9 7950X, Linux, release `wayland-all,presentation-probes`. Direct uses
no diagnostic metadata; the automatic arm adds `bench-diagnostics` and
`EMERGE_BENCH_PORT=1`. Same source, Skia and Elixir modules. Fresh VM per
arm pinned to cores 4–7, `+S 4:4`, one renderer per trace, one outstanding
wheel input at (200,200), PRIME credit limit one, 100,000 FPS ceiling.
Discard one pair. Alternate order for 31 pairs, 128 changes per arm per
trace. Alternate documents inside each round. [Raw runs][samples] in ns.

[Live harness][harness]: time from `send_input` to receipt of the matching
frame, including routing, scheduling, selection, stores, compositing and
binary delivery or PRIME handoff. Exclude setup, mount, descriptor checks,
release and teardown. Release each lease before the next event. Vulkan
waits for completion; GL can send a fence earlier. This is neither consumer
sampling latency nor monitor presentation. Compare within rows only.

Reverse alternates offsets 30/31, advance moves 3 px each event, sweep
moves 11 px to 899 then back to 195, jumps alternate 615/15. Mount counts
as the first observation. For every backend the three reuse traces each
had 127 hits. Captures including renewals: Cards 1/7/22, ledger 1/10/33.
Disjoint jumps: 129 observations including mount and **no hits or stores**.

## Results

All 18 GPU reuse rows cleared 20% at **both** percentiles. On Cards the
median saving was 0.178–0.260 ms (41.5–54.9%) and p95 fell 32.3–51.1%.
On the ledger, median savings reached 0.702 ms (67.3–80.2% across paths)
and p95 fell 62.6–74.9%. Raster ledger also passed; raster Cards sweep
still fell just short at 19.9% p95. See the jump investigation below.

Times in µs, medians of the 31 run statistics. D = direct, A = automatic,
positive savings = less time. Wins are **two counts**, p50/p95, each out
of 31 matched pairs. Tiled and linear are Vulkan. GL is linear OpenGL.
Do not compare the two APIs as if fence handoff meant device completion.

One of 126,976 direct intervals exceeded 1000/240 ms (tiled ledger jump);
none of 126,976 automatic intervals did. No missed-deadline difference
was established on reuse traces. No concurrent rustc was observed at VM
boundaries. Each pair used the same modifier and device.

### Cards

| Path   | Trace   | p50 D | p50 A |  Saved |  p95 D | p95 A |  Saved | Wins  |
| ------ | ------- | ----: | ----: | -----: | -----: | ----: | -----: | ----- |
| GL     | Reverse | 435.7 | 219.6 |  49.6% |  481.3 | 258.1 |  46.4% | 31/31 |
| GL     | Advance | 429.8 | 251.6 |  41.5% |  510.5 | 345.5 |  32.3% | 31/31 |
| GL     | Sweep   | 459.4 | 257.8 |  43.9% |  530.3 | 358.7 |  32.4% | 31/31 |
| GL     | Jumps   | 447.0 | 447.8 |  −0.2% |  495.4 | 495.7 |  −0.1% | 17/16 |
| Tiled  | Reverse | 459.2 | 207.0 |  54.9% |  533.5 | 284.6 |  46.7% | 31/31 |
| Tiled  | Advance | 457.0 | 247.7 |  45.8% |  611.5 | 359.1 |  41.3% | 31/31 |
| Tiled  | Sweep   | 485.6 | 251.5 |  48.2% |  715.9 | 384.8 |  46.2% | 31/31 |
| Tiled  | Jumps   | 474.3 | 473.8 |   0.1% |  570.7 | 675.7 | −18.4% | 18/13 |
| Linear | Reverse | 487.6 | 227.4 |  53.4% |  586.8 | 286.7 |  51.1% | 31/30 |
| Linear | Advance | 482.5 | 265.2 |  45.0% |  574.3 | 352.1 |  38.7% | 31/31 |
| Linear | Sweep   | 510.7 | 272.1 |  46.7% |  594.1 | 375.0 |  36.9% | 31/31 |
| Linear | Jumps   | 503.5 | 501.1 |   0.5% |  571.0 | 578.7 |  −1.3% | 18/15 |
| Raster | Reverse | 512.4 | 384.7 |  24.9% |  613.0 | 474.1 |  22.7% | 31/28 |
| Raster | Advance | 530.7 | 408.3 |  23.1% |  628.9 | 501.9 |  20.2% | 31/31 |
| Raster | Sweep   | 562.4 | 418.5 |  25.6% |  657.6 | 526.7 |  19.9% | 31/31 |
| Raster | Jumps   | 519.8 | 545.7 |  −5.0% |  622.5 | 640.3 |  −2.8% | 10/15 |

### Ledger

| Path   | Trace   | p50 D | p50 A |  Saved |  p95 D | p95 A |  Saved | Wins  |
| ------ | ------- | ----: | ----: | -----: | -----: | ----: | -----: | ----- |
| GL     | Reverse | 746.7 | 183.7 |  75.4% |  817.5 | 231.8 |  71.6% | 31/31 |
| GL     | Advance | 739.2 | 237.1 |  67.9% |  802.3 | 291.9 |  63.6% | 31/31 |
| GL     | Sweep   | 746.9 | 244.2 |  67.3% |  818.6 | 306.0 |  62.6% | 31/31 |
| GL     | Jumps   | 769.2 | 765.2 |   0.5% |  837.2 | 828.3 |   1.1% | 17/21 |
| Tiled  | Reverse | 868.2 | 172.3 |  80.2% |  995.3 | 250.3 |  74.9% | 31/31 |
| Tiled  | Advance | 840.3 | 234.4 |  72.1% |  971.7 | 334.4 |  65.6% | 31/31 |
| Tiled  | Sweep   | 867.6 | 234.3 |  73.0% | 1011.1 | 362.6 |  64.1% | 31/31 |
| Tiled  | Jumps   | 855.2 | 845.8 |   1.1% |  952.0 | 957.0 |  −0.5% | 23/17 |
| Linear | Reverse | 889.2 | 187.0 |  79.0% |  970.1 | 248.9 |  74.3% | 31/31 |
| Linear | Advance | 872.0 | 250.1 |  71.3% |  968.2 | 330.8 |  65.8% | 31/31 |
| Linear | Sweep   | 897.6 | 253.5 |  71.8% | 1007.7 | 330.3 |  67.2% | 31/31 |
| Linear | Jumps   | 887.2 | 884.7 |   0.3% |  973.1 | 967.7 |   0.6% | 16/14 |
| Raster | Reverse | 514.2 | 293.2 |  43.0% |  587.3 | 365.8 |  37.7% | 31/31 |
| Raster | Advance | 524.5 | 326.5 |  37.8% |  583.9 | 394.6 |  32.4% | 31/31 |
| Raster | Sweep   | 525.2 | 331.8 |  36.8% |  596.6 | 405.3 |  32.1% | 31/31 |
| Raster | Jumps   | 515.5 | 514.0 |   0.3% |  585.7 | 588.4 |  −0.5% | 13/17 |

## Investigate the jump tail

Tiled Cards jump p95 regressed **18.4%** (571 → 676 µs), despite zero
stores or hits and a flat p50. The median of the *paired* percentage changes
was a much smaller 2.1% regression. Both arms had a wide range of tails:
12 direct runs and 17 automatic runs exceeded 650 µs at p95. That crossed
the middle of the 31-run distribution. Keep the original result, not just
the more favourable statistic.

[Controls][controls] use the same NIFs. Harness `1c98c689` adds an isolated
jump trace. First repeat the original four traces for Cards alone on tiled
Vulkan, 31 alternating pairs. Then set `SCROLL_JUMPS=1` for 512 events in a
fresh session with no earlier trace. Rotate three arms for 31 rounds after
one discarded round: direct, automatic, and the same diagnostic build with
`EMERGE_BENCH_PORT` unset. Repeat this isolation on raster because its Cards
jump median was also close to the 5% threshold (4.98%). The CSV includes
the four component blocks of 128; don't count those events twice.

| Jump control       | Reference   | p50 R | p50 A | p95 R | p95 A | Saved p95 |
| ------------------ | ----------- | ----: | ----: | ----: | ----: | --------: |
| Tiled repeat       | Direct      | 471.5 | 473.5 | 535.3 | 559.1 |     −4.4% |
| Tiled isolated     | Direct      | 473.9 | 475.3 | 539.0 | 574.4 |     −6.6% |
| Tiled isolated     | Diagnostics | 475.7 | 475.3 | 610.7 | 574.4 |      5.9% |
| Raster isolated    | Direct      | 542.1 | 554.5 | 637.2 | 641.2 |     −0.6% |
| Raster isolated    | Diagnostics | 552.7 | 554.5 | 640.9 | 641.2 |     −0.1% |

The repeat had one late automatic jump and none direct. No isolated late
frames. With 512 isolated tiled events, automatic beat direct on p95 in
14/31 rounds and diagnostic direct in 20/31. Its mean was 1.1% slower than
direct and 0.3% faster than diagnostic direct. The selection step alone
isn't enough to explain the observed regression. These runs don't isolate
publication metadata, code generation, scheduling or GPU clocks. The tiled
jump tail remains **unresolved**, not a demonstrated selector win.

## Decision

Keep GPU caching disabled by default. Two documents now show substantial
savings on the measured GPU, but neither a fixed CPU admission estimate
nor a single image cap qualifies GPU residency. Next isolate selection
from publication overhead, cover changed content, other sampling phases
and context replacement, and measure GPU pressure and in-flight storage.
Do not extend this result to full-screen snapshots, nested windows, live
video, general subtrees, Wayland scanout or DRM presentation.

## Reproduction

Use the [Cards instructions][cards] or generate the ledger. Point `EBIN`
at the matching compiled `emerge/ebin`, with dependencies on the code path.
Build the NIF twice under the shared lock, release and locked, with
`wayland-all,presentation-probes` for direct, adding `bench-diagnostics`
for automatic. Keep separate matching app directories. Run `cargo test`
with `--no-run` and the latter features to obtain `$BIN`.

```bash
lock=scripts/performance-lock.sh
export LEDGER_WIRE="$PWD/ledger.emrg"
"$lock" shared elixir -pa "$EBIN" bench/scroll_ledger.exs
export CARDS_WIRE="$LEDGER_WIRE" PORT_ID=1  # Cards: use its upload and 17
export EMERGE_DRM_TEST_RENDER_NODE=/dev/dri/renderD128
"$lock" exclusive "$BIN" --ignored --nocapture --test-threads=1 \
  prime_port_after_handoff
```

The hardware test needs a tiled Vulkan producer and a Vulkan importer on
the selected device. A dual-API build also exercises GL. Do not set
`EMERGE_BENCH_VERIFY`: use the external reader rather than altering the
producer's submission sequence. See [CPU byte checks][cpu] for raster.

```bash
export ERL_FLAGS='+S 4:4'
export API=vulkan PRIME_MODIFIER=0
unset EMERGE_BENCH_PORT PORT_REFERENCE
"$lock" exclusive taskset -c 4-7 elixir -pa "$DIRECT_EBIN" \
  bench/scroll_frames.exs
EMERGE_BENCH_PORT=1 "$lock" exclusive taskset -c 4-7 \
  elixir -pa "$AUTO_EBIN" bench/scroll_frames.exs
```

For tiled Vulkan offer only the qualified hex modifier without `0x`. Use
`API=opengl` with `PRIME_MODIFIER=0` or `API=raster` for the other arms.
Check the selected API, descriptor and stream modifiers, and shutdown
counters. Repeat in alternating order. Do not time a byte-check run.

[plan]: ../../retained-render-cache.md
[cpu]: automatic-port.md
[cards]: visible-scroll.md#reproduction
[ledger]: ../../../bench/scroll_ledger.exs
[harness]: ../../../bench/scroll_frames.exs
[owner]: ../../../native/emerge_skia/src/session/prime_output/mod.rs
[selector]: ../../../native/emerge_skia/src/tree/paint/recording/local/port.rs
[hardware]:
  ../../../native/emerge_skia/src/session/prime_output/scroll_test.rs
[samples]: port-gpu.csv
[controls]: port-gpu-controls.csv
