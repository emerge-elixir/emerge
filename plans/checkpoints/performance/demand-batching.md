# Implemented: demand-batched font metrics

**First Layout → Interaction click: 740.5 ms stock → 408.0 ms candidate. Repeats: 78.9 → 80.8 ms.** These are contemporary release builds on the unchanged Showcase, not the earlier styled-leaf or dense-replacement prototype. This is a cold update improvement, not a 50 ms full-click result.

## What changed

- The writer [walks changed font domains](../../../native/emerge_skia/src/tree/wire/batch/domains.rs), including a text replacement that keeps the same font. It takes text from the incoming validated definition or retained owner as appropriate. Closed unchanged subtrees stay closed. Plain text, inherited styles and dormant variants are resolved before asking Skia for metrics. [Requests](../../../native/emerge_skia/src/tree/text/strikes/readers.rs) are grouped by the catalog's strike key and deduplicated by actual glyph ID, including zero and the implicit space. One query for missing advances **and** bounds per finite strike; none for a coverage hit. No generic ASCII prewarm.
- The [compact bank](../../../native/emerge_skia/src/tree/text/sparse.rs) uses one directory byte per face glyph and at most 255 immutable `(advance, bounds)` slots. For small misses the writer queries into a **draft-private** journal (16 values total across all strikes); publish links them after the extent and cancellation checks. Nothing is allocated or measured at install, draw, or input dispatch. Aborting does not consume slots. Larger extensions make a private compact generation and query only missing IDs. Above capacity, promote to the dense implementation. A zero width is valid data; it is not the absence marker. Published glyphs never change; readers take no locks. Inline scroll culling uses the bearings of the actual run to conservatively bound its wrapped fragments.
- Keep the original dense strike price and limits, including temporary IDs, split media grants, warm-key and styled-key limits. Only use compact backing on a bundled face where two compact generations fit the dense price. Editor prediction still pins advances separately. Unbounded readers (editors, alternate fonts without a finite proof), custom/large faces, catalog notices and detached/display paths retain dense metrics. No EMRG, Elixir, formatter or demo changes.

**A necessary additional full reader:** Emerge's window-priced row programs promise fitting edits of arbitrary future labels, including invisible rows. Even with pre-funded Emerge slots, a single previously unseen `λ` caused **two reallocations inside cold metric preparation**; on the 20k wire the whole edit requested 20,059 bytes. Preloading ASCII passed the original gate but did not solve this. Use the existing draw-window admission policy, not a row-count heuristic, a string whitelist or a demo special case: complete all active strikes when entering that mode, including those on unchanged labels. This intentionally does **not** speed up cold font preparation for that class. On a normal finite label, new Unicode can still incur Skia allocator work during writer preparation; no such miss is deferred to a reader.

## Measurements

[Individual clicks](demand-batching/clicks.csv), [verified RGB digests](demand-batching/pixels.csv), [independent raster control](demand-batching/trees.csv). Six fresh-VM pairs in alternating order; five visits per VM. First is from mounted Layout; repeat is the median of visits 2–5 in each VM. Time the routed pointer click through the matching edit's observed Wayland callback, not press feedback or scanout. Verify the return to Layout outside the clock. [Private seat and reproduction](showcase-wayland.md#reproduction), `TAB_MOUNT=1`, no trace in timing VMs.

| End-to-end | Stock | Demand |
|---|---:|---:|
| First click | 740.5 ms | 408.0 ms |
| Repeat click | 78.9 ms | 80.8 ms |
| Mount → first edit callback | 808.1 ms | 330.5 ms |
| Whole workload including resets | 3.109 s | 2.790 s |
| Peak VM RSS | 1,182 MiB | 1,169 MiB |

First-click paired median −44.9%, wins 6/6 (−45.7% to −42.8%). Repeat paired median **+0.5%** (−2.4% to +4.8%); no warm win. Process high-water paired median +0.6% (−2.4% to +1.3%); don't infer a memory saving from unpaired medians. Startup and whole-workload time improved in all six pairs.

Independent `bench/large_tree_metrics.exs` patches with ordinary labels; five paired fresh VMs per shape. Frames matched byte-for-byte by digest in every cell. First frame, stock → demand: 129 nodes / 1 strike **47.1 → 8.6 ms**; 129 / 10 **357.3 → 28.4 ms**; 4,097 / 1 **106.6 → 65.9 ms**; 4,097 / 10 **414.7 → 90.4 ms**. Repeat medians on the large tree stayed at 55–57 ms.

## Where the time and credits went

Separate diagnostic runs (three fresh VMs per arm, three measured visits each). [Joined by edit revision and callback serial](demand-batching/profile.csv); not pooled with the end-to-end samples. Stock → candidate medians in ms:

| Stage | First | Repeat |
|---|---:|---:|
| Elixir producer | 51.7 → 51.4 | 27.5 → 28.1 |
| Writer prepare | 595.9 → 259.2 | 8.52 → 9.06 |
| ↳ font/resource domains | 339.5 → 9.2 | 0.82 → 1.09 |
| ↳↳ Skia metric queries | 334.1 → 2.61 | 0.130 → 0.006 |
| ↳ workspace provisioning | 252.6 → 241.6 | 0 → 0 |
| Accepted edit → matching callback | 78.5 → 82.5 | 27.8 → 28.4 |

First click: 25,252 IDs / 10 calls stock; 6,162 IDs / 20 calls candidate (extensions on resident strikes plus two 2,926-ID full readers). Repeat: 4,516 → 31 IDs. Collecting demand costs something when Skia is warm: domains took ~0.27 ms longer on repeat. Workspace provisioning, producer and post-accept work are separate problems. The remaining gap to **50 ms** is **358 ms first / 31 ms repeat**.

First-click charged high water: document **13,833,358 B** and workspace **1,348,164,058 B** identical; media **2,191,024 → 2,680,704 B** (+478 KiB). These are account peaks, not occupied RAM. The old generation retains its grant when a replacement is admitted; the candidate does not assume credit will be released at install. No account limit was raised. For the diagnostic candidate only, apply the [session timestamp hunks](../../../bench/support/showcase-native-stages.diff) with `git apply --include='native/emerge_skia/src/session/*'`, then apply [metric and quota clocks](../../../bench/support/strike-demand-probe.diff). Keep prints off the primary click clock.

## Regression gates

Use `cargo test --release --no-default-features --features wayland,opengl` from `native/emerge_skia` and the [public 20k wire](../../../bench/README.md#three-row-content-update-linuxglibc) with `ROWS_CONTENT_WIRE=...`. `fitting_row_content_edit_heap_gate` keeps the original prepare budgets and zero allocations/reallocations/frees through apply, publish, install, refresh/seal and fitting scroll. It now also checks an unseen Unicode replacement at the same byte extent with the original readers pinned. On the 20k wire: **7,776 B / 26 calls** first edit, **1,992–4,584 B / 5–7 calls** on restores/repeats, **3,272 B / 5 calls** on the Unicode edit, no reallocations. The ordinary finite-label tests exercise actual misses (not just the full-reader fallback), abandon/retry, bulk extensions, mixed editor/label keys, bitwise widths/exact bounds against dense, scale and pinned pixels.

Verification: **647 Rust tests passed, five ignored**; the separate 256-row and 20k allocation gates passed, including the Unicode edit. Clippy (`-D warnings`), Cargo format and Mix format passed. Full `mix test --no-compile --no-deps-check --seed 17` against the candidate NIF: **1,236/1,251 passed**, 21 excluded, the same 15 failing test names as stock.

Builds: stock `a71dda8`, same release features and compiled disposable demo for all arms; candidate NIF SHA-256 `9fd44b688ecfc1ab1b1cb23b58de4c5798dc3fadb4302920f16ae30bbbf4551c`. Repeat the matrix in [the experiment protocol](large-tree-metrics.md#reproduce) with **unpatched stock vs this implementation**. Do not apply the prototype diffs.
