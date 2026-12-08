# Shared motion workload

`native/emerge_skia/src/tree/tests/allocations/shared_motion.rs` transposes the `main@1807828` shared-animation benchmark fixtures to kind-qualified EMRG v11. Real actor admission, sample, layout, seal and first/terminal observation, not an input/compositor/scanout benchmark. The default CI smoke uses 128 mounts/8 finite owners; select another case in a fresh process:

```sh
cd native/emerge_skia
MOTION_CASE=length MOTION_NODES=5000 MOTION_OWNERS=32 cargo test --release shared_motion_workload -- --nocapture
```

The 1024×1024 fixtures do not add click listeners. Compare the entire midpoint and terminal raster with ordinary layout; other fixed-clock pool tests cover inverse hits. At 120 nominal opportunities/s the interposer measures allocator/reallocator/free calls on the actor test thread. Timed work stops at seal plus acknowledgement, excluding raster verification. Report document/workspace (current, peak) **grants**, not RSS or backing. No speedup claim from single process samples.

`paint`, `pixel`, `length` each ran for 256/5000 mounts × 1/32 owners. Across all twelve runs: zero ordinary pass visits to the passive branch's leaves; zero warm allocations/reallocations/frees/bytes from sample through seal and acknowledgement after warmup. No regular allocation group preparation on paint/pixel, one cold and zero warm for length. Pass visits per sample for 1 owner were at most 3/16/9 and for 32 owners 34/202/164 respectively, unchanged with the larger passive branch. At 5000/32 the p50/p95 sample times (µs) were 83/88, 111/121, 108/114. Terminal acknowledgement was **not free**: 2 allocs/3 reallocs/2 frees, 752 bytes requested in each 32-owner run. Length cold admit+layout+seal took 15.1ms, requested 46,529,567 allocator bytes; document grants 1,918,730 current / 4,856,722 peak and workspace 71,244,768 current/peak. These measurements do not establish peak simultaneous process memory.

Coupled, upward, sparse retarget and native presentation latency are distinct cases; do not extend these results to them.

`moving` uses a 600→800 literal Row width on a two-second loop. Child finite pixel→fill runs last one second. Compare each participating frame's geometry to ordinary edits at 0.5/1/1.5/2/2.25 seconds, including the parent's wrap after the child finishes. Release samples at 256/5000 nodes × 1/32 child owners run one joint endpoint preparation per changed offer, not one per owner (1 cold, 120 through the child's terminal). Zero passive leaf visits and zero warm calls after warmup. At 5000/32: 33 touched, 171 max pass visits, p50/p95 113/122 µs; terminal 752 allocator bytes, the parent's clock remains active. A symbolic or content-derived parent is **not** this case.

### Mixed: a Row reads the Column cross offer

`shared_animation 256 1 mixed` on `1807828` retains the 1s looping parent after finite release and idles after withdrawal. The equivalent retained wire initially failed admission (`viewport length keys require the viewport root`). Bit 37 admits bounded pixel/plain-fill Row width keys on the independent, ordinary cross axis of a stationary Column. Flow samples the actual inner offer *before* allocating the Row's children. A width at a unary, Nearby, content-dependent or distributing site is not admitted by this bit. Replacing an offer-relative width invalidates local Flow even when the normalized fill and incoming edge are unchanged.

`tests/motion/viewport.rs::a_cross_offered_row_reads_the_columns_padded_width_not_the_viewport`: 800px viewport, 420px Column with 20px insets. At .5s the Row and child are 175/63.75; a same-time sparse Column resize gives 225/76.25. Child finishes at 175 of 350, then follows the Row to 300 of 600; local picks, pinned hit and atomic refusal of an indefinite host are checked. Both public policies exercise the padded Column. Cage raster/GL/Vulkan sampled (child, Row)=(218,436)/(218,436)/(216,432) then (300,600) despite the 1280px window.

For `MOTION_CASE=mixed` the 600→fill Row wraps **at the child's 1s terminal**. Ordinary midpoint, terminal and subsequent frames are compared. 256/5000 nodes × 1/32 child owners: one cold endpoint preparation, one per changed offer, zero visits to passive branch leaves, zero warm allocator calls. Not a foreign sibling or content forecast and not scanout latency.

### Independent panels

Reference: `shared_animation ... independent` and `lengths/tests/continuation.rs::unrelated_mixed_panels_do_not_restart_or_block_a_finite_child` (both axes, all three reference publication modes). Red retained wire: “fill-width change requires a fixed-width Row with unrotated pixel or fill peers”. Bit 38 supports an ordinary leaf El's two-key pixel→plain-fill loop across a definite Column width, or across a definite Row height with start alignment. A Column can likewise sample its main height at that Row cross offer. These siblings don't compete for a split. The same leaf in a distributing-axis pool is still subject to the pool admission rules. No loop joins a finite barrier here.

`tests/motion/viewport.rs::independent_cross_axis_loops_do_not_restart_a_finite_child` checks the reference's finite 40/95/200 extents, continuing allocations through both 2s and 3s wraps, sparse withdrawal on only one mount, sorted and reversed order, pixels, local hits and a pinned scene at 0.5/1/2×. Both public headless modes test the finite child retaining its half while only one of the loops wraps. In Cage `wayland_pools.exs <api> independent` samples red/blue/green together: approximately (246,246,275) before wrap and (121,121,352) after it on raster/GL/Vulkan.

`MOTION_CASE=independent` adds the reference's unrelated 300→fill/3s leaf beside the 600→fill/2s Row, not inside it. All four 256/5000 × 1/32 release runs: 1 cold group preparation, 120 through finite release, zero passive branch leaf visits and zero warm allocator traffic. At 5000/32: 34 touched, 171 max pass visits, p50/p95 sample→seal+ack 132/140µs. Terminal requested 752 bytes. Compare ordinary frames including the unrelated leaf; removing the remaining loops produces the static share and stops the clock. Coupled and upward feedback are different fixtures.

### Coupled and upward reference fixtures

Ran the actual `1807828:native/emerge_skia/benches/shared_animation.rs` in release mode (`cargo bench --features bench-diagnostics --bench shared_animation -- N OWNERS CASE`). For each case, 256 and 5000 mounts × 1 and 32 owners. The only capture additions read `tree.get(&NodeId(i)).unwrap().layout.frame.unwrap().width` at `frame == 60` and immediately after release. These captures are **after** all preceding `frame * 1_000_000 / 120` opportunities, not a jump from zero to .5s. Do not compare the wall times of an instrumented reference binary with uninstrumented retained timings.

| Fixture | Owner count | At .5s: (Row, first owner, last node) | At 1s: (Row, first owner, last node) |
| --- | ---: | --- | --- |
| coupled | 1 | (1024, 356.7502, 350.49957) | (1024, 615.7522, 408.24783) |
| coupled | 32 | (1024, 33.65625, 150) | (1024, 28.385416, 115.6667) |
| upward | 1 | (358.74072, 117.48143, 4) | (97.98852, 97.98852, 4) |
| upward | 32 | (780, 30, 4) | (642.24133, 20.070038, 4) |

Widths agreed across the two passive-branch sizes. In `coupled` the last node moves out of the passive Column and becomes a 200→fill/2s loop after the finite Row owners. In `upward` the last node **stays passive**. The Row itself runs 600→content once above one or 32 40→fill/2s loops; there is no passive fill inside that Row. In all eight reference runs the foreign loop survived 1s, and removing the remaining policies at 1.000001s settled the tree with no active animation. These are publication and geometry controls, not renderer timings, display measurements or retained passes.
