defmodule EmergeSkia.VirtualKeysTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp keyboard(kind, keys, id \\ :field) do
    editor =
      apply(Input, kind, [
        [
          key(id),
          width(fill()),
          height(px(32)),
          focus_on_mount(),
          Event.on_focus(:focus),
          Event.on_blur(:blur),
          Event.on_change(:edit),
          Event.on_key_down(:a, :blocked),
          Event.on_key_press(:a, :done)
        ],
        ""
      ])

    column([], [
      editor,
      row(
        [key(:keyboard)],
        Enum.map(keys, fn {id, spec} ->
          el(
            [
              key(id),
              width(px(32)),
              height(px(32)),
              Background.color(:blue),
              Interactive.mouse_down([Background.color(:red)]),
              Event.virtual_key(spec)
            ],
            none()
          )
        end)
      )
    ])
  end

  defp touch(r, id, phase, x),
    do: assert(:ok == EmergeSkia.send_input(r, {:touch, {id, phase, {x, 40}}}))

  defp mouse_tap(r, x), do: Enum.each([:press, :release], &Headless.button(r, &1, x, 40))
  defp key_pixel(p, x), do: binary_part(p, 4 * (40 * 128 + x), 4)

  test "a virtual key takes a tap only when exposed by its port" do
    {_, r} =
      Headless.mount(
        {128, 180},
        fn ->
          column([], [
            Input.text(
              [
                width(fill()),
                height(px(32)),
                focus_on_mount(),
                Event.on_focus(:focus),
                Event.on_blur(:blur),
                Event.on_change(:edit)
              ],
              ""
            ),
            column([width(px(120)), height(px(60)), scrollbar_y(), Event.on_scroll(:port)], [
              el([width(fill()), height(px(100))], none()),
              el(
                [
                  width(fill()),
                  height(px(40)),
                  Background.color(:blue),
                  Interactive.mouse_down([Background.color(:red)]),
                  Event.virtual_key(tap: {:text, "a"})
                ],
                none()
              ),
              el([width(fill()), height(px(40))], none())
            ])
          ])
        end,
        [:text]
      )

    first = Headless.pixels()
    assert_receive {:application, :focus}
    assert key_pixel(first, 10) == <<0, 0, 0, 0>>

    outside = fn ->
      # y=142 is inside the unscrolled key but outside the stationary port.
      for phase <- [:press, :release], do: assert(:ok == Headless.button(r, phase, 10, 142))
      assert_receive {:application, :blur}
      assert :ok = EmergeSkia.send_input(r, {:key, {:tab, :press, []}})
      assert_receive {:application, :focus}
      refute_received {:raw, {:text_commit, _}}
      refute_received {:application, _}
    end

    outside.()

    scroll = fn dy, target, ink ->
      assert :ok = EmergeSkia.send_input(r, {:pointer_scroll, {{0, dy}, {10, 40}}})
      assert_receive {:application, {:port, %{y: y}}}
      assert_in_delta y, target, 1.0e-12
      Headless.pixels_matching(&(key_pixel(&1, 10) == ink))
    end

    blue = <<0, 0, 255, 255>>
    scroll.(-100, 100 / 120, blue)
    :ok = Headless.button(r, :press, 10, 40)
    Headless.pixels_matching(&(key_pixel(&1, 10) == <<255, 0, 0, 255>>))
    :ok = Headless.button(r, :release, 10, 40)
    assert_receive {:raw, {:text_commit, {"a", []}}}
    assert_receive {:application, {:edit, "a"}}
    Headless.pixels_matching(&(key_pixel(&1, 10) == blue))
    refute_received {:application, _}
    scroll.(100, 0.0, <<0, 0, 0, 0>>)
    outside.()
    assert :ok = EmergeSkia.send_input(r, {:text_commit, {"!", []}})
    assert_receive {:application, {:edit, "a!"}}
    refute_receive {:application, _}, 30
  end

  for kind <- [:text, :multiline] do
    @kind kind
    test "soft key sequences preserve #{@kind} focus and distinguish physical and synthetic edges" do
      keys = [
        text: [tap: {:text, "a"}],
        erase: [tap: {:key, :backspace, []}],
        combo: [tap: {:text_and_key, "猫", :b, []}],
        blocked: [tap: {:text_and_key, "other", :a, []}]
      ]

      {_, r} = Headless.mount({128, 64}, fn -> keyboard(@kind, keys) end, [:key, :text])
      Headless.pixels()
      assert_receive {:application, :focus}
      physical = fn action -> assert :ok == EmergeSkia.send_input(r, {:key, {:a, action, []}}) end
      physical.(:press)
      assert_receive {:raw, {:key, {:a, :press, []}}}
      assert_receive {:application, :blocked}
      # Text-only tap isn't the text commit corresponding to the held physical A.
      mouse_tap(r, 5)
      assert_receive {:raw, {:text_commit, {"a", []}}}
      assert_receive {:application, {:edit, "a"}}
      mouse_tap(r, 37)
      assert_receive {:application, {:edit, ""}}

      for action <- [:press, :release],
          do: assert_receive({:raw, {:key, {:backspace, ^action, []}}})

      mouse_tap(r, 69)

      for event <- [
            {:key, {:b, :press, []}},
            {:text_commit, {"猫", []}},
            {:key, {:b, :release, []}}
          ] do
        assert_receive {:raw, next}
        assert event == next
      end

      assert_receive {:application, {:edit, "猫"}}
      mouse_tap(r, 101)
      assert_receive {:application, :blocked}
      assert_receive {:application, :done}
      :ok = EmergeSkia.send_input(r, {:text_commit, {"a", []}})
      physical.(:release)
      assert_receive {:application, :done}
      refute_receive {:application, _}
    end
  end

  test "contacts release independently, share pressed feedback and stay cancelled on slide off" do
    keys = [x: [tap: {:text, "x"}], y: [tap: {:text, "y"}]]
    {_, r} = Headless.mount({128, 64}, fn -> keyboard(:text, keys) end)
    Headless.pixels()
    assert_receive {:application, :focus}
    touch(r, 1, :down, 8)
    touch(r, 2, :down, 40)

    Headless.pixels_matching(
      &(key_pixel(&1, 8) == <<255, 0, 0, 255>> && key_pixel(&1, 40) == <<255, 0, 0, 255>>)
    )

    touch(r, 2, :up, 40)
    assert_receive {:application, {:edit, "y"}}
    :ok = Headless.button(r, :press, 8, 40)
    touch(r, 1, :up, 8)
    assert_receive {:application, {:edit, "yx"}}
    :ok = Headless.button(r, :release, 8, 40)
    assert_receive {:application, {:edit, "yxx"}}
    Headless.pixels_matching(&(key_pixel(&1, 8) == <<0, 0, 255, 255>>))
    touch(r, 3, :down, 8)
    touch(r, 3, :move, 40)
    touch(r, 3, :move, 8)
    touch(r, 3, :up, 8)
    touch(r, 4, :down, 40)
    touch(r, 4, :cancel, 40)
    touch(r, 4, :up, 40)
    refute_receive {:application, _}
  end

  test "a field remount or window blur cancels held keys without transferring the tap" do
    keys = [key: [tap: {:text, "x"}]]
    {v, r} = Headless.mount({128, 64}, fn -> keyboard(:text, keys) end)
    Headless.pixels()
    assert_receive {:application, :focus}
    touch(r, 1, :down, 8)
    send(v, {:scene, fn -> keyboard(:text, keys, :replacement) end})
    assert_receive {:application, :focus}
    touch(r, 1, :up, 8)
    touch(r, 1, :down, 8)
    :ok = EmergeSkia.send_input(r, {:focus, false})
    assert_receive {:application, :blur}
    touch(r, 1, :up, 8)
    refute_receive {:application, {:edit, _}}
  end

  test "excess contacts are refused without cancelling an admitted key" do
    {_, r} = Headless.mount({128, 64}, fn -> keyboard(:text, x: [tap: {:text, "x"}]) end)
    Headless.pixels()
    assert_receive {:application, :focus}
    for id <- 1..16, do: touch(r, id, :down, 8)
    assert {:error, _} = EmergeSkia.send_input(r, {:touch, {17, :down, {8, 40}}})
    touch(r, 17, :up, 8)
    touch(r, 1, :up, 8)
    assert_receive {:application, {:edit, "x"}}
    for id <- 2..16, do: touch(r, id, :cancel, 8)
    refute_receive {:application, _}
  end

  test "hold event has no payload; repeat stops on release without a final tap" do
    keys = [
      event: [tap: {:text, "!"}, hold: {:event, {self(), :held}}, hold_ms: 10],
      repeat: [tap: {:text, "x"}, hold: :repeat, hold_ms: 10, repeat_ms: 100]
    ]

    {_, r} = Headless.mount({128, 64}, fn -> keyboard(:multiline, keys) end)
    Headless.pixels()
    assert_receive {:application, :focus}
    touch(r, 1, :down, 8)
    touch(r, 2, :down, 40)
    assert_receive :held, 1000
    assert_receive {:application, {:edit, "x"}}, 1000
    touch(r, 1, :up, 8)
    assert_receive {:application, {:edit, "xx"}}, 1000
    touch(r, 2, :up, 40)
    refute_receive {:application, _}, 140
  end
end
