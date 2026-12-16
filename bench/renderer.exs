# Regenerate the sealed-frame Criterion inputs with mix run bench/renderer.exs.
defmodule Emerge.Bench.Renderer do
  use Emerge.UI
  alias Emerge.Engine.DiffState

  def generate do
    root = Path.join(__DIR__, "renderer")
    File.mkdir_p!(root)

    for {base, cases} <- [
          panel: [:counter, :label, :fade, :translate, :changing, :unchanged, :callback],
          solid: [:rectangle]
        ] do
      {full, diff, _} = DiffState.diff_and_encode(DiffState.new(), scene(base, :initial))
      File.write!(Path.join(root, "#{base}.emrg"), full)

      for change <- cases do
        {patch, updated, _} = DiffState.diff_and_encode(diff, scene(base, change))
        File.write!(Path.join(root, "#{change}.patch"), patch)

        unless change in [:unchanged, :callback] do
          {undo, _, _} = DiffState.diff_and_encode(updated, scene(base, :initial))
          File.write!(Path.join(root, "#{change}.undo"), undo)
        end
      end
    end
  end

  defp scene(base, change) do
    counter = if change in [:counter, :rectangle], do: "01", else: "00"

    row([width(fill()), height(fill())], [
      el([width(px(48)), height(px(32))], text(counter)),
      body(base, change)
    ])
  end

  defp body(:solid, _), do: el([width(px(64)), height(px(64)), Background.color(:blue)], none())

  defp body(:panel, change) do
    rows =
      for i <- 1..24 do
        label = if change == :changing or (change == :label and i == 12), do: "B", else: "A"

        el(
          [
            width(fill()),
            height(px(36)),
            padding(3),
            Font.size(14 + rem(i, 12)),
            Background.color(color(:slate, 100)),
            Border.rounded(6),
            Border.width(1),
            Border.color(color(:slate, 300))
          ],
          text("#{label}#{i}  ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz 0123456789")
        )
      end

    column(
      [
        width(px(1120)),
        spacing(2),
        if(change == :fade, do: Transform.alpha(0.5)),
        if(change == :translate, do: Transform.move_x(16)),
        if(change == :callback, do: Event.on_click({self(), :clicked}))
      ],
      rows
    )
  end
end

Emerge.Bench.Renderer.generate()
