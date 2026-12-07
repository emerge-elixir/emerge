defmodule EmergeSkia.PixelWidthChangeTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.{Headless, BoxAssertions}

  defp scene(w) do
    row([width(fill()), height(fill())], [
      el(
        [
          Animation.change([width(px(w))], 350, :ease_in_out),
          height(fill()),
          Background.color(:red),
          Event.on_mouse_enter(:over),
          Event.on_click(:card)
        ],
        none()
      ),
      el(
        [
          width(fill()),
          height(fill()),
          Background.color(:blue),
          Event.on_mouse_move(:sample),
          Event.on_click(:peer)
        ],
        none()
      )
    ])
  end

  # A cubic tail can already rasterize to the terminal pixels while the
  # installed local origin is a fraction of a pixel short. Probe the actual
  # installed origin, not wall time. Every retry needs a new matching frame;
  # the click itself is still sent once and must have the exact local point.
  defp terminal_origin(renderer, x, local, pixels, y, left \\ 10) do
    Headless.move(renderer, x, y)
    assert_receive {:raw, {:pointer_move, _}}
    assert_receive {:application, {:sample, %{x: actual, y: ^y}}}

    unless actual == local do
      assert_in_delta actual, local, 0.5
      assert left > 0
      assert Headless.pixels() == pixels
      terminal_origin(renderer, x, local, pixels, y + 0.125, left - 1)
    end
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} reflows the peer and installs hits as width changes without app ticks" do
      pixels = fn w ->
        EmergeSkia.TreeRenderer.render_to_pixels(
          scene(w),
          [width: 180, height: 40, otp_app: :emerge],
          5000
        )
      end

      a = pixels.(20)
      b = pixels.(150)
      refute a == b

      {pid, r} =
        Headless.mount({180, 40}, fn -> scene(20) end, [:pointer_move, :pointer_button],
          unsupported_features: unquote(policy)
        )

      assert Headless.pixels() == a
      Headless.move(r, 70, 10)
      assert_receive {:raw, {:pointer_move, _}}
      send(pid, {:scene, fn -> scene(150) end})
      Headless.pixels_matching(&(&1 != a and &1 != b))
      assert_receive {:application, {:over, _}}, 1500
      Headless.pixels_matching(&(&1 == b))
      terminal_origin(r, 160.0, 10.0, b, 15.0)
      BoxAssertions.click(r, {160.0, 12.0}, :peer, {10.0, 12.0})
      send(pid, {:scene, fn -> scene(20) end})
      Headless.pixels_matching(&(&1 != a and &1 != b))
      Headless.pixels_matching(&(&1 == a))
      terminal_origin(r, 70.0, 50.0, a, 18.0)
      BoxAssertions.click(r, {70.0, 12.0}, :peer, {50.0, 12.0})
      assert %{accepted: {_, 3}} = Headless.accepted_state(pid, 3)
    end
  end
end
