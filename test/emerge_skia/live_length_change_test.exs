defmodule EmergeSkia.LiveLengthChangeTest do
  use ExUnit.Case, async: false
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp tree(length, child) do
    row([key(:root), width(px(600)), height(px(60))], [
      el(
        [
          key(:target),
          Animation.change([width(length)], 1000, :linear),
          height(fill()),
          Font.size(20),
          Background.color(:red),
          Interactive.mouse_over([Background.color(:blue)]),
          Event.on_mouse_enter(:entered)
        ],
        child
      ),
      el([key(:peer), width(fill()), height(fill())], none())
    ])
  end

  test "a public pixel-to-fill change advances real actor hit geometry" do
    changes(fn -> tree(px(40), none()) end, fn -> tree(fill(), none()) end, 200)
  end

  test "permissive submission retains a qualified fill-width change" do
    changes(fn -> tree(px(40), none()) end, fn -> tree(fill(), none()) end, 200, :warn_and_skip)
  end

  test "unchanged content width policy animates a descendant-only text update" do
    changes(
      fn -> tree(content(), text("S")) end,
      fn -> tree(content(), text("Something")) end,
      50
    )
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} respects the jump from layout scale to regular paint scale" do
      scene = fn anim ->
        row([key(:root), width(px(100)), height(px(50))], [
          el([key(:owner), width(px(40)), height(px(20)), Background.color(:red), anim], none()),
          el([key(:peer), width(px(12)), height(px(10)), Background.color(:blue)], none())
        ])
      end

      opening = Animation.animate_enter([[scale(1)], [scale(2)]], 500, :linear)
      follow = Animation.animate([[Transform.scale(0.5)], [Transform.scale(1)]], 500, :linear)

      {pid, _} =
        Headless.mount({100, 50}, fn -> scene.(opening) end, [],
          unsupported_features: unquote(policy)
        )

      pixel = fn data, x, y -> binary_part(data, (100 * y + x) * 4, 4) end
      red = <<255, 0, 0, 255>>
      blue = <<0, 0, 255, 255>>
      clear = <<0, 0, 0, 0>>
      Headless.pixels_matching(&(pixel.(&1, 50, 5) == red))
      send(pid, {:scene, fn -> scene.(follow) end})
      Headless.pixels_matching(&(pixel.(&1, 70, 5) == red))

      Headless.pixels_matching(
        &(pixel.(&1, 40, 5) == blue and pixel.(&1, 5, 10) == clear and pixel.(&1, 20, 10) == red)
      )

      Headless.pixels_matching(&(pixel.(&1, 40, 5) == blue and pixel.(&1, 1, 10) == red))
    end
  end

  defp viewport_lane(:row), do: {{80, 10}, &row/2, &width/1, height(fill()), 4}
  defp viewport_lane(:column), do: {{10, 80}, &column/2, &height/1, width(fill()), 40}

  for policy <- [:reject, :warn_and_skip], axis <- [:row, :column] do
    test "#{policy} keeps both change clocks for a #{axis} share and a pixel cross size" do
      {lane, main, cross} =
        if unquote(axis) == :row,
          do: {&row/2, &width/1, &height/1},
          else: {&column/2, &height/1, &width/1}

      scene = fn goal, change ->
        lengths =
          if goal, do: [main.(fill()), cross.(px(60))], else: [main.(px(12)), cross.(px(12))]

        attrs = if change, do: [Animation.change(lengths, 500, :ease_out)], else: lengths

        lane.([width(px(120)), height(px(120))], [
          el(
            [
              key(:box),
              Background.color(:red),
              Interactive.mouse_over([Background.color(:green)]),
              Interactive.focused([Background.color(:cyan)]),
              Interactive.mouse_down([Background.color(:white)]),
              Event.on_focus(:focus),
              Event.on_click(:box) | attrs
            ],
            none()
          ),
          el([key(:peer), width(fill()), height(fill()), Background.color(:blue)], none())
        ])
      end

      opts = [width: 120, height: 120, otp_app: :emerge]

      for render <- [
            &EmergeSkia.TreeRenderer.render_to_pixels/3,
            &EmergeSkia.TreeRenderer.render_to_png/3
          ] do
        assert render.(scene.(true, true), opts, 5000) == render.(scene.(true, false), opts, 5000)
      end

      {pid, r} =
        Headless.mount({120, 120}, fn -> scene.(false, true) end, [],
          unsupported_features: unquote(policy)
        )

      pixel = fn data, n -> binary_part(data, 4 * (120 * n + n), 4) end
      red = <<255, 0, 0, 255>>
      Headless.pixels_matching(&(pixel.(&1, 11) == red and pixel.(&1, 12) != red))
      send(pid, {:scene, fn -> scene.(true, true) end})
      [box, _] = Headless.accepted_state(pid, 2).vdom.children
      assert %{width: _, height: _} = box.attrs.animate_change
      Headless.pixels_matching(&(pixel.(&1, 24) == red and pixel.(&1, 48) != red))
      Headless.pixels_matching(&(pixel.(&1, 59) == red))
      :ok = Headless.move(r, 54, 54)
      Headless.pixels_matching(&(pixel.(&1, 54) == <<0, 255, 0, 255>>))
      :ok = EmergeSkia.send_input(r, {:key, {:tab, :press, []}})
      assert_receive {:application, :focus}
      Headless.pixels_matching(&(pixel.(&1, 54) == <<0, 255, 255, 255>>))
      :ok = Headless.button(r, :press, 54, 54)
      Headless.pixels_matching(&(pixel.(&1, 54) == <<255, 255, 255, 255>>))
      :ok = Headless.button(r, :release, 54, 54)
      assert_receive {:application, {:box, %{x: 54.0, y: 54.0}}}
    end

    test "#{policy} pays the outer #{axis} its weighted parent’s sampled size" do
      {size, lane, len, cross, stride} = viewport_lane(unquote(axis))

      scene = fn ->
        keys = fn a, b -> Animation.animate([[len.(a)], [len.(b)]], 500, :linear) end
        base = [len.(fill()), cross]

        inner =
          lane.([keys.(fill(1), fill(3)), cross], [
            el([keys.(px(8), fill()), Background.color(:red) | base], none()),
            el([Background.color(:blue) | base], none())
          ])

        lane.([len.(px(80)), cross], [inner, el([Background.color(:green) | base], none())])
      end

      Headless.mount(size, scene, [], unsupported_features: unquote(policy))
      pixel = fn bytes, pos -> binary_part(bytes, pos * stride, 4) end
      red = <<255, 0, 0, 255>>
      blue = <<0, 0, 255, 255>>

      Headless.pixels_matching(
        &(pixel.(&1, 7) == red and pixel.(&1, 8) == blue and pixel.(&1, 40) != blue)
      )

      Headless.pixels_matching(
        &(pixel.(&1, 13) == red and pixel.(&1, 44) == blue and pixel.(&1, 56) != blue)
      )

      Headless.pixels_matching(
        &(pixel.(&1, 29) == red and pixel.(&1, 30) == blue and pixel.(&1, 59) == blue and
            pixel.(&1, 60) != blue)
      )
    end

    test "#{policy} resolves both fill axes together in a #{axis}" do
      lane = if unquote(axis) == :row, do: &row/2, else: &column/2

      scene = fn ->
        box = fn px0, ms ->
          Animation.animate(
            [[width(px(px0)), height(px(px0))], [height(fill()), width(fill())]],
            ms,
            :linear
          )
        end

        lane.([box.(40, 500)], [
          el([Background.color(:red), box.(8, 500)], none()),
          el([Background.color(:blue), width(fill()), height(fill())], none())
        ])
      end

      Headless.mount({80, 80}, scene, [], unsupported_features: unquote(policy))

      pixel = fn bytes, x, y ->
        {i, j} = if unquote(axis) == :row, do: {x, y}, else: {y, x}
        binary_part(bytes, 4 * (j * 80 + i), 4)
      end

      red = <<255, 0, 0, 255>>
      blue = <<0, 0, 255, 255>>
      Headless.pixels_matching(&(pixel.(&1, 7, 7) == red and pixel.(&1, 8, 7) == blue))
      Headless.pixels_matching(&(pixel.(&1, 14, 20) == red and pixel.(&1, 30, 20) == blue))
      Headless.pixels_matching(&(pixel.(&1, 39, 79) == red and pixel.(&1, 40, 79) == blue))
    end

    test "#{policy} starts a shared #{axis} size and alpha change at entrance release" do
      {size, lane, length, cross, stride} = viewport_lane(unquote(axis))

      scene = fn changed ->
        target =
          if changed,
            do: [Animation.change([length.(px(24)), Transform.alpha(0.2)], 500, :linear)],
            else: [length.(px(8)), Transform.alpha(1)]

        lane.([length.(px(80)), cross], [
          el(
            [
              key(:owner),
              cross,
              Background.color(:red),
              Animation.animate_enter(
                [[length.(px(8)), Transform.alpha(0)], [length.(fill()), Transform.alpha(1)]],
                500,
                :linear
              )
              | target
            ],
            none()
          ),
          el(
            [
              key(:peer),
              cross,
              length.(fill()),
              Background.color(:blue),
              Animation.animate([[length.(px(8))], [length.(fill())]], 1000, :linear)
            ],
            none()
          )
        ])
      end

      {pid, _} =
        Headless.mount(size, fn -> scene.(false) end, [], unsupported_features: unquote(policy))

      pixel = fn pixels, pos -> binary_part(pixels, pos * stride, 4) end
      blue = <<0, 0, 255, 255>>

      Headless.pixels_matching(fn pixels ->
        <<_, _, _, a>> = pixel.(pixels, 0)
        a in 45..149 and pixel.(pixels, 32) != blue
      end)

      send(pid, {:scene, fn -> scene.(true) end})
      Headless.pixels_matching(&(pixel.(&1, 39) == <<255, 0, 0, 255>> and pixel.(&1, 40) == blue))

      Headless.pixels_matching(fn pixels ->
        <<_, _, _, a>> = pixel.(pixels, 0)
        a in 125..180 and pixel.(pixels, 35) == blue and pixel.(pixels, 76) != blue
      end)

      Headless.pixels_matching(
        &(pixel.(&1, 23) == <<51, 0, 0, 51>> and pixel.(&1, 24) == blue and pixel.(&1, 79) == blue)
      )
    end

    test "#{policy} returns to base opacity while the #{axis} peer is still growing" do
      {size, lane, length, cross, stride} = viewport_lane(unquote(axis))

      scene = fn ->
        lane.([length.(px(80)), cross], [
          el(
            [
              cross,
              length.(fill()),
              Background.color(:red),
              Transform.alpha(0.25),
              Animation.animate_enter(
                [[length.(px(8)), Transform.alpha(0.1)], [length.(fill()), Transform.alpha(0.9)]],
                500,
                :linear
              )
            ],
            none()
          ),
          el(
            [
              cross,
              length.(fill()),
              Background.color(:blue),
              Animation.animate([[length.(px(8))], [length.(fill())]], 1000, :linear)
            ],
            none()
          )
        ])
      end

      Headless.mount(size, scene, [], unsupported_features: unquote(policy))
      pixel = fn pixels, pos -> binary_part(pixels, pos * stride, 4) end
      blue = <<0, 0, 255, 255>>
      assert pixel.(Headless.pixels(), 0) == <<26, 0, 0, 26>>
      held = fn frame -> pixel.(frame, 39) == <<64, 0, 0, 64>> and pixel.(frame, 40) == blue end
      Headless.pixels_matching(&(held.(&1) and pixel.(&1, 68) == blue and pixel.(&1, 76) != blue))
      Headless.pixels_matching(&(held.(&1) and pixel.(&1, 79) == blue))
    end

    test "#{policy} starts regular opacity and size together after the #{axis} entrance" do
      {size, lane, length, cross, stride} = viewport_lane(unquote(axis))

      scene = fn ->
        lane.([length.(px(80)), cross], [
          el(
            [
              length.(fill()),
              cross,
              Background.color(:red),
              Animation.animate_enter(
                [[length.(px(8)), Transform.alpha(0)], [length.(fill()), Transform.alpha(1)]],
                500,
                :linear
              ),
              Animation.animate(
                [[length.(fill()), Transform.alpha(1)], [length.(px(8)), Transform.alpha(0.2)]],
                500,
                :linear
              )
            ],
            none()
          ),
          el(
            [
              length.(fill()),
              cross,
              Background.color(:blue),
              Animation.animate([[length.(px(8))], [length.(fill())]], 1000, :linear)
            ],
            none()
          )
        ])
      end

      Headless.mount(size, scene, [], unsupported_features: unquote(policy))
      pixel = fn pixels, pos -> binary_part(pixels, pos * stride, 4) end
      blue = <<0, 0, 255, 255>>
      assert pixel.(Headless.pixels(), 10) == blue
      Headless.pixels_matching(&(pixel.(&1, 39) == <<255, 0, 0, 255>>))

      Headless.pixels_matching(fn pixels ->
        <<_, _, _, a>> = pixel.(pixels, 0)
        a in 115..190 and pixel.(pixels, 34) == blue and pixel.(pixels, 70) != blue
      end)

      Headless.pixels_matching(
        &(pixel.(&1, 7) == <<51, 0, 0, 51>> and pixel.(&1, 8) == blue and pixel.(&1, 79) == blue)
      )
    end

    test "#{policy} animates a weighted change in a viewport-filling #{axis}" do
      {size, lane, length, cross, stride} = viewport_lane(unquote(axis))

      scene = fn weight ->
        lane.([width(fill()), height(fill())], [
          el(
            [
              cross,
              Animation.change([length.(fill(weight))], 450, :linear),
              Background.color(:red)
            ],
            none()
          ),
          el([width(fill()), height(fill()), Background.color(:blue)], none())
        ])
      end

      {pid, _} =
        Headless.mount(size, fn -> scene.(1) end, [], unsupported_features: unquote(policy))

      red? = fn pixels, pos -> binary_part(pixels, pos * stride, 4) == <<255, 0, 0, 255>> end
      initial = Headless.pixels()
      assert red?.(initial, 39)
      refute red?.(initial, 40)
      send(pid, {:scene, fn -> scene.(3) end})
      Headless.pixels_matching(&(red?.(&1, 43) and not red?.(&1, 56)))
      Headless.pixels_matching(&(red?.(&1, 59) and not red?.(&1, 60)))
    end
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} changes a pixel height to a weighted Column allocation" do
      scene = fn h ->
        column([width(px(10)), height(px(80))], [
          el(
            [width(fill()), Animation.change([height(h)], 450, :linear), Background.color(:red)],
            none()
          ),
          el([width(fill()), height(fill()), Background.color(:blue)], none())
        ])
      end

      {pid, _} =
        Headless.mount({10, 80}, fn -> scene.(px(8)) end, [],
          unsupported_features: unquote(policy)
        )

      pixel = fn p, y -> binary_part(p, 40 * y, 4) end
      assert pixel.(Headless.pixels(), 8) == <<0, 0, 255, 255>>
      send(pid, {:scene, fn -> scene.(fill(3)) end})

      Headless.pixels_matching(fn p ->
        pixel.(p, 20) == <<255, 0, 0, 255>> and pixel.(p, 50) == <<0, 0, 255, 255>>
      end)

      Headless.pixels_matching(fn p ->
        pixel.(p, 59) == <<255, 0, 0, 255>> and pixel.(p, 60) == <<0, 0, 255, 255>>
      end)
    end

    test "#{policy} samples a Row against its Column’s inner width before splitting fill" do
      parent = Animation.animate([[width(px(40))], [width(fill())]], 900, :linear)
      child = Animation.animate([[width(px(8))], [width(fill())]], 450, :linear)

      tree =
        column([width(px(84)), height(fill()), padding_xy(2, 0)], [
          row([width(fill()), height(fill()), parent], [
            el([width(fill()), height(fill()), Background.color(:red), child], none()),
            el([width(fill()), height(fill()), Background.color(:blue)], none())
          ])
        ])

      Headless.mount({120, 10}, fn -> tree end, [], unsupported_features: unquote(policy))

      edges = fn p ->
        for ink <- [<<255, 0, 0, 255>>, <<0, 0, 255, 255>>],
            do: Enum.count(0..119, &(binary_part(p, 4 * &1, 4) == ink))
      end

      Headless.pixels_matching(fn p ->
        case edges.(p) do
          [a, b] -> a in 30..37 and abs(a - b) <= 1
        end
      end)

      Headless.pixels_matching(fn p -> edges.(p) == [40, 40] end)
    end

    for axis <- [:width, :height] do
      test "#{policy} gives unrelated cross-axis #{axis} loops separate clocks" do
        {wrap, dim, cross, _, _} = orientation(unquote(axis))

        {host, view} =
          if unquote(axis) == :width, do: {&column/2, {80, 10}}, else: {&row/2, {10, 80}}

        band =
          wrap.(
            [
              dim.(fill()),
              cross.(px(5)),
              Animation.animate([[dim.(px(40))], [dim.(fill())]], 1000, :linear, :loop)
            ],
            [
              el(
                [
                  dim.(fill()),
                  cross.(fill()),
                  Background.color(:red),
                  Animation.animate([[dim.(px(8))], [dim.(fill())]], 400, :linear)
                ],
                none()
              ),
              el([dim.(fill()), cross.(fill()), Background.color(:blue)], none())
            ]
          )

        free =
          el(
            [
              dim.(fill()),
              cross.(px(5)),
              Background.color(:green),
              Animation.animate([[dim.(px(20))], [dim.(fill())]], 2000, :linear, :loop)
            ],
            none()
          )

        Headless.mount(view, fn -> host.([width(fill()), height(fill())], [band, free]) end, [],
          unsupported_features: unquote(policy)
        )

        matches = fn rr, gg ->
          Headless.pixels_matching(fn p ->
            edge = fn off, ink ->
              Enum.count(0..79, fn i ->
                {x, y} = if unquote(axis) == :width, do: {i, off}, else: {off, i}
                binary_part(p, 4 * (elem(view, 0) * y + x), 4) == ink
              end)
            end

            r = edge.(2, <<255, 0, 0, 255>>)
            b = edge.(2, <<0, 0, 255, 255>>)
            g = edge.(7, <<0, 255, 0, 255>>)
            r in rr and g in gg and abs(r - b) <= 1
          end)
        end

        matches.(30..36, 35..45)
        # Only the shorter parent wraps. The finite child follows its new share.
        matches.(20..26, 50..60)
      end

      test "#{policy} a fixed #{axis} reoffer moves an early finisher until its peer's deadline" do
        {wrap, dim, cross, _, stride} = orientation(unquote(axis))
        view = if unquote(axis) == :width, do: {120, 10}, else: {10, 120}

        scene = fn extent ->
          kids =
            for {ink, ms} <- [{:red, 550}, {:blue, 1100}],
                do:
                  el(
                    [
                      dim.(fill()),
                      cross.(fill()),
                      Background.color(ink),
                      Animation.animate([[dim.(px(8))], [dim.(fill())]], ms, :linear)
                    ],
                    none()
                  )

          wrap.([dim.(px(extent)), cross.(fill())], kids)
        end

        {pid, _} =
          Headless.mount(view, fn -> scene.(80) end, [], unsupported_features: unquote(policy))

        check = fn rr, bb ->
          Headless.pixels_matching(fn p ->
            edge = fn ink ->
              Enum.count(0..119, fn i -> binary_part(p, stride * i, 4) == ink end)
            end

            edge.(<<255, 0, 0, 255>>) in rr and edge.(<<0, 0, 255, 255>>) in bb
          end)
        end

        check.(40..40, 24..27)
        send(pid, {:scene, fn -> scene.(120) end})
        check.(42..49, 27..46)
        check.(60..60, 60..60)
      end

      test "#{policy} withdrawing a held #{axis} gives space back to the passive fill" do
        {wrap, dim, cross, view, stride} = orientation(unquote(axis))

        scene = fn held ->
          for {base, goal, ms, ink} <- [
                {if(held, do: fill(3), else: px(6)), fill(3), if(held, do: 550), :red},
                {fill(), fill(), 1100, :green},
                {fill(), fill(), nil, :blue}
              ] do
            run =
              if ms, do: [Animation.animate([[dim.(px(8))], [dim.(goal)]], ms, :linear)], else: []

            el([dim.(base), cross.(fill()), Background.color(ink) | run], none())
          end
          |> then(&wrap.([dim.(px(80)), cross.(fill())], &1))
        end

        {pid, _} =
          Headless.mount(view, fn -> scene.(true) end, [], unsupported_features: unquote(policy))

        check = fn red, blue ->
          Headless.pixels_matching(fn p ->
            edge = fn ink ->
              Enum.count(0..79, fn i -> binary_part(p, stride * i, 4) == ink end)
            end

            edge.(<<255, 0, 0, 255>>) == red and edge.(<<0, 0, 255, 255>>) in blue
          end)
        end

        check.(48, 18..21)
        send(pid, {:scene, fn -> scene.(false) end})
        check.(6, 58..63)
        check.(6, 44..52)
        check.(6, 37..37)
      end

      test "#{policy} reserves the finite #{axis} peer's last pixel key" do
        finite_pair(unquote(axis), unquote(policy), [{px(8), fill()}, {px(8), px(20)}], [
          {27..40, 10..12},
          {60..60, 14..17},
          {60..60, 20..20}
        ])
      end

      test "#{policy} releases #{axis} into the changing residual beside a pixel loop" do
        finite_pair(
          unquote(axis),
          unquote(policy),
          [{px(8), fill()}, {px(8), px(20)}],
          [
            {27..41, 9..13},
            {61..64, 16..19},
            {69..72, 8..11}
          ],
          :loop
        )
      end

      test "#{policy} forecasts a looping #{axis} fill and releases only its finite sibling" do
        finite_pair(
          unquote(axis),
          unquote(policy),
          [{px(8), fill()}, {px(8), fill()}],
          [
            {25..38, 15..24},
            {48..55, 24..32},
            {40..46, 34..40},
            {67..72, 8..13}
          ],
          :loop
        )
      end

      test "#{policy} uses a real cross offer for a finite/looping #{axis} pair" do
        finite_pair(
          unquote(axis),
          unquote(policy),
          [{px(8), fill()}, {px(8), fill()}],
          [{25..38, 15..24}, {48..55, 24..32}, {40..46, 34..40}, {67..72, 8..13}],
          :loop,
          :offered
        )
      end

      test "#{policy} swaps fill and pixel #{axis} allocation roles" do
        finite_pair(unquote(axis), unquote(policy), [{fill(3), px(8)}, {px(8), fill()}], [
          {32..50, 18..29},
          {8..8, 40..52},
          {8..8, 72..72}
        ])
      end

      test "#{policy} releases both #{axis} fills to literal goals with free space left over" do
        finite_pair(unquote(axis), unquote(policy), [{fill(3), px(8)}, {fill(), px(4)}], [
          {27..40, 15..18},
          {8..8, 9..12},
          {8..8, 4..4}
        ])
      end

      test "#{policy} does not wait for a paint-only #{axis} peer before holding the finite fill" do
        {wrap, dim, cross, view, stride} = orientation(unquote(axis))
        finite = Animation.animate([[dim.(px(8))], [dim.(fill())]], 600, :linear)

        paint =
          Animation.animate(
            [[Transform.alpha(1.0)], [Transform.alpha(0.25)]],
            400,
            :linear,
            :loop
          )

        tree =
          wrap.([dim.(px(80)), cross.(fill())], [
            el([dim.(fill()), cross.(fill()), Background.color(:red), finite], none()),
            el([dim.(fill()), cross.(fill()), Background.color(:blue), paint], none())
          ])

        Headless.mount(view, fn -> tree end, [], unsupported_features: unquote(policy))

        matches = fn rr, aa ->
          Headless.pixels_matching(fn p ->
            edge =
              Enum.count(0..79, fn i -> binary_part(p, stride * i, 4) == <<255, 0, 0, 255>> end)

            edge in rr and :binary.at(p, 70 * stride + 3) in aa
          end)
        end

        matches.(15..30, 70..230)
        matches.(40..40, 66..130)
        matches.(40..40, 205..255)
      end

      test "#{policy} resolves a viewport #{axis} fill key before the child changes segment" do
        {wrap, dim, cross, view, stride} = orientation(unquote(axis))

        parent =
          Animation.animate([[dim.(fill())], [dim.(px(40))], [dim.(px(80))]], 1100, :linear)

        child = Animation.animate([[dim.(px(8))], [dim.(px(8))], [dim.(fill())]], 1100, :linear)

        tree =
          wrap.([dim.(px(72)), cross.(fill()), parent], [
            el([dim.(fill()), cross.(fill()), child, Background.color(:red)], none()),
            el([dim.(fill()), cross.(fill()), Background.color(:blue)], none())
          ])

        Headless.mount(view, fn -> tree end, [], unsupported_features: unquote(policy))
        pixel = fn p, n -> binary_part(p, n * stride, 4) end

        Headless.pixels_matching(fn p ->
          pixel.(p, 7) == <<255, 0, 0, 255>> and pixel.(p, 8) == <<0, 0, 255, 255>> and
            pixel.(p, 48) == <<0, 0, 0, 0>>
        end)

        Headless.pixels_matching(fn p ->
          pixel.(p, 15) == <<255, 0, 0, 255>> and pixel.(p, 35) == <<0, 0, 255, 255>> and
            pixel.(p, 70) == <<0, 0, 0, 0>>
        end)

        Headless.pixels_matching(fn p ->
          pixel.(p, 39) == <<255, 0, 0, 255>> and pixel.(p, 40) == <<0, 0, 255, 255>> and
            pixel.(p, 79) == <<0, 0, 255, 255>>
        end)
      end

      test "#{policy} follows a moving pixel #{axis} offer after the child finishes" do
        {wrap, dim, cross, view, stride} = orientation(unquote(axis))
        parent = Animation.animate([[dim.(px(40))], [dim.(px(80))]], 960, :linear)
        child = Animation.animate([[dim.(px(8))], [dim.(fill())]], 320, :linear)

        tree =
          wrap.([dim.(fill()), cross.(fill()), parent], [
            el([dim.(fill()), cross.(fill()), child, Background.color(:red)], none()),
            el([dim.(fill()), cross.(fill()), Background.color(:blue)], none())
          ])

        Headless.mount(view, fn -> tree end, [], unsupported_features: unquote(policy))
        pixel = fn p, n -> binary_part(p, n * stride, 4) end

        Headless.pixels_matching(fn p ->
          pixel.(p, 24) == <<255, 0, 0, 255>> and pixel.(p, 34) == <<0, 0, 255, 255>> and
            pixel.(p, 70) == <<0, 0, 0, 0>>
        end)

        Headless.pixels_matching(fn p ->
          pixel.(p, 39) == <<255, 0, 0, 255>> and pixel.(p, 40) == <<0, 0, 255, 255>> and
            pixel.(p, 79) == <<0, 0, 255, 255>>
        end)
      end

      test "#{policy} reoffers a fill-sized regular #{axis} pool after a wrapper edit" do
        {wrap, dim, cross, view, stride} = orientation(unquote(axis))
        run = Animation.animate([[dim.(px(8))], [dim.(fill(3))]], 480, :linear)

        scene = fn extent ->
          el(
            [dim.(px(extent)), cross.(fill())],
            wrap.([dim.(fill()), cross.(fill())], [
              el([dim.(px(8)), cross.(fill()), run, Background.color(:red)], none()),
              el([dim.(fill()), cross.(fill()), Background.color(:blue)], none())
            ])
          )
        end

        {pid, _} =
          Headless.mount(view, fn -> scene.(80) end, [], unsupported_features: unquote(policy))

        pixel = fn p, n -> binary_part(p, n * stride, 4) end

        Headless.pixels_matching(fn p ->
          pixel.(p, 15) == <<255, 0, 0, 255>> and pixel.(p, 50) == <<0, 0, 255, 255>>
        end)

        Headless.pixels_matching(fn p ->
          pixel.(p, 59) == <<255, 0, 0, 255>> and pixel.(p, 60) == <<0, 0, 255, 255>>
        end)

        send(pid, {:scene, fn -> scene.(64) end})

        Headless.pixels_matching(fn p ->
          pixel.(p, 47) == <<255, 0, 0, 255>> and pixel.(p, 48) == <<0, 0, 255, 255>> and
            pixel.(p, 64) == <<0, 0, 0, 0>>
        end)
      end

      test "#{policy} holds the final weighted #{axis} charge instead of taking the residual" do
        {wrap, dim, cross, view, stride} = orientation(unquote(axis))

        children =
          for {from, to, ms, color} <- [
                {fill(1), fill(3), 400, :red},
                {px(8), fill(), 1000, :blue}
              ] do
            run = Animation.animate([[dim.(from)], [dim.(to)]], ms, :linear)
            el([dim.(to), cross.(fill()), run, Background.color(color)], none())
          end

        tree = wrap.([dim.(px(80)), cross.(px(10))], children)
        Headless.mount(view, fn -> tree end, [], unsupported_features: unquote(policy))
        pixel = fn p, n -> binary_part(p, n * stride, 4) end
        # First charge is near 72, then shrinks to 60. At the early finish
        # the slow sibling is still short of 20; a released fill would hide the gap.
        Headless.pixels_matching(fn p -> pixel.(p, 68) == <<255, 0, 0, 255>> end)

        Headless.pixels_matching(fn p ->
          pixel.(p, 59) == <<255, 0, 0, 255>> and pixel.(p, 60) == <<0, 0, 255, 255>> and
            pixel.(p, 77) == <<0, 0, 0, 0>>
        end)

        Headless.pixels_matching(fn p ->
          pixel.(p, 59) == <<255, 0, 0, 255>> and pixel.(p, 60) == <<0, 0, 255, 255>> and
            pixel.(p, 79) == <<0, 0, 255, 255>>
        end)
      end

      test "#{policy} turns a three-key #{axis} and reanchors its fill sibling" do
        {wrap, dim, cross, _, _} = orientation(unquote(axis))
        {view, stride} = if unquote(axis) == :width, do: {{600, 10}, 4}, else: {{10, 600}, 40}

        kids =
          for {keys, ink} <- [{[px(40), fill(), px(40)], :red}, {[px(40), fill()], :blue}] do
            run = Animation.animate(Enum.map(keys, &[dim.(&1)]), 1200, :linear)
            el([dim.(List.last(keys)), cross.(fill()), Background.color(ink), run], none())
          end

        Headless.mount(view, fn -> wrap.([dim.(px(600)), cross.(fill())], kids) end, [],
          unsupported_features: unquote(policy)
        )

        edges = fn p ->
          for ink <- [<<255, 0, 0, 255>>, <<0, 0, 255, 255>>],
              do: Enum.count(0..599, fn n -> binary_part(p, n * stride, 4) == ink end)
        end

        for {a, b} <- [{270..300, 150..195}, {150..190, 325..401}, {40..40, 560..560}] do
          Headless.pixels_matching(fn p ->
            [red, blue] = edges.(p)
            red in a and blue in b
          end)
        end
      end

      test "#{policy} repeats a fill #{axis} source against the continuing sibling" do
        {wrap, dim, cross, _, _} = orientation(unquote(axis))
        {view, stride} = if unquote(axis) == :width, do: {{600, 10}, 4}, else: {{10, 600}, 40}

        kids =
          for {from, to, ms, count, ink} <- [
                {fill(), fill(3), 900, 2, :red},
                {px(40), fill(), 2700, :once, :blue}
              ] do
            run = Animation.animate([[dim.(from)], [dim.(to)]], ms, :linear, count)
            el([dim.(to), cross.(fill()), run, Background.color(ink)], none())
          end

        Headless.mount(view, fn -> wrap.([dim.(px(600)), cross.(fill())], kids) end, [],
          unsupported_features: unquote(policy)
        )

        edges = fn p ->
          for ink <- [<<255, 0, 0, 255>>, <<0, 0, 255, 255>>],
              do: Enum.count(0..599, fn n -> binary_part(p, n * stride, 4) == ink end)
        end

        Headless.pixels_matching(fn p ->
          [a, b] = edges.(p)
          a in 451..485 and b in 63..78
        end)

        # On the second interval A is back above 510, but not back at 560.
        # B and the unallocated tail distinguish it from a repeat of cycle one.
        Headless.pixels_matching(fn p ->
          [a, b] = edges.(p)
          a in 510..522 and b in 77..84 and a + b < 599
        end)

        Headless.pixels_matching(fn p -> edges.(p) == [450, 150] end, 3000)
      end

      test "#{policy} resets a finite #{axis} run without restarting its peer" do
        {wrap, dim, cross, view, stride} = orientation(unquote(axis))

        children =
          for {ms, repeat, ink} <- [{480, 2, :red}, {1440, :once, :blue}] do
            run = Animation.animate([[dim.(px(8))], [dim.(fill())]], ms, :linear, repeat)
            el([dim.(fill()), cross.(fill()), run, Background.color(ink)], none())
          end

        Headless.mount(view, fn -> wrap.([dim.(px(80)), cross.(fill())], children) end, [],
          unsupported_features: unquote(policy)
        )

        pixel = fn p, n -> binary_part(p, n * stride, 4) end
        # First A grows past 29. After wrap it shrinks below 16, while B
        # covers 29 (impossible if it restarted too). A then finishes and holds.
        Headless.pixels_matching(fn p -> pixel.(p, 29) == <<255, 0, 0, 255>> end)

        Headless.pixels_matching(fn p ->
          pixel.(p, 16) == <<0, 0, 255, 255>> and pixel.(p, 29) == <<0, 0, 255, 255>> and
            pixel.(p, 40) == <<0, 0, 0, 0>>
        end)

        Headless.pixels_matching(fn p ->
          pixel.(p, 39) == <<255, 0, 0, 255>> and pixel.(p, 40) == <<0, 0, 255, 255>> and
            pixel.(p, 78) == <<0, 0, 0, 0>>
        end)

        Headless.pixels_matching(fn p ->
          pixel.(p, 39) == <<255, 0, 0, 255>> and pixel.(p, 79) == <<0, 0, 255, 255>>
        end)
      end

      test "#{policy} holds one regular #{axis} charge while the other finishes" do
        {wrap, dim, cross, view, stride} = orientation(unquote(axis))

        children =
          for {goal, ms, color} <- [{fill(3), 320, :red}, {fill(), 960, :blue}] do
            run = Animation.animate([[dim.(px(8))], [dim.(goal)]], ms, :linear)
            el([dim.(goal), cross.(fill()), run, Background.color(color)], none())
          end

        tree = wrap.([dim.(px(80)), cross.(px(10))], children)
        Headless.mount(view, fn -> tree end, [], unsupported_features: unquote(policy))
        pixel = fn p, n -> binary_part(p, n * stride, 4) end

        Headless.pixels_matching(fn p ->
          pixel.(p, 59) == <<255, 0, 0, 255>> and pixel.(p, 60) == <<0, 0, 255, 255>> and
            pixel.(p, 76) == <<0, 0, 0, 0>>
        end)

        Headless.pixels_matching(fn p ->
          pixel.(p, 59) == <<255, 0, 0, 255>> and pixel.(p, 79) == <<0, 0, 255, 255>>
        end)
      end

      test "#{policy} accounts for a static capped peer in the regular #{axis} pool" do
        {wrap, dim, cross, view, stride} = orientation(unquote(axis))
        run = Animation.animate([[dim.(px(8))], [dim.(fill())]], 420, :linear)

        tree =
          wrap.([dim.(px(80)), cross.(px(10))], [
            el([dim.(px(8)), cross.(fill()), run, Background.color(:red)], none()),
            el([dim.(min(px(20), fill(3))), cross.(fill()), Background.color(:green)], none()),
            el([dim.(fill()), cross.(fill()), Background.color(:blue)], none())
          ])

        Headless.mount(view, fn -> tree end, [], unsupported_features: unquote(policy))
        pixel = fn p, n -> binary_part(p, n * stride, 4) end

        Headless.pixels_matching(fn p ->
          pixel.(p, 12) == <<255, 0, 0, 255>> and pixel.(p, 24) != <<255, 0, 0, 255>>
        end)

        Headless.pixels_matching(fn p ->
          pixel.(p, 29) == <<255, 0, 0, 255>> and pixel.(p, 30) != <<255, 0, 0, 255>> and
            pixel.(p, 49) != <<0, 0, 255, 255>> and pixel.(p, 50) == <<0, 0, 255, 255>>
        end)
      end

      test "#{policy} presents a narrow middle #{axis} before the wide terminal key" do
        {wrap, dim, cross, view, stride} = orientation(unquote(axis))

        run =
          Animation.animate(Enum.map([fill(), px(8), fill(3)], &[dim.(&1)]), 640, :ease_in_out)

        tree =
          wrap.([dim.(px(80)), cross.(px(10))], [
            el([dim.(px(32)), cross.(fill()), Background.color(:red), run], none()),
            el([dim.(fill()), cross.(fill()), Background.color(:blue)], none())
          ])

        Headless.mount(view, fn -> tree end, [], unsupported_features: unquote(policy))

        Headless.pixels_matching(fn p ->
          binary_part(p, 7 * stride, 4) == <<255, 0, 0, 255>> and
            binary_part(p, 12 * stride, 4) == <<0, 0, 255, 255>>
        end)

        Headless.pixels_matching(fn p ->
          binary_part(p, 59 * stride, 4) == <<255, 0, 0, 255>> and
            binary_part(p, 60 * stride, 4) == <<0, 0, 255, 255>>
        end)
      end

      test "#{policy} resolves a natural #{axis} key from its child, including a patch after completion" do
        {wrap, dim, cross, view, stride} = orientation(unquote(axis))
        run = Animation.animate([[dim.(fill())], [dim.(content())]], 480, :linear)

        scene = fn extent ->
          wrap.([dim.(px(80)), cross.(px(10))], [
            el(
              [dim.(content()), cross.(fill()), Background.color(:red), run],
              el([dim.(px(extent)), cross.(fill())], none())
            ),
            el([dim.(fill()), cross.(fill()), Background.color(:blue)], none())
          ])
        end

        {pid, _} =
          Headless.mount(view, fn -> scene.(8) end, [], unsupported_features: unquote(policy))

        edge = fn left, right ->
          Headless.pixels_matching(fn p ->
            binary_part(p, stride * left, 4) == <<255, 0, 0, 255>> and
              binary_part(p, stride * right, 4) == <<0, 0, 255, 255>>
          end)
        end

        edge.(12, 36)
        edge.(7, 8)
        send(pid, {:scene, fn -> scene.(24) end})
        edge.(23, 24)
      end

      test "#{policy} delivers an intermediate regular weighted #{axis} and the jointly allocated endpoint" do
        {wrap, dim, cross, view, stride} = orientation(unquote(axis))

        run = Animation.animate([[dim.(fill())], [dim.(fill(3))]], 480, :linear)

        tree =
          wrap.([dim.(px(80)), cross.(px(10))], [
            el([dim.(px(8)), cross.(fill()), Background.color(:red), run], none()),
            el([width(fill()), height(fill()), Background.color(:blue)], none())
          ])

        Headless.mount(view, fn -> tree end, [], unsupported_features: unquote(policy))
        sample = fn p, x -> binary_part(p, stride * x, 4) end

        Headless.pixels_matching(fn p ->
          sample.(p, 40) == <<255, 0, 0, 255>> and sample.(p, 54) == <<0, 0, 255, 255>>
        end)

        Headless.pixels_matching(fn p ->
          sample.(p, 59) == <<255, 0, 0, 255>> and sample.(p, 60) == <<0, 0, 255, 255>>
        end)
      end
    end
  end

  defp orientation(:width), do: {&row/2, &width/1, &height/1, {80, 10}, 4}
  defp orientation(:height), do: {&column/2, &height/1, &width/1, {10, 80}, 40}

  defp changes(initial, edited, x, policy \\ :reject) do
    {pid, renderer} =
      Headless.mount({600, 60}, initial, [:pointer_move], unsupported_features: policy)

    before = Headless.pixels()
    :ok = Headless.move(renderer, x, 30)
    assert_receive {:raw, {:pointer_move, _}}
    refute_receive {:application, {:entered, _}}
    send(pid, {:scene, edited})
    # A symbolic switch would skip every intermediate width. Observe the edge
    # on actual frames; never prescribe times to the animation clock.
    width = fn pixels ->
      for(<<r, g, b, 255 <- binary_part(pixels, 600 * 4, 600 * 4)>>, {r, g, b} == {255, 0, 0},
        do: 1
      )
      |> length()
    end

    deadline = System.monotonic_time(:millisecond) + 2000
    advance(x, width, width.(before), false, deadline)
    assert_receive {:application, {:entered, %{x: _, y: _}}}, 500
  end

  defp advance(x, width, initial, intermediate?, deadline) do
    pixels = Headless.pixels(Kernel.max(deadline - System.monotonic_time(:millisecond), 0))

    if binary_part(pixels, (30 * 600 + x) * 4, 4) == <<0, 0, 255, 255>> do
      assert intermediate?, "jumped to hover without rendering an intermediate width"
    else
      w = width.(pixels)
      assert System.monotonic_time(:millisecond) < deadline
      advance(x, width, initial, intermediate? or (initial < w and w < x), deadline)
    end
  end

  defp finite_pair(axis, policy, keys, checks, blue_repeat \\ :once, site \\ :fixed) do
    {wrap, dim, cross, view, stride} = orientation(axis)

    tree = fn active ->
      kids =
        for {{first, last}, {ink, duration}} <- Enum.zip(keys, [{:red, 550}, {:blue, 1100}]) do
          run =
            if active,
              do: [
                Animation.animate(
                  [[dim.(first)], [dim.(last)]],
                  duration,
                  :linear,
                  if(ink == :blue, do: blue_repeat, else: :once)
                )
              ],
              else: []

          el(
            [
              dim.(if(active, do: last, else: first)),
              cross.(fill()),
              Background.color(ink) | run
            ],
            none()
          )
        end

      if site == :offered do
        host = if axis == :width, do: &column/2, else: &row/2
        host.([dim.(px(80)), cross.(fill())], [wrap.([dim.(fill()), cross.(fill())], kids)])
      else
        wrap.([dim.(px(80)), cross.(fill())], kids)
      end
    end

    opts = [otp_app: :emerge, width: elem(view, 0), height: elem(view, 1)]

    for render <- [
          &EmergeSkia.TreeRenderer.render_to_pixels/3,
          &EmergeSkia.TreeRenderer.render_to_png/3
        ],
        do: assert(render.(tree.(true), opts, 5000) == render.(tree.(false), opts, 5000))

    Headless.mount(view, fn -> tree.(true) end, [], unsupported_features: policy)

    for {rr, bb} <- checks do
      Headless.pixels_matching(fn p ->
        edge = fn ink -> Enum.count(0..79, fn i -> binary_part(p, stride * i, 4) == ink end) end
        edge.(<<255, 0, 0, 255>>) in rr and edge.(<<0, 0, 255, 255>>) in bb
      end)
    end
  end
end
