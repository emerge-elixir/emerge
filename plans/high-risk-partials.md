# High-risk partial coverage follow-ups

Work by observable risks in the [audit queue](retained-rust-test-audit.md#partial-coverage-with-high-regression-risk), not one test per historical name. Each pass gets focused controls, native and public verification, a ledger update and a separate commit. Only promote specific old outcomes actually established. Keep the historical classification and flag substantial unexpected behavior before changing code.

## 1. Installed interruptions (D2, D5, D31)

- Distinguish rejected input from accepted edits and lost display handoffs. Exercise a running width change with a simultaneous independent paint clock, including rejected B, accepted but discarded B, undisplayed B→A, retry, B→C and displayed B→A. Use fixed samples, all pixels along the split, both local hits, and pinned readers. An accepted new goal is an edit even if the previous drawing was lost; see the existing `pixel_change_interrupts_from_displayed_width_not_a_dropped_candidate` control. Do not equate old runtime generations with clocks.
- Stall a real B claim, accept A again or C, then reject or install B. Read the capture, actual click recipient and focused editor at each gate. Use the matched headless stage NIF. Do not assume a ready frame installed, or that a later acceptance must cancel a valid older claim.

Next passes: joint clocks and moving goals; stationary input and echoes; warm invalidation; shutdown and feature combinations. Plan their specific oracles before each pass.

**Results.** On both axes, at 600 ms the original size reached 50 px after input refusal, an undisplayed detour retained the last installed 30 px as the next source, and a displayed B supplied 40 px. Regular alpha reached 153 on every path. A lost terminal sample did not retire the clock. The stage gate accepted a third revision while B was claimed; the middle editor and callback received input only after B installed, never after rejection. A red → green → red return had distinct first/last recipients. An inserted Nearby also stayed offscreen across an uninstalled second and retried its terminal frame before going idle.

Promote T0327–328, T0366–367 and T0423/425 for their observable outcomes. Keep T0421/422/424 partial: the tests distinguish admission refusal, accepted edits and lost handoffs, not `main`'s failed computation or single-batch generation/clock restoration. A new accepted goal after an unshown edit still takes its own duration from installed pixels, consistent with the existing sidebar control. No renderer change.

Native 834 passed / 8 ignored; CPU-only 806 / 7. Public controls 31 passed. Matched headless stages 63 passed, including four new combinations also passing six consecutive runs.

## 2. Sibling clocks and moving goals (D6, D30, D31)

- Coincide the end of a finite eased pixel-to-fill run with a literal peer's loop reset. Check both axes, dense and skipped samples, passive residual, a change of parent extent at release, a dropped boundary, immutable old readers and withdrawal. Compare resolved geometry and inverse hits to ordinary controls.
- In a second pool, replace an image with equal-size artwork at half time. At the deadline bind a renderer-local font and/or different-aspect image, discard the first terminal drawing and retry. Compare every frame box, pixels and sample hits with a fresh nonanimated layout with the same assets. Pin old pixels; require the terminal receipt and subsequent idle.
- Simultaneously edit the parent and bind a new image ratio one microsecond after the last pre-release sample. Verify cross-axis height, adjacent picks, retry and the next idle frame. Use a regular length key like T0414. A fixed Row width edit changing a `change` goal is a real retarget from installed pixels, not the viewport-only resize in T0335. A fill-width Row is not admitted for that `change` pool.

**Results.** [The loop reset](../native/emerge_skia/src/tree/tests/motion/literal_peer/foreign/boundary.rs) produced 760/40 at the 800px boundary and 700/100 on withdrawal on both axes. Skipping the boundary and losing its drawing agree at 1001 ms. [The wrapped pool](../native/emerge_skia/src/tree/tests/font_publication/deadline.rs) preserved the midpoint through equal-size artwork replacement and repriced both fills at release with new metrics. [The image in the growing panel](../native/emerge_skia/src/tree/tests/motion/viewport.rs) moved from just under 300×180 to 400×200. No renderer change.

Promote T0409/410/413/414. Keep T0335 (different change site), T0484 (parent segment vs literal sibling reset) and T0555/556 (the replaced asset here is a peer, not the animated owner) partial. No claim about historical hold intervals.

Native 837 passed / 8 ignored; CPU-only 809 / 7. Public length, font and image controls 120 passed.

## 3. Stationary input and late echoes (D5, D26–28)

- Use a transformed `Nearby.in_front` above a competing hit. Keep the pointer still across a rejected handoff and actual growth; check local crossing, no invented movement, click authority and listener withdrawal without a pixel change.
- Pan a nested strip at its edge with and without a competing swipe. Check owner, actual deltas, no late transfer and no click. Deliver delayed and matching predictions to a multiline editor and Slider. Use independent marker pixels to prove the echoes actually displayed, then continue editing or dragging; reject duplicate callbacks.
- For every scalar prefix of the old wrap samples use unit advances, fractional widths and spacing. Check independent prefix measurements, row boundaries, and installed-line cursor picks, including soft breaks, LF, combining marks and multibyte characters.

**Results.** The [headless gate](../test/emerge_skia/stage_isolation_test.exs) rejected a covering first claim. The installed small front left the click underneath. Its growth triggered one enter at local (20,5) without a synthetic move, then real moves reached both the overflow strip and the host. Identical pixels with withdrawn listeners dropped up and leave and changed click routes. The [nested pan](../test/emerge_skia/scroll_inputs_test.exs) took a 20px vertical delta at a blocked horizontal edge, then both axes without transferring to the outer port. A competing swipe instead won at the edge and locked the reverse pan horizontally.

The [Slider](../test/emerge_skia/slider_input_test.exs) kept all rail pixels at 75 through echoes of 25 and 75 before continuing to 80. The [focused editor](../test/emerge_skia/multiline_geometry_test.exs) kept the following marker and inserted `!` before the trailing LF. [Prefix checks](../native/emerge_skia/src/tree/paint/editor_line/prefixes.rs) verified each visual row and scalar pick with unit advances, including `a abc de` → 0/2/6. This is not a claim that every real font gives a combining mark a separate advance.

Promote T0050, T0115–120, T0331, T1030–1031 and T1183–1185. Keep the precise intermediate animation/cursor matrix and absent-content editor proposals partial. No runtime edits.

Native 838 passed / 8 ignored; CPU-only 810 / 7. Public controls 43 passed, 32 excluded; headless stages 64 passed. The four focused public cases and the new stage gate also passed six consecutive runs.

## 4. Warm invalidation (D1, D4, D5)

- Warm a scrollable panel next to a static label. Change only a rounded clip, only a listener, only the bound generation of a fixed image, and only the scroll position. Change artwork out of view, reopen, and compare full pixels and inverse hits to cold layout. Inspect actual Measure/Reflow visits and submit decisions, including a failed draw. Do not equate identical ink with identical routes.
- Move a clipped Nearby camera over static ink. Submit two real bitmap samples to the same installed feed without refreshing the tree, require exact changes inside the mask only, then move the layer and compare with cold pixels, hits and pinned reader replay. This checks retained composition, not hardware DMA-BUF import.

**Results.** [Warm panel tests](../native/emerge_skia/src/tree/tests/warm_panel.rs) match cold frames, ink and picks after every step. A refused rounded-corner change retried without reusing the wrong pixels. Listener-only withdrawal reused the exact pixels but changed the pick. New same-path artwork repainted while visible, skipped when well outside the window, and displayed correctly on return. No image or static label Measure/Reflow visits. A directly adjacent row can still be conservatively included at the boundary, so the offscreen control has a 240px spacer and does not promise a skip for every clipped pixel.

At 0/500/1000 ms, moving the Nearby camera 0/16/32px changed local hits while two samples of each drawing changed the interior from red to blue, with identical corners and surroundings. Prior installed media replay stayed red. No warm Measure/Reflow. Promote T0230/231/233/235/236/238 and T1043/1044. T1041's larger camera/Slider composition stays partial. No runtime change.

Native 840 passed / 8 ignored; CPU-only 812 / 7. Public controls 54 passed. Test Clippy completed with the existing 23 warnings, none in these tests.

## 5. Shutdown and feature combinations (D8, D9)

- Hold a real pinned capture through a public timeout. Check bounded concurrent readers, credit recovery and the next installed capture. Hold another read with both edit slots full, stop from several callers, and require explicit cancellation and one completed cleanup. Test shared pending versus complete status with deterministic native waiters. Exercise pending asset shutdown and failed setup without requiring a seat.
- Qualify actual headless binary selection (auto and raster), explicit unsupported combinations, Wayland parsing before connect, and exact DRM API choice before opening any device. Run feature-matched CPU, GL and Vulkan controls separately. No inferred device access, physical output or GPU performance claim.

**Results.** [The stage tests](../test/emerge_skia/stage_isolation_test.exs) now consume setup's capture notification before holding the next pin. At this checkpoint an expired reader held the single slot and concurrent requests returned `:busy`. [§180](partial-coverage.md) supersedes this: queued callers now get independent results. The next read captured the newer blue installation. Stopping with a read pinned and two accepted successors queued cancelled the read, installed neither successor and returned completed cleanup to four callers. [Lifecycle waiters](../native/emerge_skia/src/runtime/lifecycle.rs) distinguished failed health from completed cleanup; [asset shutdown](../native/emerge_skia/src/session/images/tests.rs) cancelled the acknowledgement but did not return before the worker was released. Existing real rejected setup and refresh controls passed too.

[Wayland](../native/emerge_skia/src/session/wayland/mod.rs) and [DRM](../native/emerge_skia/src/session/drm/mod.rs) selection passed four tests per `--no-default-features` combination: `wayland,drm`, `wayland,drm,opengl`, `wayland-vulkan,drm-vulkan`. [Headless binary](../test/emerge_skia/diagnostics_test.exs) auto reported CPU raster and captured the blue pixel; explicit GPU requests failed without fallback. Both diagnostics and the missing-DRM test passed against the isolated Vulkan-only Wayland NIF. No physical seat used.

Promote T0138/139/140/141/144, T0149/150, T0153–156/158/159, T0161/162 and T0171. Do not equate exclusive capture admission with generation coalescing, simulated failure with worker panic, or parser selection with hardware success. T0134/136/137, T0142, T0148, T0157, T0160/163/164/166 and hardware-specific controls remain partial. No runtime change.

Native 843 passed / 8 ignored; CPU-only 814 / 7. Public controls 67 passed, 3 excluded. Three capture cases passed six consecutive runs. During a simultaneous Skia build, nine other stage cases timed out. With the build finished, the full headless stage run passed 66/66 and the affected locations passed three more runs of 15 each. No timeout or exclusion changed. Full Mix seed 17 (`--max-cases 4`) passed 1,408 with 48 excluded; one viewport logged a dead target PID during teardown. Formatting and strict library Clippy passed. Audit verifier: 1,187 records, 626 reference definitions.
