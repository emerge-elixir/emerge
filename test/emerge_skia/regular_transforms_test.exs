defmodule EmergeSkia.RegularTransformsTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.{Headless, BoxAssertions}
  alias EmergeSkia.TreeRenderer

  defp scene(attrs) do
    row([width(px(120)), height(px(60))], [
      el(
        [
          width(content()),
          height(content()),
          Background.color(:red),
          Event.on_click(:target),
          Event.on_mouse_enter(:over),
          Event.on_mouse_move(:move) | attrs
        ],
        el([width(px(28)), height(px(16))], none())
      ),
      el([width(px(8)), height(px(16)), Background.color(:blue)], none())
    ])
  end

  defp pixels(attrs),
    do:
      TreeRenderer.render_to_pixels(
        scene(attrs),
        [otp_app: :emerge, width: 120, height: 60],
        5000
      )

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} installs composed movement and alpha; the transparent endpoint still accepts a click" do
      first = [Transform.move_x(0), Transform.move_y(0), Transform.alpha(1)]
      last = [Transform.move_x(64), Transform.move_y(8), Transform.alpha(0)]
      motion = [Animation.animate([first, last], 250, :linear)]
      a = pixels(first)
      b = pixels(last)
      assert a != b
      assert pixels(motion) == a

      {pid, r} =
        Headless.mount({120, 60}, fn -> scene(first) end, [:pointer_move, :pointer_button],
          unsupported_features: unquote(policy)
        )

      assert Headless.pixels() == a
      :ok = Headless.move(r, 70, 12)
      assert_receive {:raw, {:pointer_move, _}}
      send(pid, {:scene, fn -> scene(motion) end})
      assert Headless.pixels() == a
      Headless.pixels_matching(&(&1 != a and &1 != b))
      assert_receive {:application, {:over, _}}, 1500
      assert Headless.pixels_matching(&(&1 == b)) == b
      refute_received {:application, {:move, _}}
      BoxAssertions.click(r, {70.0, 12.0}, :target, {6.0, 4.0})
    end
  end
end
