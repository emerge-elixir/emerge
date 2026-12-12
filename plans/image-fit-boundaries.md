# Priority 2 — Invalid image fitting (T0271)

**Plan.** Exercise the retained entry points, not `main`'s private rectangle helper. Under D23 the allocated inner edge matters; ingestion, decode and paint have distinct failure contracts.

1. Starting with a real 9×8 BMP, change only its signed width or height header. A zero width, zero height or negative width must fail decoding before a source can be fitted. Check both direct and decode-at-size paths, the failed placeholder and a neighboring marker. A negative BMP height itself denotes top-down rows and is not an error.
2. With valid artwork and `contain`/`cover`, give either destination axis zero extent, or consume it with padding. Check no image ink, no fit request, and intact neighbor pixels; restore valid geometry and require real ink.
3. Try negative and nonfinite sizes and nonfinite translations in a replacement which also changes the marker. Check rejection preserves the accepted tree, image, picks and neighbor pixels.

Stop on significant divergence. Run focused and full native checks, public image tests, update the audit and commit independently.

## Results

[Three native regressions](../native/emerge_skia/src/tree/tests/images/fit_boundaries.rs) passed. Malformed BMP dimensions fail at open, leaving the ordinary failed-image surface and intact marker rather than a source with illegal dimensions. Zero inner extents leave the slot transparent, do not request even a 1×1 fit, and recover to a real 40×20 fit. Six malformed replacements preserve the encoding, full raster and both click targets. The same replacement with valid geometry opens the new source and changes the marker. No production change.

Default native 832 passed / 8 ignored; CPU-only 805 / 7. All 43 public image tests passed in the final concurrent run and in six consecutive serial runs. Two earlier concurrent runs hit 100 ms raw pointer message timeouts in different tests (`raster_images_test.exs:313` and `image_backgrounds_test.exs:73`), not image comparisons. No timeout or assertion was changed.
