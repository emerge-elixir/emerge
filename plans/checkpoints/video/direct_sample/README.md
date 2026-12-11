# Can Vulkan sample the decoder's actual allocation?

Isolated render-node experiment, **not the retained renderer**. On a machine with Vulkan and VA-API development headers, FFmpeg development libraries, `glslc`, and a Vulkan-capable VA-API render node, run from this directory:

```sh
out=$(mktemp -d)
glslc -mfmt=c sample.comp -o "$out/sample.inc"
cc -O2 -Wall -Wextra -Werror -I"$out" probe.c -o "$out/probe" \
  $(pkg-config --cflags --libs vulkan libva-drm libavcodec libavformat libavutil) -lm
for clip in /path/to/emerge_demo/priv/video/big_buck_bunny_bird.h26{4,5}; do
  "$out/probe" "$clip" /dev/dri/renderD128 || break
done
```

The fixture takes frame 36 of the bundled elementary stream. It keeps the producer alive, synchronizes the VA surface, exports PRIME_2, matches the Vulkan device by render-node identity, and binds the actual FD to a **sampled-only** two-plane VkImage with the producer's explicit modifier, offsets and pitches. An immutable Vulkan sampler performs limited-range BT.709 conversion with horizontal cosited and vertical midpoint chroma reconstruction. One texture operation writes each output pixel; there is no intermediate source image, CPU mapping/conversion of the input, or RGB upload to generate that output.

Only **after** the GPU finishes and returns external ownership does the test download an independent reference and read shader output. Compare the interior, excluding the boundary where chroma reconstruction could sample coded padding. Reject a blank or effectively neutral fixture. These are encoded BT.709 RGB values; conversion into a UI target color space, filtered crop edges, Skia integration, real producer acquire fences, multi-frame lifetime, and pacing are separate tests. The probe's blocking waits are not a playback synchronization design.
