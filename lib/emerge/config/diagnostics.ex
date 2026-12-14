defmodule Emerge.Config.Diagnostics do
  @moduledoc """
  Optional renderer measurements and logging. Set this record as
  `Emerge.Config.diagnostics`. It does not create an on-screen overlay.

  ```elixir
  %Emerge.Config{
    diagnostics: %Emerge.Config.Diagnostics{logs: [:stats]}
  }
  ```

  ## Fields

  - `stats` — `false` by default. With `true`, collect counters/timings for
    `EmergeSkia.stats/2` without printing periodic summaries.
  - `logs` — opt-in log categories; defaults to `[]`. See the categories below.
    `:stats` enables both collection and printed summaries, even if `stats` is false.
  - `force_gpu_finish` — `false` by default. A DRM OpenGL diagnostic that adds
    blocking GPU waits around presentation. It can severely slow rendering and
    distort measurements; leave it off for normal use.

  All fields require a new viewport to change.

  ## Read measurements or print them

  To read measurements yourself, use `stats: true` and leave `:stats` out of `logs`:

  ```elixir
  %Emerge.Config{
    diagnostics: %Emerge.Config.Diagnostics{stats: true}
  }
  ```

  After starting the viewport:

  ```elixir
  renderer = Emerge.renderer(viewport)
  {:ok, snapshot} = EmergeSkia.stats(renderer, :peek)
  ```

  `:peek` reads without resetting; `:take` reads and resets the measurement window;
  `:reset` discards it. Available counters depend on the backend. Collection cannot
  be enabled later through the stats API.

  For printed summaries, use `logs: [:stats]`; setting `stats: true` as well is
  unnecessary. Summaries are logged at info level about every five seconds.
  Native summaries reset the same window read by the stats API, so choose one
  approach when you need predictable measurement intervals.

  On retained Wayland and binary headless outputs the `renderer_stats` message
  includes idle windows (no redraw). It reports the selected API, frame count,
  cadence when known, and wall-clock times with average, minimum, maximum and
  sample count. An idle stage says `no samples`; a stage the backend cannot
  measure says `unavailable`. Timings can overlap: for example, `render flush`
  includes the GPU flush and submit calls. Don't add them to get a frame time.
  `layout` times the retained update including paint preparation;
  `refresh` times output collection. Edit timings cover accepted publications;
  submit-to-handoff begins at native acceptance, not at the start of a BEAM render.
  Wayland frame-callback timings require a matched handoff; neither callbacks
  nor time in the graphics API measure physical scanout or device execution.

  `snapshot.gpu.render_elapsed` measures the draw on the device timeline for
  supported OpenGL and Vulkan contexts on Wayland and DRM, and for headless
  binary and PRIME output. OpenGL times the surface flush and resolve. Vulkan
  timestamps bracket the flush and submission on the drawing queue. Both
  intervals can include stalls and gaps between commands. They do not measure
  shader busy time, video decode, compositor time or end-to-end latency.
  Queries add overhead and can affect scheduling. Raster output and target
  reuse don't produce GPU samples. A draw can be measured even if its frame
  never reaches the display.

  Check `snapshot.gpu.available`, `render_elapsed.count` and `pending_samples`.
  Query results arrive asynchronously, even when drawing stops. A full query
  pool skips measurement, not drawing. Disjoint (invalidated clock), failed,
  skipped and stale results have separate counters. `:take` can return a
  draining error; retry to collect that window. `:peek` already reads the new
  window. `:reset` discards both. See `EmergeSkia.stats/2`.

  The report also includes sealed scene sizes, target reuse, video counters and
  renderer-local raster and SVG accounting. Slow draw or present operations (at least
  4 ms) can emit an info-level `renderer_slow_frame` message, at most once per
  stage per second when stats logging is enabled.

  macOS supports printed summaries but not `EmergeSkia.stats/2`. Its summaries are
  cumulative; `stats: true` alone has no effect there.

  ## Log categories

  - `:input` — input-device and input-processing traces. It does not subscribe
    your viewport to input callbacks.
  - `:render` — tree processing, drawing and presentation traces; potentially verbose.
  - `:close` — window-close handling traces.
  - `:stats` — periodic performance summaries, also enabling collection.
  - `:animation` — Wayland animation/pacing traces.

  Categories are independent, not verbosity levels. Only `:stats` enables collection.
  The macOS host currently ignores `:input`, `:render` and `:animation`.
  `logs: []` disables extra traces, not ordinary warnings or errors.

  Viewports forward logs to Elixir `Logger`. With standalone `EmergeSkia.start/1`,
  the starting process receives `{:emerge_skia_log, level, source, message}`;
  use `EmergeSkia.set_log_target/2` to choose another recipient. Some low-level
  traces go directly to stderr and do not obey Logger filtering or redirection.

  ## Forced GPU waits

  `force_gpu_finish` affects DRM OpenGL and raster GPU-upload presentation only.
  It has no effect on CPU raster, Wayland or macOS; DRM Vulkan rejects it.
  It does not enable measurements/logs and is not a production synchronization fix.
  """
  defstruct stats: false,
            logs: [],
            force_gpu_finish: false

  @typedoc "Opt-in trace categories; `:stats` also enables collection, unlike the other categories."
  @type log_category :: :input | :render | :close | :stats | :animation
  @type t :: %__MODULE__{stats: boolean(), logs: [log_category()], force_gpu_finish: boolean()}
  @typedoc "Typed keyword shorthand accepted in this record's parent field."
  @type options :: [
          {:stats, boolean()}
          | {:logs, [log_category()]}
          | {:force_gpu_finish, boolean()}
        ]
  @typedoc "Canonical form after nested keyword records have been expanded."
  @type normalized_t :: t()

  @doc false
  def __schema__,
    do: [
      stats: :boolean,
      logs: {:set, {:enum, [:input, :render, :close, :stats, :animation]}},
      force_gpu_finish: :boolean
    ]
end
