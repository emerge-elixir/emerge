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

  test "packed rows have zero padding, either polarity and unquantized region captures" do
    for {format, polarity, row} <- [
          {:bw1, :one_is_black, <<128, 128>>},
          {:bw1, :one_is_white, <<127, 0>>},
          {:gray2, :one_is_white, <<127, 255, 64>>}
        ] do
      r = start({9, 2}, format, false, polarity)
      dark = el([width(px(1)), height(px(2)), Background.color(color_rgb(100, 100, 100))], none())
      EmergeSkia.upload_tree(r, row([], [dark, el([width(px(7))], none()), dark]))
      f = next()
      assert f.storage.data == row <> row
      assert hd(f.storage.planes).stride == byte_size(row)
      assert f.format.storage.bw1_polarity == if(format == :bw1, do: polarity)

      assert {:ok, <<255, 255, 255, 100, 100, 100>>} =
               EmergeSkia.render_to_pixels(r, region: {7, 1, 2, 1}, pixel_format: :rgb888)

      assert {:ok, <<137, "PNG", _::binary>>} = EmergeSkia.render_to_png(r, region: {7, 1, 2, 1})
    end
  end
end
