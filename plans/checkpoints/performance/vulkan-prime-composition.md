# Fix missing pixels in Vulkan PRIME output

The [counter failure][before] was real, not a readback tolerance problem.
On the original producer, the new hardware regression test found different
pixels at frame index 5 **after** acquiring the exported sync file and
reading the DMA-BUF. It did not issue Skia readbacks inside the producer.

## Isolation

RX 7900 XTX, RADV Navi 31, Mesa 26.3.1, `/dev/dri/renderD128`. The test uses
[the original counter fixture][fixture], 1200×960 RGBA8888. The counter
precedes the decorated panel in paint order. Their ink is disjoint.

- Directly compositing onto a linear export lost adjacent pixels, often at
  x = 62 and 63, where opaque background became transparent. Rereading the
  same target without redrawing reproduced the same missing pixels.
- In a diagnostic run, 14 of 472 substitutions differed. An extra flush and
  submit between prefix and layer still gave three failures in 472. Moving
  the layer first was not a solution: a direct reference draw itself lost
  two pixels at x = 1164 and 1165 and differed from its own repeat.
- Composing both versions on a private GPU surface and copying the finished
  pixels into the export gave 472 matches in 472 comparisons, including
  checks of both transfers. This isolates a failing rendering path; it does
  not establish which driver or Skia operation is responsible.

## Change at `380f86e4`

[The Vulkan PRIME producer][producer] now clears and draws on one reusable
Ganesh render target. It replaces the **entire** fresh linear image with a
same-size, nearest-sampled `Src` draw. No blending against undefined memory,
CPU copy, extra submission or new device wait. Export still releases to the
external queue family, signals a sync file and retires the Vulkan wrappers
only after the existing completion check. The private surface never leaves
its owner. Exported allocations are not reused.

Both direct and experimental layer replay use this path. The temporary
OpenGL-only restriction on the disjoint-prefix probe is gone. This does not
turn on subtree caching for normal sessions. GL, Wayland presentation, DRM
scanout and binary headless output do not use this new composition step.

The producer charges the private surface once against its media quota before
allocation. The charge is 4,608,000 bytes for the fixture or 33,177,600 bytes
at 4K. Per-export grants and outstanding holder limits are unchanged. This
is a pixel payload, not measured VRAM or tree workspace. The optional cache
image is separate.

## Regression test

With matching Vulkan and OpenGL Skia libraries, run from the project root:

```sh
export EMERGE_DRM_TEST_RENDER_NODE=/dev/dri/renderD128
scripts/performance-lock.sh exclusive cargo test --release --locked \
  --manifest-path native/emerge_skia/Cargo.toml \
  --features wayland-all,presentation-probes,bench-diagnostics \
  vulkan_prime_counter_matches_direct_after_export -- --ignored
```

Leave `EMERGE_BENCH_VERIFY` unset for this test. [The test][test] pins both
direct exports, requires different ink between them, then checks 512 full
exports against the corresponding direct pixels. It requires 510 hits after
the cold draw and store. It checks the composition grant and reacquires both
pinned buffers after the producer is dropped. It needs a render node with
mappable DMA-BUF allocations and sync-file export.

For a separate in-producer comparison, use [the live commands][commands]
with `API=vulkan` and `EMERGE_BENCH_VERIFY=1`. This compares cached and direct
pixels on the same composition surface and checks the final linear image
against that surface. These validation timings include readbacks and must
not be used as performance samples.

## Results

The post-handoff test passed all 512 frames and both pinned rechecks at
`e57bc9ef`. The live counter and rectangle each matched on 280 substitutions.
The 4K marker matched on 304. Final-copy checks passed on all frames,
including the changing-label, fade and translation controls. The 63×31
[two-credit check][credits] also passed on both the discrete and integrated
render nodes with automatic selection, explicit Vulkan and explicit GL.

### Frame time without validation readback

[Per-run samples][samples], median of 31 run statistics in ms. `linear` is
the prior direct-to-export code, `off` is fixed direct replay, `layer` is
fixed replay with the same forced boundary as the [first run][before].
The fix and the cache are different comparisons.

| Workload         | Mode   |  Mean |   p50 |   p95 |  Draw |   GPU |
| ---------------- | ------ | ----- | ----- | ----- | ----- | ----- |
| 4K Interaction   | linear | 3.035 | 3.012 | 3.237 | 2.894 | 1.023 |
| 4K Interaction   | off    | 2.942 | 2.930 | 3.062 | 2.808 | 0.895 |
| 4K Interaction   | layer  | 0.341 | 0.335 | 0.390 | 0.256 | 0.164 |
| Counter edit     | off    | 1.060 | 1.045 | 1.122 | 0.987 | 0.252 |
| Counter edit     | layer  | 0.234 | 0.225 | 0.265 | 0.163 | 0.074 |

- **Fix alone:** the extra GPU copy did not increase typical 4K frame time.
  The mean improved in 29 of 31 comparisons. The three modes rotated order
  with `FRAMES=128`, `CAP=5000`, one credit and 80% tree headroom. The old
  control restored the original `device.rs` with the same diagnostic flags.
- **Tail:** 10 → 51 direct intervals above 4.167 ms per 3,968. Of the 51,
  41 came from a single run. An unrelated build was observed during the
  sweep despite the exclusive lock. A separate eight-pair control alternating
  480 intervals per run gave 3 → 3 late out of 3,840, with lower mean and
  p95 in every pair. Do not infer a pacing guarantee from these results.
- **Forced layer:** 78% lower mean on the counter, 88% on the marker versus
  fixed direct. The counter compares 32 edit/undo pairs per run in alternating
  order between modes. The cheap rectangle still loses (0.206 → 0.218 ms).
  Keep subtree caching experimental. Delivery is not monitor presentation.

[samples]: vulkan-prime-composition.csv
[credits]: ../headless-prime.exs
[before]: forced-layer.md#what-was-substituted-and-checked
[fixture]: ../../../bench/renderer.exs
[producer]: ../../../native/emerge_skia/src/session/prime_output/device.rs
[test]: ../../../native/emerge_skia/src/session/video/prime/tests.rs
[commands]: forced-layer.md#reproduction
