# Single-allocation typed recording pools

Coallocate the bank control with its first run. Preserve checked layout, rollback on allocation failure, immutable pinned reads and one allocation per explicit growth. Count one bank lifetime share per occupied slot plus the writer, not per handle clone. Test reserve/fill/clone/reuse/free with the allocator interposer, including first-allocation failure; check over-alignment, recursive and cross-thread final release with Miri. Compare against the immediately preceding arena implementation on the same full click. This is per typed pool, not one heterogeneous allocation for the renderer.

[Implementation and results](checkpoints/performance/single-allocation-pools.md).
