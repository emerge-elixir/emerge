# Run in a fresh VM with current BEAMs and the selected app's actual NIF.
defmodule WrappedPoolProbe do
  use Emerge.UI
  import Bitwise

  defp tree(kind, n) do
    run = fn x ->
      el(
        [
          width(fill()),
          height(px(10)),
          Event.on_click(:moving),
          Animation.animate(
            [[width(px(x))], [width(fill())]],
            600,
            :linear,
            if(kind == :mixed and x == 4, do: :loop, else: :once)
          )
        ],
        none()
      )
    end

    wrapped_row([width(px(100)), spacing(2)], [
      run.(80),
      case kind do
        mode when mode in [:pixel, :mixed] ->
          el([width(px(n)), height(px(10)), Event.on_click(:divider)], none())

        :text ->
          text("label #{n}")

        :box ->
          el([width(content()), padding(2), Event.on_click(:divider)], text("label #{n}"))

        :cap ->
          el([width(min(px(n), fill(2))), Event.on_click(:divider)], text("charge"))

        :image ->
          image(
            [width(content()), height(px(n)), Event.on_click(:divider)],
            "test_assets/alpha_grid.png"
          )
      end,
      run.(4)
    ])
  end

  def check!(version) when version in ["mixed", "measured", "text", "image", "wrap", "prior"] do
    for policy <- [:reject, :warn_and_skip],
        kind <- [:pixel, :image, :text, :box, :cap, :mixed] do
      bits = %{
        pixel: 131_072,
        image: 262_144,
        text: 524_288,
        box: 1_048_576,
        cap: 2_097_152,
        mixed: 8_388_608
      }

      bit = bits[kind]

      supports =
        bit <=
          %{
            "mixed" => bits.mixed,
            "measured" => bits.cap,
            "text" => bits.text,
            "image" => bits.image,
            "wrap" => bits.pixel,
            "prior" => 0
          }[
            version
          ]

      {:ok, r} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {100, 40}},
          renderer: [api: :raster, unsupported_features: policy],
          assets: [otp_app: :emerge]
        })

      try do
        {:ok, %{capabilities: caps}} = EmergeSkia.Native.renderer_info(r)
        ^supports = match?({1, flags} when (flags &&& bit) != 0, caps[:animation_families])

        if policy == :reject and not supports do
          failed =
            try do
              EmergeSkia.upload_tree(r, tree(kind, 40))
              false
            rescue
              e in RuntimeError ->
                String.contains?(Exception.message(e), [
                  "fill-width change requires",
                  "regular fill width requires passive allocation peers"
                ])
            end

          true = failed
        else
          check = fn %{children: [a, b, c]}, n ->
            for owner <- [a, c] do
              ^supports = Map.has_key?(owner.attrs, :animate)
              %{width: :fill, on_click: {_, :moving}} = owner.attrs
            end

            case kind do
              mode when mode in [:pixel, :mixed] ->
                %{width: {:px, ^n}, on_click: {_, :divider}} = b.attrs

              :image ->
                %{width: :content, height: {:px, ^n}, on_click: {_, :divider}} = b.attrs

              :text ->
                true = b.attrs.content == "label #{n}"

              :box ->
                %{width: :content, on_click: {_, :divider}} = b.attrs

              :cap ->
                %{width: {:min, {:px, ^n}, {:fill, 2}}, on_click: {_, :divider}} = b.attrs
            end
          end

          {s, full} = EmergeSkia.upload_tree(r, tree(kind, 40))
          check.(full, 40)
          {s, patch} = EmergeSkia.patch_tree(r, s, tree(kind, 32))
          check.(patch, 32)

          # Project a change of participant kind too, not just its dimension.
          if kind == :pixel and policy == :warn_and_skip do
            {s, %{children: [a, photo, c]}} = EmergeSkia.patch_tree(r, s, tree(:image, 24))

            true =
              photo.type == :image &&
                Enum.all?(
                  [a, c],
                  &(Map.has_key?(&1.attrs, :animate) ==
                      version in ["image", "text", "measured", "mixed"])
                )

            {_, again} = EmergeSkia.patch_tree(r, s, tree(:pixel, 26))
            check.(again, 26)
          end
        end
      after
        EmergeSkia.stop(r)
      end
    end

    IO.puts("#{version}: strict/skip wrap admission, ordinary operands and listeners verified")
  end
end

WrappedPoolProbe.check!(List.last(System.argv()))
