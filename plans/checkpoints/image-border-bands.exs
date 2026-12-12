# Run with `mix run` in each matched checkout. A temporary logical file keeps
# both versions on the same public PNG path without using the asset ID cache.
defmodule ImageBorderBands do
  use Emerge.UI

  def run do
    source = "test_assets/border-band-#{System.pid()}.png"
    path = Application.app_dir(:emerge, "priv/" <> source)

    png =
      el([width(px(24)), height(px(16)), Background.color(color_rgb(36, 216, 72))], none())
      |> EmergeSkia.TreeRenderer.render_to_png([otp_app: :emerge, width: 24, height: 16], 3000)

    File.write!(path, png, [:exclusive])

    try do
      for {w, h, fit} <- [{280, 120, :cover}, {140, 240, :contain}, {180, 180, :contain}] do
        inspect_band(w, h, fit, source)
      end
    after
      File.rm!(path)
    end
  end

  defp render(w, h, fit, src, bg) do
    attrs = [
      width(px(w)),
      height(px(h)),
      Border.rounded(8),
      Border.width(1),
      Border.color({:color_rgba, {214, 220, 236, 220}}),
      Background.color(bg)
    ]

    box = el(attrs, image([width(fill()), height(fill()), image_fit(fit)], src))

    pixels =
      EmergeSkia.TreeRenderer.render_to_pixels(
        el([padding_xy(12, 8)], box),
        [otp_app: :emerge, width: w + 40, height: h + 40],
        3000
      )

    fn x, y -> binary_part(pixels, 4 * ((y + 8) * (w + 40) + x + 12), 4) end
  end

  defp delta(<<r, g, b, _>>, <<u, v, w, _>>), do: Enum.max([abs(r - u), abs(g - v), abs(b - w)])

  # Distance inward from a rounded corner or straight segment. Avoid the
  # outermost antialias fringe; keep the near-edge band under the 1 px border.
  defp sample?(:cover, x, y, w, h) do
    dx = Kernel.max(abs(x + 0.5 - w / 2) - (w / 2 - 8), 0)
    dy = Kernel.max(abs(y + 0.5 - h / 2) - (h / 2 - 8), 0)
    depth = 8 - :math.sqrt(dx * dx + dy * dy)
    depth >= 0.15 and depth < 1.15
  end

  defp sample?(:contain, x, y, w, h) do
    x == w - 1 and abs(y + 0.5 - h / 2) <= (w - 2) / 3 - 8
  end

  defp inspect_band(w, h, fit, source) do
    a = render(w, h, fit, source, color_rgb(24, 24, 36))
    b = render(w, h, fit, source, color_rgb(245, 232, 122))
    cy = div(h, 2)

    for px <- [a, b] do
      <<36, 216, 72, 255>> = px.(div(w, 2), cy)
    end

    if fit == :contain do
      <<24, 24, 36, 255>> = a.(div(w, 2), 4)
      <<245, 232, 122, 255>> = b.(div(w, 2), 4)
    end

    samples =
      for x <- 0..(w - 1),
          y <- 0..(h - 1),
          sample?(fit, x, y, w, h),
          do: {delta(a.(x, y), b.(x, y)), x, y}

    IO.inspect(%{
      size: {w, h},
      fit: fit,
      samples: length(samples),
      worst_delta_xy: Enum.max(samples),
      over_8: Enum.count(samples, &(elem(&1, 0) > 8)),
      midline_left_right: for(x <- [0, w - 1], do: delta(a.(x, cy), b.(x, cy)))
    })
  end
end

ImageBorderBands.run()
