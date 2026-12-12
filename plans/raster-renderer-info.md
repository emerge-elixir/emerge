# Priority 2 — Raster renderer reports (T0135, T0165)

**Plan.** Verify public session reports for selected raster rendering, not GPU availability inferred from a compiled feature (D8).

- T0135: the headless binary delivery test already checks `vulkan_device: nil`. Verify the same result with statistics off and on, including after a real frame. Require a selected CPU renderer and CPU-only raster presentation.
- T0165: request explicit Wayland raster/CPU using the existing private Wayland protocol peer. After a real shm frame, check the selected API, no Vulkan device and exactly `[:cpu]` for raster presentation. Exercise it with a matched `[wayland: [:vulkan]]` build (Vulkan compiled, OpenGL absent) as well as the usual build. Check explicit `gpu_upload` refusal before connecting, without a display or GPU.
- Keep the private socket isolated from the desktop. Do not change runtime capabilities, build defaults or the renderer-info schema. Run native and Mix checks, update the audit and commit separately unless significant divergence needs discussion.

## Results

- [Headless diagnostics](../test/emerge_skia/diagnostics_test.exs) receive a frame in each stats mode and check the active collection state alongside `renderer_info/1`. Both report requested and selected `:raster`, `gpu: false`, `raster_present: [:cpu]` and `vulkan_device: nil`.
- [Private Wayland session](../test/emerge_skia/wayland_input_protocol_test.exs) waits for the peer to receive the window buffer before checking the same report. [Parser controls](../native/emerge_skia/src/session/wayland/mod.rs) admit CPU and refuse `gpu_upload` before any connection. The peer does not certify GPU rendering or physical presentation.
- The standard and isolated Vulkan-only builds each passed all 17 peer tests. In the isolated checkout `compiled_backends/0`, `compiled_vulkan_backends/0` and `compiled_opengl_backends/0` returned `[:wayland]`, `[:wayland]` and `[]`; Rustler built with `--no-default-features --features wayland,vulkan,wayland-vulkan-deps`. Its five diagnostics tests passed. No runtime behavior or repository configuration changed.

To repeat, use a separate checkout with `config :emerge, compiled_backends: [wayland: [:vulkan]]` in its `config/config.exs` after `import Config`. Run the following in that checkout and again with the standard configuration:

```sh
export MIX_ENV=test EMERGE_SKIA_BUILD=true
mix compile --force
mix test --no-compile test/emerge_skia/diagnostics_test.exs
elixir scripts/test-wayland-input.exs
```

Native: default 833 passed / 8 ignored; CPU-only 805 / 7; `--no-default-features --features wayland-vulkan` 860 / 8. Public diagnostics, options and renderer controls: 80 passed, 3 excluded.

Full Mix verification: 1,403 passed / 48 excluded with seed 17 and four concurrent cases. The initial eight-case run timed out at 100 ms waiting for a raw pointer press in `bounded_fill_test.exs:59`; both generated cases there passed six consecutive focused runs. No test timeout changed. Strict library Clippy, formatting and the 1,187-record audit verifier passed.
