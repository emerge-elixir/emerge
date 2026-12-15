defmodule EmergeSkia.InlineBlocksTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.{BoxAssertions, Headless}

  @size {128, 112}
  @green <<0, 255, 0, 255>>
  @blue <<0, 0, 255, 255>>
  @red <<255, 0, 0, 255>>

  defp sample(frame, x, y), do: binary_part(frame, (128 * y + x) * 4, 4)

  defp installed(renderer, tree) do
    expected =
      EmergeSkia.TreeRenderer.render_to_pixels(
        tree,
        [width: 128, height: 112, otp_app: :emerge],
        5000
      )

    assert Headless.pixels_matching(&(&1 == expected))
    assert {:ok, ^expected} = EmergeSkia.render_to_pixels(renderer)
    expected
  end

  defp box(w, h, color, attrs \\ []) do
    el([width(px(w)), height(px(h)), Background.color(color) | attrs], none())
  end

  defp owner(:el, a), do: el(a, el([], text("A")))
  defp owner(:row, a), do: row(a, [text("A")])
  defp owner(:column, a), do: column(a, [text("A")])
  defp owner(:wrap, a), do: wrapped_row(a, [text("A")])
  defp owner(:wrapped_column, a), do: wrapped_column(a, [text("A")])
  defp owner(:paragraph, a), do: paragraph(a, [text("A B C")])
  defp owner(:text_column, a), do: text_column(a, [paragraph([], [text("A")])])
  defp owner(:editor, a), do: Input.text(a, "A")
  defp owner(:multiline, a), do: Input.multiline(a, "A\nB")
  defp owner(:slider, a), do: Input.slider([Slider.config(min: 0, max: 10, step: 1) | a], 5)
  defp owner(:video, a), do: video(a, :preview)
  defp owner(:image, a), do: image(a, "test_assets/alpha_grid.png")
  defp owner(:svg, a), do: svg(a, "test_assets/single_axis_wide.svg")

  for kind <- [
        :el,
        :row,
        :column,
        :wrap,
        :wrapped_column,
        :paragraph,
        :text_column,
        :editor,
        :multiline,
        :slider,
        :video,
        :image,
        :svg
      ] do
    test "inline #{kind} wraps whole and moves its tooltip without increasing line height" do
      scene = fn w ->
        tip = box(10, 12, :green, [Event.on_click(:tip)])

        item =
          owner(unquote(kind), [
            key(:item),
            width(px(44)),
            height(px(36)),
            Background.color(:blue),
            Nearby.below(tip)
          ])

        column([width(fill()), height(fill())], [
          paragraph([width(px(w)), Font.size(12)], [box(40, 16, :red, [key(:prefix)]), item]),
          box(100, 8, :red)
        ])
      end

      {pid, r} = Headless.mount(@size, fn -> scene.(84) end, [:pointer_button])

      for {w, i} <- Enum.with_index([84, 83, 84]) do
        if i > 0, do: send(pid, {:scene, fn -> scene.(w) end})
        pixels = installed(r, scene.(w))
        {x, y} = if w == 84, do: {40, 36}, else: {0, 52}
        assert sample(pixels, x + 3, y + 3) == @green
        assert sample(pixels, 70, y + 3) == @red
        BoxAssertions.click(r, {x + 3.0, y + 3.0}, :tip, {3.0, 3.0})
      end
    end
  end

  test "the same image floats across lines or takes one line, with a tooltip in either role" do
    scene = fn side ->
      tip = box(8, 8, :green, [Event.on_click(:tip)])

      art =
        svg(
          [
            key(:art),
            width(px(40)),
            height(px(40)),
            Background.color(:red),
            Nearby.below(tip) | side
          ],
          "test_assets/single_axis_wide.svg"
        )

      paragraph([width(px(100))], [
        art,
        box(60, 20, :blue, [key(:a)]),
        box(60, 20, :blue, [key(:b)]),
        box(100, 20, :blue, [key(:c)])
      ])
    end

    {pid, r} = Headless.mount(@size, fn -> scene.([align_left()]) end, [:pointer_button])

    for {side, x, i} <- [
          {[align_left()], 0, 0},
          {[], 0, 1},
          {[align_right()], 60, 2},
          {[align_left()], 0, 3}
        ] do
      if i > 0, do: send(pid, {:scene, fn -> scene.(side) end})
      frame = installed(r, scene.(side))
      assert sample(frame, x + 3, 43) == @green
      assert sample(frame, x + 3, 3) == @red
      assert sample(frame, 50, 30) == if(side == [], do: <<0, 0, 0, 0>>, else: @blue)
      assert sample(frame, 90, 70) == if(side == [], do: @blue, else: <<0, 0, 0, 0>>)
      BoxAssertions.click(r, {x + 3.0, 43.0}, :tip, {3.0, 3.0})
    end
  end

  test "intrinsic image width moves a tooltip and the following word past a float" do
    scene = fn file ->
      tip = box(8, 8, :green, [Event.on_click(:tip)])
      art = image([height(px(24)), Nearby.below(tip)], file)
      word = el([Background.color(:blue), Font.color(:blue), Event.on_click(:word)], text("A"))
      paragraph([width(px(80)), Font.size(12)], [box(36, 40, :red, [align_left()]), art, word])
    end

    narrow = "test_assets/alpha_grid.png"
    wide = "test_assets/single_axis_wide.png"
    {pid, r} = Headless.mount(@size, fn -> scene.(narrow) end, [:pointer_button])

    for {file, x, y, i} <- [{narrow, 36, 0, 0}, {wide, 0, 40, 1}, {narrow, 36, 0, 2}] do
      if i > 0, do: send(pid, {:scene, fn -> scene.(file) end})
      frame = installed(r, scene.(file))
      assert sample(frame, x + 3, y + 27) == @green
      BoxAssertions.click(r, {x + 3.0, y + 27.0}, :tip, {3.0, 3.0})

      if file == wide do
        assert sample(frame, 51, 43) == @blue
        BoxAssertions.click(r, {51.0, 43.0}, :word, {3.0, 3.0})
      end
    end
  end

  test "a nested box uses the aligned inline origin for all six panels and their local clicks" do
    scene = fn slot ->
      tip = box(8, 8, :green, [Event.on_click(:tip)])

      item =
        row([key(:row), width(px(24)), height(px(20)), center_y()], [
          box(24, 20, :blue, [apply(Nearby, slot, [tip]), Event.on_click(:item)])
        ])

      paragraph([width(px(120)), Font.center()], [box(40, 60, :red, [key(:prefix)]), item])
    end

    {pid, r} = Headless.mount(@size, fn -> scene.(:above) end, [:pointer_button])

    for {{slot, x, y}, i} <-
          Enum.with_index([
            {:above, 68, 12},
            {:below, 68, 40},
            {:on_right, 92, 20},
            {:on_left, 60, 20},
            {:in_front, 68, 20},
            {:behind_content, 68, 20}
          ]) do
      if i > 0, do: send(pid, {:scene, fn -> scene.(slot) end})
      frame = installed(r, scene.(slot))
      assert sample(frame, x + 3, y + 3) == @green
      assert sample(frame, 84, 36) == @blue
      BoxAssertions.click(r, {x + 3.0, y + 3.0}, :tip, {3.0, 3.0})
      BoxAssertions.click(r, {84.0, 36.0}, :item, {16.0, 16.0})
    end
  end
end
