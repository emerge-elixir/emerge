defmodule EmergeSkia.RegularPixelSizesTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.{Headless, BoxAssertions}

  defp scene(attrs) do
    row([width(fill()), height(fill())], [
      el(
        [Background.color(:red), Event.on_mouse_enter(:over), Event.on_click(:card) | attrs],
        none()
      ),
      el([width(fill()), height(fill()), Background.color(:blue), Event.on_click(:peer)], none())
    ])
  end

  defp pixels(attrs),
    do:
      EmergeSkia.TreeRenderer.render_to_pixels(
        scene(attrs),
        [otp_app: :emerge, width: 110, height: 48],
        5000
      )

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} installs sampled width and height without moving the pointer or repatching" do
      first = [width(px(20)), height(px(10))]
      last = [width(px(80)), height(px(40))]
      motion = Animation.animate([first, last], 320, :linear)
      a = pixels(first)
      b = pixels(last)
      assert a != b
      assert pixels([motion]) == a

      {pid, r} =
        Headless.mount({110, 48}, fn -> scene(first) end, [:pointer_move, :pointer_button],
          unsupported_features: unquote(policy)
        )

      assert Headless.pixels() == a
      :ok = Headless.move(r, 70, 30)
      assert_receive {:raw, {:pointer_move, _}}
      send(pid, {:scene, fn -> scene([motion]) end})
      Headless.pixels_matching(&(&1 != a and &1 != b))
      assert_receive {:application, {:over, _}}, 1500
      assert Headless.pixels_matching(&(&1 == b)) == b
      BoxAssertions.click(r, {70.0, 30.0}, :card, {70.0, 30.0})
      BoxAssertions.click(r, {84.0, 8.0}, :peer, {4.0, 8.0})
      assert %{accepted: {_, 2}} = Headless.accepted_state(pid, 2)
    end
  end
end
