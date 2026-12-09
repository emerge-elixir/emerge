defmodule EmergeSkia.LiveUpwardTest do
  use ExUnit.Case, async: false
  use Emerge.UI
  alias Emerge.TestSupport.Headless
  alias EmergeSkia.TreeRenderer

  for policy <- [:reject, :warn_and_skip], axis <- [:width, :height] do
    test "#{policy} shares the sampled parent #{axis}, not the viewport or a previous child frame" do
      {host, dim, cross, w, h, stride} =
        if unquote(axis) == :width,
          do: {&row/2, &width/1, &height/1, 240, 10, 4},
          else: {&column/2, &height/1, &width/1, 10, 240, 40}

      policy = fn a, b, d, repeat ->
        Animation.animate([[dim.(a)], [dim.(b)]], d, :linear, repeat)
      end

      scene = fn x, run, child ->
        host.([dim.(px(x)), cross.(px(10)), Background.color(:green) | run], [
          el([cross.(px(10)), Background.color(:red), Event.on_click(:loop) | child], none()),
          el([dim.(fill()), cross.(px(10)), Background.color(:blue)], none())
        ])
      end

      tree =
        scene.(10, [policy.(px(200), content(), 700, :once)], [
          policy.(px(40), fill(), 1400, :loop)
        ])

      ordinary = scene.(200, [], [dim.(px(40))])
      opts = [otp_app: :emerge, width: w, height: h]

      assert TreeRenderer.render_to_pixels(tree, opts, 5000) ==
               TreeRenderer.render_to_pixels(ordinary, opts, 5000)

      assert TreeRenderer.render_to_png(tree, opts, 5000) ==
               TreeRenderer.render_to_png(ordinary, opts, 5000)

      {pid, r} = Headless.mount({w, h}, fn -> tree end, [], unsupported_features: unquote(policy))
      pixel = fn p, i -> binary_part(p, stride * i, 4) end
      red = <<255, 0, 0, 255>>
      blue = <<0, 0, 255, 255>>
      empty = <<0, 0, 0, 0>>
      Headless.pixels_matching(fn p -> pixel.(p, 39) == red and pixel.(p, 180) == blue end)

      Headless.pixels_matching(fn p ->
        pixel.(p, 42) == red and pixel.(p, 63) == blue and
          pixel.(p, 99) == blue and pixel.(p, 160) == empty
      end)

      Headless.pixels_matching(fn p ->
        pixel.(p, 20) == red and pixel.(p, 37) == blue and pixel.(p, 40) == empty
      end)

      Headless.pixels_matching(fn p -> pixel.(p, 38) == red and pixel.(p, 40) == empty end)
      for ph <- [:press, :release], do: Headless.button(r, ph, 2.0, 2.0)
      assert_receive {:loop, %{x: 2.0, y: 2.0}}

      # Remove only the parent's policy. The omitted-base loop still has a
      # definite allocation. After a later child withdrawal both stop.
      send(pid, {:scene, fn -> scene.(200, [], [policy.(px(40), fill(), 1400, :loop)]) end})
      Headless.pixels_matching(fn p -> pixel.(p, 70) == red and pixel.(p, 170) == blue end, 2500)
      send(pid, {:scene, fn -> scene.(200, [], [dim.(px(12))]) end})
      Headless.pixels_matching(fn p -> pixel.(p, 11) == red and pixel.(p, 12) == blue end)
    end
  end

  for policy <- [:reject, :warn_and_skip], axis <- [:width, :height] do
    test "#{policy} releases a nested unary #{axis} and preserves the plain leaf after withdrawal" do
      {host, wrap, dim, cross, w, h, stride} =
        if unquote(axis) == :width,
          do: {&column/2, &row/2, &width/1, &height/1, 240, 10, 4},
          else: {&row/2, &column/2, &height/1, &width/1, 10, 240, 40}

      owner = fn first, last, ms, repeat ->
        Animation.animate([[dim.(first)], [dim.(last)]], ms, :linear, repeat)
      end

      scene = fn x, a, b, leaf ->
        host.([dim.(px(240)), cross.(px(10))], [
          wrap.([dim.(x), cross.(px(10)), Background.color(:green) | a], [
            el(
              [
                dim.(px(leaf)),
                cross.(px(10)),
                Background.color(:red),
                Event.on_click(:child) | b
              ],
              none()
            )
          ])
        ])
      end

      parent = [owner.(px(200), content(), 700, :once)]
      loop = [owner.(px(40), fill(), 1400, :loop)]
      tree = scene.(fill(), parent, loop, 4)
      ordinary = scene.(px(200), [], [], 40)
      opts = [otp_app: :emerge, width: w, height: h]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3],
          do: assert(render.(tree, opts, 5000) == render.(ordinary, opts, 5000))

      {pid, r} = Headless.mount({w, h}, fn -> tree end, [], unsupported_features: unquote(policy))
      pixel = fn p, i -> binary_part(p, stride * i, 4) end
      red = <<255, 0, 0, 255>>
      empty = <<0, 0, 0, 0>>
      green = fn p, i -> match?(<<0, g, 0, 255>> when g > 0, pixel.(p, i)) end
      Headless.pixels_matching(fn p -> pixel.(p, 39) == red and green.(p, 190) end)

      Headless.pixels_matching(fn p ->
        pixel.(p, 53) == red and green.(p, 110) and pixel.(p, 170) == empty
      end)

      Headless.pixels_matching(fn p -> pixel.(p, 39) == red and pixel.(p, 40) == empty end)
      send(pid, {:scene, fn -> scene.(fill(), parent, [], 80) end})
      Headless.pixels_matching(fn p -> pixel.(p, 79) == red and pixel.(p, 80) == empty end)
      for ph <- [:press, :release], do: Headless.button(r, ph, 2.0, 2.0)
      assert_receive {:application, {:child, %{x: 2.0, y: 2.0}}}
    end
  end

  for policy <- [:reject, :warn_and_skip], axis <- [:width, :height] do
    test "#{policy} consumes both #{axis} loops and preserves the installed second pick" do
      {outer, linear, dim, cross, w, h, stride} =
        if unquote(axis) == :width,
          do: {&column/2, &row/2, &width/1, &height/1, 600, 10, 4},
          else: {&row/2, &column/2, &height/1, &width/1, 10, 600, 40}

      spec = fn x, y, ms, repeat ->
        Animation.animate([[dim.(px(x))], [dim.(y)]], ms, :linear, repeat)
      end

      scene = fn motion, last, color ->
        children =
          for {start, ink, key} <- [{40, :red, :first}, {last, color, :second}] do
            attrs =
              if motion,
                do: [dim.(px(4)), spec.(start, fill(), 1800, :loop)],
                else: [dim.(px(start))]

            el([cross.(px(10)), Background.color(ink), Event.on_click(key) | attrs], none())
          end

        run =
          if motion, do: [dim.(fill()), spec.(600, content(), 900, :once)], else: [dim.(px(600))]

        outer.([dim.(px(600)), cross.(px(10))], [
          linear.([cross.(px(10)), Background.color(:green) | run], children)
        ])
      end

      tree = scene.(true, 40, :blue)
      plain = scene.(false, 40, :blue)
      opts = [otp_app: :emerge, width: w, height: h]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3],
          do: assert(render.(tree, opts, 5000) == render.(plain, opts, 5000))

      {pid, r} = Headless.mount({w, h}, fn -> tree end, [], unsupported_features: unquote(policy))
      pixel = fn p, i -> binary_part(p, stride * i, 4) end
      red = <<255, 0, 0, 255>>
      blue = <<0, 0, 255, 255>>
      empty = <<0, 0, 0, 0>>
      yellow = <<255, 255, 0, 255>>

      Headless.pixels_matching(fn p ->
        pixel.(p, 39) == red and pixel.(p, 79) == blue and pixel.(p, 590) != empty
      end)

      Headless.pixels_matching(fn p ->
        pixel.(p, 55) == red and pixel.(p, 112) == blue and pixel.(p, 350) != empty and
          pixel.(p, 580) == empty
      end)

      send(pid, {:scene, fn -> scene.(true, 80, :yellow) end})
      Headless.pixels_matching(fn p -> pixel.(p, 51) == red and pixel.(p, 116) == yellow end)

      Headless.pixels_matching(fn p ->
        pixel.(p, 120) == empty and pixel.(p, 119) == yellow and pixel.(p, 10) == red
      end)

      send(pid, {:scene, fn -> scene.(false, 8, :yellow) end})

      Headless.pixels_matching(fn p ->
        pixel.(p, 39) == red and pixel.(p, 47) == yellow and pixel.(p, 590) != empty
      end)

      {x, y} = if unquote(axis) == :width, do: {42.0, 2.0}, else: {2.0, 42.0}
      for ph <- [:press, :release], do: Headless.button(r, ph, x, y)
      assert_receive {:application, {:second, %{x: 2.0, y: 2.0}}}
    end
  end
end
