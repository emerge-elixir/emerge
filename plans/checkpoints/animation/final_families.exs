# Current BEAMs with either the current or a pre-bit-24 NIF on the app path.
defmodule FinalFamilies do
  use Emerge.UI
  import Bitwise

  def trees(v) do
    row0 = [Background.color(:red), Border.shadow(color: :black), padding(1)]
    row1 = [Background.color(gradient([:red, :blue])), Border.shadow(color: :green), padding(v)]

    for {policy, kid} <- [
          animate_enter:
            column(
              [
                width(px(26)),
                Interactive.focused([Border.color(:green)]),
                Animation.animate_enter(
                  [[Transform.rotate(90)], [Transform.rotate(v)]],
                  300,
                  :linear
                ),
                Event.on_click(:kept)
              ],
              [text("!")]
            ),
          animate_exit:
            row(
              [
                width(px(30)),
                Animation.animate_exit([[width(px(30))], [width(px(v))]], 300, :linear),
                Event.on_click(:kept)
              ],
              [text("!")]
            ),
          animate:
            paragraph(
              [
                Font.size(10),
                Animation.animate(
                  [
                    [Font.size(10), Font.word_spacing(0)],
                    [Font.size(v + 12), Font.word_spacing(2)]
                  ],
                  300,
                  :linear
                ),
                Event.on_click(:kept)
              ],
              [text("abc def")]
            ),
          animate:
            row(
              [
                width(px(32)),
                height(px(24)),
                Animation.animate([row0, row1], 300, :linear),
                Event.on_click(:kept)
              ],
              [text("!")]
            )
        ],
        do: {policy, column([width(fill())], [kid])}
  end

  def run(current) do
    for {{field, tree}, {_, edit}} <- Enum.zip(trees(4), trees(6)),
        policy <- [:reject, :warn_and_skip] do
      {:ok, r} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {60, 32}},
          renderer: [api: :raster, unsupported_features: policy],
          assets: [otp_app: :emerge]
        })

      try do
        {:ok, %{capabilities: %{animation_families: {1, flags}}}} =
          EmergeSkia.Native.renderer_info(r)

        ^current = (flags >>> 24 &&& 7) == 7

        if current or policy == :warn_and_skip do
          {s, a} = EmergeSkia.upload_tree(r, tree)
          {_, b} = EmergeSkia.patch_tree(r, s, edit)

          for n <- [a, b] do
            [kid] = n.children
            ^current = Map.has_key?(kid.attrs, field)
            {_, :kept} = kid.attrs.on_click
          end
        else
          try do
            EmergeSkia.upload_tree(r, tree)
            raise "unexpected admission"
          rescue
            e in RuntimeError -> true = String.starts_with?(e.message, "renderer_upload failed:")
          end
        end
      after
        EmergeSkia.stop(r)
      end
    end

    IO.puts("full/sparse lifecycle, typography and compound materials: current=#{current}")
  end
end

FinalFamilies.run(List.last(System.argv()) == "current")
