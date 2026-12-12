# Remaining partial coverage

Start from the 504 Partial entries at `4e773a1`. Use small commits grouped by observable behavior. Read each old assertion, plan a distinguishing check, verify with focused native/public controls and update the [audit](retained-rust-test-audit.md) without rewriting its historical baseline. Keep neighbors partial if an assertion is still missing. Stop on significant divergence before changing production behavior.

## 1. Media dimensions and moving boundaries (D16, D23, D27)

- T0322: a content Row has an image of height 68 and a 10 px sibling. Complete the same logical source twice, wide then tall, without a tree edit. Check widths 64 → 136 → 34, Row demand, marker pixels and inverse picks. Preserve the displayed boundary during an outstanding replacement and a failed submit.
- T0858/859/864: through current declarations and actual asset completion distinguish missing, invalid, known and failed dimensions. Compare literal, bounded, intrinsic and fill sizes against independent numbers. Unknown art and authored video hints do not imply an aspect on either axis. Reject out-of-range declarations rather than replaying obsolete private layout inputs. Do not treat a video frame as a hint.
- T0868: a height-filling 2:1 image in a fixed 100×150 Row, Column or El must overflow by 200 px. Exercise the far endpoint, clipping, local picks and shrinking back into range.

Next chunks: idle background completion (T0341/342), then animation against late content and long elapsed time. Plan each before extending the tests.

**Results.** [Four regressions](../native/emerge_skia/src/tree/tests/images/media_dimensions.rs) passed. The same-path case supplies new decoded SVG bytes on the refresh ticket, without editing the tree. The 136 px pick boundary survived a lost 34 px drawing until retry. Invalid source extents produced no ratio, while invalid literal edges were refused. The three port kinds each went from 200 to 20 to 0 px of overflow. The [live video control](../test/emerge_skia/video_interop_session_test.exs) separately checks producer changes against authored size. Promote T0322, T0858/859/864/868. Default Rust 850 passed / 8 ignored; CPU-only 821 / 7; selected public tests 53 passed. No renderer changes.

## 2. Idle background completion (T0341/342, D5, D16)

Exercise a real gated native image worker and a live headless renderer. Hold completion until after a nested background is drawn blank, and separately until its loading dots are visible. Let the worker alone wake the receiver. Check an authorized absolute file and a missing file, old scene replay, unchanged local picks, failure versus ready pixels, deadline cancellation and idle. On the public path compare against cold pixels, require a single application edit, and wait for unsolicited output before any query, capture or input. Do not depend on disk timing to demonstrate the two pending states.

**Results.** A [gated loader](../native/emerge_skia/src/session/images/tests.rs) woke the actor signal in all four combinations. The blue backdrop and optional dots replayed unchanged after completion, with the same target and local point. No work or indicator deadline remained. The [live output](../test/emerge_skia/image_backgrounds_test.exs) matched the logical-file controls for a copied absolute PNG and a missing path before any query, then stayed silent for 150 ms. One application publication per renderer. No assumption that the first public frame must be blank. Promote T0341/342. Default Rust 851 passed / 8 ignored; CPU-only 822 / 7; 39 public controls passed and the new case passed six consecutive runs. No renderer changes.

## 3. SVG replacement and removal under motion (T0344/556, D2, D5, D16, D31)

- The existing dense Nearby tint control already uses the historical 18 s, 543-key gradient, 12/24/72-hour phases and post-removal comparison against a clean marker-only tree. Extend that case instead of duplicating it: pin the last title, withhold a real replacement ticket on the overlay, remove the title host, deliver the stale reply, then remove the remaining independent loop and require idle.
- Reproduce the 80×20 red → lime SVG replacement on the animated Image itself at 500 ms. Include both identical fill endpoints (constant 300 px, as in the original) and a moving pixel-to-fill trajectory to distinguish a restart from a continued clock. Verify split pixels, sibling picks, pinned old reader, lost terminal handoff, release at the original deadline and subsequent idle. This does not resolve T0555's separate font/query failure case.

**Results.** [Material regressions](../native/emerge_skia/src/tree/tests/motion/materials.rs) cover both outcomes. The dense loop rejects a successfully decoded late SVG, matches 120 clean marker-only frames, then has no active clock or indicator deadline. A pinned title still replays. This is simulated time, not a GPU soak.

The legacy fixture puts regular fill-width keyframes on a bare Image. That owner is outside the retained subset; the test checks refusal. For the supported contract an El owns **both** the SVG background and the regular fill-width keyframes. Its source alone changes, not a child or passive peer. The equal-fill split held at 300/300. The moving width reached 150/200/250/300 px at 250/500/750/1000 ms, kept red until completion, matched a cold lime drawing at 500 ms, and retired only after the terminal retry. Old rasters remained unchanged. This witnesses the same-owner clock and artwork outcome, not new support for Image width keyframes. T0555 remains partial.

Promote T0344/556. All 20 material tests passed; default Rust 852 passed / 8 ignored; CPU-only 823 / 7; 150 selected public controls passed. No renderer changes.

## 4. Concurrent transient clocks and reused names (T0351/359/360, D2, D5, D29, D31)

Install four half-entered cards. Cut them, reuse their names with a fifth entrance, and lose the first combined drawing. Require all nine clocks to await the same receipt and ignore a second acknowledgement. Cut the replacements halfway so two generations of departures have overlapping but distinct deadlines. Verify nested hits, old readers and final vacancy. Separately refuse a multi-entrance edit twice during an admitted entrance, then release workspace pressure and accept the identical declarations: the survivor keeps the original captured policy and deadline, the new arrivals start on installation. Use atomic publication, not the old partial-generation admission machinery.

**Results.** [Cohorts](../native/emerge_skia/src/tree/tests/motion/exit/cohorts.rs) showed four red departures at alpha 64 and five fresh blue entrances at 128 after a delayed first receipt, despite observing it twice. The second cut left no child routes. The two sets vacated at 500 and 550 ms; both pinned predecessors still replayed. Two `storage::BUSY` refusals preserved the mounted 100 ms clock while retry started both new 200 ms clocks at 80 ms. Promote T0351/359/360. Default Rust 854 passed / 8 ignored; CPU-only 825 / 7; 14 public controls passed. No renderer changes.

## 5. Sparse transient and idle work (T0364/365, D1, D31)

Compare the same mounted entrance, successor, terminal release and idle refreshes beside one versus 1,000 visible inert siblings in a separate branch. Check actual ink, inverse picks, layer pass trace, local drawing/hit records and child visits. Require no independent branch work and compare warm work counts rather than reviving a synchronization scan counter. Include a plain document with no policy and a fresh root after idle. Do not equate constant retained work with constant raster cost.

**Results.** [The tile comparison](../native/emerge_skia/src/tree/tests/motion/enter.rs) observed one touched occurrence per moving sample, identical 2 or 3 layer jobs, no static branch pass and no local re-recording. Both idle paths had zero touches, passes, recording and packing over ten refreshes. The new root displaced the old routes without mutating pinned reads.

The first comparison incorrectly included **all output packing** in the constant-work expectation. The historical check measures animation synchronization, not composition. A changed ordinary (non-windowed) port walks its visible edges in `paint.rs`: 3 versus 1,002 for drawing, zero for hits under alpha alone, both sides on translation. Bound each to at most one traversal; do not claim constant composition cost. No renderer change. Promote T0364/365. Default Rust 855 passed / 8 ignored; CPU-only 826 / 7; public controls 12 passed / 32 excluded.

## 6. Bounded length admission (T0403/404, D3, D31)

Mount legal `min(px(50), fill())` and `max(content(), px(50))` declarations on each axis. Refuse an implicit change from each bound to 80 px without losing the 50 px split or accepting any part of the edit. Also refuse both bound/keyframe orders for regular, enter and exit, plus the reverse change. Bypass Elixir for native malformed-wire coverage; on public live sessions neither policy may strip invalid input and publish the rest. Verify the next valid edit uses the original revision and actually changes pixels.

**Results.** [Native live and detached](../native/emerge_skia/src/tree/tests/motion/sidebar.rs) both refused the 24 malformed keyframe cases, both implicit targets (including the same 50 px resolved size) and reverse bounded changes. Both accepted attaching the policy to an unchanged plain 80 px literal. [Eight live public combinations](../test/emerge_skia/bounded_fill_test.exs) kept the full installed raster, published the valid replacement as revision 2 and preserved that drawing after rejecting the reverse change. Promote T0403/404. Default Rust 856 passed / 8 ignored; CPU-only 827 / 7; 77 public controls passed. No renderer changes.
