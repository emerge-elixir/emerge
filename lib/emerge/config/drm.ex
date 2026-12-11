defmodule Emerge.Config.DRM do
  @moduledoc """
  A display connected directly to Linux DRM/KMS, without a window manager.
  Set this record as `Emerge.Config.output`.

  ```elixir
  %Emerge.Config{
    output: %Emerge.Config.DRM{card: "/dev/dri/card0", connector: "DSI-1"},
    renderer: %Emerge.Config.Renderer{api: :opengl}
  }
  ```

  The retained presenter supports CPU raster, raster with OpenGL upload, OpenGL
  and Vulkan. It uses a software cursor. Display power, managed backlights,
  touch wake and custom cursor artwork are not implemented on this presenter.
  With hotplug polling enabled, unplugging a monitor suspends presentation and
  input, not the renderer or the application. The lease stays on the same
  connector. When it advertises the original mode again, the renderer presents
  the latest accepted tree, even if it did not change. There is no frame to
  capture while suspended. Losing the card or lease itself, or failing to
  safely detach scanout, can still end the session.

  ## Fields

  - `card` — absolute path to the display's KMS device; defaults to
    `"/dev/dri/card0"`. A stable `/dev/dri/by-path/...-card` path is also accepted.
  - `connector` — connector name, such as `"DSI-1"` or `"DP-1"`. The default `nil`
    selects an available output automatically.
  - `mode` — an advertised mode ID or a mode map returned by
    `EmergeSkia.drm_outputs/1`. Defaults to `nil` for automatic mode selection.
    An explicit mode also requires an explicit connector. Invalid selections
    return an error rather than silently choosing another display or mode.
  - `preferred_size` — optional `{width, height}` hint for automatic mode selection.
    Defaults to `nil`. The selected mode determines the actual display size.
  - `display` — must be `:on` for the retained presenter.
  - `wake_on_touch` — must be `nil`; a disconnected monitor does not take input.
  - `backlight` — leave the device at `:auto` with no brightness request.
  - `hotplug_interval_ms` — connector hotplug polling interval in milliseconds;
    defaults to `750`. Set it to `nil` to disable polling for built-in panels.

  Discover connector names and modes with `EmergeSkia.drm_outputs(drm_card: path)`.

  ## Startup and boot splash

  When starting with `display: :on`, Emerge leaves any image already on the
  display, such as a boot splash, visible while it prepares the first application
  frame. It also leaves the backlight unchanged until that frame is presented.
  No special configuration is needed.

  If the active output and display mode match the selected output and mode,
  Emerge replaces the image without requesting a modeset. A mode change may
  cause a brief blank when the first frame is presented. The result also depends
  on the display hardware and driver; a seamless transition cannot be guaranteed
  on every device.

  Input hit testing uses the last installed application frame. A successful stop
  detaches the application's scanout; it does not restore the inherited image.

  ## Renderer selection

  Set `renderer: [api: :raster]` for CPU rendering into a KMS dumb buffer.
  Add `raster_present: :gpu_upload` to upload CPU-rendered pixels through EGL.
  Set `api: :opengl` for GPU rendering through EGL/GBM, or `api: :vulkan`
  with `device: "/dev/dri/renderD128"` (use the actual node for your GPU).
  The Vulkan device selects the rendering GPU; `card` still selects the display.
  Explicit API requests fail rather than silently switching renderers.

  Changing the card, connector, mode, size hint or hotplug polling interval
  requires a new viewport.
  """
  defstruct card: "/dev/dri/card0",
            connector: nil,
            mode: nil,
            preferred_size: nil,
            display: :on,
            wake_on_touch: nil,
            backlight: %Emerge.Config.Backlight{},
            hotplug_interval_ms: 750

  @typedoc "Desired display state, not application or system power state."
  @type display :: :on | :off
  @type wake_gesture :: :single_tap | :double_tap | :long_press
  @type t :: %__MODULE__{
          card: String.t(),
          connector: String.t() | nil,
          mode: String.t() | map() | nil,
          preferred_size: {pos_integer(), pos_integer()} | nil,
          display: display(),
          wake_on_touch: wake_gesture() | nil,
          backlight: Emerge.Config.Backlight.t() | Emerge.Config.Backlight.options(),
          hotplug_interval_ms: pos_integer() | nil
        }
  @typedoc "Canonical form after nested keyword records have been expanded."
  @type normalized_t :: %__MODULE__{
          card: String.t(),
          connector: String.t() | nil,
          mode: String.t() | map() | nil,
          preferred_size: {pos_integer(), pos_integer()} | nil,
          display: display(),
          wake_on_touch: wake_gesture() | nil,
          backlight: Emerge.Config.Backlight.normalized_t(),
          hotplug_interval_ms: pos_integer() | nil
        }

  @doc false
  def __schema__,
    do: [
      card: :path,
      connector: {:optional, :non_empty_string},
      mode: :mode,
      preferred_size: {:optional, :size},
      display: {:enum, [:on, :off]},
      wake_on_touch: {:optional, {:enum, [:single_tap, :double_tap, :long_press]}},
      backlight: {:record, Emerge.Config.Backlight},
      hotplug_interval_ms: {:optional, :positive_integer}
    ]
end
