# The same EMRG pairs as Criterion, one live patch per delivered PRIME frame.
defmodule RendererFrames do
  alias Emerge.Config
  alias EmergeSkia.Native

  @cases ~w(counter label fade translate changing rectangle)
  @size {1200, 960}

  def run do
    {:ok, _} = Application.ensure_all_started(:emerge)

    api =
      case System.fetch_env!("API") do
        "opengl" -> :opengl
        "vulkan" -> :vulkan
      end

    device = System.fetch_env!("EMERGE_DRM_TEST_RENDER_NODE")
    pairs = String.to_integer(System.get_env("PAIRS", "64"))
    true = pairs > 0

    modifier = String.to_integer(System.get_env("PRIME_MODIFIER", "0"), 16)

    config = %Config{
      output: %Config.Headless{
        target: self(),
        size: @size,
        frames: %Config.PrimeFrames{device: device, modifiers: [modifier], max_in_flight: 1}
      },
      renderer: %Config.Renderer{api: api, target_fps: 100_000},
      diagnostics: %Config.Diagnostics{stats: true},
      assets: [otp_app: :emerge]
    }

    IO.puts("case,first_ms,second_ms,mean_ms,p50_ms,p95_ms,draw_avg_ms,gpu_avg_ms,gpu_samples")

    for name <- @cases do
      full = load(if name == "rectangle", do: "solid.emrg", else: "panel.emrg")
      cycle = [load(name <> ".patch"), load(name <> ".undo")]
      {:ok, renderer} = EmergeSkia.start(config)

      try do
        {:ok, %{rendering_api: %{selected: ^api}}} = EmergeSkia.renderer_info(renderer)
        submit(renderer, full)
        [first, second | _] = times(renderer, cycle, 12)
        {:ok, _} = EmergeSkia.stats(renderer, :reset)
        samples = times(renderer, cycle, pairs)
        {:ok, stats} = EmergeSkia.stats(renderer, :peek)
        sorted = Enum.sort(samples)
        n = length(samples)
        gpu = stats.gpu.render_elapsed

        row = [
          name,
          first,
          second,
          Enum.sum(samples) / n,
          Enum.at(sorted, pairs - 1),
          Enum.at(sorted, ceil(0.95 * n) - 1),
          stats.timings.render_draw.avg_ms,
          if(gpu.count > 0, do: gpu.avg_ms, else: "NA"),
          gpu.count
        ]

        IO.puts(
          Enum.map_join(row, ",", fn
            x when is_float(x) -> Float.to_string(Float.round(x, 4))
            x -> to_string(x)
          end)
        )
      after
        :ok = EmergeSkia.stop(renderer)
      end
    end
  end

  defp load(name), do: File.read!(Path.join([__DIR__, "renderer", name]))

  defp times(renderer, cycle, pairs) do
    for _ <- 1..pairs, patch <- cycle do
      start = System.monotonic_time(:nanosecond)
      (submit(renderer, patch) - start) / 1.0e6
    end
  end

  defp submit(renderer, wire) do
    :ok = Native.renderer_patch(renderer.renderer, wire)

    receive do
      {:emerge_skia_frame, %VideoInterop.Frame{coded_width: 1200, coded_height: 960} = frame} ->
        t = System.monotonic_time(:nanosecond)
        :ok = VideoInterop.release(frame)
        t

      {:emerge_skia_log, :error, source, message} ->
        raise "#{source}: #{message}"
    after
      5000 -> raise "no frame for changed patch: #{inspect(EmergeSkia.renderer_status(renderer))}"
    end
  end
end

RendererFrames.run()
