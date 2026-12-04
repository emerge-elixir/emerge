# Measurement and draw ownership pilot

Baseline: `bench/v0.5.1-emrg11-pre-computation-pools` (`1fe84f6d`). Same EMRG v11, raster, five live readers, 80% headroom. **No production quota or recording reservation was changed.** This is an implementation checkpoint, not a passing 20k public upload.

## Measurement

Previously each addressable key had two versioned 12-byte `Demand` slots. A separate direct-mapped intrinsic memo reserved two entries per admitted owner plus one, and pooled snapshots of arbitrary-length child orders. On the exact 20k fixture just its 216,005 × 160-byte entry array occupied **32.96 MiB**, before its child payload or allocator metadata.

- `Layers::intrinsic_box` separates evaluation from occurrence commit. Ordinary Empty/El/Row/Column with two pixel axes have an exact preferred size **and minimum** without reading children. This shortcut is before rotation, wrap floors and site adjustments, *after* child-offer and measured-slot work. Other ordinary boxes can memoize up to two **effective** child demands. The key compares shape, resolved axes, device padding/gaps, count and ordered dimensions bit-for-bit. It does not need to pin a declaration or use a v11 table index; equal effective operands from different declarations can hit. More complex lengths/shapes and larger fanouts evaluate normally. Glyph and inline notifications are not memoized.
- `layers/measurements.rs` binds `(local, occupied)` together. Dense/small workspaces use one inline map. At admission a sparse-key workspace can choose an 8-byte versioned binding slot, a 256-entry exact-value table, and **a full dense private fallback** at the already-assigned payload indices. This direct-mapped table is both the index and arena: one probe, no rehash, free-list scan or eviction. A shared ID packs a bucket and generation in 31 bits; last release invalidates it, and exhausted generations retire rather than wrap. Collisions and nonfinite values can always be stored privately. Sharing preserves signed zero. Acquire/release affects only the changed occurrence. No shared ID is read on a scene thread.
- The inline/pool choice compares `key_slots × 20` bytes saved versus `owners × 24 + 256 × 32` extra bytes, not a predicted hit rate. The optional input memo is at most 256 × 72 bytes. Two distinct inputs need not share an input memo entry for their outputs to share storage.

Live first-frame census, outside the timed interval, Linux x86-64:

| Exact clickable wire | 256 rows | 20,000 rows |
|---|---:|---:|
| Occupied / addressable keys | 769 / 2,493 | 60,001 / 194,404 |
| Distinct settled pairs, before **and** after | 126 | 955 |
| Shared bindings / occupied buckets | 702 / 94 | 23,526 / 243 |
| Dense fallback slots reserved, including unused | 1,385 | 108,002 |
| Old two measure maps → bindings + buckets + full fallback (bytes) | 79,808 → 61,384 | 6,220,960 → 4,155,480 |
| Old memo slots + child data → new memo (bytes) | ≥459,980 → 18,432 | ≥35,856,824 → 18,432 |
| Fixed-box shortcuts | 257 | 20,001 |

Map bytes use actual capacities plus slotmap's sentinel. These are disjoint backing arrays, **not** RSS, allocator size classes, or credit savings. The old memo lower bound omits its block map, holes and compaction scratch. Many unique text measurements collide in the optional table; that did not affect dimensions or require a larger grant.

## Draw residency — not draw admission

For unbanded direct root Columns with plain fixed positive child extents and scalar hit topology, switch away from whole-order reuse when `subtree.count × sizeof(Local)` exceeds 4 MiB. This is a conservative **policy switch**, not a byte ceiling, a row-count bound, or an assumption about ink reach. Keep the existing actual ink selection. On leaving a run, path-copy its ordinal boundaries and prune whole hidden branches. Move compiled draw locals into their parent order instead of retaining a second reference in every projection slot. No halo, layout eviction or hit selection change. Cheap orders and unsupported scopes still use the original cache. Old sealed windows remain immutable.

Full 20k sweep stepping by the aperture (176 px), including end and return, **first scene pinned**. Verified the expected attachment ID at every stop. Columns below are issued objects, not total memory. Peak is sampled at issue under the stock lock in test builds, so it includes transient path copies between seals.

| Bank | Whole order on return / sweep peak | Windowed on return / sweep peak | Reserved, unchanged |
|---|---:|---:|---:|
| Command leaves | 60,000 / 60,000 | 36 / 54 | 1,323,035 |
| Glyph-ID leaves | 40,000 / 40,000 | 24 / 36 | 869,764 |
| Glyph-point leaves | 40,000 / 40,000 | 24 / 36 | 869,764 |
| Drawing headers | 60,000 / 60,000 | 36 / 54 | 756,014 |
| Ordinal nodes | 60,014 / 60,038 | 62 / 114 | 864,032 |

The returned first screen was recompiled; both it and the original first screen still own drawings. **Do not size these banks to the observed peak.** A visible long label, greater ink reach, a dense layout, different display, five disjoint pins, or overlap with a prior exhaustive workspace changes the bound. Transitioning an already warm exhaustive scope can leave old projection caches/pinned versions; the current full reservation funds them. Next: prove per-type `DrawDemand` for both ingresses and consuming scale/aperture, price the transition or explicitly replace that workspace. Keep exhaustive admission until then.

## Reproduction and gates

Generate exact public wire on the **normal** build, one VM per run:

```sh
export ERL_FLAGS='+S 4:4' MIX_ENV=test EMERGE_SKIA_BUILD=true
mix compile --force
ROWS=256 ROWS_EXPECT=frame ROWS_PROFILE=stages WIRE_PATH=/tmp/rows256.emrg mix run --no-compile bench/clickable_rows_memory.exs
ROWS=20000 ROWS_PROFILE=stages WIRE_PATH=/tmp/rows20k.emrg mix run --no-compile bench/clickable_rows_memory.exs
cd native/emerge_skia
ROWS_WIRE=/tmp/rows256.emrg cargo test --release profile_retained_measurements -- --ignored --nocapture
```

For **installed** 20k diagnostics only, use the [disposable build and finite limits](clickable-rows-memory.md#v11-installed-profile-disposable-raised-limit-build). Set `ROWS_WIRE=/tmp/rows20k.emrg ROWS_SWEEP=1` for the same Rust diagnostic. `installed_listener_budget_lower_bound` independently checks jumps and local coordinates before its intentionally failing assertion. 20k wire SHA-256 `cde3a89ab951cb771ce800cb068e05e5cda9585438bd967eab1e3f05c8061874`.

Normal-limit public recheck: **256 delivered**, +35.85 MiB RSS peak over renderer start. **20k refused** before workspace construction, +360.10 MiB. In the disposable build, workspace credits remained 3,368,610,408 B; installed Rust listener floor remained **23,340,768 B**. Neither qualifies the public 20k frame or the separate combined <20 MiB listener gate.

Tests cover forced value and memo collisions, signed zero, generation exhaustion/reuse, paying the dense all-unique fallback, wide memo bypass without reading operands, sparse rebind/scale/reorder against exhaustive evaluation, and both ingresses across disjoint evictions. Pin five live windows, edit a long hidden label, return, replay old rasters and hits. The heap interposer also covers first pooled measure and pruned far jumps/return with a pinned reader (zero alloc/realloc/free).

### Cold timing checks

Alternating release test executables in fresh processes, same wire, copying only the census into the tagged baseline. Both builds used the same disposable ceilings; the timed intervals end **before** the census or sweep. Median accept/install and median / nearest-rank p95 first refresh+seal in ms (11 runs per clickable case):

| Wire | Accept/install before → after | Refresh+seal p50 before → after | p95 before → after |
|---|---:|---:|---:|
| 256 clickable | 54.15 → 51.99 | 2.025 → 2.021 | 2.700 → 2.369 |
| 20k clickable | 815.64 → 807.32 | 178.26 → 178.01 | 207.31 → 181.22 |

Non-scrolling controls: generate with `MIX_ENV=test mix run bench/measure_controls.exs /tmp`. `/tmp/measure-unique.emrg` has 2,049 occurrences, 1,024 distinct fixed-size boxes, and 1,246 distinct **output** pairs. `/tmp/measure-small.emrg` has five occurrences and uses inline pairs. In a separate 41-run alternating check, unique refresh+seal p50/p95 went **3.904/8.362 → 3.740/7.243 ms**; small **0.082/0.171 → 0.089/0.167 ms**. Small cold refresh shows a repeatable median increase (~7 µs, >5%) despite bypassing output pooling. Keep it as a regression control; do not infer a general speedup or extend pooling to more layers from these results. These are native refresh times, not public frame delivery or sparse-edit/scroll latency distributions.

Validation: Rust suite **395 passed, 0 failed, 3 opt-in diagnostics ignored**, production Clippy `-D warnings` and formatting passed. The exact-wire pricing diagnostic passed separately. Seed-17 Mix suite **935/974 passed, 21 excluded**, same 39 named failures as the tagged baseline.

Follow-up: [typed draw bank admission and public recheck](draw-bank-admission.md).
