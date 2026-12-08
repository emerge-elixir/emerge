defmodule EmergeSkia.LiveDisjointTest do
  use ExUnit.Case, async: false
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  for policy <- [:reject, :warn_and_skip],
      axis <- [:width, :height],
      goal <- [:pixels, :weighted] do
    test "#{policy} displays changing ink and a #{goal} #{axis} on the same El" do
      {wrap, dim, cross, w, h, stride} =
        case unquote(axis) do
          :width -> {&row/2, &width/1, &height/1, 80, 10, 4}
          :height -> {&column/2, &height/1, &width/1, 10, 80, 40}
        end

      ink =
        Animation.animate(
          [[Transform.alpha(0.25)], [Transform.alpha(0.75)]],
          400,
          :linear,
          :loop
        )

      tree = fn target ->
        wrap.([dim.(px(80)), cross.(fill())], [
          el(
            [
              Background.color(:red),
              cross.(fill()),
              ink,
              Animation.change([dim.(target)], 600, :linear)
            ],
            none()
          ),
          el(
            [Background.color(:blue), dim.(fill()), cross.(fill()), Event.on_click(:peer)],
            none()
          )
        ])
      end

      {pid, r} =
        Headless.mount({w, h}, fn -> tree.(px(20)) end, [], unsupported_features: unquote(policy))

      pixel = fn p, i -> binary_part(p, stride * i, 4) end

      red = fn p, i ->
        case pixel.(p, i) do
          <<v, 0, 0, v>> when v in 64..191 -> true
          _ -> false
        end
      end

      Headless.pixels_matching(fn p -> red.(p, 19) and pixel.(p, 20) == <<0, 0, 255, 255>> end)

      send(
        pid,
        {:scene, fn -> tree.(if unquote(goal) == :weighted, do: fill(3), else: px(60)) end}
      )

      Headless.pixels_matching(fn p -> red.(p, 30) and pixel.(p, 50) == <<0, 0, 255, 255>> end)
      final = fn p -> red.(p, 59) and pixel.(p, 60) == <<0, 0, 255, 255>> end
      shown = Headless.pixels_matching(final)
      Headless.pixels_matching(fn p -> final.(p) and pixel.(p, 59) != pixel.(shown, 59) end)
      {x, y} = if w == 80, do: {62.0, 2.0}, else: {2.0, 62.0}
      for phase <- [:press, :release], do: Headless.button(r, phase, x, y)
      assert_receive {:application, {:peer, %{x: 2.0, y: 2.0}}}
    end
  end
end
