# Regular keyframes: composed transforms and alpha

On an `el` without its own nonempty interaction overrides, regular keyframes now accept paint X/Y translation, rotation, uniform scale and alpha. Paint-only tracks work with content or fill axes. Layout rotation can replace paint rotation if both axes are fixed pixels. **Layout scale is not paint scale.** Unsupported fields in a policy reject the whole declaration or, under `:warn_and_skip`, omit the whole policy. No changes to the wire format or demos.

The immutable spec validates every frame but the sampler reads only the two surrounding rows. An occurrence stores a clock and the previous phase, not six separate tracks. Each tick updates the fields together, touching the mount once only if the effective attrs differ. A replacement with the same spec, including reordered fields, keeps its clock. Prices include potential opacity groups even when the first frame is opaque. Translation extrema participate in scale validation; a moving owner does not certify a stationary row window.

## Reference ledger

Seven executed named cases on `1807828`, from the unfiltered listing and deleted/changed test paths. Paths under `native/emerge_skia/src/`; retained counterparts in `tree/tests/motion/transforms.rs`. This supplements the [rotation ledger](rotation.md), not the full audit.

| Reference path::test | Expectation and retained counterpart |
| --- | --- |
| `tree/animation.rs::sample_animation_spec_loops_with_time` | `loop_move_and_finite_alpha_follow_reference_phase_without_affecting_the_next_sibling`: 0→10 in 100ms, move 5 at 150ms (pixels and local hit), still running. |
| `tree/animation.rs::sample_animation_spec_clamps_once_to_last_keyframe` | Same retained test: alpha 0→1 in 100ms, still 1 at 250ms. Transparent start still accepts input. |
| `tree/render/tests/pipeline.rs::test_tree_alpha_scope_does_not_affect_following_sibling_pixels` | Same test, 40×10, at half alpha red has intermediate alpha at (5,5); blue sibling remains opaque at (25,5). |
| `tree/render/tests/pipeline.rs::test_tree_transform_scope_does_not_affect_following_sibling_pixels` | Same test, 50×10 at +10px: (15,5) red, (25,5) blue, (35,5) clear. |
| `tree/render/tests/pipeline.rs::test_render_keeps_transformed_child_that_reaches_inherited_clip` | `a_child_starting_outside_the_scroll_clip_moves_into_its_pixels_and_hit_window`: 20×10 at y=80 moves −40 into the 100×50 clip, then out. The visible pixel and its inverse hit appear/disappear together. |
| `tree/layout/tests/cache.rs::test_transform_paint_refresh_rebuilds_registry` | `moving_text_by_twelve_updates_the_installed_registry`: “Hello”, 16px, move 12, 800×600. Old scene still hits at x=2; new one doesn't, and hits at x=14 with local x=2. The private damage flags aren't a contract. |
| `tree/layout/tests/cache.rs::test_dirty_root_alpha_change_bypasses_moving_paint_layer` | `a_warmed_alpha_row_edit_does_not_replay_stale_ink`: clean refresh of 180×48 row with “One”/“Two”, patch alpha 0.42→0.72. Pixels change and match fresh output. No requirement to construct a legacy moving paint layer. |

`one_sample_composes_all_fields_like_one_direct_edit_even_when_rows_are_reordered` compares live sampling with ordinary edits and fresh raster, both turn kinds, negative/zero scale, peer slots and local hits on a grid. `a_paint_track_on_a_fill_content_owner_uses_the_current_layout_offer_and_scale` changes the viewport and scale without restarting the run. The previously synthetic moving shadow/scroll case now uses actual wire keyframes. A process-isolated heap gate pins the first scene and checks four warmed multi-field pulses through seal: no allocation, reallocation or free. This is not a many-owner benchmark.

The binary-headless test installs the motion under both policies with a stationary pointer: enter occurs without a synthetic move, and even the transparent endpoint clicks at its installed local coordinates. The private Wayland peer clicks a moved, mirrored button. The scale-1 [compositor probe](wayland_rotation.exs) samples the moving red edge, its alpha over white and an unaffected opaque blue sibling in the same stripe: raster, OpenGL and Vulkan each showed x=8 at an intermediate sample and x=32 at half alpha at the endpoint. Not physical scanout or a timing benchmark.

Still open: layout scale combined with rotation (including the wrapped-row and display-scale cases), other fields and owner types, interaction overrides, lengths, transient lifecycle, many-owner performance and full regression/Showcase qualification.

Checkpoint: 483 native passed, 4 ignored; library Clippy clean. Strict test-target Clippy reports eight existing `chunks_exact_to_as_chunks` findings in unchanged test files; with that lint excluded it passes. 23 focused Mix, 39 headless stage and 11 private Wayland tests passed. Full seed 17: 1054/1078 passed, 21 excluded, the same 24 failing names as the rotation checkpoint. A preceding run also timed out on a 100ms wrapped-row press; the 16 wrapped-row tests and the full rerun passed that case. `mix docs` built all three formats. Default-limit/80%-headroom 256 and 20,000 rows delivered; release sparse prepare remained 26 calls/7,728 B then 5/1,976 or 7/4,536, with zero allocations/reallocations/frees from prepared apply through seal.
