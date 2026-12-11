# Missed refresh periods on a paced Wayland compositor

**Result:** the raster client missed no **virtual output** refreshes in the four fixed runs below. This counts presentation feedback on actual surface commits, not installation times or callbacks. It does **not** certify a physical monitor, a GPU backend, a universal zero-drop rate, or an input-to-photon latency.

Private Cage 0.3.1 / wlroots 0.20.2, X11 backend and pixman, on Xvfb with Present. The compositor configured a 1024×768 scale-1 buffer. It reported no refresh period in `wp_presentation`, but supplied increasing output media-stream counters (MSC); timestamps and MSC deltas give 60 Hz. Feedback flags were zero: no claim of hardware timestamps or scanout. Default uncapped Wayland raster session. Each run uploaded a one-second linear translation loop, ran for ten seconds, withdrew it, then drained feedback. The 5k cases add the same visible sweep as a Nearby overlay to the 5,000-mount / 32-owner [shared workload](shared_workload.exs); even when some size tracks settle, the surface still needs a new frame.

| Workload | Committed / presented | Discards | Skipped refreshes / intervals | Presented Hz | Longest gap |
| --- | ---: | ---: | ---: | ---: | ---: |
| Sweep, before cadence fix | 245 / 245 | 0 | 355 / 599 (59.27%) | 24.44 | 100.737 ms |
| Sweep | 602 / 602 | 0 | 0 / 601 (0%) | 60.006 | 17.810 ms |
| Coupled + sweep | 601 / 601 | 0 | 0 / 600 (0%) | 59.999 | 18.004 ms |
| Upward + sweep | 601 / 601 | 0 | 0 / 600 (0%) | 60.007 | 17.907 ms |
| Sweep, repeat | 602 / 602 | 0 | 0 / 601 (0%) | 60.002 | 17.883 ms |

**What changed:** a callback arriving just before a scheduled sample used to postpone preparation by another refresh. With no mode report, the resulting long callback interval could then become the estimated period. Keep an already armed opportunity and use the shortest corroborated pair of intervals on the current output instead of learning a lower rate from a stall. A reported mode still wins. Headless keeps its configured cadence. Neither feedback nor a pending timer can acknowledge an installation.

**Accounting:** join `feedback(surface)` to the raster `wl_surface.commit` by scene serial. Filter generation 1/revision 1 (the continuous track) and require one final `presented` or `discarded` outcome per such commit and one output. Do not count the first observed frame as a gap, startup, withdrawal, unused scene serials, or idle time. For successive presentations, skipped refreshes = `ΔMSC − 1`. Denominator = sum of `ΔMSC`. Discarded submissions are separate. A second check on Weston 15.0.1's headless pixman output produced 601 presentations, zero discards, and no gaps ≥1.5 reported 60 Hz periods. It supplied **no sequence**: timestamps alone cannot establish that output’s exact skip count. Tree/layout and install timing are [separate measurements](install-samples.md).

**Reproduce:** use a dedicated test build (`cargo build --release --features presentation-probes` in `native/emerge_skia`); copy its `libemerge_skia.so` to `priv/native/emerge_skia.so` in an **isolated matching Mix app build**, not a production installation. Start a private Xvfb with Xauthority and TCP disabled, then, with its `DISPLAY`, `XAUTHORITY`, a private mode-0700 `XDG_RUNTIME_DIR` and that `MIX_BUILD_PATH`:

```sh
export MIX_ENV=test ERL_FLAGS='+S 4:4' WLR_BACKENDS=x11 WLR_RENDERER=pixman
for task in '' coupled upward; do
  EMERGE_PRESENTATION_PROBE=1 cage -- mix run --no-compile --no-start \
    plans/checkpoints/animation/paced_output.exs $task 2>"${task:-sweep}.log"
  elixir plans/checkpoints/animation/presentation_report.exs "${task:-sweep}.log"
done
```

The same client/report can be run on an authorized physical Wayland seat. Check feedback flags, output, counters, refresh changes and discards there. Logging is opt-in and can perturb timing. Do not use the test compositor's result as a physical-display acceptance threshold.
