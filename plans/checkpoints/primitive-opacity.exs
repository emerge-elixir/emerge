# Run in each matched checkout. Tuples: channels off by >1 from fading the
# opaque result once, worst absolute channel error, maximum output alpha.
# Compare element opacity with direct paint opacity, not elapsed time.
defmodule PrimitiveOpacity do
  use Emerge.UI

  def pixels(scene) do
    EmergeSkia.TreeRenderer.render_to_pixels(
      scene,
      [width: 120, height: 40, otp_app: :emerge, asset_mode: :snapshot],
      30000
    )
  end

  def run do
    for kind <- [:clipped, :round, :text, :overlap] do
      [solid, group, paint] =
        for {opacity, alpha} <- [{1.0, 255}, {0.5, 255}, {1.0, 128}] do
          a = Transform.alpha(opacity)
          ink = {:color_rgba, {51, 102, 153, alpha}}

          case kind do
            :clipped ->
              column([width(px(8)), height(px(16))], [
                el([width(px(16)), height(px(16)), Background.color(ink), a], none())
              ])

            :round ->
              el(
                [width(px(24)), height(px(12)), Border.rounded(4), Background.color(ink), a],
                none()
              )

            _ ->
              el(
                [
                  Font.size(16),
                  Font.color(ink),
                  Font.letter_spacing(if(kind == :text, do: 0, else: -8)),
                  a
                ],
                text(if(kind == :text, do: "alpha text", else: "WWWWW"))
              )
          end
          |> pixels()
        end

      stats = fn binary ->
        diffs =
          for {a, b} <- Enum.zip(:binary.bin_to_list(binary), :binary.bin_to_list(solid)),
              do: abs(a - div(b * 128 + 127, 255))

        {Enum.count(diffs, &(&1 > 1)), Enum.max(diffs),
         Enum.max(for <<_::24, alpha <- binary>>, do: alpha)}
      end

      IO.inspect({kind, stats.(group), stats.(paint)})
    end
  end
end

PrimitiveOpacity.run()
