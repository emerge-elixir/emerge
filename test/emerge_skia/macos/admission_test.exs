defmodule EmergeSkia.Macos.AdmissionTest do
  use ExUnit.Case, async: false

  alias Emerge.Config
  alias EmergeSkia.Macos.{Host, Protocol}

  @socket "EMERGE_SKIA_MACOS_HOST_SOCKET"

  @tag :linux_only
  @tag :tmp_dir
  test "only macOS APIs reach the host", %{tmp_dir: dir} do
    refute Process.whereis(Host)
    # Keep the Unix socket path below the kernel limit in deep checkouts.
    path = Path.join(Path.relative_to_cwd(dir), "host.sock")
    previous = System.get_env(@socket)
    System.put_env(@socket, path)

    on_exit(fn ->
      if previous, do: System.put_env(@socket, previous), else: System.delete_env(@socket)
    end)

    {:ok, listener} =
      :gen_tcp.listen(0, [
        :binary,
        ifaddr: {:local, String.to_charlist(path)},
        active: false,
        packet: 4
      ])

    peer = Task.async(fn -> serve(listener) end)

    reject_incompatible()
    refute Process.whereis(Host)

    try do
      for api <- [:auto, :metal, :raster] do
        # A refusal from the socket peer, not the local API validator.
        assert {:error, "received #{api}"} == start(api: api)
        reject_incompatible()
      end
    after
      Host.shutdown()
    end

    assert :closed == Task.await(peer)
  end

  defp start(renderer) do
    EmergeSkia.start(%Config{
      assets: [otp_app: :emerge],
      output: %Config.Window{backend: :macos, title: "probe", size: {32, 16}},
      renderer: renderer
    })
  end

  defp reject_incompatible do
    for api <- [:opengl, :vulkan] do
      assert_raise ArgumentError,
                   "rendering_api: #{inspect(api)} is not supported with backend: :macos",
                   fn -> start(api: api) end
    end

    for api <- [:auto, :raster], mode <- [:cpu, :gpu_upload] do
      assert_raise ArgumentError,
                   "rendering_api raster present options are only supported with backend: :wayland or :drm",
                   fn -> start(api: api, raster_present: mode) end
    end
  end

  defp serve(listener) do
    {:ok, socket} = :gen_tcp.accept(listener, 5_000)
    init = Protocol.encode_init_payload()
    {:ok, <<1, 0::112, ^init::binary>>} = :gen_tcp.recv(socket, 0, 5_000)

    :ok =
      :gen_tcp.send(socket, Protocol.encode_frame(2, 0, 0, 0, <<init::binary, 123::64, 456::32>>))

    for {api, tag} <- [auto: 0, metal: 1, raster: 2] do
      {:ok, frame} = :gen_tcp.recv(socket, 0, 5_000)

      {:ok, %{frame_type: 3, request_id: id, session_id: 0, tag: 0x10, payload: payload}} =
        Protocol.decode_frame(frame)

      assert id == tag + 1
      # Window flags, line size, diagnostics and the fixed cache settings precede the API.
      assert <<5::32, "probe", 32::32, 16::32, _::binary-size(52), ^tag, _::binary>> = payload
      :ok = :gen_tcp.send(socket, Protocol.encode_frame(6, id, 0, 0x10, "received #{api}"))
    end

    {:error, :closed} = :gen_tcp.recv(socket, 0, 5_000)
    :closed
  end
end
