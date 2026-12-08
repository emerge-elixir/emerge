# Compositor crops, not presentation timings. Fullscreen at (0,0), scale 1.
defmodule WaylandMaterials do
  use Emerge.UI

  def run(api, mode) do
    {:ok, r} =
      EmergeSkia.start(%Emerge.Config{
        output: %Emerge.Config.Window{backend: :wayland, size: {1280, 720}},
        renderer: [api: api, target_fps: 60],
        assets: [otp_app: :emerge]
      })

    try do
      {:ok, %{rendering_api: %{selected: ^api}}} = EmergeSkia.renderer_info(r)
      a = Background.color(gradient([:black, color_rgba(20, 40, 60, 0), :red], -90))
      a = if mode == "lift", do: Background.color(:teal), else: a
      b = Background.color(gradient([:white, color_rgba(40, 80, 120, 0.8), :blue], 450))

      {a, b} =
        if mode == "shadow" do
          ink = gradient([:blue, color_rgba(20, 40, 60, 0.8), :red], 90)

          list = fn outer, inner ->
            {:box_shadow, a} = Border.shadow(offset: {4, 2}, color: outer)
            {:box_shadow, b} = Border.inner_shadow(offset: {9, 1}, color: inner)
            {:box_shadow, [a, b]}
          end

          {list.(:black, ink), list.(ink, :black)}
        else
          {a, b}
        end

      {a, b} =
        if mode == "file",
          do:
            {[Background.tiled("test_assets/alpha_grid.png"), Transform.alpha(0.2)],
             [Transform.alpha(1.0), Background.tiled("test_assets/alpha_grid.png")]},
          else: {[a], [b]}

      {a, b} =
        if mode == "solid",
          do: {[Background.color(:red)], [Background.color(color_rgba(0, 255, 0, 1.0))]},
          else: {a, b}

      keys =
        if mode == "solid", do: [a, [Background.color(color_rgb(0, 0, 255))], b], else: [a, b]

      tree = fn fields ->
        el(
          [width(px(120)), height(px(30)), Background.color(:white)],
          el([width(fill()), height(fill()) | fields], none())
        )
      end

      {s, _} = EmergeSkia.upload_tree(r, tree.(a))
      # Wait for the first upload rather than treating an all-black crop as the start.
      first =
        await(fn p ->
          case mode do
            "solid" -> p == :binary.copy(<<255, 0, 0>>, 3600)
            "lift" -> p == :binary.copy(<<0, 128, 128>>, 3600)
            "file" -> cyan?(p, 204)
            _ -> length(Enum.uniq(for <<v::24 <- p>>, do: v)) > 8
          end
        end)

      {s, _} = EmergeSkia.patch_tree(r, s, tree.(b))
      last = await(fn p -> if mode == "file", do: cyan?(p, 0), else: p != first end)
      {s, _} = EmergeSkia.patch_tree(r, s, tree.(a))
      await(&(&1 == first))
      EmergeSkia.patch_tree(r, s, tree.([Animation.animate(keys, 800, :linear)]))
      await(&(&1 != first and &1 != last))
      await(&(&1 == last))
      IO.inspect({api, :intermediate, :ordinary_terminal})
    after
      EmergeSkia.stop(r)
    end
  end

  # Wait for the loaded file, not the asset placeholder or the preceding window.
  defp cyan?(pixels, red),
    do:
      Enum.count(for(<<r, g, b <- pixels>>, do: {r, g, b}), fn {r, g, b} ->
        abs(r - red) <= 1 and g >= 254 and b >= 254
      end) > 100

  defp await(pred) do
    until = System.monotonic_time(:millisecond) + 8000

    Enum.reduce_while(
      Stream.repeatedly(fn -> System.cmd("grim", ["-g", "0,0 120x30", "-t", "ppm", "-"]) end),
      nil,
      fn {"P6\n120 30\n255\n" <> rgb, 0}, _ ->
        cond do
          pred.(rgb) -> {:halt, rgb}
          System.monotonic_time(:millisecond) >= until -> raise "missing crop"
          true -> {:cont, nil}
        end
      end
    )
  end
end

WaylandMaterials.run(
  Map.fetch!(
    %{"raster" => :raster, "opengl" => :opengl, "vulkan" => :vulkan},
    List.first(System.argv())
  ),
  Enum.at(System.argv(), 1)
)
