defmodule EmergeSkia.EnterTranslationTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp card(animate?) do
    motion =
      Animation.animate_enter(
        [[Transform.move_x(48), Transform.alpha(0)], [Transform.move_x(8), Transform.alpha(0.8)]],
        500,
        :linear
      )

    el(
      [width(fill()), height(fill())],
      el(
        [width(px(16)), height(fill()), Background.color(:red), Event.on_mouse_enter(:over)] ++
          if(animate?, do: [motion], else: []),
        none()
      )
    )
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} installs the entering pose and releases to ordinary painted and hit geometry" do
      animated = card(true)
      opts = [width: 80, height: 20, otp_app: :emerge]
      plain = EmergeSkia.TreeRenderer.render_to_pixels(card(false), opts, 5000)
      assert EmergeSkia.TreeRenderer.render_to_pixels(animated, opts, 5000) == plain

      {pid, r} =
        Headless.mount({80, 20}, fn -> card(true) end, [:pointer_move],
          unsupported_features: unquote(policy)
        )

      first = Headless.pixels()
      assert first == :binary.copy(<<0, 0, 0, 0>>, 80 * 20)
      Headless.move(r, 3, 5)
      assert_receive {:raw, {:pointer_move, _}}

      Headless.pixels_matching(fn p ->
        <<_, _, _, a>> = binary_part(p, 37 * 4, 4)
        a in 1..203
      end)

      refute_received {:application, {:over, _}}
      assert Headless.pixels_matching(&(&1 == plain)) == plain
      assert_receive {:application, {:over, _}}
      assert %{accepted: {_, 1}} = Headless.accepted_state(pid, 1)
    end
  end
end
