# Invoked by the opt-in Rust test private_wayland_dmabuf_session. The fd
# belongs to this process; there is no KMS lease or headless PRIME output.
defmodule BorrowedWayland do
  use Emerge.UI
  alias VideoInterop.{Colorimetry, DMABuf, Format, Frame, Lease, Rect}
  alias VideoInterop.DMABuf.{Descriptor, FourCC, Layer, Object, Plane}

  def run([fd, bytes, pitch, y, uv]) do
    {:ok, r} =
      EmergeSkia.start(%Emerge.Config{
        output: %Emerge.Config.Window{backend: :wayland, size: {80, 60}},
        renderer: [api: :opengl],
        diagnostics: [stats: true],
        assets: [otp_app: :emerge]
      })

    try do
      {:ok, %{capabilities: %{prime_video: true, direct_gpu_video_formats: formats}}} =
        EmergeSkia.renderer_info(r)

      true = "NV12" in formats
      fourcc = FourCC.from_string!("NV12")

      frame = %Frame{
        coded_width: 4,
        coded_height: 4,
        visible_rect: %Rect{x: 1, y: 2, width: 2, height: 1},
        format: %Format{
          width: 4,
          height: 4,
          framerate: nil,
          storage: %DMABuf.Format{fourcc: fourcc},
          colorimetry: %Colorimetry{
            primaries: :bt709,
            transfer: :bt709,
            matrix: :bt709,
            range: :limited,
            chroma_location: :center
          }
        },
        storage: %Descriptor{
          objects: [%Object{fd: fd, size: bytes, modifier: 0}],
          layers: [
            %Layer{
              fourcc: fourcc,
              planes: Enum.map([y, uv], &%Plane{object_index: 0, offset: &1, pitch: pitch})
            }
          ]
        },
        lease: Lease.new(self(), :first)
      }

      :ok = VideoInterop.validate(frame)
      feed = video([width(px(2)), height(px(1)), Background.color(:blue)], :preview)

      wrap = fn kids ->
        column([width(fill()), height(fill()), Background.color(:black)], kids)
      end

      {state, _} = EmergeSkia.upload_tree(r, wrap.([feed]))
      blue = <<0, 0, 255, 255, 0, 0, 255, 255>>
      await(r, blue)
      :ok = EmergeSkia.submit_video_frame(r, :preview, frame)
      released(frame.lease)

      {:ok,
       %{
         counters: %{
           video: %{
             retained: %{direct_gpu_imports: 1, direct_gpu_draws: d, dmabuf_snapshot: %{count: 0}}
           }
         }
       }} = EmergeSkia.stats(r, :peek)

      true = d >= 1
      expected = <<255, 2, 0, 255, 255, 255, 255, 255>>
      await(r, expected)

      bad = %{
        frame
        | lease: Lease.new(self(), :rejected),
          visible_rect: %Rect{x: 4, y: 0, width: 2, height: 1}
      }

      {:error, {:caller_owned, _}} = EmergeSkia.submit_video_frame(r, :preview, bad)

      receive do
        {:video_interop_release, :rejected, _} -> raise "double ownership"
      after
        0 -> :ok
      end

      :ok = Lease.release(bad.lease)
      released(bad.lease)
      await(r, expected)
      {state, _} = EmergeSkia.patch_tree(r, state, wrap.([]))
      await(r, <<0, 0, 0, 255, 0, 0, 0, 255>>)
      hidden = %{frame | lease: Lease.new(self(), :hidden)}
      :ok = EmergeSkia.submit_video_frame(r, :preview, hidden)
      released(hidden.lease)
      EmergeSkia.patch_tree(r, state, wrap.([feed]))
      await(r, blue)
      IO.puts("Wayland EGL: imported NV12 crop, capture, lease release and empty remount passed")
    after
      EmergeSkia.stop(r)
    end
  end

  defp released(%Lease{token: token, holder: holder}) do
    receive do
      {:video_interop_release, ^token, ^holder} -> :ok
    after
      1000 -> raise "missing lease release"
    end

    receive do
      {:video_interop_release, ^token, ^holder} -> raise "duplicate lease release"
    after
      0 -> :ok
    end
  end

  defp await(r, want, n \\ 100) do
    case EmergeSkia.render_to_pixels(r, region: {0, 0, 2, 1}) do
      {:ok, ^want} ->
        :ok

      _ when n > 0 ->
        Process.sleep(15)
        await(r, want, n - 1)

      other ->
        raise "expected #{inspect(want)}, got #{inspect(other)}"
    end
  end
end

BorrowedWayland.run(Enum.map(System.argv(), &String.to_integer/1))
