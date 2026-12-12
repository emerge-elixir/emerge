defmodule EmergeSkia.SingleLineEditTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp field(value, attrs, color \\ :white) do
    Input.text(
      [key(:query), width(px(120)), height(px(32)), padding(4), Background.color(color) | attrs],
      value
    )
  end

  defp commit(r, value, mods \\ []),
    do: assert(:ok == EmergeSkia.send_input(r, {:text_commit, {value, mods}}))

  defp tab(r), do: assert(:ok == EmergeSkia.send_input(r, {:key, {:tab, :press, []}}))
  defp click(r), do: Enum.each([:press, :release], &Headless.button(r, &1, 100, 10))

  # Cold installed pixels, including the end caret when requested. Build all
  # references before sending input to the test viewport (one frame sink).
  defp reference(value, color, focused?) do
    {_, r} = Headless.mount({120, 32}, fn -> field(value, [], color) end)
    initial = Headless.pixels()

    if focused? do
      click(r)
      Headless.pixels_matching(&(&1 != initial))
    else
      initial
    end
  end

  test "edits append at the focused caret; a late authored echo keeps newer text" do
    ab = reference("ab", :white, true)
    abc = reference("abc", :blue, true)
    z = reference("Z", :white, true)
    z_after_late_echo = reference("Z", :blue, true)
    scene = fn value, color -> fn -> field(value, [Event.on_change(:edited)], color) end end
    {v, r} = Headless.mount({120, 32}, scene.("a", :white))
    initial = Headless.pixels()
    click(r)
    Headless.pixels_matching(&(&1 != initial))
    commit(r, "b")
    assert_receive {:application, {:edited, "ab"}}
    Headless.pixels_matching(&(&1 == ab))
    commit(r, "c")
    assert_receive {:application, {:edited, "abc"}}
    # The new background proves the echo's revision actually reached display.
    send(v, {:scene, scene.("ab", :blue)})
    Headless.pixels_matching(&(&1 == abc))
    commit(r, "🙂")
    assert_receive {:application, {:edited, "abc🙂"}}
    send(v, {:scene, scene.("Z", :white)})
    Headless.pixels_matching(&(&1 == z))
    send(v, {:scene, scene.("abc🙂", :blue)})
    Headless.pixels_matching(&(&1 == z_after_late_echo))
    commit(r, "ignored", [:ctrl])
    commit(r, "\x7f")
    commit(r, "!")
    assert_receive {:application, {:edited, "Z!"}}
    refute_received {:application, {:edited, _}}
  end

  test "a blurred field accepts a replacement without replaying older native edits" do
    edited = reference("abc", :white, false)
    same = reference("abc", :blue, false)
    replaced = reference("X", :white, false)
    late = reference("X", :blue, false)
    scene = fn value, color -> fn -> field(value, [Event.on_change(:edited)], color) end end
    {pid, r} = Headless.mount({120, 32}, scene.("a", :white))
    Headless.pixels()
    click(r)
    commit(r, "b")
    assert_receive {:application, {:edited, "ab"}}
    commit(r, "c")
    assert_receive {:application, {:edited, "abc"}}
    :ok = EmergeSkia.send_input(r, {:focus, false})
    Headless.pixels_matching(&(&1 == edited))

    for {value, color, expected} <- [
          {"a", :blue, same},
          {"X", :white, replaced},
          {"ab", :blue, late},
          {"abc", :white, replaced}
        ] do
      send(pid, {:scene, scene.(value, color)})
      Headless.pixels_matching(&(&1 == expected))
    end

    commit(r, "ignored")
    :ok = EmergeSkia.send_input(r, {:focus, true})
    click(r)
    commit(r, "!")
    assert_receive {:application, {:edited, "X!"}}
    refute_receive {:application, {:edited, _}}
  end

  test "an empty field without listeners takes Tab focus and edits without any subscription" do
    expected = reference("é 猫", :white, false)
    {_, r} = Headless.mount({120, 32}, fn -> field("", []) end)
    blank = Headless.pixels()
    tab(r)
    caret = Headless.pixels_matching(&(&1 != blank))
    commit(r, "é\n猫")
    Headless.pixels_matching(&(&1 != caret && &1 != blank))
    :ok = EmergeSkia.send_input(r, {:focus, false})
    commit(r, "ignored")
    Headless.pixels_matching(&(&1 == expected))
    refute_received {:application, _}
  end

  test "a whole over-capacity commit is refused, not truncated or reported as a change" do
    {_, r} = Headless.mount({120, 32}, fn -> field("a", [Event.on_change(:edited)]) end)
    Headless.pixels()
    click(r)

    assert {:error, "single-line value exceeds 65535 UTF-8 bytes"} =
             EmergeSkia.send_input(r, {:text_commit, {:binary.copy("x", 65_535), []}})

    value = :binary.copy("x", 65_534)
    commit(r, value)
    assert_receive {:application, {:edited, "a" <> ^value}}
    assert {:error, _} = EmergeSkia.send_input(r, {:text_commit, {"!", []}})
    refute_received {:application, _}
  end

  test "two occurrences with identical native declarations edit independently" do
    {_, r} =
      Headless.mount({120, 64}, fn ->
        column(
          [],
          Enum.map([:left, :right], fn k ->
            Input.text([key(k), width(px(120)), height(px(32)), Event.on_change(k)], "a")
          end)
        )
      end)

    Headless.pixels()
    tab(r)
    commit(r, "1")
    assert_receive {:application, {:left, "a1"}}
    tab(r)
    commit(r, "2")
    assert_receive {:application, {:right, "a2"}}
    tab(r)
    commit(r, "3")
    assert_receive {:application, {:left, "a13"}}
    refute_received {:application, _}
  end
end
