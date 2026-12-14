defmodule EmergeSkia.HeadlessPrimeSessionTest do
  use ExUnit.Case, async: false

  alias EmergeSkia.{Assets, HeadlessPrimeSession, Options}

  @tag :linux_only
  test "only compiled GPU producers reach PRIME device selection" do
    missing = "/dev/dri/emerge_missing_#{System.pid()}"
    refute File.exists?(missing)

    output = %Emerge.Config.Headless{
      target: self(),
      size: {4, 4},
      frames: %Emerge.Config.PrimeFrames{device: missing}
    }

    for api <- [:auto, :opengl, :vulkan] do
      config = %Emerge.Config{output: output, renderer: [api: api], assets: [otp_app: :emerge]}
      assert {:error, {:error, reason}} = EmergeSkia.start(config)

      cond do
        api in [:auto, :vulkan] and
            not Enum.empty?(EmergeSkia.BuildConfig.compiled_vulkan_backends()) ->
          assert reason =~ "failed to open headless Vulkan DRM node #{missing}"

        api in [:auto, :opengl] and
            not Enum.empty?(EmergeSkia.BuildConfig.compiled_opengl_backends()) ->
          assert reason =~ "failed to open headless OpenGL DRM node #{missing}"

        true ->
          assert reason == "headless PRIME output has no compiled producer for #{api}"
      end
    end
  end

  # A CPU-only source profile omits PRIME dispatcher NIFs, even on Linux.
  if Enum.empty?(EmergeSkia.BuildConfig.compiled_opengl_backends()) and
       Enum.empty?(EmergeSkia.BuildConfig.compiled_vulkan_backends()) do
    @tag skip: "CPU-only profile has no PRIME dispatcher NIF"
  end

  # PRIME dispatcher NIFs are unavailable on macOS, even with a raster renderer.
  @tag :linux_only
  test "startup returns a shared completion flag and stop proves cleanup even after exit" do
    session = start_session()
    monitor = Process.monitor(session.pid)

    assert is_reference(session.completion)
    assert :atomics.get(session.completion, 1) == 0
    assert HeadlessPrimeSession.running?(session)
    assert {:ok, %{cleanup_complete: false}} = HeadlessPrimeSession.status(session)
    assert {:ok, ^session} = GenServer.call(session.pid, :renderer)

    assert :ok = HeadlessPrimeSession.stop(session)
    assert_receive {:DOWN, ^monitor, :process, _pid, :normal}
    assert :atomics.get(session.completion, 1) == 1

    assert {:ok, %{state: :stopped, cleanup_complete: true}} =
             HeadlessPrimeSession.status(session)

    assert :ok = HeadlessPrimeSession.stop(session)
    refute HeadlessPrimeSession.running?(session)
  end

  test "a dead session without proven completion never reports successful cleanup" do
    pid = spawn(fn -> :ok end)
    monitor = Process.monitor(pid)
    assert_receive {:DOWN, ^monitor, :process, ^pid, _reason}
    completion = :atomics.new(1, signed: false)
    session = %HeadlessPrimeSession{pid: pid, renderer: make_ref(), completion: completion}

    assert {:error, :cleanup_unproven} = HeadlessPrimeSession.stop(session)
    :atomics.put(completion, 1, 2)
    assert {:error, :cleanup_unproven} = HeadlessPrimeSession.stop(session)
  end

  defp start_session do
    # Exercise the real relay initialization/dispatcher/LeaseOwner lifecycle with
    # a raster renderer: no frames are issued and CI needs no DMA-BUF hardware.
    opts =
      Options.build_start_native_opts!(
        backend: :headless,
        rendering_api: :raster,
        width: 2,
        height: 2,
        headless: [target: self(), mode: :binary]
      )
      |> Map.merge(
        Assets.native_start_asset_config(Assets.normalize_asset_config!(otp_app: :emerge))
      )
      |> Map.put(:drm_cursor, [])

    assert {:ok, session} = HeadlessPrimeSession.start(opts)
    on_exit(fn -> HeadlessPrimeSession.stop(session) end)
    session
  end
end
