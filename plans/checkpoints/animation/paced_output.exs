# Use a presentation-probes raster Wayland build in an isolated app path.
# Withdraw the continuous track, then drain the last feedback before shutdown.
Code.require_file("shared_workload.exs", __DIR__)

defmodule PacedOutput do
  use Emerge.UI

  def tree(run?, workload) do
    track =
      if run?,
        do: [
          Animation.animate(
            [[Transform.move_x(0)], [Transform.move_x(240)]],
            1000,
            :linear,
            :loop
          )
        ],
        else: []

    witness = el([width(px(80)), height(px(8)), Background.color(:blue) | track], none())

    case workload do
      :sweep -> row([width(fill()), height(fill())], [witness])
      kind -> SharedWorkload.tree(5000, run?, kind, 32, [Nearby.in_front(witness)])
    end
  end

  def run(workload) do
    {:ok, r} =
      EmergeSkia.start(%Emerge.Config{
        output: %Emerge.Config.Window{backend: :wayland, size: {640, 360}},
        renderer: [api: :raster],
        assets: [otp_app: :emerge]
      })

    try do
      {state, _} = EmergeSkia.upload_tree(r, tree(true, workload))
      Process.sleep(10_000)
      EmergeSkia.patch_tree(r, state, tree(false, workload))
      Process.sleep(400)
    after
      EmergeSkia.stop(r)
    end
  end
end

PacedOutput.run(
  case System.argv() do
    [] -> :sweep
    ["coupled"] -> :coupled
    ["upward"] -> :upward
  end
)
