# Baseline: uploading 20,000 clickable rows

**425.10 and 453.06 MiB peak process RSS in the original two runs. Neither installed a list.** This is the first hit-storage checkpoint (88-byte packed hits; no production row-run compression), not the older [Field Notes profile](field-notes-memory.md).

Keep the [fixture](../../../bench/clickable_rows_memory.exs) fixed: a 320 × 176 vertical scroll port, 20,000 keyed 320 × 32 rows, one `on_click({:note, i})` per row, and two passive Text children (`"Note #{i}"`, `"label"`). That's 60,001 elements. Use the public `upload_tree` path with raster headless output and 80% tree headroom. The 256-row control changes only the count.

| Rows / run | Started RSS | Built RSS | RSS after submission | Peak RSS | Peak − started RSS | Outcome |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| 256 control | 124.06 | 124.66 | 183.18 | 183.18 | 59.12 | Frame received |
| 20k A | 119.42 | 171.14 | 431.90 | 453.06 | 333.64 | Storage refusal |
| 20k B | 115.13 | 165.89 | 396.60 | 425.10 | 309.97 | Storage refusal |

All numbers are MiB. `VmRSS` and `VmHWM` come from `/proc/self/status` inside each fresh BEAM process before renderer shutdown. They include the VM, declaration, encoder, native writer and allocator effects. The 20k result was `renderer_upload failed: live transaction exceeds storage limit`; it is **not** installed RSS or the size of the hit bank. In a repeat with the repository script the control delivered a frame and the 20k peaks were 442.04 and 509.08 MiB, again refused. Do not select the lowest run as the baseline.

## Reproduce (Linux x86-64)

From the repository root, using Elixir 1.20.2 / OTP 29 and the working-tree NIF:

```sh
mix deps.get
ERL_FLAGS='+S 4:4' MIX_ENV=test EMERGE_SKIA_BUILD=true mix compile --force
for rows in 256 20000 20000; do
  ERL_FLAGS='+S 4:4' MIX_ENV=test ROWS=$rows mix run --no-compile bench/clickable_rows_memory.exs
done
```

## Target: less than 20 MiB for event listeners

Budget Elixir callback bindings/routes and Rust hit detection/dispatch storage, **not** whole-process RSS. Count shared storage once; distinguish retained state, peak listener-specific scratch, and reserved but unused capacity. Verify that clicks still resolve to the right row after a jump and return. Keep the historical RSS figures below as upload diagnostics only; neither a storage refusal nor a packed entry count measures listener RAM.

**Elixir baseline:** `ERL_FLAGS='+S 4:4' MIX_ENV=test ROWS_PROFILE=listeners mix run --no-compile bench/clickable_rows_memory.exs` compares the same keyed rows with and without `:on_click`. The sharing-aware candidate `DiffState` heap is 51,460,424 vs 47,880,104 bytes: **3.41 MiB more for 20,000 listeners** (179 bytes/row). The registry alone is 3,260,352 bytes (3.11 MiB); it overlaps the state measurement. The wire grows by 40,000 bytes. These figures are for a candidate, not installed epochs or peak transient memory.

**Before contributor-based reservation:** no installed 20k hit bank was measured. Independently of callback count, [`reserve_for`](../../../native/emerge_skia/src/tree/paint.rs) budgeted at least one `Hit` per padded owner per flat buffer. For 60,001 elements and 80% headroom, that is at least 108,002 × 88 bytes × (one builder + five live readers) = **54.38 MiB of planned hit capacity**, before local recordings, clips or bindings. This is a lower bound from the storage layout, not RSS charged by the rejected upload. An on/off subtraction alone misses this listener subsystem cost because the current reservation is present in both arms.

## Flat point-coverage slice

Same script and source-built NIF after the [flat-sibling culling change](../../hit-region-matching.md#cull-before-creating-point-listeners), one fresh VM per row count. The control delivered a frame (176.38 MiB peak, 56.44 MiB above start). The 20k run was refused before paint packing (501.92 MiB peak, 374.99 MiB above start). These are not measurements of installed 20k RAM. No demonstrated upload RAM improvement or change to the target.

## What the 374.99 MiB peak contains

In that **specific public upload** the process started at 126.93 MiB RSS, reached 174.88 MiB after building the tree, and was at 497.32 MiB after refusal, with a 501.92 MiB high-water mark. Thus **47.95 MiB** was already resident above start at `tree built`; **327.04 MiB** is the distance from that snapshot to the eventual peak. Only 4.60 MiB separated the peak from post-refusal RSS. Those checkpoints alone cannot divide the 327.04 between encoder and writer, or identify who still owns the resident pages.

### Same fixture, split at the producer/native boundary

Two fresh diagnostic VMs ran the first-mount `:assigned` path in [DiffState](../../../lib/emerge/engine/diff_state.ex): `Reconcile.update` → `Patch.encode` → the ordinary `Native.submit_revision`. The candidate VDOM, assigned tree and event registry remained live across submission. No forced GC. Each pair below is **current RSS / process high-water mark**, in MiB; rows are successive checkpoints, not additive allocations.

| After | Run A | Run B |
| --- | ---: | ---: |
| Renderer started | 124.00 / 124.00 | 130.18 / 130.18 |
| Constructing 60,001 elements | 171.77 / 173.85 | 177.25 / 179.14 |
| Reconciliation, indexes, routes, assigned tree and patch terms | 358.80 / 411.64 | 389.75 / 421.63 |
| Encoding final EMRG binary | 375.21 / 411.64 | 382.54 / 421.63 |
| Native storage refusal | 423.03 / 428.45 | 428.41 / 433.18 |

Reconciliation advanced the high-water mark by **237.79 / 242.49 MiB**, before any submission. Encoding produced **2,528,961 bytes (2.41 MiB)**, without exceeding that earlier peak. Native submission raised current RSS by **47.82 / 45.87 MiB**; it added only **16.81 / 11.55 MiB** to the earlier high-water mark. The two complete incremental peaks were 304.45 / 303.00 MiB, *not* exact component measurements of the original 374.99. Allocator state, GC and measurement boundaries affect peaks.

**What lives in the producer?** A separate VM measured BEAM heap words with `:erts_debug.size_shared/1` on progressively larger groups of outputs, charging shared terms only on their first appearance. Marginal MiB, in attribution order: authored tree **12.66**, assigned copy **5.95**, VNodes **12.97**, ID and key maps **3.30**, 20k callback routes **1.28**, own/branch/ancestry label tables **18.87**, patch terms **5.04**. Together **60.06 MiB**, excluding the wire. These are term sizes, not standalone costs or RSS. In particular VNodes/attrs already paid for shared event data before the routes were counted.

A separate allocator diagnostic shows why live terms understate the working peak: BEAM `eheap_alloc`, instance 0, single-block carriers, went from a **39.77 MiB** lifetime maximum at `tree built` to **233.62 MiB** during reconciliation, then had only **97.21 MiB** of current blocks when `Reconcile.update` returned. This is allocator-requested heap space (including transient space), not 233.62 MiB of live VNodes or an amount to add to RSS. These measurements do not split the transient bytes exactly between GC, temporary terms and allocator reuse.

**Native-only control:** loading the same wire from a file in two fresh VMs, with no fixture tree or reconciliation in those processes, gave 124.46 → 172.31 MiB RSS (177.22 peak) and 117.38 → 164.87 MiB (169.79 peak), from wire-ready to refusal. That's **52.76 / 52.41 MiB peak above wire-ready** for the submission path, not a pure Rust heap measurement. The [writer](../../../native/emerge_skia/src/tree/wire/publisher.rs) streams and validates the edit batch, reserves occurrence slots/ID capacity, then checks the proposed workspace. That check precedes layout/paint workspace construction. **No 20k spatial hit list, render frame, or scroll recording was built.**

Reproduce the diagnostic arms after the baseline compile (default `ROWS_PROFILE=upload` remains the unsplit control):

```sh
export ERL_FLAGS='+S 4:4' MIX_ENV=test ROWS=20000
wire_dir=$(mktemp -d)
for profile in stages stages wire wire terms; do
  ROWS_PROFILE=$profile WIRE_PATH="$wire_dir/rows.emrg" mix run --no-compile bench/clickable_rows_memory.exs
done
ROWS_PROFILE=stages ROWS_ALLOCATOR=1 mix run --no-compile bench/clickable_rows_memory.exs
rm -r "$wire_dir"
```

## Contributor-based Rust reservation

On the exact 2,528,961-byte public wire, the new topology proof at default headroom prices **4,224 bytes of flat hit items** (8 slots × 88 bytes × 6 buffers), versus at least 54.38 MiB before. Local hit-item scratch is **352 bytes**. Frozen hit headers, generic hit pages, standalone bindings and hit ordinal nodes have **zero** demand on this order. The remaining selected-member page bank is **17,348,472 bytes (16.54 MiB) of admission credits**, including whole-page rounding, forks and versions. Do not equate any of these with measured RSS or total listener cost. Clip/plane tables, mutable projection state, shared order/bindings, capture and actual Elixir epochs are not included in the item figure.

On the 256-row native control, five pinned disjoint selections held **five member leaves, no member forks**, of 135 leaves / 126 forks provisioned live. The flat bank stayed at 8 entries per buffer. The public 256-row control delivered a frame (34.82 and 35.27 MiB peak process RSS above start); 20k was still refused before workspace construction (396.90 and 375.82 MiB above start). No installed 20k memory result. The next listener-specific issue is funding the largest mandatory **hit** window without assuming that all paint-selected rows fit seven slots.

Reproduce the accounting independently of delivery (from the repo root, after compiling the test NIF):

```sh
wire_dir=$(mktemp -d)
ERL_FLAGS='+S 4:4' MIX_ENV=test ROWS=20000 ROWS_PROFILE=stages WIRE_PATH="$wire_dir/rows.emrg" \
  mix run --no-compile bench/clickable_rows_memory.exs
(cd native/emerge_skia && ROWS_WIRE="$wire_dir/rows.emrg" cargo test --release price_clickable_rows_wire -- --ignored --nocapture)
(cd native/emerge_skia && cargo test --release hit_reservation -- --nocapture)
rm -r "$wire_dir"
```

## Temporary workspace-limit experiment (not a default-limit pass)

In an isolated x86-64 Linux test build, increased **only** the `Storage::new` workspace account from 1 to 12 GiB (so its single grant goes from 512 MiB to 6 GiB) and the separate `paint/recording/admission.rs` recording ceiling from 1 to 4 GiB. Kept checked arithmetic, document/media limits, five readers, 80% headroom and the original public benchmark. No production override. The test process had a 10 GiB virtual-address limit and a 120 s timeout.

| Public upload | Renderer-start RSS | Peak RSS through frame | Peak above start | Outcome |
| --- | ---: | ---: | ---: | --- |
| 256 rows, raised limits | 127.78 MiB | 163.12 MiB | 35.34 MiB | frame |
| 20k rows, raised limits | 120.14 MiB | 2,603.46 MiB | 2,483.32 MiB | frame |
| 20k rows, normal NIF rechecked | 130.64 MiB | 506.88 MiB | 376.23 MiB | refused |

The 20k workspace request was **3,459,085,128 bytes (3.22 GiB) of credits**: 1,527,769,888 base plus 1,931,315,240 recording. Neither number is listener-only memory. In a separate public routing run, clicked the first row at (5,5), wheeled to the end and clicked row 20,000 at (5,171), then wheeled back and clicked row 1 again. Installed click IDs matched the assigned row IDs (2 → 59,999 → 2); local y was 5 → 27 → 5. The end raster differed and the return raster matched the initial pixels exactly.

A separate native install of the benchmark wire held five frames at disjoint offsets and checked their row IDs. The six flat buffers stayed at eight item slots each. The packed member bank issued **5 / 10,134 leaves and 0 / 10,125 forks**; no generic hit headers or hit pages were reserved. This confirms the small selected output and large unused reservation at 20k; it does not establish a combined <20 MiB listener peak.

To repeat the delivery measurement, use a **disposable source/build copy**, not the NIF used by a running app. Apply the two finite ceiling changes above in that copy, run the source-build command at the top of this checkpoint, then run `ROWS=20000` with `ROWS_PROFILE=upload` in a fresh VM. Keep an external resource limit and allow several GiB of available RAM. Discard the build afterward; the ordinary NIF and its limits were unchanged in this experiment.

## Installed listener budget: FAIL

**After viewport-aware reservation: the installed Rust floor is 23,340,768 bytes (22.26 MiB).** The target is <20,971,520 bytes for Rust **and** Elixir. This is measured backing at one sealed frame, not an RSS estimate. The two stores targeted by the previous implementation now contribute only 12,288 bytes to this floor.

| Disjoint listener-owned backing on the installed public 20k wire | Bytes |
| --- | ---: |
| Mutable hit `Local` records: zero addressable slots on the packed path (omit sentinel) | 0 |
| Free member leaf payload: eight idle 32-member buffers; omit the issued leaf | 12,288 |
| `Composition.hit`, `ports[1]` and `own_epoch[1]`: 194,404 slots × 96 B | 18,662,784 |
| Inline `HitTopology` in the layout mount map only: 194,404 slots × 24 B | 4,665,696 |
| **Measured lower bound** | **23,340,768** |

The same 320×176 viewport reserves **nine member leaves and zero forks**, at both 256 and 20,000 rows. The declaration proof bounds a visible window at seven members before headroom. Headroom, page rounding, five readers and replacement overlap are included in **14,472 bytes of page credits**, down from 17,348,472. Credits are not added to the backing total. Direct rows use settled geometry instead of a five-screen mutable listener cache. Other layouts keep conservative bounds.

The opt-in test used the unchanged public wire and the disposable raised-limit build below. The end hit (ID 59,999, local y 27) and return (ID 2, local y 5) matched with the first frame still pinned. The threshold failed **after** those checks. This floor omits hit reach, writer/record copies, issued leaves, frame buffers, compiler scratch, and Elixir. Do not compare it as a total against the previous two-store floor: it includes newly measured, disjoint stores. The largest verified remaining cost is per-key composition state.

Normal-limit recheck: the public 256-row control delivered a frame (33.19 MiB RSS peak above renderer start); the 20k upload was refused before workspace construction (378.71 MiB above start). Neither RSS number enters the listener budget. `cargo test`: 387 passed, two opt-in diagnostics ignored; exact-wire pricing passed separately. Production Clippy passed. `mix test --seed 17`: 932/971 passed, 21 excluded, the same 39 failure names as the prior baseline.

### Prior two-store measurement (before viewport-aware reservation)

**Rust alone has at least 59,110,784 bytes (56.37 MiB) of simultaneous listener backing at the first sealed frame**, against a strict combined budget of 20,971,520 bytes. This is a lower bound on reserved backing, **not** RSS, admission credits, or an estimate of all live listener objects. A later peak cannot turn this failure into a pass.

The [test-only verifier](../../../native/emerge_skia/src/tree/tests/scrolling/hit_storage.rs) installed freshly generated public fixture wire with the two temporary ceilings above (live publisher, five reader slots, 80% headroom), checked 60,001 attached elements and the first row's hit ID, and sampled two disjoint stores before dropping the frame:

| Listener-only component | Basis on x86-64 | Bytes |
| --- | --- | ---: |
| Hit-side inline cache in the projection map | 194,404 addressable slots × 224 bytes for `ProjectionSlot.saved[1]` only | 43,546,496 |
| Free member leaf payload buffers | Sum of actual `Vec<Member>::capacity() × size_of::<Member>()` over the free list | 15,564,288 |
| **Lower bound** | | **59,110,784** |

The projection map also serves drawing; the calculation excludes the draw-side `saved[0]`, the rest of each slot, the sentinel and all pointees. Even charging the hit field **only for the 60,000 occupied slots**, not spare map capacity, gives **27.66 MiB** together with the idle member buffers. No issued leaf, fork, Arc header, allocator overhead, flat buffer, scratch or BEAM state is needed to cross the threshold. The separate Elixir on/off candidate-state measurement repeated at **3.41 MiB**; it is not an installed peak and was not added to this floor.

To rerun, generate `rows.emrg` with the `ROWS_PROFILE=stages WIRE_PATH=...` command under “Contributor-based Rust reservation” using the **normal** NIF. Then, from `native/emerge_skia` in the **disposable raised-limit source copy**, run:

```sh
(ulimit -c 0; ulimit -v 10485760; ROWS_WIRE=/absolute/path/to/rows.emrg \
  cargo test --release installed_listener_budget_lower_bound -- --ignored --nocapture)
```

The opt-in test now includes the hit-only composition and layout fields listed above and still fails the budget assertion **after sealing**. If a future change brings this partial floor below budget, full accounting will still be needed to claim a pass. Default renderer limits have not changed.

## Attribute-table retest

The [v11 checkpoint](../../shared-element-attributes.md#implemented-table-first-declarations) records exact wire and staged definition counts. The 256-row control still delivered, and 20k still refused at normal limits. Declaration deduplication is not a reduction in hit-only backing; this normal-limit retest did not measure installed backing. See the raised-limit profile below.

### V11 installed profile (disposable raised-limit build)

**The public 20k fixture delivered a frame in both runs.** Same tree, 80% headroom, five readers and raster output. Used the two finite ceiling changes described under “Temporary workspace-limit experiment” in a separate source/build directory. Kept the 10 GiB process virtual-address cap and 120 s timeout. Each row is a fresh BEAM; these are process-wide MiB from `/proc/self/status`, not allocations owned by attributes or listeners.

| Public upload | Renderer start | Tree built | RSS at frame | Peak above start through frame |
| --- | ---: | ---: | ---: | ---: |
| 256 control | 141.01 | 141.71 | 174.62 | 33.61 |
| 20k A | 133.86 | 177.00 | 2,436.04 | 2,302.18 |
| 20k B | 133.27 | 175.59 | 2,467.80 | 2,334.53 |

The earlier raised-limit public run peaked **2,483.32 MiB above start**. Today's increments are 149–181 MiB lower, but other storage changes and variation between VMs prevent attributing that difference to the attribute table. With the **normal NIF** the public 20k control still refused (384.54 MiB peak above start, no frame).

**Retaining the result:** in a separate public run holding both the accepted `DiffState` and assigned tree, RSS was 2,486.14 MiB at frame delivery and 2,486.15 MiB after collecting the caller, before renderer shutdown (135.16 MiB start). The result had **20,000 routes** and **50,019,624 sharing-aware BEAM term bytes**. The term walk was after the RSS samples. Collecting one BEAM process does not trim all allocators or isolate native memory.

**Where the peak appears:** a `stages` run (current RSS, MiB) went 138.76 start → 178.03 tree built → 382.60 reconciled → 400.22 encoded → 2,278.50 native accepted → 2,391.77 at frame. In separate wire-only VMs, with no authored tree, reconciliation or callback map, peak through frame minus *wire-ready* RSS was **1,993.84 / 1,994.71 MiB for v11**, versus **2,014.41 / 2,035.42 MiB for v10**, alternating runs on the same raised-limit NIF. The v10 control was byte-identical to re-encoding the decoded v11 fixture in legacy format. These are not measurements of the Rust allocator in isolation.

**Installed native declaration storage:** the opt-in verifier below inspects the accepted version after sealing. It counts distinct block pointers, not occurrence references. `Block` is 568 bytes including its decoded `Attrs`; the raw `Box<[u8]>` payload is separate. No per-block Arc header or allocator overhead is included.

| Same code, same public tree | V10 inline | V11 table |
| --- | ---: | ---: |
| Wire bytes | 2,528,961 | 1,949,014 |
| Occurrences / distinct installed blocks | 60,001 / 60,001 | 60,001 / 20,003 |
| Unique raw payload (bytes) | 968,918 | 288,952 |
| Block objects + raw payload | 33.43 MiB | **11.11 MiB** |
| Document credits (current / peak) | 57.60 / 125.93 MiB | 33.45 / 78.04 MiB |

Sharing removed **23,398,830 bytes (22.31 MiB)** from these installed declaration stores. This is not a listener saving. Both ingresses requested **3,368,610,408 workspace credit bytes**, including 1,484,223,392 base and 1,884,387,016 recording. Credits are admission prices, not RSS; don't add them to object backing.

**Largest measured backing at the first sealed frame:** the following *disjoint* parts of the recording pools alone total **1,436,966,112 bytes (1.34 GiB)**. Both wires yielded the same counts. For leaf buffers, count only the allocated payload capacity in the free list. For headers/nodes count only `capacity × sizeof(object)`, excluding Arc headers, free-list storage, allocator overhead and pointees. This is a lower bound on recording backing, not a component-by-component RSS decomposition.

| Pool | Issued / reserved | Counted backing (MiB) |
| --- | ---: | ---: |
| Draw-command leaves | 18 / 1,323,035 | 686.38 idle |
| Glyph-ID leaves | 12 / 869,764 | 53.09 idle |
| Glyph-position leaves | 12 / 869,764 | 212.34 idle |
| Drawing headers | 18 / 756,014 | 207.65 |
| Ordinal nodes | 31 / 864,032 | 210.95 |

**Listener gate: still FAIL.** The installed v11 Rust floor again measured **23,340,768 bytes (22.26 MiB)**, with the same disjoint breakdown as above. The jump and return checked row identity and local coordinates with the old scene pinned, before the budget assertion failed. The separate BEAM candidate on/off difference remained 3,580,320 bytes (3.41 MiB); the overlapping registry alone was 3,260,352 bytes. Click capability now adds just **two** bytes to the fixture wire, since all 20k rows reference one row definition. No full combined peak was measured. For total renderer RAM the measured priority is draw recording reservations, especially idle command leaves; for the listener-only gate the per-slot composition field remains the largest measured cost.

**Reproduce:** generate `rows.emrg` on the normal build with `ROWS_PROFILE=stages WIRE_PATH=...` as above. In the disposable raised-limit copy, after source compilation:

```sh
export ERL_FLAGS='+S 4:4' MIX_ENV=test
(ulimit -c 0; ulimit -v 10485760
 for n in 256 20000 20000; do ROWS=$n timeout 120 mix run --no-compile bench/clickable_rows_memory.exs; done
 export ROWS=20000 ROWS_EXPECT=frame WIRE_PATH=/absolute/path/to/rows.emrg
 for p in retained stages wire; do ROWS_PROFILE=$p timeout 120 mix run --no-compile bench/clickable_rows_memory.exs; done
)
# For a same-build wire-only control, set WIRE_PATH to the v10 file made with:
# Patch.encode(Patch.decode(File.read!(v11_path)), %{}, 10) |> then(&File.write!(v10_path, &1))
(cd native/emerge_skia; ulimit -c 0; ulimit -v 10485760
 ROWS_WIRE=/absolute/path/to/rows.emrg timeout 120 cargo test --release installed_listener_budget_lower_bound -- --ignored --nocapture)
```

The last command intentionally exits nonzero at the budget gate. The verifier prints declaration counts, credit samples and recording pool backing before that assertion. `ROWS_EXPECT=frame` only selects a benchmark assertion for the split runs; it **does not change admission limits**. Discard the raised-limit build; no production ceilings were changed.
