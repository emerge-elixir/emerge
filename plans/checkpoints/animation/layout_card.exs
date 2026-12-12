# From emerge_demo, with this renderer on the test code path:
# MIX_ENV=test mix run --no-start --no-compile ../emerge/plans/checkpoints/animation/layout_card.exs
defmodule LayoutCard do
  alias EmergeDemo.{AppSelector, Showcase, Todo}
  @w 1440
  @h 900
  defp nodes(n), do: [n | Enum.flat_map(n.children ++ Keyword.values(n.nearby), &nodes/1)]

  defp edges(row),
    do:
      :binary.matches(row, <<65, 80, 110, 255>>)
      |> Enum.find_value(fn {i, _} -> if rem(i, 4) == 0, do: div(i, 4) end)

  def run do
    for app <- [Todo.App, Showcase.App, AppSelector.App], do: app.start_link([])
    Solve.Lookup.solve(AppSelector.App, :screens)
    Solve.dispatch(AppSelector.App, :screens, :set_screen, :showcase)

    receive do
      %Solve.Message{} = m -> Solve.Lookup.handle_message(m)
    after
      3000 -> raise "no Showcase"
    end

    {:ok, state, base} = EmergeDemo.mount([])

    config = %{
      base
      | output: %Emerge.Config.Headless{target: self(), size: {@w, @h}},
        renderer: %{
          base.renderer
          | api: :raster,
            unsupported_features: :warn_and_skip,
            target_fps: 20
        }
    }

    {:ok, p} = EmergeDemo.start_link(config: config)

    try do
      r = Emerge.renderer(p)
      tree = EmergeSkia.FeatureProjection.project(r, EmergeDemo.render(state))
      {wire, _, assigned} = Emerge.Engine.encode_full(Emerge.Engine.diff_state_new(), tree)
      if path = System.get_env("SHOWCASE_LAYOUT_WIRE"), do: File.write!(path, wire)

      list = nodes(assigned)

      row =
        Enum.find(list, fn n ->
          n.type == :wrapped_row && Enum.any?(n.children, &Map.has_key?(&1.attrs, :animate))
        end) || raise "no animated Layout card"

      [_, owner, follower] = row.children
      %{keyframes: [%{layout_rotate: _, layout_scale: _} | _]} = owner.attrs.animate
      d = EmergeSkia.Native.tree_new()
      {:ok, _} = EmergeSkia.Native.tree_upload(d, wire)
      {:ok, frames} = EmergeSkia.Native.tree_layout(d, @w * 1.0, @h * 1.0, 1.0)
      frame = fn n -> List.keyfind(frames, <<n.id::64>>, 0) end
      port = Enum.find(list, &(&1.key == :layout && &1.attrs[:scrollbar_y]))
      {_, _, py, _, ph} = frame.(port)
      {_, _, cy, _, ch} = frame.(hd(port.children))
      {_, x, y, _, _} = frame.(follower)
      pos = min(round(y - 400), ceil(cy + ch + cy - py - py - ph))

      receive do
        {:emerge_skia_frame, _} -> :ok
      after
        5000 -> raise "no first frame"
      end

      EmergeSkia.send_input(r, {:pointer_scroll, {{0, -pos}, {round(x), 400}}})
      first = round(x) - 12
      yy = round(y - pos) + 18

      seen =
        Enum.reduce_while(1..80, MapSet.new(), fn _, seen ->
          receive do
            {:emerge_skia_frame, %{storage: %VideoInterop.Binary{data: data}}} ->
              x = edges(binary_part(data, 4 * (@w * yy + first), 4 * (@w - first)))
              s = if x, do: MapSet.put(seen, first + x), else: seen

              if MapSet.size(s) >= 5 && Enum.max(s) - Enum.min(s) > 15,
                do: {:halt, s},
                else: {:cont, s}
          after
            2500 -> raise "no moving frame"
          end
        end)

      true = MapSet.size(seen) >= 5 && Enum.max(seen) - Enum.min(seen) > 15
      IO.inspect(Enum.sort(seen), label: "mounted Layout follower edges")
    after
      GenServer.stop(p)
    end
  end
end

LayoutCard.run()
