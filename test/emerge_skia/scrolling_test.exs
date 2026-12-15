defmodule EmergeSkia.ScrollingTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.{BoxAssertions, Headless}

  defp wheel(r, dx, dy, x, y), do: EmergeSkia.send_input(r, {:pointer_scroll, {{dx, dy}, {x, y}}})
  defp pixel(p, w, x, y), do: binary_part(p, 4 * (w * y + x), 4)

  defp card(name, w, h, color, attrs \\ []) do
    el(
      [key(name), width(px(w)), height(px(h)), Background.color(color), Event.on_click(name)] ++
        attrs,
      none()
    )
  end

  defp board(y, h) do
    bind = if is_nil(y), do: [], else: [scroll_y(y)]

    column(
      [width(px(100)), height(px(60)), scrollbar_x(), scrollbar_y(), Event.on_scroll(:board)] ++
        bind,
      [
        card(:first, 200, h, :red),
        card(:second, 200, 60, :blue)
      ]
    )
  end

  test "blocked wheel bursts finish without moving the port or swallowing the reverse input" do
    {_, r} =
      Headless.mount({100, 60}, fn -> board(0.0, 60) end, [:pointer_scroll, :pointer_button])

    first = Headless.pixels()
    point = {10.0, 10.0}

    scroll = fn dy ->
      :ok = wheel(r, 0, dy, 10, 10)
      assert_receive {:raw, {:pointer_scroll, {{+0.0, ^dy}, ^point}}}
    end

    for {outward, visible, next, y} <- [
          {10.0, :first, :second, 1.0},
          {-10.0, :second, :first, 0.0}
        ] do
      assert {:ok, before} = EmergeSkia.render_to_pixels(r)
      assert before == first == (visible == :first)
      for n <- 1..4, do: scroll.(outward * n)
      BoxAssertions.click(r, point, visible, point)
      assert {:ok, ^before} = EmergeSkia.render_to_pixels(r)
      refute_received {:application, _}
      refute_received {:emerge_skia_frame, _}
      scroll.(-6 * outward)
      assert_receive {:application, {:board, %{x: +0.0, y: ^y}}}
      after_move = Headless.pixels()
      assert after_move == first == (next == :first)
      refute after_move == before
      BoxAssertions.click(r, point, next, point)
      refute_received {:application, _}
    end
  end

  test "each wheel component goes to the first ancestor able to move in that direction" do
    port = fn name, size, {x, y}, child ->
      el(
        [
          width(px(size)),
          height(px(size)),
          scrollbar_x(),
          scrollbar_y(),
          scroll_x(x / 100),
          scroll_y(y / 100),
          Event.on_scroll(name)
        ],
        child
      )
    end

    board = fn outer, inner ->
      body = card(:page, 300, 300, gradient([:red, :green, :blue], 30))
      port.(:outer, 100, outer, port.(:inner, 200, inner, body))
    end

    {_, r} = Headless.mount({100, 100}, fn -> board.({10, 10}, {100, 20}) end, [:pointer_button])
    Headless.pixels()

    for {dx, dy, outer, inner, updates} <- [
          {0, -6, {10, 10}, {100, 26}, [:inner]},
          {-3, -2, {13, 10}, {100, 28}, [:outer, :inner]},
          {10, 28, {13, 10}, {90, 0}, [:inner]},
          {3, 6, {13, 4}, {87, 0}, [:inner, :outer]},
          {87, -100, {13, 4}, {0, 100}, [:inner]},
          {6, -6, {7, 10}, {0, 100}, [:outer]}
        ] do
      :ok = wheel(r, dx, dy, 10, 10)

      for name <- updates do
        {x, y} = if name == :inner, do: inner, else: outer
        assert_receive {:application, {^name, %{x: fx, y: fy}}}
        assert_in_delta fx, x / 100, 1.0e-12
        assert_in_delta fy, y / 100, 1.0e-12
      end

      expected =
        EmergeSkia.TreeRenderer.render_to_pixels(
          board.(outer, inner),
          [otp_app: :emerge, width: 100, height: 100],
          5000
        )

      assert Headless.pixels_matching(&(&1 == expected))
      {ox, oy} = outer
      {ix, iy} = inner
      BoxAssertions.click(r, {10.0, 10.0}, :page, {10.0 + ox + ix, 10.0 + oy + iy})
      refute_received {:application, _}
    end
  end

  test "the active thumb switches axes and disabled tracks return their clicks" do
    scene = fn axes ->
      fn ->
        el(
          [
            width(px(100)),
            height(px(100)),
            Event.on_scroll(:pane),
            Scroll.config(thumb: [visibility: :always, color: :green], track: :never) | axes
          ],
          card(:body, 180, 170, :red)
        )
      end
    end

    {pid, r} =
      Headless.mount({100, 100}, scene.([scrollbar_x(), scrollbar_y()]), [:pointer_button])

    plain = Headless.pixels()
    green = <<0, 255, 0, 255>>
    red = <<255, 0, 0, 255>>

    for {x, y, bottom, right} <- [{25, 97, green, red}, {97, 25, red, green}, {10, 10, red, red}] do
      :ok = Headless.move(r, x, y)
      pixels = Headless.pixels()
      assert pixel(pixels, 100, 25, 94) == bottom
      assert pixel(pixels, 100, 94, 25) == right
    end

    for {dx, dy, x, y} <- [{-30, -25, 30, 25}, {-500, -500, 80, 70}, {500, 500, 0, 0}] do
      :ok = wheel(r, dx, dy, 10, 10)
      assert_receive {:application, {:pane, %{x: fx, y: fy}}}
      assert_in_delta fx, x / 80, 1.0e-12
      assert_in_delta fy, y / 70, 1.0e-12
      pixels = Headless.pixels()
      assert pixels == plain == (x == 0)
      BoxAssertions.click(r, {10.0, 10.0}, :body, {10.0 + x, 10.0 + y})
      :ok = wheel(r, 0, 0, 10, 10)
      refute_receive {:application, _}, 20
    end

    :ok = Headless.move(r, 25, 97)
    assert pixel(Headless.pixels(), 100, 25, 94) == green
    send(pid, {:scene, scene.([])})
    assert Headless.pixels() == :binary.copy(red, 10_000)

    for {x, y} = point <- [{97.0, 25.0}, {25.0, 97.0}] do
      :ok = Headless.move(r, x, y)
      BoxAssertions.click(r, point, :body, point)
    end

    refute_receive {:emerge_skia_frame, _}, 50
  end

  test "both wheel components use the installed port; echoes, releases and resizes do not rewind it" do
    {pid, r} = Headless.mount({110, 70}, fn -> board(0.0, 100) end, [:pointer_button])
    p = Headless.pixels()

    assert p ==
             EmergeSkia.TreeRenderer.render_to_pixels(
               board(0.0, 100),
               [otp_app: :emerge, width: 110, height: 70],
               5000
             )

    assert :ok = wheel(r, -50, -25, 10, 10)
    assert_receive {:application, {:board, %{x: 0.5, y: 0.25}}}
    assert :ok = wheel(r, 0, -25, 10, 10)
    assert_receive {:application, {:board, %{x: 0.5, y: 0.5}}}
    p = Headless.pixels_matching(&(pixel(&1, 110, 15, 54) == <<0, 0, 255, 255>>))
    assert {:ok, ^p} = EmergeSkia.render_to_pixels(r)
    BoxAssertions.click(r, {10.0, 6.0}, :first, {60.0, 56.0})

    for {v, h, expected} <- [{0.25, 100, 56.0}, {nil, 140, 76.0}, {0.75, 140, 111.0}] do
      send(pid, {:scene, fn -> board(v, h) end})
      Headless.pixels()
      BoxAssertions.click(r, {10.0, 6.0}, :first, {60.0, expected})
      refute_receive {:application, {:board, _}}, 20
    end

    assert :ok = wheel(r, 0, -200, 10, 10)
    assert_receive {:application, {:board, %{y: 1.0}}}
    Headless.pixels()
    assert :ok = wheel(r, 0, -10, 10, 10)
    refute_receive {:application, {:board, _}}, 40
  end

  test "an integer key jumps to a newly inserted child; a missing key does not arm a later jump" do
    scene = fn binding, keys ->
      column(
        [width(px(80)), height(px(45)), padding(5), scrollbar_y(), scroll_y(binding)],
        Enum.map(keys, fn {k, name, h, color} ->
          el(
            [key(k), width(px(60)), height(px(h)), Background.color(color), Event.on_click(name)],
            none()
          )
        end)
      )
    end

    a = {:a, :first, 40, :red}
    b = {1, :target, 32, :blue}
    c = {:c, :last, 55, :white}
    d = {:absent, :later, 28, :green}
    {pid, r} = Headless.mount({90, 60}, fn -> scene.(0.0, [a, c]) end, [:pointer_button])
    Headless.pixels()

    for {binding, keys, name, color} <- [
          {1, [a, b, c], :target, <<0, 0, 255, 255>>},
          {:absent, [a, b, c], :target, <<0, 0, 255, 255>>},
          {:absent, [d, a, b, c], :first, <<255, 0, 0, 255>>}
        ] do
      send(pid, {:scene, fn -> scene.(binding, keys) end})
      p = Headless.pixels()
      assert pixel(p, 90, 10, 9) == color
      if name == :target, do: BoxAssertions.click(r, {10.0, 9.0}, name, {5.0, 4.0})
    end
  end

  test "a subthreshold motion can click; panning over the threshold captures and suppresses the click" do
    {_, r} = Headless.mount({110, 70}, fn -> board(0.0, 100) end, [:pointer_button])
    Headless.pixels()
    BoxAssertions.button(r, :press, {20.0, 40.0})
    assert :ok = Headless.move(r, 20, 37)
    BoxAssertions.button(r, :release, {20.0, 37.0})
    assert_receive {:application, {:first, %{x: 20.0, y: 37.0}}}
    BoxAssertions.button(r, :press, {20.0, 40.0})
    assert :ok = Headless.move(r, 20, 20)
    assert_receive {:application, {:board, %{x: x, y: 0.2}}} when x == 0.0
    assert :ok = Headless.move(r, 20, -20)
    assert_receive {:application, {:board, %{y: fraction}}}
    assert_in_delta fraction, 0.6, 1.0e-12
    Headless.pixels_matching(&(pixel(&1, 110, 5, 48) == <<0, 0, 255, 255>>))
    BoxAssertions.button(r, :release, {20.0, 20.0})
    refute_receive {:application, {:first, _}}, 30
  end

  test "a retained thumb stays hovered across edits and only a withdrawn axis loses progress" do
    build = fn axes, fill ->
      el(
        [
          width(px(100)),
          height(px(60)),
          Background.color(fill),
          Event.on_scroll(:pane),
          Scroll.config(thumb: [visibility: :always, color: :green], track: :never) | axes
        ],
        card(:body, 150, 120, fill)
      )
    end

    both = [scrollbar_x(), scrollbar_y()]
    {pid, r} = Headless.mount({100, 60}, fn -> build.(both, :red) end, [:pointer_button])
    green = <<0, 255, 0, 255>>
    red = <<255, 0, 0, 255>>
    blue = <<0, 0, 255, 255>>
    Headless.pixels()
    :ok = wheel(r, -12, -34, 8, 8)
    assert_receive {:application, {:pane, %{x: x, y: y}}}
    assert_in_delta x, 12 / 50, 0.0001
    assert_in_delta y, 34 / 60, 0.0001
    shifted = Headless.pixels_matching(&(pixel(&1, 100, 97, 40) == green))
    assert pixel(shifted, 100, 94, 40) == red
    BoxAssertions.click(r, {8.0, 8.0}, :body, {20.0, 42.0})
    :ok = Headless.move(r, 97, 40)
    assert pixel(Headless.pixels(), 100, 94, 40) == green

    for {axes, fill, ink} <- [{both, :blue, blue}, {[scrollbar_y()], :red, red}] do
      send(pid, {:scene, fn -> build.(axes, fill) end})
      pixels = Headless.pixels_matching(&(pixel(&1, 100, 8, 8) == ink))
      assert pixel(pixels, 100, 94, 40) == green
      assert pixel(pixels, 100, 30, 58) == if(axes == both, do: green, else: ink)
      :ok = Headless.move(r, 8, 8)
      BoxAssertions.click(r, {8.0, 8.0}, :body, {if(axes == both, do: 20.0, else: 8.0), 42.0})
      Headless.pixels_matching(&(pixel(&1, 100, 94, 40) == ink))
      :ok = Headless.move(r, 97, 40)
      Headless.pixels_matching(&(pixel(&1, 100, 94, 40) == green))
    end

    send(pid, {:scene, fn -> build.([], :blue) end})
    plain = Headless.pixels_matching(&(pixel(&1, 100, 8, 8) == blue))
    assert pixel(plain, 100, 97, 40) == blue
    BoxAssertions.click(r, {97.0, 40.0}, :body, {97.0, 40.0})
    refute_receive {:application, _}
  end

  test "hover thickens only the thumb and removing a captured port cannot drag its replacement" do
    scene = fn key ->
      el(
        [width(px(100)), height(px(60))],
        el(
          [key(key), width(px(100)), height(px(60)), scrollbar_y(), Event.on_scroll(key)],
          card(:red, 100, 160, :red)
        )
      )
    end

    {pid, r} = Headless.mount({100, 60}, fn -> scene.(:old) end)
    red = <<255, 0, 0, 255>>
    p = Headless.pixels()
    thumb = pixel(p, 100, 97, 10)
    assert thumb != red
    assert pixel(p, 100, 94, 10) == red
    assert :ok = Headless.move(r, 97, 10)
    assert pixel(Headless.pixels(), 100, 94, 10) == thumb
    assert :ok = Headless.move(r, 97, 42)
    assert pixel(Headless.pixels(), 100, 94, 10) == red
    assert :ok = Headless.button(r, :press, 97, 10)
    send(pid, {:scene, fn -> scene.(:new) end})
    Headless.pixels()
    assert :ok = Headless.move(r, 97, 42)
    assert :ok = Headless.button(r, :release, 97, 42)
    refute_receive {:application, {_, _}}, 30
    assert :ok = Headless.button(r, :press, 97, 42)
    assert_receive {:application, {:new, %{y: y}}} when y > 0.0
  end

  test "wheel and click use the inverse of a turned port, without bubbling into a covered sibling" do
    port = fn name, more ->
      el(
        [key(name), width(px(100)), height(px(60)), scrollbar_y(), Event.on_scroll(name)] ++ more,
        card({:content, name}, 100, 160, :blue)
      )
    end

    build = fn ->
      row([width(px(200)), height(px(60))], [
        port.(:covered, []),
        port.(:top, [Transform.move_x(-100), Transform.scale(-1)])
      ])
    end

    {_, r} = Headless.mount({200, 60}, build, [:pointer_button])
    Headless.pixels()
    assert :ok = wheel(r, 0, 25, 92, 54)
    assert_receive {:application, {:top, %{y: 0.25}}}
    Headless.pixels()
    for phase <- [:press, :release], do: BoxAssertions.button(r, phase, {92.0, 54.0})
    assert_receive {:application, {:content, :top, %{x: 8.0, y: 31.0}}}
    assert :ok = wheel(r, 0, -80, 92, 54)
    assert_receive {:application, {:top, %{y: y}}} when y == 0.0
    Headless.pixels()
    assert :ok = wheel(r, 0, -25, 92, 54)
    refute_receive {:application, {:covered, _}}, 30
  end

  test "a horizontal key aligns at the leading inset and controller fractions route to an external PID" do
    to = self()

    build = fn ->
      row(
        [
          width(px(70)),
          height(px(30)),
          padding(4),
          scrollbar_x(),
          scroll_x(2),
          Event.on_scroll({to, {:list, :changed}})
        ],
        for {k, w, c} <- [{1, 40, :red}, {2, 30, :blue}, {3, 86, :green}] do
          el(
            [key(k), width(px(w)), height(px(20)), Background.color(c), Event.on_click(c)],
            none()
          )
        end
      )
    end

    {_, r} = Headless.mount({80, 40}, build, [:pointer_button])
    p = Headless.pixels()
    assert pixel(p, 80, 6, 10) == <<0, 0, 255, 255>>
    BoxAssertions.click(r, {6.0, 10.0}, :blue, {2.0, 6.0})
    assert :ok = wheel(r, -47, -10, 10, 10)
    assert_receive {:list, :changed, %{x: f, y: y}} when y == 0.0
    assert_in_delta f, 87 / 94, 1.0e-12
    Headless.pixels()
    BoxAssertions.click(r, {6.0, 10.0}, :green, {19.0, 6.0})
    refute_receive {:raw, {:pointer_scroll, _}}, 20
  end

  defp page(clip, position \\ 0.625) do
    knob =
      Nearby.in_front(card(:knob, 20, 20, :green, [Transform.move_x(40), Transform.move_y(10)]))

    row = card(:row, 100, 20, :white, if(clip == :row, do: [clip_nearby(), knob], else: [knob]))

    attrs = [
      key(:port),
      width(px(100)),
      height(px(50)),
      scrollbar_y(),
      scroll_y(position),
      Nearby.below(card(:fixed, 20, 12, :blue))
    ]

    column([width(px(100)), height(px(100))], [
      column(if(clip == :port, do: [clip_nearby() | attrs], else: attrs), [
        card(:spacer, 100, 50, :black),
        row,
        card(:last, 100, 20, :red)
      ]),
      card(:nav, 100, 50, :yellow)
    ])
  end

  test "a visible row's knob escapes the port unless the row or port clips Nearby" do
    {pid, r} = Headless.mount({100, 100}, fn -> page(:open) end, [:pointer_button])
    # The row ends at y=45, the scrollport at y=50. The knob spans y=35..55.
    sites = [{50, 42}, {50, 47}, {50, 52}, {10, 52}]

    surfaces = %{
      knob: {<<0, 255, 0, 255>>, {40.0, 35.0}},
      fixed: {<<0, 0, 255, 255>>, {0.0, 50.0}},
      last: {<<255, 0, 0, 255>>, {0.0, 45.0}},
      nav: {<<255, 255, 0, 255>>, {0.0, 50.0}}
    }

    cases = [
      open: [:knob, :knob, :knob, :fixed],
      row: [:knob, :last, :nav, :fixed],
      port: [:knob, :knob, :nav, :nav],
      open: [:knob, :knob, :knob, :fixed]
    ]

    for {{clip, winners}, step} <- Enum.with_index(cases) do
      if step > 0, do: send(pid, {:scene, fn -> page(clip) end})
      p = Headless.pixels()

      assert p ==
               EmergeSkia.TreeRenderer.render_to_pixels(
                 page(clip),
                 [otp_app: :emerge, width: 100, height: 100],
                 5000
               )

      assert {:ok, ^p} = EmergeSkia.render_to_pixels(r)

      for {{x, y}, winner} <- Enum.zip(sites, winners) do
        {rgba, {ox, oy}} = Map.fetch!(surfaces, winner)
        assert pixel(p, 100, x, y) == rgba
        BoxAssertions.click(r, {x * 1.0, y * 1.0}, winner, {x - ox, y - oy})
      end
    end
  end

  defp directional(axis, offset) do
    {stack, scroll} =
      if axis == :y,
        do: {&column/2, [scrollbar_y(), scroll_y(offset / 40)]},
        else: {&row/2, [scrollbar_x(), scroll_x(offset / 40)]}

    panels = [
      Nearby.above(card(:top, 8, 8, :green, [center_x()])),
      Nearby.below(card(:bottom, 8, 8, :green, [center_x()])),
      Nearby.on_left(card(:left, 8, 8, :green, [center_y()])),
      Nearby.on_right(card(:right, 8, 8, :green, [center_y()]))
    ]

    el(
      [
        width(px(100)),
        height(px(100)),
        padding(30),
        Background.color(:yellow),
        Event.on_click(:paper)
      ],
      stack.([width(px(40)), height(px(40)) | scroll], [
        card(:before, 20, 20, :red),
        card(:host, 40, 40, :white, panels),
        card(:after, 20, 20, :red)
      ])
    )
  end

  for axis <- [:x, :y] do
    test "directional panels follow their own host edges when scrolling on #{axis}" do
      check_directional(unquote(axis))
    end
  end

  defp check_directional(axis) do
    {pid, r} = Headless.mount({100, 100}, fn -> directional(axis, 20) end, [:pointer_button])

    for {offset, i} <- Enum.with_index([20, 21, 19, 20, 19, 21, 20]) do
      if i > 0, do: send(pid, {:scene, fn -> directional(axis, offset) end})
      frame = installed(r, directional(axis, offset))
      # At 20 the host is flush with all four walls. One pixel of scroll
      # hides one edge only. All four panel centres stay outside the port.
      {dx, dy} = if axis == :x, do: {20 - offset, 0}, else: {0, 20 - offset}

      for {name, x, y, show} <- [
            {:top, 50, 26, dy >= 0},
            {:bottom, 50, 74, dy <= 0},
            {:left, 26, 50, dx >= 0},
            {:right, 74, 50, dx <= 0}
          ] do
        x = x + dx
        y = y + dy

        assert pixel(frame, 100, x, y) ==
                 if(show, do: <<0, 255, 0, 255>>, else: <<255, 255, 0, 255>>)

        point = {x * 1.0, y * 1.0}
        {target, local} = if show, do: {name, {4.0, 4.0}}, else: {:paper, point}
        BoxAssertions.click(r, point, target, local)
      end
    end
  end

  test "the last visible part of an anchor keeps its in_front overlay, not the other way around" do
    # The row starts at y=50. At offset 0 it only touches the port. Its knob
    # still overlaps the nav; neither its ink nor its listener should be there.
    {pid, r} = Headless.mount({100, 100}, fn -> page(:open, 0.0) end, [:pointer_button])

    for {position, step} <- Enum.with_index([0.0, 0.025, 0.0, 0.025]) do
      if step > 0, do: send(pid, {:scene, fn -> page(:open, position) end})
      frame = Headless.pixels()
      assert {:ok, ^frame} = EmergeSkia.render_to_pixels(r)

      if position == 0 do
        assert pixel(frame, 100, 50, 64) == <<255, 255, 0, 255>>
        BoxAssertions.click(r, {50.0, 64.0}, :nav, {50.0, 14.0})
      else
        # One pixel of row is visible. The knob is entirely outside the port.
        assert pixel(frame, 100, 50, 64) == <<0, 255, 0, 255>>
        BoxAssertions.click(r, {50.0, 64.0}, :knob, {10.0, 5.0})
      end

      BoxAssertions.click(r, {10.0, 52.0}, :fixed, {10.0, 2.0})
    end
  end

  defp dims(w, h), do: [width(px(w)), height(px(h))]

  defp cast(x, y, color), do: Border.shadow(offset: {x, y}, size: 0, blur: 0, color: color)

  defp installed(r, tree) do
    pixels = Headless.pixels()
    assert {:ok, ^pixels} = EmergeSkia.render_to_pixels(r)

    assert pixels ==
             EmergeSkia.TreeRenderer.render_to_pixels(
               tree,
               [otp_app: :emerge, width: 100, height: 100],
               5000
             )

    pixels
  end

  defp cross(axis, both) do
    {stack, across, guard, other, spacer, box, filler, effect} =
      if axis == :y do
        {&column/2, &row/2, scrollbar_y(), scrollbar_x(), {20, 40}, {40, 20}, {50, 80},
         cast(12, 2, :green)}
      else
        {&row/2, &column/2, scrollbar_x(), scrollbar_y(), {40, 20}, {20, 40}, {80, 50},
         cast(2, 12, :green)}
      end

    port = dims(40, 40) ++ [guard, Background.color(:blue)] ++ if(both, do: [other], else: [])
    rect = fn {w, h}, props -> el(dims(w, h) ++ props, none()) end

    across.(dims(100, 100) ++ [Background.color(:yellow), Event.on_click(:paper)], [
      rect.(spacer, []),
      stack.(port, [rect.(box, [Background.color(:red), effect]), rect.(filler, [])])
    ])
  end

  test "ordinary outer shadows can cross the free axis, never the biaxial scroll guard" do
    {pid, r} = Headless.mount({100, 100}, fn -> cross(:y, false) end, [:pointer_button])

    for {{axis, both}, i} <-
          Enum.with_index([{:y, false}, {:y, true}, {:x, false}, {:x, true}, {:y, false}]) do
      if i > 0, do: send(pid, {:scene, fn -> cross(axis, both) end})
      frame = installed(r, cross(axis, both))
      {x, y} = if axis == :y, do: {65, 12}, else: {12, 65}

      assert pixel(frame, 100, x, y) ==
               if(both, do: <<255, 255, 0, 255>>, else: <<0, 255, 0, 255>>)

      BoxAssertions.click(r, {x * 1.0, y * 1.0}, :paper, {x * 1.0, y * 1.0})
    end
  end

  defp strip(mode, shadows) do
    fx = if shadows, do: [cast(8, 0, color_rgba(0, 0, 0, 0.5))], else: []

    pages =
      Enum.map([:red, :green, :blue], fn c ->
        el(dims(50, 100) ++ [padding(5)], card(c, 40, 90, c, fx))
      end)

    position =
      case mode do
        :moved -> Transform.move_x(-50)
        :placed -> center_x()
        :turned -> Transform.rotate(180)
      end

    el(
      dims(100, 100) ++ [Background.color(color_rgb(128, 128, 128)), Event.on_click(:paper)],
      row(dims(50, 100), [el(dims(50, 100), row([position | dims(150, 100)], pages))])
    )
  end

  test "a moved or turned carousel clips actual cards and clicks without cutting their outer shadows" do
    {pid, r} = Headless.mount({100, 100}, fn -> strip(:moved, true) end, [:pointer_button])

    for {{mode, shadows}, i} <-
          Enum.with_index(for s <- [true, false], m <- [:moved, :placed, :turned], do: {m, s}) do
      if i > 0, do: send(pid, {:scene, fn -> strip(mode, shadows) end})
      frame = installed(r, strip(mode, shadows))

      assert pixel(frame, 100, 75, 50) ==
               if(shadows, do: <<64, 64, 64, 255>>, else: <<128, 128, 128, 255>>)

      assert pixel(frame, 100, 25, 50) ==
               if(mode == :turned, do: <<0, 0, 255, 255>>, else: <<0, 255, 0, 255>>)

      BoxAssertions.click(r, {75.0, 50.0}, :paper, {75.0, 50.0})

      BoxAssertions.click(
        r,
        {25.0, 50.0},
        if(mode == :turned, do: :blue, else: :green),
        {20.0, 45.0}
      )
    end
  end

  test "a nested track revealed after clipping pages and drags outside without clicking through" do
    scene = fn pos ->
      column(
        [
          width(px(120)),
          height(px(80)),
          scale(1.5),
          scrollbar_y(),
          scroll_y(pos),
          Event.on_scroll(:outer)
        ],
        [
          card(:spacer, 120, 160, :red),
          el(
            [
              key(:inner),
              width(px(100)),
              height(px(60)),
              scrollbar_y(),
              scrollbar_x(),
              Event.on_scroll(:inner)
            ],
            card(:large, 200, 180, :blue)
          )
        ]
      )
    end

    {pid, r} = Headless.mount({210, 150}, fn -> scene.(0.0) end, [:pointer_button])
    Headless.pixels()

    for p <- [1.0, 0.0, 1.0] do
      send(pid, {:scene, fn -> scene.(p) end})

      assert pixel(Headless.pixels(), 210, 10, 90) ==
               if(p == 1.0, do: <<0, 0, 255, 255>>, else: <<255, 0, 0, 255>>)
    end

    # Inner port is at (0,30), 150 x 90. Thumb length 30, travel 60.
    BoxAssertions.button(r, :press, {148.0, 90.0})
    assert_receive {:application, {:inner, %{x: x, y: 0.75}}} when x == 0.0
    Headless.pixels()
    assert :ok = Headless.move(r, 190.0, 129.0)
    assert_receive {:application, {:inner, %{x: x, y: 1.0}}} when x == 0.0
    Headless.pixels()
    BoxAssertions.button(r, :release, {148.0, 110.0})
    refute_receive {:application, {:large, _}}, 20
    # Blocked horizontal/vertical movement is independent for nested axes.
    assert :ok = wheel(r, -75, 105, 10, 40)
    assert_receive {:application, {:inner, %{x: 0.5, y: inner}}} when inner < 1.0
    Headless.pixels()
    assert :ok = wheel(r, 0, 300, 10, 40)
    assert_receive {:application, {:inner, %{y: y}}} when y == 0.0
    Headless.pixels()
    assert :ok = wheel(r, 0, 105, 10, 40)
    assert_receive {:application, {:outer, %{y: 0.5}}}
  end
end
