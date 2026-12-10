defmodule EmergeSkia.ContentWidthRowTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp titles(title, w) do
    row([width(fill()), height(px(30))], [
      row([w, height(px(30)), padding(3), spacing(5), Background.color(:red)], [
        text(title),
        text("tail")
      ]),
      el(
        [
          width(px(11)),
          height(px(30)),
          Background.color(:blue),
          Event.on_mouse_enter(:over),
          Event.on_click(:next)
        ],
        none()
      )
    ])
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} follows a multi-label Row's installed width" do
      change = Animation.change([width(content())], 500, :linear)
      opts = [otp_app: :emerge, width: 240, height: 40]
      plain = fn title -> titles(title, width(content())) end
      bitmap = fn t -> EmergeSkia.TreeRenderer.render_to_pixels(t, opts, 5000) end
      new = "Something"
      goal = bitmap.(plain.(new))
      old = bitmap.(plain.("S"))
      assert bitmap.(titles(new, change)) == goal
      png = fn t -> EmergeSkia.TreeRenderer.render_to_png(t, opts, 5000) end
      assert png.(titles(new, change)) == png.(plain.(new))

      left = fn p ->
        Enum.find(0..239, fn x -> binary_part(p, 4 * (240 + x), 4) == <<0, 0, 255, 255>> end)
      end

      a = left.(old)
      b = left.(goal)
      assert is_integer(a) and is_integer(b) and a + 11 < b

      {pid, r} =
        Headless.mount({240, 40}, fn -> titles("S", change) end, [:pointer_move],
          unsupported_features: unquote(policy)
        )

      Headless.pixels_matching(&(&1 == old))
      Headless.move(r, b + 2, 3)
      assert_receive {:raw, {:pointer_move, _}}
      refute_received {:application, {:over, _}}
      send(pid, {:scene, fn -> titles(new, change) end})
      Headless.pixels_matching(&(left.(&1) in (a + 1)..(b - 1)))
      Headless.pixels_matching(&(&1 == goal))
      assert_receive {:application, {:over, _}}, 1500
      for edge <- [:press, :release], do: Headless.button(r, edge, b + 2, 3)
      assert_receive {:application, {:next, %{x: x, y: 3.0}}}
      assert_in_delta x, 2, 1
    end
  end
end
