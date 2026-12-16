defmodule EmergeSkia.RegularMaterialsTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp sample(:gradient_shadows, n) do
    gradient = gradient([:red, color_rgba(0, 255, 0, 0.5), color_rgba(0, 0, 255, 0)], 90)
    {outer, inner} = if n == 0, do: {:black, gradient}, else: {gradient, :black}
    {:box_shadow, a} = Border.shadow(offset: {n + 2, 3}, size: 2, blur: 4, color: outer)
    {:box_shadow, b} = Border.inner_shadow(offset: {n - 2, 1}, size: 3, blur: 4, color: inner)
    {:box_shadow, [a, b]}
  end

  defp sample(:named_shadow, n) do
    Border.shadow(
      offset: {3, 3},
      size: 2,
      blur: 4,
      color: if(n == 0, do: :transparent, else: :sky)
    )
  end

  defp sample(:named_svg, 0), do: Svg.color(:transparent)
  defp sample(:named_svg, _), do: Svg.color(gradient([:sky, :transparent]))

  defp sample(:shadow, n) do
    Border.shadow(offset: {n, 3}, size: 2, blur: 4, color: color_rgb(40, 100, 200))
  end

  defp sample(:lifted_svg, 0), do: Svg.color(color_rgba(27, 45, 98, 0.6))
  defp sample(:lifted_svg, n), do: sample(:mixed_svg, n)

  defp sample(:mixed_svg, n) do
    if n == 0,
      do: Svg.color(gradient([:black, color_rgba(20, 40, 60, 0), :red], -90)),
      else: Svg.color(gradient([:white, color_rgba(40, 80, 120, 0.8), :blue], 450))
  end

  defp sample(:svg, n) do
    Svg.color(gradient([color_rgb(20 + 6 * n, 30, 200), color_rgb(100, 180, 90)], 6 * n))
  end

  defp scene(kind, field) do
    attrs = [width(px(40)), height(px(20)), field]

    child =
      case kind do
        k when k in [:svg, :mixed_svg, :lifted_svg, :named_svg] ->
          svg(attrs, "test_assets/gradient_mask.svg")

        k when k in [:gradient_shadows, :shadow, :named_shadow] ->
          el([Background.color(:black) | attrs], none())
      end

    el([width(px(80)), height(px(40)), Background.color(:white)], child)
  end

  defp pixels(tree),
    do:
      EmergeSkia.TreeRenderer.render_to_pixels(
        tree,
        [otp_app: :emerge, width: 80, height: 40],
        5000
      )

  defp moving_ink(kind, n) do
    ramp = gradient([:red, :blue], 90 * n)

    ink =
      case kind do
        :background -> Background.color(ramp)
        :border -> Border.color(ramp)
        :font -> Font.color(ramp)
        :shadow -> sample(:shadow, n)
        :svg -> Svg.color(ramp)
      end

    [
      ink,
      Transform.alpha(1 - 0.5 * n),
      Transform.move_x(14 * n),
      Transform.move_y(6 * n),
      Transform.rotate(90 * n),
      Transform.scale(1 - 0.25 * n)
    ]
  end

  defp moving_box(kind, fields) do
    attrs = [width(px(40)), height(px(24)) | fields]

    case kind do
      :svg -> svg(attrs, "test_assets/gradient_mask.svg")
      :font -> el(attrs, text("Hi"))
      :border -> el([Border.width(4) | attrs], none())
      :shadow -> el([Background.color(:black) | attrs], none())
      :background -> el(attrs, none())
    end
  end

  defp stack_frame(kind, n) do
    rgb = color_rgb(40 + n * 100, 100, 200)
    named = if n == 0, do: :red, else: :blue

    ink =
      case kind do
        :uniform -> rgb
        :named -> named
        :mixed -> if n == 0, do: named, else: gradient([named, rgb])
      end

    {:box_shadow, layer} = Border.shadow(offset: {3, 3}, size: 2, blur: 0, color: ink)
    stack = {:box_shadow, List.duplicate(layer, 9)}
    if kind == :named, do: [stack], else: [stack, Border.width(1 + n)]
  end

  for policy <- [:reject, :warn_and_skip], kind <- [:named, :uniform, :mixed] do
    test "#{policy} keeps nine #{kind} shadows through the final regular key" do
      kind = unquote(kind)
      start = stack_frame(kind, 0)
      finish = stack_frame(kind, 1)
      first = pixels(moving_box(:shadow, start))
      last = pixels(moving_box(:shadow, finish))
      assert first != last
      run = Animation.animate([start, finish], 400, :linear)
      scene = fn -> moving_box(:shadow, [run]) end
      assert pixels(scene.()) == first
      {pid, _} = Headless.mount({80, 40}, scene, [], unsupported_features: unquote(policy))
      assert Headless.accepted_state(pid, 1).vdom.attrs.animate
      Headless.pixels_matching(&(&1 == first))
      Headless.pixels_matching(&(&1 != first and &1 != last))
      Headless.pixels_matching(&(&1 == last))
    end
  end

  defp single_ink(:background, c), do: Background.color(c)
  defp single_ink(:border, c), do: Border.color(c)
  defp single_ink(:font, c), do: Font.color(c)
  defp single_ink(:svg, c), do: Svg.color(c)
  defp single_ink(:shadow, c), do: Border.shadow(offset: {3, 3}, size: 2, blur: 4, color: c)

  defp long_inks(:svg), do: [:red, :transparent, :blue]

  defp long_inks(kind) do
    rgb = color_rgb(240, 40, 100)
    g = gradient([:red, color_rgba(80, 120, 40, 0.5)])
    final = gradient([rgb, color_rgb(10, 20, 200)], 90)
    if kind == :border, do: [final, g, rgb], else: [rgb, g, final]
  end

  defp resizing_material(fields) do
    row([width(px(80)), height(px(40))], [
      el([Border.width(2) | fields], paragraph([width(fill())], [text("A B C")])),
      el([width(fill()), height(px(20)), Background.color(:cyan), Event.on_click(:peer)], none())
    ])
  end

  for policy <- [:reject, :warn_and_skip], kind <- [:background, :border, :font, :shadow] do
    test "#{policy} samples pixel dimensions with #{kind} paint before ordinary Row layout" do
      kind = unquote(kind)
      start = [width(px(20)), height(px(18)), single_ink(kind, :red)]
      finish = [single_ink(kind, gradient([:blue, :green])), height(px(32)), width(px(48))]
      first = pixels(resizing_material(start))
      last = pixels(resizing_material(finish))
      animate = Animation.animate([start, finish], 400, :linear)
      scene = fn -> resizing_material([animate]) end
      assert pixels(scene.()) == first
      {pid, r} = Headless.mount({80, 40}, scene, [], unsupported_features: unquote(policy))
      [box, _] = Headless.accepted_state(pid, 1).vdom.children
      assert box.attrs.animate
      Headless.pixels_matching(&(&1 == first))

      Headless.pixels_matching(fn bytes ->
        binary_part(bytes, 4 * 24, 4) != <<0, 255, 255, 255>> and
          binary_part(bytes, 4 * 44, 4) == <<0, 255, 255, 255>>
      end)

      Headless.pixels_matching(&(&1 == last))
      for phase <- [:press, :release], do: Headless.button(r, phase, 52, 6)
      assert_receive {:application, {:peer, %{x: 4.0, y: 6.0}}}
    end
  end

  for policy <- [:reject, :warn_and_skip], kind <- [:background, :border, :font] do
    test "#{policy} reveals the current #{kind} gradient when solid state ink clears" do
      kind = unquote(kind)
      a = single_ink(kind, gradient([:red, :blue]))
      b = single_ink(kind, gradient([:black, :green], 90))
      first = pixels(moving_box(kind, [a]))
      last = pixels(moving_box(kind, [b]))

      check = fn color ->
        expected = pixels(moving_box(kind, [single_ink(kind, color)]))
        assert expected != last
        Headless.pixels_matching(&(&1 == expected))
      end

      scene = fn ->
        moving_box(kind, [
          Animation.animate([[a], [b]], 500, :linear),
          Interactive.mouse_over([single_ink(kind, :cyan)]),
          Interactive.focused([single_ink(kind, :yellow)]),
          Interactive.mouse_down([single_ink(kind, :magenta)]),
          Event.on_focus(:focus),
          Event.on_click(:ink)
        ])
      end

      assert pixels(scene.()) == first
      {pid, r} = Headless.mount({80, 40}, scene, [], unsupported_features: unquote(policy))
      assert Headless.accepted_state(pid, 1).vdom.attrs.animate
      Headless.pixels_matching(&(&1 == first))
      :ok = Headless.move(r, 12, 10)
      check.(:cyan)
      :ok = EmergeSkia.send_input(r, {:key, {:tab, :press, []}})
      assert_receive {:application, :focus}
      check.(:yellow)
      :ok = Headless.button(r, :press, 12, 10)
      check.(:magenta)
      :ok = Headless.button(r, :release, 12, 10)
      assert_receive {:application, {:ink, %{x: 12.0, y: 10.0}}}
      check.(:yellow)
      :ok = Headless.move(r, 70, 34)
      :ok = EmergeSkia.send_input(r, {:focus, false})
      Headless.pixels_matching(&(&1 == last))
    end
  end

  for policy <- [:reject, :warn_and_skip], kind <- [:background, :border, :font, :shadow] do
    test "#{policy} keeps #{kind} paint and width clocks under interaction ink" do
      kind = unquote(kind)
      first = single_ink(kind, gradient([:red, :blue]))
      last = single_ink(kind, gradient([:green, :black], 90))
      cover = single_ink(unquote(if kind == :shadow, do: :background, else: kind), :cyan)
      box = fn fields -> el([height(px(32)), Border.width(2) | fields], text("Ink")) end

      scene = fn w ->
        box.([
          Animation.animate([[first], [last]], 600, :linear),
          Animation.change([width(px(w))], 350, :linear),
          Interactive.mouse_over([cover]),
          Interactive.focused([Transform.alpha(0.5)]),
          Interactive.mouse_down([Transform.alpha(0.25)]),
          Event.on_focus(:focus),
          Event.on_click(:ink)
        ])
      end

      still = fn w, ink, alpha -> pixels(box.([width(px(w)), Transform.alpha(alpha) | ink])) end
      initial = still.(40, [first], 1)
      assert pixels(scene.(40)) == initial

      {pid, r} =
        Headless.mount({80, 40}, fn -> scene.(40) end, [], unsupported_features: unquote(policy))

      attrs = Headless.accepted_state(pid, 1).vdom.attrs
      assert attrs.animate && attrs.animate_change
      Headless.pixels_matching(&(&1 == initial))
      :ok = Headless.move(r, 12, 10)
      :ok = EmergeSkia.send_input(r, {:key, {:tab, :press, []}})
      assert_receive {:application, :focus}
      :ok = Headless.button(r, :press, 12, 10)
      send(pid, {:scene, fn -> scene.(64) end})
      covered = if unquote(kind == :shadow), do: [last, cover], else: [cover]
      pressed = still.(64, covered, 0.25)
      Headless.pixels_matching(&(&1 == pressed))
      :ok = Headless.button(r, :release, 12, 10)
      assert_receive {:application, {:ink, %{x: 12.0, y: 10.0}}}
      focused = still.(64, covered, 0.5)
      Headless.pixels_matching(&(&1 == focused))
      :ok = Headless.move(r, 78, 38)
      :ok = EmergeSkia.send_input(r, {:focus, false})
      final = still.(64, [last], 1)
      Headless.pixels_matching(&(&1 == final))
    end
  end

  defp state_box(kind, fields) when kind in [:background, :shadow],
    do: moving_box(kind, [Border.width(2) | fields])

  defp state_box(kind, fields), do: moving_box(kind, fields)

  defp state_ink(kind) when kind in [:background, :shadow], do: Border.color(:cyan)
  defp state_ink(_), do: Background.color(:cyan)

  for policy <- [:reject, :warn_and_skip], kind <- [:background, :border, :font, :shadow, :svg] do
    test "#{policy} keeps independent interaction ink over standalone #{kind} animation" do
      kind = unquote(kind)
      a = single_ink(kind, gradient([:red, :blue]))
      b = single_ink(kind, gradient([:black, :green], 90))
      hover = state_ink(kind)
      first = pixels(state_box(kind, [a]))
      last = pixels(state_box(kind, [b]))
      assert first != last

      scene = fn ->
        state_box(kind, [
          Animation.animate([[a], [b]], 350, :linear),
          Interactive.mouse_over([hover, Transform.alpha(0.5)]),
          Interactive.focused([Transform.alpha(0.75)]),
          Interactive.mouse_down([Transform.alpha(1)]),
          Event.on_focus(:focus),
          Event.on_click(:ink)
        ])
      end

      assert pixels(scene.()) == first
      {pid, r} = Headless.mount({80, 40}, scene, [], unsupported_features: unquote(policy))
      assert Headless.accepted_state(pid, 1).vdom.attrs.animate
      Headless.pixels_matching(&(&1 == first))
      Headless.pixels_matching(&(&1 == last))

      check = fn alpha ->
        expected = pixels(state_box(kind, [b, hover, Transform.alpha(alpha)]))
        assert expected != last
        Headless.pixels_matching(&(&1 == expected))
      end

      :ok = Headless.move(r, 12, 10)
      check.(0.5)
      :ok = EmergeSkia.send_input(r, {:key, {:tab, :press, []}})
      assert_receive {:application, :focus}
      check.(0.75)
      :ok = Headless.button(r, :press, 12, 10)
      check.(1)
      :ok = Headless.button(r, :release, 12, 10)
      assert_receive {:application, {:ink, %{x: 12.0, y: 10.0}}}
      :ok = Headless.move(r, 70, 34)
      :ok = EmergeSkia.send_input(r, {:focus, false})
      Headless.pixels_matching(&(&1 == last))
    end
  end

  for policy <- [:reject, :warn_and_skip], kind <- [:background, :border, :font, :shadow, :svg] do
    test "#{policy} keeps a long standalone #{kind} table across changes in wire size" do
      kind = unquote(kind)
      [a, b, c] = Enum.map(long_inks(kind), &[single_ink(kind, &1)])
      keys = List.duplicate(a, 10) ++ List.duplicate(b, 20) ++ List.duplicate(c, 10)
      [first, middle, last] = Enum.map([a, b, c], &pixels(moving_box(kind, &1)))
      assert first != middle and middle != last and first != last
      run = Animation.animate(keys, 400, :linear)
      scene = fn -> moving_box(kind, [run]) end
      assert pixels(scene.()) == first
      {pid, _} = Headless.mount({80, 40}, scene, [], unsupported_features: unquote(policy))
      assert length(Headless.accepted_state(pid, 1).vdom.attrs.animate.keyframes) == 40
      Headless.pixels_matching(&(&1 == first))
      Headless.pixels_matching(&(&1 == middle))
      Headless.pixels_matching(&(&1 == last))
    end
  end

  for policy <- [:reject, :warn_and_skip], kind <- [:background, :border, :font, :shadow, :svg] do
    test "#{policy} samples #{kind} ink with paint transforms and opacity" do
      kind = unquote(kind)
      start = moving_ink(kind, 0)
      finish = moving_ink(kind, 1)
      first = pixels(moving_box(kind, start))
      last = pixels(moving_box(kind, finish))
      assert first != last
      run = Animation.animate([start, finish], 400, :linear)

      scene = fn ->
        moving_box(kind, [
          run,
          Interactive.mouse_over([Transform.alpha(1)]),
          Event.on_click(:moving)
        ])
      end

      assert pixels(scene.()) == first
      {pid, r} = Headless.mount({80, 40}, scene, [], unsupported_features: unquote(policy))
      assert Headless.accepted_state(pid, 1).vdom.attrs.animate
      Headless.pixels_matching(&(&1 == first))
      Headless.pixels_matching(&(&1 != first and &1 != last))
      Headless.pixels_matching(&(&1 == last))
      hover = pixels(moving_box(kind, Keyword.put(finish, :alpha, 1)))
      assert hover != last
      :ok = Headless.move(r, 34, 18)
      Headless.pixels_matching(&(&1 == hover))
      for phase <- [:press, :release], do: Headless.button(r, phase, 34, 18)
      assert_receive {:application, {:moving, %{x: x, y: y}}}
      assert_in_delta x, 20, 0.001
      assert_in_delta y, 12, 0.001
      :ok = Headless.move(r, 74, 32)
      Headless.pixels_matching(&(&1 == last))
    end
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} changes an El size alongside regular gradients, shadows and opacity" do
      fields = fn n ->
        [
          single_ink(:font, gradient([:red, :green], 90 * n)),
          sample(:shadow, n) | moving_ink(:background, n)
        ]
      end

      box = fn attrs -> el([Border.width(2) | attrs], text("Ink")) end
      size = fn w -> [width(px(w)), height(px(24))] end
      run = Animation.animate([fields.(0), fields.(1)], 600, :linear)

      scene = fn w ->
        box.([
          run,
          Animation.change(size.(w), 300, :linear),
          Interactive.mouse_over([Transform.alpha(1)]),
          Event.on_click(:moving)
        ])
      end

      first = pixels(box.(size.(40) ++ fields.(0)))
      last = pixels(box.(size.(56) ++ fields.(1)))
      assert pixels(scene.(40)) == first

      {pid, r} =
        Headless.mount({80, 40}, fn -> scene.(40) end, [], unsupported_features: unquote(policy))

      attrs = Headless.accepted_state(pid, 1).vdom.attrs
      assert attrs.animate && attrs.animate_change
      Headless.pixels_matching(&(&1 == first))
      send(pid, {:scene, fn -> scene.(56) end})
      Headless.pixels_matching(&(&1 != first and &1 != last))
      Headless.pixels_matching(&(&1 == last))
      hover = pixels(box.(size.(56) ++ Keyword.put(fields.(1), :alpha, 1)))
      :ok = Headless.move(r, 42, 18)
      Headless.pixels_matching(&(&1 == hover))
      for phase <- [:press, :release], do: Headless.button(r, phase, 42, 18)
      assert_receive {:application, {:moving, %{x: x, y: y}}}
      assert_in_delta x, 28, 0.001
      assert_in_delta y, 12, 0.001
    end

    test "#{policy} keeps animated palette stops and rejects unknown names without losing the last frame" do
      build = fn field -> el([width(px(80)), height(px(40)), field], none()) end
      panel = fn name -> Background.color(gradient([name, :cyan])) end

      run = fn name ->
        build.(Animation.animate([[panel.(:transparent)], [panel.(name)]], 350, :linear))
      end

      first = pixels(build.(panel.(color_rgba(0, 0, 0, 0))))
      last = pixels(build.(panel.(color(:sky, 400))))
      assert pixels(run.(:sky)) == first

      assert_raise RuntimeError, ~r/unsupported named color unknown/, fn ->
        pixels(run.(:unknown))
      end

      {:ok, renderer} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {80, 40}},
          renderer: [api: :raster, unsupported_features: unquote(policy)],
          assets: [otp_app: :emerge]
        })

      on_exit(fn -> EmergeSkia.stop(renderer) end)
      {state, accepted} = EmergeSkia.upload_tree(renderer, run.(:sky))
      assert accepted.attrs.animate
      Headless.pixels_matching(&(&1 == first))
      Headless.pixels_matching(&(&1 != first and &1 != last))
      Headless.pixels_matching(&(&1 == last))

      assert_raise RuntimeError, ~r/unsupported named color unknown/, fn ->
        EmergeSkia.patch_tree(renderer, state, run.(:unknown))
      end

      assert {:ok, ^last} = EmergeSkia.render_to_pixels(renderer)
      {_, next} = EmergeSkia.patch_tree(renderer, state, run.(:rose))
      assert next.attrs.animate
      final = pixels(build.(panel.(color(:rose, 400))))
      Headless.pixels_matching(&(&1 == final))
    end

    test "#{policy} retains all forty named solid keys and validates an unseen last color" do
      scene = fn last ->
        colors = List.duplicate([:red, :blue], 19) |> List.flatten([:red, last])
        keys = Enum.map(colors, &[Background.color(&1)])

        moving_box(:background, [
          Animation.animate(keys, 600, :linear),
          Interactive.mouse_over([Background.color(:green)]),
          Event.on_click(:solid)
        ])
      end

      first = pixels(moving_box(:background, [Background.color(:red)]))
      last = pixels(moving_box(:background, [Background.color(:blue)]))
      hover = pixels(moving_box(:background, [Background.color(:green)]))
      assert pixels(scene.(:blue)) == first

      assert_raise RuntimeError, ~r/unsupported named color unknown/, fn ->
        pixels(scene.(:unknown))
      end

      {:ok, renderer} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {80, 40}},
          renderer: [api: :raster, unsupported_features: unquote(policy)],
          assets: [otp_app: :emerge]
        })

      on_exit(fn -> EmergeSkia.stop(renderer) end)
      {state, accepted} = EmergeSkia.upload_tree(renderer, scene.(:blue))
      assert length(accepted.attrs.animate.keyframes) == 40
      Headless.pixels_matching(&(&1 == first))
      Headless.pixels_matching(&(&1 != first and &1 != last))
      Headless.move(renderer, 8, 8)
      Headless.pixels_matching(&(&1 == hover))

      assert_raise RuntimeError, ~r/unsupported named color unknown/, fn ->
        EmergeSkia.patch_tree(renderer, state, scene.(:unknown))
      end

      Headless.move(renderer, 65, 35)
      Headless.pixels_matching(&(&1 == last))
    end

    test "#{policy} follows a named, RGB and RGBA solid table through both segments" do
      first = [Background.color(:red), Transform.move_x(0)]
      mid = [Transform.move_x(4), Background.color(color_rgb(0, 0, 255))]
      last = [Background.color(color_rgba(0, 255, 0, 0.5)), Transform.move_x(8)]

      tree = fn fields ->
        el(
          [width(px(80)), height(px(40)), Background.color(:white)],
          el([width(px(48)), height(fill()) | fields], none())
        )
      end

      a = tree.(first)
      b = tree.(last)
      run = tree.([Animation.animate([first, mid, last], 450, :linear)])
      assert pixels(run) == pixels(a)
      {pid, _} = Headless.mount({80, 40}, fn -> a end, [], unsupported_features: unquote(policy))
      send(pid, {:scene, fn -> run end})

      Headless.pixels_matching(fn p ->
        <<r, g, b, _>> = binary_part(p, 4 * 15, 4)
        b > r and b > g and g > 0
      end)

      finish = pixels(b)
      Headless.pixels_matching(&(&1 == finish))
    end

    test "#{policy} binds a constant tiled file while animating its host alpha" do
      bg = Background.tiled("test_assets/alpha_grid.png")
      first = [bg, Transform.alpha(0.2)]
      last = [Transform.alpha(1.0), bg]

      doc = fn fields ->
        el(
          [width(px(80)), height(px(40)), Background.color(:white)],
          el([width(fill()), height(fill()) | fields], none())
        )
      end

      a = doc.(first)
      b = doc.(last)
      animated = doc.([Background.color(:red), Animation.animate([first, last], 350, :linear)])
      {start, finish} = {pixels(a), pixels(b)}
      assert start != finish
      assert pixels(animated) == start
      opts = [otp_app: :emerge, width: 80, height: 40]

      assert EmergeSkia.TreeRenderer.render_to_png(animated, opts, 5000) ==
               EmergeSkia.TreeRenderer.render_to_png(a, opts, 5000)

      {pid, _} = Headless.mount({80, 40}, fn -> a end, [], unsupported_features: unquote(policy))
      Headless.pixels_matching(&(&1 == start))
      send(pid, {:scene, fn -> animated end})
      Headless.pixels_matching(&(&1 != start and &1 != finish))
      Headless.pixels_matching(&(&1 == finish))
    end
  end

  for kind <- [
        :gradient_shadows,
        :shadow,
        :named_shadow,
        :svg,
        :mixed_svg,
        :lifted_svg,
        :named_svg
      ],
      policy <- [:reject, :warn_and_skip] do
    test "#{policy} installs intermediate #{kind} pixels, then the ordinary final material" do
      kind = unquote(kind)
      first = sample(kind, 0)
      last = sample(kind, 18)
      motion = scene(kind, Animation.animate([[first], [last]], 350, :linear))
      a = pixels(scene(kind, first))
      b = pixels(scene(kind, last))
      assert a != b
      assert pixels(motion) == a
      opts = [otp_app: :emerge, width: 80, height: 40]

      assert EmergeSkia.TreeRenderer.render_to_png(motion, opts, 5000) ==
               EmergeSkia.TreeRenderer.render_to_png(scene(kind, first), opts, 5000)

      {pid, _} =
        Headless.mount({80, 40}, fn -> scene(kind, first) end, [],
          unsupported_features: unquote(policy)
        )

      Headless.pixels_matching(&(&1 == a))
      send(pid, {:scene, fn -> motion end})
      Headless.pixels_matching(&(&1 != a and &1 != b))
      Headless.pixels_matching(&(&1 == b))
    end
  end
end
