# Run only on an isolated scale-1 compositor with a fullscreen client at 0,0
# and grim screencopy support. No access to other surfaces is needed.
# MIX_ENV=test mix run plans/checkpoints/fonts/wayland_presentation.exs vulkan

defmodule WaylandFontPresentation do
  use Emerge.UI

  def run(api) do
    source = "test_assets/Lobster-Regular.ttf"

    {:ok, renderer} =
      EmergeSkia.start(%Emerge.Config{
        output: %Emerge.Config.Window{backend: :wayland, size: {1280, 720}},
        renderer: [api: api],
        assets: [otp_app: :emerge, fonts: [[family: "control", source: source]]]
      })

    try do
      {:ok, %{rendering_api: %{selected: ^api}} = info} = EmergeSkia.renderer_info(renderer)
      IO.inspect(info, label: "presenter")
      {state, _} = EmergeSkia.upload_tree(renderer, scene(1))

      {_, control} =
        await(fn {a, b} -> a != b and ink?(a) and ink?(b) end, "fallback and Lobster control")

      # No tree submission: registration itself must change the displayed band.
      path = Application.app_dir(:emerge, "priv/" <> source)
      :ok = EmergeSkia.load_font_file(renderer, "late", 400, false, path)
      await(&(&1 == {control, control}), "idle registration")

      # Row stride is 160 RGB pixels; x=36 is in the word gap. Six extra
      # pixels per inter-scalar gap leave H1 fixed and translate H2 by twelve.
      shifted =
        for <<row::binary-size(480) <- control>>, into: <<>> do
          binary_part(row, 0, 108) <> :binary.copy(<<255>>, 36) <> binary_part(row, 108, 336)
        end

      true = shifted != control
      EmergeSkia.patch_tree(renderer, state, scene(7))
      await(&(&1 == {shifted, control}), "sparse spacing patch")
      IO.puts("#{api}: registered glyphs and +12 px compositor translation passed")
    after
      EmergeSkia.stop(renderer)
    end
  end

  defp scene(gap) do
    bands =
      for {face, g} <- [{"late", gap}, {"control", 1}] do
        el(
          [
            width(fill()),
            height(px(64)),
            Font.size(32),
            Font.family(face),
            Font.letter_spacing(g),
            Font.word_spacing(24),
            Font.color(:black)
          ],
          text("H H")
        )
      end

    column([width(fill()), height(fill()), Background.color(:white)], bands)
  end

  defp ink?(band),
    do:
      :binary.match(band, <<0, 0, 0>>) != :nomatch and
        binary_part(band, byte_size(band) - 3, 3) == <<255, 255, 255>>

  defp await(predicate, label, tries \\ 40) do
    {"P6\n160 128\n255\n" <> rgb, 0} = System.cmd("grim", ["-g", "0,0 160x128", "-t", "ppm", "-"])
    <<a::binary-size(30720), b::binary-size(30720)>> = rgb

    cond do
      predicate.({a, b}) ->
        {a, b}

      tries == 0 ->
        raise "compositor pixels did not match #{label}"

      true ->
        Process.sleep(40)
        await(predicate, label, tries - 1)
    end
  end
end

api =
  Map.fetch!(
    %{"raster" => :raster, "opengl" => :opengl, "vulkan" => :vulkan},
    List.first(System.argv())
  )

WaylandFontPresentation.run(api)
