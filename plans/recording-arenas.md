# Change the physical storage of immutable recording pools

Preserve the previous worst-case quote, per-type slot geometry, reader and editor limits. Replace independent Arc allocations, free-list entries and per-leaf Vec buffers with nonmoving typed runs obtained before acceptance. A run contains uninitialized slots with inline payload; only occupied slots contain Rust values. Initial reserve and teardown must scale with runs, not logical slots. No allocator call on issue, read, last release or fitting edits. Preserve pinned generations and cross-thread ownership; account for the whole backing while pinned. Keep slot arithmetic, publication and panic cleanup in one audited module.

Test exact admission and failed growth, partial initialization, recursive payload drops, address stability and concurrent last readers. Compare against recording-capacity-bounds on the same full click; include repeats, mount, workload, RSS, quotas, pixels and the two fitting gates. Do not equate reserved address space with RSS or attribute the full click to recording storage.

Implementation, lifetime trade-offs, results and regression checks: [checkpoint](checkpoints/performance/recording-arenas.md).
