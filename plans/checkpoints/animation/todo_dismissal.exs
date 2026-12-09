# Run from emerge_demo with this renderer on the code path, using mix run --no-start.
# Mount the original entries/0 declaration; drive both deletions through its buttons.
defmodule TodoDismissalViewport do
  use Emerge
  use Solve.Lookup, handle_info: :manual
  alias EmergeDemo.Todo

  def mount(opts) do
    {:ok, %{},
     %Emerge.Config{
       output: %Emerge.Config.Headless{target: opts[:target], size: {320, 176}},
       renderer: [api: :raster, unsupported_features: opts[:policy]],
       assets: [otp_app: :emerge_demo]
     }}
  end

  def render(_), do: Todo.View.entries()

  def handle_info(%Solve.Message{} = m, s) do
    if map_size(handle_message(m)) == 0, do: {:noreply, s}, else: {:noreply, Viewport.rerender(s)}
  end

  def handle_info(_, s), do: {:noreply, s}
end

defmodule TodoDismissal do
  alias EmergeDemo.Todo
  defp sample(data, x, y), do: binary_part(data, (320 * y + x) * 4, 4)

  defp until_frame(test, deadline) do
    left = deadline - System.monotonic_time(:millisecond)
    if left <= 0, do: raise("no matching Todo frame")

    receive do
      {:emerge_skia_frame, %VideoInterop.Frame{storage: %VideoInterop.Binary{data: data}}} ->
        if test.(data), do: data, else: until_frame(test, deadline)
    after
      left -> raise "no Todo frame"
    end
  end

  defp await(test), do: until_frame(test, System.monotonic_time(:millisecond) + 3000)

  defp delete(r) do
    for edge <- [:press, :release],
        do: EmergeSkia.send_input(r, {:pointer_button, {:left, edge, [], {273.0, 12.0}}})
  end

  def run(policy) do
    {:ok, _} = Todo.App.start_link([])

    for title <- ["first entry", "second entry"],
        do: Solve.dispatch(Todo.App, :entries, :create, title)

    {:ok, pid} = TodoDismissalViewport.start_link(target: self(), policy: policy)

    try do
      r = Emerge.renderer(pid)
      white = <<255, 255, 255, 255>>
      clear = <<0, 0, 0, 0>>
      await(fn d -> sample(d, 10, 5) == white && sample(d, 10, 80) == white end)
      # A separate Solve lookup does not subscribe the input driver's mailbox.
      tree = Task.async(&Todo.View.entries/0) |> Task.await()
      [_, _] = rows = tree.children

      plain = %{
        tree
        | children:
            Enum.map(rows, &%{&1 | attrs: Map.drop(&1.attrs, [:animate_enter, :animate_exit])})
      }

      opts = [width: 320, height: 176, otp_app: :emerge_demo]

      for render <- [
            &EmergeSkia.TreeRenderer.render_to_pixels/3,
            &EmergeSkia.TreeRenderer.render_to_png/3
          ] do
        true = render.(tree, opts, 5000) == render.(plain, opts, 5000)
      end

      EmergeSkia.send_input(r, {:pointer_move, {273.0, 12.0}})
      hover = await(fn d -> sample(d, 273, 12) == <<243, 244, 246, 255>> end)
      # Both assembled rows change ownership, not two copies drawn at the origin.
      delete(r)

      await(fn d ->
        sample(d, 2, 12) == clear && match?(<<_, _, _, a>> when a in 30..225, sample(d, 315, 12)) &&
          sample(d, 10, 80) == sample(hover, 10, 80)
      end)

      await(fn d -> sample(d, 10, 5) == white && sample(d, 10, 80) == clear end)
      delete(r)
      await(fn d -> sample(d, 10, 5) == clear && sample(d, 319, 12) == clear end)
      [] = Solve.Lookup.solve(Todo.App, :entries).ids
      IO.puts("#{policy}: deleted both real Todo entries at the same installed coordinates")
    after
      GenServer.stop(pid)
    end
  end
end

TodoDismissal.run(
  case System.argv() do
    ["skip"] -> :warn_and_skip
    _ -> :reject
  end
)
