defmodule EmergeSkia.NestedDemandTest do
  use ExUnit.Case, async: false
  use Emerge.UI
  alias Emerge.TestSupport.Headless
  alias EmergeSkia.TreeRenderer

  for axis <- [:width, :height], policy <- [:reject, :warn_and_skip] do
    test "#{policy} carries sampled #{axis} through the content and fill siblings" do
      {linear, dim, cross, w, h, stride} =
        if unquote(axis) == :width,
          do: {&row/2, &width/1, &height/1, 620, 40, 4},
          else: {&column/2, &height/1, &width/1, 40, 620, 160}

      tree = fn base, ink, attrs ->
        linear.([dim.(px(600)), cross.(px(40))], [
          linear.([dim.(content()), cross.(px(40))], [
            el([dim.(px(base)), cross.(px(40)), Background.color(ink) | attrs], none())
          ]),
          linear.([dim.(fill()), cross.(px(40))], [
            el(
              [dim.(fill()), cross.(px(40)), Background.color(:blue), Event.on_click(:peer)],
              none()
            )
          ])
        ])
      end

      plain = tree.(40, :red, [])

      animated =
        tree.(200, :red, [Animation.animate([[dim.(px(40))], [dim.(px(200))]], 600, :linear)])

      opts = [otp_app: :emerge, width: w, height: h]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3],
          do: assert(render.(animated, opts, 5000) == render.(plain, opts, 5000))

      {pid, r} =
        Headless.mount({w, h}, fn -> plain end, [], unsupported_features: unquote(policy))

      pixel = fn p, i -> binary_part(p, stride * i, 4) end
      red = <<255, 0, 0, 255>>
      blue = <<0, 0, 255, 255>>
      first = Headless.pixels()
      assert pixel.(first, 39) == red and pixel.(first, 40) == blue
      send(pid, {:scene, fn -> animated end})
      Headless.pixels_matching(fn p -> pixel.(p, 80) == red and pixel.(p, 160) == blue end)
      Headless.pixels_matching(fn p -> pixel.(p, 199) == red and pixel.(p, 200) == blue end)
      send(pid, {:scene, fn -> tree.(120, :yellow, []) end})

      Headless.pixels_matching(fn p ->
        pixel.(p, 119) == <<255, 255, 0, 255>> and pixel.(p, 120) == blue and
          pixel.(p, 600) == <<0, 0, 0, 0>>
      end)

      {x, y} = if unquote(axis) == :width, do: {122.0, 2.0}, else: {2.0, 122.0}
      for ph <- [:press, :release], do: Headless.button(r, ph, x, y)
      assert_receive {:application, {:peer, %{x: 2.0, y: 2.0}}}
    end
  end
end
