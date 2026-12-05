# Bulk replacement: count the resulting occurrences

**Warm reconciliation and click-to-frame targets met on headless raster.** Compare producer `cb94a81` to `904547f` (same producer as `2667aea`), with the unchanged sibling demo at `8853c8a`. Active trees, epochs, wire, native code, workspace grants and list contents are unchanged. This is not a Wayland presentation benchmark or a new listener-memory bound.

## What changed

- **Claims:** a fresh generated unkeyed ID cannot be the answer to an old-occurrence retirement query. Skip its map insert. Keep claims for reused unkeyed occurrences, global key+kind matching for every descendant, and all supplied-ID checks in `:import`. This alone eliminated ~50k claim inserts toward Departures but did not meet the latency target.
- **Profiling decision:** on Notes → Departures, OTP `tprof` (`call_memory`) attributed 23.74M heap words to `Labels.drop_ref/2` and 21.20M to `Labels.bind/3`, out of 88.31M in the scoped producer profile. This is allocation, **not** per-function elapsed time. The key issue was building persistent map paths for every intermediate reference count in a near-total replacement.
- **Bulk indexing:** after `max(512, old_node_count div 8)` fresh IDs, the next issuance can switch the edit to snapshot index construction. A large already-visited prefix (unkeyed claims + seen keys > twice the threshold) keeps the incremental path. The trigger is a cost policy; it proves no identity or equality. Ordinary matching continues. Forward scroll references settle in the same order. Bulk binds use exact descriptors and the same monotone tokens, but defer reference counting. A fresh parent's ordinary-only child site is unique by parent ID and ordinal: issue its token and stage the pair, without writing intermediate maps. That shortcut does **not** make its child a new mount.
- At publication, fold the *settled* VNodes, count sorted numeric label tokens, and build the usual node, label and media indexes. Remove only routes of old IDs no longer present. No staging fields, counts or second tab persist. Sparse edits, imports and small trees keep incremental release. A first trial that simply recounted after doing all the incoming binds still allocated ~65.5M words forward. An early bulk trial regressed a 5k-row append; the surviving-prefix guard keeps that append incremental. After re-profiling, skip empty scroll-target folds and encode an exact plain-content map directly (the builder's optional runtime hash is ignored, never used for equality). No attr cache or general codec rewrite.

## Matched timings

Ten alternating fresh VM pairs per workload. OTP 29 / Elixir 1.20, `+S 4:4`, CPU affinity 4–7, same release NIF, 80% tree headroom. Once per session: mount Notes and switch twice in both directions. Producer clocks wrap `Reconcile.update/6` with routed changes; declaration construction and patch encoding are outside. End-to-end uses the actual viewport button test, not the prebuilt trees, and stops on receipt of the changed header pixels. The two clocks are from **separate runs**. ms, baseline → selected:

| Stage | First → Departures p50 | First → Notes p50 | Warm → Departures p50 / p95 | Warm → Notes p50 / p95 |
|---|---:|---:|---:|---:|
| Reconcile | 770 → 495 | 736 → 517 | 730 / 746 → **348 / 384** | 746 / 763 → **453 / 468** |
| Click → changed raster | 1,848 → 1,482 | 1,635 → 1,360 | 1,533 / 1,656 → **1,076 / 1,144** | 1,344 / 1,437 → **1,091 / 1,169** |

Warm paired percentage-change medians (second through ninth ordered paired changes in parentheses): reconcile **−52%** (−53 to −50%) / **−39%** (−41 to −37%); click **−31%** (−36 to −26%) / **−20%** (−23 to −18%). This order-statistic interval covers the population median with ~98% confidence under independent continuous pairs. With ten sessions nearest-rank p95 is the observed maximum, not a tightly estimated tail. Do not compare absolute ms to another host or the earlier unpinned demo profile.

**Trade-off:** the separate v11 encoder clock on warm switches rose **29 → 40 ms** and **57 → 71 ms** (also 68 → 157 ms on initial Notes). Same bytes, same `Patch.encode/3`; work is cheaper overall, not at every boundary. Separate process GC traces during initial encoding showed 21–25 ms of GC before vs 102–119 ms after; altered heap/GC timing contributes. No forced collections or heap-size tuning in acceptance runs.

**Controls:** `bench/bulk_reconcile_controls.exs` times the complete routed call, including encoding, on 16/128/256/1024/5000 rows with unique labels. Eight cycles per session; compare session medians across ten alternating pairs, separately per size/edit. No final paired median regressed >5% in no-op, last label, payload-only, three labels, reverse, mixed insert/remove, append or reset. Individual sessions were noisy (not a uniform +5% confidence bound). At 128 rows reverse was +3%; at 5k the guarded append was −10%. All forward CRCs matched the baseline. The unchanged separate 20k fixed-size clickable upload also delivered at normal quota.

## Correctness and memory

The full differential compared **entire returned terms** from the two compiled producers in the same disposable VM: assigned Notes, routed Departures, repeat, clear, remount. Wire lengths on the two switch directions were 1,438,868 and 1,949,281 B. All five SHA-256s in each producer timing session matched. The routed headless tests delivered both clicks across replacements. ExUnit compares bulk versus incremental supplied-ID indexes on overlapping moves, repeated descriptors, forward targets, shared media, callback-only edits, abort/retry, clear and remount. Two existing rejected-move tests now synchronize on the viewport's *accepted revision*, not a render-callback message that can precede writer release. They still assert the rejection reason and installed-frame press, route, geometry and pixels.

`tprof` scoped to Reconcile, Bulk, Labels, AttrCodec and EventRegistry, separate from timings: 88.31M → **35.29M** attributed words toward Departures; 85.96M → **42.89M** toward Notes on first replacement of a cold opposite tab. `:erts_debug.size_shared/1` on warm VNode plus index: Notes ~5.53M words in either version; Departures ~3.81M → 3.79M. Both concurrent route maps together measured the same ~510k sharing-aware words in both producers. Two producer VM `/proc/self/status` high-water readings after two round trips: **803,360–874,328 KiB before, 805,604–810,320 KiB after**. Initial Notes alone was higher in the candidate. This is process RSS with both declarations, old/new state, binaries, allocator and measurement effects; not a precise peak attribution or a memory saving claim.

## Reproduction

Use separate sibling checkout pairs for the two revisions. In each demo `MIX_ENV=test mix deps.compile emerge --force && MIX_ENV=test mix compile`. Use the same OTP and release NIF, pin the same allowed CPUs and alternate the order under `scripts/performance-lock.sh ... exclusive`. In the **demo**, run the selected source's scripts against either compiled dependency, e.g.:

```sh
export ERL_FLAGS='+S 4:4' MIX_ENV=test
mix run --no-compile --no-start ../emerge/bench/bulk_reconcile.exs
# On a disposable VM with the selected ebin on the code path:
BULK_BASE_EBIN=/path/to/base/ebin BULK_NEW_EBIN=/path/to/selected/ebin \
  mix run --no-compile --no-start ../emerge/bench/bulk_reconcile_oracle.exs
```

Run `mix run --no-compile --no-start bench/bulk_reconcile_controls.exs` in Emerge. For the click test apply **only the `test/full_viewport_test.exs` hunk** of `bench/support/full-tab-profile.diff` in a disposable demo; run `mix test --no-compile test/full_viewport_test.exs`. This repeats the round trip and prints `TP click_to_board/notes`; neither runtime gets timing probes. See the [original stage profile](full-tab-switch.md) for timer boundaries.

Validation: full demo 5/5, Rust 415 passed/4 ignored. Seed-17 main Mix suite 938/977 passed, 21 excluded, same 39 named failures as the frozen producer. Exact original 20k full wire SHA-256 `cde3a89ab951cb771ce800cb068e05e5cda9585438bd967eab1e3f05c8061874` and three-label edit `786550dfa230d3e1b9a3e1055eb3f0c09226b1ae74517f3aad9dee1c9119342e` unchanged; release `fitting_row_content_edit_heap_gate` passed on those wires.
