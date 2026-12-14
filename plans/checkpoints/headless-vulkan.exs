# Run with `mix run --no-compile plans/checkpoints/headless-vulkan.exs` in each
# matched build. Set EMERGE_DRM_TEST_RENDER_NODE to opt into a real export.
defmodule HeadlessVulkanProbe do
  use Emerge.UI
  alias Emerge.Config
  alias EmergeSkia.BuildConfig

  def run do
    BuildConfig.canonical_features(
      BuildConfig.compiled_backends(),
      BuildConfig.compiled_vulkan_backends(),
      BuildConfig.compiled_opengl_backends()
    )
    |> IO.inspect(label: "optional features")

    missing = "/dev/dri/emerge_missing_#{System.pid()}"
    false = File.exists?(missing)
    probe(:binary, %Config.BinaryFrames{})

    probe(:missing, %Config.PrimeFrames{device: missing})

    if node = System.get_env("EMERGE_DRM_TEST_RENDER_NODE") do
      probe(:export, %Config.PrimeFrames{device: node})
    end
  end

  defp probe(name, frames) do
    config = %Config{
      output: %Config.Headless{target: self(), size: {64, 32}, frames: frames},
      renderer: [api: :vulkan],
      assets: [otp_app: :emerge]
    }

    case EmergeSkia.start(config) do
      {:error, reason} ->
        IO.inspect(reason, label: "#{name} refused")

      {:ok, renderer} ->
        try do
          case name do
            :binary ->
              {:ok, %{rendering_api: %{selected: :vulkan}, capabilities: %{screenshot: true}}} =
                EmergeSkia.renderer_info(renderer)

              IO.puts("Vulkan binary renderer selected")

            :export ->
              assert_export(renderer, frames.device)
          end
        after
          :ok = EmergeSkia.stop(renderer)
        end
    end
  end

  defp assert_export(renderer, path) do
    {:ok, %{rendering_api: %{selected: :vulkan}, vulkan_device: %{drm_node: %{path: ^path}}}} =
      EmergeSkia.renderer_info(renderer)

    EmergeSkia.upload_tree(
      renderer,
      el([width(fill()), height(fill()), Background.color(:red)], none())
    )

    receive do
      {:emerge_skia_frame, %VideoInterop.Frame{acquire_sync: %VideoInterop.SyncFile{}} = frame} ->
        :ok = VideoInterop.validate(frame)
        :ok = VideoInterop.release(frame)
        IO.puts("validated and released sync-file PRIME frame from #{path}")
    after
      5000 -> raise "no frame"
    end
  end
end

HeadlessVulkanProbe.run()
