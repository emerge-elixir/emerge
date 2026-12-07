defmodule EmergeSkia.LiveExitTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp strip(show?, policy) do
    departed =
      if show? do
        [
          el(
            [
              key(:card),
              width(px(24)),
              height(fill()),
              Background.color(:red),
              Event.on_press(:card),
              policy
            ],
            text("bye")
          )
        ]
      else
        []
      end

    row(
      [width(fill()), height(fill())],
      departed ++
        [
          el(
            [
              key(:peer),
              width(fill()),
              height(fill()),
              Background.color(:blue),
              Event.on_click(:peer)
            ],
            none()
          )
        ]
    )
  end

  defp ink(p, x), do: binary_part(p, x * 4, 4)

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} keeps a fading removal in layout without its press route" do
      exit =
        Animation.animate_exit(
          [[Transform.move_x(0), Transform.alpha(1)], [Transform.move_x(10), Transform.alpha(0)]],
          450,
          :linear
        )

      {pid, r} =
        Headless.mount({80, 16}, fn -> strip(true, exit) end, [:pointer_button],
          unsupported_features: unquote(policy)
        )

      assert ink(Headless.pixels(), 23) == <<255, 0, 0, 255>>
      for edge <- [:press, :release], do: Headless.button(r, edge, 18, 8)
      assert_receive {:application, :card}
      assert_receive {:raw, {:pointer_button, {:left, :release, [], _}}}
      send(pid, {:scene, fn -> strip(false, exit) end})

      Headless.pixels_matching(fn p ->
        <<_, _, _, a>> = ink(p, 23)
        ink(p, 1) == <<0, 0, 0, 0>> and a in 15..230 and ink(p, 50) == <<0, 0, 255, 255>>
      end)

      for edge <- [:press, :release], do: Headless.button(r, edge, 18, 8)
      assert_receive {:raw, {:pointer_button, {:left, :release, [], _}}}
      refute_received {:application, :card}
      Headless.pixels_matching(&(ink(&1, 1) == <<0, 0, 255, 255>>))
      for edge <- [:press, :release], do: Headless.button(r, edge, 5, 8)
      assert_receive {:application, {:peer, %{x: 5.0, y: 8.0}}}
      refute_received {:application, :card}
      assert %{accepted: {_, 2}} = Headless.accepted_state(pid, 2)
    end
  end
end
