defmodule EmergeSkia.DrmHardwareTest do
  use ExUnit.Case, async: false
  @moduletag :drm_hardware
  @moduletag capture_log: true
  @moduletag timeout: 90_000

  defmodule Screen do
    use Emerge
    @impl Viewport
    def mount(opts), do: {:ok, %{count: 0}, Keyword.fetch!(opts, :config)}
    @impl Viewport
    def render(state),
      do:
        el(
          [Background.color(color(:slate, 800)), Font.size(48)],
          text("DRM viewport #{state.count}")
        )

    @impl Viewport
    def handle_info(:tick, state),
      do: {:noreply, Viewport.rerender(%{state | count: state.count + 1})}
  end

  test "two explicitly selected outputs keep presenting across stop, restart and owner kill" do
    card = System.fetch_env!("EMERGE_DRM_TEST_CARD")
    {:ok, outputs} = EmergeSkia.drm_outputs(drm_card: card)
    [a, b | _] = Enum.filter(outputs, &(&1.connected and &1.modes != []))

    api =
      case System.get_env("EMERGE_DRM_TEST_API", "opengl") do
        "vulkan" -> :vulkan
        "raster" -> :raster
        "opengl" -> :opengl
      end

    options = fn output ->
      mode = Enum.find(output.modes, & &1.preferred) || hd(output.modes)

      config = %Emerge.Config{
        output: %Emerge.Config.DRM{card: card, connector: output.name, mode: mode},
        renderer: [api: api, device: System.get_env("EMERGE_DRM_TEST_RENDER_NODE", card)],
        assets: [otp_app: :emerge],
        diagnostics: [stats: true],
        runtime: [startup_retries: 0, health_check_interval_ms: 50]
      }

      [config: config]
    end

    {:ok, first} = Screen.start_link(options.(a))
    {:ok, second} = Screen.start_link(options.(b))
    Process.unlink(first)
    Process.unlink(second)

    on_exit(fn ->
      for viewport <- [first, second], Process.alive?(viewport), do: GenServer.stop(viewport)
    end)

    renderer_a = Emerge.renderer(first)
    renderer_b = Emerge.renderer(second)
    assert is_reference(renderer_a)
    assert is_reference(renderer_b)
    assert eventually(fn -> frames(renderer_a) > 0 and frames(renderer_b) > 0 end)
    assert {:error, _} = EmergeSkia.start(Keyword.fetch!(options.(a), :config))

    Enum.each(1..3, fn _ ->
      old = Emerge.renderer(first)
      assert :ok = EmergeSkia.stop(old)

      assert eventually(fn ->
               current = Emerge.renderer(first)
               current != nil and current != old and frames(current) > 0
             end)

      count = frames(renderer_b)
      send(second, :tick)
      assert eventually(fn -> frames(renderer_b) > count end)
      assert Emerge.renderer(second) == renderer_b
    end)

    retained = Emerge.renderer(first)
    ref = Process.monitor(first)
    Process.exit(first, :kill)
    assert_receive {:DOWN, ^ref, :process, ^first, :killed}, 5_000

    assert eventually(fn ->
             match?({:ok, %{cleanup_complete: true}}, EmergeSkia.renderer_status(retained))
           end)

    count = frames(renderer_b)
    send(second, :tick)
    assert eventually(fn -> frames(renderer_b) > count end)

    {:ok, replacement} = Screen.start_link(options.(a))
    assert eventually(fn -> frames(Emerge.renderer(replacement)) > 0 end)
    GenServer.stop(replacement)
    GenServer.stop(second)

    assert eventually(fn ->
             match?({:ok, %{cleanup_complete: true}}, EmergeSkia.renderer_status(renderer_b))
           end)
  end

  test "resource readiness precedes the first upload and stop works without a frame" do
    card = System.fetch_env!("EMERGE_DRM_TEST_CARD")
    {:ok, outputs} = EmergeSkia.drm_outputs(drm_card: card)
    output = Enum.find(outputs, &(&1.connected and &1.modes != []))
    assert output
    mode = Enum.find(output.modes, & &1.preferred) || hd(output.modes)

    renderer_config =
      case System.get_env("EMERGE_DRM_TEST_API", "opengl") do
        "opengl" -> [api: :opengl]
        "vulkan" -> [api: :vulkan, device: System.get_env("EMERGE_DRM_TEST_RENDER_NODE", card)]
        "raster" -> [api: :raster]
      end

    config = %Emerge.Config{
      output: %Emerge.Config.DRM{card: card, connector: output.name, mode: mode},
      renderer: renderer_config,
      assets: [otp_app: :emerge],
      diagnostics: [stats: true],
      runtime: [startup_retries: 0]
    }

    for upload? <- [false, true] do
      {:ok, renderer} = EmergeSkia.start(config)

      try do
        Process.sleep(100)
        assert EmergeSkia.running?(renderer)
        assert frames(renderer) == 0

        if upload? do
          selected = Keyword.fetch!(renderer_config, :api)

          assert {:ok, %{backend: :drm, rendering_api: %{selected: ^selected}}} =
                   EmergeSkia.renderer_info(renderer)

          {state, _} = EmergeSkia.upload_tree(renderer, Emerge.UI.text("first application frame"))
          assert eventually(fn -> frames(renderer) > 0 end)
          {:ok, first} = EmergeSkia.render_to_pixels(renderer)
          assert byte_size(first) == mode.width * mode.height * 4
          EmergeSkia.patch_tree(renderer, state, Emerge.UI.text("second application frame"))

          assert eventually(fn ->
                   match?({:ok, next} when next != first, EmergeSkia.render_to_pixels(renderer))
                 end)
        end
      after
        assert :ok = EmergeSkia.stop(renderer, timeout: 5_000)
      end

      assert {:ok, %{cleanup_complete: true}} = EmergeSkia.renderer_status(renderer)
    end
  end

  defp frames(nil), do: 0

  defp frames(renderer) do
    case EmergeSkia.stats(renderer, :peek) do
      {:ok, %{frames: %{frame_count: count}}} -> count
      _ -> 0
    end
  end

  defp eventually(fun, attempts \\ 250)
  defp eventually(fun, 0), do: fun.()

  defp eventually(fun, attempts) do
    if fun.(),
      do: true,
      else:
        (
          Process.sleep(20)
          eventually(fun, attempts - 1)
        )
  end
end
