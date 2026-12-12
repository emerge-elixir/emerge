# T0418 — Change or clear an exit before removal

**Implemented as regression coverage.** The renderer already separates the accepted exit policy, the installed picture and the installation clock. No runtime change was needed. See the [Rust test audit](retained-rust-test-audit.md#follow-ups-since-the-audit), [D5](../guides/internals/retained-decisions.md#d5-publish-input-with-the-successful-submission) and [D29](../guides/internals/retained-decisions.md#d29-exit-is-a-visual-ownership-boundary-not-a-list-of-supported-widgets).

`main@1807828`, `native/emerge_skia/src/tree/animation/lengths/tests.rs:1652`, `removal_uses_incoming_exit_policy_not_deferred_visual_policy`, checked a stored duration or the absence of a ghost. The retained tests check what the user sees and can interact with instead.

## Which policy runs, and which picture departs?

[`Batch::retire`](../native/emerge_skia/src/tree/wire/batch/removals.rs) checks the last accepted declaration for an exit. [`Departure::prepare`](../native/emerge_skia/src/tree/wire/publisher/departing.rs) takes the policy from that declaration but captures the visual from the installed frame. Applying an edit to `Tree` is not installing a display frame.

The [fixed-clock tests](../native/emerge_skia/src/tree/tests/motion/exit/policy.rs) use an 80 px Row with a red clickable card and a blue clickable fill sibling. They use current EMRG sparse edits and explicit `Instant` offsets, without sleeps.

1. **Install A.** The card has a 1 s linear width exit to zero. Change its width from 20 to 60 px over 1 s and install the midpoint at 40 px. The exit's nominal first key is 7 px, distinct from both the captured width and the authored destination.
2. **Accept B without displaying it.** Keep the same attachment and 60 px destination, change the card to green, and keep, replace or clear the exit. For each policy, cut either without drawing B or after sealing and discarding a green 60 px candidate.
3. **Remove using A's `exit_frame`.** Discard the first removal drawing. Retry more than 2 s later and hold that ready frame another 300 ms. Observe size then motion receipts only on successful installation, as in [`session/mod.rs`](../native/emerge_skia/src/session/mod.rs). Measure from that observation, not from either drawing.

| Accepted policy at removal | First installed result | +500 ms | +1,000 ms | +1,500 ms | +2,000 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Unchanged 1 s | 40 | 20 | 0 | absent | absent |
| Replaced with 2 s | 40 | 30 | 20 | 10 | 0 |
| Cleared | absent | absent | absent | absent | absent |

Numbers are red pixel widths. Every sample checks the entire raster and the blue sibling's click origin at each horizontal position. There is no green ink. Clearing gives the sibling the whole row immediately, without an exit clock or cleanup publication.

## Input and retirement

- The [nested editor test](../native/emerge_skia/src/tree/tests/motion/exit/list_row.rs#L157) changes a 180 ms fade to 360 ms or clears it. At the old deadline the replacement still shows half-opacity editor ink at full size. The row and descendants have no pointer, capture, Tab or editor route. Clearing removes the ink as well. The live sibling still receives clicks at the correct local coordinates, and the saved old reader retains its own ink and routes.
- The [headless stage tests](../test/emerge_skia/stage_isolation_test.exs#L793) exercise the actual dispatcher: a ready removal cannot take clicks from the installed card, and the visible ghost cannot receive them after installation.
- Zero width alone does not prove retirement. The width tests drop the terminal receipt and redraw 10 ms later. Motion stays active and `Publisher::has_finished_exit()` stays false until the retry installs. One ordinary cleanup then leaves motion idle, no further exit ready for cleanup, and unchanged sibling pixels and hits.

## Verification

Two temporary test-input substitutions confirmed the assertions distinguish the failure modes. Reapplying A's 1 s policy before the cut produced 20 px instead of 30 at +500 ms for replacement and red instead of blue at x=0 for clearing. Supplying discarded B's `exit_frame` produced green instead of red at x=0 for both active policies. Neither substitution remains in the tests.

| Check | Result |
| --- | --- |
| `cargo test --offline tree::tests::motion::exit` | 36 passed, including the four new regressions |
| `cargo test --offline` | 814 passed, 8 ignored |
| `cargo test --offline --no-default-features` | 787 passed, 7 ignored |
| Matching `stage-probes` build, `EMERGE_TEST_STAGES=headless mix test --no-compile --seed 17 test/emerge_skia/stage_isolation_test.exs` | 59 passed |
| Normal `mix test --seed 17` | 1,397 passed, 48 excluded |
