# Run from emerge_demo under the same private Wayland Vulkan compositor as renderer_pair.exs.
defmodule DirectDeparture do
  use Emerge.UI
  alias Emerge.Config

  def run do
    api = if System.get_env("EMERGE_TEST_GL") == "1", do: :opengl, else: :vulkan

    start = fn out ->
      EmergeSkia.start(%Config{
        output: out,
        assets: [otp_app: :emerge],
        renderer: [api: if(is_struct(out, Config.Window), do: api, else: :vulkan)],
        diagnostics: [stats: true]
      })
    end

    {:ok, win} = start.(%Config.Window{backend: :wayland, size: {64, 32}})

    {:ok, src} =
      start.(%Config.Headless{
        target: self(),
        size: {32, 32},
        frames: %Config.PrimeFrames{
          device: System.fetch_env!("EMERGE_DRM_TEST_RENDER_NODE"),
          max_in_flight: 2
        }
      })

    try do
      media = fn attrs ->
        video([width(px(32)), height(px(32)), Background.color(:blue) | attrs], :camera)
      end

      exit =
        Animation.animate_exit([[Transform.alpha(1.0)], [Transform.alpha(0.5)]], 1000, :linear)

      tree = fn live ->
        old = el([key(:old), width(px(32)), height(px(32)), exit], media.([]))

        row(
          [width(fill()), height(fill()), Background.color(:black)],
          if(live, do: [old, media.([key(:live)])], else: [media.([key(:live)])])
        )
      end

      {cons, _} = EmergeSkia.upload_tree(win, tree.(true))
      wait(fn -> pixel(win, 48) == <<0, 0, 255, 255>> end)
      color = fn c -> el([width(fill()), height(fill()), Background.color(c)], none()) end
      {s, _} = EmergeSkia.upload_tree(src, color.(:red))
      :ok = EmergeSkia.submit_video_frame(win, :camera, frame())
      wait(fn -> pixel(win, 16) == <<255, 0, 0, 255>> && pixel(win, 48) == <<255, 0, 0, 255>> end)
      {cons, _} = EmergeSkia.patch_tree(win, cons, tree.(false))
      {s, _} = EmergeSkia.patch_tree(src, s, color.(:white))
      :ok = EmergeSkia.submit_video_frame(win, :camera, frame())

      wait(fn ->
        match?(<<red, 0, 0, 255>> when red > 100, pixel(win, 16)) &&
          pixel(win, 48) == <<255, 255, 255, 255>>
      end)

      {cons, _} = EmergeSkia.patch_tree(win, cons, color.(:black))
      wait(fn -> pixel(win, 48) == <<0, 0, 0, 255>> end)
      {s, _} = EmergeSkia.patch_tree(src, s, color.(:red))
      :ok = EmergeSkia.submit_video_frame(win, :camera, frame())
      EmergeSkia.patch_tree(win, cons, tree.(true))

      wait(fn ->
        pixel(win, 16) == <<0, 0, 255, 255>> and pixel(win, 48) == <<0, 0, 255, 255>>
      end)

      EmergeSkia.patch_tree(src, s, color.(:white))
      :ok = EmergeSkia.submit_video_frame(win, :camera, frame())
    after
      :ok = EmergeSkia.stop(win)
      :ok = EmergeSkia.stop(src)
    end

    IO.puts(
      "Direct GPU: both occurrences red; exiting occurrence stayed red while live source turned white; stop drained source holders"
    )
  end

  defp frame do
    receive do
      {:emerge_skia_frame, %VideoInterop.Frame{} = f} -> f
    after
      3000 -> raise "producer credit stalled"
    end
  end

  defp pixel(win, x) do
    case EmergeSkia.render_to_pixels(win, region: {x, 16, 1, 1}) do
      {:ok, b} -> b
      _ -> nil
    end
  end

  defp wait(f) do
    true =
      Enum.any?(1..150, fn _ ->
        Process.sleep(8)
        f.()
      end)
  end
end

DirectDeparture.run()
