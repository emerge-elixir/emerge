# Public API parity with main

Emerge has one layout engine. It sizes and places elements before any renderer executes the shared Skia draw commands. Layout support is tracked by element and rule, not by renderer or OS.

**Latest change:** [A scrolling item's visibility gates its Nearby menu](scroll-paint-visibility.md#current-nearby-rule-test-the-anchor). A directional menu may extend beyond the port until its attachment edge leaves. The [sparse draw/hit window](scroll-paint-visibility.md#implementation-and-verification), full layout and [host-first Nearby scheduling](nearby-layout-scheduling.md) are unchanged. [Keyboard, focus reveal and direct touch](other-scroll-inputs.md) still use the installed frame; Tab order does not depend on pointer visibility.

**Linux test results:** [Input verification and named failure comparison](other-scroll-inputs.md#verification). Private Wayland seat input is checked separately from binary headless injection; these are not physical touchscreen or scanout tests.

**Upstream PRs:** Rotation was new to retained. Two results deliberately correct pinned `main`: a turned bitmap no longer paints into the exposed corners ([#122](https://github.com/emerge-elixir/emerge/pull/122)), and a rounded mask borrowed from the image's host turns with the art instead of cutting off its tips ([#123](https://github.com/emerge-elixir/emerge/pull/123)). Independent ancestor clips stay fixed; clicks follow the installed shape. These were [checked against `main`](images-and-svg.md#rotation-clips-and-installed-input), not cherry-picked. The [scroll visibility checkpoint](scroll-paint-visibility.md) adopted [#124](https://github.com/emerge-elixir/emerge/pull/124) for moving overlays. The [current policy](scroll-paint-visibility.md#current-nearby-rule-test-the-anchor) deliberately replaces that blanket clip with an attachment-visibility test. Ordinary shadows keep the enabled scroll-axis clips; transformed cards keep the stationary clip of their containing Row. The separate `../wayland_cards` demo exposes the image changes in **Image pose**, **Row height** and **Backdrop**.

**Reference:** `main` at `aef5e42fc789c396505f85c34810b2ca9c008586`.
See the [overview](README.md) for what works and the [decision record](../guides/internals/retained-decisions.md)
for intentional differences. **Partial** means the stated subset works;
**missing** means no retained implementation; **verify** means the behavior
has not yet been demonstrated on the target.

## UI declarations, layout and events

Scope: `use Emerge.UI` and its 16 helper modules (140 public function/macro
arities including defaults); 13 wire kinds and 79 attribute tags on `main`.
Aliases, constructors and tags are not independent units of implementation.
The [DSL](../lib/emerge/ui.ex), [attribute codec](../lib/emerge/engine/attr_codec.ex),
[retained decoder](../native/emerge_skia/src/tree/wire.rs) and
[shape dispatch](../native/emerge_skia/src/tree/shapes.rs) distinguish what can
be expressed from what can be drawn or receive input. **12 of 13** `main` kinds
have retained support, including the two editors and the slider. `svg/2` uses the existing Image kind; `wrapped_column/2` is a
retained-only addition. The [alignment roadmap](alignment.md) separates implemented box, inline, Nearby and scrollable Column sites from editor work.

### Image sources and sizing

`image/2` accepts [PNG](checkpoints/layout/raster-images.md), [EXIF-oriented JPEG](checkpoints/layout/jpeg.md), Windows `BI_RGB` BMP (1/4/8/24 bpp), GIF frame zero, still WebP and self-contained SVG. Leaf sources can be logical `priv/` names (strings, `~m` or `path/1`), authorized absolute files via `path/1`, or encoded bytes via `binary/1`. Renderer-local `{:id, id}` lookup was [removed by design](../guides/internals/retained-decisions.md#d21-declare-artwork-by-source-not-cache-id), not left to port. `svg/2` requires SVG and supports [solid or gradient tint](../guides/tutorials/use_assets.md#tint-an-svg). An authorized file and identical inline bytes [share a resident picture](../native/emerge_skia/src/tree/tests/svg_pictures.rs) across sizes, fits, tints and poses; reuse does not bypass authorization.

A literal pixel axis and automatic opposite axis use display aspect inside the insets. `min` and `max` are lengths, not literal pixels: 200×100 art at `width(px(40))` is 40×20, but at `width(min(px(40), px(100)))` it is 40×100 with automatic height. A fill allocation can drive the opposite content axis, including its bounds. `height(fill())` uses the offering site: an available height, an assigned group share, unbounded space for a document block or measured demand for a float. A content Column retains the Image's intrinsic width minimum without forcing its placed Image to that width. A pending Image supplies no ratio. [Aspect examples](image-sizing-and-codecs.md#2-automatic-width-from-an-allocated-height) · [nested and post-wrap shares](size.md#s4-column-shares-after-independent-sibling-reflow).

The [reference comparisons](image-sizing-and-codecs.md#red-controls-before-implementation) are one-shot raster exports on Linux. The three indexed BMPs matched PNG on pinned `main`; VP8, VP8L and VP8X+alpha instead matched missing art. The [WebP regression](../test/emerge_skia/still_images_test.exs) uses independently decoded reference PNGs. Installed capture, compositor pixels and routed local clicks were [checked separately](image-sizing-and-codecs.md#linux-qualification).

### UI coverage and remaining gaps

#### Implemented

- **Elements:** `el`, `text`, `none`, `row`, `column`, `wrapped_row`, `paragraph`, `text_column` and `image` (including `svg/2`). `wrapped_column/2` is a retained addition.
- **Static sizing (`Size`):** Document blocks and floats resolve [both axes](../native/emerge_skia/src/tree/tests/dimensions/sites.rs). Rows and columns divide space per group; paragraphs [wrap once at their final width](size.md#s5-row-charges-and-wrappedrow-membership).
  [Inline widths](size.md#s2-document-and-paragraph-floats) can affect paragraph size without setting word height. The engine rejects [circular packs](size.md#s7-real-feedback-and-the-closing-audit) without changing the accepted tree or installed hits. The nine shared kinds accepted all 51 Size reference declarations; [48 matched the sampled raster measurements](size.md#reference-differences). `wrapped_column/2` has explicit expected sizes, not a `main` oracle.
- **Spacing and alignment (`Space`, `Align`):** Padding, fixed or [even gaps](../test/emerge_skia/linear_even_spacing_test.exs), and [main- and cross-axis alignment](../test/emerge_skia/linear_zones_test.exs) work per line or column.
  A [paragraph span](inline-layout-rotation.md#vertical-alignment-on-one-line) aligns to the top, center or bottom of its own line, including beside a layout-turned phrase. An [El child](../test/emerge_skia/el_child_alignment_test.exs) can override either axis; an [aligned root](../test/emerge_skia/root_alignment_test.exs) stays at the origin. [Inactive even spacing](../test/emerge_skia/inactive_even_spacing_test.exs) and snap flags do not add geometry or font rounding.
- **Nearby:** `behind_content` lies between the host's backdrop and content. `above`, `below`, `on_left`, `on_right` and `in_front` escape ordinary ancestor clips but respect the viewport and explicit `clip_nearby/0` clips. Each directional panel requires a visible segment of its attachment edge; `in_front` requires a visible part of the host box. Port-owned panels stay stationary. The panel aligns on its active axes, follows its host's pose, and does not move ordinary siblings. [Ordered mounts, installed pixels, blockers and local clicks](nearby-layers.md#verification-and-limits).
  [Inline blocks](../test/emerge_skia/inline_blocks_test.exs) wrap whole and anchor all six positions on their aligned border box. In `el(attrs, text(...))`, the `el` owns the mount. A `below` menu starts at the bottom of the wrapper's aligned continuations, not the bottom of the paragraph. Gaps are not wrapper hits. `text/1` takes a string, not attributes; a raw wire mount on the inline Text itself is still rejected. [Geometry, rewrap and undo](nearby-layout-scheduling.md#geometry-controls).
- **Static layout rotation (`UI.rotate/1`):** Blocks and floats occupy their [turned border box](static-layout-transforms.md#layout-controls). A [Row or WrappedRow](size.md#s5-row-charges-and-wrappedrow-membership) uses the independently measured wrapped height when dividing space between siblings. On [inline Text or El→Text](inline-layout-rotation.md#reference-cases), the rotated phrase contributes its width and height to the line; its decoration, ink and hit region turn together.
- **Static `Transform`:** Translation, rotation and uniform scale are **transforms that preserve sibling layout**. [Base and interaction transforms](../guides/internals/retained-decisions.md#d40-compose-layout-and-paint-transforms) compose after layout rotation and scale on the same element. Ink can overlap a sibling; [clicks follow the installed shape and clips](../test/emerge_skia/static_transforms_test.exs), including on paragraph spans. Negative scale reverses both axes; zero scale removes ink and hits. `alpha/1` changes opacity, not hits.
- **Images:** Bitmap and SVG leaves support [intrinsic size, aspect ratio and fill](#image-sources-and-sizing). BMP support is limited to the listed `BI_RGB` formats, GIF to frame zero and WebP to still images.
- **Decoration (`Color`, `Background`, `Border`):** Boxes and [inline spans](../test/emerge_skia/paragraph_border_test.exs) support solid and [gradient fills](../test/emerge_skia/gradient_test.exs), per-edge widths, per-corner radii, solid/dashed/dotted borders, inner and outer shadows, and glow.
  [File backgrounds](images-and-svg.md#file-backgrounds-and-tiling) fit or tile on all block owners, including images, SVGs, video, editors and sliders. Foreground sizing and fit are independent. Inline paragraph spans reject file backgrounds.
- **Fonts:** [Renderer-local registrations](fonts.md) support exact weight/slant variants, fallback and idle replacement without changing the application revision. Installed input and old scenes retain their own metrics. Bundled sans-serif and mono aliases remain available. Standalone text and editors support signed letter/word spacing; paragraph fragments keep their reference word widths. Text supports solid or gradient ink, underline and strike. [Single-line Text](../test/emerge_skia/text_alignment_test.exs) and [paragraph lines](../test/emerge_skia/paragraph_alignment_test.exs) have distinct alignment rules.
- **Scrolling (`Scroll`):** `scrollbar_x/0`, `scrollbar_y/0`, fraction or keyed `scroll_x/1` / `scroll_y/1`, wheel, pointer pan, track and thumb input. `Event.on_scroll/1` routes native progress independently of raw input. [Echoes, resize, nested regions and held frames](scrolling.md#verification).
- **Keyboard and gestures:** [Tab/Shift+Tab, one-time mount focus, arrows, paging and endpoints](other-scroll-inputs.md) use installed controls and their scroll ancestry. `on_focus`, `on_blur` and `on_press` deliver payload-free messages. Enter activates a focused press handler. [Focused key bindings](input-parity.md#step-3-focused-keys-and-button-activation) match installed down/up/press routes independently of raw subscriptions. `on_click`, `on_drag` and four directional swipes deliver local positions; a captured pan cannot click. `Input.button/2` builds an El, not a separate element type.

- **Element mouse listeners:** [Step 9](input-parity.md#step-9-element-mouse-listeners) routes down/up/move/enter/leave with listener-local positions on binary headless and retained Wayland. A stationary pointer can cross a target on frame installation without a move callback.

- **Single-line input:** [Step 1](input-parity.md#step-1-single-line-controlled-edit) mounts `Input.text/2`, inserts a text commit and reconciles the binary `on_change` echo. [Step 2](input-parity.md#step-2-single-line-selection-and-editing) adds scalar caret movement, pointer selection, horizontal reveal, deletion and display-local clipboard commands. [Step 6](input-parity.md#step-6-wayland-text-composition-and-clipboard) connects ordinary Wayland keyboard text, text-input-v3 and the seat clipboard to both editors.

- **Multiline geometry:** [Step 4](input-parity.md#step-4-multiline-geometry) wraps one editor leaf at its final inner width. Automatic height follows edits and resize; fixed-height fields clip without moving their siblings. Installed rows drive selection paint and pointer lookup. [Step 5](input-parity.md#step-5-multiline-editing-and-internal-scrolling) adds newline insertion, wrapped-line navigation, cross-line selection and editor-local caret reveal. [Explicit scrollbars](../test/emerge_skia/multiline_scroll_test.exs) use the wrapped extent and let users scroll independently of a stationary caret.

- **Sliders:** [Step 7](input-parity.md#step-7-slider-declaration-and-layout) places the track, filled track and thumb at the normalized authored value. Slot children retain their own routes. [Step 8](input-parity.md#step-8-controlled-slider-interaction) adds capture, focused keys and numeric `on_change` on the installed control.

- **Interaction styles:** [Step 10](input-parity.md#step-10-interaction-styles) combines hover, focus and pressed properties on binary headless and retained Wayland. Styling is independent of callbacks, focusability and capture.

- **Virtual keys:** [Step 11](input-parity.md#step-11-virtual-keys) routes tap, hold and repeat to installed controls without taking editor focus.

- **Evdev remote keys:** [Step 12](input-parity.md#step-12-linux-evdev-remote-keys) maps the five reported codes in the DRM input owner and verifies the public atoms independently on binary headless.

#### Remaining

- **Physical CEC remote:** Verify kernel code delivery and application events on a DRM host. The retained DRM host now links the input owner; its unit tests do not certify physical remote delivery.

- **Text inputs (`Input.text/2`, `Input.multiline/2`):** Verify candidate placement, typing and cut/paste on a **physical** Wayland seat with a real IME. Socket protocol and headless tests do not establish this.
- **Video (`video/2`) — partial:** [Retained video status and evidence](video-element.md). Named targets fit the latest owned binary frame in the installed scene without a tree patch. DRM Vulkan accepts device-probed linear DMA-BUF formats via a synchronous owned snapshot. [Wayland and DRM OpenGL](direct-gl-video.md) and Wayland Vulkan directly sample pixel-qualified linear packed frames and explicit-modifier NV12 in the UI draw. Long-lived pictures can incur a separately counted GPU retention copy; unsupported layouts have no host fallback.
- **Animation (`Animation`), partial:** [Regular motion](checkpoints/animation/transforms.md) on `el` samples movement, paint scale, rotation and alpha together. [Pixel width and height](checkpoints/animation/pixels.md) reflow through the ordinary layout passes on non-scrollport owners. [Regular material tracks](checkpoints/animation/materials.md) cover the Showcase SVG tint and shadow loops. The [Showcase sidebar](checkpoints/animation/sidebar.md) uses a pixel-width `change` policy whose interruption starts from the displayed value. The [expanding labels](checkpoints/animation/labels.md) reflow on text-only edits or changed font metrics. The [accordion](checkpoints/animation/accordion.md) follows wrapped paragraph height and charges the following row on each sample. Layout rotation requires fixed axes; paint transforms do not. A [mount-only entrance](checkpoints/animation/enter.md) can translate and fade an `el`. [Detached exit declarations](checkpoints/animation/exit-export.md) do not change one-shot pixels. The [live card exit](notification-dismissal.md) translates or fades an inert layout participant until terminal installation. Remaining: other `animate` fields and combinations, interaction overrides on the animated owner, broader enter, exit and other `change` policies. Symbolic length transitions still need resolved parent allocations. Hit tests must follow moving elements, and frames must be paced until the animation reaches its endpoint and becomes idle.

## Viewports, configuration and renderer services

Scope: [Emerge](../lib/emerge.ex), [Emerge.Input](../lib/emerge/input.ex),
`Runtime.Viewport`, `Runtime.CodeReloader`, `Assets.Path`/`Ref`, all 19
[Config records](../lib/emerge/config) including `%Emerge.Config{}`, and the
24 documented function arities of [EmergeSkia](../lib/emerge_skia.ex) on `main`.

- **Already usable:** `use Emerge` supplies `start_link/0,1` and `child_spec/1`;
  `mount/1`, `render/0,1`, `config/1,2`, `renderer/1`, `rerender/1`,
  `handle_input/2`, `handle_info/2` and `handle_close/2` have ordinary viewport
  paths. The default/custom payload wrapper and code reload (`notify_source_reloaded/0,1`,
  `CodeReloader.start_link/1`, watcher/compiler options) are BEAM contracts;
  [adapter/lifecycle](../test/emerge/viewport_lifecycle_test.exs) and
  [reloader tests](../test/emerge/code_reloader_test.exs) are not proof of an
  unported listener or platform. `Config.Runtime` health checks, custom adapter
  and `adapter_opts` are distinct from DRM startup retries.
- **Live binary headless and Wayland:** native edit success means applied to the
  preceding accepted revision, not displayed. A busy edit is not queued. The
  viewport retries from its accepted state on credit. [Stage tests](../test/emerge_skia/stage_isolation_test.exs)
  check both selections: ready B can install while C is still drawing, and a
  completed C can supersede an unclaimed B. Only the installed frame supplies
  capture, hit geometry and callback routes. Detached trees and one-shot
  exports do not use this pipeline. [Tree-owner cutover checks](checkpoints/performance/tree-owner-isolation.md#qualification-and-reproduction).
- **Already usable on the supported outputs:** `start/1`, `running?/1`,
  `stop/1,2`, `renderer_status/1`, `renderer_info/1`, `config_status/1`,
  `set_input_target/2`, `set_log_target/2`, `upload_tree/2`, `patch_tree/3`.
  Public `render_to_pixels/1,2` and `render_to_png/1,2` capture an installed
  frame (region, timeout, unit scale, transparent background); no tree overload
  on `main` either. `measure_text/2` supplies default-font metrics; `rgb/3` and
  `rgba/4` pack colors in Elixir. [Delivered-frame tests](../test/emerge_skia/retained_tree_slice_test.exs)
  and [control/status tests](../test/emerge_skia/config_control_test.exs). `renderer_info/1`
  is not field-for-field parity: e.g. by source inspection headless raster reports
  `capabilities.raster_present: [:cpu]`, versus `[]` on `main`.

| Surface | Remaining behavior |
| --- | --- |
| Raw input (`Config.Input.events`, `all_events/0`, `scroll_line_pixels`) — partial | Wayland emits move, enter/leave, left button with modifiers, line/precise scroll, focus, resize, canonical key press/release/repeat and [direct touch](../native/emerge_skia/src/session/wayland/touch.rs). Wayland keyboard text and text-input-v3 batches are supported for editors; other buttons and platform-specific wake remain separate. Binary headless `send_input/2` accepts pointer, touch, key, focus, commit, preedit/clear and surrounding deletion, not an element target. [Wayland key/pointer handlers](../native/emerge_skia/src/session/wayland/pointer.rs) |
| Live configuration and recovery — partial | Nested records/keyword normalization, input masks, Wayland title and target FPS, session revisions and monitored cleanup work on the supported path. Retained applies these controls immediately; do not infer `main`'s pending/failed device revisions, retry/replacement or safe DRM reuse from an acknowledgment. [Config contract](../lib/emerge/config.ex) |
| Assets and fonts (`Config.Assets`, `RuntimePaths`, `AssetCache`, `Font`; `load_font_file/5`) — partial | Image elements accept logical names, `~m`, `path/1` and `binary/1`; absolute files require an enabled runtime-path policy and an allowlist. [Fitted decode](checkpoints/layout/sized-rasters.md) applies to supported bitmaps including indexed BMP, GIF frame zero and still WebP, not SVG. The [SVG cache limits](../lib/emerge/config/asset_cache.ex) control idle pictures. One-shot exports support `:snapshot` and `:await`. Remaining: other asset consumers and live asset-root changes. [Asset contracts](../lib/emerge/config/assets.ex) |
| `Emerge.submit_video_frame/3`, `EmergeSkia.submit_video_frame/3` — owned binary, direct and staged DMA-BUF import | A visible target retains the latest frame; a hidden target consumes/drops it. Honor `VideoInterop.Frame` storage/sync, lease release/abandonment, and the distinction between viewport consumption and direct caller-owned/transferred errors. [Ownership controls](../test/emerge_skia/video_interop_session_test.exs) |
| Diagnostics and caching — partial | `stats/1,2` has v27 peek/take/reset. Retained Wayland and binary headless support [native periodic stats and sampled slow frames](retained-renderer-stats.md): tree, draw, submit and input timings, scene counts, target reuse and asset gauges. Remaining: hardware GPU samples/draining, backend-specific counters, input/render/close/animation trace categories and DRM `force_gpu_finish`. Implement [`RendererCache`/`PaintLayerCache` limits and reporting](retained-render-cache.md); `renderer_info` currently advertises no renderer cache; PRIME input formats are device-probed. Tree/glyph reuse is not the public paint cache. [Collectors](../native/emerge_skia/src/session/stats.rs) |

## Outputs, platforms and distributions

Use `main`'s [documented output/API combinations](../guides/reference/native-renderer-builds.md),
not every permutation of config values. A compiled feature or an archive
name proves neither device selection nor visible output.

| Surface | Remaining behavior |
| --- | --- |
| `Headless`, `BinaryFrames`, `PrimeFrames` — partial | Raster binary target/message and all six pixel formats work, including [Gray8, packed Gray2/BW1, polarity, content-aware dithering and pre-quantization capture](checkpoints/grayscale/README.md). [Binary GPU output](checkpoints/headless-binary.exs) selects Vulkan → OpenGL → CPU with async readback. [PRIME output](checkpoints/headless-prime.exs) selects Vulkan → OpenGL, works [without a presenter](partial-coverage.md) and exports linear ABGR8888 with sync files (or completed implicit GL), matched render node, bounded holders and drained shutdown; see the [two-renderer checkpoint](checkpoints/video/renderer_pair.exs). |
| `Window`, `Renderer` on Wayland — partial | Explicit raster/CPU, GL and Vulkan work. [Automatic selection](checkpoints/wayland-selection.exs) prefers Vulkan → OpenGL → CPU raster at startup. Raster `:gpu_upload` remains missing. Preserve `main`'s backend/feature errors and distinguish compiled capabilities from the selected API in `renderer_info/1`. Wayland Vulkan matches `renderer.device` and any compositor feedback on the same presentable GPU. A pinned request cannot fall back to another GPU or raster; see [§96](partial-coverage.md). |
| `DRM`, `Backlight`, `Cursor`, `Runtime` — partial | [Retained DRM presenter](drm-retained-presenter.md): discovery, leased output/mode selection, raster/GL/Vulkan, explicit Vulkan node, installed capture, raw input and same-connector/mode hotplug recovery. Physical modeset/lease retirement need an authorized seat. Remaining: backlight/power/touch wake, custom/hardware cursors and device startup retry. |
| Linux builds and distribution — partial | `compiled_backends`, feature unions, legacy option normalization, `mix emerge.build_info` and `scripts/build-info.exs` describe the build. Remaining: verify source and precompiled variants (including Nerves/embedded), checksums, fallback and availability errors. [Artifact smoke test](../test/raster_artifact_smoke_test.exs). The earlier [package check](../scripts/check-package.sh) reached `docs.screenshots --check`. That screenshot task now gets past font family selection and stops at letter spacing (attribute 49); no new package pass claimed. |
| Hardware and performance evidence — verify, not new APIs | An isolated seat exercised 101×75 at 1.0 → 152×113 at 1.5, including the same pointer position across installation, on shm and AMD hardware GL/Vulkan. The opt-in [Vulkan sync tests](../test/emerge_skia/wayland_vulkan_sync_test.exs) ran there. Broader fractional-scale, real acquire starvation, device migration/loss and physical scanout are not established. Use those gates only for the corresponding claim. |

### Deferred: macOS

After Linux reaches full parity, test native Darwin builds and loading on Apple
hardware, including headless raster and SVG in the raster and `macos` profiles.
The retained AppKit window host is still missing: Metal/auto and window raster,
title/floating preference, input/IME, video and close. Headless Metal is not a
`main` parity target.

## Engine and low-level clients

The documented `Engine`, `Element`, `VNode`, `Tree`, `AttrCodec`, `DiffState`,
`Reconcile`, `Patch` and `Serialization` cover declaration building, ID assignment,
lookup/dispatch and binary round trips. The public diff/encode and renderer
submission calls exist, but **the bytes, patch terms and occurrence semantics
changed deliberately**; see [decisions](../guides/internals/retained-decisions.md).
`EmergeSkia.Native` also documents low-level calls: detached `tree_new`,
upload/patch/layout and round trips use the same supported kinds as the live
renderer. What remains is native coverage for the missing declarations above,
offscreen assets beyond the supported image leaves and block backgrounds, and detached tree stats. A round trip
or a synthetic dispatch to a registry is not a rendered frame or real input.
The three removed tree inspection/reset functions and the private test/transport
boundaries are accounted for in the decision record, not silently marked ported.
Some standing tests assert superseded v9 opcodes; check their behavioral intent
against sparse and fresh trees, not by restoring those opcodes.

## Closing one item

1. Identify the public call, variant and baseline revision. For layout, name
   the element and where it is placed. If selecting a change rather than parity,
   agree on it and record why.
2. For a layout rule, compare geometry on a cold mount and after a sparse edit;
   one working backend suffices. For presentation or input, test the backend
   being claimed: check installed pixels and routed callbacks, and for Wayland
   check compositor pixels and seat events where applicable. For a BEAM-only
   or build API, check its return value, message or artifact.
3. Retire only the proven variant. Update the overview and the two durable
   records when appropriate. Leave unverified behavior explicit and clear the
   selected slot before taking another item.
