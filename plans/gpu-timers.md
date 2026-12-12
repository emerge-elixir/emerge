# Retained GPU elapsed measurements (T0132)

Measure the UI draw on the actual device context only when renderer stats or stats logging is enabled. Report a separate, cross-backend `gpu.render_elapsed` in schema 28 (ms, count/min/avg/max), availability, outstanding samples and discarded/skipped queries. Populate the corresponding DRM fields for DRM. Leave the existing host metrics and frame cadence alone. No synthetic measurements from wall time, raster, presentation or target reuse.

- OpenGL: context-local bounded `TIME_ELAPSED` around the retained Ganesh flush/resolve (including GL FlushRead), not the window swap. Qualify timer support and counter bits; discard outstanding samples on GLES disjoint. Never read a result before availability.
- Vulkan: queue-local timestamp pairs around the actual drawing flush and submission after scene recording, on its own graphics family. Respect valid bits, wrap, timestamp period, submission order and resource lifetime. Preserve existing semaphore export, ownership and Wayland completion proof. No readback, forced completion or query-result waits for stats. These are elapsed intervals on the GPU timeline, not shader occupancy or isolated per-video costs.
- Keep one active and at most one closing stats window. Late completion, cancellation or invalidation closes the right window. A pending close must never fabricate idle stats or starve under continuous drawing. Poll outstanding work on its owner even after the last frame, not by requesting redraws. Disabled and unsupported paths must remain usable without polling.
- Check fixed-clock close/retry, cancellation, saturation, disjoint, conversion, teardown, schema, hardware-independent suites and actual GL/Vulkan hardware where available. Use a private compositor and/or a render node only, not physical scanout. Document scope, results and unresolved limits. Update the audit and commit after verification.

## Implementation and use

`diagnostics: [stats: true]` collects silently. Use `logs: [:stats]` instead for periodic summaries. Both use the same window. No new build flag or device eligibility requirement.

```elixir
{:ok, s} = EmergeSkia.stats(renderer, :peek)
%{available: true, render_elapsed: %{count: n, avg_ms: ms}} = s.gpu
# Check n > 0, pending_samples and lost/skipped sample counters before comparing runs.
```

[Query accounting](../native/emerge_skia/src/session/stats/gpu.rs) uses eight slots per enabled drawing context, no query resources when disabled or unsupported. The device owner checks for completion when servicing work and schedules a 2 ms retry only with pending samples. A full bank skips the sample. A read error or a still-unavailable result after 2 seconds disables that bank and cancels outstanding samples. This is not a GPU watchdog: a blocked driver call still blocks its thread. Teardown destroys GL names while current; Vulkan retires any remaining command buffers before freeing them, keeping uncertain resources alive rather than risking use after free.

- [GL](../native/emerge_skia/src/session/stats/gpu/gl.rs): desktop core 3.3+ or GLES `EXT_disjoint_timer_query`, nonzero counter bits. Wayland `FlushRead` itself can flush, so include it. End before the existing context submit, not after a host wait. The DRM raster-upload path is not a GPU UI draw.
- [Vulkan](../native/emerge_skia/src/session/stats/gpu/vk.rs): the same queue and family used by drawing Ganesh. Pre-recorded reset/start, execution barrier, flush/submit, then end with a per-slot fence. Fence status prevents old availability from a previous use passing before GPU reset. Read 64-bit results without `WAIT`, apply the family's valid-bit mask and device period. Wayland submits the draw asynchronously before the end marker and retains the existing synchronous completion proof after it. DRM and PRIME keep the original semaphore handoffs. No query-result wait, device readback or change to scanout ownership.
- **Discriminating check:** an initial implementation bracketing just explicit Vulkan submit measured 0.038 ms for both flat and 48-layer Wayland frames. Ganesh's `resolve_and_mipmap` can submit MSAA work inside the flush. Starting before that call recovers the load response. Both APIs time a device interval, which can include gaps while the CPU feeds work. They do not measure pure busy time or every operation a driver could issue before flush. Compare warmed runs on the same backend. Draws include sampled video where present, not separate import, retention-copy, presentation or decoder timings.
- [Windows](../native/emerge_skia/src/session/stats.rs): `:take` seals the active window. If draining, retry `:take` for that same window; `:peek` already reads the next one. Logging reschedules a pending report without issuing a draw. `:reset` discards both windows; a late receipt counts only as stale. [T0132 and controls](../native/emerge_skia/src/session/stats/gpu/tests.rs) distinguish a delayed report from an empty one, preserve its frame count on cancellation, and verify late completion, saturation, failure, stale and disjoint accounting. A discarded drawing may still cost GPU time. The count is neither installed frames nor physical presentations.

## Device evidence

Run `mix run --no-compile plans/checkpoints/gpu-timers.exs` on a private GPU Wayland compositor with a matched `[wayland: [:opengl, :vulkan]]` build and `EMERGE_DRM_TEST_RENDER_NODE=/dev/dri/renderD128`. The [probe](checkpoints/gpu-timers.exs) changes real ink every frame and waits for each sample without another draw. Two complete runs passed. Representative AMD Radeon 890M, private headless Weston 15, 960×640; mean **device ms** over 24 samples per cell:

| Target | Solid | 48 translucent gradients | Solid again |
| --- | ---: | ---: | ---: |
| Wayland OpenGL ES | 0.146 | 3.197 | 0.150 |
| Wayland Vulkan | 0.248 | 3.357 | 0.203 |
| Headless Vulkan PRIME, one credit | 0.197 | 3.195 | 0.183 |

Each run returned 216 measured samples with no disjoint, failed or saturated queries. This is a direction check, not a performance threshold or backend ranking. Both Wayland summaries separately showed two producer turns, one actual draw, one reused target and one handoff, then idle with no samples. Exclude startup configure work explicitly: it can discard a real draw before installation. The existing [renderer pair](checkpoints/video/renderer_pair.exs) passed for both consumers with one-credit ownership and exact pixels. In an instrumented run each consumer had five GPU samples for five draws, distinct from two direct imports.

`EMERGE_DRM_TEST_RENDER_NODE=/dev/dri/renderD128 cargo test --offline --no-default-features --features wayland-all,drm-all render_node_ -- --ignored --nocapture` passed all three checks, including three measured retained buffer draws per DRM GPU API with pixels verified. No physical seat or scanout used. No evidence here for other GPUs, physical timing, or deliberate hardware clock disjoint/device loss.

## Suite verification

Default Rust 846 passed / 8 ignored; CPU-only 817 / 7; Wayland + DRM all 925 / 12. Strict library Clippy passed default, CPU-only, Wayland + DRM all, DRM all, Wayland Vulkan-only, Wayland + DRM GL and Wayland + DRM raster builds. Formatting and historical audit verifier (1,187 records / 626 references) passed. The first Mix run during a cold Skia build missed the initial blue pixel in `unsupported_features_test.exs:1016`; six focused runs and the full seed-17 rerun (`--max-cases 4`) passed, 1,408 / 48 excluded. No timeout or assertion changed to accommodate that result.
