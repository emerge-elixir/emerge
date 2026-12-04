# Full retained tabs with content-sized rows

**Full-size delivery passes** on x86-64 Linux/glibc: no change to quotas, 80% headroom, wire, event registry, reader count or demo geometry. Both uploads were previously refused. The Notes and Departures checks use the public trees in `../emerge_demo-retained`, not an initial slice of the lists.

## Release NIF, 800×600, scale 1

| Active tree / transition | Mounts | Base credit | Recording credit | Single-workspace total | Measured requested backing |
|---|---:|---:|---:|---:|---:|
| Cold 20,000 Notes | 60,007 | 428,679,168 B | 11,270,478 B | 419.57 MiB | 300,467,718 B |
| Cold 5,000 Departures | 55,009 | 369,958,912 B | 28,403,368 B | 379.91 MiB | 286,298,848 B |
| Notes → Departures | 55,009 | 428,679,168 B | 25,984,712 B | 433.60 MiB | 328,384,128 B |
| Departures → Notes on that session | 60,007 | — | — | same grant | no new workspace |

Credits come from `ROWS_BASE_PRICE=1` on a `bench-diagnostics` build. Backing is Rust System allocator capacity at the disposable [workspace meter](checkpoints/performance/base-workspace-ledger.md#reproduction)'s `boxed workspace` mark with **normal limits**. The corresponding glibc usable sizes were 300,698,824–300,700,584, 286,929,104 and 328,940,376 B. Neither column is RSS. The first tab switch really needs old and new workspaces together: **853.17 MiB** of credit under the separate 1 GiB overlap account, not 433.60 MiB total process memory. The reverse transition reuses the incoming grant.

This is not a proof of the separate **<20 MiB combined listener peak**. The writer/layout/route/scratch lifetimes differ. For example `ROWS_LISTENER_LEDGER=1` observed 4,982,038 + 5,303,900 B of layout listener fields at the Notes → Departures pre-install handoff, before writer backing, old/new route registries, pinned versions, scratch or allocator slack. Do not use that subtotal as a ceiling. The [original exact-wire listener gate](checkpoints/performance/clickable-rows-memory.md#focus-packing-and-fitting-rule-edits) is unchanged.

## Why it fits

- A declaration fold recognizes an ordinary Fill column with a bounded stationary row and one Fill scrollport of unwrapped, natural-height rows. A row has at least one text leaf, optionally inside an El. In this class each row's height is between the smallest active line height and the largest plus at most three pairs of vertical insets. The strike metrics are those actually prepared for the inherited face/size and display. The proof does not assume a common row height, text width or equal content. Limited insets, no wrapping/poses/art/escapes, and the same scalar hit proof are prerequisites; other shapes use existing admission. Resize/scale rebases use the current metrics before packing. Unrepresentable pitch bounds fund the full order, not a truncated result.
- Pay for the stationary subtree separately in flat command/glyph/hit banks. Retain ordinary header hit composition in a small reserved table; do not allocate another key-wide hit map. Content membership comes from the port's settled geometry. Sealed scenes retain immutable targets. No paragraph stores are provisioned in this proved prose-free workspace. Qualification loss provisions the fallback before install.
- Size framed layout maps for **issuable generational indices**, not amortized writer capacity after whole-list turnover. SlotMap 1.1 uses every free index before appending. The maximum historical occupied length (including later-aborted inserts) and the currently staged overlap bound all reachable indices. Spend payload headroom on genuine growth, not every append. IDs, independent attachment generations and old readers are unchanged.
- A local text recording defers the ordinary owner clip's pixel snap until placement. Fractional placements can clip a glyph that fitted exactly at the local origin. The test compares byte-for-byte to exhaustive drawing, including a non-integer scale and scroll.

## Checks and reproduction

```sh
cd ../emerge_demo-retained
MIX_ENV=test mix deps.compile emerge --force
mix test                         # full cold frames, full scroll/switch/return, preview control
# In a Wayland session, dev source build:
mix deps.compile emerge --force && iex -S mix
```

For credit figures, enable the existing `bench-diagnostics` Cargo feature in a disposable build and run `ROWS_BASE_PRICE=1 mix test --only full_scale` in the matching demo checkout. For backing, also apply `bench/support/workspace_meter.diff` in the copy; **do not change `storage.rs`**. The test issues the actual reconciled tab patch. Only the active tab is mounted, with all of its rows.

`cargo test responsive_header` compares stationary and scrolled pixels, listener IDs and local coordinates against exhaustive layout before/after resize, pins the original scene, then loses qualification via a height edit. `cargo test fitting_wire_through_draw_inputs_uses_no_heap -- --nocapture` includes first pack and five pinned disjoint responsive scroll scenes at zero allocations/reallocations/frees. The original full-wire three-label writer gate still measured 5–7 warm preparation allocations and zero heap calls from prepared apply through sealing.

**Controls:** 31 alternating release pairs, CPU 4, same four saved wires as the [live-writer control](checkpoints/performance/clickable-rows-memory.md#live-writer-content-edits), against its saved post-writer binary. First refresh/seal p50/p95 (ms): 20k 206.64/209.91 → 208.62/211.86; small .121/.129 → .113/.125; unique 4.797/4.868 → 4.742/4.923; 256 rows 2.333/2.413 → 2.243/2.748. The 256-row p95 increase did **not** repeat in 101 more alternating pairs (2.142/4.723 → 2.086/4.526). 20k sparse median .776 → .794 ms; jump .0412 → .0420 ms. No latency win claimed. Use `ROWS_WIRE=<same wire> [ROWS_HIT_EDITS=1] taskset -c <cpu> <release-test-bin> profile_retained_measurements --ignored --nocapture`; use hit edits only on clickable-row wires.

The full viewport test also drives actual pointer presses/releases through the application relay, waits for each tab's installed frame, and receives `{:departure, 1, position}` and then `{:note, 1, position}`. In the demo suite all five tests pass. Main Rust suite: 415 passed, four ignored. Main `mix test --seed 17`: 935/974 passed, 21 excluded, the same 39 named failures as the preceding checkpoint. Wayland presentation itself still needs a compositor; the tests above use headless raster.

[Full tab-switch latency profile](checkpoints/performance/full-tab-switch.md): two real button round trips per session, including BEAM reconciliation, writer preparation/apply and layout pass counts.
