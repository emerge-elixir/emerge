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
