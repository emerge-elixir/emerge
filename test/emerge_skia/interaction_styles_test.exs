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

  for policy <- [:reject, :warn_and_skip],
      {kind, field} <- [
        el: :padding,
        row: :padding,
        column: :padding,
        row: :height,
        column: :width
      ] do
    test "#{policy} keeps #{kind} #{field} changes through hover, focus and press" do
      {fixed, operand} =
        case unquote(field) do
          :padding -> {[width(px(80)), height(px(48))], &padding/1}
          :height -> {[width(fill()), padding(10)], fn n -> height(px(36 + n)) end}
          :width -> {[height(fill()), padding(10)], fn n -> width(px(48 + n)) end}
        end

      build = fn attrs ->
        child = el([width(fill()), height(px(24)), Event.on_click(:inner)], text("Ink"))
        attrs = fixed ++ attrs

        case unquote(kind) do
          :el -> el(attrs, child)
          :row -> row(attrs, [child])
          :column -> column(attrs, [child])
        end
      end

      scene = fn n ->
        build.([
          Animation.change([operand.(n)], 400, :linear),
          Background.color(:blue),
          Font.color(:white),
          Event.on_focus(:focused),
          Interactive.mouse_over([Background.color(:red)]),
          Interactive.focused([Transform.alpha(0.5)]),
          Interactive.mouse_down([Font.color(:green), Border.color(:yellow)])
        ])
      end

      still = fn n, bg, font, alpha ->
        raster(
          build.([operand.(n), Background.color(bg), Font.color(font), Transform.alpha(alpha)]),
          96,
          64
        )
      end

      initial = still.(2, :blue, :white, 1)
      assert raster(scene.(2), 96, 64) == initial

      {pid, r} =
        Headless.mount({96, 64}, fn -> scene.(2) end, [], unsupported_features: unquote(policy))

      assert Headless.accepted_state(pid, 1).vdom.attrs.animate_change
      Headless.pixels_matching(&(&1 == initial))
      :ok = Headless.move(r, 14, 14)
      over = still.(2, :red, :white, 1)
      Headless.pixels_matching(&(&1 == over))
      :ok = tab(r)
      assert_receive {:application, :focused}
      focused = still.(2, :red, :white, 0.5)
      Headless.pixels_matching(&(&1 == focused))
      # The padded edge belongs to the styled parent, not the clickable child.
      :ok = Headless.move(r, 1, 14)
      :ok = Headless.button(r, :press, 1, 14)
      pressed = still.(2, :red, :green, 0.5)
      Headless.pixels_matching(&(&1 == pressed))
      finish = still.(10, :red, :green, 0.5)
      send(pid, {:scene, fn -> scene.(10) end})
      Headless.pixels_matching(&(&1 != pressed and &1 != finish))
      Headless.pixels_matching(&(&1 == finish))
      :ok = Headless.button(r, :release, 1, 14)
      released = still.(10, :red, :white, 0.5)
      Headless.pixels_matching(&(&1 == released))
      for phase <- [:press, :release], do: Headless.button(r, phase, 14, 14)
      assert_receive {:application, {:inner, %{x: 4.0, y: 4.0}}}
    end
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} keeps state priority through an entrance, its successor and a hovered patch" do
      scene = fn fields ->
        row([width(px(40)), height(px(24)), Border.width(2) | fields], [text("Ink")])
      end

      ink = fn bg, border, alpha ->
        [Background.color(bg), Border.color(border), Font.color(:white), Transform.alpha(alpha)]
      end

      enter = ink.(:red, :white, 0.75)
      first = ink.(:blue, :black, 0.25)
      last = ink.(:blue, :yellow, 0.5)
      still = fn fields -> raster(scene.(fields), 48, 24) end
      play = [Animation.animate([first, last], 250, :linear)]

      states = [
        Interactive.mouse_over([Background.color(:green), Transform.alpha(1)]),
        Interactive.focused([Background.color(:blue)]),
        Interactive.mouse_down([Background.color(:red), Transform.alpha(0)]),
        Event.on_focus(:focused)
      ]

      run = [Animation.animate_enter([enter, enter], 500, :linear) | play ++ states]
      assert still.(run) == still.(first)

      {pid, r} =
        Headless.mount({48, 24}, fn -> scene.(run) end, [], unsupported_features: unquote(policy))

      expect = fn fields ->
        expected = still.(fields)
        Headless.pixels_matching(&(&1 == expected))
      end

      expect.(enter)
      :ok = Headless.move(r, 10, 4)
      expect.(ink.(:green, :white, 1))
      # An unmasked border reaches the successor's final key under hover.
      expect.(ink.(:green, :yellow, 1))
      :ok = tab(r)
      assert_receive :focused
      expect.(ink.(:blue, :yellow, 1))
      :ok = Headless.button(r, :press, 10, 4)
      expect.(ink.(:red, :yellow, 0))
      :ok = Headless.button(r, :release, 10, 4)
      expect.(ink.(:blue, :yellow, 1))
      send(pid, {:scene, fn -> scene.(play) end})
      expect.(last)
    end
  end

  test "an opacity override does not permit competing opacity clocks" do
    assert_raise ArgumentError, ~r/animate and change cannot own the same field/, fn ->
      el(
        [
          Interactive.mouse_over([Transform.alpha(1)]),
          Animation.change([Transform.alpha(0.5)], 300, :linear),
          Animation.animate([[Transform.alpha(0)], [Transform.alpha(1)]], 400, :linear)
        ],
        none()
      )
    end
  end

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

  test "hover patches select every text, rim and shadow field and clear on retreat" do
    panel = fn attrs ->
      el([width(px(120)), height(px(48)) | attrs], text("Hi Lo"))
    end

    base = [Background.color(:white)]

    type = [
      Font.family(:monospace),
      Font.bold(),
      Font.italic(),
      Font.center(),
      Font.color(color_rgb(1, 2, 3)),
      Font.underline(),
      Font.strike(),
      Font.letter_spacing(2),
      Font.word_spacing(4)
    ]

    rim = [Border.rounded(6), Border.width_each(1, 2, 3, 4), Border.dashed(), Border.color(:blue)]
    inset = Border.inner_shadow(offset: {1, -2}, blur: 3, size: 4, color: :red)
    outer = Border.shadow(offset: {4, 4}, blur: 2, size: 1, color: :cyan)
    {pid, r} = Headless.mount({144, 64}, fn -> panel.([Interactive.mouse_over(base)]) end)
    idle = Headless.pixels()
    :ok = Headless.move(r, 14, 10)
    first = raster(panel.(base), 144, 64)
    assert Headless.pixels_matching(&(&1 == first))

    additions = [type, rim, [inset], [outer], [Transform.alpha(0.5)]]

    Enum.reduce(additions, {base, first}, fn more, {attrs, old} ->
      active = more ++ attrs
      expected = raster(panel.(active), 144, 64)
      refute expected == old
      send(pid, {:scene, fn -> panel.([Interactive.mouse_over(active)]) end})
      assert Headless.pixels_matching(&(&1 == expected))
      {active, expected}
    end)

    :ok = Headless.move(r, 135, 60)
    assert Headless.pixels_matching(&(&1 == idle))
  end

  test "press adds a translated cyan shadow without replacing focused opacity" do
    panel = fn attrs ->
      el(
        [width(px(40)), height(px(24)), Background.color(:red), Event.on_focus(:focus) | attrs],
        none()
      )
    end

    focus = [Transform.alpha(0.25)]

    down = [
      Transform.move_x(4),
      Border.shadow(offset: {0.5, 0.5}, blur: 2, size: 1, color: :cyan)
    ]

    pressed = fn attrs ->
      fn -> panel.([Interactive.focused(focus), Interactive.mouse_down(attrs)]) end
    end

    {pid, r} = Headless.mount({56, 32}, pressed.([Transform.move_x(1)]))
    base = Headless.pixels()
    :ok = tab(r)
    assert_receive {:application, :focus}
    focused = raster(panel.(focus), 56, 32)
    assert Headless.pixels_matching(&(&1 == focused))
    assert sample(focused, 10) == 0x40000040
    :ok = Headless.button(r, :press, 10, 8)

    assert sample(color_at(0, 0), 10) == 0x40000040
    send(pid, {:scene, pressed.(down)})

    both = raster(panel.(focus ++ down), 56, 32)
    refute both == focused
    assert Headless.pixels_matching(&(&1 == both))
    :ok = Headless.button(r, :release, 10, 8)
    assert Headless.pixels_matching(&(&1 == focused))
    :ok = EmergeSkia.send_input(r, {:focus, false})
    assert Headless.pixels_matching(&(&1 == base))
  end

  test "an idle gradient override does not retain the old background" do
    tile = fn attrs ->
      el([width(px(32)), height(px(81)), Event.on_click(:tile) | attrs], none())
    end

    paint =
      Background.color(gradient([color_rgb(1, 2, 3), {:color_rgba, {4, 5, 6, 128}}, :red], -450))

    {pid, r} = Headless.mount({32, 81}, fn -> tile.([paint]) end)
    colored = Headless.pixels()
    send(pid, {:scene, fn -> tile.([Interactive.mouse_over([paint])]) end})
    blank = :binary.copy(<<0>>, 32 * 81 * 4)
    refute colored == blank
    assert Headless.pixels_matching(&(&1 == blank))
    :ok = Headless.move(r, 16, 40)
    assert Headless.pixels_matching(&(&1 == colored))
  end

  test "SVG tint, rotation and opacity match static paint" do
    source =
      binary(
        ~S|<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="red"/></svg>|
      )

    size = [width(px(20)), height(px(10))]
    style = [Svg.color(:green), Transform.alpha(0.5), Transform.rotate(15)]
    expected = raster(svg(size ++ style, source), 20, 10)

    {pid, r} =
      Headless.mount({20, 10}, fn -> svg([Interactive.mouse_over(style) | size], source) end)

    color_at(1, 0xFF0000FF)
    :ok = Headless.move(r, 10, 5)
    assert Headless.pixels_matching(&(&1 == expected))
    tint = Svg.color(color_rgb(1, 2, 3))
    send(pid, {:scene, fn -> svg([Interactive.mouse_over([tint]) | size], source) end})
    color_at(1, 0x010203FF)
    :ok = EmergeSkia.send_input(r, {:pointer_enter, false})
    color_at(1, 0xFF0000FF)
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
