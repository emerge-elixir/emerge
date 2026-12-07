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
