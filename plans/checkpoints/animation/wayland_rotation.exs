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

      {state, _} =
        EmergeSkia.patch_tree(
          r,
          state,
          scene(Animation.animate([[rotate(0)], [rotate(90)]], 1000, :linear))
        )

      middle = await(&(&1 in 30..70))
      await(&(&1 == 24))
      IO.puts("#{api}: compositor marker x=80 → #{middle} → 24")

      first = [Transform.move_x(0), Transform.alpha(1)]
      last = [Transform.move_x(32), Transform.alpha(0.5)]

      {state, _} =
        EmergeSkia.patch_tree(r, state, scene(Animation.animate([first, last], 1000, :linear)))

      read = fn ->
        colors = strip()
        x = Enum.find_index(colors, fn {r, g, b} -> r == 255 and g < 255 and g == b end)
        {x, Enum.at(colors, 50), Enum.at(colors, 84)}
      end

      {mx, _, _} =
        wait(read, fn
          {x, {255, g, b}, blue} ->
            x in 8..24 and g == b and abs(g - 4 * x) <= 5 and blue == {0, 0, 255}

          _ ->
            false
        end)

      wait(read, &(&1 == {32, {255, 127, 127}, {0, 0, 255}}))

      IO.puts(
        "#{api}: moving left edge x=#{mx} with matching opacity and stationary sibling; endpoint x=32"
      )

      EmergeSkia.patch_tree(
        r,
        state,
        scene(Animation.animate([[width(px(80))], [width(px(32))]], 1000, :linear))
      )

      mid = await(&(&1 in 44..68))
      await(&(&1 == 32))
      IO.puts("#{api}: shrinking pixel width moved blue sibling through x=#{mid} to x=32")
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

  defp strip do
    {"P6\n100 1\n255\n" <> rgb, 0} = System.cmd("grim", ["-g", "0,6 100x1", "-t", "ppm", "-"])
    for <<r, g, b <- rgb>>, do: {r, g, b}
  end

  defp await(test), do: wait(fn -> Enum.find_index(strip(), &(&1 == {0, 0, 255})) end, test)
  defp wait(read, test), do: wait(read, test, System.monotonic_time(:millisecond) + 4000)

  defp wait(read, test, deadline) do
    x = read.()

    cond do
      test.(x) -> x
      System.monotonic_time(:millisecond) >= deadline -> raise "marker at #{inspect(x)}"
      true -> wait(read, test, deadline)
    end
  end
end

[api] = System.argv()

WaylandRotation.run(
  Map.fetch!(%{"raster" => :raster, "opengl" => :opengl, "vulkan" => :vulkan}, api)
)
