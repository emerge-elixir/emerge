# Headless grayscale output and picture-only dithering

**Status: implemented.** Reference: `main@1807828`, explicit headless binary raster output. `:gray8`, `:gray2` and `:bw1` are available on the retained renderer. See the [verification checkpoint](checkpoints/grayscale/README.md). The deciding example is a photo with a text overlay: the photo should gain tonal detail, but every pixel covered by the glyphs, including antialiased edges, should keep its ordinary nearest-quantized value. The hole in an “O” should still show the dithered photo.

Use the existing `%Emerge.Config.BinaryFrames{pixel_format: :gray2, dither: true}`. Like `main`, this is one output setting with automatic per-pixel selection, **not** per-element flags, separate image quantizers or a new text option. Default off. No wire, layout, DMA-BUF, PRIME, window, DRM, detached export or headless GPU changes. Grayscale video **input** already exists and is not the output implementation.

## Reference contract

Check `native/emerge_skia/src/` on `main`: `backend/headless/mod.rs` (`received_scene`, raster format selection, `convert_frame`, `luma8`, publication and `send_binary_frame`), `backend/headless/output.rs`, `renderer.rs` (`render_grayscale_dither_policy` and primitive recoloring) and `render_color.rs` (`is_translucent`, `policy`). Use `git show main:<path>` where retained modules have replaced those entry points.

| Delivered format | Source and conversion | Installed screenshot source |
| --- | --- | --- |
| `:gray8` | Ordinary transparent premultiplied RGBA raster. Emit `(77*r + 150*g + 29*b) >> 8` on those bytes, no unpremultiply, no white matte. Stride `w`. | Original RGBA, **not** the grayscale transport bytes. |
| `:gray2` | Draw directly to opaque Skia Gray8 cleared white. Quantize to levels 0…3 (black…white), stride `ceil(w/4)`. | Unquantized Gray8 raster, expanded to opaque equal-channel RGB(A) on demand. |
| `:bw1` | Same white Gray8 raster. Quantize to 0/1, apply `:one_is_black` (default) or `:one_is_white` **after** quantization. Stride `ceil(w/8)`. | Same as Gray2, independent of polarity and dithering. |

Do not derive packed output from the `:gray8` transport formula. Match `main`'s Gray8 surface properties, not the RGBA target’s RGB stripe setting. Pack most-significant pixel first, begin every row at a byte boundary and zero unused low bits even for inverted polarity. Emit a valid opaque `VideoInterop.Frame` with the existing colorimetry, full visible rect, one plane, offset zero, actual stride and polarity only for BW1. Preserve tags and delivery semantics. `dither: true` requires explicit `:raster`, `:headless`, `:binary` and `:bw1` or `:gray2`; preserve Elixir validation in `lib/emerge_skia/options.ex` and enforce it natively. Never silently disable a requested option.

## Implementation notes

The shared [grayscale codec](../native/emerge_skia/src/gray.rs) owns layout, polarity, level scaling and quantization for binary frames. The retained writer, video input and the original strided-source packing fixtures all use it. The two raster sources above remain distinct because they also define screenshot behavior. No old renderer is linked. The [paint pass](../native/emerge_skia/src/tree/paint/grayscale.rs) owns coverage, not packing. Empty coverage skips both the protection pass and diffusion. The codec gathers incoming Atkinson shares once per eligible destination; it stores only the two preceding rows of shares and two horizontal values.

## Original implementation sequence

### 1. Restore Gray8 delivery and define the output descriptor

- Decode the already normalized `bw1_polarity` in `session/mod.rs::Output`. Replace `Channels::bpp()` as the sole sizing/alpha authority in `session/frame.rs` with a typed output description: source surface, checked row stride/length, format, polarity, and conversion. Keep RGB(A)/BGRA behavior byte-identical. Add Gray8 conversion directly into the outgoing `OwnedBinary` and metadata tests. Keep unsupported combinations rejected until implemented.
- Pin comparisons against `main` using small deterministic colored, transparent and partially transparent fixtures. Compare message bytes and capture **separately**. Test invalid format, polarity and dithering requests, custom tags and round-trip frame validation.

### 2. Add packed raster targets, nearest packing and capture

- Share `tree/paint.rs::Scene::rasterize`'s retained replay and fonts with a white, opaque Gray8 target for packed raster only. No duplicate layout, second tree or legacy `SceneRenderer`. Reuse the checked packing code and unit vectors in `backend/headless/output.rs` via a small compiled output module, without enabling the legacy backend. Keep a single source of truth for packing; nearest level is `(luma * max_level + 127) / 255`.
- Carry an explicit source kind with the immutable installed pixels through `session/tree_actor.rs::Cpu::{Binary,finish}`, `run_cpu`, `Target::Binary`, `session/mod.rs::Pixels` and `session/capture.rs`. Keep Wayland shm and existing color consumers RGBA-only. For packed capture expand just the pinned requested region before the existing RGB/RGBA/PNG encoding. Never unpack the message or rerender the latest accepted tree for capture.
- Prepare bytes on the draw worker before handoff. Preserve successful send → install ordering, route changes with equal pixels, rejected/replaced candidates, prior pinned captures and stop. Reuse an installed raster only for the same source kind, size/generation and `Scene::same_drawing`. Do not cache packed bytes by luma alone: an image and a text overlay can have identical gray pixels but different policy.
- Verify exact rows at widths 1, 3, 4, 5, 7, 8, 9 and multiple rows; both polarities; Gray2 thresholds 42/43, 127/128, 212/213; capture of a colored or midtone scene where display levels differ from source. Check transparent clear and SVG gradient alpha. Leave `dither: true` disabled pending steps 3–4.

### 3. Derive a coverage mask from the sealed drawing

Only packed output with dithering enabled needs policy replay. Use the same `replay_inner` and `tree/paint/recording/replay.rs::Replay` with a paint-purpose parameter, not a second traversal of declarations or a list of element bounds. Preserve command order, local calls, scroll/transform matrices, ordinary and relaxed clips, shadow escape, group save/restore and effective opacity across nested recordings. Use the exact sealed glyph runs, positions, strikes, sampled materials, image bindings and departure poses. No asset lookups against a newer generation, layout work, video subscription changes or extra video samples.

Match `main`'s two black-cleared Gray8 passes. In each pass draw **all** primitives, white for that class and black otherwise, retaining source alpha, blend order, gradients, blur, clipping and antialiasing. A later opaque draw can therefore erase earlier coverage. The final eligibility bit is `dither_pass != 0 && hard_protect_pass == 0`. Never simply OR rectangles or skip nonmembers.

| Class | Reference treatment |
| --- | --- |
| Dither | Raster image pixels (including backgrounds and repeated tiles), shadows and inset shadows, linear background gradients even with opaque stops, translucent solid fills and otherwise opaque fills inside a translucent group. Video uses the clipped destination rectangle as on `main`, without reading its feed again. |
| Hard protect | Actual text ink, including gradient text, all border ink, visible SVG coverage including tint alpha, and loading/failed image indicator rectangles. Protect any surviving nonzero coverage, not the glyph box or entire SVG viewport. |
| Neither | Fully opaque solid fills at full inherited opacity and untouched background. They quantize normally; an opaque fill occludes earlier content in both passes. |

- In `tree/paint/decoration.rs`, classify background, border and shadow phases independently. Recolor RGB only, preserving every stop’s alpha. In `tree/paint/image.rs`, use the bound raster/vector kind, fitted source, crop, repeat, tint and alpha. Keep transparent pixels transparent; a black photo pixel is not a hole. Follow `main`'s rectangle/rounded-rectangle rule for primitive fills such as thumbs and editor bands; check text decorations, caret and selection against their emitted `main` primitives, not widget names.
- Reuse one policy surface sequentially: set then clear bits in one continuous MSB-first mask indexed by `y*w+x`, **not** the per-row packed output stride. Add native mask tests before enabling diffusion. Include a later opaque cover, translucent overlap, nested alpha, scrolled/clipped/rotated images, a frozen exit and replacing a raster with an SVG while an older scene stays pinned.

### 4. Enable masked Atkinson diffusion and qualify the result

- Use `main`'s integer Atkinson routine, left-to-right each row. Clamp adjusted luma to 0…255, nearest-quantize, divide residual by 8 truncating toward zero, and send that share only to eligible in-bounds destinations at `(1,0)`, `(2,0)`, `(-1,1)`, `(0,1)`, `(1,1)`, `(0,2)`. No redistribution for skipped destinations. Ineligible pixels neither receive nor send error and use their original nearest level. Do not invent connected-component barriers or reset at image boundaries; `main` tests each destination, including two-pixel hops.
- Derive the mask from the same sealed scene as its source raster on the draw worker. Initially recompute it on each dithered conversion, including same-drawing reuse; skip all policy work otherwise. No global mutable scratch. Check sizes and fund the live overlap: source, outgoing binary, pinned previous frame, one reusable `w*h` policy plane, `ceil(w*h/8)` mask and two `i8` share rows of `w+2` (no rows for height one), plus actual layer/surface overhead. Use checked allocation and existing session failure/credit paths, not larger limits, partial publication or fallback to nearest on error. Test very wide short outputs as well as large areas.
- Add a mixed-content public fixture for **both** packed formats: midtone photo/gradient beside and under antialiased text, a hollow “O”, thin borders and a partly transparent SVG. Compare unpacked delivered levels with dithering on/off using an independent ink mask. Require changed eligible pixels, identical protected levels, eligible counters/holes and unaffected plain text. Test a flat opaque mid-gray versus an equal-luma photo, moving text, image replacement, media-only redraw, deterministic repeated frames and identical pre-quantization captures. Do not use screenshot equality as proof that dithering works.

## Release gates

1. Run the same fixtures against `main@1807828` and retained in separate processes with matched NIFs, explicit raster, same fonts/assets, scale, size and fixed poses. Wait for actual asset-ready messages. Save exact frame bytes, metadata, capture and mask checks under `plans/checkpoints/` when implemented. Use these comparisons to diagnose changes, not to require identical pixels across renderers. Favor the shared implementation and check the visible behavior directly. Reproduce the `main` policy tests in `renderer.rs`, `renderer_gradient_tests.rs` and `renderer/scene_images/tests.rs`.
2. Restore the five seed-17 failures without weakening expectations: `test/emerge_skia_test.exs` (BW1, Gray2, dithering), `test/emerge_skia/gradient_test.exs` (SVG gradient alpha), `test/raster_artifact_smoke_test.exs` including `scripts/raster-artifact-probe.exs` (packed output, registered text and corruption). Verify a freshly built CPU-only archive, not a cached desktop NIF. The three unrelated stats, asset-root and Vulkan-message failures are separate.
3. Run `cargo test --offline` and `cargo test --offline --no-default-features` in `native/emerge_skia`, focused ExUnit, isolation/stage probes and full `mix test --seed 17` with matched builds. Check the existing 20k default-limit and fitting allocation gates. Report raster, policy, pack and delivery times plus peak scratch separately for color, nearest and dithered outputs. No extra mask or surface on normal color paths.
4. Document automatic picture/text separation and capture semantics in `lib/emerge/config/binary_frames.ex`. Update `plans/api-parity.md` and `plans/README.md` only after the gates pass. Record any intentional divergence from `main` in the retained decisions.
