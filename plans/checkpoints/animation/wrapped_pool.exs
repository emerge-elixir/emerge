# Run in a fresh VM with current BEAMs and the selected app's actual NIF.
defmodule WrappedPoolProbe do
  use Emerge.UI
  import Bitwise

  defp tree(n) do
    run = fn x ->
      el(
        [
          width(fill()),
          height(px(10)),
          Event.on_click(:moving),
          Animation.animate([[width(px(x))], [width(fill())]], 600, :linear)
        ],
        none()
      )
    end

    wrapped_row([width(px(100)), spacing(2)], [
      run.(80),
      el([width(px(n)), height(px(10)), Event.on_click(:divider)], none()),
      run.(4)
    ])
  end

  def check!(version) when version in ["wrap", "prior"] do
    supports = version == "wrap"

    for policy <- [:reject, :warn_and_skip] do
      {:ok, r} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {100, 40}},
          renderer: [api: :raster, unsupported_features: policy],
          assets: [otp_app: :emerge]
        })

      try do
        {:ok, %{capabilities: caps}} = EmergeSkia.Native.renderer_info(r)
        ^supports = match?({1, flags} when (flags &&& 131_072) != 0, caps[:animation_families])

        if policy == :reject and not supports do
          failed =
            try do
              EmergeSkia.upload_tree(r, tree(40))
              false
            rescue
              e in RuntimeError ->
                String.contains?(Exception.message(e), "fill-width change requires")
            end

          true = failed
        else
          check = fn %{children: [a, b, c]}, n ->
            for owner <- [a, c] do
              ^supports = Map.has_key?(owner.attrs, :animate)
              %{width: :fill, on_click: {_, :moving}} = owner.attrs
            end

            %{width: {:px, ^n}, on_click: {_, :divider}} = b.attrs
          end

          {s, full} = EmergeSkia.upload_tree(r, tree(40))
          check.(full, 40)
          {_, patch} = EmergeSkia.patch_tree(r, s, tree(32))
          check.(patch, 32)
        end
      after
        EmergeSkia.stop(r)
      end
    end

    IO.puts("#{version}: strict/skip wrap admission, ordinary operands and listeners verified")
  end
end

WrappedPoolProbe.check!(List.last(System.argv()))
