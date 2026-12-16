defmodule EmergeSkia.LiveFeedbackGroupTest do
  use ExUnit.Case, async: false
  use Emerge.UI
  alias Emerge.TestSupport.Headless
  alias EmergeSkia.TreeRenderer

  for {kind, axis} <- [wrapped_row: :width, wrapped_row: :height, column: :width] do
    test "detached export keeps the first #{axis} of a #{kind} loop when its row changes content size" do
      build = if unquote(kind) == :wrapped_row, do: &wrapped_row/2, else: &column/2

      {dim, cross} =
        if unquote(axis) == :width, do: {&width/1, &height/1}, else: {&height/1, &width/1}

      scene = fn driver, goal ->
        card =
          build.([driver, cross.(content()), Background.color(:red)], [
            el([width(px(5)), height(px(4)), Background.color(:green)], none())
          ])

        row([dim.(px(40)), goal, Background.color(:blue)], [card])
      end

      driver = Animation.animate([[dim.(px(12))], [dim.(fill())]], 1200, :linear, :loop)
      tree = scene.(driver, Animation.change([cross.(content())], 500, :linear))
      unpaired = scene.(driver, cross.(content()))
      first = scene.(dim.(px(12)), cross.(content()))
      opts = [otp_app: :emerge, width: 48, height: 48]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3] do
        expected = render.(first, opts, 5000)
        assert render.(tree, opts, 5000) == expected
        assert render.(unpaired, opts, 5000) == expected
      end
    end
  end

  for policy <- [:reject, :warn_and_skip], kind <- [:wrapped_row, :column] do
    test "#{policy} reflows the changing height without pausing a #{kind} width loop" do
      build = if unquote(kind) == :wrapped_row, do: &wrapped_row/2, else: &column/2

      scene = fn h ->
        cells =
          for id <- 1..8,
              do: el([key(id), width(px(4)), height(px(2)), Background.color(:blue)], none())

        card =
          build.(
            [
              key(:box),
              Background.color(:red),
              Animation.animate([[width(px(8))], [width(fill())]], 1200, :linear, :loop),
              Animation.change([height(h)], 500, :linear)
            ],
            cells
          )

        row([width(px(60)), height(px(24))], [card])
      end

      {pid, _} =
        Headless.mount({60, 24}, fn -> scene.(px(20)) end, [],
          unsupported_features: unquote(policy)
        )

      red = <<255, 0, 0, 255>>
      clear = <<0, 0, 0, 0>>
      pixel = fn bytes, x, y -> binary_part(bytes, 4 * (60 * y + x), 4) end
      Headless.pixels_matching(&(pixel.(&1, 7, 19) == red and pixel.(&1, 8, 19) == clear))
      send(pid, {:scene, fn -> scene.(content()) end})
      Headless.pixels_matching(&(pixel.(&1, 12, 10) == red and pixel.(&1, 1, 19) == clear))
      height = if unquote(kind) == :wrapped_row, do: 2, else: 16

      Headless.pixels_matching(
        &(pixel.(&1, 1, height) == clear and pixel.(&1, 42, height - 1) == red)
      )
    end
  end

  for policy <- [:reject, :warn_and_skip], axis <- [:width, :height] do
    test "#{policy} releases a finite #{axis} between two continuing weighted loops" do
      {lane, dim, cross, size, stride} =
        if unquote(axis) == :width,
          do: {&row/2, &width/1, height(px(10)), {600, 10}, 4},
          else: {&column/2, &height/1, width(px(10)), {10, 600}, 40}

      cell = fn ink, start, goal, ms, repeat ->
        el(
          [
            Background.color(ink),
            dim.(fill()),
            cross,
            Animation.animate([[dim.(px(start))], [dim.(goal)]], ms, :linear, repeat)
          ],
          none()
        )
      end

      Headless.mount(
        size,
        fn ->
          lane.([dim.(px(600)), cross], [
            cell.(:red, 40, fill(), 600, :once),
            cell.(:blue, 200, fill(), 1200, :loop),
            cell.(:green, 80, fill(2), 600, :loop)
          ])
        end,
        [],
        unsupported_features: unquote(policy)
      )

      pixel = fn bytes, i -> binary_part(bytes, i * stride, 4) end
      red = <<255, 0, 0, 255>>
      blue = <<0, 0, 255, 255>>
      green = fn bytes, i -> match?(<<0, g, 0, 255>> when g > 0, pixel.(bytes, i)) end

      Headless.pixels_matching(
        &(pixel.(&1, 39) == red and pixel.(&1, 40) == blue and green.(&1, 319))
      )

      Headless.pixels_matching(
        &(pixel.(&1, 85) == red and pixel.(&1, 150) == blue and green.(&1, 410))
      )

      Headless.pixels_matching(
        &(pixel.(&1, 280) == red and pixel.(&1, 400) == blue and green.(&1, 598))
      )

      Headless.pixels_matching(&(pixel.(&1, 240) == blue and green.(&1, 598)))
    end

    test "#{policy} resolves two finite #{axis} owners against one continuing loop" do
      {outer, linear, dim, cross, w, h, stride} =
        if unquote(axis) == :width,
          do: {&column/2, &row/2, &width/1, &height/1, 600, 10, 4},
          else: {&row/2, &column/2, &height/1, &width/1, 10, 600, 40}

      cell = fn ink, from, ms, repeat, runs, declared ->
        run =
          if runs,
            do: [Animation.animate([[dim.(px(from))], [dim.(fill())]], ms, :linear, repeat)],
            else: []

        el(
          [dim.(px(declared)), cross.(px(10)), Background.color(ink), Event.on_click(ink) | run],
          none()
        )
      end

      scene = fn motion, loop, ink, start ->
        outer.([dim.(px(600)), cross.(px(10))], [
          linear.([dim.(fill()), cross.(px(10))], [
            cell.(:red, 40, 950, :once, motion, if(motion, do: 4, else: 40)),
            cell.(:green, 40, 950, :once, motion, if(motion, do: 4, else: 40)),
            cell.(ink, start, 1900, :loop, loop, if(motion, do: 4, else: start))
          ])
        ])
      end

      tree = scene.(true, true, :blue, 200)
      plain = scene.(false, false, :blue, 200)
      opts = [otp_app: :emerge, width: w, height: h]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3],
          do: assert(render.(tree, opts, 5000) == render.(plain, opts, 5000))

      {pid, r} = Headless.mount({w, h}, fn -> tree end, [], unsupported_features: unquote(policy))
      pixel = fn p, i -> binary_part(p, stride * i, 4) end
      red = <<255, 0, 0, 255>>
      blue = <<0, 0, 255, 255>>
      yellow = <<255, 255, 0, 255>>
      clear = <<0, 0, 0, 0>>
      green = fn p, i -> match?(<<0, g, 0, 255>> when g > 0, pixel.(p, i)) end

      Headless.pixels_matching(fn p ->
        pixel.(p, 39) == red and green.(p, 79) and pixel.(p, 279) == blue and
          pixel.(p, 330) == clear
      end)

      Headless.pixels_matching(fn p ->
        pixel.(p, 64) == red and green.(p, 126) and pixel.(p, 330) == blue and
          pixel.(p, 555) == clear
      end)

      send(pid, {:scene, fn -> scene.(true, true, :yellow, 80) end})

      Headless.pixels_matching(fn p ->
        pixel.(p, 64) == red and pixel.(p, 215) == yellow and pixel.(p, 420) == clear
      end)

      Headless.pixels_matching(fn p -> pixel.(p, 598) == yellow end)
      send(pid, {:scene, fn -> scene.(true, false, :blue, 4) end})

      Headless.pixels_matching(fn p ->
        pixel.(p, 297) == red and green.(p, 595) and pixel.(p, 596) == blue
      end)

      {x, y} = if unquote(axis) == :width, do: {598.0, 2.0}, else: {2.0, 598.0}
      for ph <- [:press, :release], do: Headless.button(r, ph, x, y)
      assert_receive {:application, {:blue, %{x: 2.0, y: 2.0}}}
    end
  end
end
