# Priority 1 — Running motion across moves (T0565, T0573, T0584)

**Implemented as tests.** Use current sparse edits and explicit display receipts. Keep the last installed scene while drawing and dropping a newer candidate. Compare the retry to an independently mounted ordinary declaration at the expected effective length. Check pixels, frame locations and inverse hits, not legacy transport objects. Under D2/D31 a move is not a new occurrence or a paused clock: sample logical lengths at the original time in the new offer and scale. Do not copy main's private physical footprint between different scales.

1. **T0565.** While an El is growing, make it a left float in a TextColumn, or move it to the other document at its deadline. Exercise width and height independently. Check the paragraph's exclusion band and follower against ordinary placements before and after the discarded handoff. Require release at the original deadline.
2. **T0584.** Move a running paragraph between differently aligned parents. Use a padded, bordered, rounded and shadowed clickable inline continuation at half and double scale. Check line-local decoration and inverse hits through the deadline. Cut the paragraph, sample its width exit, drop the terminal receipt and verify render-only ownership through cleanup.
3. **T0573.** Move a running container with a pending file and predicted editor. Complete the image, scroll and change viewport/scale. Compare the retried scene to ordinary layout with the resolved image, predicted value and scroll. Verify pinned old pixels, current input and a subsequent render-only departure.

Test supported subsets before combinations. Stop and record a reproducible material difference rather than changing semantics. Run focused native and public controls, default and CPU-only native suites, formatting and diff checks. Update only witnessed audit IDs and commit this pass independently.

## Results

The [float](../native/emerge_skia/src/tree/tests/motion/exit/moves.rs#L69) resolves to 46 px at 650 ms and 60 px at the original 1 s deadline. A same-deadline move with a lost drawing still releases on retry. The [inline test](../native/emerge_skia/src/tree/tests/motion/exit/moves.rs#L205) verifies atomic refusal of regular width directly on Paragraph, then uses a supported enclosing El and fill Paragraph. It checks full pixels and inverse hits at 132 and 160 px and through a 160 → 80 px exit. The [joint case](../native/emerge_skia/src/tree/tests/motion/exit/moves.rs#L325) keeps the editor endpoint and predicted `abc!`, resolves a real PNG, scrolls 12 logical pixels and retries at 140 px at both scales. All three compare against cold scenes. No runtime change or new admission required.

Default native 817 passed / 8 ignored; CPU-only 790 / 7. Seed-17 public paragraph, TextColumn, scroll, multiline editing and pixel-width controls: 47 passed.
