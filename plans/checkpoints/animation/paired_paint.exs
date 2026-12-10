# Run in a fresh VM with the current wrapper and the selected NIF under its
# app's priv/native. Pass `box_fade` for v1 bit 9, `fade` for bit 8, `box` for bit 7, `height` for bit 6, `handoff` for bit 5, `styled` for bit 4, `grouped` for bit 3, `paired` for bit 2 only, or `older` for an alpha/size NIF.
defmodule PairedPaintProbe do
  use Emerge.UI
  import Bitwise
  alias EmergeSkia.Native

  def check!(version)
      when version in [
             "box_fade",
             "fade",
             "box",
             "height",
             "handoff",
             "styled",
             "grouped",
             "paired",
             "older"
           ] do
    expected = version != "older"
    grouped = version in ["box_fade", "fade", "box", "height", "handoff", "styled", "grouped"]
    styled = version in ["box_fade", "fade", "box", "height", "handoff", "styled"]
    handoff = version in ["box_fade", "fade", "box", "height", "handoff"]
    height_handoff = version in ["box_fade", "fade", "box", "height"]
    box_handoff = version in ["box_fade", "fade", "box"]
    opacity_handoff = version in ["box_fade", "fade"]
    box_opacity = version == "box_fade"

    {:ok, r} =
      EmergeSkia.start(%Emerge.Config{
        assets: [otp_app: :emerge],
        output: %Emerge.Config.Headless{target: self(), size: {80, 24}},
        renderer: [api: :raster, unsupported_features: :warn_and_skip]
      })

    try do
      {:ok, %{capabilities: caps}} = Native.renderer_info(r)
      ^expected = match?({1, flags} when (flags &&& 4) != 0, caps[:animation_families])
      ^grouped = match?({1, flags} when (flags &&& 8) != 0, caps[:animation_families])
      ^styled = match?({1, flags} when (flags &&& 16) != 0, caps[:animation_families])
      ^handoff = match?({1, flags} when (flags &&& 32) != 0, caps[:animation_families])
      ^height_handoff = match?({1, flags} when (flags &&& 64) != 0, caps[:animation_families])
      ^box_handoff = match?({1, flags} when (flags &&& 128) != 0, caps[:animation_families])
      ^opacity_handoff = match?({1, flags} when (flags &&& 256) != 0, caps[:animation_families])
      ^box_opacity = match?({1, flags} when (flags &&& 512) != 0, caps[:animation_families])
      paint = fn a, b -> Animation.animate([[a], [b]], 800, :linear, :loop) end

      rows = [
        paint.(Transform.move_x(0), Transform.move_x(8)),
        paint.(Background.color(:red), Background.color(gradient([:red, :blue], 90))),
        paint.(Transform.alpha(1.0), Transform.alpha(0.5))
      ]

      cards =
        Enum.map(
          rows,
          &el(
            [
              height(px(24)),
              Animation.change([width(px(20))], 600, :linear),
              Event.on_click(:card),
              &1
            ],
            none()
          )
        )

      group =
        el(
          [
            hd(rows),
            Animation.change([width(px(20)), height(px(24))], 600, :linear),
            Event.on_click(:card)
          ],
          none()
        )

      hover =
        el(
          [
            hd(rows),
            Interactive.mouse_over([Background.color(:green)]),
            Animation.change([width(px(20)), height(px(24))], 600, :linear),
            Event.on_click(:card)
          ],
          none()
        )

      successor =
        el(
          [
            hd(rows),
            Animation.change([width(px(20))], 600, :linear),
            height(px(24)),
            Animation.animate_enter([[width(px(6))], [width(px(12))]], 400, :linear),
            Event.on_click(:card)
          ],
          text("X")
        )

      vertical = fn h, entering ->
        enter = Animation.animate_enter([[height(px(6))], [height(px(12))]], 400, :linear)

        el(
          [
            hd(rows),
            Animation.change([height(px(h))], 600, :linear),
            width(px(20)),
            Event.on_click(:card)
          ] ++ if(entering, do: [enter], else: []),
          text("X")
        )
      end

      plain_height =
        el(
          [
            width(px(20)),
            Animation.change([height(px(24))], 600, :linear),
            Animation.animate_enter([[height(px(6))], [height(px(12))]], 400, :linear),
            Event.on_click(:card)
          ],
          none()
        )

      box = fn w, h, entering ->
        enter =
          Animation.animate_enter(
            [[width(px(5)), height(px(6))], [width(px(10)), height(px(12))]],
            400,
            :linear
          )

        el(
          [
            hd(rows),
            Animation.change([width(px(w))], 400, :linear),
            Animation.change([height(px(h))], 600, :linear),
            Event.on_click(:card)
          ] ++ if(entering, do: [enter], else: []),
          text("X")
        )
      end

      fade = fn axes, w, h, a, entering ->
        dims = fn w, h ->
          Enum.map(axes, fn
            :width -> width(px(w))
            :height -> height(px(h))
          end)
        end

        enter =
          Animation.animate_enter(
            [dims.(5, 6) ++ [Transform.alpha(1.0)], dims.(10, 12) ++ [Transform.alpha(0.5)]],
            400,
            :linear
          )

        el(
          [
            hd(rows),
            width(px(w)),
            height(px(h)),
            Animation.change([Transform.alpha(a)], 600, :linear),
            Event.on_click(:card)
          ] ++
            Enum.map(dims.(w, h), &Animation.change([&1], 400, :linear)) ++
            if(entering, do: [enter], else: []),
          text("X")
        )
      end

      cards =
        cards ++
          [
            group,
            hover,
            fade.([:height], 20, 24, 0.75, true),
            fade.([:width, :height], 20, 24, 0.75, true),
            fade.([:width], 20, 24, 0.75, true),
            box.(20, 24, true),
            plain_height,
            successor,
            vertical.(24, true)
          ]

      {state, %{children: children}} =
        EmergeSkia.upload_tree(r, row([width(px(80)), height(px(24))], cards))

      [
        ^expected,
        ^expected,
        true,
        ^grouped,
        ^styled,
        ^grouped,
        ^grouped,
        ^grouped,
        ^grouped,
        true,
        ^expected,
        ^expected
      ] =
        Enum.map(children, &Map.has_key?(&1.attrs, :animate_change))

      true =
        Enum.all?(Enum.zip(cards, children), fn {a, b} ->
          b.attrs[:animate] == a.attrs[:animate] && b.attrs.width == {:px, 20} &&
            b.attrs.height == {:px, 24} &&
            b.attrs.on_click == {self(), :card}
        end)

      %{background: :green} = Enum.at(children, 4).attrs.mouse_over
      ^height_handoff = Map.has_key?(Enum.at(children, -3).attrs, :animate_enter)
      kept_box_opacity = box_opacity or not grouped

      for i <- [-7, -6],
          do: ^kept_box_opacity = Map.has_key?(Enum.at(children, i).attrs, :animate_enter)

      kept_opacity_enter = opacity_handoff or not grouped
      ^kept_opacity_enter = Map.has_key?(Enum.at(children, -5).attrs, :animate_enter)
      0.75 = Enum.at(children, -5).attrs.alpha
      kept_box_enter = box_handoff or not grouped
      ^kept_box_enter = Map.has_key?(Enum.at(children, -4).attrs, :animate_enter)
      kept_enter = handoff or not expected
      ^kept_enter = Map.has_key?(Enum.at(children, -2).attrs, :animate_enter)
      kept_height_enter = height_handoff or not expected
      ^kept_height_enter = Map.has_key?(List.last(children).attrs, :animate_enter)

      # Withdraw tag 66 on the retained occurrence. Older pair-capable NIFs
      # must not have captured an entrance that blocks this size retarget.
      next =
        el(
          [
            hd(rows),
            Animation.change([width(px(26))], 600, :linear),
            height(px(24)),
            Event.on_click(:card)
          ],
          text("X")
        )

      {_, tree} =
        EmergeSkia.patch_tree(
          r,
          state,
          row(
            [width(px(80)), height(px(24))],
            cards
            |> List.replace_at(-7, fade.([:height], 20, 30, 1.0, false))
            |> List.replace_at(-6, fade.([:width, :height], 26, 30, 1.0, false))
            |> List.replace_at(-5, fade.([:width], 26, 24, 1.0, false))
            |> List.replace_at(-4, box.(28, 32, false))
            |> List.replace_at(-2, next)
            |> List.replace_at(-1, vertical.(30, false))
          )
        )

      for i <- [-7, -6] do
        a = Enum.at(tree.children, i).attrs
        ^grouped = Map.has_key?(a, :animate_change)
        %{height: {:px, 30}, alpha: 1.0} = a
      end

      fade_attrs = Enum.at(tree.children, -5).attrs
      ^grouped = Map.has_key?(fade_attrs, :animate_change)
      %{width: {:px, 26}, alpha: 1.0} = fade_attrs
      box_attrs = Enum.at(tree.children, -4).attrs
      ^grouped = Map.has_key?(box_attrs, :animate_change)
      %{width: {:px, 28}, height: {:px, 32}} = box_attrs
      last = Enum.at(tree.children, -2).attrs
      tall = List.last(tree.children).attrs
      ^expected = Map.has_key?(tall, :animate_change)
      {:px, 30} = tall.height
      ^expected = Map.has_key?(last, :animate_change)
      {:px, 26} = last.width

      IO.puts(
        "#{version}: height/box opacity=#{box_opacity}, width/opacity=#{opacity_handoff}, box=#{box_handoff}, entrance/paint/height=#{height_handoff}, entrance/paint/width=#{handoff}, styled pair=#{styled}, paint + group=#{grouped}, paint + width=#{expected}; historical alpha pair, ordinary width and listeners preserved"
      )
    after
      EmergeSkia.stop(r)
    end
  end
end

PairedPaintProbe.check!(List.last(System.argv()))
