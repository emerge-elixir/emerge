# Live scroll benchmark: one wheel event outstanding, fresh session per trace.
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
    api =
      case System.get_env("API", "raster") do
        "raster" -> :raster
        "vulkan" -> :vulkan
        "opengl" -> :opengl
      end

    frames =
      if api == :raster do
        %Config.BinaryFrames{}
      else
        nil = reference

        %Config.PrimeFrames{
          device: System.fetch_env!("EMERGE_DRM_TEST_RENDER_NODE"),
          max_in_flight: 1,
          modifiers: [String.to_integer(System.get_env("PRIME_MODIFIER", "0"), 16)]
        }
      end

    config = %Config{
      output: %Config.Headless{target: self(), size: {584, 506}, frames: frames},
      renderer: %Config.Renderer{api: api, target_fps: 100_000},
      assets: [otp_app: :emerge]
    }

    # Isolate the no-reuse control from the earlier sessions. Its four
    # consecutive blocks separate a cold tail from sustained selector cost.
    jumps_only = System.get_env("SCROLL_JUMPS") == "1"
    pattern = System.get_env("EMERGE_BENCH_PORT")

    if pattern in ["abba", "baab"] and (not jumps_only or api == :raster),
      do: raise("interleaving requires GPU PRIME and SCROLL_JUMPS=1")

    traces = if jumps_only, do: [:jumps], else: [:reverse, :advance, :sweep, :jumps]
    count = if jumps_only, do: 512, else: 128

    for trace <- traces do
      {:ok, r} = EmergeSkia.start(config)

      try do
        {:ok, %{rendering_api: %{selected: ^api}}} = EmergeSkia.renderer_info(r)
        native = if api == :raster, do: r, else: r.renderer
        :ok = EmergeSkia.Native.renderer_upload(native, wire)
        check(frames, reference, frame(), trace, 0)

        # Also time consecutive release calls, including any work shifted
        # outside the event-to-receipt boundary. Release can be asynchronous.
        first = System.monotonic_time(:nanosecond)

        {samples, _} =
          Enum.map_reduce(1..count, {0, first}, fn i, {previous, released} ->
            offset = offset(trace, i)
            event = {:pointer_scroll, {{0, previous - offset}, {200, 200}}}
            start = System.monotonic_time(:nanosecond)
            :ok = EmergeSkia.send_input(native, event)
            received = frame()
            elapsed = System.monotonic_time(:nanosecond) - start
            check(frames, reference, received, trace, i)
            done = System.monotonic_time(:nanosecond)
            {{elapsed, done - released}, {offset, done}}
          end)

        unless reference do
          {ns, cycles} = Enum.unzip(samples)
          if api != :raster, do: report("cycle_#{trace}", cycles)
          report(trace, ns)

          if jumps_only do
            for {block, i} <- Enum.with_index(Enum.chunk_every(ns, 128), 1),
                do: report("block#{i}", block)

            if pattern in ["abba", "baab"] do
              # One mount (direct) then exactly one delivered frame per event.
              # Check 256 candidates and zero stores in the native report.
              arms =
                ns
                |> Enum.chunk_every(16)
                |> Enum.zip(Stream.cycle(String.codepoints(pattern)))
                |> Enum.group_by(&elem(&1, 1), &elem(&1, 0))

              report(:automatic, List.flatten(arms["a"]))
              report(:direct, List.flatten(arms["b"]))
            end
          end
        end
      after
        :ok = EmergeSkia.stop(r)
      end
    end
  end

  defp report(trace, ns) do
    n = length(ns)
    sorted = Enum.sort(ns)
    late = Enum.count(ns, &(&1 * 240 > 1_000_000_000))
    p50 = Enum.at(sorted, div(n, 2) - 1)
    p95 = Enum.at(sorted, div(n * 95 - 1, 100))
    IO.puts(Enum.join([trace, div(Enum.sum(ns), n), p50, p95, late], ","))
  end

  defp offset(:reverse, i), do: 30 + rem(i - 1, 2)
  defp offset(:advance, i), do: 3 * i
  defp offset(:sweep, i), do: 195 + 11 * (64 - abs(i - 64))
  defp offset(:jumps, i), do: 15 + 600 * rem(i, 2)

  defp frame do
    receive do
      {:emerge_skia_frame, %VideoInterop.Frame{} = f} -> f
      {:emerge_skia_log, :error, source, message} -> raise "#{source}: #{message}"
    after
      5000 -> raise "no 584x506 RGBA frame"
    end
  end

  defp check(%Config.PrimeFrames{modifiers: [modifier]}, nil, frame, _, _) do
    try do
      %{coded_width: 584, coded_height: 506, storage: %{objects: [%{modifier: ^modifier}]}} =
        frame

      ^modifier = frame.format.storage.modifier
    after
      :ok = VideoInterop.release(frame)
    end
  end

  defp check(
         %Config.BinaryFrames{},
         reference,
         %{storage: %VideoInterop.Binary{data: bytes}},
         trace,
         i
       )
       when byte_size(bytes) == @bytes do
    case reference do
      nil ->
        :ok

      {file, false} ->
        :ok = IO.binwrite(file, bytes)

      {file, true} ->
        unless IO.binread(file, @bytes) == bytes,
          do: raise("different pixels at #{trace} frame #{i}")
    end
  end
end

ScrollFrames.run()
