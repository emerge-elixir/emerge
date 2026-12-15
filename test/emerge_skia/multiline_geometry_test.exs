defmodule EmergeSkia.MultilineGeometryTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  @size {128, 120}
  defp form(value, w, opts \\ []) do
    fn ->
      column([width(px(w)), Font.family(:monospace), Font.size(14)], [
        Input.multiline(
          [
            key(:memo),
            width(fill()),
            padding(2),
            Background.color(:white),
            Font.color(:black) | opts
          ],
          value
        ),
        el([key(:marker), width(fill()), height(px(3)), Background.color(:red)], none())
      ])
    end
  end

  defp cold(scene) do
    Headless.mount(@size, scene)
    Headless.pixels()
  end

  defp marker(p),
    do: Enum.find(0..119, fn y -> binary_part(p, y * 128 * 4, 4) == <<255, 0, 0, 255>> end)

  defp commit(r, s), do: assert(:ok == EmergeSkia.send_input(r, {:text_commit, {s, []}}))
  defp tab(r), do: assert(:ok == EmergeSkia.send_input(r, {:key, {:tab, :press, []}}))
  defp blur(r), do: assert(:ok == EmergeSkia.send_input(r, {:focus, false}))

  defp fields(first, n, opts) do
    fn ->
      column(
        [width(fill()), height(fill()), scrollbar_y()],
        for i <- first..(first + n - 1) do
          Input.multiline(
            [key(i), width(fill()), height(px(24)), Event.on_change({:edited, i}) | opts],
            "a"
          )
        end
      )
    end
  end

  test "eight multiline fields mount together and the last field accepts input" do
    build = fields(1, 8, [])

    expected =
      EmergeSkia.TreeRenderer.render_to_pixels(
        build.(),
        [otp_app: :emerge, width: 80, height: 48],
        5000
      )

    {_, r} = Headless.mount({80, 48}, build)
    assert Headless.pixels() == expected
    for _ <- 1..8, do: tab(r)
    commit(r, "b")
    assert_receive {:application, {:edited, 8, "ab"}}
  end

  test "a scrolling form can replace four fading multiline editors with four new keys" do
    exit = Animation.animate_exit([[Transform.alpha(1)], [Transform.alpha(0)]], 240, :linear)
    first = fields(1, 4, [Background.color(:red), exit])
    next = fields(5, 4, [Background.color(:blue), exit])
    {pid, r} = Headless.mount({80, 48}, first)
    assert binary_part(Headless.pixels(), 160, 4) == <<255, 0, 0, 255>>
    send(pid, {:scene, next})
    Headless.pixels_matching(&(binary_part(&1, 160, 4) == <<0, 0, 255, 255>>))
    tab(r)
    commit(r, "c")
    assert_receive {:application, {:edited, 5, "ac"}}
  end

  test "empty, consecutive and trailing LF each own a line, and only automatic height grows" do
    one = cold(form("", 80)) |> marker()
    two = cold(form("\n", 80)) |> marker()
    three = cold(form("x\n\n", 80)) |> marker()
    assert one > 14
    assert two > one + 13
    assert abs(three - two - (two - one)) <= 1
    assert marker(cold(form("ab\ncd\nef", 80, [height(px(24))]))) == 24
  end

  test "wrap and padding place the same aligned ink and decorations as explicit breaks" do
    opts = [Font.align_right(), Font.underline(), Font.strike()]
    hard = cold(form("a \naaa \naa", 39, opts))
    soft = cold(form("a aaa aa", 39, opts))
    assert soft == hard
    assert cold(form("a aaa aa", 39, [height(content()) | opts])) == soft
    assert marker(soft) > 46
  end

  test "native edit, late echo and width-only patch match the cold final pixels" do
    text = "a aaa aa\n"
    narrow = cold(form(text, 39))
    wide = cold(form(text, 110))
    assert marker(narrow) > marker(wide)
    {v, r} = Headless.mount(@size, form("a", 39, [Event.on_change(:edited)]))
    Headless.pixels()
    tab(r)
    commit(r, " aaa")
    assert_receive {:edited, "a aaa"}
    commit(r, " aa\n")
    assert_receive {:edited, ^text}
    blur(r)
    Headless.pixels_matching(&(&1 == narrow))
    send(v, {:scene, form("a aaa", 110, [Event.on_change(:edited)])})
    Headless.pixels_matching(&(&1 == wide))
    refute_received {:edited, _}
  end

  test "a focused editor keeps its prediction and scalar cursor through delayed and matching echoes" do
    build = fn value, ink ->
      fn ->
        el(
          [width(fill()), height(fill()), Background.color(ink)],
          form(value, 39, [Event.on_change(:edited)]).()
        )
      end
    end

    {pid, r} = Headless.mount(@size, build.("a", :black))
    Headless.pixels()
    tab(r)
    commit(r, " é")
    assert_receive {:application, {:edited, "a é"}}
    commit(r, "aa aa\n")
    assert_receive {:application, {:edited, "a éaa aa\n"}}
    prediction = Headless.pixels_matching(&(marker(&1) in 61..119))

    for {value, ink, expected} <- [
          {"a é", :red, <<255, 0, 0, 255>>},
          {"a éaa aa\n", :blue, <<0, 0, 255, 255>>}
        ] do
      send(pid, {:scene, build.(value, ink)})
      echoed = Headless.pixels_matching(&(binary_part(&1, 120 * 4, 4) == expected))
      assert marker(echoed) == marker(prediction)
    end

    assert :ok = EmergeSkia.send_input(r, {:key, {:arrow_left, :press, []}})
    commit(r, "!")
    assert_receive {:application, {:edited, "a éaa aa!\n"}}
    refute_receive {:application, {:edited, _}}, 40
  end

  test "second-row picks, highlight and caret use the wrapped scalar range" do
    {_, r} = Headless.mount(@size, form("a aaa aa", 39, [Event.on_change(:edited)]))
    blank = Headless.pixels()
    second = 2 + round((marker(blank) - 4) / 3)
    for phase <- [:press, :release], do: Headless.button(r, phase, 11, second + 3)
    pixel = fn p, x -> binary_part(p, 4 * ((second + 1) * 128 + x), 4) end
    # Focus and the pointer-selected caret may land in separate frames.
    Headless.pixels_matching(&(pixel.(&1, 10) != pixel.(blank, 10)))
    assert :ok = EmergeSkia.send_input(r, {:key, {:arrow_right, :press, [:shift]}})

    Headless.pixels_matching(fn p ->
      <<red, green, blue, 255>> = pixel.(p, 15)
      red < green && green < blue
    end)

    refute_received {:edited, _}
    commit(r, "猫\r\n!")
    assert_receive {:edited, "a a猫\n!a aa"}
  end

  test "equal multiline fields keep independent predictions through a reset and blur" do
    pair = fn first, color ->
      fn ->
        column(
          [],
          for {k, s} <- [left: first, right: "x\n"] do
            Input.multiline(
              [
                key(k),
                width(px(80)),
                height(px(48)),
                Background.color(color),
                Event.on_change(k)
              ],
              s
            )
          end
        )
      end
    end

    {v, r} = Headless.mount(@size, pair.("x\n", :white))
    Headless.pixels()
    tab(r)
    commit(r, "L")
    assert_receive {:application, {:left, "x\nL"}}
    tab(r)
    commit(r, "R")
    assert_receive {:application, {:right, "x\nR"}}
    send(v, {:scene, pair.("Z\n", :blue)})
    Headless.pixels_matching(&(binary_part(&1, 4 * 79, 4) == <<0, 0, 255, 255>>))
    tab(r)
    commit(r, "!")
    assert_receive {:application, {:left, "Z\n!"}}
    blur(r)
    commit(r, "ignored")
    refute_received {:application, _}
  end

  test "editing a fixed-height field clips later lines without moving its sibling" do
    opts = [height(px(25))]
    reference = cold(form("ab\n猫\nz", 50, opts))
    {_, r} = Headless.mount(@size, form("", 50, opts))
    initial = Headless.pixels()
    assert marker(initial) == 25
    tab(r)
    commit(r, "ab\n猫\nz")
    blur(r)
    Headless.pixels_matching(&(&1 == reference))
    assert marker(reference) == 25
    refute_received {:edited, _}
  end
end
