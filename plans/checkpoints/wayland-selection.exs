# With a private compositor: MIX_ENV=test mix run --no-compile plans/checkpoints/wayland-selection.exs
# Run separately in matching Wayland raster, OpenGL, Vulkan and dual-GPU-API builds.
# Repeat with VK_DRIVER_FILES=/nonexistent and then also LIBGL_ALWAYS_SOFTWARE=1.
defmodule WaylandSelection do
  use Emerge.UI
  alias Emerge.Config
  alias EmergeSkia.BuildConfig

  def run do
    features =
      BuildConfig.canonical_features(
        BuildConfig.compiled_backends(),
        BuildConfig.compiled_vulkan_backends(),
        BuildConfig.compiled_opengl_backends()
      )

    IO.inspect(features, label: "optional features")

    base = %Config{
      output: %Config.Window{backend: :wayland, title: "Renderer selection", size: {64, 64}},
      assets: [otp_app: :emerge]
    }

    # Establish which hardware presenters actually work on this compositor.
    available =
      for api <- [:vulkan, :opengl, :raster] do
        result = probe(%{base | renderer: [api: api]}) |> IO.inspect(label: to_string(api))

        if api == :raster or to_string(api) in features do
          %{requested: ^api, selected: selected, gpu: gpu} = result
          true = selected in [api, :raster] and gpu == (selected != :raster)
          selected
        else
          {:refused, _} = result
          nil
        end
      end

    expected = Enum.find(available, :raster, &(&1 in [:vulkan, :opengl]))

    for {name, config} <- [default: base, auto: %{base | renderer: [api: :auto]}] do
      %{requested: :auto, selected: ^expected, gpu: gpu, capture: :red} =
        probe(config) |> IO.inspect(label: to_string(name))

      true = gpu == (expected != :raster)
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
