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

This is not `adjacent_segments_use_previous_joint_endpoint_and_reanchor_siblings` or `looping_foreign_trajectories_are_characterized_per_sampling_schedule`. A repeating *fill source* is different even for two finite owners: in a pinned runtime probe (1u→3u twice beside 40px→fill over 3s) it starts at 560, but the second cycle starts at **523⅓**, not 560, beside a 76⅔ peer. This joint policy is now supported: `a_fill_repeat_reads_the_continuing_charge_at_the_first_sample_of_its_cycle` checks that exact reset and a first sample at 1.2s (502.8,84 rather than a replay of the unobserved 1s split). `repeating_fill_peers_share_coincident_starts_but_freeze_distinct_intervals_before_solving` follows pinned runtime traces for two repeating fill owners, with simultaneous and staggered wraps, both child orders, and a jump across both owners' boundaries. The predictions are frozen once per sample; no display clock is restarted. See the [scope and resource limit](fill-change.md#finite-repeats-from-fill).

## Adjacent sibling segments

**Covered:** `animation/lengths/tests.rs::adjacent_segments_use_previous_joint_endpoint_and_reanchor_siblings` on `1807828` → `tests/motion/adjacent.rs`. The red retained wire was refused (`regular fill width requires passive allocation peers`); it did not render a wrong midpoint. Bit 36 admits two ordinary participants in a stationary fixed-main-axis Row or Column: one once-only pixel→plain fill→pixel turn and one once-only pixel→plain fill policy. No weighted turn, foreign loop, passive third slot or cross-level forecast. Permissive projection can omit the turn in a three-child pool without dropping the legal forward policy, plain widths or listeners.

| ms from first display | turning child | continuing child |
| ---: | ---: | ---: |
| 0 | 40 | 40 |
| 500 | 170 | 105 |
| 1000 | 300 | 170 |
| 1500 | 170 | 365 |
| 2000 | 40 | 560 |

The second segment starts from **300**, the preceding joint goal. Its peer keeps its own clock: at the first opportunity on the new segment, freeze the peer’s old charge and interpolate the remaining curve to 560. If the boundary is first seen at 1200ms, the reference gives (248,196) then (170,332.5) at 1500ms, not (170,365). A sparse 600→800 offer at 1500ms on the on-time schedule preserves (170,365), then (105,562.5) and (40,760). When the peer has already finished, a changed target follows a linear interval to the group deadline. A replacement can change that target again without restarting the hold or letting an old terminal acknowledgement cut it short.

Fixed-clock tests check both axes, child orders, 0.5×/1×/2×, positions, pixels, local picks, pinned readers and idle. Additional fixtures check unequal periods, remaining cubic easing, missed samples, sparse scale/offer change and replacing a turn with a shorter one during a hold. Ordinary layout prepares one joint goal on the first sample and one on the turn; warm interior ticks need no endpoint solve. The pinned equal-duration heap gate measures zero allocator calls from sample through seal, including the turn (not a claim about new terminal receipts or presentation).

Public binary headless tests exercise both submission policies; detached RGBA and PNG equal ordinary edits to the **two literal starts**. Wayland `wayland_pools.exs <api> adjacent` crops on raster/OpenGL/Vulkan saw the red child near its turn (285/287/287), then shrinking (187/190/184) beside an expanding blue child, then (40,560) on all three. Crops are not a timing oracle. Native: 612 passed, 4 ignored; strict Clippy and format clean. 149 focused Mix tests including the hover sweep; 44 headless stages and 12 private Wayland peer tests passed. The full seed-17 run had the same 15 failing names as the preceding handoff checkpoint (21 exclusions). Both row controls delivered; the 20k content-patch gate still measured zero allocator calls from prepared apply through seal.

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

### Paint-only peers in distributing pools

`1807828:tree::animation::groups::tests::paint_fields_and_unbounded_clocks_do_not_form_finite_layout_barriers` distinguishes paint X/alpha/rotation from layout rotation; the private group ledger/deadline is not the output contract. `a_paint_only_peer_uses_ordinary_residual_space_beyond_a_finite_deadline` checks a looping leaf beside px→fill in both axes/orders at 0.5×/2×, matching static sibling charges, painted rotation/translation/alpha and local hits through the 800ms wrap and 1s finite terminal. The peer consumes the ordinary residual and continues to tick alone. No warm endpoint preparations; removing only paint idles. A geometry policy is not interchangeable. Bit 44 qualifies ordinary paint-transform leaves without entrances, exits, styles or scrollports, not foreign size forecasts. The public Row/Column runs cross the finite terminal under both policies. Cage `paint-peer` saw red reach 300 while the blue channel continued from ~115 to ~250 on raster/GL/Vulkan.
