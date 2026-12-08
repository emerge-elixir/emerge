# Batch the glyphs a tree uses, not the whole typeface

**On unchanged Showcase, demand batching cut the first Layout → Interaction click from 728 to 406 ms. It did not improve repeats (69 → 71 ms).** The renderer already calls Skia once per new strike (resolved font at a size), with slices for both advances and ink bounds. The useful change is which glyph IDs go into those slices. No changes to the demo, Makeup, text API, storage headroom or production NIF. The prototype is **not ready to land**.

For the subsequent implementation (not the prototype diff), see [demand batching](demand-batching.md).

## Is it a vector-math problem?

Release CPU test, seven fresh processes per arm, rotating order. 4,096 ordinary multilingual labels, ten strikes, four assigned CPU cores. The microbenchmark maps characters with the resolved face's cmap, includes missing glyph zero and the implicit space, and compares each used width (bitwise) and bounds with an untimed full-table oracle **after** the cold and warm passes.

| Queries per pass | IDs | Skia calls | Cold wall, ms | Same IDs again, ms |
|---|---:|---:|---:|---:|
| Full faces, serial (stock shape) | 25,178 | 10 | 328.83 | 0.937 |
| Full faces, four workers across strikes | 25,178 | 10 | 344.51 | 0.593 |
| Used IDs, serial | 310 | 10 | 4.00 | 0.009 |
| Used IDs, one call per ID | 310 | 310 | 4.01 | 0.044 |

First typeface setup (~20–22 ms) and demand collection (~0.72 ms) are separate clocks; the fixture's strings were already built. The repeat deliberately re-queries a hot Skia cache, unlike an installed Emerge table hit. The Rust `inline_overhang` reduction took **36 µs** on the serial full-face cold pass: even making it free would save ~0.01% of that pass. SIMD there cannot explain or recover the missing milliseconds. This does not benchmark Skia internals or prove another CPU architecture would behave identically. The results don't justify hand-written SIMD, per-glyph FFI, or four workers. [Raw metrics](large-tree-metrics/metrics.csv).

## Does it help the real click?

Six order-balanced triples of fresh VMs, same stock declaration in all three. [Private Wayland/OpenGL seat, checks and timing definition](showcase-wayland.md); `TAB_MOUNT=1` observes the initial accepted frame **before** detached button discovery. Clicks end at observation of the matching changed-frame callback (not physical scanout). Layout resets are checked but not sampled. Medians across VMs; for repeats first take each VM's median of rounds 2–5. Compare against **this run's** control, not the earlier 883/95 ms session.

| Release NIF | First click, ms | Repeat, ms | Mount → callback, ms | Whole harness, s | Peak process RSS, MiB |
|---|---:|---:|---:|---:|---:|
| Stock | 727.7 | 69.0 | 800.6 | 2.990 | 1,183 |
| Same full tables, up to four workers | 737.2 | 70.0 | 804.2 | 3.019 | 1,178 |
| Distinct IDs per resolved strike | 405.7 | 70.6 | 315.7 | 2.666 | 1,182 |

Demand wins all six first-click comparisons (paired median −44.1%, range −47.7% to −42.6%); repeats slightly **slower** in all six (paired median +1.9%). Whole harness includes setup, discovery, five clicks and five verified resets through shutdown, not VM boot. RSS is Linux `VmHWM`, not strike storage alone. Separate full-output RGB checks match across all three arms on mounted Layout, active Interaction and reset Layout. They don't prove offscreen or arbitrary-size parity. [Raw clicks](large-tree-metrics/clicks.csv).

Separate traced VMs (three per arm, three measured visits each; not mixed with timing samples):

| Interval, ms | Stock first / repeat | Demand first / repeat |
|---|---:|---:|
| Producer (build + project + reconcile + encode) | 51.9 / 26.8 | 51.5 / 27.9 |
| Writer prepare | 598.5 / 8.3 | 257.1 / 9.1 |
| ↳ domain preparation | 333.5 / 0.84 | 9.9 / 1.39 |
| ↳↳ Skia metric queries | 327.5 / 0.136 | 2.6 / 0.007 |
| ↳ capacity provisioning | 240.3 / 0 | 238.1 / 0 |
| Accepted edit → scene queued | 69.5 / 20.0 | 73.6 / 20.0 |

The prototype made **20** table builds (including extensions and full fallbacks) and asked for 6,435 IDs on first click, versus 10 builds and 25,252 IDs stock. Not simply ten smaller calls. [Joined native/producer profile](large-tree-metrics/profile.csv). Stock's table build for a 2,926-glyph face was ~38 ms in VM 1, versus ~18–19 ms for 1,590 glyphs. In the demand arm, provisioning grew **2,431,863 pooled slots**; `Stock::reserve` times sum to ~235 ms. The glyph-ID and position leaf stores alone each add 351,729 slots plus 308,266 branch slots. [Reserve calls by backing type](large-tree-metrics/reserves.csv). These are backing slots, **not** glyphs painted or independently reclaimable admission credits.

## Control without Showcase or Makeup

Public headless raster patches alternate an idle tree with a column of wrapped labels, changing label count independently of strike count. Start before building the declaration; stop on the page-specific delivered pixel marker, then hash the frame. Five paired fresh VMs per shape, three visits each. Both arms matched all displayed hashes at 320×176. [Raw tree runs](large-tree-metrics/trees.csv).

| Nodes / strikes | First frame stock → demand, ms | Repeat stock → demand, ms |
|---|---:|---:|
| 129 / 1 | 47.3 → 8.8 | 1.7 → 1.6 |
| 129 / 10 | 357.6 → 29.2 | 1.9 → 1.9 |
| 4,097 / 1 | 105.7 → 67.5 | 54.1 → 56.6 |
| 4,097 / 10 | 413.7 → 90.2 | 56.2 → 56.5 |

## Shipping gate and next experiment

The demand probe prepares metrics on the writer, not lazily on the render or input thread. It keeps dense charged tables and gives a new reader a private union on a coverage miss, retaining old reader values. Editors (arbitrary future input), custom faces, oversized faces, and paths without a demand proof keep full metrics. A regression test compares a same-strike Unicode replacement with fresh layout/pixels at 1× and 1.25× while retaining the old picture.

**Do not ship the experimental diff:** it fails `fitting_row_content_edit_heap_gate`. The first fitting edit requests **94,980 bytes, 47 allocations and 16 reallocations** in prepare, versus limits of 8,192 bytes, 28 allocations and zero reallocations. Full-vector replacement on a coverage miss is not a cheap sparse edit. Next compare small pre-funded, immutable metric pages or a bounded common-glyph base with copy-on-write overflow; charge all scratch and overlapping reader generations. Keep conservative wrapped-ink bounds, alternate/inherited styles, catalog and display-scale changes, editor prediction, rejection rollback and existing allocation gates. Don't relax limits or just push work to install. Independently address workspace provisioning for first visits and reconciliation/scene generation for repeats: the demand arm is still **356 ms / 21 ms over** the 50 ms first/repeat target.

Stock worktree: 643 Rust tests passed, five ignored (including the new benchmark). Disposable demand build: 642 passed, one failed as above, four ignored (no microbenchmark module in the timing build). Stock `mix test --no-compile --no-deps-check --seed 17`: same 15 known failures, 1,236/1,251 passed and 21 excluded.

## Reproduce

- From `native/emerge_skia`: `METRIC_BATCH=used METRIC_WORKERS=1 cargo test --release --no-default-features --features wayland,opengl cold_metric_batches -- --ignored --nocapture`. Use `face` with `1` or `4` workers and `scalar` with `1`; use a new process each time. `METRIC_LABELS` and `METRIC_STRIKES` control the fixture.
- Build three separate release NIFs from `a71dda8`: pristine, plus [parallel full strikes](../../../bench/support/strike-par.diff), or plus [exact demand](../../../bench/support/strike-exact.diff). Apply **one** diff with `git apply` in a disposable checkout. For profiles only, use [the stock stage probe](../../../bench/support/showcase-native-stages.diff) on pristine, or [the demand probe](../../../bench/support/strike-stage-probe.diff) **after** the demand diff. Don't compare instrumented times to uninstrumented clicks.
- Use the [Wayland reproduction](showcase-wayland.md#reproduction), unchanged demo and dedicated build directory per NIF. Set `TAB_MOUNT=1`, `TAB_ROUNDS=5`, rotate all six arm orderings. Time the entire `Code.require_file` of the runner and read `/proc/self/status` `VmHWM` once after it returns. Use a separate single-round `TAB_DIGEST=1` run for pixels, and separate `TAB_PROFILE=1` runs for stages.
- For the independent control in each compiled build: `MIX_ENV=test ERL_FLAGS='+S 4:4' taskset -c 4-7 mix run --no-compile --no-deps-check --no-start /path/to/bench/large_tree_metrics.exs 2048 10`. Use 64/2048 labels × 1/10 strikes, alternating arm order. Run measurements under `scripts/performance-lock.sh exclusive`.
