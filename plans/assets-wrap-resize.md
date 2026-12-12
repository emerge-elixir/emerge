# Priority 1 — Assets panel across resize (T0953–T0955)

**Implemented as tests.** Rebuild the two layout witnesses from `main`'s `tree/layout/tests/row_column.rs` using actual retained text measurement and the current EMRG format. Keep the 20 px page inset, 220 px menu, 16 px gap and scroll-panel inset, bordered weather widget, nested shell and centered SVG section capped at 960 px. No demo dependency.

1. Keep the sizing-relevant demo structure: an implicit-width Column with a fill heading and shell, seven 118 px weather cards with nested image/text content, three 300 px SVG cards with fixed-size icon slots, long labels and a scrollable panel. Compare a cold 1007×974 layout with 1490×924 → 1007×974 → 1490×924. Both last cards must move down and back. Check the admitted display, not just intrinsic demand: compare frames, pixels, and local clicks on both last cards, scrolling into view where necessary.
2. Restore the 1024×768 arithmetic control with fixed 118×60 and 300×140 cards. Check the 748 → 716 → 682 → 662 width chain, SVG width 716, and the 5+2 and 2+1 positions including 10/12 px gaps.
3. Stop on significant divergence. Otherwise verify native default and CPU-only, public wrap controls, formatting and diff checks. Update the audit and commit.

## Results

The [arithmetic control](../native/emerge_skia/src/tree/tests/assets_panel.rs#L238) reproduced the reference chain and row positions. The [content fixture](../native/emerge_skia/src/tree/tests/assets_panel.rs#L247) uses measured headings, shorter repeated card details and real red SVGs instead of the demo's art. At 1007 px the weather/SVG rows were 645/699 px; at 1490 px they were 1128/960 px. Every warm frame matched cold geometry. At each scroll position the pixels matched, SVG ink was visible and the last card picked at local (4,4). No production change.

Default native 819 passed / 8 ignored; CPU-only 792 / 7. Seed-17 public WrappedRow and SVG controls: 32 passed.
