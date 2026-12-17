# Benchmarks

Benchmarks are intentionally separate from `mix test` and `cargo test`.

For the retained renderer, see the [first shared-surface comparison against `main`](../plans/checkpoints/performance/shared-surface-baseline.md): native refresh, BEAM diff/encode and time to a delivered raster frame for the same 500-row list and 100-card grid. The [one-label follow-up](../plans/checkpoints/performance/list-label-delivery.md) separates producer allocation and GC from native frame delivery. The [snapshot-diff comparison](../plans/checkpoints/performance/snapshot-diff.md) measures the Elixir reconciliation changes against that retained baseline, not against `main`.

The [clickable-row RAM baseline](../plans/checkpoints/performance/clickable-rows-memory.md) records the current 20,000-row upload and the 256-row control. Run [`clickable_rows_memory.exs`](clickable_rows_memory.exs) in a fresh VM per sample; it is not part of `mix bench`. `ROWS_PROFILE=attributes` counts distinct authored maps, native blocks, subtree labels and styles without text content, without starting a renderer; use `ROWS_PROFILE=attribute_patches` for sparse, repeated and all-unique production wire controls. See the [attribute storage checkpoint](../plans/shared-element-attributes.md#implemented-table-first-declarations).

## 4K Showcase frame throughput (Linux)

Use a compiled sibling `../emerge_demo` with matching APIs. Load this tree's
compiled Emerge first; do not rebuild or change the demo's path dependency.
Select the actual render node, not just the first card. For example:

```sh
scripts/performance-lock.sh shared env MIX_ENV=test mix compile
scripts/performance-lock.sh exclusive env MIX_ENV=test \
  ERL_LIBS="$PWD/../emerge_demo/_build/dev/lib" \
  EMERGE_DRM_TEST_RENDER_NODE=/dev/dri/renderD128 FRAMES=960 \
  elixir -pa _build/test/lib/emerge/ebin bench/showcase_frames.exs
```

Both `showcase_frames.exs` and `renderer_frames.exs` default to explicit
linear output. To require a particular qualified single-plane ABGR8888
modifier, set `PRIME_MODIFIER` to its hexadecimal digits without `0x`.
The benchmark offers only that modifier, so it cannot time a silent fallback.

Each tab gets a fresh headless PRIME session with one frame credit. The
moving marker forces changed output without re-rendering the UI on the BEAM.
After 48 warmup frames, measure `FRAMES` delivery intervals (default 240).
`CAP=1000` leaves room to measure throughput above the 240 FPS goal; use
`CAP=240` for pacing. Over-budget counts use 1000/240 ms, not the cap.
`API=opengl` or `API=vulkan` must be available in the build. `HEADROOM`
overrides the demo's spare tree percentage, not its workspace byte limit.
Omit `HEADROOM` for the default 80%. Use `HEADROOM=0` to reproduce the
[earlier comparison](../plans/checkpoints/performance/showcase-4k.md).
Set `SHOWCASE_MODE=mount` to check unmodified uploads and first frames.
Set `SHOWCASE_PAGE=interaction` to run only that page.
A failed tab fails the run after reporting the other tabs.

This measures delivery of exported frames, **not** Wayland presentation.
The consumer does not wait on fences. Vulkan PRIME waits for GPU completion
before export returns; OpenGL can pass a fence instead. PRIME draw time
includes target setup, recording, flush and export. GPU query samples are
separate and may lag delivery.
The Video Interop page shows its startup state, not live streams. This is
not a test of input, scrolling or tab-switch latency.

## Elixir / BEAM

Run all Elixir benchmarks:

```bash
mix bench
```

Run focused suites:

```bash
mix bench.engine.diff
mix bench.engine.update_breakdown
mix bench.engine.update_compare
mix bench.engine.serialization
mix bench.native.layout
mix bench.native.patch
```

Regenerate cross-language fixture binaries:

```bash
mix bench.fixtures
```

## Fixture Policy

`bench/fixtures/` is intentionally checked in. The binary fixtures make the
Rust Criterion benchmarks reproducible without booting the BEAM fixture
generator first, and they keep Elixir/Rust benchmark inputs aligned.

Regenerate fixtures with:

```bash
mix bench.fixtures
```

Update the tracked fixtures when scenario generation, serialization, patch
encoding, mutation coverage, or fixture metadata changes. Empty patch binaries
are valid fixtures for no-op mutations and should stay tracked when generated.

Fixtures use EMRG v11: a full mount is a fully explicit `patch(0, subtree)`;
nonempty updates are one sparse replacement. External snapshots retain their
numeric IDs and decoded values; both text-echo directions use the same patch
format. Elixir and the NIF must match. The earlier workload
measurements below concern their pinned producers and original fixtures, not
the current wire or the retained binary headless renderer. Old Criterion targets
are not active targets in this slice.

After regenerating fixtures, check manifest sizes, run a retained layout smoke,
and verify full mounts and patches with the matching native reader. Run a
fixture-reading Criterion target too when available.

Useful environment overrides:

```bash
EMERGE_BENCH_SIZES=100,500 EMERGE_BENCH_TIME=5 mix bench.engine.diff
EMERGE_BENCH_SCENARIOS=list_text,paint_rich mix bench.engine.serialization
EMERGE_BENCH_SCENARIOS=list_text,scroll_rich EMERGE_BENCH_SIZES=500 mix bench.engine.update_breakdown
EMERGE_BENCH_SCENARIOS=list_text,scroll_rich EMERGE_BENCH_SIZES=500 BENCH_LABEL=current REPS=300 WARMUP=30 mix bench.engine.update_compare
EMERGE_BENCH_WARMUP=2 EMERGE_BENCH_MEMORY_TIME=1 mix bench.native.patch
```

## Performance isolation

Parallel worktrees share the host toolchain and GPU. Run compilation and tests under a
shared lock and every Criterion/GPU measurement under the same exclusive lock:

```bash
scripts/performance-lock.sh shared cargo test --manifest-path native/emerge_skia/Cargo.toml
scripts/performance-lock.sh exclusive cargo bench --manifest-path native/emerge_skia/Cargo.toml --bench renderer --features bench-diagnostics
```

`EMERGE_PERFORMANCE_LOCK` overrides the default
`/tmp/emerge-performance.lock`. Hold the exclusive coordinator lock for the complete
remote deploy/measurement window as well; never overlap a benchmark with another build,
test, or GPU probe. Pass `--source-revision <immutable-id>` before the lock mode (or set
`EMERGE_SOURCE_REVISION`) while building uncommitted firmware so DRM startup diagnostics
identify the exact content snapshot. Clean worktrees default to their committed SHA; dirty
worktrees emit an identity warning until an explicit immutable ID is supplied.

## Rust / Criterion

The retained `renderer` target uses the small checked-in `bench/renderer/`
sequences. Regenerate with `mix run bench/renderer.exs`. Each pair pins the
initial 1200×960 scene and one edit. Setup checks actual changed pixels and
whole-drawing equality. `raster_pair` times **two** direct replays on fresh
RGBA storage, including allocation. On Linux GPU builds, `geometry_pair`
times the normal geometry painter on a null canvas, isolating CPU dispatch
and outline building, not GPU rendering. `same_drawing` times only the skip
predicate for unchanged and hit-only edits. `layer_pair` forces a single
panel snapshot. Setup checks hit counts, inverse patches and pixel equality
before timing. Use the exclusive lock above.

`bench/renderer_frames.exs` submits the same six changed pairs to live
PRIME sessions, using the checked-in `.undo` patches for the return trip.
See the [forced layer checkpoint][forced] for the benchmark-only build,
verification flags, direct controls and timing boundaries. For the
[automatic flat panel comparison][flat], set `EMERGE_BENCH_PORT=1` on
both releases with `WARM_PAIRS=0 PAIRS=64`. Unset all forced probe flags.
This includes the first store and first composite in measured changes.
The default still warms 12 pairs. `cycle_*` includes release calls;
`late` and `cycle_late` count intervals over 1/240 s.

Set `EMERGE_BENCH_VISIBLE=1` instead of forcing a layer to count selected
local replay opportunities on PRIME without storing pixels. See the
[visible scroll checkpoint][visible] for scope, counters and CPU controls.

`bench/input_receipt.exs` isolates headless input through acknowledgement
with no installed tree. Run it in a fresh VM with the matching Elixir
wrapper and NIF. It does not time rendering. See the [input comparison][input]
for the separate wheel-to-frame results.

`bench/scroll_frames.exs` measures wheel input through headless frame
receipt. For a [slice comparison][delta], run the previous and candidate
release NIFs with `bench-diagnostics` and `EMERGE_BENCH_PORT=1` on **both**.
Use separate VMs, the same harness, `CARDS_WIRE` upload and output layout.
Alternate order within matched rounds. Omit `EMERGE_BENCH_PORT` only for
the separate unbatched direct control. To isolate GPU snapshot costs,
use `EMERGE_BENCH_PORT=batch` on PRIME for [batched replay][edges] with
no selection, residency or snapshots. Unlike a zero-byte budget, this
still batches eligible warm glyphs. Check zero candidates and charges.
The [glyph batch comparison][glyph-batch] rotates three release
builds to measure it against both earlier automatic implementations.
For [denied renewals][renewal], set `EMERGE_BENCH_PORT_BYTES=917504`
in both VMs for Cards or ledger. At this limit GL now uses a
[private refresh surface][private] while Vulkan still exercises denial.
Repeat with that variable unset to measure the default budget separately.
See the [CPU checkpoint][auto-port] for raster byte checks and synthetic
churn controls. For `API=opengl` or `API=vulkan`,
use the [GPU checkpoint][gpu-port] for modifier selection, DMA-BUF checks
and the independent `bench/scroll_ledger.exs` fixture. `SCROLL_JUMPS=1`
isolates 512 disjoint jumps instead of four 128-event traces. For PRIME,
`EMERGE_BENCH_PORT_BYTES` can lower the per-owner snapshot limit. Use
`EMERGE_BENCH_PORT=abba` or `baab` only on the isolated GPU jump trace to
compare selection and direct replay within one session. See the
[residency checkpoint][residency] for controls and accounting boundaries.

On PRIME, `cycle_` lines report the interval between returns from lease
release in addition to the usual wheel-to-receipt sample. Release can be
asynchronous. [Early GL allocation][ahead] uses a returned credit only
in a burst of hits with capacity for two snapshots. `PRIME ahead` counts
prepared, consumed and failed targets, not snapshot captures. Record a
frame timeout as a failed VM separately from completed timings.

[ahead]: ../plans/checkpoints/performance/port-ahead.md
[private]: ../plans/checkpoints/performance/port-private.md
[edges]: ../plans/checkpoints/performance/port-edges.md
[input]: ../plans/checkpoints/performance/port-input.md
[renewal]: ../plans/checkpoints/performance/port-renewal.md
[glyph-batch]: ../plans/checkpoints/performance/port-glyph-batch.md
[delta]: ../plans/checkpoints/performance/port-slice-delta.md
[residency]: ../plans/checkpoints/performance/port-residency.md
[gpu-port]: ../plans/checkpoints/performance/port-gpu.md
[auto-port]: ../plans/checkpoints/performance/automatic-port.md
[forced]: ../plans/checkpoints/performance/forced-layer.md
[flat]: ../plans/checkpoints/performance/automatic-panel.md
[visible]: ../plans/checkpoints/performance/visible-scroll.md

The remaining commands below describe historical targets and workloads.
Rust wire-format benchmarks read fixtures generated by `mix bench.fixtures`.
The native `layout` and `renderer` Criterion suites require
`bench-diagnostics`; that feature keeps benchmark-only counters and helpers out
of default release builds.

```bash
mix bench.fixtures
cargo bench --manifest-path native/emerge_skia/Cargo.toml --features bench-diagnostics
cargo bench --manifest-path native/emerge_skia/Cargo.toml --bench layout --features bench-diagnostics
cargo bench --manifest-path native/emerge_skia/Cargo.toml --bench patch
cargo bench --manifest-path native/emerge_skia/Cargo.toml --bench emrg
cargo bench --manifest-path native/emerge_skia/Cargo.toml --bench renderer --features bench-diagnostics
```

Use Criterion baselines around optimization work:

```bash
cargo bench --manifest-path native/emerge_skia/Cargo.toml --features bench-diagnostics -- --save-baseline before_cache
cargo bench --manifest-path native/emerge_skia/Cargo.toml --features bench-diagnostics -- --baseline before_cache
```

Renderer-cache work must take a renderer benchmark baseline before any cache
implementation and compare against it before landing:

```bash
cargo bench --manifest-path native/emerge_skia/Cargo.toml --bench renderer --features bench-diagnostics -- --save-baseline render_cache_before
cargo bench --manifest-path native/emerge_skia/Cargo.toml --bench renderer --features bench-diagnostics -- --baseline render_cache_before
```

Focused resize/reflow cache checks can be run with:

```bash
cargo bench --manifest-path native/emerge_skia/Cargo.toml --bench renderer --features bench-diagnostics -- cache_candidates_layout_reflow
```

The exact Camera active-shutter and active-focus sequences include focused
interaction styling and GPU completion. Use the case matching the hardware trace
as a focused before/after gate:

```bash
cargo bench --manifest-path native/emerge_skia/Cargo.toml --bench renderer --features bench-diagnostics -- camera_active_shutter_slider/frame_sequence_gpu_complete --save-baseline before
cargo bench --manifest-path native/emerge_skia/Cargo.toml --bench renderer --features bench-diagnostics -- camera_active_shutter_slider/frame_sequence_gpu_complete --baseline before

cargo bench --manifest-path native/emerge_skia/Cargo.toml --bench renderer --features bench-diagnostics -- camera_active_focus_slider/frame_sequence_gpu_complete --save-baseline before
cargo bench --manifest-path native/emerge_skia/Cargo.toml --bench renderer --features bench-diagnostics -- camera_active_focus_slider/frame_sequence_gpu_complete --baseline before
```

Direct renderer drawing optimization work must take a renderer benchmark baseline
before changing draw behavior. Every drawing optimization should compare focused
renderer cases and broad mixed-scene cases against this baseline before landing:

```bash
cargo bench --manifest-path native/emerge_skia/Cargo.toml --bench renderer --features bench-diagnostics -- --save-baseline drawing_opt_before
cargo bench --manifest-path native/emerge_skia/Cargo.toml --bench renderer --features bench-diagnostics -- --baseline drawing_opt_before
```

### Borders fixture visibility

The [retained CPU regression](../native/emerge_skia/src/tree/tests/motion/borders.rs)
scrolls the v11 showcase fixture to the three animated cards by layout geometry.
It checks each shadow independently, including at the other cards’ loop
boundaries, and requires unchanged, nonblank detail in a static recipe.

```bash
cargo test --manifest-path native/emerge_skia/Cargo.toml motion::borders
```

This checks visible work, not GPU timings or cache convergence. The old
`rich_borders_showcase/cache_steady_hits` renderer benchmark was removed.

## Naming

Benchmark names use this shape:

```text
<layer>/<stage>/<scenario>/<operation>
```

Examples:

```text
engine/diff/list_text_500/noop
native/layout/list_text_500/layout_plus_refresh
native/patch/list_text_500/decode_apply/paint_attr
native/emrg/list_text_500/decode_encode
native/renderer/raster_direct/shadow_mask_filter
```

### Inline paragraph decoration workload

The layout benchmark's `inline_paragraph` cases compare 32/512 plain wrappers,
bordered wrappers and wrappers with three stacked shadows. `cold_layout` excludes
source-tree cloning; `warm_refresh` measures retained scene/registry refresh, not
GPU draw time. The same words are used in each variant. Run under the exclusive
performance lock with an immutable source identity; do not interpret these host
measurements as constrained-device or blurred-shadow GPU qualification.

## Shared-animation publication probe

The native `shared_animation` benchmark and its runners measure native layout/
publication and synchronous retirement, not raster/GPU/BEAM/display latency.
Use a **new output directory outside the repository**. The runner records immutable
source/build identities, raw samples and repeated separate processes. Do not run
builds or tests concurrently with measurements.

```bash
./scripts/performance-lock.sh --source-revision snapshot-created-under-lock exclusive \
  elixir --erl "+S 1:1 +SDcpu 1 +SDio 1" scripts/benchmarks/shared-animation/run.exs /tmp/emerge-animation-results
elixir scripts/benchmarks/shared-animation/summarize.exs /tmp/emerge-animation-results
```

The full matrix uses 5k/20k nodes and 1/64 owners. Preserve paint/pixel controls;
RSS is not exact live heap, and desktop timings do not qualify constrained devices.

Add `--closeout` to the runner for the compact 20k-node/64-owner matrix: paint,
pixel, length, moving, mixed and upward, each in three separate processes (18 total).
The flag selects a measurement preset, not a product completion or budget gate.

## Native event-pressure probe

This test-only probe uses real event/tree loops with 4096-event / 512-tree channel
capacities, small/20k-node trees, paced edits/pointer/IME, bursts and controlled
consumer stalls. It separates ingress rejection from causal tree-response backlog;
it does not qualify BEAM subscribers, physical input, RSS or GPU behavior.

```bash
./scripts/performance-lock.sh --source-revision snapshot-created-under-lock exclusive \
  elixir --erl "+S 1:1 +SDcpu 1 +SDio 1" scripts/benchmarks/event-pressure/run.exs /tmp/emerge-event-pressure-results
elixir scripts/benchmarks/event-pressure/summarize.exs /tmp/emerge-event-pressure-results
```

The standalone runners require Elixir 1.19+, Linux `/proc`, `flock`, `lscpu`, GNU
`tar`, `mktemp`, and `timeout`. They do not start the Emerge application. Event
results are journaled incrementally to `results.jsonl` and written to
`results.json` after all runs finish. Keep production queue
capacities, warm-up and instrumentation overhead consistent across comparisons.
The runner performs 30 cases with three rotated separate-process repeats. Retain
raw output externally and distinguish local editing, publication and display.
Do not infer an overflow policy or whole-runtime memory bound from these results.

For retained measurement, `MIX_ENV=test mix run bench/measure_controls.exs /tmp` generates a small non-scrolling UI and a wide container with 1,024 distinct fixed-size children. Use each wire with the [native measurement and draw-ownership diagnostic](../plans/checkpoints/performance/measure-pool-pilot.md#reproduction-and-gates). Only use `ROWS_SWEEP=1` on the clickable-row wire.

For the same-wire recording-bank comparison at the earlier recording-only checkpoint, see [draw bank admission](../plans/checkpoints/performance/draw-bank-admission.md).

The [base workspace ledger](../plans/checkpoints/performance/base-workspace-ledger.md#reproduction) includes a disposable glibc allocation probe and the disjoint backing totals for both wires.
For the current [normal-limit public delivery result](../plans/checkpoints/performance/base-workspace-ledger.md#normal-limit-delivery-with-funded-base-stores), use `ROWS=20000 ROWS_EXPECT=frame mix run --no-compile bench/clickable_rows_memory.exs`. `ROWS_BASE_PRICE=1 ROWS_WIRE=... cargo test profile_base_workspace_wire -- --ignored --nocapture` (from `native/emerge_skia`) compares cold estimates, charged base and recording credits.

For the [combined listener budget check](../plans/checkpoints/performance/clickable-rows-memory.md#focus-packing-and-fitting-rule-edits), run `ROWS_PROFILE=listener_budget mix run --no-compile bench/clickable_rows_memory.exs` against a release NIF built with `bench-diagnostics`. It checks three delivered frames: the unchanged upload, a fitting underline edit, and glyph growth that replaces the workspace. It counts the shared registry once. Expect exit 2 (`INCONCLUSIVE`) when the measured floor is below budget; that is neither a pass nor a delivery failure.

The [port-owned hit checkpoint](../plans/port-owned-hit-composition.md#measured-checkpoint) documents the workspace credit and timing controls. Use `ROWS_HIT_EDITS=1` with `profile_retained_measurements` only on a clickable-row wire to time alternating sparse edits and scroll jumps with a reader pinned.

### Three-row content update (Linux/glibc)

`cargo test fitting_row_content_edit_heap_gate` runs the 256-row control. To check the exact public 20k wire on x86-64, from the repository root with the local NIF compiled:

```sh
MIX_ENV=test ROWS=20000 ROWS_PROFILE=content_edit_wires WIRE_PATH=/tmp/rows-content.emrg \
  mix run --no-compile bench/clickable_rows_memory.exs
(cd native/emerge_skia && ROWS_CONTENT_WIRE=/tmp/rows-content.emrg \
  cargo test --release fitting_row_content_edit_heap_gate -- --nocapture)
```

This changes `label` to `first`, `third`, and `final` in rows 1, 3 and 20,000 in **one** reconciled patch (160,220 bytes, including the root order). The producer writes the full upload, `.edit` and `.restore`. The test alternates the patches while the original top and tail scenes are pinned. It checks row-local hits, changed pixel bands, unchanged pinned frames and bounded preparation allocations. Apply, commit, install, refresh/seal and disjoint scroll all require zero allocations, reallocations **and** frees for this edit. The writer may free retired records on collection. See [before/after requested bytes and counts](../plans/checkpoints/performance/clickable-rows-memory.md#live-writer-content-edits); initial upload, BEAM work, session messaging and rasterization are outside these intervals.

For **Showcase Layout → Interaction in `emerge_demo`**, run [`showcase_tabs.exs`](showcase_tabs.exs) from the compiled demo, not from Emerge. The [Wayland/OpenGL setup and full-click profile](../plans/checkpoints/performance/showcase-wayland.md) uses `TAB_BACKEND=wayland` on a private compositor, a real routed pointer click, the changed edit's frame callback, and compositor pixel checks. `TAB_PROFILE=1` also times the four Elixir stages in the viewport and reports Rust stats. The [headless control and producer alternatives](../plans/showcase-tab-diff.md#reproduction) need no compositor: default is click → active raster, `TAB_FRAMES=0` isolates producer stages, `TAB_WORKLOAD=survey` restores the older multi-tab sweep. Layout resets aren't samples in the focused workload.

[Workspace provisioning profile and sizing experiments](../plans/checkpoints/performance/workspace-provision.md) separate first-click pool construction from old-tree retirement and test both latency and tight-limit admission. See the [implemented pool comparison](../plans/checkpoints/performance/optimized-recording-pools.md) for the byte-capped policy, then [tighter recording capacity bounds](../plans/checkpoints/performance/recording-capacity-bounds.md) for the page and binding reservations. The [shared-arena comparison](../plans/checkpoints/performance/recording-arenas.md) holds those logical extents fixed and replaces eager heap objects with typed runs. See [one allocation per typed pool](../plans/checkpoints/performance/single-allocation-pools.md) for the allocation gate and the incremental click comparison.

For full Notes/Departures switches, see the [bulk reconciliation comparison](../plans/checkpoints/performance/bulk-reconciliation.md#reproduction): `bulk_reconcile.exs` times the producer on prebuilt declarations, `bulk_reconcile_controls.exs` protects ordinary edits, and `bulk_reconcile_oracle.exs` compares complete results against frozen BEAMs. These are not render timings.

For [cold font metric batching, SIMD headroom and the allocation gate](../plans/checkpoints/performance/large-tree-metrics.md), compare `large_tree_metrics.exs` (label count × strike count, raster) with the unchanged Wayland tab click. Renderer alternatives in `support/strike-*.diff` are measurement patches, not production changes.

The [implemented native demand batching checkpoint](../plans/checkpoints/performance/demand-batching.md) records the release comparison, the bounded row-edit fallback and both allocation gates.
