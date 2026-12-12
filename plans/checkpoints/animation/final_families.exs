defmodule FinalFamilies do
  use Emerge.UI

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

  def run do
    for {{field, tree}, {_, edit}} <- Enum.zip(trees(4), trees(6)),
        policy <- [:reject, :warn_and_skip] do
      {:ok, r} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {60, 32}},
          renderer: [api: :raster, unsupported_features: policy],
          assets: [otp_app: :emerge]
        })

      try do
        {s, a} = EmergeSkia.upload_tree(r, tree)
        {_, b} = EmergeSkia.patch_tree(r, s, edit)

        for n <- [a, b] do
          [kid] = n.children
          true = Map.has_key?(kid.attrs, field)
          {_, :kept} = kid.attrs.on_click
        end
      after
        EmergeSkia.stop(r)
      end
    end

    IO.puts("Full/sparse lifecycle, typography and compound materials verified")
  end
end

FinalFamilies.run()
