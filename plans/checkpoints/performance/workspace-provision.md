# Why the first workspace replacement takes a quarter second

**Optimize the number of recording objects we construct, not the quota check.** On `723e6a2` the first unchanged Layout → Interaction click spends **244.7 ms provisioning** on the writer and **54.1 ms replacing/dropping the old tree** on the actor. On repeat, both costs are **zero**. Two disposable changes demonstrate a cold improvement; only the first is a good unconditional change. No engine, API, formatter, headroom or limit change is included in this investigation.

## What the real click pays for

Three diagnostic fresh VMs per arm. Times below are first-click medians in ms; nested timers are **not additive**. The writer reserves on growth (also on policy replacement or a font notice), not on every edit. `Capacity::provision` acquires the new grant before allocating a fresh `Tree`. Later `Publication::install_with_display` inherits live state and assigns `*t = *workspace`. That assignment drops the old tree, including the otherwise idle stock. An old sealed scene can still hold references and its grant. `Accepted.at` is **after** writer work.

| Stage or count | Stock | Separate ID/point demand | Separate + 128-item glyph pages |
|---|---:|---:|---:|
| Elixir producer | 50.3 | 52.1 | 52.5 |
| Writer prepare | 262.7 | 234.7 | 199.4 |
| ↳ Provision new workspace | 244.7 | 216.6 | 181.6 |
| ↳↳ Price and acquire grant | 0.004 | 0.004 | 0.005 |
| ↳↳ Tree setup + `BaseRoom::reserve` | 0.92 | 2.12 | 0.93 |
| ↳↳ Feature reserves outside recording | 0.17 | 0.17 | 0.21 |
| ↳↳ `Output::reserve_recordings` | 243.6 | 215.4 | 180.5 |
| ↳↳↳ All `Stock::reserve` growth loops | 243.1 | 215.0 | 180.0 |
| ↳↳↳↳ ID and point leaves + forks | 108.7 | 94.3 | 60.6 |
| ↳↳↳↳ Command leaves + forks | 37.5 | 37.5 | 37.5 |
| New stock slots (count, not bytes) | 2,431,863 | 2,087,799 | 1,421,035 |
| Accepted → scene queued | 74.0 | 72.2 | 73.5 |
| ↳ Install on actor | 55.1 | 53.9 | 53.1 |
| ↳↳ Replace/drop old tree | 54.1 | 52.3 | 51.7 |
| Render thread, before handoff | 8.1 | 8.4 | 8.0 |

Stock Layout mount itself created **1,202,110** stock slots; replacement is expensive in *both* directions (construct Interaction; dismantle Layout). A short reserve time for flat arrays is not evidence that they cost no memory or that none of their pages will fault at first use. Key extent **14,064**, owner capacity **6,209**, **4,403 attached** at initial Interaction seal: these are different quantities. Don't size key-indexed tables by visible or live nodes.

### Where the slots come from

In `paint/pages.rs`, growing `Stock<T>` reserves a vector of **pointers**, then constructs one `Arc<T>` **per slot**. For a `Pages` leaf, `make()` also reserves a separate `Vec<T>` payload. Forks, headers and binding nodes also get their own Arcs. Of 2,431,863 first-click stock objects, 1,118,075 are nonempty-capacity Vec reserves: at least **3,549,938 individual backing allocations** implied by this code and slot ledger (not an allocator trace). At mount the corresponding floor is 1,703,156. There is one lock for the reserve loop, not a mutex acquisition per slot. This is not a long memcpy of glyphs or contention among glyph workers. The actor later pays the inverse cost on the old stock. [Time and count by stock](workspace-provision/stocks.csv).

For `r` potential records, `i` items, page width `N` and `v` versions, the proof reserves `v × (min(r,i) + floor(i/N))` leaves and `v × floor(i/N)` forks, before any remaining headroom. It allows a partial leaf in every nonempty recording and enough complete pages no matter how items fall across records. Here `v=7` for glyph pages (five scene readers + two), and the capacities passed to recording already include admission headroom. There is **no license to use one generation** instead.

| Stock, first Interaction seal | Issued / reserved leaves or objects | Issued / reserved forks |
|---|---:|---:|
| Glyph IDs | 255 / 351,729 | 120 / 308,266 |
| Points | 255 / 351,729 | 120 / 308,266 |
| Commands | 489 / 142,807 | 172 / 99,344 |
| Hits | 52 / 73,899 | 0 / 30,436 |
| Clip masks | 44 / 118,055 | 0 / 31,129 |
| Drawing headers | 317 / 43,463 | — |
| Ordinal nodes | 302 / 99,360 | — |

These are **issued slots**, not bytes touched or admission bounds. [First seal and max issued through each sample](workspace-provision/occupancy.csv); peaks include simultaneous issued versions in that workspace, not a traversal of one visible frame. Exhaustive recording also funds other scroll positions, edit histories, arbitrarily distributed short/long records, pinned frames and interactive text. Cutting banks to the observed percentages would make an accepted program fail later.

## Experiments on the unchanged UI

Six blocks of three fresh release VMs, all six execution orders. Round 1 starts on visible Layout; rounds 2–5 reduced to one median per VM. Click ends on observation of the matching edit's Wayland frame callback, not press feedback or physical scanout. Verify the reset outside the clock. Separate digest and diagnostic runs. [Release samples](workspace-provision/clicks.csv) · [diagnostic samples](workspace-provision/profile.csv) · [RGB digests](workspace-provision/pixels.csv).

| End-to-end median | Stock | Separate IDs | Separate + wide |
|---|---:|---:|---:|
| First click | 395.8 ms | 367.1 ms | 335.1 ms |
| Repeat click | 70.8 ms | 71.0 ms | 70.6 ms |
| Mount → callback | 311.2 ms | 309.6 ms | 317.7 ms |
| Whole workload including resets | 2.637 s | 2.607 s | 2.556 s |
| Peak process RSS | 1,177 MiB | 1,143 MiB | 1,201 MiB |
| Mount grant, bytes | 439,633,257 | 439,633,257 | **480,347,721** |
| New first-click grant, bytes | 908,530,801 | 865,670,281 | 848,715,049 |
| Charged workspace peak, bytes | 1,348,164,058 | 1,305,303,538 | 1,329,062,770 |

First click wins **6/6 vs stock for each**. Median *within-block* changes −5.9% and −13.4% respectively; repeat +0.5% and +0.1%. Whole workload −2.0% and −3.4% (5/6 wins each). No reliable startup win. Peak RSS −4.0% for split (lower 6/6) but **+1.3%** for wide. Charged workspace peak here is old + new grants; **not RSS**. First-click document and media peaks stayed at 13,833,358 and 2,680,704 bytes. Mounted, switched and reset RGB hashes match across arms.

1. **Split:** The flat builder already budgets **622,809 IDs** and **1,409,229 positions** separately. The difference is `4 × 65,535 × 3`: the headroom-adjusted multiline field capacity, field byte limit and selection/rule band points per row. `paint/editor_rows.rs` really does emit extra points *without* emitting IDs. `DrawDemand::full` then takes `max(d[1], d[2])` for **both** local pools *and* both scratch buffers. Carrying two extents through demand, growth, credits and reserve removes **344,064** impossible ID slots and **42,860,520 B** of grant on this click. It keeps every position, all legal editor input, and all generations. Plain certified text windows still have equal extents.
2. **Wide:** With split in place, change **only** the ID and point page widths from 32 to 128 in both storage and charge. Large dense banks build fewer leaves and forks (first seal: 147 + 12 issued per kind vs 255 + 120). A larger partial leaf in every short recording wastes backing, though: on Layout, ID/point extents are just 17,451 each; this change adds **40.7 MB** to the mount grant. [Direct quota check](workspace-provision/quota.exs): the unchanged Layout upload at a 450 MiB workspace limit was accepted by stock and split, but refused by wide (`live transaction exceeds storage limit`). **Do not ship 128 globally.**

Independent negative control: 4,097 nodes, ten strikes, **no scroll** so there is no recording reserve. Three fresh VMs per arm: first raster frame **88.5 / 91.5 / 87.6 ms**, repeat **56.5 / 56.9 / 53.3 ms** respectively. All 27 hashes identical. No evidence that this is a generic speedup for every large tree. [Control samples](workspace-provision/control.csv).

## Proposed order of work

**1. Land the separate ID bound first.** Use named `{commands, ids, positions}` rather than three positional indices for compiler capacity. Share the planned extents between the quote and reserve functions (including detached and display-growth callers). Keep the 65,535-byte editor contract. Add cases with maximum multiline selection/mark/rules, independently crossing ID and point page boundaries, narrow wraps, edits with old frames pinned and subsequent scale/viewport changes. Verify exact glyphs, pixels and routes; for a near-limit admission check both rollback and retry. This is a proof about what can be emitted, not a heuristic about today's text.

**2. Choose page width per new glyph bank, subject to the 32-item byte price.** Start with just `{32,128}`. Compare `Pages::charge` for the *same* records, items, versions and headroom. Choose the option with fewer stock slots **only if** its byte bound is no larger. E.g. for this ABI, ID/point-bank credits at mount are **6.83/15.90 MB** with 32 vs **14.67/48.78 MB** with 128: keep 32. On first Interaction after the split they are **38.61/147.43 MB** vs **28.97/140.11 MB**: 128 qualifies for both. These are computed credits, not measured adaptive timings. This rule could avoid the demonstrated mount regression while retaining the click benefit. It must still pass RSS and whole-workload gates.

Make a small `PagePlan` (width, leaf count, fork count, charge) consumed by both reserve and build. Readers already carry their own immutable slices and split points. Fix the width for the **lifetime of a bank**: a larger future request cannot silently reinterpret/reuse a smaller leaf's backing. Start on **fresh exhaustive live** banks; leave window/aperture growth and detached in-place reserves at 32 until their charging/replacement proof exists. Keep fallback 32 when wider pages raise the byte price. Include short-record-heavy, long-line, fragmented, editor-heavy and non-scrolling controls; assert a previously fitting document doesn't become a refusal. A global page size or a cutoff based on the number of visible items fails this test.

**3. If 50 ms cold matters, change how an idle slot is backed.** Even the wide pilot still constructs **1.42 million** independent objects and retires Layout synchronously. Two experiments, in increasing risk:

- Try **inline leaf payloads** for a single hot stock, keeping `Ref` ownership and thread-safe recycling unchanged. [`ArrayVec`](https://docs.rs/arrayvec/latest/arrayvec/struct.ArrayVec.html), already a dependency, holds a bounded payload inside the leaf allocation instead of allocating a `Vec` buffer for every leaf. Price the *actual* inline layout; take contiguous slices exactly as replay does today. Count allocator calls, requested/usable bytes, faults, RSS and destruction as well as time. Fewer mallocs do not guarantee less page touching or a smaller header. Command pages alone cost ~38 ms to construct; that's the **entire** bank, not a forecast saving.
- If one Arc per slot still dominates, prototype a **typed block of slots**, not a generic arena rewrite. Start with POD glyph leaves or non-recursive IDs. Reserve all backing and free-index space fallibly before acceptance; initialize only issued slots in that backing. Readers must retain stable read-only payloads with lock-free reads; last drop must release exactly once, including cross-thread drops and readers outliving the layout tree. No compaction/moving published data, strong-reference cycles, index aliasing on reuse, or per-issue allocation. Meter the grant actually retained by the last pinned reader: pinning an entire block for one leaf can regress memory. [`Vec::with_capacity`](https://doc.rust-lang.org/std/vec/struct.Vec.html#method.with_capacity) reserves storage, not initialized objects; [`Slab::with_capacity`](https://docs.rs/slab/latest/slab/struct.Slab.html#method.with_capacity) doesn't supply safe immutable reader lifetimes, and removed keys can be reused. [`Arc::get_mut`](https://doc.rust-lang.org/std/sync/struct.Arc.html#method.get_mut) requires absence of other strong **and weak** references to the value. None is a drop-in replacement for `Stock::issue/Ref::drop`. Reject a design that needs unsafe aliasing without an independently tested ownership proof. Gate on construct **and** retire improvements before porting other types.

Don't start with general key-map compaction, faster arithmetic, cutting reader count, parallel construction, global prewarming or making `issue()` allocate on first paint. Reusing the old live stock on the writer would also couple the draft to pinned scenes, cancellation and pending installs. If profiling still identifies retirement after reducing physical objects, consider a **bounded**, charged retirement queue with backpressure and shutdown draining; background drop alone moves work, it doesn't remove it. Compare total CPU, peak RSS, outstanding grants, next-edit latency and teardown before counting any gain.

**Stopping criterion:** repeat the paired full-click benchmark, mount, workload, peak RSS and charged peaks; check full-frame digests, pinned-reader/exhaustive fallback and tight `LIMIT`/`BUSY` rollback, allocation-free fitting edits and scroll on both 256 and 20k rows. The fastest pilot is still **285 ms over 50 ms on first visit**. Subtracting both provision and replacement from each traced stock click leaves a median **107 ms** even if everything else stayed fixed (counterfactual, not a measured optimized click). On repeat, provision cannot buy even 1 ms: measure producer reconciliation and accepted → queued separately (~27 and ~20 ms for the *whole producer* and queue interval on traced stock), not more workspace tuning.

## Reproduction

Use `723e6a2`, unchanged `emerge_demo@8f999cd`, the [private Cage/Wayland setup](showcase-wayland.md#reproduction), AMD 890M / radeonsi, 1280×720 scale 1, same 1 GiB workspace setting and 80% headroom. Use disposable trees, demo builds and release NIFs (`cargo build --locked --release --no-default-features --features wayland,opengl` in `native/emerge_skia`); keep the same compiled BEAM app. Apply [separate IDs](../../../bench/support/workspace-split-ids.diff) only to split and wide, **then** [wide pages](../../../bench/support/workspace-wide-glyph-pages.diff) only to wide. Release NIF SHA-256: stock `9fd44b688ecfc1ab1b1cb23b58de4c5798dc3fadb4302920f16ae30bbbf4551c`, split `b854f167bd4cf780d57cf0a87648229e55f6175f3f900e2edb4df94a9c4aab24`, wide `4421d6dcbd7c9fa144f9a565aa068b22fa13f6e005f27bece315f3a411fae05f`.

- Run under `scripts/performance-lock.sh exclusive`; `taskset -c 4-7`, `MIX_ENV=test`, `ERL_FLAGS='+S 4:4'`, `mix run --no-compile --no-deps-check --no-start`. For Wayland set `TAB_BACKEND=wayland TAB_POINTER=/path/to/private-pointer TAB_MOUNT=1 TAB_ROUNDS=5`; see the [session wrapper/method](large-tree-metrics.md#reproduce). Orders: `stock split wide`, `wide split stock`, `split wide stock`, `stock wide split`, `wide stock split`, `split stock wide`. Separate `TAB_ROUNDS=1 TAB_DIGEST=1`. Independent `bench/large_tree_metrics.exs 2048 10` needs no Wayland.
- For diagnostic NIFs only, additionally apply **session hunks only** from `bench/support/showcase-native-stages.diff` (`git apply --include='native/emerge_skia/src/session/*' ...`), then `bench/support/strike-demand-probe.diff`, then [workspace probe](../../../bench/support/workspace-provision-probe.diff). Run three rotating triples with `TAB_PROFILE=1 TAB_ROUNDS=3`. Join stage clocks by target revision and accepted serial; gather reserve growth up to that provision, not from mount or detached button discovery. `replace_us` times the assignment, `install_us` includes it, `stock_us` sums the non-nested growth loops. Peak counters and printouts perturb collection; only plain release arms are used for latency claims. Tables use decimal ms/MB and binary MiB for RSS; blank cells mean not applicable, round 0 means mount.

Validation of the disposable prototypes: `cargo test --release --no-default-features --features wayland,opengl --lib` **647 passed, five ignored** for both, including the 256-row allocation gate. Both passed the separate [20k pinned-row gate](../../../bench/README.md#three-row-content-update-linuxglibc) at its original budgets. Full `mix test --no-compile --no-deps-check --seed 17` with real asset directories in each isolated build: **1,235/1,251 passed** in each arm, 21 excluded, **not green**. [Failures by arm](workspace-provision/mix.csv): 15 shared baseline failures plus a different 100 ms receive timeout in each (stock font-spacing drag, split viewport callback, wide wrapped-row input). All 28 tests in those three files passed on focused reruns in every arm. None of these runs qualifies a new storage model or proves universal admission equivalence.
