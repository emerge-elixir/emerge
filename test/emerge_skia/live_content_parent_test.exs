defmodule EmergeSkia.LiveContentParentTest do
  use ExUnit.Case, async: false
  use Emerge.UI
  alias Emerge.TestSupport.Headless
  alias EmergeSkia.TreeRenderer

  for policy <- [:reject, :warn_and_skip], axis <- [:width, :height] do
    test "#{policy} releases the parent #{axis} to a child that continues looping" do
      {host, dim, cross, w, h, stride} =
        if unquote(axis) == :width,
          do: {&row/2, &width/1, &height/1, 240, 10, 4},
          else: {&column/2, &height/1, &width/1, 10, 240, 40}

      policy = fn a, b, ms, repeat ->
        Animation.animate([[dim.(a)], [dim.(b)]], ms, :linear, repeat)
      end

      scene = fn x, y, p, c ->
        host.([dim.(px(x)), cross.(px(10)), Background.color(:blue) | p], [
          el(
            [dim.(px(y)), cross.(px(10)), Background.color(:red), Event.on_click(:child) | c],
            none()
          )
        ])
      end

      tree =
        scene.(10, 8, [policy.(px(200), content(), 700, :once)], [
          policy.(px(40), px(120), 1300, :loop)
        ])

      opts = [otp_app: :emerge, width: w, height: h]
      ordinary = scene.(200, 40, [], [])

      assert TreeRenderer.render_to_pixels(tree, opts, 5000) ==
               TreeRenderer.render_to_pixels(ordinary, opts, 5000)

      assert TreeRenderer.render_to_png(tree, opts, 5000) ==
               TreeRenderer.render_to_png(ordinary, opts, 5000)

      {_pid, r} =
        Headless.mount({w, h}, fn -> tree end, [], unsupported_features: unquote(policy))

      pixel = fn p, i -> binary_part(p, stride * i, 4) end
      blue = <<0, 0, 255, 255>>
      red = <<255, 0, 0, 255>>
      empty = <<0, 0, 0, 0>>
      Headless.pixels_matching(fn p -> pixel.(p, 195) == blue and pixel.(p, 39) == red end)

      Headless.pixels_matching(fn p ->
        pixel.(p, 52) == red and pixel.(p, 95) == blue and pixel.(p, 155) == empty
      end)

      Headless.pixels_matching(fn p -> pixel.(p, 95) == red and pixel.(p, 123) == empty end)
      Headless.pixels_matching(fn p -> pixel.(p, 39) == red and pixel.(p, 64) == empty end)
      for phase <- [:press, :release], do: Headless.button(r, phase, 2.0, 2.0)
      assert_receive {:child, %{x: 2.0, y: 2.0}}
    end
  end
end
