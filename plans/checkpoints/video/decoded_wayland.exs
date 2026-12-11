# Run from emerge_demo with a matched NIF, a private GPU-capable Wayland
# compositor, and EMERGE_DRM_TEST_RENDER_NODE pointing to its VAAPI GPU:
# EMERGE_TEST_GL=1 selects OpenGL; EMERGE_VIDEO_REFERENCE=1 checks against FFmpeg VAAPI.
# MIX_ENV=test mix run ../emerge/plans/checkpoints/video/decoded_wayland.exs
# This does not open a KMS device or change the demo's production pipeline.
Code.require_file("decoder_reference.exs", __DIR__)

defmodule DecodedWayland do
  use Emerge.UI
  import Membrane.ChildrenSpec

  def submit(frame, :test, renderer, pid) do
    result = EmergeSkia.submit_video_frame(renderer, :test, frame)

    if match?({:error, {:caller_owned, _}}, result), do: VideoInterop.release(frame)
    send(pid, {:submit, result, hd(frame.storage.objects).modifier})
    result
  end

  def run do
    api = if System.get_env("EMERGE_TEST_GL") == "1", do: :opengl, else: :vulkan
    node = System.fetch_env!("EMERGE_DRM_TEST_RENDER_NODE")

    {:ok, renderer} =
      EmergeSkia.start(%Emerge.Config{
        output: %Emerge.Config.Window{backend: :wayland, size: {480, 270}},
        renderer: [api: api],
        assets: [otp_app: :emerge_demo]
      })

    try do
      {:ok,
       %{rendering_api: %{selected: ^api}, capabilities: %{direct_gpu_video_formats: formats}}} =
        EmergeSkia.renderer_info(renderer)

      true = "NV12" in formats

      EmergeSkia.upload_tree(
        renderer,
        video([width(px(480)), height(px(270)), Background.color(:blue)], :test)
      )

      true =
        Enum.any?(1..120, fn _ ->
          Process.sleep(16)
          EmergeSkia.render_to_pixels(renderer, region: {0, 0, 1, 1}) == {:ok, <<0, 0, 255, 255>>}
        end)

      for {type, parser, codec, path} <- [
            {Membrane.H265, Membrane.H265.Parser, Membrane.H265.Decoder,
             EmergeDemo.VideoPipeline.h265_source_path()},
            {Membrane.H264, Membrane.H264.Parser, Membrane.H264.Decoder,
             EmergeDemo.VideoPipeline.h264_source_path()}
          ] do
        spec =
          child(:file, %Membrane.File.Source{location: path, content_format: type})
          |> child(
            :parser,
            struct!(parser,
              output_alignment: :au,
              output_stream_structure: :annexb,
              generate_best_effort_timestamps: %{framerate: {24, 1}}
            )
          )
          |> child(:realtimer, Membrane.Realtimer)
          |> child(
            :decoder,
            struct!(codec, output: :dmabuf, decoder: :vaapi, hw_device: node, max_in_flight: 4)
          )
          |> child(:sink, %Membrane.VideoInterop.Sink{
            target: :test,
            submit: {__MODULE__, :submit, [renderer, self()]}
          })

        {:ok, _, pipeline} = Membrane.Testing.Pipeline.start_link(spec: spec)

        try do
          samples =
            for _ <- 1..177 do
              receive do
                {:submit, :ok, modifier} ->
                  {:ok, b} = EmergeSkia.render_to_pixels(renderer, region: {40, 20, 240, 150})
                  {modifier, :erlang.phash2(b)}

                {:submit, err, _} ->
                  raise inspect(err)
              after
                5000 -> raise "no decoded frame"
              end
            end

          true = samples |> Enum.uniq() |> length() > 2

          if reference = DecoderReference.load(path, node),
            do: DecoderReference.check(renderer, reference)

          IO.puts(
            "#{inspect(type)}: 177 submissions, changing captures, modifiers #{inspect(Enum.uniq_by(samples, &elem(&1, 0)) |> Enum.map(&elem(&1, 0)))}"
          )
        after
          Membrane.Testing.Pipeline.terminate(pipeline)
        end
      end
    after
      EmergeSkia.stop(renderer)
    end
  end
end

DecodedWayland.run()
