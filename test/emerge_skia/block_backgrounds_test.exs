defmodule EmergeSkia.BlockBackgroundsTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  @svg "test_assets/single_axis_wide.svg"
  @png "test_assets/single_axis_wide.png"
  @grid "test_assets/alpha_grid.png"
  @size {60, 48}

  defp frame(tree) do
    EmergeSkia.TreeRenderer.render_to_pixels(
      tree,
      [width: 60, height: 48, otp_app: :emerge],
      3000
    )
  end

  defp owner(:paragraph, attrs), do: paragraph(attrs, [text("A")])
  defp owner(:text_column, attrs), do: text_column(attrs, [paragraph([], [text("A")])])
  defp owner(:editor, attrs), do: Input.text(attrs, "A")
  defp owner(:multiline, attrs), do: Input.multiline(attrs, "A\nB")

  defp owner(:slider, attrs),
    do: Input.slider([Slider.config(min: 0, max: 10, step: 1) | attrs], 5)

  defp owner(:video, attrs), do: video(attrs, :preview)
  defp owner(:image, attrs), do: image(attrs, @grid)
  defp owner(:svg, attrs), do: svg([Svg.color(:blue) | attrs], @svg)

  defp scene(kind, style) do
    owner(kind, [width(px(60)), height(px(48)), padding(4) | style])
  end

  for kind <- [:paragraph, :text_column, :editor, :multiline, :slider, :video, :image, :svg] do
    test "#{kind} paints a file behind its content, selects a style and restores the file" do
      kind = unquote(kind)
      red = Background.image(@svg)
      tiles = Background.tiled(@grid)
      normal = frame(scene(kind, [red]))
      assert normal == frame(scene(kind, [Background.color(:red)]))
      selected = frame(scene(kind, [tiles]))
      refute normal == selected
      hover = Interactive.mouse_over([tiles])
      focus = Interactive.focused([Background.image(@png)])
      down = Interactive.mouse_down([Background.uncropped(@svg)])
      build = fn bg -> scene(kind, [bg, hover, focus, down]) end
      {pid, renderer} = Headless.mount(@size, fn -> build.(red) end)
      assert Headless.pixels_matching(&(&1 == normal))
      :ok = Headless.move(renderer, 2, 2)
      assert Headless.pixels_matching(&(&1 == selected))
      :ok = EmergeSkia.send_input(renderer, {:pointer_enter, false})
      assert Headless.pixels_matching(&(&1 == normal))
      send(pid, {:scene, fn -> build.(Background.color(:green)) end})
      green = frame(scene(kind, [Background.color(:green)]))
      assert Headless.pixels_matching(&(&1 == green))
      send(pid, {:scene, fn -> build.(tiles) end})
      assert Headless.pixels_matching(&(&1 == selected))
    end
  end

  test "focus and press select files without replacing the foreground SVG" do
    focus = Background.tiled(@grid)
    down = Background.uncropped(@svg)
    base = Background.color(:green)

    styles = [
      base,
      Interactive.focused([focus]),
      Interactive.mouse_down([down]),
      Event.on_focus(:focused)
    ]

    {_, r} = Headless.mount(@size, fn -> scene(:svg, styles) end)

    expect = fn bg ->
      expected = frame(scene(:svg, [bg]))
      assert Headless.pixels_matching(&(&1 == expected))
    end

    expect.(base)
    :ok = EmergeSkia.send_input(r, {:key, {:tab, :press, []}})
    assert_receive :focused
    expect.(focus)
    :ok = Headless.button(r, :press, 10, 10)
    expect.(down)
    :ok = Headless.button(r, :release, 10, 10)
    expect.(focus)
    :ok = EmergeSkia.send_input(r, {:focus, false})
    expect.(base)
  end

  test "a tiled background leaves the video fit and the installed feed independent" do
    {pid, r} = Headless.mount(@size, fn -> scene(:video, [Background.tiled(@png)]) end)
    red = frame(scene(:video, [Background.color(:red)]))
    assert Headless.pixels_matching(&(&1 == red))
    Headless.accepted_state(pid, 1)
    sample = VideoInterop.Frame.binary(<<0, 0, 255>>, width: 1, height: 1, pixel_format: :rgb888)
    assert :ok = Emerge.submit_video_frame(pid, :preview, sample)

    expected =
      Emerge.TestSupport.BoxAssertions.frame(@size, [
        {0, 0, 60, 48, 0xFF0000FF},
        {10, 4, 40, 40, 0x0000FFFF}
      ])

    assert Headless.pixels_matching(&(&1 == expected))
    assert {:ok, ^expected} = EmergeSkia.render_to_pixels(r)
  end

  test "foreground fit, background tiling and SVG tint change independently" do
    build = fn bg, fit, color ->
      svg([width(px(60)), height(px(48)), padding(6), bg, image_fit(fit), Svg.color(color)], @svg)
    end

    first = build.(Background.image(@png), :contain, :blue)
    expected = frame(first)
    assert binary_part(expected, 0, 4) == <<255, 0, 0, 255>>
    assert binary_part(expected, 4 * (24 * 60 + 30), 4) == <<0, 0, 255, 255>>
    {pid, _} = Headless.mount(@size, fn -> first end)
    assert Headless.pixels_matching(&(&1 == expected))

    for next <- [
          build.(Background.tiled(@grid), :contain, :blue),
          build.(Background.tiled(@grid), :cover, :blue),
          build.(Background.tiled(@grid), :cover, :green),
          first
        ] do
      send(pid, {:scene, fn -> next end})
      expected = frame(next)
      assert Headless.pixels_matching(&(&1 == expected))
    end
  end
end
