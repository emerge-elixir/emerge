# MIX_ENV=test mix run plans/checkpoints/editor-table.exs
# Optional EDITOR_WIRES=/tmp/fields exports a full mount and sparse edit.
defmodule EditorTable do
  use Emerge.UI
  alias Emerge.Engine.DiffState

  def scene(count, kind, layout, edit \\ false) do
    rows =
      for i <- 1..count do
        value =
          cond do
            edit and i == count -> "43"
            kind == :distinct -> Integer.to_string(i)
            true -> "42"
          end

        cell =
          if kind == :label,
            do: text(value),
            else: Input.text([width(fill()), Event.on_change({:edit, i})], value)

        row(
          [key({:row, i}), width(fill()), padding_xy(6, 3), spacing(6), Background.color(:white)],
          [
            el([width(px(90))], text("Parameter #{i}")),
            el([width(px(50))], text("42")),
            el([width(fill())], cell)
          ]
        )
      end

    rows =
      if layout == :groups do
        Enum.reduce([:inner, :outer], rows, fn id, kids ->
          [
            column(
              [
                key(id),
                width(fill()),
                height(content()),
                scrollbar_y(),
                spacing(1),
                Animation.animate_enter([[height(px(0))], [height(content())]], 180, :ease_out),
                Animation.animate_exit([[height(content())], [height(px(0))]], 150, :ease_in)
              ],
              kids
            )
          ]
        end)
      else
        rows
      end

    column(
      [width(fill()), height(fill()), if(layout != :flat, do: scrollbar_y()), spacing(1)],
      rows
    )
  end

  def run do
    for layout <- [:groups, :scroll, :flat],
        kind <- [:distinct, :identical, :label],
        n <- [1, 5, 13, 14, 15, 20, 50, 200] do
      tree = scene(n, kind, layout)
      name = "#{layout}-#{kind}-#{n}"

      if path = System.get_env("EDITOR_WIRES") do
        {wire, state, _} = DiffState.diff_and_encode(DiffState.new(), tree)
        {sparse, _, _} = DiffState.diff_and_encode(state, scene(n, kind, layout, true))
        File.write!(Path.join(path, name <> ".emrg"), wire)
        File.write!(Path.join(path, name <> ".patch"), sparse)
      else
        for headroom <- [0, 80] do
          {:ok, r} =
            EmergeSkia.start(%Emerge.Config{
              output: %Emerge.Config.Headless{target: self(), size: {320, 240}},
              renderer: [api: :raster, tree_headroom_percent: headroom],
              assets: [otp_app: :emerge]
            })

          try do
            EmergeSkia.upload_tree(r, tree)

            receive do
              {:emerge_skia_frame, _} -> IO.inspect({name, headroom, :delivered})
            after
              3000 -> raise "missing frame"
            end
          rescue
            e in RuntimeError -> IO.inspect({name, headroom, Exception.message(e)})
          after
            EmergeSkia.stop(r)
            flush()
          end
        end
      end
    end
  end

  defp flush do
    receive do
      {:emerge_skia_frame, _} -> flush()
    after
      0 -> :ok
    end
  end
end

EditorTable.run()
