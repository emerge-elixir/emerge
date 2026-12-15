# Warning cleanup

1. Remove the four deprecated atomic updates without raising Rust 1.91, changing memory ordering or weakening admission. Check all native library and test targets, CPU, combined Linux presenters and optional diagnostics, plus the input crate. Fix findings at source, keep the same assertions, and run tests. Expand the existing Clippy gate to include tests if the pinned toolchain also passes.
2. Clear the Mix compiler/test warnings found during validation, including test-only malformed attribute lists. Preserve intentional diagnostic tests. Check formatting, full suites and warning-as-error gates. Record evidence and commit each pass separately.

## Native pass

- `fetch_update` is deprecated on 1.100.1, but its replacement `try_update` is unstable on the pinned 1.91.0. Two small checked compare/exchange loops retain the original Acquire load/retry and AcqRel success orderings. Admission rechecks the ticket after contention. Byte and control-slot claims share an overflow-safe bound and return the previous count. Four competing claimants verify distinct prior counts through saturation and unchanged state on refusal/overflow.
- Cleaned up all-target diagnostics (including 24 in the combined Linux test build and three boolean simplifications specific to the minimum compiler). The shortened test literal has identical f32 bits. CI now runs `cargo clippy --all-targets` with `-D warnings` instead of skipping tests.
- Cargo 1.100.1 also reported unused `arboard`: the linked Wayland clipboard uses the seat data device, not the uncompiled legacy manager. Removed only that dependency and pruned its lockfile closure. Restored the missing 780-byte painter test font from the SHA-256-verified upstream crate named in its README; the vendored painter source remains byte-identical.
- Strict locked all-target Clippy passed for the renderer defaults and input crate on 1.91.0, 1.98.0 and 1.100.1. On 1.98.0 it also passed for the painter, CPU-only, Wayland raster, standalone OpenGL and combined `wayland-all,drm-all,bench-diagnostics,stage-probes,presentation-probes,hover-trace,vulkan-probe`. These are Linux builds, not a Metal check.
- `cargo fmt --all -- --check`, default/CPU `cargo test` (1,084/1,053 passed, 8/7 ignored), forced Mix compilation and 26 focused Mix tests with warnings as errors, and 22 private Wayland protocol tests passed.
