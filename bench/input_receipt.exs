# Isolate send_input/2 through dispatch acknowledgement. No upload, no
# subscription, no installed frame and hence no drawing or pixel handoff.
{:ok, _} = Application.ensure_all_started(:emerge)

{:ok, renderer} =
  EmergeSkia.start(%Emerge.Config{
    output: %Emerge.Config.Headless{target: self(), size: {4, 4}},
    renderer: [api: :raster],
    assets: [otp_app: :emerge]
  })

try do
  for {name, event} <- [
        wheel: {:pointer_scroll, {{0, -3}, {1, 2}}},
        commit: {:text_commit, {:binary.copy("猫!", 16_384), [:shift, :ctrl, :alt, :meta]}}
      ] do
    for _ <- 1..32, do: :ok = EmergeSkia.send_input(renderer, event)

    samples =
      for _ <- 1..512 do
        start = System.monotonic_time(:nanosecond)
        :ok = EmergeSkia.send_input(renderer, event)
        System.monotonic_time(:nanosecond) - start
      end

    sorted = Enum.sort(samples)
    IO.puts(Enum.join([name, Enum.at(sorted, 255), Enum.at(sorted, 486), List.last(sorted)], ","))
  end
after
  :ok = EmergeSkia.stop(renderer)
end
