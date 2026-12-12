defmodule PairedPaintProbe do
  use Emerge.UI

  def check! do
    {:ok, r} =
      EmergeSkia.start(%Emerge.Config{
        assets: [otp_app: :emerge],
        output: %Emerge.Config.Headless{target: self(), size: {80, 24}},
        renderer: [api: :raster, unsupported_features: :warn_and_skip]
      })

    try do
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

      12 = length(children)
      true = Enum.all?(children, &Map.has_key?(&1.attrs, :animate_change))

      true =
        Enum.all?(Enum.zip(cards, children), fn {a, b} ->
          b.attrs[:animate] == a.attrs[:animate] && b.attrs.width == {:px, 20} &&
            b.attrs.height == {:px, 24} &&
            b.attrs.on_click == {self(), :card}
        end)

      %{background: :green} = Enum.at(children, 4).attrs.mouse_over
      true = children |> Enum.take(-7) |> Enum.all?(&Map.has_key?(&1.attrs, :animate_enter))
      0.75 = Enum.at(children, -5).attrs.alpha
      # Withdraw tag 66 on the retained occurrence and retarget its size.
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
        true = Map.has_key?(a, :animate_change)
        %{height: {:px, 30}, alpha: 1.0} = a
      end

      fade_attrs = Enum.at(tree.children, -5).attrs
      true = Map.has_key?(fade_attrs, :animate_change)
      %{width: {:px, 26}, alpha: 1.0} = fade_attrs
      box_attrs = Enum.at(tree.children, -4).attrs
      true = Map.has_key?(box_attrs, :animate_change)
      %{width: {:px, 28}, height: {:px, 32}} = box_attrs
      last = Enum.at(tree.children, -2).attrs
      tall = List.last(tree.children).attrs
      true = Map.has_key?(tall, :animate_change)
      {:px, 30} = tall.height
      true = Map.has_key?(last, :animate_change)
      {:px, 26} = last.width

      IO.puts("Paired animation, change and entrance handoffs verified")
    after
      EmergeSkia.stop(r)
    end
  end
end

PairedPaintProbe.check!()
