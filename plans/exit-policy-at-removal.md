# T0418 — Change or clear an exit before removal

**Status: planned.** First priority-one item in the [Rust test audit](retained-rust-test-audit.md#regression-queue). This is a coverage gap, not a confirmed renderer bug.

## Contract

The **last accepted declaration before removal** determines whether an exit runs and its timing. The **last installed frame** supplies the departing subtree's appearance. The **first installed exit frame** starts its clock. A discarded candidate does none of those jobs. See [D5](../guides/internals/retained-decisions.md#d5-publish-input-with-the-successful-submission) and [D29](../guides/internals/retained-decisions.md#d29-exit-is-a-visual-ownership-boundary-not-a-list-of-supported-widgets).

`main@1807828`, `native/emerge_skia/src/tree/animation/lengths/tests.rs:1652`, `removal_uses_incoming_exit_policy_not_deferred_visual_policy`, checked a stored duration or the absence of a ghost. Test observable width, ink, sibling placement, input and retirement instead. The retained [exit tests](../native/emerge_skia/src/tree/tests/motion/exit.rs) already cover a changed fade and a discarded size endpoint separately. Neither proves both branches of this width-policy edit.

## 1. Add a fixed-clock Rust regression

Use `strip`, `set_bar`, `Publisher::apply_with_frame` and `Tree::for_session` in `tree/tests/motion/exit.rs`. Use the current EMRG format for the sparse edit and removal. Use explicit `Instant` offsets, no sleeps.

1. Install A: an 80 px Row with a red, clickable card and a blue, clickable fill sibling. Give the card a linear 1,000 ms width exit to zero. Reuse the changing-card setup to display it at 40 px midway through a width change. Save A's pixels, attachments and `exit_frame`.
2. Accept B on the **same occurrence**. Change the ink to green and replace the exit with a 2,000 ms linear shrink to zero, or remove the exit entirely. Include an unchanged 1,000 ms control. Seal B and prove its pixels differ, but discard it without observing its endpoints. Also run the edit and removal back-to-back without drawing B.
3. Remove only the card using A's installed `exit_frame`. Compare the first exit drawing to A, not B. Discard a first attempt and retry later: the retry must still begin at 40 px. Observe only the successful start. Measure the following times from that observation.

| Accepted policy at removal | First installed result | +500 ms | +1,000 ms | +1,500 ms | +2,000 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Unchanged 1 s | 40 | 20 | 0 | absent | absent |
| Replaced with 2 s | 40 | 30 | 20 | 10 | 0 |
| Cleared | absent | absent | absent | absent | absent |

Numbers are red pixel widths. At every sample, assert the blue sibling begins at that edge and its local click origin moves with it. No green pixels. A cleared policy must give the sibling the whole row on the first removal frame, **without** an exit clock or cleanup publication. A zero-width terminal frame alone does not prove retirement.

## 2. Verify input and lifecycle independently

- Before the removal frame installs, the old displayed card still owns input. After installation, the departing area has no card or descendant target. Keep the saved A reader valid; do not mistake its immutable old route for the current route.
- Reuse the nested editor fixture in [list_row.rs](../native/emerge_skia/src/tree/tests/motion/exit/list_row.rs) for the replaced and cleared branches. First prove the live child has ink, a focus stop and an editor endpoint. For a visible departure prove its ink survives but its click, navigation and editor entries do not. For a cleared exit, none of its ink or input survives. Keep a live sibling as a positive control.
- Drop a terminal receipt before observing a successful retry. Check `Publisher::has_finished_exit()` remains false until installation, then run ordinary cleanup once and verify idle motion and unchanged sibling pixels/hits. Reuse the [stage isolation](../test/emerge_skia/stage_isolation_test.exs) ready-versus-installed click check for the actual dispatcher boundary.

## 3. Fix only a demonstrated failure

Trace eligibility through [`Batch::retire`](../native/emerge_skia/src/tree/wire/batch/removals.rs), then [`Departure::prepare`](../native/emerge_skia/src/tree/wire/publisher/departing.rs). The former reads accepted `has_exit()`; the latter takes the policy from the accepted block and the visual from the installed frame. If timing or retirement fails, follow `for_cut`, `bind_exit` and endpoint observation. Keep any correction at the shared boundary; no widget whitelist, extra visual history, admission relaxation or wire change. If the tests pass, ship tests and audit updates only.

## Completion gates

- Demonstrate that choosing A's old policy fails the replaced and cleared cases and that using B's pixels fails the visual check. Do not retain deliberate faults.
- In `native/emerge_skia`: `cargo test --offline tree::tests::motion::exit`, then `cargo test --offline` and `cargo test --offline --no-default-features`. Check Rust formatting and `git diff --check`.
- With a matching `stage-probes` build, run the headless exit case in `test/emerge_skia/stage_isolation_test.exs`. Restore the normal test build and run `mix test --seed 17`. Report gated tests separately.
- Link the new witnesses in the audit follow-up and move **only T0418** from Gap to Witness after verification. Leave the historical inventory and unrelated pending image work intact.
