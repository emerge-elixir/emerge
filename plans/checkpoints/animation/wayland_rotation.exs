# Private scale-1 fullscreen compositor only; not a screenshot of the desktop.
# MIX_ENV=test mix run plans/checkpoints/animation/wayland_rotation.exs vulkan

defmodule WaylandRotation do
  use Emerge.UI

  def run(api) do
    {:ok, r} =
      EmergeSkia.start(%Emerge.Config{
        output: %Emerge.Config.Window{backend: :wayland, size: {1280, 720}},
        renderer: [api: api],
        assets: [otp_app: :emerge]
      })

    try do
      {:ok, %{rendering_api: %{selected: ^api}}} = EmergeSkia.renderer_info(r)
      {state, _} = EmergeSkia.upload_tree(r, scene(rotate(0)))
      await(&(&1 == 80))

      EmergeSkia.patch_tree(
        r,
        state,
        scene(Animation.animate([[rotate(0)], [rotate(90)]], 1000, :linear))
      )

      middle = await(&(&1 in 30..70))
      await(&(&1 == 24))
      IO.puts("#{api}: compositor marker x=80 → #{middle} → 24")
    after
      EmergeSkia.stop(r)
    end
  end

  defp scene(turn),
    do:
      row([width(fill()), height(fill()), Background.color(:white)], [
        el([width(px(80)), height(px(24)), Background.color(:red), turn], none()),
        el([width(px(12)), height(px(16)), Background.color(:blue)], none())
      ])

  defp await(test), do: await(test, System.monotonic_time(:millisecond) + 4000)

  defp await(test, deadline) do
    {"P6\n100 1\n255\n" <> rgb, 0} = System.cmd("grim", ["-g", "0,6 100x1", "-t", "ppm", "-"])
    x = for(<<r, g, b <- rgb>>, do: {r, g, b}) |> Enum.find_index(&(&1 == {0, 0, 255}))

    cond do
      test.(x) -> x
      System.monotonic_time(:millisecond) >= deadline -> raise "marker at #{inspect(x)}"
      true -> await(test, deadline)
    end
  end
end

[api] = System.argv()

WaylandRotation.run(
  Map.fetch!(%{"raster" => :raster, "opengl" => :opengl, "vulkan" => :vulkan}, api)
)
