# Priority 2 — Paragraph boundaries and text ink

**Implemented as tests.** Use real retained fonts, not the old mock's 8 px advance. Check both rendered pixels and placement (D13, D14).

1. T0871–T0872: compare the anchored indent to two measured spaces plus X, at exact fit and with room. A lone U+200B must contribute one line but no ink. Check the following marker.
2. T0900: compare `Hello`, ` World`, ` End` with the joined phrase above, at and below the measured break threshold. Compare word origins, line breaks, pixels and follower position on resize and undo.
3. T1015, T1164: toggle inherited strike on a warm decorated paragraph, leave a sibling label unstyled on white. Require actual black ink and a new horizontal rule on each continuation, stable geometry and exact undo. Compare fresh and warm output.

Stop on significant divergence. Otherwise run native, CPU-only and public text controls, then update the audit and commit.

## Results

[Three native regressions](../native/emerge_skia/src/tree/tests/prose/boundaries.rs) passed. The anchored line matches an independently translated X. The blank line is transparent and the marker picks one line down. Split and joined phrases agree at all four widths. Only the last word wraps one pixel below fit. The inherited strike darkens a horizontal band on all three lines and the untouched sibling has black interior pixels. Restoring the parent restores the complete raster. No renderer change.

Default native 824 passed / 8 ignored; CPU-only 797 / 7. Public paragraph, alignment and font-spacing controls 26 passed.
