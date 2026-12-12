# What to optimize in a Showcase tab switch

Investigation at Emerge `a88509f` (`refactor/retained-layers`) with `emerge_demo` `8f999cd`. This is the **Layout / Text / Interaction / Animation** Showcase, not the [60k-node Notes/Departures workload](checkpoints/performance/bulk-reconciliation.md). No runtime change is included.

**Primary workload: [full Layout → Interaction click on Wayland/OpenGL](checkpoints/performance/showcase-wayland.md).** Stock: **883 ms first visit, 95 ms repeat**. On the first visit, native writer preparation dominates (395 ms building glyph metrics; 267 ms provisioning a workspace). For repeats, the best tested change was giving the snippet formatter a styled text leaf: **95 → 72 ms** on hardware OpenGL. If the declaration must stay identical, start with the two exact attribute-map fast paths in proposal 2, not a global bulk threshold change. See the Wayland checkpoint for the correlated Elixir/Rust profile, pixels and trial limits.

## Earlier producer and headless survey

A Solve `:set_page` changes `Showcase.Pages.current`. `EmergeDemo.render/1` builds the shell, tab bar, and **only the active page**. In the demo's `lib/emerge_demo/showcase/view.ex`, `active_page/2` gives the scrollport `key(current)`. The viewport [projects the declaration, then produces a routed binary edit](../lib/emerge/runtime/viewport.ex) *before* starting the native writer task. This path does **not** build a public assigned tree or diff two serialized trees.

The following survey visited **Text before Interaction**. Its warm and first-visit numbers are controls, not the direct first click from the initially mounted Layout. Warm times in ms for the four producer stages, measured on complete, freshly rendered declarations; native submission excluded:

| From → to | Demo render | Compatibility projection | `Reconcile.update/6` | `Patch.encode/2` | Total¹ | IDs kept / new | Patch bytes |
|---|---:|---:|---:|---:|---:|---:|---:|
| Layout → Text | 0.5 | 1.0 | 8.0 | 0.6 | 10.4 | 39 / 1,092 | 38,313 |
| Text → Layout | 0.8 | 2.3 | 18.9 | 2.5 | 24.8 | 39 / 3,410 | 99,375 |
| Layout → Interaction | 2.5 | 3.6 | **28.6** | 4.4 | **39.5** | 39 / 4,364 | 149,671 |
| Interaction → Layout | 0.7 | 2.3 | 21.0 | 2.3 | 26.3 | 39 / 3,410 | 99,375 |
| Layout → Animation | 0.4 | 6.6 | **28.4** | 4.2 | **40.1** | 39 / 2,794 | 580,347 |
| Animation → Layout | 0.8 | 2.1 | 19.8 | 2.3 | 25.0 | 39 / 3,410 | 99,375 |
| Interaction → same (rebuilt no-op) | 2.2 | 3.7 | 5.2 | <0.1 | 11.4 | 4,403 / 0 | 0 |

¹ Sum per sample, then median; not a sum of column medians. Medians within each VM over rounds 2–5, then median of six stock sessions interleaved with the two engine trials below. Normal caller heaps, no forced GC or tracing. Includes scheduling and GC. `:warn_and_skip` is the Linux dev demo policy; in strict mode projection is not a full traversal.

**Check against a real click.** In separate runs an actual `EmergeDemo` viewport received pointer press/release on the routed tab button. Timed to receipt of the active button's fill in an 800×600 RGBA frame, not the first arbitrary frame. Warm stock click → raster: **35 ms** Layout → Text, **59 ms** Text → Layout, **88 ms** Layout → Interaction, **70 ms** Interaction → Layout. With `:tprof` timing just the four non-nested producer calls *in the viewport process*, their shares of the corresponding click intervals were **31%, 41%, 44%, 37%**. Five fresh VMs per mode, same warm-round summary, ratios taken per click. First visits were different: **416 ms** to Text and **731 ms** to Interaction untraced; the four calls accounted for only **3.5% / 9.9%** on the traced first visits. Reconciliation dominates the **warm Elixir producer**, not necessarily the whole frame. The remainder is not a measurement of Rust CPU time; this does not apportion a Wayland frame on another machine.

**Replacement, not reorder.** Layout → Interaction retires 3,410 IDs. Of the 4,403 installed nodes just 39 carry over. The patch defines 4,370 records, but only 715 v11 attribute definitions and 38 route edits. [The reconciler](../lib/emerge/engine/reconcile.ex) enters every incoming node; even a fresh occurrence needs local and inheritable attribute bytes, an ID, branch/site labels and an indexed VNode. Keyed descendants can still move across a replaced ancestor. All six switches already activate [bulk indexing](../lib/emerge/engine/reconcile/bulk.ex); the no-op does not. Recommending a keyed diff, binary IDs, attribute-table deduplication, or a full registry rebuild would miss what the code does today.

## Proposals

### 1. Reduce the number of occurrences in highlighted snippets

The demo already highlights snippets **at compile time** (`Showcase.View.CodeBlock.snippet/1`). Caching the rendered declaration again won't avoid mounting it. The formatter emits one paragraph per line and an `el(style, text(token))` for each span. On entry to Interaction there are **1,547** keyless, listener-free font-only wrappers around plain text in monospace 13 paragraphs; Layout has **1,401**, Animation **1,215**, Text **383**. That's 35–43% of fresh nodes which exist just to wrap text.

**Tested independently of the engine trials:** the [disposable demo patch](../bench/support/showcase-inline-spans.diff) moves just those styles onto the existing text leaf when the snippet compiles. No per-render rewrite. On Layout → Interaction, fresh nodes fell **4,364 → 2,817**, patch bytes **149,671 → 110,582**. The 38 route edits still occurred. Six alternating stock/probe VM pairs, warm session medians in ms (compare only within this experiment):

| Switch | Reconcile, stock → probe | Four producer stages, stock → probe | Click → raster, stock → probe |
|---|---:|---:|---:|
| Layout → Interaction | 29.6 → 23.0 | 40.8 → 30.3 | **88.9 → 62.2** |
| Interaction → Layout | 20.1 → 12.2 | 25.7 → 15.4 | **69.1 → 46.4** |
| Layout → Text | 7.9 → 6.5 | 10.3 → 9.6 | 34.5 → 23.5 |
| Text → Layout | 19.8 → 11.0 | 26.3 → 14.1 | 57.9 → 39.2 |

Layout → Interaction click time fell in all six pairs (paired median **−29%**, range −33% to −27%). Both Elixir and native receive less work; the frame gain isn't exclusively a faster diff. All five whole-frame SHA-256s matched in a separate mount + click round trip at 800×600, including the Interaction frame and return to Layout. That's not a check of every offscreen line, viewport width, or font.

To ship, expose a validated **styled text leaf** for this restricted case in `Emerge.UI` and emit it in `Makeup.Formatters.Emerge`, rather than having application code patch internal `%Element{}` fields. Do not merge adjacent words or rewrite arbitrary `el` nodes in the reconciler. Keep wrappers with box metrics, alignment, paint beyond text, keys, listeners, or nearby children. This changes topology and bytes by design.

### 2. Make common local attribute encodings cheap before they reach the wire table

In one scoped OTP `:tprof` allocation run on Layout → Interaction there were **8,882 calls** to [`AttrCodec.encode_attrs/1`](../lib/emerge/engine/attr_codec.ex), but just **714 distinct exact attr maps** on the 4,364 fresh nodes. `enter/6` encodes inheritable attrs; `local_inputs/5` separately encodes native attrs. V11 deduplicates *after* this work. Of the fresh local maps, 1,576 contain only `:font_color` or nothing after dropping the builder hash.

**[Small, engine-only trial](../bench/support/showcase-attr-shapes.diff):** beside the existing plain-text fast path, encode a map containing only `:__attrs_hash` as `<<0::16>>`; encode exactly `:font_color` (optionally also `:__attrs_hash`) as a one-entry block using the existing `encode_color/1` validator/encoder. All other maps go through the ordinary codec. Layout → Interaction reconcile **28.6 → 25.4 ms**, paired median **−13%**; four-stage producer **39.5 → 35.2 ms** (paired **−10%**, six pair changes −18% to −3%). Reverse-direction reconcile was **+4%** paired, Animation entry essentially unchanged. Click results were noisier: four paired Layout → Interaction session changes ranged from −21% to +14%. Worth testing first if **only Emerge internals may change**; not a proven frame win.

If richer attrs dominate a target application, try a bounded, per-edit cache of **exact local/inherited encoded values**, not VNodes, keyed by full eligible attrs. Start with fresh bulk nodes; bypass media, resolved scroll declarations, callbacks and large/unique values. Never trust `:__attrs_hash` as equality. Bind/count labels for each occurrence, run change compatibility checks against its actual predecessor, and publish routes from the current payload even when the binary patch is empty. Compare against the two simple clauses before paying for another map.

### 3. Start bulk index construction earlier on demonstrably high churn

On Layout → Interaction, of ~2.35M heap words attributed during reconcile, `Labels.bind/3` accounted for ~321k, `Labels.recount/3` ~279k and `rebuild/7` ~277k. These are **allocations within the traced set**, not elapsed times. The policy currently does incremental writes for `max(512, old_node_count div 8)` fresh issuances before the next issuance can activate bulk mode. On Layout → Text that is almost half the incoming page. Those intermediate maps are expensive even though `Bulk.finish/3` will count the settled snapshot.

**Policy sensitivity trial:** change only `threshold_size/1` to `max(64, div(map_size(old.nodes), 64))`, retaining the surviving-prefix check and ordinary matching. Layout → Text scoped words **719k → 569k**, reconcile **8.0 → 6.5 ms** (−19% paired, all six pairs faster). On Layout → Interaction the *total* producer change was only −0.5% paired; on the subsequent equal Interaction rebuild it was +10%. In headless survey clicks the early policy did **not** establish a win (Layout → Text paired +0.5%, range −26% to +81%). **Don't lower the constant globally.** Next test an early trigger only where a fresh unmatched ancestor and a sustained run of new IDs occur with few surviving claims; keep the incremental path for a surviving prefix. Use this solely to choose index construction, never to skip key claims, global moves or deferred scroll-target settlement.

**Next core experiment if the wire and tree shape must stay fixed:** build the bulk node/token lists as each `Fold` settles instead of reading every node again in `Bulk.collect/3` (4,403 visits, ~124k attributed words on Interaction entry). Count *stable returns too*. On late activation account once for already settled prefix subtrees; if coverage cannot be proven, fall back to today's full settled-root collect. Never count an unresolved forward reference or both an old and moved occurrence. Keep numeric token sorting and exact descriptors initially; compare peak temporary memory and complete `Index` values before adopting it. This targets a redundant pass, not the unavoidable new-node work.

A smaller, threshold-independent alternative in `Bulk.drop_routes/3`: on the canonical routed path iterate the **previous route IDs**, check membership in the new node map, and emit deletions for absences. That's 11 old route entries rather than 3,449 old nodes on entry to Interaction. Keep the current fallback for callers supplying independent registries. Modest ceiling: the current scan accounted for ~24k of 2.35M attributed words; it is not the main fix.

### 4. Reuse prepared literals and share unchanged projection output

For an unchanged Interaction declaration, the wire is already empty. Yet [`FeatureProjection.visit/5` and `edges/6`](../lib/emerge_skia/feature_projection.ex) traverse the snapshot and build lists even when the children survive projection untouched. First trial: **copy on change** in the projector, returning the original element/list suffix when attrs and projected children haven't changed. This saves allocation, not traversal. Keep shape/limit/duplicate-key checks, including validation of skipped subtrees and slider slot positions. Do not turn off `:warn_and_skip` or use key equality to skip descendants. The *entire* separately measured projection costs 3.6 ms on Interaction entry and 6.6 ms on Animation entry; only part of that can be saved by list sharing.

For **Animation** in particular, `@svg_highlight` contains 541 predeclared keyframes with 181 stops each. One entry called `AttrCodec.encode_solid_color/1` **100,275 times during reconcile**, before `Patch.encode/2`. If this workload matters, try an opt-in, compile-time prepared literal carrying validated, context-independent attribute bytes. Use those bytes only when the projected policy still matches exactly (renderer capabilities and placement can remove a track); mint IDs/site labels and produce wire definitions normally. Bound storage and invalidate on code reload. This preserves declaration shape but is a larger API/validation change than proposal 2. Don't retain a mounted second tab or cache its callback addresses, IDs, or route epoch to accelerate a remount.

## How to decide

- **Engine-only equivalence:** the two isolated trials returned identical full `Reconcile.update/6` terms and wires on mount plus two full Showcase cycles in a single VM. This is not a general proof. Differential-test assigned, routed, binary and import modes against stock: key/kind change, cross-parent moves, duplicate rejection and retry, unkeyed siblings, nearby order, inherited font/scale, forward scroll targets, shared media, clear/remount, and callback-only updates. Preserve exact v10/v11 bytes, monotone IDs/tokens, label refcounts and epoch publication for these trials.
- **Controls:** four matched sessions of `bench/bulk_reconcile_controls.exs` (16–5,000 rows) had matching CRCs on all 320 transitions per session. The early policy's 5k append changed −3% paired (−7% to +6%); the codec's 1,024-row reverse was +6% (−21% to +11%). Neither small pilot establishes a tight non-regression bound. On a structural change compare line breaks, whitespace anchors, styles, layout at multiple widths/scales, actual routed input and whole raster frames; IDs/bytes need not match when removing nodes by design.
- **Decision gate for a follow-up:** use at least 10 alternating fresh VM pairs, separately report cold and warm producer and real click→changed-frame results. Target ≥10% lower warm producer time on the intended switch, a repeatable delivered-frame gain, and no >5% regression on small/no-op/sparse/append controls. Check caller GC, peak and post-clear reachable state as well as time. Stop if the win moves to encoding/GC or only appears under tracing. Repeat on the user's actual backend before claiming presentation latency.

## Reproduction

Use a disposable sibling pair: the demo's `mix.exs` resolves `:emerge` via **`../emerge`**, not by branch name. Point that path at this worktree (or at the candidate in a second pair); also supply the demo's path deps (`../goatmire2026/makeup_emerge`, formatter source at `36b549f`, and `../membrane_video_transcode`). Don't rebuild a running demo's dependencies. Here the demo sources were exported at `8f999cd`, only its Solve apps were started, and its local startup edits were not used. OTP 29 / Elixir 1.20.2, local release NIF reporting EMRG 11 (SHA-256 `6f4ce4bc2ffa1e75974112f29e46c77a1e341b08da53213e90a8c84d099ef090`), Linux Ryzen AI 9 HX 370, `taskset -c 4-7`, `+S 4:4`, exclusive performance lock for timing. No video pipeline, manual GC or preconstructed page trees. The survey used CPU raster; the [focused Wayland run](checkpoints/performance/showcase-wayland.md#reproduction) requires hardware OpenGL.

```sh
cd emerge_demo
export MIX_ENV=test ERL_FLAGS='+S 4:4' EMERGE_SKIA_BUILD=true
mix deps.get && mix deps.compile emerge --force && mix compile
probe=../emerge/bench/showcase_tabs.exs
run() { ../emerge/scripts/performance-lock.sh exclusive taskset -c 4-7 \
  mix run --no-compile --no-start "$probe"; }
run                                           # real Layout → Interaction click → verified active raster
TAB_PROFILE=1 run                             # same, time the four calls on the viewport PID
TAB_ROUNDS=1 TAB_DIGEST=1 run                 # hash mount, entry, reset frames outside the clock
TAB_FRAMES=0 run                              # isolated producer stages on fresh declarations
TAB_FRAMES=0 TAB_ROUNDS=1 TAB_SHAPE=1 TAB_PROFILE=1 run  # allocation + shape, NOT timing data
TAB_WORKLOAD=survey run                       # reproduce the older multi-tab raster workload
TAB_WORKLOAD=survey TAB_FRAMES=0 run          # older multi-tab producer workload
```

For proposal 1, use a second disposable demo at the same revision: `patch -p1 < ../emerge/bench/support/showcase-inline-spans.diff && MIX_ENV=test mix compile --force`. Use the same Emerge dependency for both. Compare the `pixels` lines separately from the six alternating uninstrumented timing pairs.

The producer probe keeps the real Solve addresses and previous index, uses `%EventRegistry.Changes{}` and `:binary` like `diff_and_encode_routed/2`, and times v11 encoding against the previous media index. The headless control instead uses the stock viewport/renderer and a separate process to send input and verify pixels. Do not add or subtract times from the different harnesses. For engine trials, rotate stock and the two independent variants in all six orders for the producer, four groups for click/controls; compute each paired ratio from the two session medians before summarizing. See also the [snapshot-diff invariants](reconciliation-and-diffing.md) and [BEAM collection constraints](../guides/internals/beam-performance-constraints.md).

**Validation on this worktree:** `cargo test --release` (642 passed, 4 ignored); the bulk reconciliation, diff state, stable identity and viewport route suites (52 passed). Full `mix test --seed 17`: 1,236/1,251 passed, 15 failures, 21 excluded. Failures were in native/backend, artifact, pixel-format and asset tests, not the engine suites. No production code was modified.
