# Live Cards benchmark: one wheel event outstanding, fresh session per trace.
# Use a fresh VM for each arm. PORT_REFERENCE selects untimed byte comparisons.
defmodule ScrollFrames do
  alias Emerge.Config
  @bytes 584 * 506 * 4

  def run do
    {:ok, _} = Application.ensure_all_started(:emerge)
    wire = File.read!(System.fetch_env!("CARDS_WIRE"))
    cached = System.get_env("EMERGE_BENCH_PORT") != nil

    case System.get_env("PORT_REFERENCE") do
      nil ->
        traces(wire, nil)

      path ->
        mode = if cached, do: [:read], else: [:write, :exclusive]

        File.open!(path, [:raw, :binary | mode], fn file ->
          traces(wire, {file, cached})
          if cached, do: :eof = IO.binread(file, 1)
        end)
    end
  end

  defp traces(wire, reference) do
    config = %Config{
      output: %Config.Headless{target: self(), size: {584, 506}},
      renderer: %Config.Renderer{api: :raster, target_fps: 100_000},
      assets: [otp_app: :emerge]
    }

    for trace <- [:reverse, :advance, :sweep, :jumps] do
      {:ok, r} = EmergeSkia.start(config)

      try do
        :ok = EmergeSkia.Native.renderer_upload(r, wire)
        check(reference, frame(), trace, 0)

        {ns, _} =
          Enum.map_reduce(1..128, 0, fn i, previous ->
            offset = offset(trace, i)
            event = {:pointer_scroll, {{0, previous - offset}, {200, 200}}}
            start = System.monotonic_time(:nanosecond)
            :ok = EmergeSkia.send_input(r, event)
            bytes = frame()
            elapsed = System.monotonic_time(:nanosecond) - start
            check(reference, bytes, trace, i)
            {elapsed, offset}
          end)

        unless reference do
          sorted = Enum.sort(ns)
          late = Enum.count(ns, &(&1 * 240 > 1_000_000_000))

          IO.puts(
            Enum.join(
              [trace, div(Enum.sum(ns), 128), Enum.at(sorted, 63), Enum.at(sorted, 121), late],
              ","
            )
          )
        end
      after
        :ok = EmergeSkia.stop(r, timeout: 5000)
      end
    end
  end

  defp offset(:reverse, i), do: 30 + rem(i - 1, 2)
  defp offset(:advance, i), do: 3 * i
  defp offset(:sweep, i), do: 195 + 11 * (64 - abs(i - 64))
  defp offset(:jumps, i), do: 15 + 600 * rem(i, 2)

  defp frame do
    receive do
      {:emerge_skia_frame, %{storage: %VideoInterop.Binary{data: data}}}
      when byte_size(data) == @bytes ->
        data
    after
      5000 -> raise "no 584x506 RGBA frame"
    end
  end

  defp check(nil, _, _, _), do: :ok
  defp check({file, false}, bytes, _, _), do: :ok = IO.binwrite(file, bytes)

  defp check({file, true}, bytes, trace, i) do
    unless IO.binread(file, @bytes) == bytes, do: raise("different pixels at #{trace} frame #{i}")
  end
end

ScrollFrames.run()
