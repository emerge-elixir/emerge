defmodule EmergeSkia.DetachedExitTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias EmergeSkia.TreeRenderer

  defp scene(attrs) do
    row([width(px(80)), height(px(10))], [
      el([width(px(20)), height(fill()), Background.color(:red) | attrs], none()),
      el([width(fill()), height(fill()), Background.color(:blue)], none())
    ])
  end

  test "exit is dormant in export, but does not suppress regular frame zero" do
    opts = [otp_app: :emerge, width: 80, height: 10]
    exit = Animation.animate_exit([[width(px(10))], [width(fill())]], 120, :linear)
    regular = Animation.animate([[Transform.move_x(5)], [Transform.move_x(10)]], 120, :linear)

    for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3] do
      plain = render.(scene([]), opts, 5_000)
      moved = render.(scene([Transform.move_x(5)]), opts, 5_000)
      refute moved == plain
      assert render.(scene([exit]), opts, 5_000) == plain
      assert render.(scene([regular, exit]), opts, 5_000) == moved
    end
  end
end
