defmodule EmergeSkia.ListRowLifecycleTest do
  use ExUnit.Case, async: false
  use Emerge.UI
  alias Emerge.TestSupport.Headless
  alias EmergeSkia.TreeRenderer

  defp entrance,
    do:
      Animation.animate_enter(
        [
          [Transform.move_y(-12), Transform.alpha(0.1)],
          [Transform.move_y(0), Transform.alpha(1)]
        ],
        360,
        :ease_in
      )

  defp dismissal,
    do:
      Animation.animate_exit(
        [[Transform.move_x(0), Transform.alpha(1)], [Transform.move_x(32), Transform.alpha(0)]],
        500,
        :ease_out
      )

  defp list(kids, runs \\ []) do
    title =
      row(
        [
          key(:item),
          width(px(80)),
          height(px(20)),
          Background.color(:red),
          Event.on_press(:item) | runs
        ],
        kids || []
      )

    next =
      Input.button(
        [
          key(:next),
          width(fill()),
          height(px(20)),
          Background.color(:blue),
          Event.on_click(:next)
        ],
        none()
      )

    column([width(fill()), height(fill())], if(kids, do: [title, next], else: [next]))
  end

  defp pixel(p, x, y), do: binary_part(p, 4 * (96 * y + x), 4)

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} displays a list departure without retaining input over the advancing follower" do
      kids = [text("one"), text("two")]
      tree = list(kids, [entrance(), dismissal()])
      opts = [width: 96, height: 48, otp_app: :emerge]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3],
          do: assert(render.(tree, opts, 5000) == render.(list(kids), opts, 5000))

      {pid, r} =
        Headless.mount({96, 48}, fn -> tree end, [:pointer_button],
          unsupported_features: unquote(policy)
        )

      red = <<255, 0, 0, 255>>
      blue = <<0, 0, 255, 255>>
      clear = <<0, 0, 0, 0>>

      Headless.pixels_matching(fn p ->
        match?(<<a, 0, 0, a>> when a in 20..220, pixel(p, 74, 2)) and pixel(p, 74, 19) == clear
      end)

      Headless.pixels_matching(fn p -> pixel(p, 74, 19) == red end)
      send(pid, {:scene, fn -> list(nil) end})

      Headless.pixels_matching(fn p ->
        pixel(p, 2, 18) == clear and match?(<<a, 0, 0, a>> when a in 70..210, pixel(p, 74, 18)) and
          pixel(p, 74, 23) == blue
      end)

      for edge <- [:press, :release], do: Headless.button(r, edge, 74, 18)
      assert_receive {:raw, {:pointer_button, {:left, :release, [], _}}}
      refute_received {:application, :item}
      Headless.pixels_matching(fn p -> pixel(p, 2, 2) == blue and pixel(p, 2, 23) == clear end)
      for edge <- [:press, :release], do: Headless.button(r, edge, 2, 2)
      assert_receive {:application, {:next, %{x: 2.0, y: 2.0}}}
    end

    test "#{policy} dismisses a hovered button with its displayed ink but without its route" do
      child =
        Input.button(
          [
            width(fill()),
            height(fill()),
            Background.color(:red),
            Interactive.mouse_over([Background.color(color_rgb(0, 255, 0))]),
            Event.on_click(:title)
          ],
          paragraph([width(fill())], [text("Edit")])
        )

      tree = list([child], [dismissal()])
      opts = [width: 96, height: 48, otp_app: :emerge]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3],
          do: assert(render.(tree, opts, 5000) == render.(list([child]), opts, 5000))

      {pid, r} =
        Headless.mount({96, 48}, fn -> tree end, [:pointer_button],
          unsupported_features: unquote(policy)
        )

      Headless.pixels_matching(fn p -> pixel(p, 74, 18) == <<255, 0, 0, 255>> end)
      Headless.move(r, 74, 18)
      Headless.pixels_matching(fn p -> pixel(p, 74, 18) == <<0, 255, 0, 255>> end)
      send(pid, {:scene, fn -> list(nil) end})

      Headless.pixels_matching(fn p ->
        pixel(p, 2, 18) == <<0, 0, 0, 0>> and
          match?(<<0, a, 0, a>> when a in 70..210, pixel(p, 74, 18)) and
          pixel(p, 74, 23) == <<0, 0, 255, 255>>
      end)

      for edge <- [:press, :release], do: Headless.button(r, edge, 74, 18)
      assert_receive {:raw, {:pointer_button, {:left, :release, [], _}}}
      refute_received {:application, {:title, _}}
      refute_received {:application, :item}

      Headless.pixels_matching(fn p ->
        pixel(p, 2, 2) == <<0, 0, 255, 255>> and pixel(p, 2, 23) == <<0, 0, 0, 0>>
      end)

      for edge <- [:press, :release], do: Headless.button(r, edge, 2, 2)
      assert_receive {:application, {:next, %{x: 2.0, y: 2.0}}}
    end
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} keeps a nested editor's ink but not its click route during dismissal" do
      child =
        Input.button(
          [width(fill()), height(fill()), Event.on_click(:title)],
          Input.text([], "Edit")
        )

      tree = list([child], [dismissal()])

      {pid, r} =
        Headless.mount({96, 48}, fn -> tree end, [:pointer_button],
          unsupported_features: unquote(policy)
        )

      Headless.pixels_matching(fn p -> pixel(p, 74, 18) == <<255, 0, 0, 255>> end)
      send(pid, {:scene, fn -> list(nil) end})

      Headless.pixels_matching(fn p ->
        match?(<<a, 0, 0, a>> when a in 80..220, pixel(p, 74, 18))
      end)

      for edge <- [:press, :release], do: Headless.button(r, edge, 74, 18)
      assert_receive {:raw, {:pointer_button, {:left, :release, [], _}}}
      refute_received {:application, {:title, _}}
      Headless.pixels_matching(fn p -> pixel(p, 2, 2) == <<0, 0, 255, 255>> end)
    end
  end
end
