# 4K Showcase: direct GPU outline replay

**Goal:** deliver changed 3840 × 2160 frames within 4.167 ms (240 FPS) on
this machine. This is a throughput test. It does not measure scanout.

## Default headroom after reservation changes

The [workspace changes][workspace] now admit all 11 unmodified tabs at
80% spare headroom and the original 512 MiB limit. Repeated the moving
marker test below with `FRAMES=960`, omitting `HEADROOM`. Renderer code
at `dc8edb94`, same demo, machine and dual-API setup for Vulkan. Each
API beat 240 FPS on average and at p95 on every tab. Of 10,560 intervals
per API, 2 were late on OpenGL and 10 on Vulkan. None were late on
Interaction. This is one run per API, not a deadline guarantee.

| Tab               | GL FPS | GL p95 ms | VK FPS | VK p95 ms |
| ----------------- | -----: | --------: | -----: | --------: |
| Layout            |  426.4 |     2.549 |  335.0 |     3.300 |
| Text              |  522.3 |     2.010 |  415.3 |     2.597 |
| Assets            |  461.0 |     2.267 |  326.8 |     3.311 |
| Borders           |  476.2 |     2.201 |  337.2 |     3.205 |
| Nearby            |  460.0 |     2.267 |  350.3 |     3.067 |
| Scroll            |  692.7 |     1.506 |  453.9 |     2.428 |
| Keys              |  575.3 |     1.799 |  381.7 |     2.847 |
| Interaction       |  423.7 |     2.446 |  330.2 |     3.098 |
| Mouse coordinates |  568.5 |     1.857 |  418.3 |     2.671 |
| Animation         |  672.7 |     1.579 |  488.5 |     2.108 |
| Video Interop     |  581.7 |     1.806 |  413.8 |     2.694 |

## Original outline replay change

In a diagnostic build of `7c2f72af`, one warm Borders frame visited 5,139
glyphs. The 256-entry table cleared all entries when full. It rebuilt 763
outlines in 2.83 ms of a 4.68 ms recording. Scroll visited 2,100 glyphs
with zero misses. These are individual samples, not timing averages.

`c5be0b74` bounds the existing per-painter geometry table by both 2,048
entries and 2 MiB of estimated Skia outline payload. A miss evicts only as
many oldest entries as it needs. Table and queue overhead are additional;
this is not a GPU residency estimate. Oversize entries still draw. Custom
fonts still use scene-owned paths. No subtree storage or new pixel reuse.

## Changed frames, OpenGL PRIME

Run [Showcase frames][frames] as in the [benchmark instructions][bench],
with `HEADROOM=0`, `CAP=1000`, `API=opengl` and `/dev/dri/renderD128`
(Navi 31, Ryzen 9 7950X). Before: `7c2f72af`, `FRAMES=480`; after:
`c5be0b74`, `FRAMES=960`. Same local compiled `emerge_demo` for both:
`5996e4c` plus uncommitted changes, including Mouse coordinates. This is
not a result for the clean demo commit. One run each, 48 warmup frames per
tab. FPS from elapsed delivery time, p95 from individual intervals in ms.

| Tab               | Before FPS | After FPS | p95 before | p95 after |
| ----------------- | ---------: | --------: | ---------: | --------: |
| Layout            |      223.2 |     431.9 |      4.877 |     2.519 |
| Text              |      254.0 |     516.4 |      4.134 |     2.050 |
| Assets            |      209.8 |     466.3 |      5.317 |     2.391 |
| Borders           |      192.5 |     480.8 |      5.514 |     2.168 |
| Nearby            |      230.5 |     473.6 |      4.709 |     2.231 |
| Scroll            |      698.6 |     695.3 |      1.483 |     1.491 |
| Keys              |      282.3 |     563.8 |      3.890 |     2.011 |
| Interaction       |      190.2 |     432.8 |      5.750 |     2.434 |
| Mouse coordinates |      311.5 |     578.7 |      3.370 |     1.802 |
| Animation         |      380.5 |     675.0 |      2.811 |     1.583 |
| Video Interop     |      284.6 |     573.2 |      3.787 |     1.838 |

No post-change interval exceeded 1000/240 ms in this run. Mean GPU query
times ranged from 0.266 to 0.389 ms, with 959–961 samples and one pending
per tab. PRIME delivery is not a fence wait. The moving sibling forces
new output, not app edits, pointer input or scrolling. Video Interop shows
startup placeholders; the demo's media pipelines are not running.

**Admission is separate.** With the default 80% spare headroom, Interaction
failed admission even in `SHOWCASE_MODE=mount` without the moving marker.
Both columns use 0% spare headroom, the same default 512 MiB workspace
limit and one fresh renderer per tab. No admission policy change. See the
[workspace breakdown and first-frame experiment][workspace].

A second OpenGL run with 40% headroom (480 intervals per tab) admitted all
11 tabs and averaged at least 316 FPS on each. There were 117 late frames:
80 on Interaction, 36 on Mouse coordinates and one on Animation. This is
not a guarantee of zero missed deadlines under other conditions.

## Completed frames, Vulkan PRIME

Same post-change run settings but `API=vulkan`, in an isolated dual-API
build (`wayland-all,presentation-probes`, probes inactive). The [Vulkan
producer][vk] waits for device idle before returning each export. This
includes GPU completion but still excludes the compositor and scanout.
All 11 tabs beat the target on average and at p95. Of 10,560 intervals,
11 exceeded 4.167 ms: ten on Layout and one on Assets.

| Tab               |   FPS | p95 ms |
| ----------------- | ----: | -----: |
| Layout            | 323.5 |  3.374 |
| Text              | 427.8 |  2.625 |
| Assets            | 329.8 |  3.245 |
| Borders           | 354.7 |  2.993 |
| Nearby            | 358.1 |  2.929 |
| Scroll            | 461.0 |  2.252 |
| Keys              | 392.3 |  2.744 |
| Interaction       | 325.7 |  3.299 |
| Mouse coordinates | 433.5 |  2.383 |
| Animation         | 490.7 |  2.115 |
| Video Interop     | 427.2 |  2.432 |

## Sealed scenes

Saved `render_cache_before` and `drawing_opt_before` at `32f3aa8d` using
[Criterion][criterion] with `--features bench-diagnostics --bench renderer`.
Against `drawing_opt_before`, CPU geometry dispatch for a pair of decorated
counter scenes fell from 11.073 ms to 0.203 ms. The solid-box control went
from 463 ns to 408 ns. These use a null canvas, not GPU timings.
The raster and skip paths were not modified. The changing-panel raster
control measured 2.8% slower and the skip checks about 0.2 ns slower in
that comparison. The `render_cache_before` comparison also showed a 98%
geometry time reduction; the solid-box raster case was 6.3% slower in that
run. Do not infer a raster or skip improvement.

[bench]: ../../../bench/README.md#4k-showcase-frame-throughput-linux
[frames]: ../../../bench/showcase_frames.exs
[workspace]: interaction-workspace.md
[vk]: ../../../native/emerge_skia/src/session/prime_output/device.rs
[criterion]: ../../../native/emerge_skia/benches/renderer.rs
