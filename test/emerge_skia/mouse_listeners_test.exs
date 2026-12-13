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

  defp next_event(expected) do
    assert_receive {:application, event}
    assert event == expected
  end

  for enter? <- [true, false] do
    @enter enter?
    test "a passive child does not split an event-only boundary (enter: #{@enter})" do
      {_, r} =
        Headless.mount({96, 48}, fn ->
          el(
            [
              width(px(64)),
              height(px(48)),
              padding(10),
              Event.on_mouse_leave(:out),
              if(@enter, do: Event.on_mouse_enter(:over))
            ],
            el([width(fill()), height(fill()), Background.color(:green)], none())
          )
        end)

      Headless.pixels()

      for _ <- 1..2 do
        :ok = Headless.move(r, 4, 24)
        if @enter, do: next_event({:over, %{x: 4.0, y: 24.0}})
        :ok = Headless.move(r, 22, 24)
        :ok = Headless.move(r, 62, 24)
        :ok = Headless.move(r, 80, 24)
        next_event({:out, %{x: 80.0, y: 24.0}})
        :ok = Headless.move(r, 90, 24)
        refute_receive {:application, _}, 30
        refute_received {:emerge_skia_frame, _}
      end
    end
  end

  test "a quarter-turned viewport root keeps its clipped menu above the page" do
    {_, r} =
      Headless.mount({480, 320}, fn ->
        menu =
          el(
            [width(px(40)), height(px(40)), Background.color(:red), Event.on_mouse_down(:menu)],
            none()
          )

        el(
          [
            width(fill()),
            height(fill()),
            rotate(90),
            clip_nearby(),
            Nearby.in_front(menu),
            Event.on_mouse_down(:page),
            Background.color(:blue)
          ],
          none()
        )
      end)

    pixels = Headless.pixels()

    for {x, y, name} <- [
          {460, 20, :menu},
          {440.5, 39.5, :menu},
          {439.5, 20, :page},
          {460, 40.5, :page}
        ] do
      ink = binary_part(pixels, (trunc(y) * 480 + trunc(x)) * 4, 4)
      assert ink == if(name == :menu, do: <<255, 0, 0, 255>>, else: <<0, 0, 255, 255>>)
      :ok = Headless.button(r, :press, x, y)
      next_event({name, %{x: y * 1.0, y: 480.0 - x}})
      :ok = Headless.button(r, :release, x, y)
    end

    refute_receive {:application, _}
  end

  for layer <- [:empty, :front, :child, :nested] do
    @layer layer
    test "front move and hover priority through #{@layer} geometry" do
      active = fn route ->
        [Event.on_mouse_move(route), Interactive.mouse_over([Background.color(:green)])]
      end

      panel = fn ->
        case @layer do
          :empty ->
            el([width(px(100)), height(px(40))], none())

          :front ->
            el([width(px(100)), height(px(40)) | active.(:panel)], none())

          :child ->
            el(
              [width(px(120)), height(px(60)), padding_xy(20, 10) | active.(:panel)],
              el([width(px(60)), height(px(20))], none())
            )

          :nested ->
            target = el([width(px(80)), height(px(20)) | active.(:target)], none())
            wrapper = el([width(px(100)), height(px(40)), padding_xy(10, 5)], target)

            el(
              [
                width(px(140)),
                height(px(70)),
                padding(10),
                Transform.move_x(20),
                Transform.move_y(10)
              ],
              wrapper
            )
        end
      end

      {_, r} =
        Headless.mount({180, 100}, fn ->
          el(
            [width(fill()), height(fill()), Nearby.in_front(panel.())],
            el(
              [
                width(fill()),
                height(fill()),
                Background.color(:red),
                Event.on_mouse_move(:paper)
              ],
              none()
            )
          )
        end)

      plain = Headless.pixels()

      {x, y, winner} =
        case @layer do
          :empty -> {50, 10, nil}
          :front -> {50, 10, {:panel, %{x: 50.0, y: 10.0}}}
          :child -> {30, 15, {:panel, %{x: 30.0, y: 15.0}}}
          :nested -> {50, 30, {:target, %{x: 10.0, y: 5.0}}}
        end

      for _ <- 1..2 do
        :ok = Headless.move(r, x, y)

        if winner do
          next_event(winner)
          pixels = Headless.pixels()
          assert binary_part(pixels, 4 * (180 * y + x), 4) == <<0, 255, 0, 255>>
        end

        :ok = Headless.move(r, 170, 10)
        next_event({:paper, %{x: 170.0, y: 10.0}})
        if winner, do: assert(Headless.pixels() == plain)
        refute_receive {:application, _}, 30
      end
    end
  end

  test "pressed ink clears independently of mouse-up, click and button activation" do
    scene = fn id ->
      fn ->
        Input.button(
          [
            key(id),
            width(px(40)),
            height(px(24)),
            Background.color(:red),
            Interactive.mouse_down([Background.color(:blue)]),
            Event.on_mouse_down({:down, id}),
            Event.on_mouse_up({:up, id}),
            Event.on_click({:click, id}),
            Event.on_press({:press, id})
          ],
          none()
        )
      end
    end

    {pid, r} = Headless.mount({64, 24}, scene.(:a))
    plain = Headless.pixels()

    down = fn id ->
      :ok = Headless.button(r, :press, 10, 5)
      next_event({:down, id, %{x: 10.0, y: 5.0}})
      assert <<0, 0, 255, 255, _::binary>> = Headless.pixels()
      refute_received {:application, _}
    end

    click = fn id ->
      down.(id)
      :ok = Headless.button(r, :release, 12, 6)
      at = %{x: 12.0, y: 6.0}
      next_event({:up, id, at})
      next_event({:click, id, at})
      next_event({:press, id})
      assert Headless.pixels() == plain
      refute_received {:application, _}
    end

    assert <<255, 0, 0, 255, _::binary>> = plain
    click.(:a)
    down.(:a)
    :ok = Headless.button(r, :release, 55, 5)
    assert Headless.pixels() == plain
    down.(:a)
    :ok = Headless.move(r, 55, 5)
    assert Headless.pixels() == plain
    :ok = Headless.button(r, :release, 55, 5)
    down.(:a)
    :ok = EmergeSkia.send_input(r, {:focus, false})
    assert Headless.pixels() == plain
    :ok = EmergeSkia.send_input(r, {:focus, true})
    down.(:a)
    send(pid, {:scene, scene.(:b)})
    assert Headless.pixels() == plain
    :ok = Headless.button(r, :release, 12, 6)
    next_event({:up, :b, %{x: 12.0, y: 6.0}})
    click.(:b)
    refute_receive {:application, _}
  end

  test "a listener-free down style and a press-only button both return to rest" do
    attrs = [
      width(px(24)),
      height(px(24)),
      Background.color(:red),
      Interactive.mouse_down([Background.color(:blue)])
    ]

    {_, r} =
      Headless.mount({48, 24}, fn ->
        row([], [el(attrs, none()), Input.button([Event.on_press(:ok) | attrs], none())])
      end)

    plain = Headless.pixels()

    for x <- [12, 36] do
      :ok = Headless.button(r, :press, x, 5)
      pixels = Headless.pixels()
      assert binary_part(pixels, x * 4, 4) == <<0, 0, 255, 255>>
      assert binary_part(pixels, (48 - x) * 4, 4) == <<255, 0, 0, 255>>
      refute_received {:application, _}
      :ok = Headless.button(r, :release, x, 5)
      assert Headless.pixels() == plain
      if x == 36, do: next_event(:ok)
      refute_receive {:application, _}, 30
    end
  end

  test "a horizontal pan suppresses activation but not the one targeted up" do
    {_, r} =
      Headless.mount({100, 40}, fn ->
        el(
          [
            width(px(100)),
            height(px(40)),
            scrollbar_x(),
            Event.on_scroll(:pan),
            Event.on_click(:click),
            Event.on_mouse_up(:up)
          ],
          el([width(px(130)), height(px(40)), Background.color(:blue)], none())
        )
      end)

    Headless.pixels()
    :ok = Headless.button(r, :press, 60, 10)
    :ok = Headless.move(r, 30, 10)
    next_event({:pan, %{x: 1.0, y: 0.0}})
    Headless.pixels()
    :ok = Headless.button(r, :release, 30, 10)
    at = %{x: 30.0, y: 10.0}
    next_event({:up, at})
    :ok = Headless.button(r, :press, 30, 10)
    :ok = Headless.button(r, :release, 30, 10)
    next_event({:up, at})
    next_event({:click, at})
    refute_receive {:application, _}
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

  test "rebinding leave isn't a crossing; displacement uses the newly installed handler" do
    build = fn route, dx, color ->
      fn ->
        el(
          [
            key(:button),
            width(px(40)),
            height(px(40)),
            Background.color(color),
            Transform.move_x(dx),
            Event.on_mouse_leave(route),
            Event.on_mouse_move(:move)
          ],
          none()
        )
      end
    end

    {v, r} = Headless.mount({80, 40}, build.(:original, 0, :red))
    Headless.pixels()
    :ok = Headless.move(r, 10, 10)
    assert_receive {:application, {:move, _}}
    send(v, {:scene, build.(:rebound, 0, :green)})
    Headless.pixels_matching(&(binary_part(&1, 0, 4) == <<0, 255, 0, 255>>))
    refute_receive {:application, _}
    send(v, {:scene, build.(:installed, 40, :blue)})
    assert_receive {:application, {:installed, %{x: 10.0, y: 10.0}}}
    refute_receive {:application, _}
  end

  for trigger <- [false, true] do
    @trigger trigger
    test "withdrawing leave under a stationary mouse (dropdown trigger: #{trigger})" do
      build = fn armed, color ->
        fn ->
          attrs =
            if @trigger,
              do: [
                Event.on_press(:toggle),
                Interactive.mouse_over([Font.color(:red)]),
                Nearby.below(if(armed, do: none(), else: pad(:menu)))
              ],
              else: []

          el(
            [
              key(:same),
              width(px(40)),
              height(px(40)),
              Background.color(color),
              if(armed, do: Event.on_mouse_leave(:close)) | attrs
            ],
            none()
          )
        end
      end

      {v, r} = Headless.mount({80, 80}, build.(true, :red))
      Headless.pixels()
      :ok = Headless.move(r, 10, 10)
      for phase <- [:press, :release], do: :ok = Headless.button(r, phase, 10, 10)
      if @trigger, do: assert_receive({:application, :toggle})
      send(v, {:scene, build.(false, :green)})
      Headless.pixels_matching(&(binary_part(&1, 0, 4) == <<0, 255, 0, 255>>))
      :ok = Headless.move(r, 70, 10)
      refute_receive {:application, {:close, _}}
      send(v, {:scene, build.(true, :blue)})
      Headless.pixels_matching(&(binary_part(&1, 0, 4) == <<0, 0, 255, 255>>))
      :ok = Headless.move(r, 10, 10)
      :ok = Headless.move(r, 70, 10)
      assert_receive {:application, {:close, %{x: 70.0, y: 10.0}}}
    end
  end
end
