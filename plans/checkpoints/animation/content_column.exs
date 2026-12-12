defmodule ContentColumnProbe do
  use Emerge.UI

  def check! do
    config = %Emerge.Config{
      assets: [otp_app: :emerge],
      output: %Emerge.Config.Headless{target: self(), size: {120, 96}},
      renderer: [api: :raster, unsupported_features: :warn_and_skip]
    }

    {:ok, r} = EmergeSkia.start(config)

    try do
      tree = fn words, file ->
        policy = Animation.change([height(content())], 400, :linear)

        column([width(fill())], [
          column(
            [policy, width(fill()), spacing(3), Event.on_click(:body)],
            Enum.map([words, "second paragraph"], &paragraph([width(fill())], [text(&1)]))
          ),
          column([policy, width(fill()), Event.on_click(:gallery)], [image([width(px(80))], file)]),
          el([width(fill()), policy], none()),
          row([width(fill())], [
            row(
              [
                height(px(30)),
                Animation.change([width(content())], 400, :linear),
                Event.on_click(:titles)
              ],
              [text(words), text("tail")]
            ),
            row(
              [
                height(px(30)),
                Animation.change([width(content())], 400, :linear),
                Event.on_click(:measured)
              ],
              [el([width(content()), padding(2)], text(words)), image([height(fill())], file)]
            )
          ])
        ])
      end

      verify = fn %{children: [col, gallery, el, %{children: [row, nested]}]}, words, file ->
        true = Map.has_key?(nested.attrs, :animate_change)
        %{width: :content, on_click: {_, :measured}} = nested.attrs

        [%{children: [%{attrs: %{content: ^words}}]}, %{attrs: %{image_src: ^file}}] =
          nested.children

        true = Map.has_key?(row.attrs, :animate_change)
        %{width: :content, on_click: {_, :titles}} = row.attrs
        [%{attrs: %{content: ^words}}, %{attrs: %{content: "tail"}}] = row.children
        true = Map.has_key?(gallery.attrs, :animate_change)
        %{height: :content, on_click: {_, :gallery}} = gallery.attrs
        [%{attrs: %{image_src: ^file}}] = gallery.children
        true = Map.has_key?(col.attrs, :animate_change)
        %{height: :content, spacing: 3, on_click: {pid, :body}} = col.attrs
        true = pid == self()
        [%{children: [%{attrs: %{content: ^words}}]}, _] = col.children
        true = Map.has_key?(el.attrs, :animate_change)
      end

      wide = "test_assets/single_axis_wide.png"
      grid = "test_assets/alpha_grid.png"
      {state, cold} = EmergeSkia.upload_tree(r, tree.("short", wide))
      verify.(cold, "short", wide)
      words = "More words wrap the first paragraph at its ordinary width."
      {_, next} = EmergeSkia.patch_tree(r, state, tree.(words, grid))
      verify.(next, words, grid)

      {:ok, strict} =
        EmergeSkia.start(%{config | renderer: [api: :raster, unsupported_features: :reject]})

      try do
        host = List.last(tree.(words, grid).children)
        host = %{host | children: [hd(host.children)]}

        EmergeSkia.upload_tree(strict, host)
      after
        EmergeSkia.stop(strict)
      end

      IO.puts("Measured columns, images, rows, listener and accordion verified")
    after
      EmergeSkia.stop(r)
    end
  end
end

ContentColumnProbe.check!()
