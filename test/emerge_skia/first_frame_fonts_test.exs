defmodule EmergeSkia.FirstFrameFontsTest do
  use ExUnit.Case
  use Emerge.UI

  alias Emerge.Config
  alias VideoInterop.{Binary, Frame}

  @width 180
  @height 40
  @family "first-frame-lobster"
  @fonts [[family: @family, source: "test_assets/Lobster-Regular.ttf", weight: 400]]

  test "font assets do not present a blank frame before the first tree upload" do
    expected =
      EmergeSkia.TreeRenderer.render_to_pixels(
        tree(),
        [otp_app: :emerge, width: @width, height: @height, assets: [fonts: @fonts]],
        30_000
      )

    fallback =
      EmergeSkia.TreeRenderer.render_to_pixels(
        tree(),
        [otp_app: :emerge, width: @width, height: @height],
        30_000
      )

    refute expected == fallback

    renderer = start(@fonts)

    {_state, _assigned} = EmergeSkia.upload_tree(renderer, tree())

    assert_receive {:emerge_skia_frame, %Frame{storage: %Binary{data: first}}}, 5_000
    assert first == expected
    assert EmergeSkia.render_to_pixels(renderer) == {:ok, expected}
  end

  test "different renderers can register different bytes under the same name" do
    lobster = start(@fonts)
    mono = start([])

    mono_path =
      Path.expand(
        "../../native/emerge_skia/src/fonts/jetbrains-mono/JetBrainsMonoNL-Regular.ttf",
        __DIR__
      )

    assert :ok = EmergeSkia.load_font_file(mono, @family, 400, false, mono_path)

    # Neither a truncated font nor a refusal on size can replace the good face.
    for bad <- [<<0, 1, 0, 0>>, :binary.copy(<<0>>, 16 * 1024 * 1024 + 1)] do
      assert {:error, _} = EmergeSkia.Native.load_font_nif(mono, @family, 400, false, bad)
    end

    render = fn renderer ->
      EmergeSkia.upload_tree(renderer, tree())
      assert_receive {:emerge_skia_frame, %Frame{storage: %Binary{data: pixels}}}, 5_000
      pixels
    end

    a = render.(lobster)
    b = render.(mono)
    assert a != b

    expected =
      EmergeSkia.TreeRenderer.render_to_pixels(
        tree("monospace"),
        [otp_app: :emerge, width: @width, height: @height],
        30_000
      )

    assert b == expected
    assert {:ok, ^a} = EmergeSkia.render_to_pixels(lobster)
  end

  defp start(fonts) do
    {:ok, renderer} =
      EmergeSkia.start(%Config{
        output: %Config.Headless{
          target: self(),
          size: {@width, @height},
          frames: %Config.BinaryFrames{pixel_format: :rgba8888}
        },
        renderer: %Config.Renderer{api: :raster},
        assets: %Config.Assets{otp_app: :emerge, fonts: fonts}
      })

    on_exit(fn -> EmergeSkia.stop(renderer) end)
    renderer
  end

  defp tree(family \\ @family) do
    el(
      [
        width(px(@width)),
        height(px(@height)),
        Font.family(family),
        Font.size(22),
        Font.color(:black),
        Background.color(:white)
      ],
      text("Asset Fonts 123")
    )
  end
end
