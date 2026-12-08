defmodule EmergeSkia.StillDisjointTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias EmergeSkia.TreeRenderer

  test "detached paint uses row zero beside an authored, dormant dimension change" do
    for {wrap, dim, cross, w, h, stride} <- [
          {&row/2, &width/1, &height/1, 80, 10, 4},
          {&column/2, &height/1, &width/1, 10, 80, 40}
        ],
        {goal, edge} <- [{fill(3), 60}, {px(22), 22}] do
      regular = Animation.animate([[Transform.alpha(0.5)], [Transform.alpha(1.0)]], 500, :linear)
      change = Animation.change([dim.(goal)], 1200, :ease_in)

      scene = fn attrs ->
        wrap.([dim.(px(80)), cross.(fill())], [
          el([Background.color(:red), cross.(fill()) | attrs], none()),
          el([Background.color(:blue), dim.(fill()), cross.(fill())], none())
        ])
      end

      plain = scene.([dim.(goal), Transform.alpha(0.5)])
      opts = [width: w, height: h, otp_app: :emerge]
      pixels = TreeRenderer.render_to_pixels(plain, opts, 5000)
      assert binary_part(pixels, (edge - 1) * stride, 4) == <<128, 0, 0, 128>>
      assert binary_part(pixels, edge * stride, 4) == <<0, 0, 255, 255>>

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3],
          pair <- [[regular, change], [change, regular]] do
        assert render.(scene.(pair), opts, 5000) == render.(plain, opts, 5000)
      end
    end
  end
end
