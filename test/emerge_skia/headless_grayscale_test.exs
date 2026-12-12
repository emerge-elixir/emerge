defmodule EmergeSkia.HeadlessGrayscaleTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.Config.{BinaryFrames, Headless}
  alias VideoInterop.Frame

  defp start(size, format, dither, polarity \\ :one_is_white) do
    {:ok, renderer} =
      EmergeSkia.start(%Emerge.Config{
        output: %Headless{
          size: size,
          target: self(),
          frame_message: "gray",
          frames: %BinaryFrames{pixel_format: format, bw1_polarity: polarity, dither: dither}
        },
        renderer: [api: :raster],
        assets: [otp_app: :emerge]
      })

    on_exit(fn -> EmergeSkia.stop(renderer) end)
    renderer
  end

  defp next do
    assert_receive {"gray", %Frame{} = frame}, 2000
    assert :ok = VideoInterop.validate(frame)
    assert frame.format.alpha_mode == :opaque
    frame
  end

  test "Gray8 uses premultiplied transport luma but preserves original RGBA for capture" do
    r = start({4, 1}, :gray8, false)
    colors = [:red, :green, :blue, color_rgba(200, 100, 50, 0.5)]

    tree =
      row(
        [],
        Enum.map(colors, fn c ->
          el([width(px(1)), height(px(1)), Background.color(c)], none())
        end)
      )

    EmergeSkia.upload_tree(r, tree)
    f = next()
    assert %{pixel_format: :gray8, bw1_polarity: nil} = f.format.storage
    assert [%{stride: 4, offset: 0}] = f.storage.planes
    assert <<76, 149, 28, 62>> == f.storage.data

    assert {:ok, <<255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 100, 50, 25, 128>>} =
             EmergeSkia.render_to_pixels(r)
  end
end
