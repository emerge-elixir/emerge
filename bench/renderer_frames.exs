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
    warm = String.to_integer(System.get_env("WARM_PAIRS", "12"))
    true = pairs > 0 and warm >= 0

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

    if count = System.get_env("PANEL_BURSTS") do
      bursts(config, api, String.to_integer(count))
    else
      steady(config, api, pairs, warm)
    end
  end

  # New context for every episode. Keep mount, store, first use and both
  # invalidations distinct, including the lease-release intervals.
  defp bursts(config, api, count) when count > 0 do
    updates = Enum.map(~w(panel.emrg counter.patch counter.undo label.patch label.undo), &load/1)
    IO.puts("burst,step,receipt_ns,cycle_ns")

    for i <- 1..count do
      {:ok, renderer} = EmergeSkia.start(config)

      try do
        {:ok, %{rendering_api: %{selected: ^api}}} = EmergeSkia.renderer_info(renderer)
        {samples, _} = measure(renderer, updates)

        Enum.with_index(samples, fn {receipt, interval}, step ->
          IO.puts("#{i},#{step},#{receipt},#{interval}")
        end)
      after
        :ok = EmergeSkia.stop(renderer)
      end
    end
  end

  defp steady(config, api, pairs, warm) do
    IO.puts(
      "case,first_ms,second_ms,mean_ms,p50_ms,p95_ms,draw_avg_ms,gpu_avg_ms,gpu_samples,late,cycle_mean_ms,cycle_p50_ms,cycle_p95_ms,cycle_late"
    )

    for name <- @cases do
      full = load(if name == "rectangle", do: "solid.emrg", else: "panel.emrg")
      cycle = [load(name <> ".patch"), load(name <> ".undo")]
      {:ok, renderer} = EmergeSkia.start(config)

      try do
        {:ok, %{rendering_api: %{selected: ^api}}} = EmergeSkia.renderer_info(renderer)
        submit(renderer, full)
        {initial, _} = times(renderer, cycle, warm)
        {:ok, _} = EmergeSkia.stats(renderer, :reset)
        {samples, intervals} = times(renderer, cycle, pairs)
        {:ok, stats} = EmergeSkia.stats(renderer, :peek)
        [first, second | _] = if warm == 0, do: samples, else: initial
        gpu = stats.gpu.render_elapsed
        [mean, median, tail, late] = summary(samples)

        row = [
          name,
          first,
          second,
          mean,
          median,
          tail,
          stats.timings.render_draw.avg_ms,
          if(gpu.count > 0, do: gpu.avg_ms, else: "NA"),
          gpu.count,
          late | summary(intervals)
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
    patches = for _ <- 1..pairs//1, patch <- cycle, do: patch

    {samples, _} = measure(renderer, patches)
    Enum.unzip(Enum.map(samples, fn {t, interval} -> {t / 1.0e6, interval / 1.0e6} end))
  end

  defp measure(renderer, patches) do
    Enum.map_reduce(patches, System.monotonic_time(:nanosecond), fn patch, last ->
      start = System.monotonic_time(:nanosecond)
      receipt = submit(renderer, patch)
      released = System.monotonic_time(:nanosecond)
      {{receipt - start, released - last}, released}
    end)
  end

  defp summary(samples) do
    n = length(samples)
    sorted = Enum.sort(samples)

    [
      Enum.sum(samples) / n,
      Enum.at(sorted, div(n, 2) - 1),
      Enum.at(sorted, ceil(0.95 * n) - 1),
      Enum.count(samples, &(&1 > 1000 / 240))
    ]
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
