defmodule EmergeSkia.SingleLineSelectionTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp field(value, k \\ :query, w \\ 152, background \\ :white) do
    Input.text(
      [
        key(k),
        width(px(w)),
        height(px(32)),
        padding(4),
        Font.size(20),
        Font.family(:monospace),
        Font.color(:black),
        Background.color(background),
        Event.on_change(k)
      ],
      value
    )
  end

  defp keypress(r, k, mods \\ []),
    do: assert(:ok == EmergeSkia.send_input(r, {:key, {k, :press, mods}}))

  defp commit(r, value), do: assert(:ok == EmergeSkia.send_input(r, {:text_commit, {value, []}}))

  defp edge(r, phase, x, y, mods \\ [], button \\ :left),
    do: assert(:ok == EmergeSkia.send_input(r, {:pointer_button, {button, phase, mods, {x, y}}}))

  defp click(r, x, mods \\ []), do: Enum.each([:press, :release], &edge(r, &1, x, 10, mods))
  defp pixel(p, w, x, y), do: binary_part(p, (w * y + x) * 4, 4)

  defp selected?(p, w, x, y) do
    <<r, g, b, a>> = pixel(p, w, x, y)
    a == 255 and r < g and g < b
  end

  test "only Ctrl or Meta turns X and V into commands and suppresses text commits" do
    {_, r} = Headless.mount({152, 32}, fn -> field("A猫🙂B") end)
    Headless.pixels()
    keypress(r, :tab)

    for {cut, paste} <- [{[:ctrl], [:meta]}, {[:meta, :alt], [:ctrl]}] do
      keypress(r, :a, [:ctrl])
      for key <- [:x, :v], mods <- [[], [:shift], [:alt]], do: keypress(r, key, mods)

      for mods <- [[:ctrl], [:meta], [:shift, :ctrl], [:meta, :alt]] do
        assert :ok = EmergeSkia.send_input(r, {:text_commit, {"!", mods}})
      end

      keypress(r, :x, cut)
      keypress(r, :v, paste)
      assert_receive {:application, {:query, first}}
      assert first == ""
      assert_receive {:application, {:query, "A猫🙂B"}}
    end

    keypress(r, :arrow_left)
    keypress(r, :arrow_left)

    for key <- [:delete, :backspace],
        do: assert(:ok == EmergeSkia.send_input(r, {:key, {key, :release, []}}))

    commit(r, "é")
    keypress(r, :delete)
    keypress(r, :backspace)

    for expected <- ["A猫é🙂B", "A猫éB", "A猫B"] do
      assert_receive {:application, {:query, actual}}
      assert actual == expected
    end

    refute_receive {:application, _}, 30
  end

  test "middle paste requires a press inside the installed field" do
    {_, r} = Headless.mount({180, 48}, fn -> field("ABCD") end)
    Headless.pixels()
    click(r, 16)
    click(r, 40, [:shift])
    Headless.pixels_matching(&selected?(&1, 180, 25, 5))
    edge(r, :press, 153, 10, [], :middle)
    edge(r, :release, 4, 10, [], :middle)
    click(r, 4)
    refute_receive {:application, _}, 30
    edge(r, :press, 4, 10, [], :middle)
    assert_receive {:application, {:query, "BCABCD"}}
    edge(r, :release, 4, 10, [], :middle)
    commit(r, "!")
    assert_receive {:application, {:query, "BC!ABCD"}}
    refute_receive {:application, _}, 30
  end

  test "replacing an editor during selection cannot transfer a held drag" do
    {pid, r} = Headless.mount({152, 32}, fn -> field("original") end)
    Headless.pixels()
    edge(r, :press, 4, 10)
    :ok = Headless.move(r, 70, 10)
    Headless.pixels_matching(&selected?(&1, 152, 34, 5))
    send(pid, {:scene, fn -> field("fresh", :new, 152, :yellow) end})
    Headless.pixels_matching(&(pixel(&1, 152, 140, 5) == <<255, 255, 0, 255>>))
    keypress(r, :tab)
    :ok = Headless.move(r, 4, 10)
    edge(r, :release, 4, 10)
    commit(r, "!")
    assert_receive {:application, {:new, "fresh!"}}
    # A callback precedes installation. Wait for the sixth scalar before
    # asking the installed line to select all six.
    Headless.pixels_matching(&(pixel(&1, 152, 76, 5) == <<0, 0, 0, 255>>))
    edge(r, :press, 4, 10)
    :ok = Headless.move(r, 140, 10)
    edge(r, :release, 140, 10)
    commit(r, "Z")
    assert_receive {:application, {:new, "Z"}}
    refute_receive {:application, _}, 30
  end

  test "a scalar caret, keyboard selection and echo preserve the middle of Aé🙂 B" do
    {v, r} = Headless.mount({152, 32}, fn -> field("Aé🙂 B") end)
    blank = Headless.pixels()
    click(r, 16)
    at_a = Headless.pixels_matching(&(&1 != blank))
    assert pixel(at_a, 152, 16, 5) == <<0, 0, 0, 255>>
    commit(r, "X")
    assert_receive {:application, {:query, "AXé🙂 B"}}
    keypress(r, :arrow_right, [:shift])
    keypress(r, :arrow_right, [:shift])
    selected = Headless.pixels_matching(&selected?(&1, 152, 46, 5))
    refute selected?(selected, 152, 8, 5)
    # The new backdrop proves the echo was installed, not just accepted.
    send(v, {:scene, fn -> field("AXé🙂 B", :query, 152, :black) end})
    echo = Headless.pixels_matching(&(pixel(&1, 152, 140, 5) == <<0, 0, 0, 255>>))
    assert selected?(echo, 152, 46, 5)
    commit(r, "猫")
    assert_receive {:application, {:query, "AX猫 B"}}
    keypress(r, :backspace)
    assert_receive {:application, {:query, "AX B"}}
    keypress(r, :delete)
    assert_receive {:application, {:query, "AXB"}}
    keypress(r, :home)
    keypress(r, :backspace)
    keypress(r, :end)
    keypress(r, :delete)
    refute_received {:application, _}
  end

  test "double-click selects the Unicode word, not the caret beyond its last character" do
    {_, r} = Headless.mount({152, 32}, fn -> field("cafe\u0301! B") end)
    Headless.pixels()
    click(r, 49)
    edge(r, :press, 49, 10)
    sel = Headless.pixels_matching(&selected?(&1, 152, 9, 5))
    assert selected?(sel, 152, 44, 5)
    assert :ok = Headless.move(r, 49.5, 10)
    edge(r, :release, 49, 10)
    commit(r, "茶")
    assert_receive {:application, {:query, "茶! B"}}
    refute_received {:application, _}
  end

  test "punctuation is its own double-click segment" do
    {_, r} = Headless.mount({152, 32}, fn -> field("hi! hi") end)
    Headless.pixels()
    click(r, 35)
    click(r, 35)
    commit(r, "?")
    assert_receive {:application, {:query, "hi? hi"}}
    refute_received {:application, _}
  end

  test "shift-click, copy, cut, paste and primary selection stay on the owning display" do
    {_, r} = Headless.mount({152, 64}, fn -> column([], [field("ABCD"), field("xy", :other)]) end)
    Headless.pixels()
    click(r, 16)
    click(r, 40, [:shift])
    keypress(r, :c, [:ctrl])
    keypress(r, :x, [:ctrl])
    assert_receive {:application, {:query, "AD"}}
    keypress(r, :tab)
    keypress(r, :v, [:meta])
    assert_receive {:application, {:other, "xyBC"}}
    keypress(r, :home)
    keypress(r, :arrow_right, [:shift])
    # Selecting x owns primary, without overwriting the explicit BC copy.
    edge(r, :press, 4, 10, [], :middle)
    edge(r, :release, 4, 10, [], :middle)
    assert_receive {:application, {:query, "xAD"}}
    keypress(r, :v, [:ctrl])
    assert_receive {:application, {:query, "xBCAD"}}
    refute_received {:application, _}
  end

  test "drag outside a turned field selects to the captured local edge; release ends tracking" do
    {_, r} =
      Headless.mount({152, 152}, fn ->
        el(
          [width(px(152)), height(px(152))],
          Input.text(
            [
              key(:turned),
              width(px(96)),
              height(px(32)),
              rotate(90),
              Font.family(:monospace),
              Font.size(20),
              Background.color(:white),
              Event.on_change(:turned)
            ],
            "ABCD"
          )
        )
      end)

    Headless.pixels()
    edge(r, :press, 16, 12)
    :ok = Headless.move(r, 16, 145)
    edge(r, :release, 16, 145)
    :ok = Headless.move(r, 16, 0)
    commit(r, "!")
    assert_receive {:application, {:turned, "A!"}}
    refute_received {:application, _}
  end

  test "refusal leaves the selection intact and focus loss cancels a held drag" do
    {_, r} = Headless.mount({152, 32}, fn -> field("AB") end)
    Headless.pixels()
    click(r, 4)
    keypress(r, :arrow_right, [:shift])

    assert {:error, "single-line value exceeds 65535 UTF-8 bytes"} =
             EmergeSkia.send_input(r, {:text_commit, {:binary.copy("X", 65_535), []}})

    commit(r, "é")
    assert_receive {:application, {:query, "éB"}}
    edge(r, :press, 4, 10)
    assert :ok = Headless.move(r, 130, 10)
    assert :ok = EmergeSkia.send_input(r, {:focus, false})
    assert :ok = EmergeSkia.send_input(r, {:focus, true})
    keypress(r, :tab)
    assert :ok = Headless.move(r, 4, 10)
    edge(r, :release, 4, 10)
    commit(r, "!")
    assert_receive {:application, {:query, "éB!"}}
    keypress(r, :a, [:meta])
    keypress(r, :delete)
    assert_receive {:application, {:query, ""}}
    refute_received {:application, _}
  end

  test "clipboard is isolated even when two renderers use the same field key" do
    {_, a} = Headless.mount({152, 32}, fn -> field("secret") end)
    Headless.pixels()
    {_, b} = Headless.mount({152, 32}, fn -> field("b") end)
    Headless.pixels()
    keypress(a, :tab)
    keypress(a, :a, [:ctrl])
    keypress(a, :c, [:ctrl])
    click(b, 100)
    keypress(b, :v, [:ctrl])
    commit(b, "!")
    assert_receive {:application, {:query, "b!"}}
    refute_received {:application, _}
  end

  test "a right-aligned empty field keeps its caret inside the padded clip" do
    {_, r} =
      Headless.mount({80, 32}, fn ->
        Input.text(
          [
            width(fill()),
            height(fill()),
            padding(4),
            Font.align_right(),
            Font.color(:black),
            Background.color(:white)
          ],
          ""
        )
      end)

    empty = Headless.pixels()
    keypress(r, :tab)
    field = Headless.pixels_matching(&(&1 != empty))
    assert pixel(field, 80, 75, 5) == <<0, 0, 0, 255>>
    assert pixel(field, 80, 76, 5) == <<255, 255, 255, 255>>
  end

  test "a narrow field reveals the caret; clicking the revealed run uses the installed offset" do
    {_, r} = Headless.mount({44, 32}, fn -> field("123456789", :narrow, 44) end)
    initial = Headless.pixels()
    keypress(r, :tab)
    tail = Headless.pixels_matching(&(&1 != initial))
    assert pixel(tail, 44, 39, 5) != <<255, 255, 255, 255>>
    # ~3 visible mono cells; local x=28 picks the boundary before the last 9.
    click(r, 28)
    commit(r, "X")
    assert_receive {:application, {:narrow, "12345678X9"}}
    keypress(r, :home)
    Headless.pixels_matching(&(pixel(&1, 44, 4, 5) == <<0, 0, 0, 255>>))
    commit(r, "Y")
    assert_receive {:application, {:narrow, "Y12345678X9"}}
  end
end
