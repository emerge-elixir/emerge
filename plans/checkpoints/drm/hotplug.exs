# Manual, destructive to the selected display. Never guess a card or connector.
defmodule HotplugCheck do
  use Emerge.UI

  def run([card, connector, api | args]) do
    renderer =
      case {api, args} do
        {"raster", []} -> [api: :raster]
        {"upload", []} -> [api: :raster, raster_present: :gpu_upload]
        {"opengl", []} -> [api: :opengl]
        {"vulkan", [node]} -> [api: :vulkan, device: node]
      end

    IO.puts("This test takes over #{card} #{connector}. Use only an authorized spare display.")
    "yes" = IO.gets("Type yes to continue: ") |> String.trim()
    {:ok, outputs} = EmergeSkia.drm_outputs(drm_card: card)
    %{modes: [first | _] = modes} = Enum.find(outputs, &(&1.name == connector && &1.connected))
    mode = Enum.find(modes, & &1.preferred) || first

    {:ok, r} =
      EmergeSkia.start(%Emerge.Config{
        assets: [otp_app: :emerge],
        renderer: renderer,
        output: %Emerge.Config.DRM{
          card: card,
          connector: connector,
          mode: mode,
          hotplug_interval_ms: 100
        }
      })

    try do
      tree = fn color -> el([width(fill()), height(fill()), Background.color(color)], none()) end

      sample = fn ->
        EmergeSkia.render_to_pixels(r, region: {div(mode.width, 2), div(mode.height, 2), 1, 1})
      end

      red = {:ok, <<255, 0, 0, 255>>}
      blue = {:ok, <<0, 0, 255, 255>>}
      {state, _} = EmergeSkia.upload_tree(r, tree.(Emerge.UI.Color.color_rgb(255, 0, 0)))
      await(fn -> sample.() == red end, "first red frame")

      unplug = fn ->
        IO.puts("Unplug #{connector} now.")

        await(
          fn ->
            EmergeSkia.running?(r) && sample.() == {:error, "no presented frame is available yet"}
          end,
          "suspend"
        )
      end

      reconnect = fn color ->
        IO.puts("Reconnect the same monitor to #{connector} now.")
        await(fn -> sample.() == color end, "replayed scene on original renderer")
      end

      # No edit to wake a stalled renderer.
      unplug.()
      reconnect.(red)
      unplug.()
      EmergeSkia.patch_tree(r, state, tree.(Emerge.UI.Color.color_rgb(0, 0, 255)))
      reconnect.(blue)
      # Stop while absent, without waiting for another probe or a display.
      unplug.()
    after
      :ok = EmergeSkia.stop(r, timeout: 5000)
    end

    {:ok, %{cleanup_complete: true}} = EmergeSkia.renderer_status(r)

    IO.puts(
      "Passed static replay, disconnected edit and stop while absent. Reconnect the monitor."
    )
  end

  defp await(test, label, tries \\ 300)
  defp await(_, label, 0), do: raise("timed out: #{label}")

  defp await(test, label, tries) do
    unless test.() do
      Process.sleep(100)
      await(test, label, tries - 1)
    end
  end
end

HotplugCheck.run(System.argv())
