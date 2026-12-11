defmodule EmergeSkia.ContentAccordionChangeTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp scene(open?, animate? \\ true) do
    h =
      if animate?,
        do: Animation.change([height(content())], 500, :linear),
        else: height(content())

    column([width(fill())], [
      el(
        [
          key(:details),
          width(fill()),
          h,
          Background.color(:red)
        ],
        if(open?,
          do: paragraph([width(fill()), padding(8)], [text("Show details with wrapped text")]),
          else: none()
        )
      ),
      el(
        [
          key(:following),
          width(fill()),
          height(px(10)),
          Background.color(:blue),
          Event.on_mouse_enter(:over)
        ],
        none()
      )
    ])
  end

  test "viewport fill accordion RGBA and PNG use the ordinary open and closed heights" do
    opts = [width: 120, height: 140, otp_app: :emerge]

    for open? <- [false, true] do
      wrap = fn animate? -> el([width(fill()), height(fill())], scene(open?, animate?)) end

      for render <- [
            &EmergeSkia.TreeRenderer.render_to_pixels/3,
            &EmergeSkia.TreeRenderer.render_to_png/3
          ] do
        assert render.(wrap.(true), opts, 5000) == render.(wrap.(false), opts, 5000)
      end
    end
  end

  for policy <- [:reject, :warn_and_skip], host <- [:column_root, :viewport_fill] do
    test "#{policy} reflows the following listener across a stationary pointer in #{host}" do
      tree = fn open? ->
        case unquote(host) do
          :column_root -> scene(open?)
          :viewport_fill -> el([width(fill()), height(fill())], scene(open?))
        end
      end

      {pid, r} =
        Headless.mount({120, 140}, fn -> tree.(false) end, [:pointer_move],
          unsupported_features: unquote(policy)
        )

      initial = Headless.pixels()

      open =
        EmergeSkia.TreeRenderer.render_to_pixels(
          tree.(true),
          [width: 120, height: 140, otp_app: :emerge],
          5000
        )

      blue = fn p ->
        Enum.find(0..139, fn y -> binary_part(p, (120 * y + 1) * 4, 4) == <<0, 0, 255, 255>> end)
      end

      assert blue.(initial) == 0
      assert blue.(open) > 32
      Headless.move(r, 1, 30)
      assert_receive {:raw, {:pointer_move, _}}
      send(pid, {:scene, fn -> tree.(true) end})
      Headless.pixels_matching(&(blue.(&1) in 2..29))
      assert_receive {:application, {:over, _}}, 1500
      Headless.pixels_matching(&(&1 == open))
      refute_received {:application, {:over, _}}
      send(pid, {:scene, fn -> tree.(false) end})
      Headless.pixels_matching(&(blue.(&1) in 2..29))
      assert_receive {:application, {:over, _}}, 1500
      Headless.pixels_matching(&(&1 == initial))
      assert %{accepted: {_, 3}} = Headless.accepted_state(pid, 3)
    end
  end

  defp paragraphs(words, policy) do
    parent =
      column([width(fill())], [
        column(
          [key(:body), width(fill()), padding(3), spacing(5), policy, Background.color(:red)],
          [
            row([width(fill())], [
              paragraph([width(fill())], [text(words)]),
              el([width(px(5)), height(px(5))], none())
            ]),
            paragraph([width(fill())], [text("Second")])
          ]
        ),
        el(
          [
            key(:follower),
            width(fill()),
            height(px(10)),
            Background.color(:blue),
            Event.on_click(:follower)
          ],
          none()
        )
      ])

    row([width(px(128)), height(px(180))], [parent, el([width(px(8)), height(px(4))], none())])
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} reflows the second paragraph and moves the following click target" do
      h = Animation.change([height(content())], 500, :linear)
      new = "Several words wrap at the width left by the chip."
      long = paragraphs(new, h)
      opts = [otp_app: :emerge, width: 128, height: 180]
      ordinary = paragraphs(new, height(content()))

      for render <- [
            &EmergeSkia.TreeRenderer.render_to_pixels/3,
            &EmergeSkia.TreeRenderer.render_to_png/3
          ] do
        assert render.(long, opts, 5000) == render.(ordinary, opts, 5000)
      end

      {pid, r} =
        Headless.mount({128, 180}, fn -> paragraphs("One", h) end, [],
          unsupported_features: unquote(policy)
        )

      follower = fn pixels ->
        Enum.find(0..179, fn y ->
          binary_part(pixels, (128 * y + 1) * 4, 4) == <<0, 0, 255, 255>>
        end)
      end

      from = follower.(Headless.pixels())
      pixels = EmergeSkia.TreeRenderer.render_to_pixels(ordinary, opts, 5000)
      to = follower.(pixels)
      assert is_integer(from) and is_integer(to) and from < to, inspect({from, to})
      send(pid, {:scene, fn -> paragraphs(new, h) end})
      Headless.pixels_matching(&(follower.(&1) in (from + 1)..(to - 1)))
      Headless.pixels_matching(&(&1 == pixels))
      for edge <- [:press, :release], do: Headless.button(r, edge, 2, to + 3)
      assert_receive {:application, {:follower, %{x: 2.0, y: y}}}
      assert_in_delta y, 3.0, 1.0
    end
  end

  defp gallery(path, h) do
    column([width(fill())], [
      column([width(fill()), padding(3), spacing(5), h, Background.color(:red)], [
        image([width(fill()), Event.on_click(:photo)], path),
        paragraph([width(fill())], [text("Caption")])
      ]),
      el([width(fill()), height(px(10)), Background.color(:blue), Event.on_click(:next)], none())
    ])
  end

  for policy <- [:reject, :warn_and_skip], sized <- [true, false] do
    test "#{policy} reflows a replacement image and its following listener (decode_at_size=#{sized})" do
      a = "test_assets/single_axis_wide.png"
      b = "test_assets/alpha_grid.png"
      change = Animation.change([height(content())], 500, :linear)
      opts = [otp_app: :emerge, width: 106, height: 140, assets: [decode_at_size: unquote(sized)]]

      pixels = fn name ->
        EmergeSkia.TreeRenderer.render_to_pixels(gallery(name, height(content())), opts, 5000)
      end

      blue = fn p ->
        Enum.find(0..139, fn y -> binary_part(p, 4 * 106 * y, 4) == <<0, 0, 255, 255>> end)
      end

      from = pixels.(a)
      to = pixels.(b)
      start = blue.(from)
      goal = blue.(to)
      assert goal - start == 10
      assert EmergeSkia.TreeRenderer.render_to_pixels(gallery(b, change), opts, 5000) == to

      assert EmergeSkia.TreeRenderer.render_to_png(gallery(b, change), opts, 5000) ==
               EmergeSkia.TreeRenderer.render_to_png(gallery(b, height(content())), opts, 5000)

      {pid, r} =
        Headless.mount({106, 140}, fn -> gallery(a, change) end, [],
          unsupported_features: unquote(policy),
          decode_at_size: unquote(sized)
        )

      Headless.pixels_matching(&(&1 == from))
      send(pid, {:scene, fn -> gallery(b, change) end})
      Headless.pixels_matching(&(blue.(&1) in (start + 1)..(goal - 1)))
      Headless.pixels_matching(&(&1 == to))
      for edge <- [:press, :release], do: Headless.button(r, edge, 2, goal + 3)
      assert_receive {:application, {:next, %{x: 2.0, y: local}}}
      assert_in_delta local, 3, 1
    end
  end
end
