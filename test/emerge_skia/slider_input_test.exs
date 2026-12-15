defmodule EmergeSkia.SliderInputTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  use Emerge.Assets.Path, otp_app: :emerge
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

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} keeps the slider's authored range and step during two-axis reflow" do
      rail = el([height(px(2)), Background.color(:blue)], none())
      knob = el([width(px(4)), height(px(4)), Background.color(:white)], none())

      config =
        Slider.config(min: 10, max: 30, step: 4, track: rail, filled_track: rail, thumb: knob)

      loop = Animation.animate([[width(px(84))], [width(fill())]], 2000, :linear, :loop)
      change = Animation.change([height(px(24))], 800, :linear)

      build = fn w, h ->
        row([width(px(100)), height(px(24))], [
          Input.slider([config, w, h, Event.on_change(:volume)], 18)
        ])
      end

      opts = [width: 100, height: 24, otp_app: :emerge]

      first =
        EmergeSkia.TreeRenderer.render_to_pixels(
          build.(width(px(84)), height(px(24))),
          opts,
          5000
        )

      # 40% of the 80px travel, not 60% as if the minimum were zero.
      assert thumb(first, 100, 32, 12)
      assert EmergeSkia.TreeRenderer.render_to_pixels(build.(loop, change), opts, 5000) == first

      {_, r} =
        Headless.mount({100, 24}, fn -> build.(loop, change) end, [],
          unsupported_features: unquote(policy)
        )

      assert Headless.pixels() == first
      :ok = keypress(r, :tab)
      :ok = keypress(r, :arrow_right)
      assert_receive {:application, {:volume, 22.0}}
      :ok = keypress(r, :home)
      assert_receive {:application, {:volume, 10.0}}
    end
  end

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

  test "dragging the installed SVG thumb in a scrolled port keeps it above both tracks" do
    {_, r} =
      Headless.mount({120, 60}, fn ->
        thumb = svg([width(px(20)), height(px(20))], ~m"test_assets/single_axis_square.svg")
        rail = fn ink -> el([height(px(8)), Background.color(ink)], none()) end

        # 120px of content, scrolled by 30px: the slider center is y=25, not y=55.
        column(
          [
            width(fill()),
            height(fill()),
            scrollbar_y(),
            scroll_y(0.5),
            Scroll.config(thumb: :never)
          ],
          [
            el([height(px(40))], none()),
            Input.slider(
              [
                width(px(120)),
                height(px(30)),
                Event.on_change(:volume),
                Slider.config(
                  max: 100,
                  track: rail.(:blue),
                  filled_track: rail.(color_rgb(0, 255, 0)),
                  thumb: thumb
                )
              ],
              50
            ),
            el([height(px(50))], none())
          ]
        )
      end)

    check = fn x ->
      red = <<255, 0, 0, 255>>
      pixels = Headless.pixels_matching(&(pixel(&1, 120, x, 25) == red))
      assert pixel(pixels, 120, x - 12, 25) == <<0, 255, 0, 255>>
      assert pixel(pixels, 120, x - 6, 25) == red
      assert pixel(pixels, 120, x + 6, 25) == red
      assert pixel(pixels, 120, x + 12, 25) == <<0, 0, 255, 255>>
    end

    check.(60)
    :ok = Headless.button(r, :press, 60, 25)
    :ok = Headless.move(r, 85, 25)
    assert_receive {:application, {:volume, 75.0}}
    check.(85)
    :ok = Headless.button(r, :release, 85, 25)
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

  test "delayed and matching echoes preserve the entire held rail without duplicate changes" do
    build = fn v, ink ->
      fn ->
        column([], [
          slider(v, 5, [Background.color(:black), Event.on_change(:volume)]),
          el([width(px(120)), height(px(2)), Background.color(ink)], none())
        ])
      end
    end

    {pid, r} = Headless.mount({120, 32}, build.(0, :black))
    Headless.pixels()
    :ok = Headless.button(r, :press, 35, 15)
    assert_receive {:application, {:volume, 25.0}}
    :ok = Headless.move(r, 85, 15)
    assert_receive {:application, {:volume, 75.0}}
    rail = fn p -> binary_part(p, 0, 120 * 30 * 4) end
    prediction = Headless.pixels_matching(&thumb(&1, 120, 85, 15))

    for {v, ink, expected} <- [{25, :red, <<255, 0, 0, 255>>}, {75, :blue, <<0, 0, 255, 255>>}] do
      send(pid, {:scene, build.(v, ink)})
      echoed = Headless.pixels_matching(&(pixel(&1, 120, 1, 31) == expected))
      assert rail.(echoed) == rail.(prediction)
    end

    :ok = Headless.move(r, 90, 15)
    :ok = Headless.button(r, :release, 90, 15)
    assert_receive {:application, {:volume, 80.0}}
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
