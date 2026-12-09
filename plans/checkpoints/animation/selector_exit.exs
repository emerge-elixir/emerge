# From emerge_demo: mix run --no-start ../emerge/plans/checkpoints/animation/selector_exit.exs [skip]
alias EmergeDemo.{Todo, Showcase, AppSelector}
for app <- [Todo.App, Showcase.App, AppSelector.App], do: app.start_link([])
Solve.Lookup.solve(AppSelector.App, :screens)
{:ok, state, base} = EmergeDemo.mount([])

{:ok, r} =
  EmergeSkia.start(%{
    base
    | output: %Emerge.Config.Headless{target: self(), size: {320, 320}},
      renderer: %{
        base.renderer
        | api: :raster,
          unsupported_features: if("skip" in System.argv(), do: :warn_and_skip, else: :reject),
          target_fps: 60
      }
  })

frame = fn ->
  receive do
    {:emerge_skia_frame, %{storage: %VideoInterop.Binary{data: d}}} -> d
  after
    3000 -> raise "no frame"
  end
end

step = fn ->
  Solve.dispatch(AppSelector.App, :screens, :toggle_menu, nil)

  receive do
    %Solve.Message{} = m -> Solve.Lookup.handle_message(m)
  after
    3000 -> raise "no menu"
  end

  EmergeDemo.render(state)
end

try do
  t = EmergeDemo.render(state)
  {s, _} = EmergeSkia.upload_tree(r, t)
  shut = frame.()
  opened = step.()
  {s, _} = EmergeSkia.patch_tree(r, s, opened)
  Process.sleep(250)

  drain = fn rec, acc ->
    receive do
      {:emerge_skia_frame, %{storage: %VideoInterop.Binary{data: d}}} -> rec.(rec, d)
    after
      0 -> acc
    end
  end

  open = drain.(drain, frame.())
  true = open != shut

  points =
    for i <- 0..(320 * 320 - 1), binary_part(shut, 4 * i, 4) != binary_part(open, 4 * i, 4), do: i

  true = length(points) > 100
  EmergeSkia.patch_tree(r, s, step.())

  {:closed, mid} =
    Enum.reduce_while(1..20, 0, fn _, n ->
      d = frame.()

      if d == shut,
        do: {:halt, {:closed, n}},
        else:
          {:cont,
           n +
             Enum.count(points, fn i ->
               v = binary_part(d, 4 * i, 4)
               v != binary_part(open, 4 * i, 4) and v != binary_part(shut, 4 * i, 4)
             end)}
    end)

  true = mid > 100
  IO.inspect(mid, label: "selector close intermediate pixel samples")
after
  EmergeSkia.stop(r)
end
