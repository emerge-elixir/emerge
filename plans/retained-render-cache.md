# Cache rendered subtrees where draw changes stop

**In progress · base `4ef55fe0`.** When a clock changes next to a static panel,
draw the clock and composite the panel once, not every glyph inside it. When
the panel itself fades, reuse its pixels and change only the group alpha.
When its title changes, never show the old title.

**Goal: each slice must lower end-to-end changed-frame time versus the
previous slice.** The original direct-renderer milestone is retired. A win
against uncached replay says nothing about whether the latest change helped.

- Before changing code, name the previous measured revision and the edit or
  scroll workloads the change should improve. Rerun both revisions with all
  applicable optimizations on. Keep the fixture, device, output layout,
  harness, release flags and timing boundary fixed. Include selection,
  construction, compositing, administration and churn.
- Require repeatable paired reductions in delivered median **and** p95 on
  the target workloads. Report time saved and percentage versus the previous
  slice, paired wins, regressions and missed deadlines. A tie, noise or a
  split result is not a win. Don't subtract gains from independent runs.
- If a slice adds necessary safeguards at a cost, report that cost. Keep the
  safeguards, but don't lower the performance bar: the next slice must also
  beat the last faster correct implementation on comparable workloads.
  Never use an incorrect path as a speed target.
- Keep optimized direct replay as a pixel oracle, fallback and secondary
  control. Investigate control regressions over 5%; that is not a tolerance
  for calling a slower slice faster. Keep caching off by default until the
  correctness, budget and performance gates pass.

[Retained recordings][recordings] already avoid rebuilding commands.
[Whole-target reuse][worker] can skip identical drawings. This work targets
**executing unchanged parts of a changed drawing**. Keep both optimizations.
Don't restore `main`'s [own-run heuristics][old], add widget hints or change
EMRG.

## 0. Establish the baseline before changing replay

- [x] Register a retained `renderer` Criterion target gated by
      `bench-diagnostics` in [Cargo.toml][cargo]. `autobenches = false`;
      the historical target in [bench/README.md][bench] is not runnable on
      this branch. Start with **only** the harness on the base revision.
      Save `render_cache_before` and `drawing_opt_before` with
      `--save-baseline`; repeat with `--baseline` before landing. Use
      `scripts/performance-lock.sh exclusive` for measurements, `shared`
      for builds/tests.

[4K Showcase checkpoint][showcase]: saved both baselines at `32f3aa8d`.
Improving the existing glyph table removed a direct replay bottleneck;
this is not evidence for subtree caching.

[Forced layer checkpoint][forced]: the matched live counter and 4K marker
show large savings, but a cheap rectangle loses. The [Vulkan fix][vk-fix]
restores exact PRIME output for the counter. [Negotiated PRIME][tiled]
removes the private composition surface for compatible tiled consumers.
Use the selected output layout for both arms of future cache comparisons.
The forced experiments are not rollout evidence.

- [x] Replay deterministic sequences of sealed scenes on a fresh or cleared
      target, and separately drive the same updates through a live viewport
      to successful delivery. Change real ink outside the candidate so
      whole-target reuse cannot fake a win. Keep unchanged and callback-only
      frames as skip controls. Preserve direct replay as the pixel oracle,
      including in the optimized build.

- [ ] Start with a changing counter beside a decorated, text-heavy panel;
      edit one nested label, then fade and translate the panel. Record
      expected changed paths, actual draw calls, glyphs, layers, affected
      pixels and frame times. Add an always-changing panel and a single
      solid rectangle as negative controls.

## 1. Count stops, not just dirtiness

Instrument the existing deep-first [Compose drain][layers] and
[paint::compose][paint]. Observe the requested and returned **draw** sides
before the parent check, including the root. Don't change scheduling.
`own_epoch` marks invalidation; `Port::revision` includes descendants and
conservative changes. Neither alone proves that pixels are reusable.

Count once per occurrence and logical update:

| Observation                      | Counter action                        |
| -------------------------------- | ------------------------------------- |
| Cold mount                       | Establish a baseline; count neither.  |
| Draw requested, draw returned    | Increment `updates` here.             |
| Draw requested, no draw returned | Increment `stops` here.               |
| Only hits requested or no visit  | Change neither counter.               |

Several changed children still make one parent update. Reaching the root
isn't a stop. Count a stop at the **first unchanged draw output**, even if
hits change. Don't visit ancestors to count it.

Coalesce retries and the fitted-image second Compose in `collect_output`;
a real change wins over a stop in the same turn. Use saturating counters,
scoped to attachment lifetime. Trace own ink, descendant/order,
placement/alpha and exposure separately. Keep uncertain changes conservative.

**A stop is a prediction, not a hit.** A sibling can stay clean without a
Compose visit. A [warm scroll][scroll] can move pixels with **zero** Compose
jobs. Complete the signal lazily at the existing visible replay edge:

1. On first draw or a different baked-content version, start a new visible
   count and reset `reuse_stops` to zero. Never use a counter to validate
   an entry.

2. On another visible draw of the same version, increment `reuse_stops`
   **once** if `stops` advanced, the enclosing caller's `updates` advanced,
   or only placement, opacity or port offset changed. Forward the caller's
   signal through uncacheable scopes. Compare with the last draw, not the
   last accepted edit: ten coalesced updates yield at most one opportunity.
   Don't sweep siblings or count skipped targets, hidden rows or extra passes.

3. **Nominate, don't allocate.** After `N` such observations and the
   configured visible-frame minimum, compare the candidate with direct
   replay and its children (section 5). Keep the highest stable subtree as a
   benchmark control. Age out unseen evidence with the cache. Sweep
   `N = 1, 2, 4, 8` offline; no per-widget scores or per-node timers.

**Trace gate:** after mount and three clock updates, root and clock have
three updates each; the untouched panel has zero updates and three visible
reuse opportunities with storage disabled. A title edit resets only affected
bodies; a hit-only patch changes no draw evidence. Force a draw request that
composes equal: one `stop`, no parent wake or manufactured reuse.

[Bounded trace tests][trace] pass the clock, panel, hit-only and forced
stop gate with storage disabled. They watch three attachments and one
visible range. [Visible replay tracing][visible] now separates recorded
program reuse, motion, changed exposure and sampling phase on selected
locals. On Cards, 119 unchanged programs moved on a warm pan without a
single Compose job. Only 90 kept the same clipped region. Neither a ticket
nor that observation proves pixel reuse. Flat ranges, general cause tracking
and general admission remain open. Keep hints outside `Scene::same_drawing`.
Don't enlarge every slot just to count.

## 2. Make one whole-subtree substitution correct

- [x] [Automatic flat panel][flat]: `2a5b226e` selects one ordinary
      subtree during `Output::pack`. Close its balanced command interval
      after folding. Skip to the exclusive end at the original position.
      No ordinal, second render tree or prefix override. Stationary PRIME
      only, with bounded ink and a disjoint prefix. See the checkpoint
      for exclusions and acquired-pixel tests.

Against `ff07ab40`, the counter beside a stable panel won both median
and p95 in all 186 pairs over two series. Use `2a5b226e` as the new
panel reference. The first changed GL frame **lost** about 1.1 ms.
Price first use and test shorter bursts, not only sustained reuse.
No alpha or nested recording substitution yet. Off by default.

- [ ] Cover [Local::draw_with][local] for a self-contained selected body
      **including its ordered children**. Keep the existing command stream.
      Test both paths before claiming general subtree reuse.

- [ ] Seal a draw-only descriptor: occurrence plus attachment and workspace
      generation, range/role, baked-content version, complete local ink
      bounds and external composition state. Derive the version incrementally
      from resolved own paint, ordered child contributions and relative poses,
      internal clips/groups, inherited materials, glyph/font and bound media
      versions. A child's outer change is baked into its parent. Include
      every referenced [binding][bindings] or bypass. No numeric ID, recycled
      pointer, hash alone, equal box or scan of all descendants as proof.

- [ ] Match the destination context generation, device dimensions/scale,
      pixel phase, surface properties, format/color space, sampling and pass.
      Begin with stationary or proven integer translations. Keep snapped or
      pre-clipped geometry in the key unless recorded independently. Include
      overhang, shadows, AA and sampling outsets; reject unbounded or uncertain
      bounds. Never promote a clipped first exposure to a complete layer.

- [ ] Keep the establishing planes and clip order in [Replay::enter][replay].
      Initially bypass unresolved deferred masks, borrowed media clips,
      cross-band Nearby, destination-dependent draws, fractional/rotated/scaled
      reuse, live video, streamed editor values and grayscale policy passes.
      Let safe children qualify. Do not freeze dynamic descendants in a
      cached ancestor.

### Alpha compositing

Split the candidate's external group alpha from its baked version; changing
it still changes the submitted drawing. Render the entire group at unit outer
opacity on transparent premultiplied storage, preserving descendant opacity.
At the original group position, apply the current byte alpha **once** on the
image draw. Never distribute it over overlapping children or move it past
siblings.

A cached child inside a larger group does not replace that group's isolation.
Command pictures still need group semantics. Keep the [single-bitmap shortcut
and bounded isolation][opacity] on the direct path.

Warm a panel, then test `½ → 1 → 0 → ½` over contrasting backdrops,
nested fades and rounded clips. Require reuse at visible samples, no paint
but live input at zero, and a miss on inner paint change.

## 3. Compare Skia storage choices independently of selection

Use the same forced legal boundaries, content, bounds and budgets first.
Then rerun with counter admission. `SkImage` is an immutable interface; it
can hold raster pixels, a GPU texture or deferred work. `saveLayer` isolates
a draw, not a persistent cache. Use the pinned `skia-safe` 0.157 APIs.

| Variant          | Measure against retained direct replay                  |
| ---------------- | ------------------------------------------------------- |
| Picture          | Recording, playback and clipping costs                  |
| Deferred image   | First draw, warm replay and regeneration under pressure |
| CPU raster       | Surface vs. snapshot vs. owned pixels                   |
| Ganesh surface   | Resolve, copy-on-write and sampling on GL and Vulkan    |
| CPU to GPU       | Implicit vs. explicit upload and resident copies        |

1. **Picture:** compare `PictureRecorder` → `Picture` → `draw_picture`
   with and without a bounding-box hierarchy for clipped content. Does
   skipping Rust interpretation help if Skia still draws the primitives?
2. **Deferred image:** use `images::deferred_from_picture`. Don't count
   deferred construction as rasterization.
3. **CPU raster:** retain a `surfaces::raster` surface and use `Surface::draw`
   versus freezing a full `image_snapshot_with_bounds` and using `draw_image`.
   Compare owned raster data via `images::raster_from_data` to expose copy
   and stride costs.
4. **Ganesh surface:** compare retained offscreen `Surface::draw` with a
   texture-backed image snapshot on the same context. No readback for a
   cache hit.
5. **CPU to GPU:** compare implicit upload on draw with explicit
   `gpu::images::texture_from_image`. Charge upload and both resident copies
   where applicable.

Use the destination's normal painter, including [GPU glyph geometry][gpu],
even in upload comparisons. Verify actual backing. Exclude unsupported or
pixel-different cells explicitly. Never reuse mutable scratch behind a live
payload. Keep only the simplest winning representation per measured backend.

## 4. Run two independent reuse experiments

### Scroll containers

[Forced CPU scrolls][visible] compared rows, one captured port and 64 px
strips. On Cards, replacing the overlap with `Src` cut median / p95 by
54.6% / 53.8% on reversal and 43.2% / 35.2% while advancing. Blending the
same strips instead regressed reversal by over 5%. The full visibility
observer also costs over 5% here. Don't ship either as the default policy.

[Automatic CPU overlap][auto-port] now seals reach with the recording,
requires a full opaque overwrite, checks ordered contributors and prices
one candidate without the full observer. On Cards, native changed-frame
median and p95 both fell over 40% on three reuse traces. Jumps, cheap
labels and visible churn got no stores. Reusing the capture allocation
turned a 5.2% live sweep p95 regression into a 19.0% same-build saving.
Against direct without diagnostics, wheel input to binary receipt improved
28.3% / 20.4% on reversal, 24.5% / 21.2% on advance and 27.1% / 19.9% on
sweep (median / p95). These are historical direct-renderer comparisons.
This remains opt-in diagnostics for simple vertical windows. Keep unknown
backdrops, unsupported scopes and uncertain sampling direct.

[GPU port checkpoint][gpu-port]: capture a strict Ganesh subset before
chrome, without borrowing an export between frames. Established automatic
replay on Cards and an invoice ledger on GL, tiled Vulkan and linear
Vulkan PRIME. Both devices passed 6,192 post-handoff frame comparisons
in total. Tiled Cards jumps showed a p95 cost without any stores.

[GPU residency checkpoint][residency]: charge both generations through
completion, cap shared reservations and use Vulkan heap pressure as a veto.
The [paired slice comparison][delta] found **no repeatable speedup**:
10 of 12 Vulkan reuse cases had a slower median. The GL runs overlapped
other builds. Keep the safeguards and selection diagnostic only.

[Warm GPU glyph batches][glyph-batch] cut delivered median and p95 on
all 18 reuse cases versus **both** `73490564` and `c4737219`. Combining
opaque triangles reduces the work of repainting exposed edges. It also
helps jumps with zero hits. This is cheaper drawing, not more pixel reuse.

[Denied renewal][renewal] keeps the verified image usable while stores
back off. At one-image credit, advance and sweep beat `cbe484e6` at median
and p95 on both fixtures and all three GPU paths. No repeatable win at
the default budget.

[Bounded input submission][input] improves headless **delivery**, not GPU
rendering. At default credit, all 12 advance and sweep cases had lower
median and p95 than `b25489e3` and `cbe484e6`. GL ledger reverse did not
improve. More frequent snapshot renewal and overlapping fresh export
allocation with layout were inconclusive and reverted.

[GPU edge pricing][edges] compares `04620f5e` with `c0628b53` twice and
adds a same-build batched control without snapshots. Earlier renewal and
faster glyph lookup help 3 px advance, especially on ledger. Tiled Cards
advance p95 is uncertain. **No general 11 px sweep win:** ledger sweep
stores nearly doubled. Keep `c0628b53` where faster alongside the new
`04620f5e` baseline. Reducing fast-pan copies alone did not reliably help.

[Early GL outputs][ahead] prepare one fresh charged target after credit
return during a burst of overlap hits. `d6ddb844` improves completed GL
sweep and advance median and p95 against both references at default
budget. No Vulkan preparation: inconsistent tails. No preparation with
one-image credit: pending retirement can trigger costly cold bypass.
Use `d6ddb844` for GL reuse and keep earlier references wherever faster.

[Vulkan and one-image retest][retest]: seven of eight default Vulkan
advance and sweep cases had lower median and p95 summaries twice against
`04620f5e`. Tiled ledger sweep still split, several paired results were
weak and constrained tails remained inconsistent. No policy change.

[Lease retirement][relay]: reproduced a frame loss on GL and Vulkan by
holding the release callback after native credit returned. `77e1dc8e`
keeps one unissued frame charged until lease retirement. No incremental
speedup. Keep the fix and recover its cost against `d6ddb844`.

[Private GL refresh][private]: `ff07ab40` refreshes a single charged
texture in place when a second generation cannot fit. In 31 rotating
trios it beat both `77e1dc8e` and `d6ddb844` on Cards and ledger advance
and sweep at both percentiles. Use it as the new one-image GL reference.
Independent repeat: all 124 median and tail pairs beat `77e1dc8e`.
Older references also lost on both targets. Reversal and jumps were
mixed. The default control did not recover the retirement overhead.

**Block rollout on delivery reliability.** Two GL sessions and a tiled
Vulkan session timed out before issue tracing. The reproduced race can
cause this symptom but is not proven to explain those three failures.
Test real pressure, cold denials and live document churn.

- [ ] Hook [Window and selected segments][window] after existing projection.
      Compare direct replay, whole local rows, then fixed content-space strips
      or tiles spanning rows under **equal byte caps**. Keep the port clip,
      translation, thumb, stationary overlays and escaping bands live. Never
      rasterize a document-sized surface or expand selection to fill a cache.

- [ ] Reuse the overlap on integer scroll; draw exposed edges directly until
      complete strips can be built. Key by content coordinates and ordered
      contributing versions, not viewport offset or ordinal alone. Invalidate
      affected old **and** new coverage on edit, move, removal or resize.
      Use guarded edges and nonoverlapping output clips; bypass uncertain
      overlap, seams, fractional phase and nested exposure. Bound residency
      by bytes, not distance travelled.

- [ ] Exercise Cards `30 → 31 → 180 → 181 → 30`, horizontal and nested
      ports, partial first rows, fast reversal, distant jumps, hidden edits,
      reorder, scale changes and a full 20k sweep. Preserve zero warm descendant
      recording/assembly work and installed local hits. Report newly rendered
      versus reused area and prove resident bytes plateau.

### Shared row decoration, different glyphs

- [ ] The [20k fixture][rows] has one native row declaration but 20,000
      distinct branches. Add a decorated version with unique labels. Compare
      direct, per-row subtree and one shared background per **equal resolved
      paint recipe**, followed by each row's own glyphs. Count same-frame
      reuse separately from visible-frame age.

- [ ] Start with the contiguous underlay before the child call; keep borders
      after children, chrome, selection, text, hover and input in their
      original positions. Use shared declarations as lookup hints only.
      Verify exact local geometry, phase, resolved fills/gradients and their
      anchors, radii, shadows, masks, resource versions and target state.
      Never share attachments or callbacks. Force hash collisions, alternating
      styles, one hovered row, inherited changes, different widths and
      all-unique controls. Abandon splitting if direct fills are cheaper.

## 5. Choose layers under two separate budgets

A background shared by 300 rows costs **one allocation but 300 composites**.
One large transparent panel can cost more bandwidth than replaying its few
labels. Limit work per frame separately from bytes held across frames. Spare
memory is not a reason to cache more.

### Compare direct replay, one parent and selected children

Estimate time saved over the same short window for each alternative:

```text
net saving = sum(direct time - hit time) - extra build time
```

Sum over predicted visible uses, not historical hits. Start with the previous
window's matching uses, reset on content change and test the prediction on
held-out traces. Charge the extra cost of a build frame over direct replay
once, including upload and first composite. Count only subsequent uses as
hits. A resident payload needs no build, but can still lose to direct replay.

1. Fit costs per rendering API from the section 3 benchmarks. Estimate direct
   work from recorded commands and glyphs. Price each composite's fixed draw
   and texture-switch cost plus sampled and blended pixels, counting overdraw.
   Don't add overlapping CPU and GPU intervals or require live GPU timers.
2. Fold a bounded shortlist from visible replay bottom-up. For each range,
   compare direct, one cached parent, or direct own ink plus a mix of cached
   and direct children. Never count the same commands twice. Charge shared
   storage and builds once, but price every use. Keep direct and a few
   alternatives. Drop any that cost more time for no saving in bytes or
   composite work.
3. Choose the greatest positive saving that fits both budgets. Cap total
   estimated composite time per frame, **including hits**, separately from
   the new-store limit. Defer builds that would exhaust frame slack. Within
   measurement noise prefer fewer bytes and draws, including no cache.
4. Apply the choice on the next ordinary replay. Recheck versions, visibility
   and remaining budgets in paint order. A parent hit skips its body; a build
   suppresses nested builds. On bypass let children compete. No second tree
   walk, forced redraw or allocation for every document node.

### Adapt GPU residency to actual pressure

The configured `max_bytes` (default 640 MiB) is a ceiling, not a target.
Start with a smaller soft cap in multiples of one physical viewport's color
buffer, bounded by an absolute safety limit and all configured limits.

| Selected presenter | Starting policy to benchmark                          |
| ------------------ | ----------------------------------------------------- |
| Wayland            | Small shared budget; leave room for other clients.    |
| Direct DRM         | Try more only after sustained headroom and real wins. |
| Headless / unknown | Assume sharing.                                       |

Use the actual drawing device, not environment variables or the scanout node.
DRM controls display, not exclusive GPU access: [render clients][drm] can
still compete. Treat unified memory as shared with the CPU on either path.

- On Vulkan, sample [VK_EXT_memory_budget][vk] when available for the heap
  backing the cache. `heapBudget` is a changing process guideline, not free
  VRAM. Don't sum heaps. Reserve room for upcoming target replacement, MSAA,
  video and presentation buffers not yet in `heapUsage`.

  ```text
  headroom = max(0, heapBudget - heapUsage - reserve)
  growth   = max(0, min(soft_cap - charged, share * headroom - pending))
  ```

  `charged` includes resident, reserved and retiring cache bytes. Only
  **new** bytes may draw from a fraction (`share`) of spare headroom;
  existing allocations already contribute to usage. Track reservations
  since the sample (`pending`) across renderers sharing that heap so they
  can't each spend the same allowance. Sweep `share` rather than guessing
  a universal percentage.
- On GL or with missing, ambiguous or stale samples, use the conservative
  cap. Ganesh cache usage describes one context, not available GPU memory.
  Never infer free VRAM from total RAM or require a new driver extension.
- Sample periodically during active rendering, never per node or via GPU
  waits. On low headroom or allocation failure, stop building and trim
  unpinned entries promptly. Resume in small steps after several samples
  above a higher recovery threshold. Without telemetry, back off failed
  allocations and retry within the conservative cap on a later draw. Don't
  let a lost sample raise the cap.

## 6. Qualify rollout

### Ownership

Keep payloads on the [CPU draw worker][worker] or owning GPU context, never
in the mutable tree or BEAM. Don't pin scenes, command banks or video leases.
Reserve checked entry/byte costs before building; account for stride, texture
limits, retained references, replacement overlap, scratch and in-flight GPU
work separately. Picture byte estimates exclude referenced objects; don't
ship an unbounded variant.

Evict stale entries first. Compare LRU with evicting the least expected time
saved per byte. Don't displace a useful entry for a smaller predicted win.
Invalidate on context loss and release on the owner before teardown. Build
offscreen, replay directly on failure. A store never installs pixels or
routes; only successful handoff does.

### Integration

Qualify behind test/benchmark controls first. Wire the existing
[RendererCache][cache] and [PaintLayerCache][limits] through retained
[startup and capabilities][startup]. Respect `enabled`/`:auto`, per-drawn-frame
store cap, entry count, total and single-entry bytes, visible minimum and stale
frames, including zero and tiny budgets. No allocation proportional to user
maxima.

Populate [cache stats][stats] and logs; distinguish whole-target skips,
suppressed descendants, misses, stores, fallback, eviction, timings and CPU/GPU
bytes. Keep unsupported sessions honest and detached trees disabled. No new
public policy knobs.

### Evidence required for each slice

- [ ] Lead with previous slice versus candidate. Publish paired release
      measurements, starting revisions and the decision per workload. For a
      newly covered workload, feed the same input to the previous slice and
      measure its actual behavior, including any direct fallback.

- [ ] Compare cache off, counters only, forced legal stores, visibility alone,
      Compose stops alone and the combined signal. Keep the counters only if
      they improve selection over simple visible reuse. Run cold, warm, churn
      and constrained-cache traces on raster, GL and Vulkan where available.
      Include `paint_rich_500`, `scroll_rich_500`, `text_rich_500`, mixed
      animation, active video, resize and sparse edits. Use at least 31
      alternating paired release runs for decisions; publish source/fixture
      hashes, hardware, flags, raw samples and rejected variants under
      `plans/checkpoints/performance/`.

- [ ] Find the point where more layers slow the frame. Sweep 1, 8, 64 and
      512 composites at fixed total area, then vary area and alpha overlap
      at fixed count. Compare shared and unique images, one parent, selected
      children and direct replay. Include selection overhead. On small scenes
      compare the shortlist with exhaustive legal choices offline. Prefer
      the simpler policy if the extra selection work doesn't pay for itself.

- [ ] Sweep soft caps of 0, ½, 1, 2 and 4 viewport buffers and vary the
      composite allowance independently. Compare fixed and adaptive budgets
      on Wayland and DRM, idle and with a competing GPU client. Inject low,
      stale and oscillating budgets, concurrent viewports and resize spikes.
      Track composites, blended pixels, peak live and pending bytes, trims
      and rebuilds. Require prompt backoff, no eviction/rebuild loop and a
      repeatable p95 win before choosing a larger budget. These sweep values
      are experiments, not defaults.

- [ ] Report median/p95 tree, seal, CPU draw, build, hit, submit and delivered
      frame latency, missed frames, [GPU elapsed][timers] with sample coverage,
      uploads/readback, evictions, peak bytes and work avoided. Separate host
      recording from device completion. For direct cost `D`, extra build-frame
      cost over direct `B`, and hit cost `H`, require `D > H` and enough
      subsequent hits to repay `B / (D − H)`. Validate against entire traces,
      not hit rate. Require a reproducible real workload win; investigate
      control regressions over 5% and leave the path off if unresolved.

- [ ] Compare full same-backend frames byte-for-byte on miss, hit, eviction
      and fallback. Include [text phase][phase], alpha, [clip-only changes,
      media replacement and video-only frames][panel], remount, context
      recreation and forced failures. Check [stalled/rejected handoffs][stages],
      pinned readers, capture, clicks and callback-only changes. Exit ghosts
      must visibly depart with **no input anywhere in the subtree**. A
      mismatch keeps that case direct.

- [ ] Fund optional metadata on live and detached paths before acceptance;
      preserve [allocation gates][alloc], normal-limit 20k delivery and
      one/five-reader overlap. No new tree walk or heap traffic during fitting
      compute/seal. Run `cargo test --locked`, strict Clippy and `mix test`
      with matching builds, plus CPU-only, stage-probe and available GPU
      controls. Record the decision and update [parity][parity] only after
      qualification.

[recordings]: retained-scroll-composition.md
[worker]: ../native/emerge_skia/src/session/tree_actor.rs
[old]:
  ../guides/internals/layout-refresh-render-flow.md#renderer-paint-layer-cache
[cargo]: ../native/emerge_skia/Cargo.toml
[bench]: ../bench/README.md
[showcase]: checkpoints/performance/showcase-4k.md
[forced]: checkpoints/performance/forced-layer.md
[flat]: checkpoints/performance/automatic-panel.md
[vk-fix]: checkpoints/performance/vulkan-prime-composition.md
[tiled]: prime-modifiers.md
[trace]: ../native/emerge_skia/src/tree/tests/layer_probe.rs
[visible]: checkpoints/performance/visible-scroll.md
[auto-port]: checkpoints/performance/automatic-port.md
[gpu-port]: checkpoints/performance/port-gpu.md
[residency]: checkpoints/performance/port-residency.md
[delta]: checkpoints/performance/port-slice-delta.md
[glyph-batch]: checkpoints/performance/port-glyph-batch.md
[renewal]: checkpoints/performance/port-renewal.md
[input]: checkpoints/performance/port-input.md
[edges]: checkpoints/performance/port-edges.md
[ahead]: checkpoints/performance/port-ahead.md
[retest]: checkpoints/performance/port-quiet.md
[relay]: checkpoints/performance/port-relay.md
[private]: checkpoints/performance/port-private.md
[layers]: ../native/emerge_skia/src/tree/layers.rs
[paint]: ../native/emerge_skia/src/tree/paint.rs
[scroll]: retained-scroll-composition.md#measured-work-cards--view-source
[local]: ../native/emerge_skia/src/tree/paint/recording/local.rs
[bindings]: ../native/emerge_skia/src/tree/paint/recording/bindings.rs
[replay]: ../native/emerge_skia/src/tree/paint/recording/replay.rs
[opacity]: ../native/emerge_skia/src/tree/paint/opacity.rs
[gpu]: ../native/emerge_skia/src/tree/paint/gpu.rs
[window]: ../native/emerge_skia/src/tree/paint/recording.rs
[rows]: shared-element-attributes.md#evidence-what-actually-repeats
[drm]: https://docs.kernel.org/gpu/drm-uapi.html#render-nodes
[vk]: https://docs.vulkan.org/spec/latest/chapters/memory.html
[cache]: ../lib/emerge/config/renderer_cache.ex
[limits]: ../lib/emerge/config/paint_layer_cache.ex
[startup]: ../native/emerge_skia/src/session/mod.rs
[stats]: ../native/emerge_skia/src/session/stats/schema.rs
[timers]: gpu-timers.md
[phase]: ../native/emerge_skia/src/tree/tests/text_phase.rs
[panel]: ../native/emerge_skia/src/tree/tests/warm_panel.rs
[stages]: ../test/emerge_skia/stage_isolation_test.exs
[alloc]: ../native/emerge_skia/src/tree/tests/allocations.rs
[parity]: api-parity.md
