# Remaining partial coverage

Start from the 504 Partial entries at `4e773a1`. Use small commits grouped by observable behavior. Read each old assertion, plan a distinguishing check, verify with focused native/public controls and update the [audit](retained-rust-test-audit.md) without rewriting its historical baseline. Keep neighbors partial if an assertion is still missing. Stop on significant divergence before changing production behavior.

## 1. Media dimensions and moving boundaries (D16, D23, D27)

- T0322: a content Row has an image of height 68 and a 10 px sibling. Complete the same logical source twice, wide then tall, without a tree edit. Check widths 64 → 136 → 34, Row demand, marker pixels and inverse picks. Preserve the displayed boundary during an outstanding replacement and a failed submit.
- T0858/859/864: through current declarations and actual asset completion distinguish missing, invalid, known and failed dimensions. Compare literal, bounded, intrinsic and fill sizes against independent numbers. Unknown art and authored video hints do not imply an aspect on either axis. Reject out-of-range declarations rather than replaying obsolete private layout inputs. Do not treat a video frame as a hint.
- T0868: a height-filling 2:1 image in a fixed 100×150 Row, Column or El must overflow by 200 px. Exercise the far endpoint, clipping, local picks and shrinking back into range.

Next chunks: idle background completion (T0341/342), then animation against late content and long elapsed time. Plan each before extending the tests.

**Results.** [Four regressions](../native/emerge_skia/src/tree/tests/images/media_dimensions.rs) passed. The same-path case supplies new decoded SVG bytes on the refresh ticket, without editing the tree. The 136 px pick boundary survived a lost 34 px drawing until retry. Invalid source extents produced no ratio, while invalid literal edges were refused. The three port kinds each went from 200 to 20 to 0 px of overflow. The [live video control](../test/emerge_skia/video_interop_session_test.exs) separately checks producer changes against authored size. Promote T0322, T0858/859/864/868. Default Rust 850 passed / 8 ignored; CPU-only 821 / 7; selected public tests 53 passed. No renderer changes.
