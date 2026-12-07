defmodule EmergeSkia.ContentLabelChangeTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp scene(word) do
    row([width(fill()), height(fill())], [
      el(
        [
          Animation.change([width(content())], 500, :linear),
          Font.size(20),
          height(fill()),
          Background.color(:red),
          Interactive.mouse_over([Background.color(:blue)]),
          Event.on_mouse_enter(:over)
        ],
        text(word)
      ),
      el([width(fill()), height(fill())], none())
    ])
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} installs intermediate label widths and only hovers the displayed text owner" do
      {pid, r} =
        Headless.mount({600, 60}, fn -> scene("S") end, [:pointer_move],
          unsupported_features: unquote(policy)
        )

      initial = Headless.pixels()

      assert initial ==
               EmergeSkia.TreeRenderer.render_to_pixels(
                 scene("S"),
                 [width: 600, height: 60, otp_app: :emerge],
                 5_000
               )

      Headless.move(r, 50, 30)
      assert_receive {:raw, {:pointer_move, _}}
      send(pid, {:scene, fn -> scene("Something") end})

      red = fn pixels ->
        for <<r, g, b, 255 <- binary_part(pixels, 600 * 4, 600 * 4)>>, {r, g, b} == {255, 0, 0},
          reduce: 0 do
          n -> n + 1
        end
      end

      Headless.pixels_matching(&(red.(&1) > red.(initial) and red.(&1) < 50))
      assert_receive {:application, {:over, _}}, 1500
      Headless.pixels_matching(&(binary_part(&1, (600 * 30 + 50) * 4, 4) == <<0, 0, 255, 255>>))
      assert %{accepted: {_, 2}} = Headless.accepted_state(pid, 2)
    end
  end
end
