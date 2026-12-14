# Run from a matched project with EMERGE_BINARY_GPU=vulkan,opengl (available in priority order).
defmodule BinaryOutput do
  use Emerge.UI
  alias Emerge.Config

  def run do
    hardware =
      System.fetch_env!("EMERGE_BINARY_GPU")
      |> String.split(",", trim: true)
      |> Enum.map(fn name -> Map.fetch!(%{"opengl" => :opengl, "vulkan" => :vulkan}, name) end)

    for format <- [:rgba8888, :bgra8888, :rgb888, :gray8, :gray2, :bw1] do
      reference = draw(:raster, :raster, format)

      for api <- [:auto | hardware] do
        expected = if api == :auto, do: List.first(hardware, :raster), else: api
        ^reference = draw(api, expected, format)
      end

      IO.inspect({format, hardware, :ok})
    end
  end

  defp draw(api, expected, format) do
    {:ok, r} =
      EmergeSkia.start(%Config{
        output: %Config.Headless{
          target: self(),
          size: {13, 9},
          frames: %Config.BinaryFrames{pixel_format: format}
        },
        renderer: [api: api],
        assets: [otp_app: :emerge],
        diagnostics: [stats: true]
      })

    try do
      {:ok,
       %{
         rendering_api: %{requested: ^api, selected: ^expected},
         capabilities: %{gpu: gpu, screenshot: true}
       }} = EmergeSkia.renderer_info(r)

      true = gpu == (expected != :raster)

      {frames, _} =
        Enum.map_reduce([:red, :blue, :white, :black], nil, fn color, state ->
          tree =
            column([width(fill()), height(fill())], [
              el([width(fill()), height(px(3)), Background.color(color)], none()),
              el([width(px(7)), height(fill()), Background.color(:white)], none())
            ])

          {state, _} =
            if state,
              do: EmergeSkia.patch_tree(r, state, tree),
              else: EmergeSkia.upload_tree(r, tree)

          receive do
            {:emerge_skia_frame,
             %VideoInterop.Frame{storage: %VideoInterop.Binary{data: data}} = frame} ->
              :ok = VideoInterop.validate(frame)
              {:ok, pixels} = EmergeSkia.render_to_pixels(r)
              {:ok, <<137, "PNG", _::binary>>} = EmergeSkia.render_to_png(r)
              {{data, pixels}, state}
          after
            5000 -> raise "binary output stalled for #{api}"
          end
        end)

      true = length(Enum.uniq(frames)) >= 3
      frames
    after
      :ok = EmergeSkia.stop(r)
    end
  end
end

BinaryOutput.run()
