defmodule EmergeSkia.PreformattedTextTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  @size {180, 128}

  defp pixels(tree) do
    EmergeSkia.TreeRenderer.render_to_pixels(
      tree,
      [width: 180, height: 128, otp_app: :emerge],
      3000
    )
  end

  defp stack(labels, attrs) do
    column(
      [width(px(152)), Font.size(16) | attrs],
      labels ++
        [
          el([width(fill()), height(px(3)), Background.color(:blue)], none())
        ]
    )
  end

  test "explicit breaks preserve spaces, blank lines, alignment and the following slot" do
    attrs = [Font.underline(), Font.strike(), Font.letter_spacing(1), Font.word_spacing(2)]

    for alignment <- [Font.align_left(), Font.center(), Font.align_right()] do
      style = [alignment | attrs]
      expected = pixels(stack([text("  one  two  "), text(""), text("X")], style))

      for br <- ["\n", "\r", "\r\n"] do
        label = "  one  two  " <> br <> br <> "X" <> br
        assert pixels(stack([text(label)], style)) == expected
      end
    end
  end

  test "a live text-only edit installs the same lines as a detached render" do
    build = fn value -> stack([el([Event.on_click(:label)], text(value))], []) end
    {pid, renderer} = Headless.mount(@size, fn -> build.("wide label") end, [:pointer_button])
    initial = Headless.pixels()

    for value <- ["wide label\nX", "X\r\n\r\nwide label", "wide label"] do
      send(pid, {:scene, fn -> build.(value) end})
      actual = Headless.pixels()
      assert actual == pixels(build.(value))

      if value == "wide label" do
        assert actual == initial
      else
        refute actual == initial
        Emerge.TestSupport.BoxAssertions.click(renderer, {20.0, 25.0}, :label, {20.0, 25.0})
      end
    end
  end
end
