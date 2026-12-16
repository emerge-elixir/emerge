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

  test "a native frame arriving during final release waits for lease retirement" do
    alias VideoInterop.{DMABuf, LeaseOwner}
    target = self()
    first = make_ref()
    second = make_ref()

    release = fn token ->
      send(target, {:credit_returned, token, self()})

      receive do
        :finish_release -> :ok
      after
        5_000 -> {:error, :stalled}
      end
    end

    {:ok, owner} = LeaseOwner.start_link(max_active: 1, release: release, notify: target)
    {:ok, old} = LeaseOwner.issue(owner, first)
    :ok = VideoInterop.release(old)
    assert_receive {:credit_returned, ^first, executor}, 1_000
    assert %{active_leases: 1, active_holders: 0} = LeaseOwner.stats(owner)

    state = %{
      mode: :open,
      destination: {:external, target},
      frame_message: "emerge_skia_frame",
      lease_owner: owner,
      awaiting_retirement: nil
    }

    descriptor = %DMABuf.Descriptor{
      objects: [%DMABuf.Object{fd: 0, size: 4096, modifier: 0}],
      layers: []
    }

    frame = [
      {"width", 2},
      {"height", 2},
      {"sequence", 2},
      {"descriptor", descriptor},
      {"acquire_sync", :implicit},
      {"backend_token", second}
    ]

    assert {:noreply, waiting} =
             HeadlessPrimeSession.handle_info({"emerge_skia_internal_prime_frame", frame}, state)

    assert waiting.awaiting_retirement == frame
    refute_received {:emerge_skia_frame, _}
    assert %{active_leases: 1, active_holders: 0} = LeaseOwner.stats(owner)
    unrelated = {:video_interop_lease_released, self(), make_ref(), nil, %{}}
    assert {:noreply, ^waiting} = HeadlessPrimeSession.handle_info(unrelated, waiting)

    send(executor, :finish_release)
    assert_receive {:video_interop_lease_released, ^owner, _, _, _} = retired, 1_000
    assert {:noreply, ^state} = HeadlessPrimeSession.handle_info(retired, waiting)
    assert_receive {:emerge_skia_frame, %VideoInterop.Frame{storage: ^descriptor} = delivered}
    assert {:noreply, ^state} = HeadlessPrimeSession.handle_info(retired, state)
    refute_received {:emerge_skia_frame, _}
    assert %{active_leases: 1, active_holders: 1} = LeaseOwner.stats(owner)
    :ok = VideoInterop.release(delivered)
    assert_receive {:credit_returned, ^second, ^executor}, 1_000
    send(executor, :finish_release)
    assert_receive {:video_interop_lease_released, ^owner, _, %{sequence: 2}, _}, 1_000
    assert :ok = LeaseOwner.close(owner)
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
