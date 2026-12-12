defmodule EmergeSkia.InteractionStylesTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp sample(bytes, x), do: :binary.decode_unsigned(binary_part(bytes, x * 4, 4))
  defp color_at(x, color), do: Headless.pixels_matching(&(sample(&1, x) == color))
  defp tab(r), do: EmergeSkia.send_input(r, {:key, {:tab, :press, []}})

  test "hover, keyboard focus and pressed combine per property without synthesizing events" do
    {pid, r} =
      Headless.mount({64, 24}, fn ->
        row([width(fill()), height(fill())], [
          Input.button(
            [
              width(px(24)),
              height(px(24)),
              Background.color(:red),
              Interactive.mouse_over([Background.color(:green), Transform.move_x(4)]),
              Interactive.focused([Background.color(:blue)]),
              Interactive.mouse_down([Background.color(:white)]),
              Event.on_focus(:focused),
              Event.on_press(:bad)
            ],
            none()
          )
        ])
      end)

    color_at(1, 0xFF0000FF)
    :ok = Headless.move(r, 10, 4)
    assert sample(color_at(12, 0x00FF00FF), 1) == 0
    :ok = tab(r)
    assert_receive {:application, :focused}
    assert sample(color_at(12, 0x0000FFFF), 1) == 0
    :ok = Headless.button(r, :press, 26, 4)
    color_at(26, 0xFFFFFFFF)
    :ok = Headless.move(r, 48, 4)
    color_at(1, 0x0000FFFF)
    :ok = Headless.button(r, :release, 48, 4)
    :ok = EmergeSkia.send_input(r, {:focus, false})
    color_at(1, 0xFF0000FF)
    send(pid, {:scene, fn -> none() end})
    color_at(1, 0)
    refute_receive {:application, _}
    refute_receive {:emerge_skia_frame, _}, 50
  end

  test "a listener-free state changes pixels and never becomes a tab stop" do
    {_, r} =
      Headless.mount({40, 20}, fn ->
        row([], [
          el(
            [
              width(px(20)),
              height(px(20)),
              Background.color(:red),
              Interactive.mouse_over([Background.color(:blue)]),
              Interactive.focused([Background.color(:white)]),
              Interactive.mouse_down([Background.color(:green)])
            ],
            none()
          ),
          el([width(px(10)), height(px(10)), Event.on_focus(:real_stop)], none())
        ])
      end)

    color_at(1, 0xFF0000FF)
    :ok = Headless.move(r, 4, 4)
    color_at(1, 0x0000FFFF)
    :ok = Headless.button(r, :press, 4, 4)
    color_at(1, 0x00FF00FF)
    :ok = Headless.button(r, :release, 4, 4)
    color_at(1, 0x0000FFFF)
    :ok = tab(r)
    assert_receive {:application, :real_stop}
    refute_receive {:emerge_skia_frame, _}, 50
  end

  defp raster(tree, w, h),
    do:
      EmergeSkia.TreeRenderer.render_to_pixels(
        tree,
        [otp_app: :emerge, width: w, height: h, asset_mode: :await],
        3000
      )

  test "nested paint, inherited font strikes and border insets match a static declaration" do
    attrs = [
      Font.family(:monospace),
      Font.size(21),
      Font.bold(),
      Font.color(:blue),
      Font.underline(),
      Border.rounded(5),
      Border.width(3),
      Border.color(:green),
      Border.glow(:red, 2),
      Background.color(:white)
    ]

    panel = fn attrs ->
      el([width(px(90)), height(px(46)), padding(3) | attrs], el([Font.italic()], text("hello")))
    end

    {pid, r} = Headless.mount({90, 46}, fn -> panel.([Interactive.mouse_over(attrs)]) end)
    before = Headless.pixels()
    expected = raster(panel.(attrs), 90, 46)
    refute before == expected
    :ok = Headless.move(r, 14, 10)
    assert Headless.pixels_matching(&(&1 == expected))
    attrs = [Font.size(10), Background.color(:green)]
    send(pid, {:scene, fn -> panel.([Interactive.mouse_over(attrs)]) end})
    expected = raster(panel.(attrs), 90, 46)
    assert Headless.pixels_matching(&(&1 == expected))
    :ok = EmergeSkia.send_input(r, {:pointer_enter, false})
    assert Headless.pixels_matching(&(&1 == before))
  end

  test "pressed restyle during a slider grab uses installed track travel and cancels outside" do
    build = fn style ->
      fn ->
        row([width(fill()), height(fill())], [
          Input.slider(
            [
              key(:s),
              width(px(120)),
              height(px(30)),
              Background.color(:red),
              Interactive.mouse_down([Background.color(style), Transform.move_x(10)]),
              Event.on_change(:volume),
              Event.on_click(:bad),
              Slider.config(max: 100, step: 5, thumb: el([width(px(20)), height(px(20))], none()))
            ],
            0
          )
        ])
      end
    end

    {pid, r} = Headless.mount({180, 30}, build.(:green))
    color_at(1, 0xFF0000FF)
    :ok = Headless.button(r, :press, 60, 15)
    assert_receive {:application, {:volume, 50.0}}
    assert sample(color_at(12, 0x00FF00FF), 1) == 0
    send(pid, {:scene, build.(:blue)})
    color_at(12, 0x0000FFFF)
    :ok = Headless.move(r, 95, 15)
    assert_receive {:application, {:volume, 75.0}}
    :ok = Headless.move(r, 160, 15)
    assert_receive {:application, {:volume, 100.0}}
    color_at(1, 0xFF0000FF)
    :ok = Headless.button(r, :release, 160, 15)
    refute_receive {:application, _}
  end

  test "activated file background binds only its own generation" do
    size = [width(px(20)), height(px(10))]
    art = Background.image("test_assets/single_axis_wide.svg")
    expected = raster(el([art | size], none()), 20, 10)

    {_, r} =
      Headless.mount({20, 10}, fn ->
        el([Background.color(:green), Interactive.mouse_over([art]) | size], none())
      end)

    base = color_at(1, 0x00FF00FF)
    refute expected == base
    :ok = Headless.move(r, 4, 4)
    assert Headless.pixels_matching(&(&1 == expected))
    :ok = EmergeSkia.send_input(r, {:pointer_enter, false})
    assert Headless.pixels_matching(&(&1 == base))
  end

  test "SVG tint, rotation and opacity match static paint" do
    source =
      binary(
        ~S|<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="red"/></svg>|
      )

    size = [width(px(20)), height(px(10))]
    style = [Svg.color(:green), Transform.alpha(0.5), Transform.rotate(15)]
    expected = raster(svg(size ++ style, source), 20, 10)

    {_, r} =
      Headless.mount({20, 10}, fn -> svg([Interactive.mouse_over(style) | size], source) end)

    color_at(1, 0xFF0000FF)
    :ok = Headless.move(r, 10, 5)
    assert Headless.pixels_matching(&(&1 == expected))
  end

  test "touch feedback belongs to the primary contact, not a hover or mouse callback" do
    {_, r} =
      Headless.mount({40, 20}, fn ->
        el(
          [
            width(fill()),
            height(fill()),
            Background.color(:red),
            Interactive.mouse_over([Background.color(:blue)]),
            Interactive.mouse_down([Background.color(:green)]),
            Event.on_mouse_down(:bad),
            Event.on_mouse_move(:bad)
          ],
          none()
        )
      end)

    color_at(1, 0xFF0000FF)
    :ok = Headless.contact(r, :touch, :down, 8, 8)
    color_at(1, 0x00FF00FF)
    :ok = EmergeSkia.send_input(r, {:touch, {2, :cancel, {8, 8}}})
    refute_receive {:emerge_skia_frame, _}, 50
    :ok = Headless.contact(r, :touch, :cancel, 8, 8)
    color_at(1, 0xFF0000FF)
    refute_receive {:application, _}
  end

  test "withdrawing and restoring the hover style does not manufacture boundary events" do
    build = fn styles ->
      el(
        [
          width(px(32)),
          height(px(20)),
          Background.color(:red),
          Event.on_mouse_enter(:enter),
          Event.on_mouse_leave(:leave),
          Event.on_mouse_move(:move) | styles
        ],
        none()
      )
    end

    style = [Interactive.mouse_over([Background.color(:blue)])]
    {pid, r} = Headless.mount({64, 20}, fn -> build.(style) end)
    plain = color_at(4, 0xFF0000FF)
    :ok = Headless.move(r, 4, 5)
    active = color_at(4, 0x0000FFFF)
    assert_receive {:application, {:move, %{x: 4.0, y: 5.0}}}
    assert_receive {:application, {:enter, %{x: 4.0, y: 5.0}}}

    for {styles, expected} <- [{[], plain}, {style, active}, {[], plain}] do
      send(pid, {:scene, fn -> build.(styles) end})
      # A newly installed style joins the stationary pointer path at handoff.
      if styles == [],
        do: assert(Headless.pixels() == expected),
        else: assert(Headless.pixels_matching(&(&1 == expected)))

      refute_received {:application, _}
    end

    :ok = Headless.move(r, 40, 5)
    assert_receive {:application, {:leave, %{x: 40.0, y: 5.0}}}
    refute_receive {:application, _}
  end

  test "a style that displaces its own hover target settles without another motion" do
    {_, r} =
      Headless.mount({60, 20}, fn ->
        row([width(fill()), height(fill())], [
          el(
            [
              width(px(20)),
              height(px(20)),
              Background.color(:red),
              Interactive.mouse_over([Transform.move_x(28)])
            ],
            none()
          )
        ])
      end)

    color_at(1, 0xFF0000FF)
    :ok = Headless.move(r, 4, 4)
    color_at(30, 0xFF0000FF)
    color_at(1, 0xFF0000FF)
    refute_receive {:emerge_skia_frame, _}, 100
  end

  test "replacing style declarations alone does not cancel an ordinary button press" do
    build = fn styles ->
      fn ->
        Input.button(
          [width(fill()), height(fill()), Event.on_press(:ok), Background.color(:blue) | styles],
          none()
        )
      end
    end

    {pid, r} = Headless.mount({30, 20}, build.([]))
    base = color_at(1, 0x0000FFFF)
    :ok = Headless.button(r, :press, 10, 5)
    refute_receive {:emerge_skia_frame, _}, 50
    send(pid, {:scene, build.([Interactive.mouse_down([Background.color(:red)])])})
    assert Headless.pixels() == base
    :ok = Headless.button(r, :release, 10, 5)
    assert_receive {:application, :ok}
    refute_receive {:application, _}
  end

  test "a style-only overlap does not take a button's capture or mouse callback" do
    {_, r} =
      Headless.mount({64, 24}, fn ->
        row([width(fill()), height(fill())], [
          Input.button(
            [width(px(32)), height(px(24)), Event.on_press(:button), Event.on_mouse_move(:move)],
            none()
          ),
          el(
            [
              width(px(32)),
              height(px(24)),
              Transform.move_x(-32),
              Interactive.mouse_over([Background.color(:red)]),
              Interactive.mouse_down([Background.color(:green)])
            ],
            none()
          )
        ])
      end)

    Headless.pixels()
    :ok = Headless.move(r, 8, 4)
    assert_receive {:application, {:move, %{x: 8.0, y: 4.0}}}
    color_at(1, 0xFF0000FF)
    :ok = Headless.button(r, :press, 8, 4)
    color_at(1, 0x00FF00FF)
    :ok = Headless.button(r, :release, 8, 4)
    assert_receive {:application, :button}
    color_at(1, 0xFF0000FF)
    refute_receive {:application, _}
  end
end
