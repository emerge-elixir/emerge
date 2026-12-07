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

    assert :ok = EmergeSkia.load_font_file(mono, @family, 400, false, mono_path())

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

  test "late registration and replacement repaint the idle frame without rebasing the application" do
    renderer = start([])
    {state, _} = EmergeSkia.upload_tree(renderer, tree())
    fallback = pixels()
    assert fallback == export(tree(), [])

    lobster = Application.app_dir(:emerge, "priv/test_assets/Lobster-Regular.ttf")
    assert :ok = EmergeSkia.load_font_file(renderer, @family, 400, false, lobster)
    custom = pixels()
    assert custom == export(tree(), @fonts)
    refute custom == fallback

    assert {:error, _} = EmergeSkia.Native.load_font_nif(renderer, @family, 400, false, "bad")
    assert :ok = EmergeSkia.load_font_file(renderer, @family, 400, false, lobster)
    refute_receive {:emerge_skia_frame, _}, 100
    assert EmergeSkia.render_to_pixels(renderer) == {:ok, custom}

    assert :ok = EmergeSkia.load_font_file(renderer, @family, 400, false, mono_path())
    assert pixels() == export(tree(:monospace), [])
    # No authored submission since `state`: the app's base is still valid.
    EmergeSkia.patch_tree(renderer, state, tree(:default))
    assert pixels() == fallback
  end

  test "an installed hover keeps its inherited family across a late registration" do
    renderer = start([])
    style = [Interactive.mouse_over([Font.family(@family), Font.size(24)])]
    panel = fn attrs -> el([width(fill()), height(fill()) | attrs], el([], text("Inherited"))) end
    EmergeSkia.upload_tree(renderer, panel.(style))
    _base = pixels()
    :ok = Emerge.TestSupport.Headless.move(renderer, 2, 2)
    before = pixels()
    assert before == export(panel.([Font.size(24)]), [])

    assert :ok = EmergeSkia.load_font_file(renderer, @family, 400, false, mono_path())
    assert pixels() == export(panel.([Font.size(24), Font.family(:monospace)]), [])
    refute_receive {:emerge_skia_frame, _}, 100
  end

  test "late exact registrations distinguish all nine requested weights without synthesizing italic" do
    renderer = start([])
    weights = Enum.to_list(100..900//100)
    source = fn weight -> if rem(div(weight, 100), 2) == 1, do: @family, else: :monospace end

    labels = fn style ->
      row(
        [width(fill()), Font.size(12)],
        Enum.map(weights, fn w -> el(style.(w), text("Wi")) end)
      )
    end

    EmergeSkia.upload_tree(
      renderer,
      labels.(fn w -> [Font.family("variants"), Font.weight(w), Font.italic()] end)
    )

    before = pixels()
    lobster = Application.app_dir(:emerge, "priv/test_assets/Lobster-Regular.ttf")

    final =
      Enum.reduce(weights, before, fn weight, _ ->
        path = if source.(weight) == @family, do: lobster, else: mono_path()
        assert :ok = EmergeSkia.load_font_file(renderer, "variants", weight, true, path)
        pixels()
      end)

    refute final == before
    assert final == export(labels.(fn w -> [Font.family(source.(w))] end), @fonts)
  end

  defp mono_path do
    Path.expand(
      "../../native/emerge_skia/src/fonts/jetbrains-mono/JetBrainsMonoNL-Regular.ttf",
      __DIR__
    )
  end

  test "late font registration animates the width of an idle content label" do
    renderer = start([])

    view =
      row([width(fill()), height(fill()), Font.family(@family), Font.size(24)], [
        el(
          [
            Animation.change([width(content())], 400, :linear),
            height(fill()),
            Background.color(:red)
          ],
          text("iiiiiiii")
        ),
        el([width(fill()), height(fill()), Background.color(:blue)], none())
      ])

    {_state, _} = EmergeSkia.upload_tree(renderer, view)
    a = pixels()
    b = export(view, @fonts)

    width = fn pixels ->
      for <<255, 0, 0, 255 <- binary_part(pixels, 0, @width * 4)>>, reduce: 0 do
        n -> n + 1
      end
    end

    {from, to} = {width.(a), width.(b)}
    assert abs(from - to) > 2

    assert :ok =
             EmergeSkia.load_font_file(
               renderer,
               @family,
               400,
               false,
               Application.app_dir(:emerge, "priv/test_assets/Lobster-Regular.ttf")
             )

    until = System.monotonic_time(:millisecond) + 2500

    Enum.reduce_while(Stream.repeatedly(&pixels/0), false, fn frame, seen ->
      assert System.monotonic_time(:millisecond) < until

      if frame == b do
        assert seen, "new face appeared, but the label jumped straight to its destination width"
        {:halt, true}
      else
        {:cont, seen or width.(frame) in (Kernel.min(from, to) + 1)..(Kernel.max(from, to) - 1)}
      end
    end)
  end

  defp export(view, fonts) do
    EmergeSkia.TreeRenderer.render_to_pixels(
      view,
      [otp_app: :emerge, width: @width, height: @height, assets: [fonts: fonts]],
      30_000
    )
  end

  defp pixels do
    assert_receive {:emerge_skia_frame, %Frame{storage: %Binary{data: data}}}, 5_000
    data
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
