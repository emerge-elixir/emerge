defmodule EmergeSkia.MouseListenersTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp pad(id, attrs \\ []) do
    el(
      [
        key(id),
        width(px(32)),
        height(px(32)),
        Event.on_mouse_down({:down, id}),
        Event.on_mouse_up({:up, id}),
        Event.on_mouse_move({:move, id}),
        Event.on_mouse_enter({:enter, id}),
        Event.on_mouse_leave({:leave, id}),
        Event.on_click({:click, id}) | attrs
      ],
      none()
    )
  end

  test "release targets B, not pressed A; window leave uses the last position" do
    {_, r} = Headless.mount({64, 32}, fn -> row([], [pad(:a), pad(:b)]) end)
    Headless.pixels()
    :ok = Headless.move(r, 18, 5)
    assert_receive {:application, {:move, :a, %{x: 18.0, y: 5.0}}}
    assert_receive {:application, {:enter, :a, _}}
    :ok = Headless.button(r, :press, 18, 5)
    assert_receive {:application, {:down, :a, _}}
    :ok = Headless.button(r, :release, 43.5, 6)

    for expected <- [
          {:leave, :a, %{x: 43.5, y: 6.0}},
          {:up, :b, %{x: 11.5, y: 6.0}},
          {:enter, :b, %{x: 11.5, y: 6.0}}
        ] do
      assert_receive {:application, event}
      assert event == expected
    end

    :ok = EmergeSkia.send_input(r, {:pointer_enter, false})
    assert_receive {:application, {:leave, :b, %{x: 11.5, y: 6.0}}}
    refute_receive {:application, _}
  end

  test "a layout moving under a stationary pointer uses the departing frame for leave" do
    build = fn dx -> fn -> row([], [pad(:a), pad(:b, [Transform.move_x(dx)])]) end end
    {v, r} = Headless.mount({64, 32}, build.(-16))
    Headless.pixels()
    :ok = Headless.move(r, 24.5, 6)
    assert_receive {:application, {:move, :b, %{x: 8.5, y: 6.0}}}
    assert_receive {:application, {:enter, :b, _}}
    send(v, {:scene, build.(0)})
    Headless.pixels()
    assert_receive {:application, {:leave, :b, %{x: 8.5, y: 6.0}}}
    assert_receive {:application, {:enter, :a, %{x: 24.5, y: 6.0}}}
    :ok = EmergeSkia.send_input(r, {:pointer_enter, false})
    assert_receive {:application, {:leave, :a, _}}
    send(v, {:scene, build.(-16)})
    Headless.pixels()
    refute_receive {:application, _}
  end

  test "slider capture edits outside the slider without capturing an editor's mouse up" do
    {_, r} =
      Headless.mount({96, 32}, fn ->
        thumb = el([width(px(16)), height(px(16)), Event.on_mouse_move(:thumb_move)], none())

        row([], [
          Input.slider(
            [
              width(px(64)),
              height(px(32)),
              Slider.config(max: 100, step: 5, thumb: thumb),
              Event.on_mouse_down(:down),
              Event.on_change(:volume),
              Event.on_click(:bad)
            ],
            0
          ),
          Input.text([width(px(32)), height(px(32)), Event.on_mouse_up(:editor_up)], "")
        ])
      end)

    Headless.pixels()
    :ok = Headless.button(r, :press, 14, 16)
    assert_receive {:application, {:down, %{x: 14.0, y: 16.0}}}
    assert_receive {:application, {:volume, 15.0}}
    :ok = Headless.move(r, 80, 16)
    assert_receive {:application, {:volume, 100.0}}
    :ok = Headless.button(r, :release, 80, 16)
    assert_receive {:application, {:editor_up, %{x: 16.0, y: 16.0}}}
    :ok = Headless.contact(r, :touch, :down, 32, 16)
    assert_receive {:application, {:volume, 50.0}}
    :ok = Headless.contact(r, :touch, :up, 80, 16)
    refute_receive {:application, _}
  end

  test "reverse paint priority, passive ink and an escaping Nearby barrier" do
    overlay = fn attrs ->
      el(
        [
          key(:b),
          Transform.move_x(-20),
          width(px(32)),
          height(px(32)),
          Background.color(:blue) | attrs
        ],
        none()
      )
    end

    {v, r} =
      Headless.mount({64, 32}, fn -> row([], [pad(:a), overlay.([Event.on_mouse_up(:front)])]) end)

    Headless.pixels()
    :ok = Headless.button(r, :release, 20, 4)
    assert_receive {:application, {:front, %{x: 8.0, y: 4.0}}}
    send(v, {:scene, fn -> row([], [pad(:a), overlay.([])]) end})
    Headless.pixels()
    :ok = Headless.button(r, :release, 20, 4)
    assert_receive {:application, {:up, :a, %{x: 20.0, y: 4.0}}}

    send(
      v,
      {:scene,
       fn ->
         el(
           [
             width(fill()),
             height(fill()),
             Nearby.in_front(el([width(fill()), height(fill())], none()))
           ],
           pad(:a)
         )
       end}
    )

    Headless.pixels()
    :ok = Headless.button(r, :release, 20, 4)
    refute_receive {:application, {:up, _, _}}
  end
end
