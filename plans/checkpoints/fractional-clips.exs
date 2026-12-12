defmodule Clips do
  use Emerge.UI

  def pixels(radius, nested) do
    attrs = [width(px(18)), height(px(9)), Border.rounded(radius)]

    fill =
      el(
        [
          width(px(24)),
          height(px(16)),
          Transform.move_x(-2),
          Transform.move_y(-2.5),
          Background.color(:blue)
        ],
        none()
      )

    child = if nested, do: column(attrs, [fill]), else: fill
    tree = column([Transform.move_x(2), Transform.move_y(2.5) | attrs], [child])

    EmergeSkia.TreeRenderer.render_to_pixels(
      tree,
      [width: 24, height: 16, otp_app: :emerge, asset_mode: :snapshot],
      30_000
    )
  end

  def run do
    for radius <- [0, 4] do
      single = pixels(radius, false)
      nested = pixels(radius, true)

      diff =
        for i <- 0..383,
            a = :binary.at(single, 4 * i + 3),
            b = :binary.at(nested, 4 * i + 3),
            a != b,
            do: {rem(i, 24), div(i, 24), a, b}

      IO.inspect(%{
        radius: radius,
        changed_alpha_count: length(diff),
        largest_change_xy_single_nested:
          Enum.max_by(diff, fn {_, _, a, b} -> abs(a - b) end, fn -> nil end)
      })

      if single != nested, do: raise("repeating the clip changed the raster at radius #{radius}")
    end
  end
end

Clips.run()
