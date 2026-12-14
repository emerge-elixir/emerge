# Set EMERGE_TEST_GL=1 for a GL consumer, EMERGE_PRODUCE_GL=1 for a GL producer.
# Run with a private Wayland display, a matched NIF, and
# EMERGE_DRM_TEST_RENDER_NODE pointing to its GPU. No KMS device is opened.
defmodule RendererPair do
  use Emerge.UI
  alias Emerge.Config

  def run do
    api = if System.get_env("EMERGE_TEST_GL") == "1", do: :opengl, else: :vulkan
    producer = if System.get_env("EMERGE_PRODUCE_GL") == "1", do: :opengl, else: :vulkan
    node = System.fetch_env!("EMERGE_DRM_TEST_RENDER_NODE")

    start = fn out ->
      EmergeSkia.start(%Config{
        output: out,
        assets: [otp_app: :emerge],
        renderer: [api: if(is_struct(out, Config.Window), do: api, else: producer)],
        diagnostics: [stats: true]
      })
    end

    {:ok, win} = start.(%Config.Window{backend: :wayland, size: {64, 32}})

    {:ok, src} =
      start.(%Config.Headless{
        target: self(),
        size: {64, 32},
        frames: %Config.PrimeFrames{device: node, max_in_flight: 1}
      })

    try do
      {:ok,
       %{
         rendering_api: %{requested: ^producer, selected: ^producer},
         capabilities: %{gpu: true, screenshot: false}
       }} = EmergeSkia.renderer_info(src)

      {:ok,
       %{
         backend: :wayland,
         rendering_api: %{requested: ^api, selected: ^api},
         capabilities: %{
           gpu: true,
           screenshot: true,
           prime_video: true,
           prime_video_formats: accepted,
           direct_gpu_video_formats: formats
         }
       }} = EmergeSkia.renderer_info(win)

      true = Enum.sort(accepted) == Enum.sort(formats)
      IO.inspect(formats, label: "qualified inputs")
      true = "ABGR8888" in formats

      panel = fn w ->
        row([width(fill()), height(fill()), Background.color(:black)], [
          video([width(px(w)), height(px(32)), Background.color(:blue)], :source)
        ])
      end

      {consumer, _} = EmergeSkia.upload_tree(win, panel.(64))

      await(win, <<0, 0, 255, 255>>)
      tree = fn c -> el([width(fill()), height(fill()), Background.color(c)], none()) end

      padded =
        el(
          [width(fill()), height(fill()), Background.color(:blue)],
          el(
            [center_x(), width(px(32)), height(px(16)), Background.color(:red)],
            none()
          )
        )

      {s, _} = EmergeSkia.upload_tree(src, padded)
      first = %{frame() | visible_rect: %VideoInterop.Rect{x: 16, y: 0, width: 32, height: 16}}
      :ok = VideoInterop.validate(first)
      EmergeSkia.patch_tree(src, s, tree.(:white))

      receive do
        {:emerge_skia_frame, _} -> raise "overwrote a leased frame"
      after
        100 -> :ok
      end

      :ok = EmergeSkia.submit_video_frame(win, :source, first)
      await(win, <<255, 0, 0, 255>>)
      # Filtering a scaled visible crop must not pick up its coded blue padding.
      await(win, <<255, 0, 0, 255>>, 0, 0)
      await(win, <<255, 0, 0, 255>>, 63, 31)
      second = frame()
      # Credit returned. Move the crop into a different sized box using the
      # durable GPU sample, before submitting the waiting white frame.
      EmergeSkia.patch_tree(win, consumer, panel.(32))
      await(win, <<0, 0, 0, 255>>, 48, 16)
      await(win, <<255, 0, 0, 255>>, 16, 16)
      {:error, :cleanup_pending} = EmergeSkia.stop(src, timeout: 30)
      # No fallback or early release on a caller-owned unsupported contract.
      bad =
        if api == :opengl,
          do: %{second | visible_rect: %VideoInterop.Rect{x: 64, y: 0, width: 1, height: 1}},
          else: %{second | format: %{second.format | alpha_mode: :straight}}

      {:error, {:caller_owned, _}} = EmergeSkia.submit_video_frame(win, :source, bad)
      await(win, <<255, 0, 0, 255>>, 16, 16)
      :ok = EmergeSkia.submit_video_frame(win, :source, second)
      await(win, <<255, 255, 255, 255>>, 16, 16)

      true =
        Enum.any?(1..150, fn _ ->
          Process.sleep(10)

          match?(
            {:ok,
             %{
               counters: %{
                 video: %{
                   imported: 2,
                   leases_released: 2,
                   retained: %{
                     direct_gpu_imports: 2,
                     direct_gpu_draws: d,
                     retained_gpu_draws: r,
                     dmabuf_snapshot: %{count: 0},
                     gpu_retention_copies: n,
                     media_only_handoffs: 2
                   }
                 }
               }
             }}
            when n >= 1 and d >= 1 and r >= 1,
            EmergeSkia.stats(win, :peek)
          )
        end)

      IO.puts(
        "retained #{producer} export -> Wayland #{api} import: two exact captures, holder backpressure and stats passed"
      )
    after
      :ok = EmergeSkia.stop(win)
      # On a failed capture the second credit may already be in this mailbox.
      receive do
        {:emerge_skia_frame, pending} -> :ok = VideoInterop.release(pending)
      after
        0 -> :ok
      end
      :ok = EmergeSkia.stop(src)
    end
  end

  defp frame do
    receive do
      {:emerge_skia_frame, %VideoInterop.Frame{acquire_sync: %VideoInterop.SyncFile{}} = f} -> f
    after
      3000 -> raise "no PRIME frame"
    end
  end

  defp await(win, rgba, x \\ 2, y \\ 3) do
    true =
      Enum.any?(1..150, fn _ ->
        Process.sleep(10)
        EmergeSkia.render_to_pixels(win, region: {x, y, 1, 1}) == {:ok, rgba}
      end)
  end
end

RendererPair.run()
