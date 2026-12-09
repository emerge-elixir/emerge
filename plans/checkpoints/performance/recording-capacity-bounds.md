# Tightening recording capacity, not just speeding up reservation

Baseline is the [adaptive ID and position banks](optimized-recording-pools.md), **not** pre-font-batching stock. Same Showcase Layout → Interaction, 4,403 attached elements, 4,364 newly inserted. No demo, wire, headroom, reader limit or editor-limit change. Nothing moved to first paint.

## Which reservations disappeared?

Three changes in [the plan](../../recording-capacity-bounds.md):

- A saved record with `k` pages of width `N` requires at least `1 + (k-1)N` items. With up to `R` records and `I` items, let `r = min(R,I)`. If `r == 0`, reserve neither leaves nor forks. Otherwise the worst leaf count is `r + floor((I-r)/N)`; the worst fork count is `floor((I-1)/N)`. Price those separately, times the original version count and headroom. The old leaf formula spent the first items on both record starts and full pages. The allocator and quote share `PagePlan`.
- A binding trie now points **directly** at the already reference-counted window or local program at a tip. Only a branch needs its own stock object. A side with at most `K` distinct keys needs at most `max(0,K-1)` binary branches per version. Previous/build/path-copy allowances are unchanged; readers still own immutable programs.
- On the input side, an owner program with no hits is not included in the directory. Bound candidate keys by the existing subtree counts of possible hit producers (actions, scrollports, paragraph owners, escaping slots) and ancestors of producers, capped by the ordinary owner bound. This uses declarations, not the current viewport or currently issued hits. Draw-side owners keep their full bound. Both ingress paths reprice; the publisher tracks hit-owner capacity separately, and uses the old conservative count if the subtree doesn't cover the resident envelope.

| Stock objects constructed on first Interaction visit | Adaptive baseline | Tighter bounds | Removed |
|---|---:|---:|---:|
| Binding directory | 224,568 | 68,049 | 156,519 |
| Binding owner program versions | 99,344 | 60,040 | 39,304 |
| Other pools (page geometry change) | 1,097,123 | 1,041,536 | 55,587 |
| **Total** | **1,421,035** | **1,169,625** | **251,410 (17.7%)** |

These are *shared reserved slots*, not element allocations. The accounting average went from 323 to 266 slots per attached element. Nothing says a text leaf owns 266 structs. Repeats constructed **zero** new slots on both arms. [Per-type ledger](recording-capacity-bounds/stocks.csv) · [occupancy](recording-capacity-bounds/occupancy.csv).

## What the user sees

Six alternating fresh VM pairs, real private Wayland seat, changed edit's surface callback observed after click, Layout restored/verified off-clock. Release builds, no native stage instrumentation. Median repeat within each VM before comparing VMs. [All clicks](recording-capacity-bounds/clicks.csv) · [matched RGB hashes](recording-capacity-bounds/pixels.csv).

| Metric | Baseline | Tighter |
|---|---:|---:|
| First Layout → Interaction | 343.0 ms | 320.8 ms |
| Repeat click | 69.2 ms | 69.5 ms |
| Layout mount | 315.0 ms | 281.9 ms |
| Whole workload | 2.538 s | 2.465 s |
| Process high-water RSS | 1,143.8 MiB | 1,052.9 MiB |

First click improved in **6/6** pairs (paired median −7.6%, range −13.3% to −1.7%); no repeat speedup. Workload improved in all six pairs. Still about **271 ms over 50 ms cold, 19 ms over warm**.

Separate [diagnostic pairs](recording-capacity-bounds/profile.csv), medians: writer prepare **210.3 → 180.5 ms**, recording reserve **191.4 → 160.9 ms**, retiring old Layout **51.6 → 41.7 ms**. Mount builds **1,202,110 → 938,405** objects. Charges are capacities, not RSS: mount grant **439,633,257 → 392,985,657 B**, Interaction grant **848,715,049 → 804,139,049 B**, overlapping workspace peak **1,288,348,306 → 1,197,124,706 B**. First-click document and media peaks stay **13,833,358 / 2,680,704 B**. At a **400 MiB** workspace limit Layout was refused before and accepted after; both accepted **450 MiB**. [Quota results](recording-capacity-bounds/quota.csv).

## Checks and reproduction

- No-scroll raster control: 4,097 nodes, ten strikes, 16 alternating VM pairs. Standalone rerun after the compiler/test jobs: first frame **90.17 / 90.24 ms**, repeat **58.07 / 58.24 ms**; all 96 hashes matched. [Control samples](recording-capacity-bounds/control.csv). An earlier run overlapping test jobs was noisier (93.2 / 94.6 ms first, 59.3 / 61.6 ms repeat); no no-scroll improvement claimed.
- New tests compare actual issued leaf/fork maxima with the quote over small partitions, replace singleton and sparse/generational trie keys with a pinned reader across bank destruction, and add a listener to a mixed-port tree on both ingress paths. Existing rollback/retry, scale, editor and pinned-record tests remain in the full suite.
- Rust release Wayland/OpenGL, with and without `bench-diagnostics`: **654 passed, five ignored** each. Both row gates pass; 20,000 rows, first prepare **26 allocations / 7,776 B**, zero reallocations, apply/publish/install/refresh/seal allocation-free. Cargo format and library Clippy with `-D warnings` pass. Mix `--no-compile --no-deps-check --seed 17`: **1,236/1,251 passed**, 21 excluded, the same [15 baseline failures](workspace-provision/mix.csv).
- Use the [prior private-seat procedure](workspace-provision.md#reproduction), opt-pool baseline SHA-256 `f24af545f848c974e539f797b21aa513f25a0199dbff47bd74b90ea47cb7f08d`, tighter `f7593b5c920741a65a39c918977a577fdf5f2318a73deb270590bfe5b8851fb8`. Diagnostic builds use the previous workspace/stock probes; uninstrumented VMs determine the primary endpoint.
