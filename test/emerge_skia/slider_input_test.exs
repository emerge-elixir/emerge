defmodule EmergeSkia.SliderInputTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  # In a 120px host the 20px thumb leaves exactly 100px of travel (x=10..110).
  defp slider(v, step, attrs, max_value \\ 100) do
    thumb = el([width(px(20)), height(px(20)), Background.color(:white)], none())

    Input.slider(
      [
        width(px(120)),
        height(px(30)),
        Slider.config(min: 0, max: max_value, step: step, thumb: thumb) | attrs
      ],
      v
    )
  end

  defp pixel(pixels, w, x, y), do: binary_part(pixels, 4 * (w * y + x), 4)
  defp thumb(pixels, w, x, y), do: pixel(pixels, w, x, y) == <<255, 255, 255, 255>>
  defp keypress(r, k, mods \\ []), do: EmergeSkia.send_input(r, {:key, {k, :press, mods}})

  test "stepped and continuous sliders capture independently without raw subscriptions or release clicks" do
    {_, r} =
      Headless.mount({240, 30}, fn ->
        row([], [
          slider(0, 5, [Event.on_change(:step), Event.on_click(:bad)]),
          slider(0, :any, [Event.on_change(:continuous)])
        ])
      end)

    Headless.pixels()
    assert :ok = Headless.button(r, :press, 62, 15)
    assert_receive {:application, {:step, 50.0}}
    assert :ok = Headless.move(r, 61, 15)
    Headless.pixels_matching(&thumb(&1, 240, 61, 15))
    assert :ok = Headless.move(r, 185, 50)
    assert_receive {:application, {:step, 100.0}}
    p = Headless.pixels_matching(&thumb(&1, 240, 115, 15))
    assert thumb(p, 240, 130, 15)
    assert pixel(p, 240, 60, 15) == <<14, 165, 233, 255>>
    assert :ok = Headless.button(r, :release, 30, 15)
    assert :ok = Headless.move(r, 60, 15)
    assert :ok = Headless.button(r, :press, 161.5, 15)
    assert_receive {:application, {:continuous, 31.5}}
    assert :ok = Headless.move(r, 140, 15)
    assert_receive {:application, {:continuous, 10.0}}
    assert :ok = Headless.button(r, :release, 140, 15)
    refute_receive {:application, _}, 40
  end

  test "old echo keeps a held prediction; range edit and remount cancel the grab" do
    build = fn id, v, max_value, bg ->
      slider(v, 5, [key(id), Background.color(bg), Event.on_change(:value)], max_value)
    end

    {pid, r} = Headless.mount({120, 30}, fn -> build.(:s, 0, 100, :black) end)
    Headless.pixels()
    :ok = Headless.button(r, :press, 35, 15)
    assert_receive {:application, {:value, 25.0}}
    :ok = Headless.move(r, 85, 15)
    assert_receive {:application, {:value, 75.0}}
    send(pid, {:scene, fn -> build.(:s, 25, 100, :red) end})

    Headless.pixels_matching(
      &(pixel(&1, 120, 0, 0) == <<255, 0, 0, 255>> and thumb(&1, 120, 85, 15))
    )

    :ok = Headless.move(r, 90, 15)
    assert_receive {:application, {:value, 80.0}}
    send(pid, {:scene, fn -> build.(:s, 25, 50, :blue) end})

    Headless.pixels_matching(
      &(pixel(&1, 120, 0, 0) == <<0, 0, 255, 255>> and thumb(&1, 120, 60, 15))
    )

    :ok = Headless.move(r, 110, 15)
    :ok = Headless.button(r, :release, 110, 15)
    :ok = Headless.button(r, :press, 30, 15)
    assert_receive {:application, {:value, 10.0}}
    send(pid, {:scene, fn -> build.(:new, 0, 50, :red) end})

    Headless.pixels_matching(
      &(pixel(&1, 120, 0, 0) == <<255, 0, 0, 255>> and thumb(&1, 120, 5, 15))
    )

    :ok = Headless.move(r, 110, 15)
    :ok = Headless.button(r, :release, 110, 15)
    refute_receive {:application, _}, 40
  end

  test "touch owns the slider, not its scrollport, even without a change handler" do
    {_, r} =
      Headless.mount({120, 50}, fn ->
        column(
          [
            width(fill()),
            height(fill()),
            scrollbar_y(),
            Scroll.config(thumb: :never),
            Event.on_scroll(:port)
          ],
          [
            slider(0, :any, [Event.on_focus(:focus)]),
            el([width(fill()), height(px(90)), Background.color(:red)], none())
          ]
        )
      end)

    Headless.pixels()
    :ok = Headless.contact(r, :touch, :down, 10, 15)
    assert_receive {:application, :focus}
    :ok = Headless.contact(r, :touch, :move, 60, -45)
    p = Headless.pixels_matching(&thumb(&1, 120, 60, 15))
    assert pixel(p, 120, 3, 32) == <<255, 0, 0, 255>>
    :ok = Headless.contact(r, :touch, :cancel, 60, -45)
    :ok = Headless.contact(r, :touch, :move, 110, 15)
    :ok = keypress(r, :arrow_right)
    # The next key starts from 50, not from a cancelled touch's 100.
    Headless.pixels_matching(&(thumb(&1, 120, 70, 15) and not thumb(&1, 120, 50, 15)))
    refute_receive {:application, _}, 40
  end

  test "focused keys read predicted values, respect modifiers and prefer user bindings" do
    {_, r} =
      Headless.mount({120, 60}, fn ->
        column([], [
          slider(50, 5, [Event.on_change(:first), Event.on_key_down(:arrow_right, :override)]),
          slider(50, :any, [Event.on_change(:second)])
        ])
      end)

    Headless.pixels()
    :ok = keypress(r, :tab)
    :ok = keypress(r, :arrow_right)
    assert_receive {:application, :override}

    for {key, mods, value} <- [
          {:arrow_up, [:shift], 55.0},
          {:page_up, [], 100.0},
          {:page_down, [], 50.0},
          {:home, [], 0.0},
          {:end, [], 100.0},
          {:arrow_left, [], 95.0},
          {:arrow_down, [], 90.0}
        ] do
      :ok = keypress(r, key, mods)
      assert_receive {:application, {:first, ^value}}
    end

    :ok = keypress(r, :end, [:ctrl])
    :ok = keypress(r, :tab)
    :ok = keypress(r, :arrow_right)
    assert_receive {:application, {:second, 51.0}}
    :ok = keypress(r, :page_down)
    assert_receive {:application, {:second, 41.0}}
    p = Headless.pixels_matching(&thumb(&1, 120, 44, 45))
    assert thumb(p, 120, 100, 15)
    refute_receive {:application, _}, 40
  end

  test "rotated slider picks use the installed rail even when only thumb size changed" do
    build = fn side, bg ->
      thumb = el([width(px(side)), height(px(16)), Background.color(:white)], none())

      Input.slider(
        [
          width(px(120)),
          height(px(30)),
          rotate(90),
          Background.color(bg),
          Slider.config(thumb: thumb, max: 100),
          Event.on_change(:turned)
        ],
        0
      )
    end

    {pid, r} = Headless.mount({30, 120}, fn -> build.(20, :black) end)
    Headless.pixels()
    :ok = Headless.button(r, :press, 15, 85)
    assert_receive {:application, {:turned, 75.0}}
    :ok = Headless.button(r, :release, 15, 85)
    Headless.pixels_matching(&thumb(&1, 30, 15, 85))
    send(pid, {:scene, fn -> build.(40, :red) end})
    Headless.pixels_matching(&(pixel(&1, 30, 0, 10) == <<255, 0, 0, 255>>))
    :ok = Headless.button(r, :press, 15, 85)
    assert_receive {:application, {:turned, 81.25}}
    :ok = EmergeSkia.send_input(r, {:focus, false})
    :ok = Headless.move(r, 15, 110)
    :ok = Headless.button(r, :release, 15, 110)
    refute_receive {:application, _}, 40
  end
end
