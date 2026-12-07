# Shared motion workload

`native/emerge_skia/src/tree/tests/allocations/shared_motion.rs` transposes the `main@1807828` shared-animation benchmark fixtures to kind-qualified EMRG v11. Real actor admission, sample, layout, seal and first/terminal observation, not an input/compositor/scanout benchmark. The default CI smoke uses 128 mounts/8 finite owners; select another case in a fresh process:

```sh
cd native/emerge_skia
MOTION_CASE=length MOTION_NODES=5000 MOTION_OWNERS=32 cargo test --release shared_motion_workload -- --nocapture
```

The 1024×1024 fixtures do not add click listeners. Compare the entire midpoint and terminal raster with ordinary layout; other fixed-clock pool tests cover inverse hits. At 120 nominal opportunities/s the interposer measures allocator/reallocator/free calls on the actor test thread. Timed work stops at seal plus acknowledgement, excluding raster verification. Report document/workspace (current, peak) **grants**, not RSS or backing. No speedup claim from single process samples.

`paint`, `pixel`, `length` each ran for 256/5000 mounts × 1/32 owners. Across all twelve runs: zero ordinary pass visits to the passive branch's leaves; zero warm allocations/reallocations/frees/bytes from sample through seal and acknowledgement after warmup. No regular allocation group preparation on paint/pixel, one cold and zero warm for length. Pass visits per sample for 1 owner were at most 3/16/9 and for 32 owners 34/202/164 respectively, unchanged with the larger passive branch. At 5000/32 the p50/p95 sample times (µs) were 83/88, 111/121, 108/114. Terminal acknowledgement was **not free**: 2 allocs/3 reallocs/2 frees, 752 bytes requested in each 32-owner run. Length cold admit+layout+seal took 15.1ms, requested 46,529,567 allocator bytes; document grants 1,918,730 current / 4,856,722 peak and workspace 71,244,768 current/peak. These measurements do not establish peak simultaneous process memory.

Mixed, independent, coupled, upward, sparse retarget and native presentation latency are distinct cases; do not extend these results to them.

`moving` uses a 600→800 literal Row width on a two-second loop. Child finite pixel→fill runs last one second. Compare each participating frame's geometry to ordinary edits at 0.5/1/1.5/2/2.25 seconds, including the parent's wrap after the child finishes. Release samples at 256/5000 nodes × 1/32 child owners run one joint endpoint preparation per changed offer, not one per owner (1 cold, 120 through the child's terminal). Zero passive leaf visits and zero warm calls after warmup. At 5000/32: 33 touched, 171 max pass visits, p50/p95 113/122 µs; terminal 752 allocator bytes, the parent's clock remains active. A symbolic or content-derived parent is **not** this case.
