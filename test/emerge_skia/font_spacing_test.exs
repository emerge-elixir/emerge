defmodule EmergeSkia.FontSpacingTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  @w 120
  @h 36

  defp view(attrs) do
    el(
      [width(fill()), height(fill()), Font.size(20), Font.family(:monospace) | attrs],
      text("H H")
    )
  end

  # In the bundled mono face the H occupies less than 16 px and the second
  # starts after x=16. Check the actual translated mask, not just changed ink.
  defp shift_second(base, shift) do
    for y <- 0..(@h - 1), x <- 0..(@w - 1), into: <<>> do
      source =
        cond do
          x < 16 -> x
          x - shift >= 16 -> x - shift
          true -> nil
        end

      if source, do: binary_part(base, 4 * (y * @w + source), 4), else: <<0::32>>
    end
  end

  defp mono_renderer(kind, w, h, gap, value) do
    field = fn family ->
      apply(Input, kind, [
        [
          width(fill()),
          height(fill()),
          Font.size(20),
          Font.family(family),
          Font.color(:black),
          Background.color(:white),
          Font.letter_spacing(gap),
          Font.word_spacing(3),
          Event.on_change(:edit)
        ],
        value
      ])
    end

    expected =
      EmergeSkia.TreeRenderer.render_to_pixels(
        field.(:monospace),
        [otp_app: :emerge, width: w, height: h],
        5000
      )

    {v, r} = Headless.mount({w, h}, fn -> field.("local") end)
    before = Headless.pixels()
    refute before == expected
    Headless.accepted_state(v, 1)

    mono =
      Path.expand(
        "../../native/emerge_skia/src/fonts/jetbrains-mono/JetBrainsMonoNL-Regular.ttf",
        __DIR__
      )

    :ok = EmergeSkia.load_font_file(r, "local", 400, false, mono)
    Headless.pixels_matching(&(&1 == expected))
    r
  end

  for {kind, w, h, value, {x, y}, expected} <- [
        {:text, 50, 32, "A BCD", {35, 5}, "A!BCD"},
        {:multiline, 45, 94, "A BC D", {12, 34}, "A!C D"}
      ] do
    test "custom spaced #{kind} drag selects a scalar range" do
      r = mono_renderer(unquote(kind), unquote(w), unquote(h), 4, unquote(value))
      :ok = Headless.button(r, :press, 16, 5)
      # Drag on an installed focused line, not merely on the pre-focus scene.
      Headless.pixels()
      :ok = Headless.move(r, unquote(x), unquote(y))
      :ok = Headless.button(r, :release, unquote(x), unquote(y))
      :ok = EmergeSkia.send_input(r, {:text_commit, {"!", []}})
      assert_receive {:application, {:edit, unquote(expected)}}
    end
  end

  test "a custom spaced preedit underlines the two visual rows without editing the value" do
    # At 12 px per glyph plus a 4 px gap, only two Hs fit in 36 px.
    # Use explicit hard breaks, a bundled face and ordinary decoration as the
    # pixel oracle for the registered face, soft break and composition mark.
    expected =
      EmergeSkia.TreeRenderer.render_to_pixels(
        Input.multiline(
          [
            width(fill()),
            height(fill()),
            Font.family(:monospace),
            Font.size(20),
            Font.letter_spacing(4),
            Font.underline(),
            Font.color(:black),
            Background.color(:white)
          ],
          "HH\nHH"
        ),
        [otp_app: :emerge, width: 36, height: 94],
        5_000
      )

    r = mono_renderer(:multiline, 36, 94, 4, "old")
    :ok = EmergeSkia.send_input(r, {:key, {:tab, :press, []}})
    :ok = EmergeSkia.send_input(r, {:key, {:a, :press, [:ctrl]}})
    :ok = EmergeSkia.send_input(r, {:text_preedit, {"HHHH", nil}})
    Headless.pixels_matching(&(&1 == expected))
    refute_received {:application, {:edit, _}}
    :ok = EmergeSkia.send_input(r, {:text_commit, {"HHHH", []}})
    assert_receive {:application, {:edit, "HHHH"}}
    refute_received {:application, {:edit, _}}
  end

  test "a reversed single-line run privately reveals a negative caret and its selection" do
    r = mono_renderer(:text, 50, 32, -20, "iiii")
    :ok = EmergeSkia.send_input(r, {:key, {:tab, :press, []}})
    # Four 12 px advances and three -20 px gaps: last origin -24, end -12.
    :ok = EmergeSkia.send_input(r, {:key, {:arrow_left, :press, [:shift]}})

    Headless.pixels_matching(fn p ->
      <<red, green, blue, 255>> = binary_part(p, 4 * (50 + 6), 4)
      red < green && green < blue
    end)

    :ok = EmergeSkia.send_input(r, {:text_commit, {"!", []}})
    assert_receive {:application, {:edit, "iii!"}}
  end

  test "both policies move glyphs by inherited gaps on a sparse edit and on hover" do
    base =
      EmergeSkia.TreeRenderer.render_to_pixels(
        view([]),
        [otp_app: :emerge, width: @w, height: @h],
        5_000
      )

    # two letter gaps of 3, one word gap of 5
    expected = shift_second(base, 11)
    refute expected == base

    for policy <- [:reject, :warn_and_skip] do
      {v, r} = Headless.mount({@w, @h}, fn -> view([]) end, [], unsupported_features: policy)
      assert Headless.pixels() == base

      send(
        v,
        {:scene,
         fn ->
           view([
             Font.letter_spacing(3),
             Font.word_spacing(5),
             Interactive.mouse_over([Font.letter_spacing(0)])
           ])
         end}
      )

      Headless.pixels_matching(&(&1 == expected))
      :ok = Headless.move(r, 3, 3)
      assert Headless.pixels() == shift_second(base, 5)
    end
  end
end
