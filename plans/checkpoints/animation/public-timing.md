# Public animation timing and input: assertion audit

Ran all 16 cases in `main@1807828:test/emerge_skia/{live_animation_hover,live_length_change,frame_rate}_test.exs`, including `full_sweep`, not just tests whose names contain “animation”. Here is what is and is not preserved. `test/support/animated_hit_case_helper.exs` supplies the actual trees in both versions.

## `live_animation_hover_test.exs` (10 reference cases)

| Pinned case | Retained evidence |
| --- | --- |
| Full upload / patch / page-switch / demo-like page-switch / full-row demo-like patch (five cases) | The same five public scene transitions deliver `target_enter` at a stationary pointer and highlight the pixel there. `tree/tests/motion/transforms/public_hover.rs::public_hover_wires` also drives each real EMRG upload/patch at 0..2800ms in 50ms steps. It checks the **hover** listener, not a click surrogate: no target at the initial point, first hit in **500–700ms**, actual highlighted RGBA at covered points, no highlighted pixel on miss and no premature clear. The nested and wrapping-row trees include the other layout and input owners. |
| First activation isn't delayed to a later loop | The first-cycle window above is mandatory even though the fixture runs through another wrap. A binary actor test also requires notification **and ink** within the first loop. |
| Element-move repatches / raw moves to the right (two cases) | Public tests require the real element-move or raw callbacks. Consume the *first* enter at the starting point; it cannot satisfy the wait at the destination. The fixed-clock probe checks a log patch over the moving target at 250ms and separately four sparse log edits at the original 0/100/200/300ms points. First hit at the **final** point is still in the first 500–700ms window. |
| Activation within one loop at many placement phases | The 28 public `full_sweep` cases now each mount a fresh nested page, wait from its first delivered frame, then place the cursor and require enter and highlight within one loop. The previous loop of successive 0/50/…/1350ms waits measured cumulative delays, not phases from mount. These are real actor opportunities, not a claim that the OS delivered a move at an exact millisecond. |
| Predicted-next-frame pulses don't clear hover over the target | Fixed samples at `ms + 16` across two cycles (start acknowledged at zero), with the original 50ms spacing. No clear from first crossing through 1350ms, stronger than the reference's earliest allowed clear at 1250ms. The binary actor separately requires the highlight to persist until uncovered and an actual leave to be delivered. |

The pixel probe is 130px right and 41px down from the target's **initial painted origin**; no second layout or hard-coded mount ID. The three small reference harnesses accepted a synthetic x=130 in a **128px viewport**. The public tests use a 180px viewport around the same 128px host: the assertion is about reaching beyond the *host*, not delivering pointer hits outside the installed viewport. Nested viewports stay at 320×260 / 760×260. The unused inside-host, stable-point and replaced-root helpers weren't assertions in these ten tests. Removed ID/registry helpers aren't the behavior under test.

`cargo test public_hover_wires` uses the 13 small packets (5,227 bytes total) in `native/emerge_skia/tests/fixtures/animated_hover`. Regenerate from the public builders with `MIX_ENV=test mix run --no-compile plans/checkpoints/animation/hover_inputs.exs`. Packet 0 is full; later packets are ordered patches. Fixed native scenes check geometry and paint; `mix test --include full_sweep test/emerge_skia/live_animation_hover_test.exs` checks dispatch. Neither alone proves both.

## `live_length_change_test.exs` (two reference cases)

- Pixel-to-fill **40→300 beside a fill peer**, x=200: `sidebar.rs::pixel_and_weighted_fill_use_the_joint_row_allocation_not_a_tween_of_weights` checks the whole strip and the first hit in **600–750ms**, on the original 50ms grid. Public test checks no enter before the edit, intermediate width, stationary enter and blue hover ink.
- Unchanged `width(content())`, edit only Text `S→Something`, font size 20, x=50: `labels.rs::installed_content_hits_cross_the_stationary_pointer_in_the_pinned_time_window` checks not hit before **or immediately after** the edit, then first hit **200–900ms**. Public test also demands an intermediate frame before activation. These are two different crossings, not merely two accepted patches.

## `frame_rate_test.exs` (four reference cases)

- **Cap, uncap, idle, stop**: retained public test still excludes frames during the cap, requires green after live uncap, no config-only frame on recap, prompt stop and refusal of a setter after stop.
- **Native look-ahead**: blue first frame of the new entry, red terminal, 2–32 frames, no subsequent idle frame. Retained version mounts a new keyed root by patch, not by a second upload.
- **Equal config snapshots**: after the raw 1fps setter, replay equal configs, require pending green frame and no duplicate. Retained sequence uses a sparse color update.
- **Positive 32-bit caps**: validation unchanged at both boundaries.

**Open full-submission difference:** rerunning the *original* four cases against retained, unchanged except for the module name, gives **1/4**: the first three stop at `renderer_upload failed: unknown patch target` on a second `upload_tree/2` to the same renderer. The original four pass on pinned main. Sparse replacement verifies the cap/enter/idle assertions above; it does **not** dispose of fresh replacement on an occupied renderer. Keep this with the repeated-upload Showcase regression. Don't equate an EMRG vacancy target with a kept mount: a repair must handle fresh attachment/route identity, stale revisions, admission and older installed frames, not just let target zero resolve to a live ID.

Validation: the three retained files with `--include full_sweep` passed **136/136**. The fixed-clock probe and the full native suite passed (662 native, four ignored at this checkpoint); strict library Clippy and format clean. Full seed-17 Mix: **1278/1293**, same 15 failing test names; 48 excluded instead of 21 because one opt-in phase sweep is now 28 isolated cases. Earlier overlapping runs missed a symbolic-loop frame in one full run and an independent-panel frame in one focused run. Both passed in the sequential reruns; no thresholds or timeouts were relaxed.
