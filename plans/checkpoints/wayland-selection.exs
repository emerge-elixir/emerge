# With a private compositor: MIX_ENV=test mix run --no-compile plans/checkpoints/wayland-selection.exs
# Run separately in matching Wayland raster, OpenGL, Vulkan and dual-GPU-API builds.
defmodule WaylandSelection do
  use Emerge.UI
  alias Emerge.Config
  alias EmergeSkia.BuildConfig

  def run do
    BuildConfig.canonical_features(
      BuildConfig.compiled_backends(),
      BuildConfig.compiled_vulkan_backends(),
      BuildConfig.compiled_opengl_backends()
    )
    |> IO.inspect(label: "optional features")

    base = %Config{
      output: %Config.Window{backend: :wayland, title: "Renderer selection", size: {64, 64}},
      assets: [otp_app: :emerge]
    }

    for api <- [:default, :auto, :opengl, :vulkan, :raster] do
      config = if api == :default, do: base, else: %{base | renderer: [api: api]}
      IO.inspect(probe(config), label: to_string(api))
    end
  end

  defp probe(config) do
    case EmergeSkia.start(config) do
      {:error, reason} ->
        {:refused, reason}

      {:ok, renderer} ->
        try do
          {:ok, %{backend: :wayland, rendering_api: api, capabilities: caps}} =
            EmergeSkia.renderer_info(renderer)

          EmergeSkia.upload_tree(
            renderer,
            el([width(fill()), height(fill()), Background.color(:red)], none())
          )

          await_red(renderer, System.monotonic_time(:millisecond) + 5000)
          %{requested: api.requested, selected: api.selected, gpu: caps.gpu, capture: :red}
        after
          :ok = EmergeSkia.stop(renderer)
        end
    end
  end

  defp await_red(renderer, deadline) do
    remaining = deadline - System.monotonic_time(:millisecond)
    if remaining <= 0, do: raise("no installed red pixel")

    case EmergeSkia.render_to_pixels(renderer, region: {2, 2, 1, 1}, timeout: remaining) do
      {:ok, <<255, 0, 0, 255>>} ->
        :ok

      {:ok, _} ->
        Process.sleep(10)
        await_red(renderer, deadline)

      {:error, "no presented frame is available yet"} ->
        Process.sleep(10)
        await_red(renderer, deadline)

      other ->
        raise inspect(other)
    end
  end
end

WaylandSelection.run()
