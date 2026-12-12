# Priority 1 — Slider ink and input in a moving clip

**Implemented as tests.** T1117–T1118, T1135, T1150–T1151 from the retained Rust audit. Test real retained slots and pixels rather than hand-positioned frames or layer names. D20, D25 and D27 distinguish visible ink, a real scroll clip and the installed rail.

1. Put a Slider at maximum in nested padding, inside a rounded non-scroll ancestor and a real scrollport. Probe the thumb glow above and right of the Slider, and independently the focused host glow. Check unfocused controls, first drawing, pinned replay and scroll. Stop ink at the port, not the slider or ordinary ancestor. Glow must not expand the active rail.
2. Use a pending file-backed SVG thumb over different track colors. Move the port during the open, complete it explicitly, then verify the thumb covers both rails, including after reuse. Keep pre-completion readers unchanged.
3. Drive an actual headless pointer drag on the scrolled SVG slider. Check local value and changed ink, not just receipt of a callback. Stop on material divergence. Otherwise verify native default/CPU-only and public Slider tests, update the audit and commit.

## Results

The [native glow case](../native/emerge_skia/src/tree/tests/slider/overflow.rs#L103) distinguishes a gold thumb shadow and cyan focus shadow. Both escape ordinary slots, move through 0, 12 and 24 px scroll, and stop at the real port. The shadow has no extra Slider hit. The [file case](../native/emerge_skia/src/tree/tests/slider/overflow.rs#L153) exposes the green/gray tracks until the SVG resolves, then checks red ink over both. Pinned old readers never change. The [public drag](../test/emerge_skia/slider_input_test.exs#L54) uses a 30 px scrolled origin, routes 75 at x=85, and checks both overlap edges and neighboring rail colors.

Default native 821 passed / 8 ignored; CPU-only 794 / 7. Seed-17 public Slider, SVG and scrolling controls: 36 passed. The drag also passed six consecutive seed-42 runs. No production change.
