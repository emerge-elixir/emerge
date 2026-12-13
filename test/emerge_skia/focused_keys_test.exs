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

  defp next_event(expected) do
    assert_receive {:application, event}
    assert event == expected
  end

  test "Ctrl, Alt and Meta block default Enter even with Shift on buttons and multiline fields" do
    {_, r} =
      Headless.mount({128, 96}, fn ->
        column([], [
          Input.button(
            [width(fill()), height(px(24)), Event.on_press(:activate), Event.on_focus(:button)],
            none()
          ),
          Input.multiline(
            [width(fill()), height(px(72)), Event.on_focus(:field), Event.on_change(:edit)],
            "A"
          )
        ])
      end)

    Headless.pixels()

    for target <- [:button, :field] do
      key(r, :tab)
      next_event(target)

      for shift <- [[], [:shift]],
          ctrl <- [[], [:ctrl]],
          alt <- [[], [:alt]],
          meta <- [[], [:meta]],
          ctrl ++ alt ++ meta != [],
          phase <- [:press, :release] do
        key(r, :enter, phase, shift ++ ctrl ++ alt ++ meta)
      end

      key(r, :enter)
      next_event(if(target == :button, do: :activate, else: {:edit, "A\n"}))
      key(r, :enter, :release)
    end

    key(r, :enter, :press, [:shift])
    next_event({:edit, "A\n\n"})
    key(r, :enter, :release, [:shift])
    key(r, :tab)
    next_event(:button)
    key(r, :enter, :press, [:shift])
    next_event(:activate)
    key(r, :enter, :release, [:shift])
    key(r, :tab)
    next_event(:field)
    refute_received {:application, _}
  end

  test "Shift+Enter activates only when no installed button shortcut matches" do
    scene = fn mode, red ->
      fn ->
        shifted = [key: :enter, mods: [:shift]]

        shortcut =
          case mode do
            :down -> Event.on_key_down(shifted, :down)
            :up -> Event.on_key_up(shifted, :up)
            :complete -> Event.on_key_press(shifted, :complete)
            :subset -> Event.on_key_down([key: :enter, match: :all], :subset)
            :plain -> Event.on_key_down(:enter, :plain)
          end

        Input.button(
          [
            width(fill()),
            height(fill()),
            Background.color(color_rgb(red, 0, 0)),
            Event.on_press(:activate),
            Event.on_key_down(:space, :barrier),
            shortcut
          ],
          none()
        )
      end
    end

    {pid, r} = Headless.mount({64, 24}, scene.(:plain, 0))
    Headless.pixels()
    key(r, :tab)

    # Space separates down handlers from release-only shortcuts.
    cases = [
      down: [:down, :barrier],
      up: [:barrier, :up],
      complete: [:barrier, :complete],
      subset: [:subset, :barrier],
      plain: [:activate, :barrier]
    ]

    for {{mode, expected}, red} <- Enum.with_index(cases, 1) do
      send(pid, {:scene, scene.(mode, red)})
      Headless.pixels_matching(&match?(<<^red, 0, 0, 255, _::binary>>, &1))
      key(r, :enter)
      next_event(:activate)
      key(r, :enter, :release)

      key(r, :enter, :press, [:shift])
      key(r, :space)
      key(r, :space, :release)
      key(r, :enter, :release, [:shift])

      Enum.each(expected, &next_event/1)
    end

    refute_receive {:application, _}, 30
  end

  test "window focus loss clears a held button and keyboard completion exactly once" do
    {_, r} =
      Headless.mount({56, 24}, fn ->
        Input.button(
          [
            width(fill()),
            height(fill()),
            Background.color(:red),
            Interactive.focused([Background.color(:green)]),
            Interactive.mouse_down([Background.color(:blue)]),
            Event.on_focus(:focused),
            Event.on_blur(:blurred),
            Event.on_press(:activate),
            Event.on_key_down(:space, :down),
            Event.on_key_press(:space, :complete)
          ],
          none()
        )
      end)

    window = fn focused -> assert :ok = EmergeSkia.send_input(r, {:focus, focused}) end
    idle = Headless.pixels()
    assert <<255, 0, 0, 255, _::binary>> = idle
    for f <- [true, false, false, true], do: window.(f)
    key(r, :tab)
    next_event(:focused)
    focused = Headless.pixels()
    assert <<0, 255, 0, 255, _::binary>> = focused
    window.(true)
    key(r, :space)
    next_event(:down)
    :ok = Headless.button(r, :press, 10, 10)
    assert <<0, 0, 255, 255, _::binary>> = Headless.pixels()
    window.(false)
    next_event(:blurred)
    assert Headless.pixels_matching(&(&1 == idle)) == idle
    window.(false)
    key(r, :tab)
    key(r, :enter)
    window.(true)
    window.(true)
    :ok = Headless.button(r, :release, 10, 10)
    key(r, :enter)
    key(r, :tab)
    next_event(:focused)
    assert Headless.pixels() == focused
    key(r, :space, :release)
    key(r, :space)
    key(r, :space, :release)
    next_event(:down)
    next_event(:complete)
    :ok = Headless.button(r, :press, 10, 10)
    :ok = Headless.button(r, :release, 10, 10)
    next_event(:activate)
    refute_receive {:application, _}
  end

  test "exact Space down and completion share a press; up runs first on release" do
    {_, r} =
      Headless.mount({96, 24}, fn ->
        row(
          [],
          for id <- [:a, :b] do
            el(
              [
                width(px(48)),
                height(px(24)),
                Event.on_focus({:focus, id}),
                Event.on_key_down(:space, {:down, id}),
                Event.on_key_up(:space, {:up, id}),
                Event.on_key_press(:space, {:complete, id})
              ],
              none()
            )
          end
        )
      end)

    Headless.pixels()
    key(r, :tab)
    next_event({:focus, :a})
    key(r, :space, :release)
    next_event({:up, :a})

    for _ <- 1..2 do
      key(r, :space)
      next_event({:down, :a})
    end

    refute_receive {:application, _}, 30
    key(r, :space, :release)
    next_event({:up, :a})
    next_event({:complete, :a})
    key(r, :space)
    key(r, :tab)
    key(r, :space, :release)
    key(r, :space)
    key(r, :space, :release)

    for event <- [down: :a, focus: :b, up: :b, down: :b, up: :b, complete: :b],
        do: next_event(event)

    refute_receive {:application, _}, 30
  end

  for {mods, order} <- [{[], [0, 1, 2, 0]}, {[:shift], [2, 1, 0, 2]}] do
    @mods mods
    @order order
    test "Tab from no focus wraps in declaration order with #{inspect(mods)}" do
      {_, r} =
        Headless.mount({96, 24}, fn ->
          row(
            [],
            for id <- 0..2 do
              el(
                [
                  width(px(32)),
                  height(px(24)),
                  Background.color(:red),
                  Interactive.focused([Background.color(:green)]),
                  Event.on_focus({:focus, id}),
                  Event.on_blur({:blur, id})
                ],
                none()
              )
            end
          )
        end)

      plain = Headless.pixels()
      assert plain == :binary.copy(<<255, 0, 0, 255>>, 96 * 24)

      Enum.reduce(@order, nil, fn id, previous ->
        for ctrl <- [[], [:ctrl]],
            alt <- [[], [:alt]],
            meta <- [[], [:meta]],
            blocked = ctrl ++ alt ++ meta,
            blocked != [],
            phase <- [:press, :release] do
          key(r, :tab, phase, @mods ++ blocked)
        end

        key(r, :tab, :press, @mods)
        key(r, :tab, :release, @mods)
        if previous != nil, do: next_event({:blur, previous})
        next_event({:focus, id})
        pixels = Headless.pixels()

        for i <- 0..2 do
          expected = if i == id, do: <<0, 255, 0, 255>>, else: <<255, 0, 0, 255>>
          assert binary_part(pixels, 4 * (32 * i + 16), 4) == expected
        end

        id
      end)

      refute_receive {:application, _}, 30
      refute_received {:emerge_skia_frame, _}
    end
  end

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
