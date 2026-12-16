defmodule EmergeSkia.AttributeOwnersTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  @png "test_assets/single_axis_wide.png"
  @svg "test_assets/single_axis_wide.svg"

  defp media(attrs) do
    [image(attrs, @png), svg(attrs, @svg), video(attrs, :preview)]
  end

  defp inputs(attrs) do
    [
      Input.text(attrs, "A"),
      Input.multiline(attrs, "B"),
      Input.slider([Slider.config(min: 0, max: 10, step: 1) | attrs], 5)
    ]
  end

  defp scene(fit, attrs \\ []) do
    box = [width(px(32)), height(px(32))]

    column(attrs, [
      row([], media([image_fit(fit) | box])),
      row([], inputs([Event.on_change(:changed) | box]))
    ])
  end

  defp containers(attr) do
    [
      scene(:contain, [attr]),
      el([attr, Background.image(@png)], none()),
      row([attr], []),
      wrapped_row([attr], []),
      wrapped_column([attr], []),
      paragraph([attr], [text("A")]),
      text_column([attr], [paragraph([], [text("A")])])
    ]
  end

  defp still(tree) do
    EmergeSkia.TreeRenderer.render_to_pixels(
      tree,
      [width: 96, height: 64, otp_app: :emerge],
      5000
    )
  end

  defp installed(renderer, tree) do
    expected = still(tree)
    assert Headless.pixels_matching(&(&1 == expected))
    assert {:ok, ^expected} = EmergeSkia.render_to_pixels(renderer)
    expected
  end

  defp start_renderer(policy) do
    {:ok, renderer} =
      EmergeSkia.start(%Emerge.Config{
        output: %Emerge.Config.Headless{target: self(), size: {96, 64}},
        renderer: [api: :raster, unsupported_features: policy],
        assets: [otp_app: :emerge]
      })

    on_exit(fn -> EmergeSkia.stop(renderer) end)
    renderer
  end

  defp reject(trees, reason) do
    renderer = start_renderer(:reject)

    for tree <- trees do
      assert_raise RuntimeError, reason, fn -> still(tree) end
      assert_raise RuntimeError, reason, fn -> EmergeSkia.upload_tree(renderer, tree) end
    end

    {state, _} = EmergeSkia.upload_tree(renderer, scene(:contain))
    before = installed(renderer, scene(:contain))

    for tree <- trees do
      assert_raise RuntimeError, reason, fn -> EmergeSkia.patch_tree(renderer, state, tree) end
      assert {:ok, ^before} = EmergeSkia.render_to_pixels(renderer)
    end

    EmergeSkia.patch_tree(renderer, state, scene(:cover))
    refute installed(renderer, scene(:cover)) == before
  end

  test "only foreground media own image_fit, even on a container with a file background" do
    trees =
      for fit <- [:contain, :cover],
          attr = image_fit(fit),
          tree <- containers(attr) ++ inputs([attr]),
          do: tree

    reject(trees, ~r|image_fit/1 requires image/2, svg/2 or video/2|)
  end

  test "inactive interaction tints require svg/2 regardless of the file type" do
    trees =
      for state <- [&Interactive.mouse_over/1, &Interactive.focused/1, &Interactive.mouse_down/1],
          color <- [:blue, gradient([:blue, :green])],
          attr = state.([Svg.color(color)]),
          tree <-
            containers(attr) ++
              inputs([attr]) ++
              [
                video([attr], :preview),
                image([attr], @png),
                image([attr], @svg),
                el([attr, Background.image(@svg)], none())
              ],
          do: tree

    reject(trees, ~r|Svg\.color/1 requires svg/2 in interaction styles|)
  end

  test "only svg/2 can own a solid or gradient tint in any animation helper" do
    for color <- [:blue, gradient([:blue, :green])] do
      tint = Svg.color(color)
      rows = [[tint], %{svg_color: :red}]

      for attr <- [
            Animation.animate(rows, 200, :linear),
            Animation.animate_enter(rows, 200, :linear),
            Animation.animate_exit(rows, 200, :linear),
            Animation.change([tint], 200, :linear)
          ] do
        assert svg([attr], @svg).attrs.svg_expected

        for build <- [
              fn -> image([attr], @svg) end,
              fn -> image([attr], @png) end,
              fn -> el([attr, Background.image(@svg)], none()) end,
              fn -> row([attr], [svg([], @svg)]) end,
              fn -> Input.text([attr], "A") end
            ] do
          assert_raise ArgumentError, ~r|Svg\.color/1 requires svg/2 in animations|, build
        end
      end
    end
  end

  test "bypassing the builder cannot turn an invalid tint into a skipped or installed policy" do
    trees =
      for {animate, other} <- [
            {&Animation.animate/3, Border.width(1)},
            {&Animation.animate_exit/3, Background.color(:white)}
          ],
          fields <- [[Svg.color(:blue)], [other, Svg.color(gradient([:blue, :green]))]],
          {key, raw} = attr = animate.([fields, fields], 200, :linear),
          spec <- [raw, svg([attr], @svg).attrs[key]],
          base <- [image([], @svg), el([Background.image(@svg)], none())] do
        attrs = Map.put(base.attrs, key, spec)
        invalid = Emerge.UI.Internal.Builder.build_element(attrs, base.type, base.children)
        if key == :animate_exit, do: row([], [invalid]), else: invalid
      end

    reason = ~r|Svg\.color/1 requires svg/2 in animations|
    reject(trees, reason)

    renderer = start_renderer(:warn_and_skip)

    for tree <- trees do
      assert_raise ArgumentError, reason, fn -> EmergeSkia.upload_tree(renderer, tree) end
    end
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} rejects a malformed later tint stop without replacing the accepted SVG" do
      tree = fn name ->
        tint = Svg.color(gradient([name, :green]))
        exit = Animation.animate_exit([[Svg.color(:blue)], [tint]], 100, :linear)
        row([], [svg([width(px(96)), height(px(64)), exit], @svg)])
      end

      bad = tree.(:unknown)
      reason = ~r/unsupported named color unknown/
      assert_raise RuntimeError, reason, fn -> still(bad) end

      renderer = start_renderer(unquote(policy))
      good = tree.(:red)
      {state, accepted} = EmergeSkia.upload_tree(renderer, good)
      assert hd(accepted.children).attrs.animate_exit
      before = installed(renderer, good)
      assert_raise RuntimeError, reason, fn -> EmergeSkia.patch_tree(renderer, state, bad) end
      assert {:ok, ^before} = EmergeSkia.render_to_pixels(renderer)
      EmergeSkia.patch_tree(renderer, state, tree.(:blue))
      assert {:ok, ^before} = EmergeSkia.render_to_pixels(renderer)
    end
  end

  test "SVG interaction tints follow hover, focus and press priority and restore the previous tint" do
    art = fn attrs -> svg([width(px(96)), height(px(64)) | attrs], @svg) end
    hover = Svg.color(:blue)
    focus = Svg.color(gradient([:blue, :green]))
    press = Svg.color(:green)

    styles = [
      Interactive.mouse_over([hover]),
      Interactive.focused([focus]),
      Interactive.mouse_down([press]),
      Event.on_focus(:focused)
    ]

    {_, r} = Headless.mount({96, 64}, fn -> art.(styles) end)
    installed(r, art.([]))
    :ok = Headless.move(r, 10, 20)
    installed(r, art.([hover]))
    :ok = EmergeSkia.send_input(r, {:key, {:tab, :press, []}})
    assert_receive :focused
    installed(r, art.([focus]))
    :ok = Headless.button(r, :press, 10, 20)
    installed(r, art.([press]))
    :ok = Headless.button(r, :release, 10, 20)
    installed(r, art.([focus]))
  end

  test "only editors and sliders own on_change, not their parent or a media element" do
    attr = Event.on_change(:unexpected)

    reject(
      containers(attr) ++ media([attr]),
      ~r|Event\.on_change/1 requires Input\.text/2, Input\.multiline/2 or Input\.slider/2|
    )
  end
end
