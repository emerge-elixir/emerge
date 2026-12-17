# Retained renderer: port overview

The target is what an application can do on Emerge `main`
(`aef5e42fc789c396505f85c34810b2ca9c008586`). On the retained renderer an app can
mount a viewport, draw and update a tree, and navigate or manipulate what was actually submitted.
It **cannot** yet run the full `main` UI or renderer API. A viewport may [warn and skip known missing features](unsupported-renderer-features.md); strict rejection remains the default. The
[API parity tracker](api-parity.md) lists the remaining work. [Scroll clipping and automatic paint virtualization](scroll-paint-visibility.md) keeps the full layout but prepares only candidate rows for draw and hit packing. The [static Size qualification](size.md) covers document blocks and floats, height shares through nested containers, Row wrap charges and retained-only column packs. It supersedes the [special Row scheduler](row-independent-turn.md#result) while retaining its geometry controls. The [transform](static-layout-transforms.md) and [Image](image-sizing-and-codecs.md) checkpoints cover rotated slots, installed inverse hits, aspect and still codecs.

| What works now | Boundary |
| --- | --- |
| `use Emerge`: mount, render, rerender, configure, receive raw input and route clicks; direct renderer startup, status, capture and shutdown | Ordinary binary headless, Wayland and DRM sessions. Input uses the **last successfully submitted frame**, not the last accepted tree. |
| **12 of 13** `main` element kinds: `el`, `text`, `none`, `row`, `column`, `wrapped_row`, `paragraph`, `text_column`, `image` (including `svg/2`), `text_input`, `multiline` and `slider`; **one addition: `wrapped_column`** | [Paragraphs](checkpoints/layout/paragraph.md) wrap direct Text and El→Text between words, keep [inline blocks](../test/emerge_skia/inline_blocks_test.exs) together and align each line. [TextColumn](checkpoints/layout/text-column.md) carries side floats across paragraphs and clears them before ordinary blocks. Standalone Text is single-line and [aligns ink inside its offered box](../test/emerge_skia/text_alignment_test.exs). [Text fields, multiline editors and sliders](input-parity.md) use installed geometry for input. [PNGs](checkpoints/layout/raster-images.md) and [JPEGs](checkpoints/layout/jpeg.md) support intrinsic/aspect sizing, contain/cover and static image or enclosing El opacity. JPEG sizing follows EXIF display orientation. [Fitted decode](checkpoints/layout/sized-rasters.md) grows the retained bitmap on demand and reuses it for smaller draws. [SVG leaves](../guides/tutorials/use_assets.md#tint-an-svg) share a vector picture across sizes, including when an authorized file and inline bytes contain the same art. [Image paint rotation/scale, GIF frame zero and file backgrounds](images-and-svg.md) also work. [Bounded Image lengths and height-driven widths](image-sizing-and-codecs.md) use an independent height or a placement-only width. Raster workers decode Windows `BI_RGB` BMP (1/4/8/24 bpp) and still WebP; neither requires runtime conversion. `Input.button/2` builds an `el`. |
| Static widths/heights and linear layout | The viewport offers both axes without moving an [aligned root](../test/emerge_skia/root_alignment_test.exs) away from `(0,0)`. A [direct child of El](../test/emerge_skia/el_child_alignment_test.exs) can override the host's alignment on either axis. Row and Column share the main axis; wrapped forms share it **per group**. [Start, center and end groups](../test/emerge_skia/linear_zones_test.exs) use each settled line or column without reordering paint or clicks. All four layouts can [distribute even gaps](../test/emerge_skia/linear_even_spacing_test.exs) within each group on a pixel or fill-bearing main axis. Authored spacing still decides wrap breaks. [El, Text and None ignore the even-spacing flag](../test/emerge_skia/inactive_even_spacing_test.exs). Cross-axis alignment uses the padded host or each wrapped group. Static lengths can combine pixels, content and multiple fills. A WrappedColumn can fit the occupied widths and gaps after grouping its children; it cannot use a share that depends on [that very packed width](size.md#s7-real-feedback-and-the-closing-audit). |
| [Nearby panels](nearby-layers.md) | All six slots use the host's local border box without taking ordinary layout space. Sibling menus share a layer; their tooltips sit above both, below an ancestor's overlay. [Layout after host placement](nearby-layout-scheduling.md) gives packed columns, height-sized images and reflowed paragraphs their final slot offers. An inline `el` anchors one panel per declaration across all its aligned lines. A scrolling row's directional panels can escape while their respective edges are visible. `in_front` follows the whole box. A hidden panel neither draws nor takes hits. Port-owned panels stay stationary; `clip_nearby()` clips both. |
| [Scrolling](scrolling.md) and [other scroll inputs](other-scroll-inputs.md) | Scroll a bounded container by wheel, track/thumb, mouse or touch pan, arrows, page or endpoint keys. Tab can reveal an offscreen stop through nested ports without making it a pointer target. Fast [mouse and touch content pans](pan-release-physics.md) coast after release. [Inherited scroll options](inherited-scroll-options.md) select coast, elastic edges, rail and thumb appearance per port. Fraction bindings, keyed jumps and echo protection use the same controller. [Retained scroll composition](retained-scroll-composition.md) moves the content without rebuilding unchanged draw or hit programs. Editor scrolling is separate. |
| Layout rotation vs transforms that preserve sibling layout | `UI.rotate/1` reserves and draws a turned block or float. On a [paragraph span](inline-layout-rotation.md), it turns the phrase and its click target and reserves the rotated footprint on the line, so following text can move or wrap. `Transform.rotate/1` turns the ink and hit regions without changing sibling layout. [Local clicks](../test/emerge_skia/static_transforms_test.exs) follow the installed shape and clips; opacity alone doesn't move or disable a target. |
| **19 of 19** element `on_*` listeners on binary headless and retained Wayland | [Mouse, click and drag](../test/emerge_skia/installed_listeners_test.exs) use local positions; swipes include endpoints and duration. Scroll sends fractions. [Editors and sliders](input-parity.md) send text or numeric changes. Focus, blur, press and focused key bindings deliver the stored message unchanged. Hover, pressed and focus styling need no callback. |
| **6 of 6** binary headless pixel formats: RGBA8888, BGRA8888, RGB888, Gray8, Gray2, BW1 | Raster `VideoInterop.Frame` and installed-frame RGB/RGBA or PNG capture. [Packed grayscale](checkpoints/grayscale/README.md) supports BW1 polarity and optional picture dithering that preserves text ink. |
| [Renderer diagnostics](retained-renderer-stats.md) | `logs: [:stats]` logs five-second windows of tree, draw, handoff and input timings on binary headless and Wayland. Includes idle windows without a redraw. `stats: true` alone collects silently. [GPU elapsed measurements](gpu-timers.md) distinguish the device interval from host calls on supported OpenGL and Vulkan renderers. |
| Wayland CPU (`wl_shm`), OpenGL and Vulkan | Compositor pixels and seat input on all three. An isolated seat checked installed coordinates across a 1.0→1.5 configure on shm and AMD hardware GL/Vulkan. Vulkan synchronization controls ran there; broader hardware coverage and physical scanout remain unverified. |
| [DRM raster, OpenGL and Vulkan](drm-retained-presenter.md) | KMS leases and blocking atomic handoffs; EGL/GBM and Vulkan DMA-BUF pixel checks on a render node without modesetting. Physical output qualification is separate. |

These counts have different denominators. There is no meaningful overall API
percentage: a color constructor, a listener and a display backend are not equal
units of work. The [remaining Mix failures were fixed](remaining-test-failures.md), but a green suite does not establish parity. The [deleted Rust test audit](retained-rust-test-audit.md) separates old implementation checks from observable behavior, links retained witnesses and prioritizes missing regressions.

**Next storage priority:** [Retained computation pools and draw reservation](retained-computation-pools.md). Build on [v11 shared declarations](shared-element-attributes.md): the [measure/ownership pilot](checkpoints/performance/measure-pool-pilot.md) landed first. [Typed window demand and pinned-reader pricing](checkpoints/performance/draw-bank-admission.md) reduced 20k recording credits to 4.53 MB. Applying [key headroom once](checkpoints/performance/base-workspace-ledger.md#after-applying-key-headroom-once) reduced cold 20k base backing to 346.39 MiB; the [funded base price and display-only live scratch](checkpoints/performance/base-workspace-ledger.md#normal-limit-delivery-with-funded-base-stores) now pass the normal-limit 20k public delivery gate at 468.73 MiB of credit. [Port-owned hit composition](port-owned-hit-composition.md#measured-checkpoint) reduces the grant to 436.73 MiB; the [new genuine-replacement listener floor](checkpoints/performance/clickable-rows-memory.md#focus-packing-and-fitting-rule-edits) is 14.69 MiB (strict peak still unproven). The [installed profile](checkpoints/performance/clickable-rows-memory.md#v11-installed-profile-disposable-raised-limit-build) is the baseline for both tracks.
[Responsive full-size demo tabs](framed-content-rows.md) also pass normal-limit delivery, including a same-session 20k Notes → 5k Departures → Notes round trip.
**Tab-switch latency:** [Bulk reconciliation](checkpoints/performance/bulk-reconciliation.md) reduces warm producer time by 52% toward Departures and 39% toward Notes; the [full-switch profile](checkpoints/performance/full-tab-switch.md) separates it from native apply and layout.

**Workspace demand:** [Price paragraph and editor contributions][demand]
without a new tree pass or reduced input limits.

[demand]: retained-workspace-demand.md

**Rendering cost (in progress):** [Cache rendered subtrees][cache-plan] to
reduce changed-frame delivery time with each successive slice. See the
[automatic flat panel comparison][flat], [batched GPU scroll timings][edges]
and [GL delivery gains and unresolved timeouts][ahead].

[cache-plan]: retained-render-cache.md
[flat]: checkpoints/performance/automatic-panel.md
[edges]: checkpoints/performance/port-edges.md
[ahead]: checkpoints/performance/port-ahead.md

**Editable tables:** [Single-line editor storage](editor-allocation.md) supports the tested 200-row editable tables under the default limits, with installed input and pinned scene ownership preserved.

**Hit testing:** [Windowed hit matching](windowed-hit-matching.md) seeks ordered packed rows inside port-owned storage and retains reverse scans for small or uncertified windows. See the [paired measurements](checkpoints/performance/windowed-hit-matching.md). The [Rust hit-buffer implementation](rust-hit-buffer-reservation.md#implemented-size-the-hit-cache-from-the-scroll-window) prices visible windows from the port aperture and eliminates mutable per-key hit programs on the simple path. The [installed Rust listener floor](checkpoints/performance/base-workspace-ledger.md#after-applying-key-headroom-once) is now below 20 MiB; the combined peak is not yet established. The [20k memory checkpoint](checkpoints/performance/field-notes-memory.md) distinguishes hit-pool reservation from process RSS; [recording residency](scroll-recording-residency.md) addresses a separate cost.

## How we work

The [live tree isolation checkpoint](checkpoints/performance/tree-owner-isolation.md) compares accepted edits, installed frames and input during a stalled handoff. It also records the higher cost of unstalled edits.

The [snapshot reconciliation work](reconciliation-and-diffing.md) changes producer bookkeeping, not the viewport API. Its [checkpoint](checkpoints/performance/snapshot-diff.md) separates diff time, allocation and delivered frames.

Select **one observable behavior** from the tracker. Record its `main` reference,
expected result and how to observe it. After it is delivered, update the coverage
above, retire that item, and remove its plan. Do not queue several active ports
or keep finished plans here.

Keep the [decision record](../guides/internals/retained-decisions.md) when the
implementation route **or** behavior differs from `main`. Put user-visible deltas
in [changelog candidates](../guides/internals/retained-changelog-candidates.md),
including intentional changes as such. Those two records outlive any plan.
