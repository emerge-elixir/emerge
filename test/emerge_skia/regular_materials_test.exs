defmodule EmergeSkia.RegularMaterialsTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp sample(:gradient_shadows, n) do
    gradient = gradient([:red, color_rgba(0, 255, 0, 0.5), color_rgba(0, 0, 255, 0)], 90)
    {outer, inner} = if n == 0, do: {:black, gradient}, else: {gradient, :black}
    {:box_shadow, a} = Border.shadow(offset: {n + 2, 3}, size: 2, blur: 4, color: outer)
    {:box_shadow, b} = Border.inner_shadow(offset: {n - 2, 1}, size: 3, blur: 4, color: inner)
    {:box_shadow, [a, b]}
  end

  defp sample(:shadow, n) do
    Border.shadow(offset: {n, 3}, size: 2, blur: 4, color: color_rgb(40, 100, 200))
  end

  defp sample(:lifted_svg, 0), do: Svg.color(color_rgba(27, 45, 98, 0.6))
  defp sample(:lifted_svg, n), do: sample(:mixed_svg, n)

  defp sample(:mixed_svg, n) do
    if n == 0,
      do: Svg.color(gradient([:black, color_rgba(20, 40, 60, 0), :red], -90)),
      else: Svg.color(gradient([:white, color_rgba(40, 80, 120, 0.8), :blue], 450))
  end

  defp sample(:svg, n) do
    Svg.color(gradient([color_rgb(20 + 6 * n, 30, 200), color_rgb(100, 180, 90)], 6 * n))
  end

  defp scene(kind, field) do
    attrs = [width(px(40)), height(px(20)), field]

    child =
      case kind do
        k when k in [:svg, :mixed_svg, :lifted_svg] -> svg(attrs, "test_assets/gradient_mask.svg")
        k when k in [:gradient_shadows, :shadow] -> el([Background.color(:black) | attrs], none())
      end

    el([width(px(80)), height(px(40)), Background.color(:white)], child)
  end

  defp pixels(tree),
    do:
      EmergeSkia.TreeRenderer.render_to_pixels(
        tree,
        [otp_app: :emerge, width: 80, height: 40],
        5000
      )

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} follows a named, RGB and RGBA solid table through both segments" do
      first = [Background.color(:red), Transform.move_x(0)]
      mid = [Transform.move_x(4), Background.color(color_rgb(0, 0, 255))]
      last = [Background.color(color_rgba(0, 255, 0, 0.5)), Transform.move_x(8)]

      tree = fn fields ->
        el(
          [width(px(80)), height(px(40)), Background.color(:white)],
          el([width(px(48)), height(fill()) | fields], none())
        )
      end

      a = tree.(first)
      b = tree.(last)
      run = tree.([Animation.animate([first, mid, last], 450, :linear)])
      assert pixels(run) == pixels(a)
      {pid, _} = Headless.mount({80, 40}, fn -> a end, [], unsupported_features: unquote(policy))
      send(pid, {:scene, fn -> run end})

      Headless.pixels_matching(fn p ->
        <<r, g, b, _>> = binary_part(p, 4 * 15, 4)
        b > r and b > g and g > 0
      end)

      finish = pixels(b)
      Headless.pixels_matching(&(&1 == finish))
    end

    test "#{policy} binds a constant tiled file while animating its host alpha" do
      bg = Background.tiled("test_assets/alpha_grid.png")
      first = [bg, Transform.alpha(0.2)]
      last = [Transform.alpha(1.0), bg]

      doc = fn fields ->
        el(
          [width(px(80)), height(px(40)), Background.color(:white)],
          el([width(fill()), height(fill()) | fields], none())
        )
      end

      a = doc.(first)
      b = doc.(last)
      animated = doc.([Background.color(:red), Animation.animate([first, last], 350, :linear)])
      {start, finish} = {pixels(a), pixels(b)}
      assert start != finish
      assert pixels(animated) == start
      opts = [otp_app: :emerge, width: 80, height: 40]

      assert EmergeSkia.TreeRenderer.render_to_png(animated, opts, 5000) ==
               EmergeSkia.TreeRenderer.render_to_png(a, opts, 5000)

      {pid, _} = Headless.mount({80, 40}, fn -> a end, [], unsupported_features: unquote(policy))
      Headless.pixels_matching(&(&1 == start))
      send(pid, {:scene, fn -> animated end})
      Headless.pixels_matching(&(&1 != start and &1 != finish))
      Headless.pixels_matching(&(&1 == finish))
    end
  end

  for kind <- [:gradient_shadows, :shadow, :svg, :mixed_svg, :lifted_svg],
      policy <- [:reject, :warn_and_skip] do
    test "#{policy} installs intermediate #{kind} pixels, then the ordinary final material" do
      kind = unquote(kind)
      first = sample(kind, 0)
      last = sample(kind, 18)
      motion = scene(kind, Animation.animate([[first], [last]], 350, :linear))
      a = pixels(scene(kind, first))
      b = pixels(scene(kind, last))
      assert a != b
      assert pixels(motion) == a
      opts = [otp_app: :emerge, width: 80, height: 40]

      assert EmergeSkia.TreeRenderer.render_to_png(motion, opts, 5000) ==
               EmergeSkia.TreeRenderer.render_to_png(scene(kind, first), opts, 5000)

      {pid, _} =
        Headless.mount({80, 40}, fn -> scene(kind, first) end, [],
          unsupported_features: unquote(policy)
        )

      Headless.pixels_matching(&(&1 == a))
      send(pid, {:scene, fn -> motion end})
      Headless.pixels_matching(&(&1 != a and &1 != b))
      Headless.pixels_matching(&(&1 == b))
    end
  end
end
