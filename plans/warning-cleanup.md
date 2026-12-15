# Warning cleanup

1. Remove the four deprecated atomic updates without raising Rust 1.91, changing memory ordering or weakening admission. Check all native library and test targets, CPU, combined Linux presenters and optional diagnostics, plus the input crate. Fix findings at source, keep the same assertions, and run tests. Expand the existing Clippy gate to include tests if the pinned toolchain also passes.
2. Clear the Mix compiler/test warnings found during validation, including test-only malformed attribute lists. Preserve intentional diagnostic tests. Check formatting, full suites and warning-as-error gates. Record evidence and commit each pass separately.

## Native pass

- `fetch_update` is deprecated on 1.100.1, but its replacement `try_update` is unstable on the pinned 1.91.0. Two small checked compare/exchange loops retain the original Acquire load/retry and AcqRel success orderings. Admission rechecks the ticket after contention. Byte and control-slot claims share an overflow-safe bound and return the previous count. Four competing claimants verify distinct prior counts through saturation and unchanged state on refusal/overflow.
- Cleaned up all-target diagnostics (including 24 in the combined Linux test build and three boolean simplifications specific to the minimum compiler). The shortened test literal has identical f32 bits. CI now runs `cargo clippy --all-targets` with `-D warnings` instead of skipping tests.
- Cargo 1.100.1 also reported unused `arboard`: the linked Wayland clipboard uses the seat data device, not the uncompiled legacy manager. Removed only that dependency and pruned its lockfile closure. Restored the missing 780-byte painter test font from the SHA-256-verified upstream crate named in its README; the vendored painter source remains byte-identical.
- Strict locked all-target Clippy passed for the renderer defaults and input crate on 1.91.0, 1.98.0 and 1.100.1. On 1.98.0 it also passed for the painter, CPU-only, Wayland raster, standalone OpenGL and combined `wayland-all,drm-all,bench-diagnostics,stage-probes,presentation-probes,hover-trace,vulkan-probe`. These are Linux builds, not a Metal check.
- `cargo fmt --all -- --check`, default/CPU `cargo test` (1,084/1,053 passed, 8/7 ignored), forced Mix compilation and 26 focused Mix tests with warnings as errors, and 22 private Wayland protocol tests passed.

## Elixir compiler and Credo pass

- Kept exact positive-zero matches and pinned binary lengths explicit. Generated tests now carry their expected data or call a shared runtime check instead of compiling impossible branches. Tests for unsupported compositions and entrance handoffs no longer author the same dimension twice. No projection, warning or rejection policy changed.
- Fixed the 19 strict Credo readability findings and the hardware diagnostic output warning, preserving the device report. `mix format --check-formatted`, forced compilation with warnings as errors and strict Credo (317 files) passed.
- `mix test --no-compile --warnings-as-errors --max-cases 3 --seed 17` passed (1,513 passed, 49 excluded); changed test files 162 passed, 3 excluded. Matched stage-probe run passed 74, 37 excluded, including the forced panic. No compiler warnings. A headless test logged the previously observed dead target during teardown. The remaining 42 warning-level log messages were explicit `:warn_and_skip` behavior in two test modules, not compiler warnings.
- Additional native checks passed: painter 2 tests, input 17 tests, standalone Vulkan and Wayland Vulkan strict all-target Clippy on 1.98.0 and combined Linux plus diagnostics on 1.100.1.

## Follow-up: verify intentional warnings

Assert the expected feature diagnostics at the relevant upload, projection and patch sites, including the independently rejected size exit. Keep warnings observable to applications and fail tests if the expected warning goes missing. Recheck full output and the remaining native profiles.

- The two test modules now check the specific warning for every previously noisy case. Repeated projections on one renderer share a capture because the renderer deduplicates its diagnostics. Application logging, rejection and projection are unchanged.
- The first focused run exposed one intermittent entrance assertion (transparent instead of blue). Five isolated repetitions and the unchanged two-file retry passed. Split the two policy cases into independent ExUnit mailboxes so a terminal frame from one renderer cannot be read as the other's first frame. Kept all pixel assertions. The slider replacement test also waits for revision 2 and verifies that the old blue track is gone: its previous thumb alone could satisfy the final check before the viewport rerendered.
- The 73 focused diagnostic tests passed three consecutive runs; the slider test passed six. Final full Mix with warnings as errors: 1,514 passed (one additional test from the split), 49 excluded, no warnings or errors in output. Strict Credo, formatting and repeat native suite (1,084 passed, 8 ignored) clean.
- Strict all-target Clippy also passed the default release build and the separate DRM raster, Vulkan and OpenGL configurations on Rust 1.98.0. The combined Linux and diagnostics check passed on 1.91.0 as well as 1.98.0 and 1.100.1. No warning allowances added.
