# Tiled versus linear Vulkan PRIME

[Contract and pixel checks][plan] at `20667238`. Compare **the same build**
with one accepted layout at a time. Linear means the verified composition
and `Src` copy, never the faulty direct-to-linear path. Native means direct
rendering into the negotiated single-plane DMA-BUF, not Skia readback.

## Hardware and storage

Ryzen 9 7950X, Mesa 26.3.1 RADV. The RX 7900 XTX (`renderD128`) qualified
`0x0200000028a01f04`. The integrated Raphael GPU (`renderD129`) qualified
`0x0200000000401b03`. Both passed the handoff and crop tests. The following
sizes and all timings are for the discrete GPU. Never hard-code its layout
as the default for another consumer.

| Image     | Layout | Pitch | Bytes per FD | Private bytes | One credit |
| --------- | ------ | ----: | -----------: | ------------: | ---------: |
| 1200×960  | Linear |  4864 |    4,669,440 |     4,608,000 |  9,277,440 |
| 1200×960  | Tiled  |  5120 |    5,242,880 |             0 |  5,242,880 |
| 3840×2160 | Linear | 15360 |   33,177,600 |    33,177,600 | 66,355,200 |
| 3840×2160 | Tiled  | 15360 |   35,389,440 |             0 | 35,389,440 |

Offsets were zero. Charge `private + live credits × bytes per FD`. Tiling
saves 30,965,760 bytes (29.53 MiB) at 4K with one credit, not the entire
31.64 MiB surface: the tiled export is larger. With two credits the saving
is 28,753,920 bytes. This is media quota, not measured VRAM, tree workspace
or a layer-cache allocation.

## Changed frames

[Run statistics][csv], 31 alternating pairs per comparison. Linear ran first
on odd pairs. Below are medians of run statistics in milliseconds. Delivery
includes the producer's completion wait. Draw is host draw time; GPU is the
queue timer around flush and submission. Do not add them. No verification
readbacks during timing. One credit, fresh sessions, 80% tree headroom.

| Direct replay | Layout |  Mean |   p50 |   p95 |  Draw |   GPU |
| ------------- | ------ | ----: | ----: | ----: | ----: | ----: |
| 4K marker     | Linear | 2.775 | 2.755 | 2.948 | 2.641 | 0.726 |
| 4K marker     | Tiled  | 2.804 | 2.781 | 3.017 | 2.640 | 0.778 |
| Counter       | Linear | 1.069 | 1.057 | 1.118 | 0.994 | 0.248 |
| Counter       | Tiled  | 1.037 | 1.018 | 1.085 | 0.958 | 0.252 |
| Rectangle     | Linear | 0.198 | 0.194 | 0.219 | 0.149 | 0.068 |
| Rectangle     | Tiled  | 0.155 | 0.150 | 0.174 | 0.107 | 0.034 |

Removing the copy helped the cheap rectangle most. Counter mean improved in
23/31 pairs. The full direct 4K draw did **not** improve: tiled mean won in
only 12/31 pairs, with p50 up 0.9% and p95 up 2.3%. Neither layout missed
the 240 Hz budget in 3,968 timed marker intervals. GPU time on that scene
rose despite removing the copy. A private target and external storage need
not have the same rendering cost. This does not isolate a driver cause.

## Forced layer, not a production policy

| Forced replay | Layout |  Mean |   p50 |   p95 |  Draw |   GPU |
| ------------- | ------ | ----: | ----: | ----: | ----: | ----: |
| 4K marker     | Linear | 0.338 | 0.331 | 0.381 | 0.253 | 0.165 |
| 4K marker     | Tiled  | 0.268 | 0.262 | 0.308 | 0.183 | 0.097 |
| Counter       | Linear | 0.223 | 0.218 | 0.252 | 0.156 | 0.073 |
| Counter       | Tiled  | 0.188 | 0.182 | 0.209 | 0.121 | 0.044 |
| Rectangle     | Linear | 0.205 | 0.199 | 0.228 | 0.155 | 0.074 |
| Rectangle     | Tiled  | 0.166 | 0.160 | 0.191 | 0.119 | 0.042 |

When the [forced layer][forced] replaces most drawing with sampling, the
removed copy is a larger fraction of frame time. Tiled marker p50 fell
20.8%, p95 fell 19.2%, and both improved in 31/31 pairs. No late marker
intervals in either arm. Counter mean fell 15.9%. Tiled rectangle replay
still costs more with the layer than without it. These compare layouts,
not cache selection policies. The direct and forced series ran separately.

## Reproduction

Use the [benchmark setup][bench] and the same release build as the
[handoff test][plan]. Alternate `PRIME_MODIFIER=0` and the qualified native
value, hex without `0x`. Use `API=vulkan`, `ERL_FLAGS='+S 4:4'`, and
`scripts/performance-lock.sh exclusive` for all timing runs.

- `bench/renderer_frames.exs`: 1200×960, `PAIRS=32` after 12 warm pairs.
  First and second patch times are separate from the 64 measured patches.
  The probe adds `EMERGE_BENCH_LAYER=1 EMERGE_BENCH_DISJOINT_PREFIX=1`.
  Only counter and rectangle hit (87 each per run); other fixtures are
  direct controls even in probe mode. No late counts for this harness.
- `bench/showcase_frames.exs`: `CAP=5000 FRAMES=128 SHOWCASE_PAGE=interaction`
  after 48 warm frames. Mean is 1000 divided by reported FPS. Direct runs
  followed the six renderer cases in the same VM. For the probe, launch
  a fresh VM with `EMERGE_BENCH_LAYER=0` in the OS environment. Changing
  the BEAM environment after loading the NIF did not switch the selected
  child. Discarded those zero-hit marker runs. The separate probe series
  had 176–177 hits per run including warmup.

## All tabs, no forced layer

[Showcase][bench] at 3840×2160, tiled, `CAP=1000`, 960 intervals per tab.
The 16×8 moving marker forces changed output without a BEAM edit loop.
Every tab exceeded 240 FPS on average and at p95. Six of 10,560 intervals
exceeded 4.167 ms, all on Layout. This is headless delivery, not physical
presentation. Video Interop shows startup placeholders, not live decoding.

| Tab                 |     FPS | p50 ms | p95 ms |
| ------------------- | ------: | -----: | -----: |
| Layout              | 363.045 |  2.739 |  3.061 |
| Text                | 478.768 |  2.039 |  2.327 |
| Assets              | 360.964 |  2.737 |  3.006 |
| Borders             | 381.408 |  2.587 |  2.854 |
| Nearby              | 384.918 |  2.578 |  2.854 |
| Scroll              | 512.890 |  1.926 |  2.127 |
| Keys                | 426.775 |  2.327 |  2.578 |
| Interaction         | 361.805 |  2.732 |  2.992 |
| Pointer coordinates | 476.234 |  2.074 |  2.403 |
| Animation           | 499.718 |  1.997 |  2.062 |
| Video Interop       | 475.138 |  2.079 |  2.322 |

[plan]: ../../prime-modifiers.md
[csv]: prime-modifiers.csv
[bench]: ../../../bench/README.md
[forced]: forced-layer.md
