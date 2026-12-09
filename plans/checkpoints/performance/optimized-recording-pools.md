# Optimized recording pool construction — implemented renderer

The [implementation plan](../../optimized-recording-pools.md) replaces the [two measurement alternatives](workspace-provision.md), **not** by widening all pages. `Streams` separates command, glyph-ID and position extents for both saved records and compiler scratch. New exhaustive live workspaces independently select the ID and position bank geometry. A wide leaf must lower the stock count and fit the old compact bank's byte price at the same extent. `PagePlan` gives quote and reserve the same leaf/fork counts; each bank builds with its own immutable width. The grant pays for every version before publication. Nothing in `Stock::issue`, reader reclamation, replay, the wire or the UI changed.

## Uninstrumented comparison

Stock `723e6a2` vs the implementation, unchanged Showcase Layout → Interaction, six alternating fresh-VM pairs. Same [private Wayland/OpenGL seat and protocol](workspace-provision.md#reproduction); both tab fills verified before resets, and the timed completion is observation of the changed edit's surface callback, not scanout. Reduce repeats within VM first. [Times and process high water](optimized-recording-pools/clicks.csv).

| Median | Stock | Implemented |
|---|---:|---:|
| First click | 386.2 ms | **345.1 ms** |
| Repeat click | 69.5 ms | 70.1 ms |
| Mount → callback | 310.7 ms | 310.3 ms |
| Whole workload including resets | 2.638 s | 2.542 s |
| Peak VM RSS | 1,196.7 MiB | 1,148.5 MiB |

First click improved **6/6**, within-pair median **−11.5%** (−16.1% to −9.0%). Whole workload **−3.8%**, RSS **−3.6%**, both lower in every pair. No repeat improvement (paired median effectively zero); no material startup change. Separate full-output [RGB hashes](optimized-recording-pools/pixels.csv) matched for mounted Layout, Interaction and returned Layout. With [the 450 MiB upload check](workspace-provision/quota.exs) both arms **accepted** Layout; global 128 previously refused it. [Results](optimized-recording-pools/quota.csv).

No-scroll control: ordinary 4,097-node / ten-strike raster workload. The first four pairs looked slower on the implementation, so extended to 16 alternating pairs rather than inferring a regression or benefit from four. First frame **90.16 / 90.13 ms** (wins 8/16), repeats **56.71 / 56.68 ms**. All hashes matched. [Control samples](optimized-recording-pools/control.csv).

## Why the first click improved

Three separate diagnostic pairs, not part of the uninstrumented timing above. Matched accepted revision and callback serial. [Stage times and charges](optimized-recording-pools/profile.csv) · [slot ledger](optimized-recording-pools/stocks.csv) · [issued/reserved](optimized-recording-pools/occupancy.csv).

| First click | Stock | Implemented |
|---|---:|---:|
| Writer prepare | 253.7 ms | 196.7 ms |
| ↳ Workspace provision | 235.1 ms | 179.1 ms |
| ↳↳ Recording reserves | 232.3 ms | 177.9 ms |
| ↳↳↳ ID and point leaves + forks | 103.0 ms | 62.9 ms |
| Stock slots constructed | 2,431,863 | 1,421,035 |
| Retire old workspace, on actor | 54.0 ms | 51.7 ms |
| Mount grant | 439,633,257 B | 439,633,257 B |
| New Interaction grant | 908,530,801 B | 848,715,049 B |
| Overlapping workspace peak | 1,348,164,058 B | 1,288,348,306 B |

On Layout, both banks stay at 32. On Interaction, budget **622,809 IDs / 1,409,229 positions**, not 1,409,229 of each; both are dense enough for 128. This removes **1,010,828** stock objects without removing a single legal glyph, position or reader. First-click document and media peaks (13,833,358 / 2,680,704 B) unchanged. Credits aren't physical memory. Repeats required **no workspace growth**. This implementation remains about **295 ms over 50 ms cold / 20 ms over warm**, not a general 50 ms click solution.

## Regression and reproduction notes

- Four new Rust tests check independent width/extent decisions, charge vs actual slots and leaf backing, tie/sparse/boundary cases, pinned fragmented reads across growth and bank destruction, and a tight-limit exhaustive replacement (`BUSY`, no lost old pixels/routes, release and retry, scale change vs compact detached oracle). Existing maximal multiline and five-pinned-reader allocation tests run unchanged. Both ordinary and `bench-diagnostics` Wayland/OpenGL release Rust suites: **651 passed, five ignored**. Stock and candidate 20k fitting-edit gate: first prepare **7,776 B / 26 allocations**, zero reallocations; apply, publish, install, refresh/seal and fitting scroll stay allocation-free.
- Standard library-target `cargo clippy ... -- -D warnings`, Cargo format, Mix format passed. Optional `clippy --tests` reports the same 18 pre-existing diagnostics on stock and candidate. The `retained_topology_reads` integration target mentioned in `ci-tests.sh` is absent from this branch; ran the diagnostics-enabled library suite instead. Full `mix test --no-compile --no-deps-check --seed 17` with real asset directories and the candidate NIF: **1,236/1,251 passed**, 21 excluded, the 15 [known baseline failures](workspace-provision/mix.csv) common to the previous runs. This is not a green full CI run.
- Use the [prior procedure](workspace-provision.md#reproduction) with **unpatched stock vs this renderer** (no split/wide pilot diffs). Candidate release NIF SHA-256 `f24af545f848c974e539f797b21aa513f25a0199dbff47bd74b90ea47cb7f08d`. For diagnostic-only builds the previous workspace probes bracket the same operations; on the candidate expose `Bank::usage/high_water` rather than `Pages::usage/high_water` and bracket `reserve_workspace_recordings` rather than `reserve_recordings`. Primary click and raster results do not depend on these probes.
