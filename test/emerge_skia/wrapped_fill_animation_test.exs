defmodule EmergeSkia.WrappedFillAnimationTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless
  alias EmergeSkia.TreeRenderer

  defp cells(mode, divider \\ nil) do
    cell = fn w, ink, id, extra ->
      attrs = [width(w), height(px(10)), Background.color(ink), Event.on_click(id) | extra]
      # text/1 has no key; keep those siblings positional and the other fixtures keyed.
      el(
        if(match?({kind, _} when kind in [:label, :wrapper], divider),
          do: attrs,
          else: [key(id) | attrs]
        ),
        none()
      )
    end

    forward = fn w, ms, ink, id ->
      case mode do
        :initial ->
          cell.(px(w), ink, id, [])

        :terminal ->
          cell.(fill(), ink, id, [])

        :run ->
          cell.(fill(), ink, id, [
            Animation.animate([[width(px(w))], [width(fill())]], ms, :linear)
          ])
      end
    end

    wrapped_row([width(px(100)), height(px(50)), spacing(2)], [
      forward.(80, 600, :red, :a),
      case divider do
        nil ->
          cell.(px(40), :green, :b, [])

        {:wrapper, word} ->
          el([width(content()), padding(1)], text(word))

        {:label, word} ->
          text(word)

        file ->
          image([key(:b), width(content()), height(px(16)), padding(2), Event.on_click(:b)], file)
      end,
      forward.(4, 1200, :blue, :c),
      cell.(px(70), :white, :d, []),
      cell.(fill(), :yellow, :tail, [])
    ])
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} keeps mixed wrap clocks across a sparse divider edit" do
      tree = fn animated?, divider ->
        owner = fn x, ms, repeat, ink ->
          attrs =
            if animated?,
              do: [
                width(fill()),
                Animation.animate([[width(px(x))], [width(fill())]], ms, :linear, repeat)
              ],
              else: [width(px(x))]

          el([height(px(10)), Background.color(ink), Event.on_click(ink) | attrs], none())
        end

        wrapped_row([width(px(100)), spacing(2)], [
          owner.(80, 800, :once, :red),
          el([width(px(divider)), height(px(10))], none()),
          owner.(8, 600, :loop, :blue)
        ])
      end

      opts = [width: 100, height: 50, otp_app: :emerge]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3] do
        assert render.(tree.(true, 20), opts, 5000) == render.(tree.(false, 20), opts, 5000)
      end

      {pid, r} =
        Headless.mount({100, 50}, fn -> tree.(true, 20) end, [],
          unsupported_features: unquote(policy)
        )

      # Both owners have left row zero. The new divider then occupies its own
      # full line; blue's installed route must move to the third line.
      red = <<255, 0, 0, 255>>
      blue = <<0, 0, 255, 255>>
      pixel = fn p, x, y -> binary_part(p, 4 * (100 * y + x), 4) end
      Headless.pixels_matching(fn p -> pixel.(p, 79, 2) != red and pixel.(p, 60, 2) == red end)
      send(pid, {:scene, fn -> tree.(true, 100) end})
      Headless.pixels_matching(fn p -> pixel.(p, 99, 2) == red and pixel.(p, 14, 26) == blue end)
      for edge <- [:press, :release], do: Headless.button(r, edge, 2, 26)
      assert_receive {:application, {:blue, %{x: 2.0, y: 2.0}}}
    end

    test "#{policy} releases weighted widths beside a capped fill in a viewport-offered wrap" do
      tree = fn mode ->
        owner = fn n, w, ink ->
          base = if mode == :initial, do: px(n), else: fill(w)

          run =
            if mode == :run,
              do: [Animation.animate([[width(px(n))], [width(fill(w))]], 400, :linear)],
              else: []

          el(
            [width(base), height(px(10)), Background.color(ink), Event.on_click(ink) | run],
            none()
          )
        end

        wrapped_row([width(fill())], [
          owner.(8, 3, :red),
          el([width(min(px(12), fill())), height(px(10))], text("label")),
          owner.(4, 1, :blue)
        ])
      end

      opts = [otp_app: :emerge, width: 100, height: 30]

      for draw <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3],
          do: assert(draw.(tree.(:run), opts, 5000) == draw.(tree.(:initial), opts, 5000))

      goal = TreeRenderer.render_to_pixels(tree.(:terminal), opts, 5000)

      {_, r} =
        Headless.mount({100, 30}, fn -> tree.(:run) end, [],
          unsupported_features: unquote(policy)
        )

      Headless.pixels_matching(fn p ->
        binary_part(p, 4 * 25, 4) == <<255, 0, 0, 255>> and
          binary_part(p, 4 * 60, 4) != <<255, 0, 0, 255>>
      end)

      Headless.pixels_matching(&(&1 == goal))
      for edge <- [:press, :release], do: Headless.button(r, edge, 81, 3)
      assert_receive {:application, {:blue, %{x: x, y: 3.0}}}
      assert_in_delta x, 3, 0.5
    end

    for kind <- [:label, :wrapper] do
      test "#{policy} refits both fill destinations when #{kind} widens" do
        first = {unquote(kind), "title"}
        last = {unquote(kind), "caption"}
        opts = [width: 100, height: 50, otp_app: :emerge]

        for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3] do
          assert render.(cells(:run, first), opts, 5000) ==
                   render.(cells(:initial, first), opts, 5000)
        end

        goal = TreeRenderer.render_to_pixels(cells(:terminal, last), opts, 5000)
        pixel = fn p, x -> binary_part(p, 4 * (300 + x), 4) end
        blue = <<0, 0, 255, 255>>
        red = <<255, 0, 0, 255>>
        start_x = Enum.find(0..99, &(pixel.(goal, &1) == blue))
        assert is_integer(start_x)

        {pid, r} =
          Headless.mount({100, 50}, fn -> cells(:run, first) end, [],
            unsupported_features: unquote(policy)
          )

        Headless.pixels_matching(fn p -> pixel.(p, 55) == red and pixel.(p, 79) != red end)
        send(pid, {:scene, fn -> cells(:run, last) end})
        Headless.pixels_matching(&(&1 == goal))
        for edge <- [:press, :release], do: Headless.button(r, edge, start_x + 3, 3)
        assert_receive {:application, {:c, %{x: local, y: 3.0}}}
        assert_in_delta local, 3, 1
      end
    end

    test "#{policy} divides the destination line after paying the bound image width" do
      grid = "test_assets/alpha_grid.png"
      wide = "test_assets/single_axis_wide.png"
      opts = [width: 100, height: 50, otp_app: :emerge]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3] do
        assert render.(cells(:run, grid), opts, 5000) ==
                 render.(cells(:initial, grid), opts, 5000)
      end

      goal = TreeRenderer.render_to_pixels(cells(:terminal, wide), opts, 5000)

      {pid, r} =
        Headless.mount({100, 50}, fn -> cells(:run, grid) end, [],
          unsupported_features: unquote(policy)
        )

      # Both runs are active: the first cell still occupies this point,
      # but it no longer covers the last pixel of its 80px starting width.
      red = <<255, 0, 0, 255>>

      Headless.pixels_matching(fn p ->
        binary_part(p, 4 * 55, 4) == red and binary_part(p, 4 * 79, 4) != red
      end)

      send(pid, {:scene, fn -> cells(:run, wide) end})
      Headless.pixels_matching(&(&1 == goal))
      for edge <- [:press, :release], do: Headless.button(r, edge, 40, 4)
      assert_receive {:application, {:b, %{x: x, y: 4.0}}}
      assert_in_delta x, 4, 0.5
    end

    test "#{policy} uses ordinary wrap lines for sampled pixel-to-fill widths" do
      opts = [width: 100, height: 50, otp_app: :emerge]
      run = cells(:run)
      first = cells(:initial)

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3],
          do: assert(render.(run, opts, 5000) == render.(first, opts, 5000))

      initial = TreeRenderer.render_to_pixels(first, opts, 5000)
      goal = TreeRenderer.render_to_pixels(cells(:terminal), opts, 5000)

      {_, r} =
        Headless.mount({100, 50}, fn -> cells(:run) end, [],
          unsupported_features: unquote(policy)
        )

      Headless.pixels_matching(&(&1 == initial))
      # Blue has moved to the leading edge of line two; the 70px chip fits beside it.
      Headless.pixels_matching(fn p ->
        binary_part(p, 4 * (14 * 100 + 1), 4) == <<0, 0, 255, 255>> and
          binary_part(p, 4 * (14 * 100 + 32), 4) == <<255, 255, 255, 255>>
      end)

      Headless.pixels_matching(&(&1 == goal))
      for edge <- [:press, :release], do: Headless.button(r, edge, 74, 3)
      assert_receive {:application, {:c, %{x: 2.0, y: 3.0}}}
    end
  end
end
