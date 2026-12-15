defmodule EmergeSkia.IndependentPaintTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless
  alias EmergeSkia.TreeRenderer

  defp row_at(size, paint) do
    row([width(px(80)), height(px(8))], [
      el([height(fill()), Event.on_click(:card) | size ++ paint], none()),
      el([width(fill()), height(fill()), Background.color(:blue)], none())
    ])
  end

  for policy <- [:reject, :warn_and_skip], axis <- [:width, :height] do
    test "#{policy} releases a #{axis} entrance to paint and a deferred resize" do
      {flow, length, cross, shift, {w, h}, point} =
        case unquote(axis) do
          :width -> {&row/2, &width/1, &height/1, &Transform.move_x/1, {100, 8}, {30, 2}}
          :height -> {&column/2, &height/1, &width/1, &Transform.move_y/1, {8, 100}, {2, 30}}
        end

      first = [shift.(8), Background.color(:green)]
      last = [shift.(24), Background.color(:green)]

      card = fn attrs ->
        flow.([width(px(w)), height(px(h))], [
          el([cross.(px(8)), Event.on_click(:card) | attrs], none())
        ])
      end

      scene = fn goal, entering ->
        entrance = Animation.animate_enter([[length.(px(12))], [length.(px(32))]], 650, :linear)

        card.(
          [
            Background.color(:red),
            Animation.change([length.(px(goal))], 400, :linear),
            Animation.animate([first, last], 1200, :linear)
          ] ++ if(entering, do: [entrance], else: [])
        )
      end

      opts = [otp_app: :emerge, width: w, height: h]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3] do
        assert render.(scene.(40, true), opts, 5000) ==
                 render.(card.([length.(px(40)) | first]), opts, 5000)
      end

      {pid, r} =
        Headless.mount({w, h}, fn -> scene.(40, true) end, [],
          unsupported_features: unquote(policy)
        )

      stride = if unquote(axis) == :width, do: 4, else: 4 * w
      pixel = fn p, pos -> :binary.decode_unsigned(binary_part(p, stride * pos, 4)) end
      red = 0xFF0000FF
      green = 0x00FF00FF

      Headless.pixels_matching(
        &(pixel.(&1, 0) == red and pixel.(&1, 11) == red and pixel.(&1, 12) == 0)
      )

      send(pid, {:scene, fn -> scene.(64, false) end})
      Headless.pixels_matching(&(pixel.(&1, 20) == red and pixel.(&1, 32) == 0))
      # Both clocks' first installed pose: green at offset 8, extent 32, not goal 64.
      Headless.pixels_matching(
        &(pixel.(&1, 7) == 0 and pixel.(&1, 8) == green and pixel.(&1, 39) == green and
            pixel.(&1, 40) == 0)
      )

      Headless.pixels_matching(fn p ->
        pixel.(p, 54) == green and pixel.(p, 80) == 0 and pixel.(p, 18) == green
      end)

      Headless.pixels_matching(
        &(pixel.(&1, 23) == 0 and pixel.(&1, 24) == green and pixel.(&1, 87) == green)
      )

      for edge <- [:press, :release], do: Headless.button(r, edge, elem(point, 0), elem(point, 1))
      {x, y} = if unquote(axis) == :width, do: {6.0, 2.0}, else: {2.0, 6.0}
      assert_receive {:application, {:card, %{x: ^x, y: ^y}}}
    end
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} hands a captured vertical translation to an edited goal" do
      make = fn attrs ->
        row([width(px(12)), height(px(64))], [
          el(
            [
              width(px(12)),
              height(px(6)),
              Background.color(:red),
              Event.on_click(:slide) | attrs
            ],
            none()
          )
        ])
      end

      scene = fn y ->
        make.([
          Animation.animate_enter([[Transform.move_y(2)], [Transform.move_y(18)]], 500, :linear),
          Animation.change([Transform.move_y(y)], 400, :linear)
        ])
      end

      opts = [otp_app: :emerge, width: 12, height: 64]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3] do
        assert render.(scene.(30), opts, 5000) ==
                 render.(make.([Transform.move_y(30)]), opts, 5000)
      end

      {pid, r} =
        Headless.mount({12, 64}, fn -> scene.(30) end, [], unsupported_features: unquote(policy))

      at = fn p, y -> binary_part(p, 4 * 12 * y, 4) == <<255, 0, 0, 255>> end
      Headless.pixels_matching(&(at.(&1, 2) and not at.(&1, 8)))
      send(pid, {:scene, fn -> scene.(48) end})
      Headless.pixels_matching(&(at.(&1, 18) and not at.(&1, 24)))
      Headless.pixels_matching(&(at.(&1, 36) and not at.(&1, 48)))
      # A fractional translation can cover the same red pixel before the
      # terminal hit geometry is installed. Check the pick, not just its raster.
      Headless.pixels_matching(fn pixels ->
        if at.(pixels, 48) and not at.(pixels, 47) do
          for edge <- [:press, :release], do: Headless.button(r, edge, 2, 50)
          assert_receive {:application, {:slide, %{x: 2.0, y: local}}}
          local == 2.0
        else
          false
        end
      end)
    end

    test "#{policy} hands off both pixel dimensions and regular paint" do
      first = [Transform.move_x(4), Background.color(:green)]
      last = [Transform.move_x(12), Background.color(:green)]
      card = fn a -> el([Event.on_click(:box) | a], none()) end

      scene = fn w, h ->
        card.([
          Background.color(:red),
          Animation.change([width(px(w))], 200, :linear),
          Animation.change([height(px(h))], 600, :linear),
          Animation.animate([first, last], 800, :linear),
          Animation.animate_enter(
            [[width(px(8)), height(px(6))], [width(px(20)), height(px(12))]],
            500,
            :linear
          )
        ])
      end

      doc = fn e -> row([width(px(80)), height(px(48))], [e]) end
      opts = [otp_app: :emerge, width: 80, height: 48]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3] do
        assert render.(doc.(scene.(24, 18)), opts, 5000) ==
                 render.(doc.(card.([width(px(24)), height(px(18)) | first])), opts, 5000)
      end

      {pid, r} =
        Headless.mount({80, 48}, fn -> doc.(scene.(24, 18)) end, [],
          unsupported_features: unquote(policy)
        )

      pixel = fn p, x, y -> :binary.decode_unsigned(binary_part(p, 4 * (80 * y + x), 4)) end
      red = 0xFF0000FF
      green = 0x00FF00FF

      Headless.pixels_matching(
        &(pixel.(&1, 7, 5) == red and pixel.(&1, 8, 5) == 0 and pixel.(&1, 7, 6) == 0)
      )

      send(pid, {:scene, fn -> doc.(scene.(52, 36)) end})

      Headless.pixels_matching(
        &(pixel.(&1, 4, 0) == green and pixel.(&1, 23, 11) == green and pixel.(&1, 24, 11) == 0 and
            pixel.(&1, 23, 12) == 0)
      )

      # Both goals changed; width finishes while height is still in flight.
      Headless.pixels_matching(&(pixel.(&1, 57, 15) == green and pixel.(&1, 50, 31) == 0))
      Headless.pixels_matching(&(pixel.(&1, 63, 35) == green and pixel.(&1, 11, 0) == 0))
      for edge <- [:press, :release], do: Headless.button(r, edge, 59, 32)
      assert_receive {:application, {:box, %{x: 47.0, y: 32.0}}}
    end

    test "#{policy} starts width and opacity changes at their installed release" do
      first = [Transform.move_x(4), Background.color(:green)]
      last = [Transform.move_x(12), Background.color(:green)]

      card = fn a ->
        row([width(px(80)), height(px(8))], [
          el([height(px(8)), Event.on_click(:fade) | a], none())
        ])
      end

      scene = fn w, a ->
        card.([
          Background.color(:red),
          Animation.change([width(px(w))], 200, :linear),
          Animation.change([Transform.alpha(a)], 600, :ease_in),
          Animation.animate([first, last], 800, :linear),
          Animation.animate_enter(
            [[width(px(8)), Transform.alpha(1.0)], [width(px(20)), Transform.alpha(0.5)]],
            500,
            :linear
          )
        ])
      end

      opts = [otp_app: :emerge, width: 80, height: 8]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3] do
        assert render.(scene.(24, 0.75), opts, 5000) ==
                 render.(card.([width(px(24)), Transform.alpha(0.75) | first]), opts, 5000)
      end

      {pid, r} =
        Headless.mount({80, 8}, fn -> scene.(24, 0.75) end, [],
          unsupported_features: unquote(policy)
        )

      pixel = fn p, x -> binary_part(p, 4 * x, 4) end

      Headless.pixels_matching(
        &(pixel.(&1, 7) == <<255, 0, 0, 255>> and pixel.(&1, 8) == <<0, 0, 0, 0>>)
      )

      send(pid, {:scene, fn -> scene.(52, 1.0) end})
      # Both goals changed: first green output is half opaque, 20px wide.
      Headless.pixels_matching(
        &(pixel.(&1, 4) == <<0, 128, 0, 128>> and pixel.(&1, 23) == <<0, 128, 0, 128>> and
            pixel.(&1, 24) == <<0, 0, 0, 0>>)
      )

      Headless.pixels_matching(fn p ->
        case pixel.(p, 57) do
          <<0, a, 0, a>> when a in 129..200 -> true
          _ -> false
        end
      end)

      Headless.pixels_matching(
        &(pixel.(&1, 63) == <<0, 255, 0, 255>> and pixel.(&1, 11) == <<0, 0, 0, 0>>)
      )

      for edge <- [:press, :release], do: Headless.button(r, edge, 59, 2)
      assert_receive {:application, {:fade, %{x: 47.0, y: 2.0}}}
    end

    for axes <- [[:height], [:width, :height]] do
      test "#{policy} hands off #{inspect(axes)} and opacity without a regular table" do
        axes = unquote(axes)

        size = fn
          :width, n -> width(px(n))
          :height, n -> height(px(n))
        end

        dims = fn w, h ->
          Enum.map(axes, fn axis -> size.(axis, if(axis == :height, do: h, else: w)) end)
        end

        card = fn attrs ->
          attrs = if :width in axes, do: attrs, else: [width(px(52)) | attrs]

          column([width(px(80)), height(px(48))], [
            el([Background.color(:red), Event.on_click(:fade_box) | attrs], none())
          ])
        end

        scene = fn w, h, a ->
          card.(
            [
              Animation.change([Transform.alpha(a)], 600, :ease_in),
              Animation.animate_enter(
                [dims.(8, 6) ++ [Transform.alpha(1.0)], dims.(20, 12) ++ [Transform.alpha(0.5)]],
                500,
                :linear
              )
            ] ++ Enum.map(dims.(w, h), &Animation.change([&1], 300, :linear))
          )
        end

        opts = [otp_app: :emerge, width: 80, height: 48]

        for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3] do
          assert render.(scene.(24, 18, 0.75), opts, 5000) ==
                   render.(card.(dims.(24, 18) ++ [Transform.alpha(0.75)]), opts, 5000)
        end

        {pid, r} =
          Headless.mount({80, 48}, fn -> scene.(24, 18, 0.75) end, [],
            unsupported_features: unquote(policy)
          )

        pixel = fn p, x, y -> binary_part(p, 4 * (80 * y + x), 4) end

        Headless.pixels_matching(
          &(pixel.(&1, 7, 5) == <<255, 0, 0, 255>> and pixel.(&1, 7, 6) == <<0, 0, 0, 0>>)
        )

        send(pid, {:scene, fn -> scene.(52, 36, 1.0) end})
        right = if :width in axes, do: 19, else: 51

        Headless.pixels_matching(
          &(pixel.(&1, right, 11) == <<128, 0, 0, 128>> and
              pixel.(&1, right + 1, 11) == <<0, 0, 0, 0>> and
              pixel.(&1, right, 12) == <<0, 0, 0, 0>>)
        )

        Headless.pixels_matching(&(pixel.(&1, 51, 35) == <<255, 0, 0, 255>>))
        for edge <- [:press, :release], do: Headless.button(r, edge, 50, 34)
        assert_receive {:application, {:fade_box, %{x: 50.0, y: 34.0}}}
      end
    end

    test "#{policy} reconciles solid hover on the installed sliding and resizing card" do
      scene = fn w, dx ->
        card =
          el(
            [
              Animation.change([width(px(w))], 1200, :linear),
              height(px(8)),
              Background.color(:red),
              Animation.animate([[Transform.move_x(0)], [Transform.move_x(dx)]], 1200, :linear),
              Interactive.mouse_over([Background.color(:green)]),
              Interactive.mouse_down([Background.color(:white)]),
              Interactive.focused([Background.color(:blue)]),
              Event.on_focus(:focused),
              Event.on_mouse_enter(:over),
              Event.on_mouse_leave(:out),
              Event.on_click(:card)
            ],
            none()
          )

        row([width(px(80)), height(px(8))], [card])
      end

      opts = [otp_app: :emerge, width: 80, height: 8]

      ordinary =
        row([width(px(80)), height(px(8))], [
          el([width(px(10)), height(px(8)), Background.color(:red)], none())
        ])

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3] do
        assert render.(scene.(10, 48), opts, 5000) == render.(ordinary, opts, 5000)
      end

      {pid, r} =
        Headless.mount({80, 8}, fn -> scene.(10, 0) end, [:pointer_move],
          unsupported_features: unquote(policy)
        )

      pixel = fn p, x -> :binary.decode_unsigned(binary_part(p, 4 * (80 + x), 4)) end
      Headless.pixels_matching(&(pixel.(&1, 9) == 0xFF0000FF and pixel.(&1, 10) == 0))
      :ok = Headless.move(r, 24, 2)
      assert_receive {:raw, {:pointer_move, _}}
      send(pid, {:scene, fn -> scene.(26, 48) end})
      assert_receive {:application, {:over, %{y: 2.0}}}, 2000
      # More than the initial width and less than the final width must be green.
      Headless.pixels_matching(fn p ->
        pixel.(p, 24) == 0x00FF00FF and
          Enum.count(0..79, &(pixel.(p, &1) == 0x00FF00FF)) in 11..25
      end)

      assert_receive {:application, {:out, %{y: 2.0}}}, 2000

      Headless.pixels_matching(
        &(pixel.(&1, 47) == 0 and pixel.(&1, 48) == 0xFF0000FF and pixel.(&1, 73) == 0xFF0000FF)
      )

      assert :ok = EmergeSkia.send_input(r, {:key, {:tab, :press, []}})
      assert_receive {:application, :focused}
      Headless.pixels_matching(&(pixel.(&1, 52) == 0x0000FFFF))

      for {edge, expected} <- [{:press, 0xFFFFFFFF}, {:release, 0x0000FFFF}] do
        Headless.button(r, edge, 52, 2)
        Headless.pixels_matching(&(pixel.(&1, 52) == expected))
      end

      assert_receive {:application, {:card, %{x: 4.0, y: 2.0}}}
    end

    test "#{policy} keeps both change clocks alongside regular paint" do
      first = [Transform.move_x(0), Background.color(:green)]
      last = [Transform.move_x(12), Background.color(:red)]
      rows = Animation.animate([first, last], 250, :linear, :once)

      scene = fn attrs ->
        row([width(px(80)), height(px(32))], [el([Event.on_click(:card) | attrs], none())])
      end

      changes = fn w, h ->
        scene.([
          Animation.change([width(px(w))], 300, :linear),
          Animation.change([height(px(h))], 600, :linear),
          rows
        ])
      end

      opts = [otp_app: :emerge, width: 80, height: 32]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3] do
        assert render.(changes.(20, 8), opts, 5000) ==
                 render.(scene.([width(px(20)), height(px(8)) | first]), opts, 5000)
      end

      {pid, r} =
        Headless.mount({80, 32}, fn -> changes.(20, 8) end, [],
          unsupported_features: unquote(policy)
        )

      red = fn p, x, y -> binary_part(p, 4 * (y * 80 + x), 4) == <<255, 0, 0, 255>> end
      Headless.pixels_matching(fn p -> red.(p, 31, 7) and not red.(p, 32, 7) end)
      send(pid, {:scene, fn -> changes.(48, 24) end})
      # Width has reached its terminal pixel while height is still in flight.
      Headless.pixels_matching(fn p -> red.(p, 59, 12) and not red.(p, 59, 23) end)
      Headless.pixels_matching(fn p -> red.(p, 59, 23) end)
      for edge <- [:press, :release], do: Headless.button(r, edge, 18, 20)
      assert_receive {:application, {:card, %{x: 6.0, y: 20.0}}}
    end

    test "#{policy} keeps the translation's terminal pose while a pixel width changes" do
      first = [Transform.move_x(0), Background.color(:green)]
      last = [Transform.move_x(12), Background.color(:red)]
      paint = Animation.animate([first, last], 250, :linear, :once)
      scene = fn n -> row_at([Animation.change([width(px(n))], 600, :linear)], [paint]) end
      opts = [otp_app: :emerge, width: 80, height: 8]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3] do
        assert render.(scene.(20), opts, 5000) ==
                 render.(row_at([width(px(20))], first), opts, 5000)
      end

      {pid, r} =
        Headless.mount({80, 8}, fn -> scene.(20) end, [], unsupported_features: unquote(policy))

      pixel = fn p, x -> binary_part(p, 4 * (80 + x), 4) end
      red = <<255, 0, 0, 255>>
      blue = <<0, 0, 255, 255>>
      held? = fn p -> pixel.(p, 11) == <<0, 0, 0, 0>> and pixel.(p, 12) == red end
      Headless.pixels_matching(fn p -> held?.(p) and pixel.(p, 20) == blue end)
      send(pid, {:scene, fn -> scene.(48) end})

      Headless.pixels_matching(fn p ->
        held?.(p) and pixel.(p, 24) == red and pixel.(p, 44) == blue
      end)

      Headless.pixels_matching(fn p ->
        held?.(p) and pixel.(p, 47) == red and pixel.(p, 48) == blue
      end)

      for edge <- [:press, :release], do: Headless.button(r, edge, 18, 2)
      assert_receive {:application, {:card, %{x: 6.0, y: 2.0}}}
    end
  end
end
