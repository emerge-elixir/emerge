defmodule EmergeSkia.MultilineEditTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp press(r, k, mods \\ []),
    do: assert(:ok == EmergeSkia.send_input(r, {:key, {k, :press, mods}}))

  defp commit(r, s, mods \\ []),
    do: assert(:ok == EmergeSkia.send_input(r, {:text_commit, {s, mods}}))

  defp mount(value, opts \\ []) do
    Headless.mount({96, 58}, fn ->
      column([width(fill()), height(fill()), scrollbar_y(), Event.on_scroll(:page)], [
        Input.multiline(
          [
            width(px(80)),
            height(px(20)),
            Font.size(14),
            Font.family(:monospace),
            Font.color(:black),
            Background.color(:white),
            Event.on_change(:edited) | opts
          ],
          value
        ),
        el([width(fill()), height(px(6)), Background.color(:red)], none()),
        el([width(fill()), height(px(160)), Background.color(:blue)], none())
      ])
    end)
  end

  defp pixel(p, x, y), do: binary_part(p, 4 * (96 * y + x), 4)

  defp click(r, x, y) do
    for edge <- [:press, :release], do: assert(:ok == Headless.button(r, edge, x, y))
  end

  test "Enter and Shift+Enter splice once; only matching down overrides" do
    {_, r} =
      mount("A", [
        Event.on_key_down(:enter, :intercept),
        Event.on_key_press([key: :enter, mods: [:shift]], :completed)
      ])

    Headless.pixels()
    click(r, 30, 7)
    press(r, :enter)
    assert_receive :intercept
    commit(r, "\r\n")
    press(r, :enter, [:shift])
    assert_receive {:application, {:edited, "A\n"}}
    commit(r, "\r", [:shift])
    assert :ok == EmergeSkia.send_input(r, {:key, {:enter, :release, [:shift]}})
    assert_receive :completed
    press(r, :enter, [:ctrl])
    press(r, :enter, [:alt])
    press(r, :enter, [:meta])
    commit(r, "猫")
    assert_receive {:application, {:edited, "A\n猫"}}
    refute_received {:application, {:edited, _}}
  end

  test "the active row reveals inside the field, not by scrolling the form" do
    {_, r} = mount("WW\nii\n")
    first = Headless.pixels()
    click(r, 0, 6)
    # Pointer focus (initially at end) and the picked caret can land in
    # separate frames. Drain through the pick, not an earlier empty last row.
    Headless.pixels_matching(fn p ->
      p != first &&
        Enum.all?(2..16, fn y ->
          pixel(p, 0, y) != <<255, 255, 255, 255>> &&
            binary_part(p, 4 * (96 * y + 2), 16 * 4) ==
              binary_part(first, 4 * (96 * y + 2), 16 * 4)
        end)
    end)

    press(r, :arrow_down)
    press(r, :arrow_down)
    # The last row is empty: its caret is at x=0, with no first-row W ink.
    last =
      Headless.pixels_matching(fn p ->
        pixel(p, 0, 12) != <<255, 255, 255, 255>> &&
          Enum.all?(5..16, fn y ->
            binary_part(p, 4 * (96 * y + 2), 20 * 4) == :binary.copy(<<255>>, 20 * 4)
          end)
      end)

    assert binary_part(last, 20 * 96 * 4, 38 * 96 * 4) ==
             binary_part(first, 20 * 96 * 4, 38 * 96 * 4)

    click(r, 35, 12)
    press(r, :enter)
    assert_receive {:application, {:edited, "WW\nii\n\n"}}
    commit(r, "\n")
    press(r, :arrow_up, [:shift])
    press(r, :arrow_up, [:shift])
    # Selection spans both hard breaks; replacing it is one native splice.
    Headless.pixels_matching(fn p ->
      <<red, green, blue, 255>> = pixel(p, 6, 8)
      red < green && green < blue
    end)

    commit(r, "é\n猫")
    assert_receive {:application, {:edited, "WW\né\n猫"}}
    refute_received {:application, {:page, _}}
    refute_received {:application, {:edited, _}}
  end

  test "soft-wrapped Home, End and vertical motion use row-local advances" do
    {_, r} =
      Headless.mount({96, 80}, fn ->
        Input.multiline(
          [
            width(px(39)),
            padding(2),
            Font.size(14),
            Font.family(:monospace),
            Font.align_right(),
            Event.on_change(:edited)
          ],
          "a aaa aa"
        )
      end)

    Headless.pixels()
    press(r, :tab)
    # The reference trace has rows [0,2), [2,6), [6,8). Home is 6,
    # End is 8; from there Up is 4, and Shift+Down selects through 8.
    press(r, :home)
    press(r, :end)
    press(r, :arrow_up)
    press(r, :arrow_down, [:shift])
    commit(r, "猫")
    assert_receive {:application, {:edited, "a aa猫"}}
    refute_received {:application, _}
  end

  test "touch focus does not reveal the old end caret before picking the tap" do
    {_, r} = mount("AA\nBB\nCC", [Event.on_focus(:focused)])
    first = Headless.pixels()
    assert :ok == Headless.contact(r, :touch, :down, 0, 5)
    assert_receive :focused
    # Let the focus frame install before up. The offscreen end caret must
    # not pull the last row under the finger.
    assert Headless.pixels() == first
    assert :ok == Headless.contact(r, :touch, :up, 0, 5)
    commit(r, "!")
    assert_receive {:application, {:edited, "!AA\nBB\nCC"}}
    refute_received {:application, {:page, _}}
  end

  test "mouse drag selects across rows while touch drag pans the enclosing port" do
    {_, r} = mount("AB\nCD\nEF")
    Headless.pixels()
    assert :ok == Headless.button(r, :press, 0, 2)
    assert :ok == Headless.move(r, 9, 38)
    assert :ok == Headless.button(r, :release, 9, 38)
    commit(r, "x")
    assert_receive {:application, {:edited, "xF"}}
    refute_received {:application, {:page, _}}

    for {phase, y} <- [down: 14, move: -6, up: -6],
        do: assert(:ok == Headless.contact(r, :touch, phase, 8, y))

    assert_receive {:application, {:page, %{y: y}}} when y > 0
    refute_received {:application, {:edited, _}}
  end
end
