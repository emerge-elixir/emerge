# Native tiled Vulkan PRIME delivery

Implemented in `20667238`. Vulkan draws directly into a fresh tiled DMA-BUF
when the consumer offers a compatible layout. This removes one full-frame
copy and the private composition surface. It does **not** make every scene
faster. See [measurements][results]. Subtree caching stays experimental.

## Contract

Set `Emerge.Config.PrimeFrames.modifiers` to the explicit, single-plane
ABGR8888 modifiers supported by the receiving device. For another Emerge
renderer on the same GPU, inspect the **receiver**, not the producer:

```elixir
{:ok, %{capabilities: caps}} = EmergeSkia.renderer_info(receiver)
[_ | _] = accepted = caps.prime_abgr8888_modifiers
frames = %Emerge.Config.PrimeFrames{device: node, modifiers: accepted}
```

- An empty capability means no qualified ABGR8888 input. Do not turn it
  into `[0]`. A PID, FourCC or API name does not imply modifier support.
- An unspecified offer defaults to `[0]`, the existing linear contract.
  Include `0` only when linear is acceptable. `:implicit` is not `0`.
- The [producer][producer] prefers a shared nonzero modifier in driver
  order. It checks memory-plane count, blending, sampling, transfers,
  extent and external memory export. Skip layouts with auxiliary planes.
  OpenGL output needs `0`. No shared layout means startup failure.
- Select once, check each image, publish the actual modifier on both
  descriptor and format. Keep the driver's pitch, offset and allocation
  size. Never map a tiled image as CPU rows. No silent midstream changes.
- Direct Vulkan readers qualify the native candidate and linear separately
  by sampling an asymmetric crop on the selected GPU. Dual-API EGL readers
  can qualify the native Vulkan export too. Keep exact recipe and per-frame
  import checks. Staged CPU import remains linear-only. Do not assume that
  two devices can share an allocation because they share a modifier ID.
- Keep per-credit leases, queue release to EXTERNAL, sync-file export and
  the existing completion wait. Only linear Vulkan producers compose on a
  private surface and overwrite the fresh export with `Src`.

## Why keep the linear workaround?

After [the original failure][linear], a temporary probe bypassed the copy
on the RX 7900 XTX. It drew a snapshot of 24 antialiased rounded rows on a
cleared linear target. No text, counter or invalidation was needed. Widths
were 1200, 1216, 1280, 1201, 1190, 1152, 1024 and 1920 at height 960.

| Source           | SrcOver | With prefix | Over black | Src |
| ---------------- | ------: | ----------: | ---------: | --: |
| Panel snapshot   |      17 |          15 |         24 |   0 |
| Rounded rows     |      26 |          16 |         21 |   0 |

Counts are failed in-producer comparisons per 1,536 draws per cell. A
simpler rectangle case had zero failures in 1,024 draws per mode. Failing
pairs could retain the clear color. Aligned width did not cure it. Neither
`nobinning`, `nofastclears`, `syncshaders` nor disabling DCC eliminated the
problem. This narrows the failing operation, not the underlying driver or
Skia defect. The unsafe bypass is not part of the implementation.

## Qualification

[The tiled test][test] acquires the sync file and imports each DMA-BUF on a
separate Vulkan device on the same physical GPU. Compare every pixel with
independent direct renders through the verified linear path. No producer
readback. Both nodes passed 512 alternating frames including 510 cache hits,
zero composition credits and two pinned frames rechecked after teardown.
Both also passed the existing linear handoff regression and the EGL import
probe. The [two-credit check][credits] passed 63×31 auto, Vulkan and OpenGL,
including unsupported-only, linear fallback and native-only offers.

With dual-API Skia and matching Elixir modules, run from the project root:

```sh
export EMERGE_DRM_TEST_RENDER_NODE=/dev/dri/renderD128
scripts/performance-lock.sh exclusive cargo test --release --locked \
  --manifest-path native/emerge_skia/Cargo.toml \
  --features wayland-all,presentation-probes,bench-diagnostics \
  -- --ignored --nocapture --test-threads=1 tiled_prime_ \
  vulkan_prime_counter_matches_direct_after_export

# Use the qualified hex digits printed for this node, without 0x.
export PRIME_MODIFIER=0200000028a01f04 EMERGE_PRIME_GPU=vulkan,opengl
scripts/performance-lock.sh exclusive elixir -pa "$EBIN" \
  plans/checkpoints/headless-prime.exs
```

Leave `EMERGE_BENCH_VERIFY` unset for handoff and timing. Separate live
in-producer checks matched all 280 counter, 280 rectangle and 304 marker
substitutions. Those checks include readbacks and are not timing samples.

[producer]: ../native/emerge_skia/src/backend/vulkan/external_image.rs
[test]: ../native/emerge_skia/src/session/video/prime/direct/vk.rs
[linear]: checkpoints/performance/vulkan-prime-composition.md
[credits]: checkpoints/headless-prime.exs
[results]: checkpoints/performance/prime-modifiers.md
