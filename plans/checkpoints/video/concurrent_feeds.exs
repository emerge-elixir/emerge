# From emerge_demo: MIX_ENV=test mix run --no-compile ../emerge/plans/checkpoints/video/concurrent_feeds.exs
# Requires the private GPU-backed Wayland compositor and render node used by decoded_wayland.exs.
defmodule ConcurrentGallery do
  use Emerge.UI

  @targets [
    :headless_prime_validation,
    :h265_dmabuf_playback,
    :h264_dmabuf_playback,
    :h264_file_playback,
    :headless_binary_validation
  ]
  def run do
    api = if System.get_env("EMERGE_TEST_GL") == "1", do: :opengl, else: :vulkan

    Application.put_env(:emerge_demo, EmergeDemo.Application,
      prime_source_rendering_api: :vulkan,
      prime_drm_node: System.fetch_env!("EMERGE_DRM_TEST_RENDER_NODE")
    )

    Logger.configure(level: :warning)
    parent = self()

    {:ok, r} =
      EmergeSkia.start(%Emerge.Config{
        output: %Emerge.Config.Window{backend: :wayland, size: {640, 420}},
        renderer: [api: api],
        diagnostics: [logs: [:stats]],
        assets: [otp_app: :emerge_demo]
      })

    {:ok, v} =
      Task.start_link(fn ->
        Process.register(self(), EmergeDemo)
        send(parent, :registered)
        loop(parent)
      end)

    receive do
      :registered -> :ok
    end

    {:ok, _} = Emerge.Runtime.VideoEndpoints.start_link(v)
    :ok = Emerge.Runtime.VideoEndpoints.register(v, r)

    EmergeSkia.upload_tree(
      r,
      row(
        [width(fill()), height(fill())],
        Enum.map(@targets, &video([width(px(120)), height(px(80)), Background.color(:blue)], &1))
      )
    )

    true =
      Enum.any?(1..120, fn _ ->
        Process.sleep(16)
        EmergeSkia.render_to_pixels(r, region: {0, 0, 1, 1}) == {:ok, <<0, 0, 255, 255>>}
      end)

    {:ok, sup} =
      DynamicSupervisor.start_link(strategy: :one_for_one, name: EmergeDemo.VideoSupervisor)

    {:ok, _ps, p} = EmergeDemo.VideoPipeline.start_link(notify: self())
    m = Process.monitor(p)

    try do
      hashes =
        for _ <- 1..30 do
          Process.sleep(400)

          for i <- 0..4 do
            {:ok, b} = EmergeSkia.render_to_pixels(r, region: {i * 120 + 15, 12, 90, 54})
            :erlang.phash2(b)
          end
        end

      counts = for i <- 0..4, do: hashes |> Enum.map(&Enum.at(&1, i)) |> Enum.uniq() |> length()
      IO.inspect(Enum.zip(@targets, counts), label: "distinct captured samples")
      true = Enum.all?(counts, &(&1 > 1))

      for t <- @targets do
        receive do
          {:video_status, ^t, :streaming} -> :ok
        after
          0 -> raise "no stream for #{inspect(t)}"
        end
      end

      receive do
        {:video_status, t, {:error, e}} -> raise "panel error #{inspect({t, e})}"
        {:video_interop_sink_error, e} -> raise "sink error #{inspect(e)}"
      after
        0 -> :ok
      end

      for _ <- 1..2 do
        receive do
          {:emerge_skia_log, :info, "renderer_stats", report} ->
            video =
              report
              |> String.split("\n  video pipeline\n")
              |> List.last()
              |> String.split("\n  renderer cache\n")
              |> hd()

            IO.puts(video)
            [_, submissions] = Regex.run(~r/submitted: binary=\d+ DMA-BUF=(\d+)/, video)
            true = String.to_integer(submissions) > 0

            true = String.contains?(video, "rejected=0 (reader_busy=0)")
            [_, ^submissions] = Regex.run(~r/direct GPU imports=(\d+)/, video)
            [_, draws] = Regex.run(~r/recorded video draws: external=(\d+)/, video)
            true = String.to_integer(draws) > 0

            true =
              String.contains?(
                video,
                "DMA-BUF snapshot (host, includes wait): no samples (count=0)"
              )
        after
          1000 -> raise "missing video statistics window"
        end
      end
    after
      send(v, :close)

      receive do
        {:DOWN, ^m, :process, ^p, :normal} -> :ok
      after
        5000 -> raise "pipeline failed to drain"
      end

      DynamicSupervisor.stop(sup)
      EmergeSkia.stop(r)
    end
  end

  defp loop(parent) do
    receive do
      :close ->
        :ok

      msg ->
        send(parent, msg)
        loop(parent)
    end
  end
end

ConcurrentGallery.run()
