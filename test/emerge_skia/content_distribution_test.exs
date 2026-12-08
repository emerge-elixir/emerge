defmodule EmergeSkia.ContentDistributionTest do
  use ExUnit.Case, async: false
  use Emerge.UI
  alias Emerge.TestSupport.Headless
  alias EmergeSkia.TreeRenderer

  for policy <- [:reject, :warn_and_skip], axis <- [:width, :height] do
    test "#{policy} distributes a #{axis} offer only as the content endpoint becomes definite" do
      {host, dim, cross, w, h, stride} =
        if unquote(axis) == :width,
          do: {&row/2, &width/1, &height/1, 80, 10, 4},
          else: {&column/2, &height/1, &width/1, 10, 80, 40}

      cell = fn c ->
        el(
          [dim.(fill()), cross.(px(10)), Background.color(c), Event.on_click(c)],
          el([dim.(px(8)), cross.(px(10))], none())
        )
      end

      scene = fn x, a ->
        host.([dim.(x), cross.(px(10)), Background.color(:green) | a], [cell.(:red), cell.(:blue)])
      end

      run = fn a, b -> Animation.animate([[dim.(a)], [dim.(b)]], 650, :linear) end
      opts = [otp_app: :emerge, width: w, height: h]

      for {from, to} <- [{content(), px(80)}, {px(80), content()}] do
        a = scene.(px(10), [run.(from, to)])
        b = scene.(from, [])

        assert TreeRenderer.render_to_pixels(a, opts, 5000) ==
                 TreeRenderer.render_to_pixels(b, opts, 5000)

        assert TreeRenderer.render_to_png(a, opts, 5000) ==
                 TreeRenderer.render_to_png(b, opts, 5000)
      end

      tree = scene.(px(10), [run.(content(), px(80))])
      {_, r} = Headless.mount({w, h}, fn -> tree end, [], unsupported_features: unquote(policy))
      pixel = fn p, i -> binary_part(p, i * stride, 4) end
      red = <<255, 0, 0, 255>>
      blue = <<0, 0, 255, 255>>
      empty = <<0, 0, 0, 0>>

      Headless.pixels_matching(fn p ->
        pixel.(p, 7) == red and pixel.(p, 8) == blue and pixel.(p, 18) == empty
      end)

      # Free green space inside the parent: the two fills haven't been granted all of its width yet.
      Headless.pixels_matching(fn p ->
        pixel.(p, 11) == red and pixel.(p, 19) == blue and
          match?(<<0, g, 0, 255>> when g > 0, pixel.(p, 37)) and pixel.(p, 60) == empty
      end)

      Headless.pixels_matching(fn p -> pixel.(p, 39) == red and pixel.(p, 79) == blue end)
      {x, y} = if w == 80, do: {42.0, 2.0}, else: {2.0, 42.0}
      for ph <- [:press, :release], do: Headless.button(r, ph, x, y)
      assert_receive {:blue, %{x: 2.0, y: 2.0}}
    end
  end
end
