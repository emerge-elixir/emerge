defmodule EmergeSkia.DrmRendererAdmissionTest do
  use ExUnit.Case, async: true

  # Deliberately never default to /dev/dri/card0, even on a developer machine.
  @missing "/does/not/exist/emerge-retained-kms"
  test "DRM renderer admission is distinct from opening the KMS output" do
    refute File.exists?(@missing)

    for opts <- [
          [api: :auto],
          [api: :raster],
          [api: :opengl],
          [api: :vulkan, device: "/dev/dri/renderD128"],
          [api: :raster, raster_present: :gpu_upload]
        ] do
      config = %Emerge.Config{
        assets: [otp_app: :emerge],
        output: %Emerge.Config.DRM{card: @missing},
        renderer:
          Keyword.merge(opts,
            unsupported_features: :warn_and_skip,
            workspace_limit_bytes: 64_000_000
          ),
        runtime: [startup_retries: 0]
      }

      assert {:error, {:error, reason}} = EmergeSkia.start(config)

      expected =
        cond do
          :drm not in EmergeSkia.BuildConfig.compiled_backends() ->
            "DRM backend is not compiled"

          opts[:api] == :vulkan and :drm not in EmergeSkia.BuildConfig.compiled_vulkan_backends() ->
            "Vulkan rendering support is not available"

          (opts[:api] == :opengl or opts[:raster_present] == :gpu_upload) and
              :drm not in EmergeSkia.BuildConfig.compiled_opengl_backends() ->
            "OpenGL DRM rendering support is not available"

          true ->
            @missing
        end

      assert reason =~ expected

      if opts[:api] != :auto do
        # Power policy accepts the explicit API, but the presenter must not
        # silently ignore an unsupported request and proceed to KMS discovery.
        off = %{config | output: %{config.output | display: :off}}
        assert {:error, {:error, power_reason}} = EmergeSkia.start(off)

        if expected == @missing do
          assert power_reason ==
                   "DRM power, brightness and touch wake are not supported by the retained presenter"
        else
          assert power_reason =~ expected
        end
      end
    end
  end

  test "auto and Metal cannot request DRM power even before build and device checks" do
    for api <- [:auto, :metal] do
      config = %Emerge.Config{
        assets: [otp_app: :emerge],
        output: %Emerge.Config.DRM{card: @missing, display: :off},
        renderer: [api: api]
      }

      assert_raise ArgumentError,
                   ~r/requires an explicit OpenGL, Vulkan or raster renderer/,
                   fn ->
                     EmergeSkia.start(config)
                   end
    end
  end
end
