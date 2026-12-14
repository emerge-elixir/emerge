# Run with `mix run --no-compile` on each matched checkout. A headless output
# has a fixed viewport: this tests admission and the unresized transition only.
defmodule ViewportChange do
  use Emerge.UI
  alias Emerge.Config

  def run do
    for {name, room} <- [{"fixed", px(600)}, {"viewport", fill()}] do
      {:ok, r} =
        EmergeSkia.start(%Config{
          output: %Config.Headless{target: self(), size: {600, 100}, frame_message: name},
          renderer: [api: :raster],
          assets: [otp_app: :emerge]
        })

      try do
        case upload(r, scene(room, 1)) do
          {:refused, why} ->
            IO.inspect({name, :refused, why})

          {:ok, state} ->
            300 = edge(name)
            EmergeSkia.patch_tree(r, state, scene(room, 3))
            samples = until_terminal(name, [], System.monotonic_time(:millisecond) + 4000)
            true = Enum.any?(samples, &(&1 in 301..449))
            IO.inspect({name, 300, length(samples), List.last(samples)})
        end
      after
        :ok = EmergeSkia.stop(r)
      end
    end
  end

  defp scene(room, n) do
    row([key(:root), width(room), height(fill())], [
      el(
        [
          key(:target),
          Animation.change([width(fill(n))], 1000, :linear),
          height(fill()),
          Background.color(:red),
          Event.on_click(:target)
        ],
        none()
      ),
      el([key(:peer), width(fill()), height(fill()), Background.color(:blue)], none())
    ])
  end

  defp upload(r, scene) do
    {state, _} = EmergeSkia.upload_tree(r, scene)
    {:ok, state}
  rescue
    e in [ArgumentError, RuntimeError] -> {:refused, Exception.message(e)}
  end

  defp edge(name) do
    receive do
      {^name, %VideoInterop.Frame{storage: %VideoInterop.Binary{data: data}}} ->
        true = byte_size(data) == 600 * 100 * 4
        for(<<255, 0, 0, 255 <- binary_part(data, 0, 2400)>>, reduce: 0, do: (n -> n + 1))
    after
      2500 -> raise "no frame"
    end
  end

  defp until_terminal(name, acc, deadline) do
    true = System.monotonic_time(:millisecond) < deadline

    case edge(name) do
      450 -> Enum.reverse([450 | acc])
      w when w in 300..449 -> until_terminal(name, [w | acc], deadline)
    end
  end
end

ViewportChange.run()
