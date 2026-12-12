# MIX_ENV=test mix run --no-compile plans/checkpoints/grayscale/timings.exs
defmodule GrayTimings do
  use Emerge.UI
  alias Emerge.Config

  def run(format, dither) do
    frames = %Config.BinaryFrames{pixel_format: format, dither: dither}

    {:ok, r} =
      EmergeSkia.start(%Config{
        output: %Config.Headless{target: self(), size: {800, 480}, frames: frames},
        renderer: [api: :raster],
        assets: [otp_app: :emerge],
        diagnostics: [stats: true]
      })

    try do
      {initial, _} = EmergeSkia.upload_tree(r, tree(0))
      await_frame()
      {:ok, _} = EmergeSkia.stats(r, :take)

      Enum.reduce(1..40, initial, fn i, state ->
        {next, _} = EmergeSkia.patch_tree(r, state, tree(i))
        await_frame()
        next
      end)

      {:ok, stats} = EmergeSkia.stats(r, :take)

      IO.inspect(
        {format, dither, Map.take(stats.timings, [:render_draw, :render, :present_submit])}
      )
    after
      EmergeSkia.stop(r)
    end
  end

  defp tree(i) do
    el(
      [width(fill()), height(fill()), Background.color(gradient([:black, :white]))],
      el([Font.size(48), Transform.move_x(i), center_y()], text("Photos and type"))
    )
  end

  defp await_frame do
    receive do
      {:emerge_skia_frame, _} -> :ok
    after
      2500 -> raise "missing frame"
    end
  end
end

for {format, dither} <- [
      {:rgba8888, false},
      {:gray8, false},
      {:gray2, false},
      {:gray2, true},
      {:bw1, false},
      {:bw1, true}
    ] do
  GrayTimings.run(format, dither)
end
