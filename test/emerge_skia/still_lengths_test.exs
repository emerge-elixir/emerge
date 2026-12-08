defmodule EmergeSkia.StillLengthsTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias EmergeSkia.TreeRenderer

  defp strip(first, policies) do
    row([width(px(80)), height(px(10))], [
      el([width(first), height(fill()), Background.color(:red) | policies], none()),
      el([width(fill()), height(fill()), Background.color(:blue)], none())
    ])
  end

  test "a pixel parent and a fill child resolve both first keys in the same still" do
    for {wrap, dim, cross, w, h, stride} <- [
          {&row/2, &width/1, &height/1, 80, 10, 4},
          {&column/2, &height/1, &width/1, 10, 80, 40}
        ] do
      opts = [otp_app: :emerge, width: w, height: h]
      parent = Animation.animate([[dim.(px(40))], [dim.(px(80))]], 500, :linear)
      child = Animation.animate([[dim.(fill(3))], [dim.(px(8))]], 200, :linear)

      scene = fn extent, share, run, kid ->
        wrap.([dim.(extent), cross.(fill()) | run], [
          el([dim.(share), cross.(fill()), Background.color(:red) | kid], none()),
          el([dim.(fill()), cross.(fill()), Background.color(:blue)], none())
        ])
      end

      active = scene.(fill(), px(8), [parent], [child])
      plain = scene.(px(40), fill(3), [], [])
      pixels = TreeRenderer.render_to_pixels(active, opts, 5000)
      assert pixels == TreeRenderer.render_to_pixels(plain, opts, 5000)
      assert binary_part(pixels, 29 * stride, 4) == <<255, 0, 0, 255>>
      assert binary_part(pixels, 30 * stride, 4) == <<0, 0, 255, 255>>
      assert binary_part(pixels, 40 * stride, 4) == <<0, 0, 0, 0>>

      assert TreeRenderer.render_to_png(active, opts, 5000) ==
               TreeRenderer.render_to_png(plain, opts, 5000)
    end
  end

  test "one-shot regular viewport keys resolve only row zero in pixels and PNG" do
    for {wrap, dim, cross, w, h, stride} <- [
          {&row/2, &width/1, &height/1, 80, 10, 4},
          {&column/2, &height/1, &width/1, 10, 80, 40}
        ],
        {from, to, edge} <- [{fill(), px(40), 40}, {px(40), fill(), 20}] do
      opts = [otp_app: :emerge, width: w, height: h]

      kids =
        for c <- [:red, :blue],
            do: el([dim.(fill()), cross.(fill()), Background.color(c)], none())

      run = Animation.animate([[dim.(from)], [dim.(to)]], 500, :linear)
      active = wrap.([dim.(px(60)), cross.(fill()), run], kids)
      plain = wrap.([dim.(from), cross.(fill())], kids)
      pixels = TreeRenderer.render_to_pixels(active, opts, 5000)
      assert binary_part(pixels, (edge - 1) * stride, 4) == <<255, 0, 0, 255>>
      assert binary_part(pixels, edge * stride, 4) == <<0, 0, 255, 255>>
      assert pixels == TreeRenderer.render_to_pixels(plain, opts, 5000)

      assert TreeRenderer.render_to_png(active, opts, 5000) ==
               TreeRenderer.render_to_png(plain, opts, 5000)
    end
  end

  test "adjacent siblings export the two literal starts, not the turn or joint finish" do
    opts = [width: 80, height: 10, otp_app: :emerge]

    tree = fn active ->
      kids =
        for {keys, base, color} <- [
              {[px(8), fill(), px(6)], px(6), :red},
              {[px(10), fill()], fill(), :blue}
            ] do
          attrs =
            if active,
              do: [width(base), Animation.animate(Enum.map(keys, &[width(&1)]), 1000, :linear)],
              else: [width(hd(keys))]

          el([height(fill()), Background.color(color) | attrs], none())
        end

      row([width(px(80)), height(fill())], kids)
    end

    assert TreeRenderer.render_to_pixels(tree.(true), opts, 5000) ==
             TreeRenderer.render_to_pixels(tree.(false), opts, 5000)

    assert TreeRenderer.render_to_png(tree.(true), opts, 5000) ==
             TreeRenderer.render_to_png(tree.(false), opts, 5000)
  end

  test "two regular siblings export their joint source allocation, not either goal" do
    opts = [otp_app: :emerge, width: 80, height: 10]

    tree = fn active?, repeat ->
      children =
        for {from, to, ms, color} <- [{fill(1), fill(3), 400, :red}, {px(8), fill(), 1000, :blue}] do
          policy =
            if active?,
              do: [Animation.animate([[width(from)], [width(to)]], ms, :linear, repeat)],
              else: []

          el(
            [
              width(if(active?, do: to, else: from)),
              height(fill()),
              Background.color(color) | policy
            ],
            none()
          )
        end

      row([width(px(80)), height(px(10))], children)
    end

    for repeat <- [:once, 3] do
      {run, plain} = {tree.(true, repeat), tree.(false, repeat)}
      pixels = TreeRenderer.render_to_pixels(run, opts, 5000)
      assert binary_part(pixels, 71 * 4, 8) == <<255, 0, 0, 255, 0, 0, 255, 255>>
      assert pixels == TreeRenderer.render_to_pixels(plain, opts, 5000)

      assert TreeRenderer.render_to_png(run, opts, 5000) ==
               TreeRenderer.render_to_png(plain, opts, 5000)
    end
  end

  test "one-shot finite sibling cycles export their pixel starts, not their fill goals" do
    opts = [otp_app: :emerge, width: 80, height: 10]

    tree = fn active? ->
      children =
        for {x, repeat, ink} <- [{8, 2, :red}, {16, 3, :blue}] do
          policy =
            if active?,
              do: [Animation.animate([[width(px(x))], [width(fill())]], 600, :linear, repeat)],
              else: []

          el(
            [
              width(if(active?, do: fill(), else: px(x))),
              height(fill()),
              Background.color(ink) | policy
            ],
            none()
          )
        end

      row([width(fill()), height(fill())], children)
    end

    {run, plain} = {tree.(true), tree.(false)}
    rgba = TreeRenderer.render_to_pixels(run, opts, 5000)
    assert binary_part(rgba, 7 * 4, 8) == <<255, 0, 0, 255, 0, 0, 255, 255>>
    assert binary_part(rgba, 24 * 4, 4) == <<0, 0, 0, 0>>
    assert rgba == TreeRenderer.render_to_pixels(plain, opts, 5000)

    assert TreeRenderer.render_to_png(run, opts, 5000) ==
             TreeRenderer.render_to_png(plain, opts, 5000)
  end

  test "one-shot regular lengths use their first allocation in RGBA and PNG; lifecycle lengths are dormant" do
    opts = [otp_app: :emerge, width: 80, height: 10]

    render = fn tree ->
      {TreeRenderer.render_to_pixels(tree, opts, 5000),
       TreeRenderer.render_to_png(tree, opts, 5000)}
    end

    enter = Animation.animate_enter([[width(px(3))], [width(fill())]], 500, :linear)
    exit = Animation.animate_exit([[width(fill())], [width(content())]], 300, :linear)
    assert render.(strip(px(20), [enter, exit])) == render.(strip(px(20), []))

    for from <- [px(10), fill(), fill(3), content()] do
      regular =
        Animation.animate([[width(from)], [width(fill())], [width(px(18))]], 500, :linear, :loop)

      expected = render.(strip(from, []))
      assert render.(strip(px(20), [regular])) == expected
      assert render.(strip(px(20), [enter, regular, exit])) == expected
    end
  end
end
