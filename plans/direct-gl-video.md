# Direct EGL DMA-BUF video

Wayland and DRM OpenGL now sample producer textures on the existing Ganesh drawing context. The old private GLES readback worker is gone. DRM raster upload does not gain video import by using EGL for output. DRM Vulkan still uses its separate staged reader. This work concerns **input**, not headless OpenGL export or direct scanout.

## Admission and rendering

- The selected EGL display must support explicit DMA-BUF modifiers. Each advertised format has passed a cropped pixel comparison on that drawing context, not just an extension or format query. Linear GBM fixtures test ABGR8888, ARGB8888, XBGR8888, XRGB8888 and NV12 independently. A real VA export separately qualifies the decoder modifier, even if linear NV12 passed. `direct_gpu_video_formats` lists FourCC names, not permission to submit arbitrary modifiers.
- Each plane view uses its actual FD, modifier, offset, pitch and dimensions. EGLImage siblings outlive the transient EGLImage handles. Packed frames use one texture; opaque alpha uses the corresponding X view. NV12 binds R8 and GR88 views of one object. [The SkSL shader](../native/emerge_skia/src/session/video/prime/direct/nv12.sksl) samples both in the UI draw, clamps to visible texels, reconstructs chroma and converts full/limited BT.709 to sRGB. Centered linear input keeps the prior containing-2×2 chroma convention. Unsupported or failed imports preserve the old picture and caller ownership. There is no host retry.
- The [shared reader](../native/emerge_skia/src/session/video/prime/direct/mod.rs) uses the same acquisition, per-target turns, installed membership, frozen departures and bounded hold as [Wayland Vulkan](direct-video-composition.md). New work and retention deadlines wake the draw owner even without a new scene. An unused superseded picture needs no copy. A still-needed picture can detach into a GPU-owned texture after 80 ms, or after the first draw for a known local one-credit producer. GL retention credit budgets padded RGBA storage, not a measured driver allocation.
- Lease return requires successful GPU completion on the draw context (synchronous Ganesh submit, not release-fence export). Uncertain completion quarantines resources. Counters separate direct imports, recorded external draws, retention copies, retained draws and host snapshots. Imports are not presentations and their elapsed times include host waits.

## Reproduction

Use a private GPU-backed Wayland compositor and set `XDG_RUNTIME_DIR`, `WAYLAND_DISPLAY` and `EMERGE_DRM_TEST_RENDER_NODE` to its actual GPU. No KMS device is required. With a matching test NIF for the main project, run from `native/emerge_skia`:

```sh
cargo test --offline private_wayland_dmabuf_session -- --ignored
cargo test --offline --no-default-features --features drm-all render_node_ -- --ignored
```

From `emerge_demo`, with a matched Wayland OpenGL + Vulkan build (the PRIME **producer** remains Vulkan):

```sh
export MIX_ENV=test EMERGE_TEST_GL=1 EMERGE_VIDEO_REFERENCE=1
for check in renderer_pair direct_departure decoded_wayland concurrent_feeds; do
  mix run --no-compile ../emerge/plans/checkpoints/video/$check.exs || break
done
```

The optional [FFmpeg VAAPI comparison](checkpoints/video/decoder_reference.exs) downloads an independent test reference only. It compares all RGB channels in the interior 476×266 area of the 480×270 final frame. Waiting for the final frame avoids mistaking a submission receipt for an installed frame. Set `EMERGE_TEST_GL=0` to check the Vulkan consumer.

## Checked on AMD Radeon 890M, `/dev/dri/renderD128`

- Private GPU-backed Weston, Mesa radeonsi GLES 3.2: all five linear names qualified. The public linear NV12 check matched the asymmetric crop, observed one release, rejected a bad crop without taking ownership and remounted empty.
- Both real VAAPI pipelines (H.265 and H.264, modifier `0x0200000010401b04`) submitted 177 frames each with changing output. Maximum interior channel error against the independent final-frame reference: 1/255 for each OpenGL run.
- One-credit Vulkan export → OpenGL composition: exact captures, scaled crop, backpressure, retained redraw after lease return, failed submission preserving the old picture and late shutdown passed. Two occurrences shared the picture; a departing occurrence stayed red while the live one turned white.
- Five concurrent demo feeds: 30 distinct captured samples per panel. Two five-second windows saw 368/387 direct imports, 828/869 external draws, 0/2 retention copies and 0/7 draws of retained copies. Zero DMA-BUF host snapshots, stale submissions, rejections or busy refusals. Average host import including waits was 0.189/0.213 ms; this is not GPU time or display latency. Native lease releases (365/387) can cross windows.
- DRM render-node tests compared retained GL draws using real imported NV12 against independent raster pixels, checked packed opaque, straight and premultiplied alpha, and exercised raster upload and staged Vulkan. This does **not** certify physical KMS presentation or cable recovery.
- Regression checks: 787 default, 834 `drm-all` and 814 Wayland Vulkan native tests passed (8/11/8 ignored). Strict library Clippy passed for CPU, Wayland GL, DRM GL, Wayland Vulkan, DRM Vulkan and combined builds. Vulkan render-node, one-credit and both decoder checks passed (2/255 maximum reference error). Demo video tests: 28 passed. Full Mix seed 17: 1,378/1,386 passed, 48 excluded; the same eight failure names as before this change.
