# Cache rendered subtrees where draw changes stop

**Proposed · base `4ef55fe0`.** When a clock changes next to a static panel,
draw the clock and composite the panel once, not every glyph inside it. When
the panel itself fades, reuse its pixels and change only the group alpha.
When its title changes, never show the old title.

The first deliverable is a **direct-render baseline and a trace of these
boundaries**, not a cache enabled by default.

[Retained recordings][recordings] already avoid rebuilding commands.
[Whole-target reuse][worker] can skip identical drawings. This work targets
**executing unchanged parts of a changed drawing**. Keep both optimizations.
Don't restore `main`'s [own-run heuristics][old], add widget hints or change
EMRG.

## 0. Establish the baseline before changing replay

- [ ] Register a retained `renderer` Criterion target gated by
      `bench-diagnostics` in [Cargo.toml][cargo]. `autobenches = false`;
      the historical target in [bench/README.md][bench] is not runnable on
      this branch. Start with **only** the harness on the base revision.
      Save `render_cache_before` and `drawing_opt_before` with
      `--save-baseline`; repeat with `--baseline` before landing. Use
      `scripts/performance-lock.sh exclusive` for measurements, `shared`
      for builds/tests.

- [ ] Replay deterministic sequences of sealed scenes on a fresh or cleared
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

3. Try the **highest eligible stable subtree** after `N` such observations
   and the configured visible-frame minimum. A hit skips its entire body;
   a build suppresses nested builds. On bypass or a changing parent, continue
   normally so stable children can win. Age out unseen evidence with the
   cache. Sweep `N = 1, 2, 4, 8` offline; no per-widget scores or per-node
   timers.

**Trace gate:** after mount and three clock updates, root and clock have
three updates each; the untouched panel has zero updates and three visible
reuse opportunities with storage disabled. A title edit resets only affected
bodies; a hit-only patch changes no draw evidence. Force a draw request that
composes equal: one `stop`, no parent wake or manufactured reuse.

Start with a bounded trace; carry useful hints on the next ordinary seal,
outside `Scene::same_drawing`. Don't enlarge every document slot just to
count.

## 2. Make one whole-subtree substitution correct

- [ ] Start at [Local::draw_with][local] for a self-contained selected body
      **including its ordered children**. Ordinary non-scroll panels can
      instead be flattened by `Output::pack`. For those, mark balanced
      contiguous command ranges during existing packing, with an exclusive
      end for skipping in `replay_inner`. Resolve markers after empty or
      single-image group folding. Keep one command stream, not a second
      render tree. Test both paths before claiming general subtree reuse.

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

## 5. Bound cost and qualify rollout

### Ownership

Keep payloads on the [CPU draw worker][worker] or owning GPU context, never
in the mutable tree or BEAM. Don't pin scenes, command banks or video leases.
Reserve checked entry/byte costs before building; account for stride, texture
limits, retained references, replacement overlap, scratch and in-flight GPU
work separately. Picture byte estimates exclude referenced objects; don't
ship an unbounded variant.

Evict stale then least-recently-used entries. Invalidate on context loss and
release on the owner before teardown. Build offscreen, replay directly on
failure. A store never installs pixels or routes; only successful handoff
does.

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

- [ ] Compare cache off, counters only, forced legal stores, visibility alone,
      Compose stops alone and the combined signal. Keep the counters only if
      they improve selection over simple visible reuse. Run cold, warm, churn
      and constrained-cache traces on raster, GL and Vulkan where available.
      Include `paint_rich_500`, `scroll_rich_500`, `text_rich_500`, mixed
      animation, active video, resize and sparse edits. Use at least 31
      alternating paired release runs for decisions; publish source/fixture
      hashes, hardware, flags, raw samples and rejected variants under
      `plans/checkpoints/performance/`.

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
