# Optimized recording pool construction

Baseline: `723e6a2`; [first-visit profile and rejected global width](checkpoints/performance/workspace-provision.md).

1. Keep glyph IDs, positions (including multiline bands), and commands separate in the compiler and recording demand. Do not change the emitter, editor limit, reader count or headroom.
2. Give page pricing and allocation one leaf/fork count formula. For each fresh exhaustive live ID/position bank, compare 32 and 128 using actual item size, record count and reader versions. Take 128 only when it needs fewer slots and costs no more. Bind that geometry before filling the fresh bank. Carry the quoted draw demand to construction; read the installed geometry when pricing in-place growth. Detached, clipped-window and other typed banks keep their fixed policy. Immutable readers continue to own their original pages; no allocation is deferred to paint or retirement.
3. Test width decisions, fragmentation and pinned cross-page reads, including unlike ID/position extents, quota boundaries and window growth. Run the native suite, both fitting-edit gates, Clippy, and Mix tests against the candidate NIF. Compare fresh VMs on unchanged Showcase (changed callback, mount, workload, RSS), the tight-limit Layout upload, raster control, charged peaks and frame digests. Record regressions and limitations.

Scope: implement the measured sizing/construction optimization, not speculative slab storage, background destruction, or a new allocator. Revisit those separately with ownership and memory evidence.

Implemented and qualified: [results, raw samples and test status](checkpoints/performance/optimized-recording-pools.md). No slab or global-width change.
