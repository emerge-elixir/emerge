# Run separately in each matched checkout. A rendering error is an observation,
# not a replacement color. Palette helpers send explicit channels, not names.
defmodule NamedColors do
  use Emerge.UI

  def run do
    for color <- [
          :cyan,
          :transparent,
          :unknown,
          :sky,
          Emerge.UI.Color.color(:sky),
          {:color_rgba, {255, 128, 64, 200}}
        ] do
      IO.inspect({color, pixel(color)})
    end
  end

  defp pixel(color) do
    tree = el([width(px(2)), height(px(2)), Background.color(color)], none())

    pixels =
      EmergeSkia.TreeRenderer.render_to_pixels(
        tree,
        [width: 2, height: 2, otp_app: :emerge, asset_mode: :snapshot],
        30_000
      )

    <<r, g, b, a, _::binary>> = pixels
    {r, g, b, a}
  rescue
    e in RuntimeError -> {:error, Exception.message(e)}
  end
end

NamedColors.run()
