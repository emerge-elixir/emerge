defmodule EmergeSkia.HeadlessGrayscaleTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.Config.{BinaryFrames, Headless}
  alias VideoInterop.Frame

  defp start(size, format, dither, polarity \\ :one_is_white) do
    {:ok, renderer} =
      EmergeSkia.start(%Emerge.Config{
        output: %Headless{
          size: size,
          target: self(),
          frame_message: "gray",
          frames: %BinaryFrames{pixel_format: format, bw1_polarity: polarity, dither: dither}
        },
        renderer: [api: :raster],
        assets: [otp_app: :emerge]
      })

    on_exit(fn -> EmergeSkia.stop(renderer) end)
    renderer
  end

  test "concurrent screenshots beyond the native queue each return their requested pixels" do
    r = start({9, 2}, :gray2, false)

    EmergeSkia.upload_tree(
      r,
      el([width(fill()), height(fill()), Background.color(gray())], none())
    )

    next()

    tasks =
      for n <- 1..96 do
        Task.async(fn ->
          receive do
            :go -> :ok
          end

          region = {rem(n, 8), rem(n, 2), 2, 1}

          if rem(n, 3) == 0 do
            assert {:ok, <<137, "PNG", _::binary-size(12), 2::32, 1::32, _::binary>>} =
                     EmergeSkia.render_to_png(r, region: region)
          else
            assert {:ok, <<116, 116, 116, 255, 116, 116, 116, 255>>} =
                     EmergeSkia.render_to_pixels(r, region: region)
          end
        end)
      end

    Enum.each(tasks, &send(&1.pid, :go))
    Task.await_many(tasks)
    refute_received {"gray", _}
  end

  defp next do
    assert_receive {"gray", %Frame{} = frame}, 2000
    assert :ok = VideoInterop.validate(frame)
    assert frame.format.alpha_mode == :opaque
    frame
  end

  test "Gray8 uses premultiplied transport luma but preserves original RGBA for capture" do
    r = start({4, 1}, :gray8, false)
    colors = [:red, :green, :blue, color_rgba(200, 100, 50, 0.5)]

    tree =
      row(
        [],
        Enum.map(colors, fn c ->
          el([width(px(1)), height(px(1)), Background.color(c)], none())
        end)
      )

    EmergeSkia.upload_tree(r, tree)
    f = next()
    assert %{pixel_format: :gray8, bw1_polarity: nil} = f.format.storage
    assert [%{stride: 4, offset: 0}] = f.storage.planes
    assert <<76, 149, 28, 62>> == f.storage.data

    assert {:ok, <<255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 100, 50, 25, 128>>} =
             EmergeSkia.render_to_pixels(r)
  end

  test "packed rows have zero padding, either polarity and unquantized region captures" do
    for {format, polarity, row} <- [
          {:bw1, :one_is_black, <<128, 128>>},
          {:bw1, :one_is_white, <<127, 0>>},
          {:gray2, :one_is_white, <<127, 255, 64>>}
        ] do
      r = start({9, 2}, format, false, polarity)
      dark = el([width(px(1)), height(px(2)), Background.color(color_rgb(100, 100, 100))], none())
      EmergeSkia.upload_tree(r, row([], [dark, el([width(px(7))], none()), dark]))
      f = next()
      assert f.storage.data == row <> row
      assert hd(f.storage.planes).stride == byte_size(row)
      assert f.format.storage.bw1_polarity == if(format == :bw1, do: polarity)

      assert {:ok, <<255, 255, 255, 100, 100, 100>>} =
               EmergeSkia.render_to_pixels(r, region: {7, 1, 2, 1}, pixel_format: :rgb888)

      assert {:ok, <<137, "PNG", _::binary>>} = EmergeSkia.render_to_png(r, region: {7, 1, 2, 1})
    end
  end

  @w 73
  @h 52
  defp box, do: [width(px(@w)), height(px(@h))]
  defp gray, do: color_rgb(116, 116, 116)
  defp panel(color), do: el([Background.color(color) | box()], none())

  # Use a constant midtone bitmap: unlike an opaque solid of the same
  # brightness, every pixel is eligible. No external file or decoder needed.
  defp photo do
    chunk = fn tag, data ->
      <<byte_size(data)::32, tag::binary, data::binary, :erlang.crc32([tag, data])::32>>
    end

    png =
      <<137, "PNG", 13, 10, 26, 10>> <>
        chunk.("IHDR", <<1::32, 1::32, 8, 2, 0, 0, 0>>) <>
        chunk.("IDAT", :zlib.compress(<<0, 116, 116, 116>>)) <> chunk.("IEND", <<>>)

    image([image_fit(:cover) | box()], binary(png))
  end

  defp render(tree, format, dither, asset \\ nil) do
    r = start({@w, @h}, format, dither)
    EmergeSkia.upload_tree(r, tree)
    # While the image is pending, the first pixel is white. The first
    # midtone pixel has no incoming diffusion error in either format.
    f = next()

    f =
      case {asset, :binary.first(f.storage.data) >= 128} do
        {:photo, true} -> next()
        {:svg, false} -> next()
        _ -> f
      end

    {:ok, rgba} = EmergeSkia.render_to_pixels(r)
    if asset == :photo, do: assert(match?(<<116, 116, 116, 255, _::binary>>, rgba))
    {f.storage.data, rgba}
  end

  defp levels(bytes, bits) do
    stride = div(@w * bits + 7, 8)

    for <<line::binary-size(^stride) <- bytes>>,
        <<level::size(^bits) <- binary_part_bits(line, bits)>>, into: <<>>, do: <<level>>
  end

  defp binary_part_bits(line, bits) do
    size = @w * bits
    <<row::bitstring-size(^size), _::bitstring>> = line
    row
  end

  test "dither the image through the O counter, never the glyph's ink or AA edges" do
    letter = fn color ->
      el([Font.size(42), Font.color(color), center_x(), center_y()], text("O"))
    end

    overlay = fn bg, color -> el([Nearby.in_front(letter.(color)) | box()], bg) end
    # Render a separate white-on-black coverage reference. The test glyph
    # itself is mid-gray so it would diffuse error if protection were missing.
    {_, ref} = render(overlay.(panel(:black), :white), :gray2, false)
    ink = for <<v, _, _, _ <- ref>>, into: <<>>, do: <<v>>
    assert Enum.any?(:binary.bin_to_list(ink), &(&1 in 1..254))

    for {format, bits} <- [{:gray2, 2}, {:bw1, 1}] do
      tree = overlay.(photo(), gray())
      {plain, rgba} = render(tree, format, false, :photo)
      {dithered, ^rgba} = render(tree, format, true, :photo)
      a = levels(plain, bits)
      b = levels(dithered, bits)
      changed = for i <- 0..(@w * @h - 1), :binary.at(a, i) != :binary.at(b, i), do: i
      assert length(changed) > 100
      assert Enum.all?(changed, &(:binary.at(ink, &1) == 0))
      # On the center line the left and right strokes enclose a transparent hole.
      middle = div(@h, 2) * @w
      stroke = for i <- middle..(middle + @w - 1), :binary.at(ink, i) > 0, do: i
      {l, r} = Enum.min_max(stroke)
      assert Enum.any?(changed, &(&1 > l and &1 < r))
    end
  end

  test "opaque fill, inherited opacity and vector coverage select different pixels" do
    flat = panel(gray())
    assert render(flat, :bw1, false) == render(flat, :bw1, true)
    faded = el([Transform.alpha(0.75) | box()], el(box(), panel(color_rgb(70, 70, 70))))
    {plain, rgba} = render(faded, :bw1, false)
    {other, ^rgba} = render(faded, :bw1, true)
    refute plain == other

    xml =
      ~s(<svg xmlns="http://www.w3.org/2000/svg" width="73" height="52"><rect width="1" height="1" fill="white"/><rect x="12" y="0" width="30" height="52" fill="#747474"/></svg>)

    tree =
      el([Nearby.in_front(svg(box(), binary(xml))) | box()], panel(gradient([gray(), gray()])))

    for {format, bits} <- [{:gray2, 2}, {:bw1, 1}] do
      {plain, rgba} = render(tree, format, false, :svg)
      {bytes, ^rgba} = render(tree, format, true, :svg)
      assert <<255, 255, 255, 255, _::binary>> = rgba
      a = levels(plain, bits)
      b = levels(bytes, bits)

      for y <- 0..(@h - 1) do
        assert :binary.part(a, y * @w + 12, 30) == :binary.part(b, y * @w + 12, 30)
      end

      assert Enum.any?(0..(@h - 1), fn y ->
               :binary.part(a, y * @w + 42, 30) != :binary.part(b, y * @w + 42, 30)
             end)
    end
  end

  test "moving equal-luma text changes the policy, not the gray raster" do
    tree = fn x ->
      letter = el([Font.size(42), Font.color(gray()), Transform.move_x(x)], text("O"))

      el(
        [
          Nearby.in_front(letter),
          Border.width(1),
          Border.color(gray()),
          Background.color(gradient([gray(), gray()])) | box()
        ],
        none()
      )
    end

    for {format, bits} <- [{:gray2, 2}, {:bw1, 1}] do
      r = start({@w, @h}, format, true)
      {state, _} = EmergeSkia.upload_tree(r, tree.(2))
      original = next().storage.data
      {:ok, gray} = EmergeSkia.render_to_pixels(r)
      {state, _} = EmergeSkia.patch_tree(r, state, tree.(35))
      moved = next().storage.data
      refute original == moved
      assert {:ok, ^gray} = EmergeSkia.render_to_pixels(r)
      EmergeSkia.patch_tree(r, state, tree.(2))
      assert next().storage.data == original

      for data <- [original, moved] do
        levels = levels(data, bits)
        nearest = if bits == 1, do: 0, else: 1
        assert :binary.part(levels, 0, @w) == :binary.copy(<<nearest>>, @w)

        for y <- 0..(@h - 1),
            x <- [0, @w - 1],
            do: assert(:binary.at(levels, y * @w + x) == nearest)
      end
    end
  end

  if System.get_env("EMERGE_TEST_STAGES") == "headless" do
    test "packed capture stays pinned across rejection and replacement" do
      r = start({@w, @h}, :gray2, true)
      gate = fn stage, hold -> :ok = EmergeSkia.Native.renderer_stage_nif(r, stage, hold) end
      gate.(:pinned, true)
      {state, _} = EmergeSkia.upload_tree(r, panel(gray()))
      next()
      read = Task.async(fn -> EmergeSkia.render_to_pixels(r, region: {5, 5, 1, 1}) end)
      assert_receive {:emerge_stage, :pinned, _, 1}, 1500

      gate.(:claimed, true)
      {state, _} = EmergeSkia.patch_tree(r, state, panel(:black))
      assert_receive {:emerge_stage, :claimed, serial, 2}, 1500
      EmergeSkia.patch_tree(r, state, panel(:white))
      assert_receive {:emerge_stage, :ready, _, 3}, 1500
      gate.(:reject, true)
      gate.(:claimed, false)
      assert_receive {:emerge_stage, :reject, ^serial, 2}, 1500
      assert <<255, _::binary>> = next().storage.data
      gate.(:pinned, false)
      assert {:ok, <<116, 116, 116, 255>>} = Task.await(read)
      assert {:ok, <<255, 255, 255, 255>>} = EmergeSkia.render_to_pixels(r, region: {5, 5, 1, 1})
    end
  end

  test "media-only redraw dithers video but screenshots keep prequantization gray" do
    r = start({@w, @h}, :bw1, true)
    EmergeSkia.upload_tree(r, video(box(), :preview))
    next()
    f = Frame.binary(:binary.copy(<<116>>, @w * @h), width: @w, height: @h, pixel_format: :gray8)
    :ok = EmergeSkia.submit_video_frame(r, :preview, f)
    data = next().storage.data
    assert :binary.match(levels(data, 1), <<1>>) != :nomatch
    assert {:ok, <<116, 116, 116, 255>>} = EmergeSkia.render_to_pixels(r, region: {23, 9, 1, 1})
  end
end
