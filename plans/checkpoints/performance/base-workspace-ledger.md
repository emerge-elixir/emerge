# What the live base workspace actually reserves

For the current implementation see [normal-limit delivery with funded base stores](#normal-limit-delivery-with-funded-base-stores). The original audit follows.

**The 20k base charge is 1,484,223,392 bytes. One freshly provisioned workspace requests 554,430,416 bytes of base backing (528.75 MiB).** The difference is 929,792,976 bytes of conservative credit, not a measured saving. Even charging exactly the requested bytes would **not** make this upload fit: with recording included the backing alone is **532.90 MiB**, 20.90 MiB above the 512 MiB single-grant limit. No pricing, capacity or production limit was changed for this audit.

## Where the charge comes from

[`Capacity::provision`](../../../native/emerge_skia/src/tree/wire/publisher.rs) uses units per *capacity dimension*, not a bill of materials. At 80% headroom on the saved public EMRG v11 wire:

| Price term | 20k capacity × unit | Charge, bytes |
|---|---:|---:|
| Addressable keys, with one simple scroll scope | 194,404 × 5,224 | 1,015,566,496 |
| Payload owners | 108,002 × 3,568 | 385,351,136 |
| Glyphs | 520,010 × 160 | 83,201,600 |
| Clip guards, ports, extra commands, flat hits | 4 × 1,024 + 2 × 8,192 + 4 × 1,536 + 8 × 528 | 30,848 |
| Fixed and covered-frame allowance | | 73,312 |
| **Base** | | **1,484,223,392** |

## What the allocator sees

Linux x86-64, release NIF (**not** `cfg(test)`), same 320×176 viewport, five reader slots, unchanged 256/20k public trees. A thread-local meter starts **after** acquiring the workspace grant and ends after boxing the `Tree`, before installing the declaration or doing layout. It counts net live Rust allocation requests (`Layout::size`), including capacity, not element lengths. The table uses **disjoint changes** across the real reserve calls; e.g. expanding a previously allocated sentinel counts only the delta. Reader buffers reserved at these calls are already included. Numbers are bytes.

| Workspace allocation | 256 rows | 20,000 rows |
|---|---:|---:|
| Layout mounts, defaults, grant handle | 932,300 | 71,555,548 |
| Layout ID hash index and touched-key vector | 45,912 | 3,092,256 |
| Layout layers: pass queues, per-key maps, bounds tree, measures, constrained inputs | 2,902,140 | 220,214,720 |
| Text: interned run storage/lookup, glyph and UTF-8 arenas, block/compaction indices | 462,704 | 38,240,952 |
| Flat draw builder, readers and traversal stack | 114,384 | 8,643,744 |
| Scroll visibility map, projection queue and projected slots | 1,644,236 | 127,537,852 |
| Scroll shell, navigation, bands and material index | 110,928 | 7,787,368 |
| Paragraph solutions/sites, float and fragment pool backing | 291,420 | 22,723,664 |
| Image/fit and pose reserves | 7,104 | 7,104 |
| Layout-side wire scratch (`Batch`, not the publisher's edit batch) | 703,408 | 54,617,632 |
| Boxed `Tree` | 9,576 | 9,576 |
| **Base backing requested** | **7,224,112** | **554,430,416** |
| Separately: recording reserve | 1,173,124 | 4,355,086 |
| **Total requested** | **8,397,236** | **558,785,502** |
| Total glibc usable bytes (base / recording) | 7,248,464 / 1,198,896 | 554,533,152 / 4,389,136 |
| **Admission credits** (base / recording) | 18,996,632 / 1,330,520 | 1,484,223,392 / 4,529,666 |

Usable bytes include allocator rounding, not malloc headers, fragmentation, unmapped/free arena capacity or RSS. In this run the reported usable high water was the boxed total (558,922,288 bytes at 20k); an internal moving `realloc` can have additional transient overlap. As a cross-check, a separate gperftools heap-profiler run bracketed the same calls, with release line tables and no Rust meter: **6,146 live allocations / 558,785,502 requested bytes** at 20k, **5,416 / 8,397,236** at 256. The two allocators agreed on requested bytes. Neither run changes the normal-limit refusal into a pass.

### Which terms pay for physical capacity?

* **Key-indexed tables dominate.** The 20k heap stacks show 32 `SecondaryMap::try_set_capacity` buffers, together **2,208 bytes per addressable index** (including slot metadata/alignment), each with one sentinel: **429,246,240 bytes**, 77.4% of base backing. These are parts of the rows above, *not additional bytes*. Largest strides: `ProjectionSlot` 496, `Mount` 368, `Composition` 352, `PaintContext` 168, scroll visibility `Entry` 144, nine queue membership tables 144 combined, text `Run` 80, remaining maps 456 combined. The corresponding key price is 5,224, not a measured stride. At first seal: 60,001 mounts/frames/paint contexts/compositions, 40,000 run entries, 60,000 projected slots occupied but only **18** with `projection.is_some()`. Those slots also carry local drawing state; “18” is **not** a safe key bound.
* **Headroom is real backing here.** On this initial upload the writer reserves for 60,001 new occurrences → 108,002 key capacity. It passes that capacity, not the live count, to `Capacity::for_tree`; `Capacity::grow` applies 80% again → 194,404. The 32 arrays alone split into 132,482,208 bytes at live cardinality, 105,986,208 for the first 48,001 spare indices, 190,775,616 for the next 86,402, and 2,208 for sentinels. The latter 181.94 MiB is a **counterfactual physical reduction**, not permission to index by live length: previously removed keys, generation reuse and staged mounts can make addressable extent larger than occupancy. Retain the writer's proven key extent and separately bound payload owners.
* **Glyph and owner credits are also allowances.** The glyph and byte arrays themselves take `2 × 520,010 × (12 + 4)` = **16,640,320 bytes**, including replacement space, not 83,201,600. The rest of `TextStore::ensure` pays for shared values, lookup, block/hole/compaction indices at owner capacity. After subtracting the 32 key buffers and these two arrays, **108,543,856 bytes** of base remain for owner-dependent and fixed storage together. Do not assign all text-store backing to glyphs or count its indices twice.
* **Several generic reserves are paid even with no consumers of that feature in this declaration.** There are zero paragraph hosts, but `Paragraphs::reserve` provisions solutions/sites, float scratch and block indices. With zero material declarations, scroll guards still trigger the 7,776,200-byte `MaterialIndex.by_owner` buffer. The flat renderer needs only four command slots per builder/reader for this shape, but its traversal stack still requests **8,640,480 bytes**. These aren't recording pages.
* **Two different wire workspaces exist.** `Publisher` validates/stages edits on the writer. `Capacity::provision` also places a fresh `Batch` on the **layout** tree. Of its 54,617,632 bytes, 25,920,480 are 108,002 × 240-byte edits; **9,504,176** are scale-domain scratch. [`Tree::prepare_display`](../../../native/emerge_skia/src/tree/wire/patch.rs) really rebases domains on a scale change, even on a live tree. A domain-only live reserve is worth testing (about **43.02 MiB** non-domain allocation here); do **not** delete the detached validator's batch or let a first scale change allocate on the layout path.

### What this does not establish

The cold grant is for **one** workspace, including builder and reader capacities, not for five complete copies of the tree. Before replacing a workspace, the old live tree and the new provision can coexist; after replacement an old `Scene` pins its grant and referenced immutable buffers, not necessarily every old mutable allocation. Quota policy already limits a single grant to half the account. Do not double this ledger for readers, count a pinned credit as an allocation, or lower a safety bound based on a single cold frame. Writer-side records/attributes/orders, transaction staging, font/resource caches outside this scope, caller/BEAM terms and raster targets are **not** part of the measured base. The 22.26 MiB Rust listener floor includes fields inside these very tables; it is a separate, overlapping gate.

**Recommendation:** first separate writer key extent from occurrence headroom and/or isolate the live scale-domain scratch. Then derive credits from the capacities actually provisioned (including hash/segment-tree rounding and reader/version overlap). Test sparse high keys, all-unique data, new paragraph/material/scale demands, pinned replacement and atomic refusal; remeasure both wires before revising the price. A 929,792,976-byte credit/backing gap for this shape is not a generally safe quota discount.

## Reproduction

Use a disposable copy of **this working tree**, including the untracked pilot files; keep its NIF, Cargo/Mix products and quotas private. The [fixture instructions](measure-pool-pilot.md#reproduction-and-gates) generate the normal-build wires for `cmp`. In the **copy only**, on Linux x86-64/glibc:

```sh
patch -p1 < bench/support/workspace_meter.diff
# Increase only this disposable workspace account (single grant 512 MiB -> 2 GiB).
sed -i 's/workspace: Quota::new(1024 \* MIB/workspace: Quota::new(4 * 1024 * MIB/' native/emerge_skia/src/tree/storage.rs
export ERL_FLAGS='+S 4:4' MIX_ENV=test EMERGE_SKIA_BUILD=true
mix deps.get && mix compile --force
for n in 256 20000; do
  (ulimit -v 10485760; ROWS=$n ROWS_PROFILE=stages ROWS_EXPECT=frame WIRE_PATH="/tmp/probed-$n.emrg" \
    timeout 120 mix run --no-compile bench/clickable_rows_memory.exs) || exit 1
done
sha256sum /tmp/probed-*.emrg
```

Expected SHA-256: 256 `94833929f6df9ab88831487728f0c6fd44bd65a045425059fe26cb36220d13ea`; 20k `cde3a89ab951cb771ce800cb068e05e5cda9585438bd967eab1e3f05c8061874`. Subtract *successive* cumulative marks; e.g. `recording − batch` is the recording reserve in the current probe (`recording − poses and fits` in the historical ledger); subtract it from `boxed workspace` to get base. Per-map marks inside `layers` and `projection` are nested breakdowns. The probe diff installs only measurement points; neither it nor its allocator is linked into the normal build. Discard the copy. The meter's alloc/realloc/free check can run separately: `rustc --edition 2024 --test bench/support/workspace_meter.rs -o /tmp/workspace_meter_test && /tmp/workspace_meter_test`.

Validation on the normal build: 256 public upload delivered; direct submission of the saved 20k wire again refused with `live transaction exceeds storage limit`. Rust: 398 passed, three ignored; Clippy clean. Mix (`--seed 17`): 935/974 passed, the same 39 named baseline failures. The standalone meter test passed; the disposable build was removed.

## After applying key headroom once

Live admission now carries the already-reserved writer key extent **separately** from dimensions that need payload headroom. New attachments use the writer's actual SlotMap capacity after it has reserved for accepted **plus staged** mounts; unchanged keys keep their accepted extent, even if a failed draft enlarged the writer's allocator. Key-room growth alone can replace the workspace. An unrelated rebuild while only high, sparse keys survive does not shrink the extent to the live count. No ID compaction, change to detached admission, per-unit discount, or quota increase in production.

Same checked wires and [allocator probe](#reproduction), before → after, bytes unless noted:

| Live cold workspace | 256 rows | 20,000 rows |
|---|---:|---:|
| Addressable key slots | 2,493 → 1,385 | 194,404 → 108,002 |
| Payload owners, unchanged | 1,385 | 108,002 |
| Base requested backing | 7,224,112 → 4,763,936 | 554,430,416 → **363,214,620** |
| Total requested incl. recordings | 8,397,236 → 5,937,060 | 558,785,502 → **367,569,706** |
| Total glibc usable | 8,447,360 → 5,979,136 | 558,922,288 → 367,675,872 |
| Base workspace credits | 18,996,632 → 13,208,440 | 1,484,223,392 → **1,032,859,344** |
| Recording credits, unchanged | 1,330,520 | 4,529,666 |

The 20k saving is **191,215,796 bytes (182.36 MiB) of capacity**, not process RSS. Of that, 190,775,616 bytes follow from the smaller key extent at the old strides. The other 440,180 bytes come from the measure store: with `keys == owners`, one inline pair is cheaper than versioned bindings plus 108,002 private fallback pairs and a bucket table. The first frame still has 955 distinct settled pairs (126 for 256). Real sparse disjoint remounts still exercise shared bindings; the allocation interposer covers the first measure, jumps and return with a pinned reader on that path.

**Release gates:** the normal 256 public upload delivered (+12.22 MiB RSS peak over started); the normal 20k public upload still refused before workspace construction (+353.50 MiB). Its measured cold backing now fits in 512 MiB, but its grant is **989.33 MiB** and this measurement is not a general price proof. In the disposable build, the installed listener diagnostic verified the far jump, return and local coordinates. Its Rust-only floor fell from 23,340,768 to **12,972,528 bytes (12.37 MiB)**: `108,002 × (96 + 24) + 12,288`. The diagnostic now returns successfully; this necessary check **does not establish the combined Elixir/Rust peak**. The stepped first-frame-pinned sweep still peaked at 54 command leaves, 36 leaves in each glyph bank, 54 drawing headers and 114 ordinal nodes at 20k.

In two fresh, unmetered **raised-limit** VMs the public 20k frames delivered at 645.95 and 618.20 MiB RSS (previously 662.20 and 658.96); the retained caller run was 696.87 MiB at frame and 696.41 MiB after GC with 20,000 routes. The reduction in reserved key capacity need not lower RSS by the same amount: many spare slots had not been touched. No raised-limit result counts as normal delivery.

**Timing control:** same-wire fresh release processes alternating the two grow policies, with census outside timing. An initial unpinned 21-pair run had noisy tails (e.g. all-unique refresh/seal p95 3.67 → 6.14 ms). Repeated with both processes on the same CPU (`taskset`, 41 pairs per wire); the tail increase did not reproduce. Numbers below are native times, not public frame latency.

| Wire | Accept/install median, ms | Refresh/seal p50 / p95, ms |
|---|---:|---:|
| 256 rows | 30.50 → 30.68 | 1.683 / 1.809 → 1.683 / 1.755 |
| 20k rows | 122.81 → 123.70 | 156.49 / 161.30 → 157.28 / 161.33 |
| Small non-scrolling | 29.35 → 29.30 | 0.103 / 0.117 → 0.103 / 0.121 |
| Wide all-unique | 32.32 → 32.27 | 3.293 / 3.497 → 3.246 / 3.587 |

Validation: 400 Rust tests passed, three ignored; exact-wire pricing, Clippy and formatting passed. Mix `--seed 17` matched the same 39 baseline failures by name. Next: isolate the live scale-domain scratch or derive tested per-store prices; do not lower admission by a flat 182 MiB.

## Shadow base price by store

`wire/publisher/base.rs::BaseRoom` now drives the **actual fresh live reservations** and a diagnostic-only price at the grant boundary. It consumes already padded extents; it does not walk occurrences or allocate to price a declaration. The flat builder and its five reader banks reserve the same arrays the price sees, including the four-command window shell or the exhaustive path. The whole-order envelope is still available for recording admission. The old base charge is still the one passed to `quota.reserve`; no production policy switch, new allowance, reader reduction or listener-budget claim.

These are release-NIF bytes, with `cfg(test)` **off**. Same public EMRG hashes as above, plus the small and wide all-unique non-scrolling controls from `bench/measure_controls.exs`. Actuals are from a disposable glibc probe; only its workspace ceiling was raised so the refused upload could be measured. A bank is counted once per workspace; a replacement gets its own grant and a pinned old scene keeps the old grant. This is not a measurement of both grants' coincident physical footprint.

| Wire | Existing base credit | Shadow cold base | Requested base (meter) | Separate recording credit |
|---|---:|---:|---:|---:|
| 256 clickable rows | 13,208,440 | 4,816,012 | 4,763,936 | 1,330,520 |
| 20k clickable rows | 1,032,859,344 | **363,266,696** | **363,214,620** | **4,529,666** |
| Small, five occurrences | 146,608 | 117,508 | 66,912 | 0 |
| Wide all-unique, 2,049 occurrences | 30,681,328 | 16,788,468 | 16,737,872 | 0 |

**20k shadow breakdown:** layout layers 126,807,056 (including depth queues, rounded payload bounds tree, constrained and measure stores); projection/scroll 70,858,908; layout-side validator/domain batch 54,617,608; mounts, ID index and touched keys 42,837,472; text/UTF-8 pools, handles and lookup 38,241,072; paragraphs, fragments and float scratch 16,848,420; flat frame banks and traversal 8,662,728; flat auxiliaries including the material index 4,320,120; image subscriptions 0. The remaining **73,312** is the existing fixed allowance for shells, sentinels, boxed tree and grant, not a measured store. Hash bins/control padding, SlotMap versions, alignment, minimum growth, and rounded/sentinel capacities are priced separately from payload cardinality. The sparse measurement price includes all private fallbacks; there is no credit for a predicted memo hit.

The 20k difference from requested base is **+52,076 B**. But glibc *usable base* was **363,286,816 B**, **20,120 B above** the shadow price, even before generalizing to other allocators or moving reallocations. Total requested including recording stayed **367,569,706 B**: this change improved accounting, not physical capacity. Shadow base plus existing recording credit would be **367,796,362 B (350.76 MiB)**, versus the actual grant request of **989.33 MiB**. Do not spend the difference yet. Qualify per-allocation slack and transient overlap, hash turnover, rebased scale domains and first feature transitions (including sparse keys and pinned old readers) before enforcing a price. Keep the separately conservative recording envelope until its overlap terms, including shell markers, are reconciled.

**Reproduce without installing or raising limits:** from `native/emerge_skia` run `ROWS_BASE_PRICE=1 ROWS_WIRE=/tmp/v11-profile.emrg cargo test profile_base_workspace_wire -- --ignored --nocapture`. Use `/tmp/measure-256.emrg`, `measure-small.emrg` or `measure-unique.emrg` for the controls. Unit-test prices include test trace slots and enlarged paragraph solutions; do **not** quote those as release prices. To reproduce the release table, use the [disposable meter instructions](#reproduction), add `bench-diagnostics` to the NIF's Cargo features **only in that copy** (`features: @cargo_features ++ ["bench-diagnostics"]` in `lib/emerge_skia/native.ex`) and export `ROWS_BASE_PRICE=1` before running the fixtures. Read the base as `boxed workspace − (recording − batch)` in corresponding byte columns. No meter is linked in an ordinary build, and the shadow reporter is absent from production artifacts.

**Validation:** on the ordinary public path, 256 delivered and 20k was still refused before workspace construction. Rust: 404 passed, four ignored; exact-wire diagnostics for all four inputs; default/diagnostic library Clippy clean. The new tests check actual adjacent SlotMap/SecondaryMap strides and allocated capacities, hash rounding boundaries, optional flat banks and sparse key vs owner extents. Mix `--seed 17`: same 39 baseline failures by name. No claim about steady-state latency from these metered runs.

## Normal-limit delivery with funded base stores

**The unchanged public 20k upload now delivers on x86-64 Linux/glibc: 486,973,440 B base + 4,529,666 B recording = 491,503,106 B (468.73 MiB).** That leaves 43.27 MiB on the normal 512 MiB single-grant limit. No quota, headroom, viewport, reader count, wire, child or callback changed. This is a workspace delivery result, **not** a 512 MiB process-RSS result and **not** the combined listener result.

* **What gets the price:** the ordinary, bounded-draw root scroll Column already certified by `window_draw_demand`. The funded path excludes historical scroll-callback echo storage and retained capacities for words, images, materials, groups, poses, escaping/mounted edges, tab stops, complex hit ordinals and multiple-port instance tables. Other shapes/hosts keep the previous base charge. Writer totals remember whether an accepted declaration could emit scroll callbacks; a refused draft does not advance that history. Do not lose that fact when a port disables callbacks: a replacement can inherit its scroll state. Crossing the price boundary obtains a new workspace and grant before publication, even if the dimensions otherwise fit. A pinned scene owns its previous grant; two workspaces are not two copies charged to one grant.
* **What the charge covers:** the same base reservation plan prices each backing allocation separately: slot stride, sentinel, min capacity, rounded hash bins/controls, entire private measurement fallback when used, traversal and domain stacks, text generation overlap, frame builder and five reader banks. A nonempty funded buffer pays `(bytes + 64).next_power_of_two()`, minimum one 4 KiB page on this host. This pays for header/alignment and page/size-class rounding, not just the preceding cold measurement. Separate draw/hit plane and clip arrays round separately. The fixed shell/sentinel allowance rounds too. This is a credit policy for storage; it doesn't bound an arbitrary allocator's retained arenas, shared font caches or RSS. New base arrays grow from empty vectors or sentinel maps, not by reallocating installed populated arrays. The existing grant-growth path still pays recording aperture increases before exposing new geometry.
* **What changed physically:** a live layout tree receives validated publications; its local `Batch` needs the four domain buffers to rebase display scale, **not** a second validator's hash heads, edits, orders, undo or removal stacks. Writer and detached proofs still reserve those. Old measured runs plus all new runs fit the two admitted glyph generations, independent of display scale; only detached admission needs the incremental context-peak reserve on rebase. Qualified live ID maps reserve twice the owner extent so tombstone turnover can rehash in place. At 20k, dropping the non-domain scratch saves 45,113,408 B, and the larger ID hash costs 2,228,224 B: **net 42,885,184 B (40.90 MiB) less backing**. The all-unique non-scrolling control also loses the redundant batch, but receives no credit discount.

Release-NIF probe in a disposable copy using **normal limits**, unchanged wire hashes:

| Wire | Cold base estimate | Requested base | Charged base | Recording credits | Total requested incl. recordings |
|---|---:|---:|---:|---:|---:|
| 256 clickable rows | 4,269,324 | 4,217,272 | 6,168,576 | 1,330,520 | 5,390,396 |
| 20k clickable rows | 320,381,488 | 320,329,436 | 486,973,440 | 4,529,666 | 324,684,522 |
| Small, five occurrences | 113,668 | 63,096 | 146,608 | 0 | 63,096 |
| Wide all-unique | 15,250,548 | 15,199,976 | 30,681,328 | 0 | 15,199,976 |

20k glibc usable base was 320,389,712 B, total usable 324,778,944 B. The funded base exceeds measured usable base by 166,583,728 B; the difference is **not** allocated memory. On fresh unmetered normal VMs the public 256 delivered at 152.27 MiB RSS, and 20k delivered at 692.09 and 728.11 MiB (+555.45/+592.18 over start). Holding the caller's accepted state: 700.14 MiB at frame, 689.57 after GC, 20,000 routes, 50,015,688 sharing-aware term bytes. These RSS samples include more than the workspace.

The exact-wire native verifier checks first/last/first hits (IDs 2/59,999/2, local y 5/27/5) and return pixels with the first frame pinned. The 176-pixel stepped sweep still peaked at 54 command leaves, 36 leaves for each glyph bank, 54 headers and 114 ordinal nodes. The original partial Rust floor was 12,972,528 B. The subsequent [coincident combined check](clickable-rows-memory.md#normal-limit-combined-listener-check) established **failure at that checkpoint** at ≥20.31 MiB. The [port-owned composition result](../../port-owned-hit-composition.md#measured-checkpoint) supersedes both the grant and listener figures.

### Reproduce this checkpoint

```sh
export ERL_FLAGS='+S 4:4' MIX_ENV=test EMERGE_SKIA_BUILD=true ROWS_EXPECT=frame
mix compile --force
for n in 256 20000; do ROWS=$n mix run --no-compile bench/clickable_rows_memory.exs; done
ROWS=20000 ROWS_PROFILE=retained mix run --no-compile bench/clickable_rows_memory.exs
ROWS=20000 ROWS_PROFILE=stages WIRE_PATH=/tmp/rows.emrg mix run --no-compile bench/clickable_rows_memory.exs
(cd native/emerge_skia; export ROWS_WIRE=/tmp/rows.emrg ROWS_BASE_PRICE=1
 cargo test --release installed_listener_budget_lower_bound -- --ignored --nocapture &&
 ROWS_SWEEP=1 cargo test --release profile_retained_measurements -- --ignored --nocapture)
```

For release allocation/price columns use the probe instructions above, adding `bench-diagnostics` **only to the copy**, but **omit the quota-changing `sed`**. The `batch` mark now ends the display-only reserve. `cfg(test)` prices are higher because test-only trace and paragraph fields are funded; use the release NIF for the public price. `ROWS_EXPECT=refusal` is available for historical negative split-wire controls.

**Runtime:** same-wire fresh release processes, alternating order, both arms pinned to CPU 4. Control restored the previous full layout `Batch`, single-extent ID hash and legacy charge (raised workspace ceiling **only in the disposable 20k timing control**). Candidate used production limits. Times are native milliseconds, not end-to-end BEAM latency. The 20k/unique results are 31 pairs, the small/256 results below are 101 pairs with the same executable toggling the reservation policy on the writer.

| Wire | Accept/install median, control → candidate | First refresh/seal p50 / p95, control → candidate |
|---|---:|---:|
| 256 | 45.41 → 45.37 | 2.362 / 2.482 → 2.369 / 2.550 |
| 20k | 173.84 → 173.34 | 203.95 / 211.87 → 207.54 / 215.04 |
| Small | 43.47 → 43.54 | 0.116 / 0.138 → 0.118 / 0.136 |
| Wide all-unique | 48.32 → 48.14 | 4.790 / 5.070 → 4.858 / 4.998 |

Investigated the tails rather than counting a noisy sample as a speedup/regression: initial separate binaries had 256 p95 2.51 → 2.74 ms and small p95 0.135 → 0.172 ms. A 101-pair separate-build repeat still had 256 p95 +6% and small p50 +7 µs. The same-binary 101-pair control did **not** reproduce a >5% regression. No refresh speedup is claimed; this change buys admission and reduces physical backing.

**Checks:** 408 Rust tests passed, four opt-in diagnostics ignored in the default suite. Tests include normal/limited first material, paragraph and emitting-port transitions, rejection without publishing a draft, a pinned third-generation BUSY/release/retry, and a heap-interposed first live domain rebase, ID turnover and fitting sparse-window scroll. The exact-wire pricing, installed verifier and release sweep also passed. Mix `--seed 17`: 935/974 passed (21 excluded), the same 39 failures by name as the baseline. Clippy and formatting passed.
