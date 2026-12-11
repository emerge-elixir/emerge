# Run with current BEAMs and the selected app's actual priv/native library.
# row: bits 10–12; image: bits 10/11; column: bit 10 only; older: neither.
defmodule ContentColumnProbe do
  use Emerge.UI
  import Bitwise
  alias EmergeSkia.Native

  def check!(version) when version in ["measured", "row", "image", "column", "older"] do
    paragraphs = version != "older"
    images = version in ["measured", "row", "image"]
    rows = version in ["measured", "row"]
    measured = version == "measured"

    config = %Emerge.Config{
      assets: [otp_app: :emerge],
      output: %Emerge.Config.Headless{target: self(), size: {120, 96}},
      renderer: [api: :raster, unsupported_features: :warn_and_skip]
    }

    {:ok, r} = EmergeSkia.start(config)

    try do
      {:ok, %{capabilities: caps}} = Native.renderer_info(r)
      ^measured = match?({1, flags} when (flags &&& 1_048_576) != 0, caps[:animation_families])
      ^rows = match?({1, flags} when (flags &&& 4096) != 0, caps[:animation_families])
      ^images = match?({1, flags} when (flags &&& 2048) != 0, caps[:animation_families])
      ^paragraphs = match?({1, flags} when (flags &&& 1024) != 0, caps[:animation_families])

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
        ^measured = Map.has_key?(nested.attrs, :animate_change)
        %{width: :content, on_click: {_, :measured}} = nested.attrs

        [%{children: [%{attrs: %{content: ^words}}]}, %{attrs: %{image_src: ^file}}] =
          nested.children

        ^rows = Map.has_key?(row.attrs, :animate_change)
        %{width: :content, on_click: {_, :titles}} = row.attrs
        [%{attrs: %{content: ^words}}, %{attrs: %{content: "tail"}}] = row.children
        ^images = Map.has_key?(gallery.attrs, :animate_change)
        %{height: :content, on_click: {_, :gallery}} = gallery.attrs
        [%{attrs: %{image_src: ^file}}] = gallery.children
        ^paragraphs = Map.has_key?(col.attrs, :animate_change)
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

      # Probe the width family in isolation: an old strict renderer must not
      # reject for an earlier height policy in the same full submission.
      {:ok, strict} =
        EmergeSkia.start(%{config | renderer: [api: :raster, unsupported_features: :reject]})

      try do
        host = List.last(tree.(words, grid).children)
        host = %{host | children: [hd(host.children)]}

        accepted =
          try do
            EmergeSkia.upload_tree(strict, host)
            true
          rescue
            err in RuntimeError ->
              true =
                String.contains?(Exception.message(err), "width") or
                  String.contains?(Exception.message(err), "dimension")

              false
          end

        ^rows = accepted
      after
        EmergeSkia.stop(strict)
      end

      IO.puts(
        "#{version}: paragraphs = #{paragraphs}, images = #{images}, rows = #{rows}; authored body, listener and El accordion preserved"
      )
    after
      EmergeSkia.stop(r)
    end
  end
end

ContentColumnProbe.check!(List.last(System.argv()))
