defmodule EmergeSkia.LiveLengthChangeTest do
  use ExUnit.Case, async: false
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp tree(length, child) do
    row([key(:root), width(px(600)), height(px(60))], [
      el(
        [
          key(:target),
          Animation.change([width(length)], 1000, :linear),
          height(fill()),
          Font.size(20),
          Background.color(:red),
          Interactive.mouse_over([Background.color(:blue)]),
          Event.on_mouse_enter(:entered)
        ],
        child
      ),
      el([key(:peer), width(fill()), height(fill())], none())
    ])
  end

  test "a public pixel-to-fill change advances real actor hit geometry" do
    changes(fn -> tree(px(40), none()) end, fn -> tree(fill(), none()) end, 200)
  end

  test "permissive submission retains a qualified fill-width change" do
    changes(fn -> tree(px(40), none()) end, fn -> tree(fill(), none()) end, 200, :warn_and_skip)
  end

  test "unchanged content width policy animates a descendant-only text update" do
    changes(
      fn -> tree(content(), text("S")) end,
      fn -> tree(content(), text("Something")) end,
      50
    )
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} changes a pixel height to a weighted Column allocation" do
      scene = fn h ->
        column([width(px(10)), height(px(80))], [
          el(
            [width(fill()), Animation.change([height(h)], 450, :linear), Background.color(:red)],
            none()
          ),
          el([width(fill()), height(fill()), Background.color(:blue)], none())
        ])
      end

      {pid, _} =
        Headless.mount({10, 80}, fn -> scene.(px(8)) end, [],
          unsupported_features: unquote(policy)
        )

      pixel = fn p, y -> binary_part(p, 40 * y, 4) end
      assert pixel.(Headless.pixels(), 8) == <<0, 0, 255, 255>>
      send(pid, {:scene, fn -> scene.(fill(3)) end})

      Headless.pixels_matching(fn p ->
        pixel.(p, 20) == <<255, 0, 0, 255>> and pixel.(p, 50) == <<0, 0, 255, 255>>
      end)

      Headless.pixels_matching(fn p ->
        pixel.(p, 59) == <<255, 0, 0, 255>> and pixel.(p, 60) == <<0, 0, 255, 255>>
      end)
    end

    test "#{policy} delivers an intermediate regular weighted width and the jointly allocated endpoint" do
      run = Animation.animate([[width(fill())], [width(fill(3))]], 480, :linear)

      tree =
        row([width(px(80)), height(px(10))], [
          el([width(px(8)), height(fill()), Background.color(:red), run], none()),
          el([width(fill()), height(fill()), Background.color(:blue)], none())
        ])

      Headless.mount({80, 10}, fn -> tree end, [], unsupported_features: unquote(policy))
      sample = fn p, x -> binary_part(p, 4 * x, 4) end

      Headless.pixels_matching(fn p ->
        sample.(p, 40) == <<255, 0, 0, 255>> and sample.(p, 54) == <<0, 0, 255, 255>>
      end)

      Headless.pixels_matching(fn p ->
        sample.(p, 59) == <<255, 0, 0, 255>> and sample.(p, 60) == <<0, 0, 255, 255>>
      end)
    end
  end

  defp changes(initial, edited, x, policy \\ :reject) do
    {pid, renderer} =
      Headless.mount({600, 60}, initial, [:pointer_move], unsupported_features: policy)

    before = Headless.pixels()
    :ok = Headless.move(renderer, x, 30)
    assert_receive {:raw, {:pointer_move, _}}
    refute_receive {:application, {:entered, _}}
    send(pid, {:scene, edited})
    # A symbolic switch would skip every intermediate width. Observe the edge
    # on actual frames; never prescribe times to the animation clock.
    width = fn pixels ->
      for(<<r, g, b, 255 <- binary_part(pixels, 600 * 4, 600 * 4)>>, {r, g, b} == {255, 0, 0},
        do: 1
      )
      |> length()
    end

    deadline = System.monotonic_time(:millisecond) + 2000
    advance(x, width, width.(before), false, deadline)
    assert_receive {:application, {:entered, %{x: _, y: _}}}, 500
  end

  defp advance(x, width, initial, intermediate?, deadline) do
    pixels = Headless.pixels(Kernel.max(deadline - System.monotonic_time(:millisecond), 0))

    if binary_part(pixels, (30 * 600 + x) * 4, 4) == <<0, 0, 255, 255>> do
      assert intermediate?, "jumped to hover without rendering an intermediate width"
    else
      w = width.(pixels)
      assert System.monotonic_time(:millisecond) < deadline
      advance(x, width, initial, intermediate? or (initial < w and w < x), deadline)
    end
  end
end
