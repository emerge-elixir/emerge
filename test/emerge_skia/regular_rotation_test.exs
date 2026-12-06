defmodule EmergeSkia.RegularRotationTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless
  alias EmergeSkia.TreeRenderer

  defp scene(turn) do
    row([width(px(120)), height(px(80))], [
      el([width(px(60)), height(px(20)), Background.color(:red), turn], none()),
      el([width(px(8)), height(px(8)), Background.color(:blue)], none())
    ])
  end

  defp export(turn) do
    TreeRenderer.render_to_pixels(scene(turn), [otp_app: :emerge, width: 120, height: 80], 5000)
  end

  for policy <- [:reject, :warn_and_skip], field <- [:layout, :paint] do
    test "#{policy} installs and finishes a #{field} rotation without an application tick" do
      turn = if unquote(field) == :layout, do: &rotate/1, else: &Transform.rotate/1
      first = export(turn.(-30))
      last = export(turn.(90))
      refute first == last
      motion = Animation.animate([[turn.(-30)], [turn.(90)]], 280, :linear)
      assert export(motion) == first

      {pid, _} =
        Headless.mount({120, 80}, fn -> scene(turn.(0)) end, [],
          unsupported_features: unquote(policy)
        )

      assert Headless.pixels() == export(turn.(0))
      send(pid, {:scene, fn -> scene(motion) end})
      assert Headless.pixels() == first
      Headless.pixels_matching(&(&1 != first and &1 != last))
      assert Headless.pixels_matching(&(&1 == last)) == last
      assert %{accepted: {_, 2}} = Headless.accepted_state(pid, 2)
      refute_receive {:emerge_skia_frame, _}, 100
    end
  end
end
