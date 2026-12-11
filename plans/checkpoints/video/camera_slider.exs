# MIX_ENV=test mix run plans/checkpoints/video/camera_slider.exs
# Binary headless only. The checked-in v10 phase has a rotated root, an
# authored video size hint and a shutter slider (id 48); no camera is opened.
alias EmergeSkia.Native

{:ok, renderer} =
  EmergeSkia.start(%Emerge.Config{
    output: %Emerge.Config.Headless{target: self(), size: {1440, 2560}},
    diagnostics: %Emerge.Config.Diagnostics{stats: true},
    renderer: [api: :raster],
    assets: [otp_app: :emerge]
  })

frame = fn ->
  receive do
    {:emerge_skia_frame, %VideoInterop.Frame{storage: %{data: pixels}}} -> pixels
  after
    5_000 -> raise "no output"
  end
end

change = fn ->
  receive do
    {:emerge_skia_event, {<<48::64>>, :change, value}} -> value
  after
    2_000 -> raise "shutter did not respond"
  end
end

try do
  bin =
    File.read!(
      Path.expand("../../../bench/external_fixtures/camera_active_slider/phase_0.emrg", __DIR__)
    )

  :ok = Native.renderer_upload(renderer, bin)
  frame.()
  :ok = EmergeSkia.set_input_target(renderer, self())
  :ok = EmergeSkia.send_input(renderer, {:pointer_button, {:left, :press, [], {395.0, 500.0}}})
  11.9 = change.()
  frame.()
  {:ok, initial} = EmergeSkia.stats(renderer, :peek)

  for color <- [<<255, 0, 0>>, <<0, 255, 0>>, <<0, 0, 255>>] do
    input =
      VideoInterop.Frame.binary(:binary.copy(color, 1280 * 720),
        width: 1280,
        height: 720,
        pixel_format: :rgb888
      )

    {:ok, :transferred} =
      Native.video_frame_submit(renderer, "camera-active-slider-benchmark", input)

    expected = color <> <<255>>
    # Inspect uncovered video at center, not just a successful submission.
    ^expected = binary_part(frame.(), 4 * (1280 * 1440 + 720), 4)
  end

  {:ok, after_feed} = EmergeSkia.stats(renderer, :peek)
  true = initial.timings.layout.count == after_feed.timings.layout.count
  :ok = EmergeSkia.send_input(renderer, {:pointer_move, {395.0, 590.0}})
  true = abs(change.() - 14.2) < 0.001
  :ok = EmergeSkia.send_input(renderer, {:pointer_button, {:left, :release, [], {395.0, 590.0}}})
  IO.puts("Camera shutter stayed captured across three 720p binary frames; no additional layout")
after
  EmergeSkia.stop(renderer)
end
