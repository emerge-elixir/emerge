# Retained grayscale verification

Use `MIX_ENV=test` and compile a matching NIF in each checkout. The contract is automatic picture/text separation, not identical Skia pixels across machines. The [public tests](../../../test/emerge_skia/headless_grayscale_test.exs) compare unpacked levels against independent white-on-black glyph coverage, including antialiasing and the hole inside “O”. They also check moving equal-luma ink, borders, a transparent SVG, pinned capture and media-only redraw. [Native mask tests](../../../native/emerge_skia/src/tree/tests/grayscale.rs) cover layers, gradients, shadows, clipping, scroll, rotation and sealed raster/vector replacements.

## Reference comparison

Run [parity.exs](parity.exs) in separate VMs with the same fonts and explicit raster. The script creates and removes a temporary uniform PNG; the photo check waits for its pixels, not just the first frame message.

```sh
probe=$PWD/plans/checkpoints/grayscale/parity.exs
(cd /path/to/main-at-1807828 && MIX_ENV=test mix run --no-compile "$probe" /tmp/main-gray)
MIX_ENV=test mix run --no-compile "$probe" /tmp/retained-gray
diff -qr /tmp/main-gray /tmp/retained-gray
(cd /tmp/retained-gray && export LC_ALL=C; for ext in frame rgba meta; do sha256sum *.$ext | sha256sum; done)
```

Nine 73×52 scenes × seven configurations (Gray8, Gray2 with/without dithering, both BW1 polarities with/without dithering): 63 matching frame payloads, 63 matching RGBA captures and 63 matching metadata records. Aggregate SHA-256 values for this run, in command order:

```
8b37cc02855573d27983b87b9012afab3a021e92c84c25ffdc5e8f37bbafe2cd
69b9d4c12440b357462672de8e37ff6fcc9fd6d6c1c8ce7d9d303f290a4927e5
8a12611be269c1c434c16114b2ba6d9e137daa502e70f046033a33b299ce2223
```

## Cost and bounds

[Settings and workload](timings.exs): release builds on Linux, 800×480 gradient with moving text, three runs per mode, one warmup then 40 edits per run. Mean host milliseconds, not a latency or refresh guarantee. `render_draw` measures rasterization and `present_submit` the final native handoff, not recipient work. Temporary `Instant` probes around `Channels::prepare` and its `scene.dither_policy()` call separated the policy from binary allocation and conversion. The script reports the public timings without these probes.

| Output | Raster | Policy | Copy/pack | Handoff | Peak extra policy/packing buffers |
| --- | ---: | ---: | ---: | ---: | ---: |
| RGBA8888 | 1.227 | — | 0.041 | 0.006 | 0 |
| Gray8 | 1.147 | — | 0.159 | 0.005 | 0 |
| Gray2 | 0.941 | — | 0.611 | 0.015 | 0 |
| Gray2 dither | 1.120 | 2.621 | 2.804 | 0.035 | 432,000 B |
| BW1 | 0.932 | — | 0.643 | 0.008 | 0 |
| BW1 dither | 0.978 | 2.398 | 2.540 | 0.022 | 432,000 B |

For comparison, the initial three-row scatter loop averaged 3.112 ms for dithered Gray2 packing and 3.225 ms for BW1. The shared codec gathers each contribution at its destination. On this fixture two 802-byte rows replace three 800-byte rows. An empty eligibility pass needs no protection pass or diffusion rows.

Peak extra bytes are calculated buffer lengths, not RSS. For N pixels the two passes reuse one N-byte plane with a continuous `ceil(N/8)` mask. The plane drops before allocating the two share rows; one-row panels need neither row. Source and pinned previous raster each take N bytes for packed formats or 4N for color and Gray8. Outgoing frames cost `stride × height`. Even at width one the packed source, outgoing binary and policy buffers fit within the existing RGBA source allowance. Ordinary Skia layers, replay resources, allocator overhead, receiver-held binaries and requested screenshots are separate. No extra full-frame surface is allocated on color output.

## Checks

- Default `cargo test --offline`: 802 passed, 8 ignored; `--no-default-features`: 776 passed, 7 ignored. Strict library Clippy passed default, CPU-only and combined Wayland/DRM builds.
- 56 focused ExUnit tests passed. A fresh CPU-only archive passed packed rendering, registered text and checksum rejection. With `stage-probes` and `EMERGE_TEST_STAGES=headless`, 79 tests passed across stage isolation, video interop and grayscale, including a rejected claim while a previous capture was pinned.
- Dithered Gray2 and BW1 delivered validated frames and unquantized corner captures at 1×1, 65537×1, 65537×2 and 2049×2048.
- Default-limit 320×176 public fixture: 20,000 rows, 60,001 elements, frame delivered. First fitting edit: preparation 7,896 B, no allocation calls in apply, commit, install or refresh/seal. No increase to storage or output limits.
- Full `mix test --seed 17`: 1,389/1,392 passed, 48 excluded. Compared by name with the original eight failures, all five grayscale-related failures cleared and none were added. The remaining three are the tree stats call, concurrent renderer asset roots and the Wayland Vulkan availability message.
