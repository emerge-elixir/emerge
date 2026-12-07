defmodule EmergeSkia.ContentAccordionChangeTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp scene(open?) do
    column([width(fill())], [
      el(
        [
          key(:details),
          width(fill()),
          Animation.change([height(content())], 500, :linear),
          Background.color(:red)
        ],
        if(open?,
          do: paragraph([width(fill()), padding(8)], [text("Show details with wrapped text")]),
          else: none()
        )
      ),
      el(
        [
          key(:following),
          width(fill()),
          height(px(10)),
          Background.color(:blue),
          Event.on_mouse_enter(:over)
        ],
        none()
      )
    ])
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} reflows the following listener across a stationary pointer" do
      {pid, r} =
        Headless.mount({120, 140}, fn -> scene(false) end, [:pointer_move],
          unsupported_features: unquote(policy)
        )

      initial = Headless.pixels()

      open =
        EmergeSkia.TreeRenderer.render_to_pixels(
          scene(true),
          [width: 120, height: 140, otp_app: :emerge],
          5000
        )

      blue = fn p ->
        Enum.find(0..139, fn y -> binary_part(p, (120 * y + 1) * 4, 4) == <<0, 0, 255, 255>> end)
      end

      assert blue.(initial) == 0
      assert blue.(open) > 32
      Headless.move(r, 1, 30)
      assert_receive {:raw, {:pointer_move, _}}
      send(pid, {:scene, fn -> scene(true) end})
      Headless.pixels_matching(&(blue.(&1) in 2..29))
      assert_receive {:application, {:over, _}}, 1500
      Headless.pixels_matching(&(&1 == open))
      send(pid, {:scene, fn -> scene(false) end})
      Headless.pixels_matching(&(blue.(&1) in 2..29))
      Headless.pixels_matching(&(&1 == initial))
      assert %{accepted: {_, 3}} = Headless.accepted_state(pid, 3)
    end
  end
end
