# Run with a private GPU Wayland display, a Wayland OpenGL + Vulkan build and
# EMERGE_DRM_TEST_RENDER_NODE pointing at the same GPU. No physical display.
defmodule DeviceIntervals do
  use Emerge.UI
  alias Emerge.Config

  def run do
    for api <- [:opengl, :vulkan] do
      output = %Config.Window{backend: :wayland, size: {960, 640}}
      measure(output, api)
      check_reports(output, api)
    end

    node = System.fetch_env!("EMERGE_DRM_TEST_RENDER_NODE")

    measure(
      %Config.Headless{
        target: self(),
        size: {960, 640},
        frames: %Config.PrimeFrames{device: node, max_in_flight: 1}
      },
      :vulkan
    )
  end

  defp measure(output, api) do
    {:ok, r} =
      EmergeSkia.start(%Config{
        output: output,
        assets: [otp_app: :emerge],
        renderer: [api: api],
        diagnostics: [stats: true]
      })

    try do
      {:ok, %{rendering_api: %{selected: ^api}}} = EmergeSkia.renderer_info(r)
      {state, _} = EmergeSkia.upload_tree(r, scene(0, 0))
      await(r, output, 1)
      {:ok, _} = EmergeSkia.stats(r, :reset)

      {[before_ms, heavy_ms, after_ms], _} =
        Enum.map_reduce([0, 48, 0], state, fn layers, state ->
          # Warm the drawing path before counting these 24 distinct installations.
          {state, _} = EmergeSkia.patch_tree(r, state, scene(layers, 77))
          await(r, output, 1)
          {:ok, _} = EmergeSkia.stats(r, :reset)

          state =
            Enum.reduce(1..24, state, fn n, state ->
              {next, _} = EmergeSkia.patch_tree(r, state, scene(layers, n))
              await(r, output, n)
              next
            end)

          {:ok, s} = EmergeSkia.stats(r, :take)

          %{
            available: true,
            render_elapsed: %{count: 24, avg_ms: ms},
            pending_samples: 0,
            failed_samples: 0,
            pool_saturated_sample_skips: 0,
            disjoint_discarded_samples: 0
          } = s.gpu

          true = ms > 0

          IO.inspect(
            {output.__struct__, api, layers, s.gpu.render_elapsed, s.timings.render_submit},
            label: "output, API, layers, GPU ms, host submit ms"
          )

          {:ok, %{gpu: %{render_elapsed: %{count: 0}}}} = EmergeSkia.stats(r, :peek)
          {ms, state}
        end)

      # An end-only Vulkan measurement misses Ganesh's implicit MSAA submission.
      # Check direction on this probe, not any absolute performance threshold.
      unless heavy_ms > before_ms and heavy_ms > after_ms,
        do: raise("GPU timer missed layered work")
    after
      :ok = EmergeSkia.stop(r)
    end
  end

  defp check_reports(output, api) do
    {:ok, r} =
      EmergeSkia.start(%Config{
        output: output,
        assets: [otp_app: :emerge],
        renderer: [api: api],
        diagnostics: [logs: [:stats]]
      })

    try do
      :ok = EmergeSkia.set_log_target(r, self())
      attrs = [width(fill()), height(fill()), Background.color(:red)]
      # A startup configure can discard an already drawn target. Those GPU samples
      # are real, but belong to warmup, not to the following reuse control.
      {warm, _} = EmergeSkia.upload_tree(r, scene(0, 0))

      true =
        Enum.any?(1..150, fn _ ->
          Process.sleep(10)
          EmergeSkia.render_to_pixels(r, region: {2, 2, 1, 1}) == {:ok, <<30, 0, 80, 255>>}
        end)

      await(r, output, 1)
      {:ok, _} = EmergeSkia.stats(r, :reset)
      {state, _} = EmergeSkia.patch_tree(r, warm, el(attrs, none()))
      await(r, output, 1)
      EmergeSkia.patch_tree(r, state, el([Event.on_click({self(), :hit}) | attrs], none()))
      active = report()

      unless active =~ "frames: 1\n" and active =~ ~r/    render: avg=.* count=2\n/ and
               active =~ "reused installed drawing targets=1" and
               active =~ ~r/GPU render elapsed: avg=.* count=1\n/ do
        raise "unexpected GPU reuse report:\n#{active}"
      end

      idle = report()
      true = idle =~ "frames: 0\n"
      true = idle =~ "GPU render elapsed: no samples (count=0)"
      IO.puts("#{api}: two turns, one GPU draw, one handoff, then idle")
    after
      :ok = EmergeSkia.stop(r)
    end
  end

  defp report do
    receive do
      {:emerge_skia_log, :info, "renderer_stats", report} -> report
    after
      7000 -> raise "no GPU stats report"
    end
  end

  defp await(r, output, n) do
    if is_struct(output, Config.Headless) do
      receive do
        {:emerge_skia_frame, frame} -> :ok = VideoInterop.release(frame)
      after
        3000 -> raise "no PRIME frame"
      end
    end

    # No screenshot, extra draw, or forced device completion to get the last result.
    true =
      Enum.any?(1..600, fn _ ->
        Process.sleep(5)
        {:ok, s} = EmergeSkia.stats(r, :peek)

        s.frames.frame_count >= n and s.gpu.pending_samples == 0 and
          s.gpu.render_elapsed.count >= n
      end)
  end

  defp scene(layers, n) do
    Enum.reduce(1..layers//1, none(), fn i, child ->
      ink = gradient([color_rgba(80 + n, i, 0, 0.3), color_rgba(i, 50, 180, 0.5)], i * 7)
      el([width(fill()), height(fill()), Background.color(ink)], child)
    end)
    |> then(&el([width(fill()), height(fill()), Background.color(color_rgb(30, n, 80))], &1))
  end
end

DeviceIntervals.run()
