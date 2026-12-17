# Automatic flat subtree on PRIME

**Keep `2a5b226e` behind diagnostics.** A stable decorated panel beside
a changing counter now beats the actual fallback in `ff07ab40`, not a
forced or unoptimized comparison. In [31 paired rounds][main] and an
[independent repeat][repeat], every counter pair improved both median
and p95 delivery on all three layouts: **186/186 joint wins**. Same
result for release intervals. No claim for short bursts, nested recording
calls, alpha animation or monitor presentation.

## Delivered time

Patch through frame receipt, µs. B = `ff07ab40`, N = `2a5b226e`.
Tile and Lin are Vulkan; GL is OpenGL. Each row won 31/31 at both
percentiles. Includes the store and first composite, with no warmup.

| Series | API  | P50 B  | P50 N |  Saved | P95 B  | P95 N |  Saved |
| ------ | ---- | -----: | ----: | -----: | -----: | ----: | -----: |
| Main   | GL   | 1039.3 | 184.3 |  82.3% | 1093.3 | 219.7 |  79.9% |
| Main   | Tile | 1029.3 | 190.2 |  81.5% | 1079.8 | 229.8 |  78.7% |
| Main   | Lin  | 1072.9 | 222.3 |  79.3% | 1121.7 | 269.1 |  76.0% |
| Repeat | GL   | 1040.2 | 187.0 |  82.0% | 1098.4 | 223.3 |  79.7% |
| Repeat | Tile | 1035.5 | 191.6 |  81.5% | 1086.9 | 232.8 |  78.6% |
| Repeat | Lin  | 1070.8 | 222.8 |  79.2% | 1123.5 | 272.0 |  75.8% |

Absolute savings in µs. Draw is the median session average native draw,
not a sum of overlapping CPU and GPU intervals.

| Series | API  |    P50 |    P95 | Cycle 50 | Cycle 95 | Draw B | Draw N |
| ------ | ---- | -----: | -----: | -------: | -------: | -----: | -----: |
| Main   | GL   |  855.0 |  873.6 |    855.1 |    873.1 |  965.7 |  138.9 |
| Main   | Tile |  839.1 |  850.0 |    839.1 |    850.3 |  958.2 |  141.7 |
| Main   | Lin  |  850.6 |  852.6 |    850.8 |    852.6 |  999.1 |  166.2 |
| Repeat | GL   |  853.2 |  875.1 |    853.1 |    874.9 |  966.3 |  139.9 |
| Repeat | Tile |  843.9 |  854.1 |    843.7 |    854.3 |  964.7 |  140.9 |
| Repeat | Lin  |  848.0 |  851.5 |    848.2 |    851.6 |  999.6 |  165.7 |

### Capture is expensive

The **first** changed frame lost every pair. Median first and second
changes in µs; last column counts pairs where N took less total time
for those two frames together, of 31. This is not a two-frame trace:
the session continued for another 126 changes.

| Series | API  | First B | First N | Second B | Second N | Wins |
| ------ | ---- | ------: | ------: | -------: | -------: | ---: |
| Main   | GL   |  1271.5 |  2382.2 |   1098.3 |    252.5 |    4 |
| Main   | Tile |  1204.4 |  1388.9 |   1070.0 |    802.5 |   25 |
| Main   | Lin  |  1261.7 |  1441.7 |   1116.7 |    300.6 |   31 |
| Repeat | GL   |  1255.2 |  2374.5 |   1085.8 |    253.4 |    2 |
| Repeat | Tile |  1207.3 |  1397.1 |   1078.3 |    778.4 |   29 |
| Repeat | Lin  |  1257.5 |  1450.4 |   1117.5 |    299.7 |   29 |

The first GL capture costs an extra 1.11–1.12 ms (87–89%). It uses a
new renderable private surface and a draw from the texture-backed target.
Tiled Vulkan has a relatively costly first composite. The timing doesn't
isolate allocation, copy, first use or driver work. Do not extrapolate
the steady savings to a panel that changes after one hit. Compare strict
GL subset snapshots against private storage and price first use before
broadening admission. Over all 128 changes, median session mean on GL
fell 1046.8 → 209.6 µs, then 1048.8 → 207.9 µs.

## Controls and residency

The 24-row counter fixture skips 72 flat commands and 1,647 glyph IDs
per hit. Each new counter session saw 129 candidates including mount,
one store, 127 hits and 130,186,176 reused pixels. Payload and reported
texture size 4,100,352 B (1124×912), peak charge 4,128,768 B. Per series:
93 stores, 11,811 hits, 12,107,314,368 reused pixels. No failed transfers,
denials, pressure trims or early output preparations. Credits do not
measure driver memory. No previous session captured a panel.

Nested label, fade, translation, always-changing panel and rectangle
controls had **zero** stores and hits. No regression over 5% in delivered
median or p95. Largest losses: tiled rectangle median 0.9 µs (0.6%) in
main and linear rectangle p95 0.4 µs (0.2%) on repeat. A zero-hit gain
is not snapshot reuse. Across both series and all six traces, 142,848
changes per arm, no failed VMs. One late receipt and release interval
on previous GL fade, main round 16; none new. Other jobs delayed starts
but no pair had observed interference after a VM.

[main]: panel-main.csv
[repeat]: panel-repeat.csv

## What can be skipped

`2a5b226e` adds one automatic flat subtree to `bench-diagnostics` PRIME
replay. It needs no ordinal, widget name, public option, EMRG change or
assertion from the caller about disjoint pixels. This is not arbitrary
nested selection. Existing scroll recordings still use the port path.
CPU, Wayland and DRM have no new substitution. Off by default.

During ordinary packing, mark the start of each eligible direct child
of a stationary, unrounded, ungrouped root. Close at the original stack
depth, after ordered descendants and group folding. Keep at most one
candidate: most glyphs, at least 256, at most 256 body commands and 64
prefix commands. No second tree, forced redraw or per-element map.

The sealed key includes a non-recycling workspace generation, root and
child keys with attachment generations, the composed **drawing** revision,
projection edge epoch, scale, command interval, glyph count and device
bounds. Ordinary composition already propagates resolved own changes and
ordered child revisions. Unlike the forced experiment, no previous
command bank, material list or glyph array comparison is needed. A hit
change does not bake input into pixels. Replay uses no writer state.

On a new version check the bounded range for solid glyphs, fills and
stationary boxes without outer shadows. Ordinary internal rounded masks
can reduce coverage. Reject planes, guards, group commands, external
calls, synthetic glyphs, images and streamed fields. Bound bundled glyph
runs to 256 IDs and 128 px, use recorded ink or the hard owner clip and
add two guard pixels to the union. Check the changing prefix separately
**on every new pack**. Its guarded ink must miss the entire panel. No
scanning target pixels. A painted root behind the panel usually fails.

Only on the same PRIME owner/context, full rectangular clip, identity
matrix, matching viewport, image info and surface properties. Require
all ink inside the viewport; only guard pixels may run off its edge.
A strict subset avoids aliasing the export. Never reuse a full target.
Video, custom fonts, streamed values and unsupported scenes remain direct.

The first matching draw nominates. The second draws through the panel
on the real transparent target, captures before the suffix and continues.
Later matches replay the current prefix, substitute once with `Src` at
the original integral device position and replay the suffix. This avoids
both transparent text isolation over other ink and rerasterization at a
new phase. Duplicate turns cannot warm a candidate. The owner retains
neither a scene nor a lease. Existing whole-target skips stay ahead of it.

Trial admission compares three uses at 125 ns/glyph against three
composites at 4 µs each and four transfers at 0.14 ns/pixel. This is a
filter, not measured GPU execution. Charge storage through the same
[residency account][credit] as scroll reuse. No coexistence with a scroll
snapshot, new quota, early export for panel hits or change to completion,
pressure and retirement rules. GL uses a private texture at this size;
Vulkan uses a strict subset. A refusal leaves the drawn result intact.

## Measurement boundary

Use the [renderer harness][bench] from `2a5b226e` with both release
builds, `wayland-all,presentation-probes,bench-diagnostics`, the same
bounded input and lease relay, and `EMERGE_BENCH_PORT=1` in both arms.
Unset forced layer, visibility and verification flags and byte overrides.
`ff07ab40` falls back to ordinary geometry replay for this flat scene;
no recording tables means no scroll batching. The candidate doesn't
introduce glyph batching here either.

RX 7900 XTX, `/dev/dri/renderD128`, CPUs 4–7, `ERL_FLAGS='+S 4:4'`.
Same API and explicit modifier within a pair: GL linear, tiled Vulkan
`0200000028a01f04` or verified linear Vulkan. One credit, 100,000 FPS
ceiling. Fresh VM per arm, new session per trace, 1200×960. Alternate
order for 31 rounds per layout after dropping round zero. Reverse the
starting order and layout order for an independent series. Exclusive
performance lock; check for Cargo, rustc, native tests and Mix builds
or tests before pairs and after every VM. Preserve and retry entire
interrupted pairs. Boundary checks cannot prove the host was idle.

`PAIRS=64 WARM_PAIRS=0`: 128 changes per session, including capture and
first reuse. Mount is outside timing. Pre-encoded patch to actual frame
receipt, one outstanding change. Cycle intervals include lease release
calls, not asynchronous retirement or physical presentation. First cycle
starts just before the first patch. Native draw averages come from the
session statistics, not subtraction from BEAM times. CSV timing fields
are milliseconds, storage in bytes, counts include mount, late means
over 1/240 s. Compare medians of session percentiles; wins count strict
paired reductions. Savings are differences between summaries in µs and
percent of the reference. Negative means slower.

[credit]: port-residency.md
[bench]: ../../../bench/renderer_frames.exs

## Correctness

`prime_panel_after_handoff` on the RX 7900 XTX and Raphael imported the
actual exports on a separate Vulkan consumer using the advertised sync
and layout. Per GPU and layout: 65 counter frames including 63 hits,
nine with a one-byte-short ceiling, and nine per negative control.
**714/714** byte comparisons with independent direct replay matched.
Six exports from hits were also pinned through producer teardown and
rechecked. No forced layer, prefix override or producer readback.

The driver-free tests exercise the real geometry dispatcher on a raster
target, including partial clip, duplicate and pinned draws, a hit-only
patch, nested edit, replacement workspace, live suffix, overlapping root
background and inherited size. A fresh capture must wait for repeated
matching draws. Unsupported content stays direct.

Rechecked both Cards and ledger on both GPUs: 20,880 exported frames and
16 pinned rechecks matched. Both devices passed the tiled EGL import,
tiled and linear Vulkan counter regressions and two-credit negotiation.
Default Rust 1,130 passed, dual-API diagnostic release 1,189 passed;
strict Clippy, formatting and individual API checks passed. Raster-only
diagnostics retain the unused `LayerCache::visible` warning. Mix seed
675716: 1,635/1,636, only the existing ambiguous two-GPU selection at
`test/emerge_skia/diagnostics_test.exs:68`. The subsequent changes only
gated diagnostic nomination and publication. All 25 focused benchmark
script and PRIME/video session tests passed on the final revision.
