defmodule EmergeSkia.WrappedFillAnimationTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless
  alias EmergeSkia.TreeRenderer

  defp cells(mode) do
    cell = fn w, ink, id, extra ->
      el(
        [key(id), width(w), height(px(10)), Background.color(ink), Event.on_click(id) | extra],
        none()
      )
    end

    forward = fn w, ms, ink, id ->
      case mode do
        :initial ->
          cell.(px(w), ink, id, [])

        :terminal ->
          cell.(fill(), ink, id, [])

        :run ->
          cell.(fill(), ink, id, [
            Animation.animate([[width(px(w))], [width(fill())]], ms, :linear)
          ])
      end
    end

    wrapped_row([width(px(100)), height(px(50)), spacing(2)], [
      forward.(80, 600, :red, :a),
      cell.(px(40), :green, :b, []),
      forward.(4, 1200, :blue, :c),
      cell.(px(70), :white, :d, []),
      cell.(fill(), :yellow, :tail, [])
    ])
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} uses ordinary wrap lines for sampled pixel-to-fill widths" do
      opts = [width: 100, height: 50, otp_app: :emerge]
      run = cells(:run)
      first = cells(:initial)

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3],
          do: assert(render.(run, opts, 5000) == render.(first, opts, 5000))

      initial = TreeRenderer.render_to_pixels(first, opts, 5000)
      goal = TreeRenderer.render_to_pixels(cells(:terminal), opts, 5000)

      {_, r} =
        Headless.mount({100, 50}, fn -> cells(:run) end, [],
          unsupported_features: unquote(policy)
        )

      Headless.pixels_matching(&(&1 == initial))
      # Blue has moved to the leading edge of line two; the 70px chip fits beside it.
      Headless.pixels_matching(fn p ->
        binary_part(p, 4 * (14 * 100 + 1), 4) == <<0, 0, 255, 255>> and
          binary_part(p, 4 * (14 * 100 + 32), 4) == <<255, 255, 255, 255>>
      end)

      Headless.pixels_matching(&(&1 == goal))
      for edge <- [:press, :release], do: Headless.button(r, edge, 74, 3)
      assert_receive {:application, {:c, %{x: 2.0, y: 3.0}}}
    end
  end
end
