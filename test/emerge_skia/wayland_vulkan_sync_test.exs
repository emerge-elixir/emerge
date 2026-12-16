defmodule EmergeSkia.WaylandVulkanSyncTest do
  use ExUnit.Case, async: false
  use Emerge.UI

  alias Emerge.Config
  @moduletag :wayland_hardware

  test "an invalid explicit Vulkan node cannot fall back to the compositor GPU or shm" do
    missing = "/dev/dri/emerge-missing-#{System.pid()}"
    refute File.exists?(missing)

    for path <- [missing, "/dev/null", __ENV__.file] do
      case EmergeSkia.start(config(path)) do
        {:error, {:error, reason}} ->
          assert reason =~ path

        {:ok, renderer} ->
          EmergeSkia.stop(renderer)
          flunk("ignored explicit Vulkan device #{path}")
      end
    end
  end

  if node = System.get_env("EMERGE_DRM_TEST_RENDER_NODE") do
    @node node
    @tag :tmp_dir
    test "explicit Vulkan node aliases preserve the selected path and support capture", %{
      tmp_dir: dir
    } do
      path = Path.join(dir, "chosen-gpu")
      File.ln_s!(@node, path)
      renderer = start_renderer(path)

      assert {:ok,
              %{
                vulkan_device: %{
                  drm_node: %{path: ^path, match_field: :render, major: major, minor: minor}
                }
              }} = EmergeSkia.renderer_info(renderer)

      assert File.read_link!("/sys/dev/char/#{major}:#{minor}") |> Path.basename() ==
               Path.basename(@node)

      update_color(renderer, nil, {255, 0, 0})
      await_color(renderer, <<255, 0, 0>>, System.monotonic_time(:millisecond) + 5000)
    end
  end

  test "Vulkan reuses swapchain images without capture or CPU readback" do
    renderer = start_renderer()
    state = render_burst(renderer)

    # Stop with new work outstanding, not after a synchronous screenshot has drained the GPU.
    update_color(renderer, state, {0, 0, 255})
    stop = Task.async(fn -> EmergeSkia.stop(renderer) end)
    assert :ok = Task.await(stop, 750)
  end

  test "Vulkan capture's second flush preserves the one-shot acquisition dependency" do
    renderer = start_renderer()

    for _ <- 1..4,
        {rgb, expected} <- [{{255, 0, 0}, <<255, 0, 0>>}, {{0, 255, 0}, <<0, 255, 0>>}],
        reduce: nil do
      state ->
        state = update_color(renderer, state, rgb)
        await_color(renderer, expected, System.monotonic_time(:millisecond) + 5_000)
        state
    end
  end

  defp config(path) do
    Config.Normalize.config!(%Config{
      output: %Config.Window{
        backend: :wayland,
        title: "Emerge Vulkan sync test",
        size: {64, 64}
      },
      renderer: [api: :vulkan, device: path],
      diagnostics: [stats: true],
      assets: [otp_app: :emerge]
    })
  end

  defp start_renderer(path \\ nil) do
    assert {:ok, renderer} = EmergeSkia.start(config(path))
    on_exit(fn -> EmergeSkia.stop(renderer) end)

    assert {:ok,
            %{
              backend: :wayland,
              rendering_api: %{requested: :vulkan, selected: :vulkan},
              capabilities: %{gpu: true, screenshot: true} = caps,
              vulkan_device: %{software: false} = device
            }} = EmergeSkia.renderer_info(renderer)

    assert is_binary(device.physical_device_name) and device.physical_device_name != ""

    for value <- [device.driver_name, device.driver_id], value != nil do
      assert is_binary(value) and value != ""
    end

    # Compositor feedback is optional. When present it names a device by
    # major/minor, not necessarily a /dev symlink visible to this process.
    if node = device.drm_node do
      assert node.match_field in [:primary, :render]
      assert is_integer(node.major) and node.major >= 0
      assert is_integer(node.minor) and node.minor >= 0
      assert Path.type(node.path) == :absolute
    end

    # Wayland has no staged fallback. Qualification can yield an empty set.
    assert caps.prime_video == (caps.prime_video_formats != [])
    assert "ABGR8888" in caps.prime_video_formats == (caps.prime_abgr8888_modifiers != [])
    assert Enum.all?(caps.prime_abgr8888_modifiers, &(&1 in 0..0xFFFF_FFFF_FFFF_FFFF))
    assert Enum.sort(caps.direct_gpu_video_formats) == Enum.sort(caps.prime_video_formats)

    IO.puts(
      "Wayland Vulkan hardware and inputs: #{inspect({device, caps.direct_gpu_video_formats, caps.prime_abgr8888_modifiers})}"
    )

    renderer
  end

  defp render_burst(renderer) do
    # Wait only for successful submissions, never read pixels during the burst.
    Enum.reduce(1..48, nil, fn value, state ->
      before = frame_count(renderer)
      state = update_color(renderer, state, {value, 255 - value, 0})
      await_frame(renderer, before, System.monotonic_time(:millisecond) + 5_000)
      state
    end)
  end

  defp await_frame(renderer, before, deadline) do
    if frame_count(renderer) <= before do
      assert System.monotonic_time(:millisecond) < deadline, "Vulkan presentation stalled"
      Process.sleep(5)
      await_frame(renderer, before, deadline)
    end
  end

  defp frame_count(renderer) do
    assert {:ok, snapshot} = EmergeSkia.stats(renderer)
    snapshot.frames.frame_count
  end

  defp update_color(renderer, state, {r, g, b}) do
    tree =
      el(
        [width(fill()), height(px(64)), Background.color(Emerge.UI.Color.color_rgb(r, g, b))],
        none()
      )

    {state, _} =
      if state,
        do: EmergeSkia.patch_tree(renderer, state, tree),
        else: EmergeSkia.upload_tree(renderer, tree)

    state
  end

  defp await_color(renderer, expected, deadline) do
    remaining = deadline - System.monotonic_time(:millisecond)
    assert remaining > 0, "timed out waiting for Vulkan capture"

    case EmergeSkia.render_to_pixels(renderer,
           region: {0, 0, 1, 1},
           pixel_format: :rgb888,
           timeout: remaining
         ) do
      {:ok, ^expected} ->
        :ok

      {:ok, _other} ->
        Process.sleep(10)
        await_color(renderer, expected, deadline)

      {:error, "no presented frame is available yet"} ->
        Process.sleep(10)
        await_color(renderer, expected, deadline)

      other ->
        flunk("Vulkan capture failed: #{inspect(other)}")
    end
  end
end
