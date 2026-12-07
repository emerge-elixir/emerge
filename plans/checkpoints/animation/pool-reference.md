# Allocation reference dispositions (partial inventory)

Compared to `1807828`, Rust paths below `native/emerge_skia/src/tree`. Reran the pinned binary for all 6 `layout::tests::animation_groups`, all 16 `layout::tests::dimension_samples` (outside `animation` name filter), and the two named `continuation` cases below: **24 passed on the reference**. A passing reference is not a retained port. Retained native allocation tests named below are in `tests/motion/sidebar.rs`.

## `layout/tests/animation_groups.rs`

| Reference test | Retained evidence / remaining distinction |
| --- | --- |
| `sibling_group_holds_early_finisher_and_releases_jointly_without_allocation_jump` | `finite_regular_siblings_hold_the_joint_goal_while_passive_fill_keeps_its_reservation` checks 40/40→300/300 and 300/170 (not 430/170) on both axes at each of 30/60/120Hz, scales 0.5/1/2, plus terminal raster. No early-release mutation hook needed. |
| `sibling_group_must_keep_reservations_for_unanimated_siblings` | Same test checks weighted 360/80/160 and eventual passive 120. The reference counterfactual replaces the first charge with literal 50 while holding the second at 80 and observes passive 470. A live policy withdrawal reproducing that control is not covered. |
| `nested_fill_endpoint_needs_current_parent_constraint_not_its_original_box` | `a_nested_terminal_fill_uses_the_new_400px_constraint_not_its_old_200px_box`: original nested Row, 200→400, installed edge and local hits on both sides, old scene retained. `a_completed_fill_child_follows_its_pixel_parent_through_wrap_without_a_new_clock` adds a changing literal offer. |
| `content_parent_endpoint_needs_current_descendant_output_not_only_group_members` | Open for a `content` Row owner reading a moving child. A content key with an independent ordinary child edited 20→100 is not that topology. |
| `legacy_weight_sampling_cannot_switch_early_to_a_joint_final_box_without_a_jump` | `finite_regular_siblings_hold_the_joint_goal_while_passive_fill_keeps_its_reservation` includes weight 1→3 beside 40px→fill. At 1s the first holds 450, not the residual 505, while the second is 95. Pixel and inverse hit at 500 belong to the second child (local 50). Both axes, three scales and three rates; independent 1s/2s clocks. Single-segment, once only. |
| `separate_child_groups_exchange_context_through_unanimated_ancestors` | Open: growth of the content sibling 40→200 changes the child in the fill sibling 560→400. A definite **cross**-axis offer through a passive wrapper does not prove a **distributing**-axis continuation. |

## Finite sibling repetitions

`animation/lengths/tests.rs::finite_repeat_resets_source_at_cycle_boundary_without_releasing_the_group`: `tests/motion/repeats.rs` checks both children, including immediately before and at the reset, not just the repeating child. In a 600px pool with 40px→fill on both, the fast child's 1s repeat resets to 40 while the 3s peer reaches 126⅔; at 2s they are 300 and 213⅓, and at 3s both are 300. Both axes, three scales, retained pixels/local hits and a pinned scene. A v11 sparse replacement changes the repeat count after a discarded terminal frame; its own displayed zero starts the new clock.

This is not `adjacent_segments_use_previous_joint_endpoint_and_reanchor_siblings` or `looping_foreign_trajectories_are_characterized_per_sampling_schedule`. A repeating *fill source* is different even for two finite owners: in a pinned runtime probe (1u→3u twice beside 40px→fill over 3s) it starts at 560, but the second cycle starts at **523⅓**, not 560, beside a 76⅔ peer. That joint policy is still refused.

## Viewport-root continuations

Reference: `animation/lengths/tests/continuation.rs`.

- `later_pixel_segments_preserve_dependent_curve_anchors_through_joint_completion` and `later_pixel_segments_follow_all_curves_rates_and_scales`: `a_later_pixel_root_segment_preserves_the_child_curve_at_each_rate_and_scale` compares parent, child and passive peer on both axes at every 30/60/120 Hz tick and scales 0.5/1/2. For linear easing the parent visits 600, 500, 400, 600, 800 and the child 40, 40, 40, 170, 400. The child keeps its own easing during the later 400→800 parent segment. Both clocks finish.
- `mixed_parent_clocks_preserve_dependent_anchors_and_native_release`: `a_viewport_root_samples_fill_and_pixel_keys_before_its_child_allocates` checks 95/145 at 0.5s, 200 at 1s, 275/125 at 1.75s and wrap in both directions. The child finishes; its fill allocation keeps following the parent. Includes a resize and scale change at the same timestamp, installed local picks and a pinned old raster. These are geometry/clock checks, not assertions about main's private resolver objects.

The parent in these fixtures is **the viewport root**. Content parents and exchange through unanimated ancestors above remain open; no projected layout or cross-level forecast was added.

## `layout/tests/dimension_samples.rs` (outside the name filter)

- `dimension_sample_storage_is_sparse_and_identical_installation_is_a_noop`: checks optional heap objects, Arc pointer equality, dirty flags and sizeof. Internal only; the separate retained heap/workload gates measure real calls, bytes, visits and grants.
- `invalid_samples_and_foreign_pool_scopes_are_rejected_without_mutation`: NaN or alien `AxisFootprint` injection is private to the old engine. The atomic observable remains relevant: `a_fill_pool_reads_the_independent_viewport_offer_through_cross_axis_wrappers` refuses a sparse ancestor edit and a closed ordinary→Nearby move without losing the installed frame or clock. This is not a general remount/transport proof.
- `footprint_replay_preserves_bounded_allocation_for_every_subset`, `mixed_box_and_charge_samples_have_continuous_peer_allocation`, `same_box_different_charge_invalidates_retained_layout`, `interruption_captures_the_whole_sample_and_scale_is_applied_once`: the reference distinguishes a visible 50px extent from a charge of 300px. Replay/interrupt with separate charge, subsets and bounds at multiple scales remains open, not permission to accept bounds on animation keys. `static_piecewise_peers_bound_the_endpoint_and_resplit_each_sample` covers ordinary static bounded peers, not these replay cases.
- `content_to_definite_container_blends_child_distribution_without_a_start_jump`, `bounded_child_fill_demand_does_not_snap_its_implicit_parent`, `replaying_children_inside_a_mixed_pool_does_not_interpolate_them_twice`, `enabling_even_spacing_has_no_terminal_placement_jump`: open. Dependent content/implicit allocation and changes of distribution including even spacing; moving an independently sized literal parent is not equivalent.
- `equal_image_boxes_retain_syntax_dependent_aspect_policy`, `allocation_replay_keeps_visible_alignment_with_rotation_insets_and_layout_scale`, `owned_final_boxes_preserve_descendant_and_nearby_alignment_at_both_limits`, `wrapped_lines_and_float_slots_replay_their_own_planner_facts`: open for image-axis policy, transformed insets, descendant/Nearby overflow alignment, wrapping and float allocation, respectively.
- `parent_imposed_dimensions_take_precedence_over_a_retained_sample`: slider owns the track width even with a retained sample (560→460 after resize); not a Row/Column participant. Open for this exact overlay. `endpoint_replay_preserves_clipped_pixels_hits_and_scroll_geometry`: ordinary animated pixel ports have coverage, not replay of both endpoint policies in this fixture.
