defmodule EmergeSkia.FocusedKeysTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp key(r, k, action \\ :press, mods \\ []),
    do: assert(:ok == EmergeSkia.send_input(r, {:key, {k, action, mods}}))

  defp text_commit(r, text, mods \\ []),
    do: assert(:ok == EmergeSkia.send_input(r, {:text_commit, {text, mods}}))

  defp field(attrs, value),
    do:
      Input.text(
        [width(fill()), height(px(30)), Font.color(:black), Background.color(:white) | attrs],
        value
      )

  test "canonical remote keys reach the raw observer and focused bindings" do
    remote_keys = [:ok, :exit, :back, :play_cd, :forward]

    {_, r} =
      Headless.mount(
        {128, 30},
        fn ->
          bindings =
            for k <- remote_keys,
                binding <- [
                  Event.on_key_down(k, {:down, k}),
                  Event.on_key_press(k, {:pressed, k})
                ],
                do: binding

          field(
            [focus_on_mount(), Event.on_focus(:ready), Event.on_change(:edited) | bindings],
            ""
          )
        end,
        [:key, :text]
      )

    assert_receive {:application, :ready}

    for k <- remote_keys do
      key(r, k)
      assert_receive {:raw, {:key, {^k, :press, []}}}
      assert_receive {:application, {:down, ^k}}
      key(r, k, :release)
      assert_receive {:raw, {:key, {^k, :release, []}}}
      assert_receive {:application, {:pressed, ^k}}
    end

    refute_received {:raw, _}
    refute_received {:application, _}
  end

  test "only the focused owner receives a key; repeat, release modifiers and bare button activation" do
    target = self()
    m = [key: :digit_1, mods: [:ctrl], match: :all]

    {_, r} =
      Headless.mount({128, 60}, fn ->
        column([], [
          el(
            [
              width(fill()),
              height(px(30)),
              Event.on_key_down(m, :down),
              Event.on_key_up(m, :up),
              Event.on_key_press(m, :completed),
              Event.on_key_press(:space, :space)
            ],
            none()
          ),
          Input.button(
            [
              width(fill()),
              height(px(30)),
              Event.on_press(:activate),
              Event.on_key_down(m, {target, :external})
            ],
            text("OK")
          )
        ])
      end)

    Headless.pixels()
    key(r, :tab)
    key(r, :digit_1, :release, [:ctrl])
    assert_receive {:application, :up}
    refute_received {:application, :completed}

    for _ <- 1..2 do
      key(r, :digit_1, :press, [:ctrl, :shift])
      assert_receive {:application, :down}
    end

    key(r, :digit_1, :release, [:ctrl, :alt])
    assert_receive {:application, first}
    assert first == :up
    assert_receive {:application, :completed}
    key(r, :digit_1, :press, [:ctrl])
    assert_receive {:application, :down}
    key(r, :digit_1, :release, [])
    key(r, :space, :press, [:shift])
    key(r, :space, :release)
    key(r, :digit_1, :press, [])
    key(r, :space)
    key(r, :tab)
    key(r, :space, :release)
    key(r, :digit_1, :press, [:ctrl])
    assert_receive :external
    key(r, :enter)
    key(r, :enter, :release)
    assert_receive {:application, :activate}
    key(r, :tab)
    key(r, :space, :release)
    # Barrier: this release's normal up route follows all the negative cases.
    key(r, :digit_1, :release, [:ctrl])
    assert_receive {:application, last}
    assert last == :up
    refute_received {:application, _}
    refute_received {:raw, _}
  end

  test "matching down suppresses its own text or command, not the next unrelated commit" do
    {_, r} =
      Headless.mount({128, 30}, fn ->
        field(
          [
            Event.on_key_down(:a, :a),
            Event.on_key_down([key: :equal, mods: [:shift]], :plus),
            Event.on_key_down(:backspace, :keep),
            Event.on_change(:edited),
            Event.on_key_press(:b, :done)
          ],
          "Z"
        )
      end)

    blank = Headless.pixels()
    key(r, :tab)
    focused = Headless.pixels_matching(&(&1 != blank))

    for _ <- 1..2 do
      key(r, :a)
      assert_receive {:application, :a}
    end

    text_commit(r, "a")
    text_commit(r, "a")
    key(r, :a, :release)
    key(r, :equal, :press, [:shift])
    text_commit(r, "+", [:shift])
    assert_receive {:application, :plus}
    key(r, :backspace)
    assert_receive {:application, :keep}
    key(r, :a)
    assert_receive {:application, :a}
    text_commit(r, "猫")
    assert_receive {:application, {:edited, "Z猫"}}
    Headless.pixels_matching(&(&1 != focused && &1 != blank))
    key(r, :b)
    text_commit(r, "b")
    key(r, :b, :release)
    assert_receive {:application, {:edited, "Z猫b"}}
    assert_receive {:application, :done}
    refute_received {:application, _}
  end

  test "an exact slot and a subset slot are tried in declaration order; release can track two keys" do
    all = [key: :a, match: :all]

    {_, r} =
      Headless.mount({120, 30}, fn ->
        field(
          [
            Event.on_key_down(:a, :exact),
            Event.on_key_down(all, :all),
            Event.on_key_press(all, :all_up),
            Event.on_key_press(:a, :exact_up),
            Event.on_key_press(:b, :b_up)
          ],
          ""
        )
      end)

    Headless.pixels()
    key(r, :tab)
    key(r, :a)
    assert_receive {:application, :exact}
    key(r, :b)
    key(r, :a, :release)
    key(r, :b, :release)
    assert_receive {:application, :exact_up}
    assert_receive {:application, :b_up}
    key(r, :a, :press, [:shift])
    key(r, :a, :release, [:shift])
    assert_receive {:application, :all}
    assert_receive {:application, :all_up}
    refute_received {:application, _}
  end

  test "a bound port handles a movable arrow first, then its edge binding" do
    {_, r} =
      Headless.mount({80, 30}, fn ->
        el(
          [
            width(fill()),
            height(fill()),
            scrollbar_y(),
            Event.on_scroll(:port),
            Event.on_key_down(:arrow_down, :edge),
            Event.on_key_down(:tab, :trapped)
          ],
          el([width(fill()), height(px(31))], none())
        )
      end)

    Headless.pixels()
    key(r, :tab)
    key(r, :arrow_down)
    assert_receive {:application, {:port, %{y: 1.0}}}
    key(r, :arrow_down)
    assert_receive {:application, :edge}
    key(r, :tab)
    key(r, :arrow_down)
    assert_receive {:application, :edge}
    refute_received {:application, _}
  end

  test "repeats with different modifiers complete distinct armed slots in down order" do
    {_, r} =
      Headless.mount({120, 30}, fn ->
        field(
          [
            Event.on_key_press([key: :p, mods: [:ctrl], match: :all], :first),
            Event.on_key_press([key: :p, mods: [:shift], match: :all], :second)
          ],
          ""
        )
      end)

    Headless.pixels()
    key(r, :tab)
    key(r, :p, :press, [:ctrl])
    key(r, :p, :press, [:shift])
    key(r, :p, :press, [:ctrl])
    key(r, :p, :release, [:ctrl, :shift])
    assert_receive {:application, x}
    assert x == :first
    assert_receive {:application, :second}
    refute_received {:application, _}
  end

  test "unbinding an intercepted key before its commit doesn't rewrite the installed reset" do
    {v, r} =
      Headless.mount({128, 30}, fn ->
        field([key(:query), Event.on_key_down(:a, :reset), Event.on_change(:edited)], "x")
      end)

    Headless.pixels()
    key(r, :tab)
    key(r, :a)
    assert_receive {:application, :reset}

    send(
      v,
      {:scene,
       fn ->
         Input.text(
           [
             key(:query),
             width(fill()),
             height(fill()),
             Background.color(:blue),
             Event.on_change(:edited)
           ],
           "Z"
         )
       end}
    )

    Headless.pixels_matching(&(binary_part(&1, 120 * 4, 4) == <<0, 0, 255, 255>>))
    text_commit(r, "a")
    key(r, :a, :release)
    text_commit(r, "!")
    assert_receive {:application, {:edited, "Z!"}}
    refute_received {:application, _}
  end

  test "blur clears held completions and commit suppression without requiring a new declaration" do
    {_, r} =
      Headless.mount({128, 30}, fn ->
        field(
          [
            Event.on_key_down(:a, :down),
            Event.on_key_press(:a, :completed),
            Event.on_change(:edited)
          ],
          ""
        )
      end)

    Headless.pixels()
    key(r, :tab)
    key(r, :a)
    assert_receive {:application, :down}
    for f <- [false, true], do: assert(:ok == EmergeSkia.send_input(r, {:focus, f}))
    key(r, :tab)
    text_commit(r, "a")
    key(r, :a, :release)
    assert_receive {:application, {:edited, "a"}}
    refute_received {:application, _}
  end
end
