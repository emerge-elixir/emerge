# Animation opportunity to installed frame

Post-merge build `543d227`, Linux release NIF. The [temporary probe](../../../bench/support/animation-install-probe.diff) timestamps a native animation tick **when issued** (not its predicted sample time), then timestamps installation **after the front scene and display bundle are replaced**. A Wayland raster run also timestamps receipt of a real `wl_surface.frame` callback for the preceding installed scene. The clock is native monotonic throughout. A binary frame message, a sealed scene, a screenshot and a pointer-click callback measure different intervals.

| Workload / output | Samples | Tick → install p50 / p95 | Install gap p50 / p95 | Callback → next install p50 / p95 |
| --- | ---: | ---: | ---: | ---: |
| [`coupled`, 5000 mounts / 32 finite siblings](install-samples/coupled.csv), 1024² binary headless | 241 | 7.31 / 8.12 ms | 8.44 / 8.91 ms | no compositor |
| [`upward`, 5000 mounts / 32 fill loops](install-samples/upward.csv), 1024² binary headless | 75 | 8.14 / 8.59 ms | 8.39 / 8.83 ms | no compositor |
| [Unary natural parent](install-samples/protocol.csv), 96×48 Wayland `wl_shm`, private protocol peer | 45 | 0.27 / 0.49 ms | 16.87 / 17.43 ms | 16.71 / 17.29 ms |

One run per workload. Keep generation 1/revision 1, one install per distinct sampled opportunity. Exclude revision 2: the withdrawal can carry a preceding tick. Percentiles use nearest rank. At the configured 120Hz headless cap and nominal 60Hz Wayland period, **zero installation gaps ≥1.5 periods** in these samples (max 9.63 / 8.97 / 17.61 ms respectively). This is an inter-install pacing check, **not** missed physical vblanks. The peer answers callbacks on commit rather than scheduling a hardware refresh. A callback can therefore precede both client pacing and layout, unlike headless tick issue. No hardware/compositor missed-period result is available from these runs. Logging itself perturbs timing.

## Reproduction

- Use a disposable checkout at `543d227`, apply the probe with `git apply bench/support/animation-install-probe.diff` (supply the path from the results checkout), build `native/emerge_skia` with `cargo build --release`, and load that NIF **only** into an isolated copy of the test app's `priv/native`. No per-frame diagnostic output is included in release sources.
- Fresh VM per headless workload: `MIX_ENV=test mix run --no-start --no-compile plans/checkpoints/animation/shared_presentation.exs headless 5000 coupled 32`, then `upward 32`. The script checks real output strips and withdrawal. Its last ink predicate is not a timestamp for a terminal receipt.
- For the Wayland sample, build the private peer as in `scripts/test-wayland-input.exs`, set `WAYLAND_DISPLAY` to an unused private socket, `EMERGE_TEST_INPUT_PEER` to that executable, and run just `the committed child fills from its current parent offer, not the viewport` in `test/emerge_skia/wayland_input_protocol_test.exs` against that isolated build with `--no-compile`. Save the `ANIM_INSTALL` rows, identified by generation/revision/serial/opportunity. `-1` means there was no matching preceding install or callback.

## Independent gates on the uninstrumented merge

`cargo test --release shared_motion_workload -- --nocapture`: both `coupled` and `upward` passed at 256 and 5000 mounts × 1 and 32 owners, including the separate sparse replacements. No warm allocator calls or visits to passive leaves. This protects the same-parent sibling hold/release policies as well as the deliberately different nested sizing rule. The default 20k fixture delivered a frame. With the 20k content-edit wire, first prepare was 26 allocation calls / 7776 requested bytes; apply, commit, install and refresh through seal had zero allocator calls. These counts are not grants or RSS.
