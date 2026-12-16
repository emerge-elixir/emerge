defmodule EmergeSkia.AnimatedBackgroundTest do
  use ExUnit.Case, async: false
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp owner(kind, attrs) when kind in [:el, :resizing_el], do: el(attrs, none())
  defp owner(:row, attrs), do: row(attrs, [])
  defp owner(:column, attrs), do: column(attrs, [])
  defp owner(:wrapped_row, attrs), do: wrapped_row(attrs, [])
  defp owner(:svg, attrs), do: svg(attrs, "test_assets/gradient_mask.svg")

  defp scene(kind, attrs, w \\ 20) do
    column([width(px(80)), height(px(48))], [
      owner(kind, [if(w, do: width(px(w))), height(px(24)) | attrs])
    ])
  end

  defp still(tree, opts \\ []) do
    EmergeSkia.TreeRenderer.render_to_pixels(
      tree,
      [width: 80, height: 48, otp_app: :emerge] ++ opts,
      3000
    )
  end

  defp resize_exit(:svg), do: nil

  defp resize_exit(_),
    do: Animation.animate_exit([[width(px(40))], [width(px(20))]], 300, :linear)

  for kind <- [:el, :row, :svg], policy <- [:reject, :warn_and_skip] do
    test "#{policy} keeps a constant file on a turning #{kind} across interaction and release" do
      kind = unquote(kind)
      resize = resize_exit(kind)
      art = Background.tiled("test_assets/alpha_grid.png")

      fields = fn bg, n, alpha ->
        [
          bg,
          Border.color(color_rgb(220 * n, 40, 20)),
          Transform.move_x(14 * n),
          Transform.move_y(6 * n),
          Transform.rotate(90 * n),
          Transform.scale(1 - 0.25 * n),
          Transform.alpha(alpha)
        ]
      end

      start = fields.(art, 0, 1)
      finish = fields.(art, 1, 0.5)
      run = Animation.animate([start, finish], 400, :linear)
      enter = Background.color(:cyan)
      build = fn attrs -> scene(kind, [Border.width(2) | attrs], 40) end

      card = fn ->
        build.([
          run,
          resize,
          Interactive.mouse_over([enter]),
          Interactive.focused([Transform.alpha(0.75)]),
          Interactive.mouse_down([Transform.alpha(1)]),
          Event.on_click(:art),
          Event.on_focus(:focus)
        ])
      end

      # Compare like-for-like: live defaults to full-size bitmap decoding.
      render = fn tree -> still(tree, assets: [decode_at_size: false]) end

      first = render.(build.(start))
      last = render.(build.(finish))
      assert render.(card.()) == first
      {pid, r} = Headless.mount({80, 48}, card, [], unsupported_features: unquote(policy))
      [box] = Headless.accepted_state(pid, 1).vdom.children
      assert box.attrs.animate
      assert Map.has_key?(box.attrs, :animate_exit) == unquote(kind != :svg)
      Headless.pixels_matching(&(&1 == first))
      Headless.pixels_matching(&(&1 == last))

      check = fn alpha ->
        expected = render.(build.(fields.(enter, 1, alpha)))
        assert expected != last
        Headless.pixels_matching(&(&1 == expected))
      end

      :ok = Headless.move(r, 34, 18)
      check.(0.5)
      :ok = EmergeSkia.send_input(r, {:key, {:tab, :press, []}})
      assert_receive {:application, :focus}
      check.(0.75)
      :ok = Headless.button(r, :press, 34, 18)
      check.(1)
      :ok = Headless.button(r, :release, 34, 18)
      assert_receive {:application, {:art, %{x: x, y: y}}}
      assert_in_delta x, 20, 0.001
      assert_in_delta y, 12, 0.001
      :ok = Headless.move(r, 70, 42)
      :ok = EmergeSkia.send_input(r, {:focus, false})
      Headless.pixels_matching(&(&1 == last))
    end
  end

  for kind <- [:el, :row, :svg], policy <- [:reject, :warn_and_skip], fade <- [false, true] do
    test "#{policy} keeps #{kind} file keys with a paint change (fade: #{fade})" do
      art = Background.tiled("test_assets/alpha_grid.png")
      ink = fn a -> if unquote(fade), do: [art, Transform.alpha(a)], else: [art] end
      run = Animation.animate([ink.(1), ink.(0.5)], 500, :linear)
      w = if unquote(kind != :el), do: 40
      build = fn attrs -> scene(unquote(kind), attrs, w) end

      target = fn dx ->
        if unquote(kind == :el), do: width(px(40 + dx)), else: Transform.move_x(dx)
      end

      transition = fn x ->
        build.([
          run,
          Animation.change([target.(x)], 300, :linear),
          Interactive.mouse_over([Background.color(:cyan)]),
          Event.on_click(:art)
        ])
      end

      render = fn attrs -> still(build.(attrs), assets: [decode_at_size: false]) end
      start = render.([target.(0) | ink.(1)])
      finish = render.([target.(12) | ink.(0.5)])
      assert finish != start

      assert still(transition.(12), assets: [decode_at_size: false]) ==
               render.([target.(12) | ink.(1)])

      {pid, r} =
        Headless.mount({80, 48}, fn -> transition.(0) end, [],
          unsupported_features: unquote(policy)
        )

      [box] = Headless.accepted_state(pid, 1).vdom.children
      assert %{animate: _, animate_change: _} = box.attrs
      Headless.pixels_matching(&(&1 == start))
      send(pid, {:scene, fn -> transition.(12) end})
      Headless.pixels_matching(&(&1 != start and &1 != finish))
      Headless.pixels_matching(&(&1 == finish))
      :ok = Headless.move(r, 32, 12)

      covered =
        render.([
          target.(12),
          Background.color(:cyan),
          Transform.alpha(if(unquote(fade), do: 0.5, else: 1))
        ])

      assert covered != finish
      Headless.pixels_matching(&(&1 == covered))
      :ok = Headless.move(r, 70, 42)
      Headless.pixels_matching(&(&1 == finish))
    end
  end

  defp keyframes(:resizing_el, first, last),
    do: {[[first, width(px(20))], [last, width(px(16))]], 16}

  defp keyframes(_, first, last), do: {[[first], [last]], 20}

  for kind <- [:el, :row, :column, :wrapped_row, :resizing_el],
      helper <- [:animate, :animate_enter],
      source <- [:ready, :missing] do
    test "#{kind} installs #{helper} over a #{source} file and restores the artwork" do
      art =
        case unquote(source) do
          :ready -> Background.image("test_assets/single_axis_wide.png")
          :missing -> Background.image("missing.png", fit: :repeat)
        end

      # The PNG is solid red. Neither animated endpoint should match it.
      kind = unquote(kind)
      green = Background.color(:green)
      blue = Background.color(:blue)
      {frames, final_width} = keyframes(kind, green, blue)
      policy = Animation.unquote(helper)(frames, 100, :linear)
      animated = scene(kind, [art, policy])
      plain = scene(kind, [art])
      first = still(scene(kind, [green]))
      expected = still(plain)
      refute first == expected
      assert still(animated) == if(unquote(helper) == :animate, do: first, else: expected)

      {:ok, renderer} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {80, 48}},
          renderer: [api: :raster],
          assets: [otp_app: :emerge]
        })

      try do
        {state, _} = EmergeSkia.upload_tree(renderer, animated)
        assert Headless.pixels() == first

        if unquote(helper) == :animate do
          final = still(scene(kind, [blue], final_width))
          assert Headless.pixels_matching(&(&1 == final)) == final
          EmergeSkia.patch_tree(renderer, state, plain)
        end

        assert Headless.pixels_matching(&(&1 == expected)) == expected
      after
        EmergeSkia.stop(renderer)
      end
    end
  end
end
