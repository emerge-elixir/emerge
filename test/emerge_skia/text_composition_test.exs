defmodule EmergeSkia.TextCompositionTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp input(r, event), do: assert(:ok == EmergeSkia.send_input(r, event))
  defp key(r, k, mods \\ []), do: input(r, {:key, {k, :press, mods}})

  defp field(kind, value, attrs) do
    fn ->
      apply(Input, kind, [
        [
          width(fill()),
          height(fill()),
          padding(3),
          Font.color(:black),
          Background.color(:white) | attrs
        ],
        value
      ])
    end
  end

  test "a multiline mark underlines the end of the first row, the full middle and start of the last" do
    size = {64, 80}
    attrs = [Font.family(:monospace), Font.size(16)]

    cold = fn extras ->
      Headless.mount(size, field(:multiline, "aa\naa\naa", extras ++ attrs))
      Headless.pixels()
    end

    plain = cold.([])
    full = cold.([Font.underline()])
    {_, r} = Headless.mount(size, field(:multiline, "aa", attrs))
    Headless.pixels()
    key(r, :tab)
    key(r, :arrow_left)
    input(r, {:text_preedit, {"a\naa\na", nil}})
    # Away from the subpixel join, the middle scanline of each underline
    # must match cold decorated ink only on the marked side.
    rows = for y <- 0..79, scanline(full, y) != scanline(plain, y), do: y
    [top, mid, bottom] = Enum.map([0, div(length(rows), 2), -1], &Enum.at(rows, &1))
    xs = for x <- 0..63, pixel(full, x, mid) != pixel(plain, x, mid), do: x

    samples = [
      {top, Enum.at(xs, div(length(xs), 4)), plain},
      {top, Enum.at(xs, div(3 * length(xs), 4)), full},
      {bottom, Enum.at(xs, div(length(xs), 4)), full},
      {bottom, Enum.at(xs, div(3 * length(xs), 4)), plain}
    ]

    Headless.pixels_matching(fn pixels ->
      scanline(pixels, mid) == scanline(full, mid) &&
        Enum.all?(samples, fn {y, x, reference} ->
          pixel(pixels, x, y) == pixel(reference, x, y)
        end)
    end)
  end

  defp scanline(pixels, y), do: binary_part(pixels, y * 64 * 4, 64 * 4)
  defp pixel(pixels, x, y), do: binary_part(pixels, (64 * y + x) * 4, 4)

  for kind <- [:text, :multiline] do
    @kind kind
    test "#{kind}: preedit replaces the visible selection, not the controlled value" do
      # With a hidden caret the only decoration is the composition underline.
      Headless.mount({96, 48}, field(@kind, "に", [Font.underline()]))
      marked = Headless.pixels()
      {_, r} = Headless.mount({96, 48}, field(@kind, "old", [Event.on_change(:edited)]))
      initial = Headless.pixels()
      key(r, :tab)
      key(r, :a, [:ctrl])
      input(r, {:text_preedit, {"に", nil}})
      Headless.pixels_matching(&(&1 == marked))
      refute_received {:edited, _}

      assert {:error, "invalid IME cursor"} =
               EmergeSkia.send_input(r, {:text_preedit, {"🙂", {0, 3}}})

      assert EmergeSkia.render_to_pixels(r) == {:ok, marked}
      input(r, :text_preedit_clear)
      input(r, {:focus, false})
      Headless.pixels_matching(&(&1 == initial))
      input(r, {:focus, true})
      key(r, :tab)
      key(r, :a, [:ctrl])
      input(r, {:text_preedit, {"に", {0, 1}}})
      input(r, {:text_commit, {"日本", []}})
      assert_receive {:edited, "日本"}
      # Removing one byte from the final three-byte scalar is invalid.
      assert {:error, "invalid IME deletion"} ==
               EmergeSkia.send_input(r, {:delete_surrounding, {1, 0}})

      input(r, {:delete_surrounding, {3, 0}})
      assert_receive {:edited, "日"}
      refute_received {:edited, _}
    end
  end
end
