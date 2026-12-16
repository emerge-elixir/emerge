# Video interoperability architecture

Emerge renders video elements from viewport-local atom targets. Applications
submit storage-neutral `%VideoInterop.Frame{}` values directly to a running
viewport:

```elixir
video([width(fill()), height(fill()), image_fit(:contain)], :camera)

:ok = Emerge.submit_video_frame(viewport, :camera, frame)
```

Targets are names, not renderer handles. They carry no dimensions, mode, native
resource, or lifecycle. Layout determines the video element's bounds. The
submitted frame supplies only the source aspect ratio used by `image_fit`.

## Retained renderer status

`renderer_info/1` reports `binary_video` separately from `prime_video`. The retained NIF accepts progressive square-pixel binary RGB(A), BGRA, Gray8, Gray2 and BW1; color profiles requiring conversion are rejected. Only the visible region is converted to owned premultiplied RGBA. No renderer thread holds the submitting BEAM term. Valid hidden binary frames are not converted.

An emitted *live draw in the installed scene* opens a target, not a declaration, a ready buffer or a count of unobscured pixels. Installing its last removal drops the current sample. A media redraw snapshots the installed drawing and current inputs without editing or remeasuring the tree. Capture uses the installed pixels; render-only departures do not subscribe.

Wayland Vulkan holds a qualified external VkImage and samples the visible crop in the ordinary UI draw. `direct_gpu_video_formats` lists only contracts that passed a pixel probe on the drawing device: explicit-modifier decoder NV12 (GPU chroma reconstruction and BT.709 transfer), and single-plane ABGR8888. Neither requires host-visible memory. Producer synchronization precedes use, and proven GPU completion precedes lease return. A last or departing sample that is still needed after the bounded hold detaches into a separately funded GPU texture to return the producer credit. This retention copy is counted, not labeled zero-copy. Startup qualification and explicitly requested captures read output pixels; ordinary video ingestion does not.

Wayland and DRM OpenGL bind EGLImage textures directly on the Ganesh draw context. Packed frames use one texture; NV12 uses R8 and GR88 views with a single shader for sampling, chroma reconstruction and transfer. DRM Vulkan keeps its separate staged path. See [OpenGL qualification](../../plans/direct-gl-video.md) and [retained video status](../../plans/video-element.md).

DMA-BUF admission is per installed target, not per draw occurrence. Before joining the device worker, a submitting dirty I/O scheduler validates the descriptor, reserves media credit and waits for acquisition. Ready targets take turns. Only the newest ready frame waits for each name; replacing a pending frame preserves the turn and releases the skipped holder without touching its pixels. Removing the last occurrence cancels its pending job. Already-started reads finish before release, and installation tickets keep late results out of a remount. No GPU context or thread is allocated per element. This bounds queue depth per feed, not end-to-end latency if aggregate import work exceeds device capacity.

## Dependency boundaries

| Project | Owns | Does not own |
|---|---|---|
| `video_interop` | Frame and format schemas, binary and DMA-BUF storage, validation, leases, native fd preparation and retirement | Rendering or transport frameworks |
| `membrane_video_interop` | Bounded Membrane source/sink transport and RawVideo conversion | Emerge behavior or native imports |
| Emerge | Atom targets, scene visibility, direct submission, CPU conversion, GPU import, composition, renderer shutdown | Generic Membrane elements |
| Application | Pipeline topology, target names, processing, supervision, diagnostics | Native ownership bookkeeping |

`video_interop` has no Membrane dependency. `membrane_video_interop` has no
Emerge dependency; its sink calls a configured MFA.

## Storage contract

### Owned binary frames

`%VideoInterop.Binary{}` contains an immutable BEAM binary and one plane with an
offset and row stride. Stable formats are RGBA8888, RGB888, Gray8, Gray2, and
BW1. Gray2 and BW1 rows are MSB-first and independently strided; BW1 declares
whether one means black or white.

Binary frames:

- use implicit synchronization;
- have `lease: nil`;
- remain alive through ordinary BEAM binary ownership;
- are converted to RGBA once when submitted to Emerge.

### Borrowed DMA-BUF frames

`%VideoInterop.DMABuf.Descriptor{}` contains process-local borrowed fd integers,
object allocation sizes, modifiers, layers, and plane layouts. Native consumers
validate and duplicate every retained fd with `FD_CLOEXEC` before the NIF call
returns.

DMA-BUF frames require a unique lease holder. Claiming native ownership moves
release responsibility into a lifecycle-owned dispatcher. The frame retires
only after the renderer and GPU no longer read the imported storage.

Acquire synchronization is either implicit or an owned duplicate of a sync-file
fence. Format and per-frame synchronization policies must agree.

## Submission and visibility

`Emerge.submit_video_frame/3` bypasses the viewport GenServer mailbox through a
private registry that maps the viewport PID directly to its EmergeSkia renderer
handle. Registration occurs once after renderer startup and is removed before
renderer shutdown. This keeps high-rate media traffic out of application event
handling without renderer-module dispatch.

Every normal return consumes the supplied frame:

- hidden target: release immediately;
- visible target: replace the previous pending frame;
- accepted binary frame: retain owned RGBA until replacement or hiding;
- accepted DMA-BUF frame: retain its exact lease until renderer/GPU retirement;
- caller-owned rejection: Emerge releases before returning;
- transferred rejection: native code remains responsible for release.

The installed scene is authoritative. Repeated live draws share the same
latest frame without creating new lease holders. Private departures retain
their installed picture without keeping the target active.

## Renderer flow

```text
Emerge.submit_video_frame(viewport, target, frame)
  -> lookup EmergeSkia renderer by viewport PID
  -> EmergeSkia.submit_video_frame(renderer, target, frame)
  -> binary_video_frame_submit or borrowed_video_frame_submit NIF
  -> renderer-local registry and installed-target ticket
       hidden: retire/drop
       active: prepare binary bitmap or enqueue latest ready DMA-BUF
  -> publish only if the target and ticket are still current
  -> ordinary scene draw or media-only redraw samples the picture
  -> replaced storage retires after safe completion
```

Binary submission validates the visible rectangle, stride, byte bounds, pixel
format, packed polarity, implicit synchronization, and lease-free ownership.
The NIF converts the visible rectangle to owned RGBA once. Renderer-local Skia
images are updated only when the registry generation changes.

For DMA-BUF input the submitting thread checks the descriptor against
`frame.format`, including the declared modifier and acquisition policy.
A supplied Linux sync-file must signal success before the job is queued.
The active reader validates the exact layout; format names alone do not
guarantee compatibility. OpenGL forwards the modifier on each EGL view
and requires `EGL_EXT_image_dma_buf_import_modifiers`. Wayland Vulkan
wraps the external image and uses a YCbCr sampler for NV12. Neither direct
path copies the planes before composition. DRM Vulkan instead stages a
qualified linear crop and returns the lease after the source read completes.

## Headless output

Headless binary and PRIME modes both send:

```elixir
{message_tag, %VideoInterop.Frame{}}
```

Configure `%Emerge.Config.Headless{target: sink, frames: ...}` as `config.output`.
`target` must be a live local PID. `%Emerge.Config.BinaryFrames{}` selects owned
binary output; `%Emerge.Config.PrimeFrames{}` selects leased DMA-BUF output.
The cap is `config.renderer.target_fps`, not a nested headless option.

Binary output is owned storage with no lease. A GPU presenter reads it back
from the retained drawing on its drawing context. PRIME exports a fresh
premultiplied ABGR8888 allocation with each credit, not a readback.

Pass the receiving renderer's nonempty `prime_abgr8888_modifiers` capability
as `PrimeFrames.modifiers` on the same GPU. Direct Vulkan and, in dual-API
builds, EGL readers qualify a native single-plane Vulkan allocation by
sampling an asymmetric crop on their own context. Linear qualification is
independent. Staged readers never advertise tiled input. External sinks must
supply their own accepted layouts for that device and extent. The default
`[0]` is explicit linear, not `:implicit` or permission to guess a layout.

Vulkan prefers a shared nonzero modifier in driver order. It checks topology,
usage, extent and DMA-BUF export support at startup. No intersection means
startup failure. Every allocation must match the selected modifier and size;
the descriptor carries its actual pitch, offset and modifier. The stream
format repeats that modifier. Interpret pitch and offset with the modifier,
not as a CPU mapping recipe.

Vulkan draws straight into tiled exports. Only linear Vulkan producers reserve
one private RGBA composition target and copy the full result with `Src`:
multiple draws directly into a linear image lost pixels on RADV. Both paths
release ownership to EXTERNAL and export a sync file. The media account funds
the actual DMA-BUF size for each credit and any private target separately.
OpenGL output requires `0` in the offer.
OpenGL exports a native fence or completes the draw before publishing `:implicit`.
Each credit owns its DMA-BUF and optional fence until the last holder retires.
An exhausted producer coalesces pending edits rather than overwriting leased ink.
The producer API does not select or qualify a receiving video reader.

The native release callback can return a credit before `LeaseOwner` has
removed the releasing lease from its capacity count. If the relay receives
an export in this interval and reservation returns `{:caller_owned,
:capacity}`, it keeps that single unissued export on its existing native
credit. Only a successful retirement notification from this owner wakes
issuance. New arrivals while waiting follow `:drop_new`; disconnect or
shutdown releases the unissued token. A transferred token is never retried
or released by the relay.

## Emerge-to-Emerge transport

Use Membrane rather than an application mailbox bridge:

```text
headless Emerge target PID
  -> Membrane.VideoInterop.Source
  -> optional processing
  -> Membrane.VideoInterop.Sink
  -> Emerge.submit_video_frame/3
```

A minimal sink callback is:

```elixir
def submit(frame, target, viewport) do
  Emerge.submit_video_frame(viewport, target, frame)
end
```

The source keeps at most one pending frame while demand is absent and releases a
replaced pending holder. The sink callback must consume the frame on every
normal return. Callback exceptions cause the sink to release the frame before
reporting the error.

Do not forward high-rate frames from an application's `handle_info/2`; doing so
mixes media flow with application events and makes backpressure unbounded.

## Shutdown

Ownership-safe shutdown follows this order:

1. stop new frame admission;
2. hide targets and retire pending/current frames;
3. stop the renderer and finish GPU work;
4. wait for every claimed lease to dispatch release;
5. close and join release dispatchers from dirty I/O or native lifecycle code;
6. stop the producer after its lease owner drains.

Release-dispatcher destructors never wait or detach worker threads. If shutdown
cannot prove all borrowed storage safe, `EmergeSkia.stop/1` returns an error and
the OS process must be cold-restarted before loading replacement native code.

## Diagnostics

`diagnostics: [stats: true]` enables structured `EmergeSkia.stats/2` counters for
video submission, replacement, inactive-drop, import, synchronization, release,
saturation, and Vulkan faults on native renderers. `diagnostics: [logs: [:stats]]`
enables collection and periodic summaries through the native log relay; its window
resets share the collector with the stats API. The macOS host supports summaries,
not that API. See `Emerge.Config.Diagnostics`. These diagnostics are optional and
do not change frame ownership.
