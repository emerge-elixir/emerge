defmodule EmergeSkia.LiveExitTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp strip(show?, policy, base \\ 24) do
    departed =
      if show? do
        [
          el(
            [
              key(:card),
              width(px(base)),
              height(fill()),
              Background.color(:red),
              Event.on_press(:card)
              | List.wrap(policy)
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

  defp run(:regular, rows), do: Animation.animate(rows, 640, :linear, :loop)
  defp run(:entrance, rows), do: Animation.animate_enter(rows, 640, :linear, :loop)

  defp ink(p, x), do: binary_part(p, x * 4, 4)

  test "a regular paint card can depart under the permissive policy" do
    regular =
      Animation.animate(
        [[Background.color(:green)], [Background.color(:green)]],
        500,
        :linear,
        :loop
      )

    exit = Animation.animate_exit([[Transform.alpha(1)], [Transform.alpha(0)]], 250, :linear)

    {pid, _} =
      Headless.mount({80, 16}, fn -> strip(true, [regular, exit]) end, [],
        unsupported_features: :warn_and_skip
      )

    assert ink(Headless.pixels(), 23) == <<0, 255, 0, 255>>
    send(pid, {:scene, fn -> strip(false, []) end})

    Headless.pixels_matching(fn p ->
      case ink(p, 23) do
        <<0, g, 0, a>> -> a in 15..230 and g > 0
        _ -> false
      end
    end)

    Headless.pixels_matching(&(ink(&1, 1) == <<0, 0, 255, 255>>))
  end

  for policy <- [:reject, :warn_and_skip] do
    for kind <- [:regular, :entrance] do
      test "#{policy} freezes the displayed #{kind} pixel width for a paint-only cut" do
        spec = run(unquote(kind), [[width(px(20))], [width(px(44))]])
        exit = Animation.animate_exit([[Transform.alpha(1)], [Transform.alpha(0)]], 480, :linear)

        {pid, _} =
          Headless.mount({80, 16}, fn -> strip(true, [exit, spec], 4) end, [],
            unsupported_features: unquote(policy)
          )

        Headless.pixels_matching(fn p ->
          ink(p, 25) == <<255, 0, 0, 255>> and ink(p, 40) == <<0, 0, 255, 255>>
        end)

        send(pid, {:scene, fn -> strip(false, []) end})

        Headless.pixels_matching(fn p ->
          case ink(p, 19) do
            <<a, 0, 0, a>> when a in 20..220 -> ink(p, 45) == <<0, 0, 255, 255>>
            _ -> false
          end
        end)

        Headless.pixels_matching(&(ink(&1, 1) == <<0, 0, 255, 255>>))
      end
    end

    test "#{policy} shrinks the departing slot before its fill peer takes the released pixels" do
      exit =
        Animation.animate_exit(
          [[width(px(80)), Transform.alpha(1)], [width(px(2)), Transform.alpha(0)]],
          550,
          :linear
        )

      {pid, r} =
        Headless.mount({80, 16}, fn -> strip(true, exit) end, [:pointer_button],
          unsupported_features: unquote(policy)
        )

      assert ink(Headless.pixels(), 23) == <<255, 0, 0, 255>>
      send(pid, {:scene, fn -> strip(false, []) end})

      Headless.pixels_matching(fn p ->
        case ink(p, 4) do
          <<a, 0, 0, a>> when a in 80..195 -> ink(p, 21) == <<0, 0, 255, 255>>
          _ -> false
        end
      end)

      for phase <- [:press, :release], do: Headless.button(r, phase, 1, 1)
      assert_receive {:raw, {:pointer_button, {:left, :release, [], _}}}
      refute_received {:application, :card}
      Headless.pixels_matching(&(ink(&1, 0) == <<0, 0, 255, 255>>))
      for phase <- [:press, :release], do: Headless.button(r, phase, 6, 6)
      assert_receive {:application, {:peer, %{x: 6.0, y: 6.0}}}
    end

    test "#{policy} fades an interrupted change from the displayed offset" do
      exit = Animation.animate_exit([[Transform.alpha(1)], [Transform.alpha(0)]], 350, :linear)

      card = fn x ->
        strip(true, [Animation.change([Transform.move_x(x)], 900, :linear), exit])
      end

      {pid, _} =
        Headless.mount({80, 16}, fn -> card.(0) end, [], unsupported_features: unquote(policy))

      assert ink(Headless.pixels(), 0) == <<255, 0, 0, 255>>
      send(pid, {:scene, fn -> card.(20) end})

      Headless.pixels_matching(fn p ->
        ink(p, 0) == <<0, 0, 0, 0>> and ink(p, 10) == <<255, 0, 0, 255>>
      end)

      send(pid, {:scene, fn -> strip(false, []) end})

      Headless.pixels_matching(fn p ->
        case ink(p, 18) do
          <<r, 0, 0, r>> -> r in 20..220 and ink(p, 0) == <<0, 0, 0, 0>>
          _ -> false
        end
      end)

      Headless.pixels_matching(&(ink(&1, 1) == <<0, 0, 255, 255>>))
    end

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
