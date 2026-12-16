# Run with EMERGE_DRM_TEST_RENDER_NODE and EMERGE_PRIME_GPU=vulkan,opengl
# (available sync-file producers in priority order, empty when unavailable).
defmodule PrimeOutput do
  use Emerge.UI
  alias Emerge.Config

  def run do
    hardware =
      System.fetch_env!("EMERGE_PRIME_GPU")
      |> String.split(",", trim: true)
      |> Enum.map(&Map.fetch!(%{"vulkan" => :vulkan, "opengl" => :opengl}, &1))

    node = System.fetch_env!("EMERGE_DRM_TEST_RENDER_NODE")

    # Pass a qualified modifier from this node's consumer (hex, no 0x).
    tiled = if hex = System.get_env("PRIME_MODIFIER"), do: String.to_integer(hex, 16)
    unsupported = 0xFFFF_FFFF_FFFF_FFFF

    offers =
      [[0], [unsupported, 0], [unsupported]] ++ if(tiled, do: [[0, tiled], [tiled]], else: [])

    for api <- [:auto, :opengl, :vulkan], modifiers <- offers do
      expected = if api == :auto, do: List.first(hardware), else: if(api in hardware, do: api)

      selected =
        cond do
          expected == :vulkan and tiled != nil and tiled in modifiers -> tiled
          0 in modifiers -> 0
          true -> nil
        end

      config = %Config{
        output: %Config.Headless{
          target: self(),
          size: {63, 31},
          frames: %Config.PrimeFrames{device: node, modifiers: modifiers, max_in_flight: 2}
        },
        assets: [otp_app: :emerge],
        renderer: [api: api],
        diagnostics: [stats: true]
      }

      if is_nil(expected) or is_nil(selected) do
        {:error, {:error, reason}} = EmergeSkia.start(config)
        IO.inspect({api, modifiers, :refused, reason})
      else
        {:ok, r} = EmergeSkia.start(config)

        try do
          {:ok,
           %{
             rendering_api: %{requested: ^api, selected: ^expected},
             capabilities: %{gpu: true, screenshot: false}
           }} = EmergeSkia.renderer_info(r)

          tree = fn c -> el([width(fill()), height(fill()), Background.color(c)], none()) end
          {s, _} = EmergeSkia.upload_tree(r, tree.(:red))

          with_frame(fn first ->
            EmergeSkia.patch_tree(r, s, tree.(:blue))

            with_frame(fn second ->
              true = first.lease.token != second.lease.token
              true = allocation(first, selected) != allocation(second, selected)
              :ok = VideoInterop.validate(first)
            end)
          end)

          IO.inspect({api, expected, modifiers, selected, :ok})
        after
          :ok = EmergeSkia.stop(r)
        end
      end
    end
  end

  defp with_frame(f) do
    receive do
      {:emerge_skia_frame, frame} ->
        try do
          :ok = VideoInterop.validate(frame)

          %VideoInterop.Frame{
            coded_width: 63,
            coded_height: 31,
            acquire_sync: %VideoInterop.SyncFile{}
          } = frame

          f.(frame)
        after
          :ok = VideoInterop.release(frame)
        end
    after
      5000 -> raise "missing PRIME frame"
    end
  end

  defp allocation(frame, selected) do
    ^selected = frame.format.storage.modifier
    :sync_file = frame.format.acquire_sync

    %{
      objects: [%{fd: fd, size: bytes, modifier: ^selected}],
      layers: [%{fourcc: fourcc, planes: [p]}]
    } =
      frame.storage

    true = fourcc == :binary.decode_unsigned("AB24", :little)
    true = p.pitch >= 63 * 4 and bytes >= p.offset + p.pitch * 30 + 63 * 4
    {:ok, %{size: ^bytes, inode: inode}} = File.stat("/proc/self/fd/#{fd}")
    inode
  end
end

PrimeOutput.run()
