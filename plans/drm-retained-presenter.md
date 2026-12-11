# Retained DRM renderer port

Reference: `main@1807828`, `backend/drm/{core,session,handoff,raster,gl,vulkan}.rs`.
The target here is the **renderer/output matrix**, not a second tree or a port of the legacy scene runtime.

1. Reconnect read-only connector discovery, exact modes, per-output leases and first-frame atomic handoff. Startup must not blank an inherited framebuffer. Use mode timings, not a hard-coded 60 Hz. Do not select or reserve an output during a build/test.
2. Render the sealed scene to an inactive XRGB8888 dumb framebuffer (raster), an EGL/GBM surface (OpenGL), or a GBM DMA-BUF imported by the explicitly selected Vulkan device (Vulkan). Keep the KMS card independent of the Vulkan selection node. Support raster with explicit GL upload. Auto prefers compiled GL, otherwise CPU; never silently change an explicit API.
3. Install only after a successful blocking atomic commit. Keep front buffer ownership through replacement/detach. Capture and hit routing must refer to the same installed bundle. Separate output refresh from client frame caps and report actual backend/API capabilities.
4. Exercise CPU-only, GL-only, Vulkan-only, combined, default and no-DRM builds, admission failures and retained session tests. Physical scanout/driver qualification is opt-in on an authorized seat. Record what was actually run.

Direct video import and display power/backlight/wake policy are separate from renderer selection; do not report capabilities or acknowledge changes that aren't implemented. Blocking commit and capture costs must not be described as main's asynchronous performance.

## Implementation and verification

Implemented in `native/emerge_skia/src/session/drm/`. The retained host reuses the connector/lease/handoff helpers and physical input decoder. All four presentation paths consume the same sealed scene. Vulkan releases the image to the external queue family, exports a binary semaphore as `SYNC_FD` and passes it to the plane's `IN_FENCE_FD`. KMS commits are blocking. On uncertain teardown the output stays reserved. The initial port detected loss but stopped; the follow-up below supersedes that behavior.

- Native: `cargo test --offline` (777 passed, 7 ignored); `cargo test --offline --no-default-features --features drm-all` (819 passed, 10 ignored). Strict library Clippy checked no optional features, `drm`, `drm,opengl`, `drm-vulkan`, `drm-all` and `wayland-all,drm-all`.
- Opt-in render-node checks: `EMERGE_DRM_TEST_RENDER_NODE=/dev/dri/renderD128 cargo test --offline --no-default-features --features drm-all render_node_ -- --ignored`. Both passed on amdgpu: three distinct scenes, pixel comparisons against the CPU raster tree for GL, raster upload and Vulkan, including waiting on Vulkan's exported fence. These tests do not acquire a KMS lease.
- Admission: the desktop build rejects the uncompiled backend. The actual `drm-all` library admitted each explicit path through validation, then returned the intentionally missing card path; no display device was opened. Testing default DRM power settings through the NIF caught the distinction between Elixir `nil` and a requested wake gesture.
- Physical handoff, connector isolation, scanout timing and disconnect/retirement remain unverified. Run `test/emerge_skia/{drm_hardware,drm_raster_hardware}_test.exs` only with a matching build and explicitly authorized `EMERGE_DRM_TEST_CARD`. The two-output case needs two connected outputs. Neither build success nor render-node pixels establishes physical scanout or asynchronous performance parity.
- ExUnit: 10 DRM admission, discovery and control tests passed against the actual `drm-all` NIF. Full desktop `mix test --no-compile --seed 17`: 1,367/1,379 passed, 48 excluded; all 12 failing names were present in the pre-port baseline. The physical tests are excluded by default.

## Follow-up: recover a leased output after hotplug

Keep the original connector, exact mode, lease and rendering API. On disconnect, retire scanout with a blocking disable, invalidate the output generation and stop input. Keep the tree and session controls alive. On reconnect, inspect routing again and redraw from the latest accepted tree, even without an edit; enable input only after the new commit. Test missed/long absences and failure boundaries without a display takeover. Card removal or an unprovable detach is not an ordinary monitor reconnect.

Implemented for raster, raster upload, GL and Vulkan after initial startup. Poll the leased connector's exact timing, plus the installed plane/FB binding so a short unplug/replug can be detected even on a static screen. A failed atomic commit probes immediately: a lost output may suspend; a rejected fresh handoff on a healthy connector is terminal. `hotplug_interval_ms: nil` disables this recovery. No fallback to a different display, mode or renderer.

The disconnected worker services controls and stop, but has no presented frame to capture. It holds the lease and bounded device buffers, not a queue of offline frames. A successful disable releases both GBM locks; Vulkan also waits for pending submissions before slot reuse. The next geometry generation re-seals the tree. Preserve the previous route's retirement obligation across the gap, never its hit regions or in-progress contacts.

Verification: 822 native `drm-all` tests and 777 default tests passed. The two amdgpu render-node tests passed (including GL releasing both front and pending BOs before the next draw). In a temporary test build with a file-driven connector, in-memory raster scanout and no physical input reader, the real retained worker passed static replay, two patches while disconnected, capture withdrawal, a failed commit followed by a fresh handoff, and stop without replug. This exercises the session, **not** kernel hotplug behavior.

For physical qualification on an authorized spare display, run `mix run plans/checkpoints/drm/hotplug.exs CARD CONNECTOR raster` with matching build features. Repeat with `upload`, `opengl` and `vulkan RENDER_NODE`. The interactive check requires explicit device selection and confirmation. No physical cable or modeset test was run here.

Desktop ExUnit: 23 focused checks passed; the full seed-17 run had the same 12 failing names as the renderer-port baseline (1,367/1,379 passed, 48 excluded).
