defmodule EmergeSkia.DisclosureTest do
  use ExUnit.Case, async: false
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp group(name, children) do
    header =
      el([key({:header, name}), width(fill()), height(px(8)), Background.color(:white)], none())

    body =
      if children do
        column(
          [
            key({:body, name}),
            width(fill()),
            height(content()),
            scrollbar_y(),
            spacing(2),
            Event.on_click(:dismiss),
            Animation.animate_enter([[height(px(0))], [height(content())]], 180, :ease_out),
            Animation.animate_exit([[height(content())], [height(px(0))]], 150, :ease_in)
          ],
          children
        )
      end

    column([key(name), width(fill())], [header | List.wrap(body)])
  end

  defp scene(level) do
    rows =
      if level == 2 do
        for i <- 1..3 do
          el(
            [
              key(i),
              width(fill()),
              height(px(20)),
              Background.color(:red),
              Event.on_click({:edit, i})
            ],
            none()
          )
        end
      end

    outer = group(:outer, if(level > 0, do: [group(:inner, rows)]))
    peer = el([key(:peer), width(fill()), height(px(8)), Background.color(:blue)], none())
    column([width(fill()), height(fill()), scrollbar_y()], [outer, peer])
  end

  defp follower(pixels) do
    Enum.find(0..95, fn y -> binary_part(pixels, 4 * (y * 64 + 4), 4) == <<0, 0, 255, 255>> end)
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} opens and closes nested scrolling groups and moves following rows" do
      {pid, _} =
        Headless.mount({64, 96}, fn -> scene(0) end, [], unsupported_features: unquote(policy))

      closed = Headless.pixels()
      assert follower(closed) == 8
      show = fn n -> send(pid, {:scene, fn -> scene(n) end}) end
      show.(1)

      first =
        EmergeSkia.TreeRenderer.render_to_pixels(
          scene(1),
          [otp_app: :emerge, width: 64, height: 96],
          5000
        )

      assert follower(first) == 16
      Headless.pixels_matching(&(&1 == first))
      show.(2)
      Headless.pixels_matching(&(follower(&1) in 18..78))

      expanded =
        EmergeSkia.TreeRenderer.render_to_pixels(
          scene(2),
          [otp_app: :emerge, width: 64, height: 96],
          5000
        )

      assert follower(expanded) == 80
      Headless.pixels_matching(&(&1 == expanded))
      assert binary_part(expanded, 4 * (64 * 79 + 4), 4) == <<255, 0, 0, 255>>
      show.(1)
      Headless.pixels_matching(&(follower(&1) in 18..78))
      Headless.pixels_matching(&(&1 == first))
      show.(0)
      Headless.pixels_matching(&(&1 == closed))
      show.(2)
      Headless.pixels_matching(&(follower(&1) in 18..78))
      Headless.pixels_matching(&(&1 == expanded))
      show.(0)
      Headless.pixels_matching(&(follower(&1) in 18..78))
      Headless.pixels_matching(&(&1 == closed))
    end
  end
end
