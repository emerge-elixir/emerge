# Shared row-width change

A width change can now target a literal pixel width, fill or weighted fill in the same fixed pixel-width Row. Its ordinary children have independent unrotated El pixel/fill width declarations, no child layout scale, and no competing sizing/regular track (another width change is fine). A fit-content/wrapped row or an arbitrary bounded length is not this allocation. No new public helper or wire type.

At parent Flow, resolve the declared goals together using the existing `FillShares` calculation and actual inner width, gaps and display scale. A per-track allocation stamp avoids repeating that endpoint solve on an ordinary pulse. Offer samples to the ordinary splitter as fixed charges; passive peers consume the residual and acquire no tracks. The current scale and topology invalidate the stamp. The source remains a displayed size receipt, never the pose a discarded candidate would have shown. Detached layout still uses the declarations.

- `main@1807828:test/emerge_skia/live_length_change_test.exs` → same public headless test and `pixel_and_weighted_fill_use_the_joint_row_allocation_not_a_tween_of_weights`. In a 600px strip the widths go 40/560 → 170/430 → 300/300 and the x=200 click crosses on the 600–750ms sample. Weight 1→3 reaches 375 halfway. A reversal after a discarded 450px frame starts at the displayed 375.
- `two_fill_goals_hold_the_earlier_allocation_without_sharing_a_clock`: from 40/40, 1s and 2s changes reach 300/170 at 1s, then 300/300. Check actual ink and hits on both siblings throughout.

This does not qualify general symbolic regular/enter/exit rows, height shares, cross-level offers, content-dependent peers or forecast transport through arbitrary moving ancestors.
