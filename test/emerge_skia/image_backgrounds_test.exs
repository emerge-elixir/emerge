defmodule EmergeSkia.ImageBackgroundsTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.{BoxAssertions, Headless}

  defp frame(t, w, h, opts \\ []),
    do:
      EmergeSkia.TreeRenderer.render_to_pixels(
        t,
        [otp_app: :emerge, width: w, height: h] ++ opts,
        3000
      )

  defp px(b, w, x, y), do: binary_part(b, 4 * (w * y + x), 4)

  defp child(w, h, color, listener),
    do:
      el(
        [
          width(px(w)),
          height(px(h)),
          center_x(),
          center_y(),
          Background.color(color),
          Event.on_click(listener)
        ],
        none()
      )

  defp scene(background) do
    row([], [
      el(
        [
          width(px(40)),
          height(px(32)),
          padding(3),
          Border.rounded(8),
          Event.on_click(:box),
          background
        ],
        child(8, 6, :green, :child)
      ),
      el([width(px(6)), height(px(6)), Background.color(:blue), Event.on_click(:next)], none())
    ])
  end

  test "file backgrounds replace and undo without a layout slot or a listener of their own" do
    jpeg = Background.image("test_assets/turn_right.jpeg")
    svg = "test_assets/single_axis_wide.svg"

    steps = [
      jpeg,
      Background.uncropped(svg),
      Background.image(svg),
      Background.color(:purple),
      jpeg
    ]

    {v, r} = Headless.mount({60, 48}, fn -> scene(jpeg) end, [:pointer_button])

    for {art, i} <- Enum.with_index(steps) do
      tree = fn -> scene(art) end
      b = frame(tree.(), 60, 48, assets: [decode_at_size: false])
      if i != 0, do: send(v, {:scene, tree})
      assert Headless.pixels_matching(&(&1 == b)) == b
      assert px(b, 60, 0, 0) == <<0, 0, 0, 0>>
      assert px(b, 60, 20, 16) == <<0, 255, 0, 255>>
      assert px(b, 60, 41, 3) == <<0, 0, 255, 255>>

      if i in [1, 2],
        do: assert(px(b, 60, 20, 1) == if(i == 1, do: <<0, 0, 0, 0>>, else: <<255, 0, 0, 255>>))

      BoxAssertions.click(r, {20.0, 16.0}, :child, {4.0, 3.0})
      BoxAssertions.click(r, {10.0, 10.0}, :box, {10.0, 10.0})
      BoxAssertions.click(r, {42.0, 3.0}, :next, {2.0, 3.0})
    end

    # Without declared axes it is the child, not the 200x100 source, that sizes the host.
    tree =
      row([], [
        el([Background.image(svg)], child(8, 6, :green, :child)),
        child(6, 6, :blue, :next)
      ])

    assert px(frame(tree, 60, 48), 60, 8, 3) == <<0, 0, 255, 255>>
  end

  defp panel(fields) do
    el(
      [
        width(px(40)),
        height(px(40)),
        Border.width(2),
        Border.color(:yellow),
        Border.rounded(8)
        | fields
      ],
      child(8, 6, :green, :child)
    )
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} padding moves the departing bitmap inside its rounded parent" do
      host = [
        width(px(40)),
        height(px(40)),
        Border.width(2),
        Border.color(:yellow),
        Border.rounded(8),
        Background.color(:blue)
      ]

      scene = fn fields ->
        el(
          host,
          image(
            [key(:art), width(fill()), height(fill()), image_fit(:cover) | fields],
            "test_assets/alpha_grid.png"
          )
        )
      end

      target = [padding_each(3, 5, 6, 8)]
      exit = Animation.animate_exit([[padding(10)], target, target], 600, :linear)
      start = frame(scene.([]), 40, 40)
      last = frame(scene.(target), 40, 40)
      assert frame(scene.([exit]), 40, 40) == start
      assert start != last

      {pid, _} =
        Headless.mount({40, 40}, fn -> scene.([exit]) end, [],
          unsupported_features: unquote(policy)
        )

      Headless.pixels_matching(&(&1 == start))

      send(pid, {:scene, fn -> el(host, none()) end})

      assert Headless.pixels() == start
      Headless.pixels_matching(&(&1 == last))
    end

    test "#{policy} insets departing media but not its full-box file background" do
      scene = fn fields ->
        image(
          [
            key(:art),
            width(px(40)),
            height(px(40)),
            image_fit(:cover),
            Background.image("test_assets/single_axis_wide.svg") | fields
          ],
          "test_assets/alpha_grid.png"
        )
        |> then(&row([], [&1]))
      end

      target = [Border.width_each(3, 5, 6, 8), Border.rounded_each(12, 0, 8, 0)]

      exit =
        Animation.animate_exit(
          [[Border.width(2), Border.rounded(2)], target, target],
          600,
          :linear
        )

      start = frame(scene.([]), 40, 40)
      last = frame(scene.(target), 40, 40)
      assert frame(scene.([exit]), 40, 40) == start
      assert px(last, 40, 0, 0) == <<0, 0, 0, 0>>
      assert px(last, 40, 3, 20) != <<0, 0, 0, 0>>

      {pid, _} =
        Headless.mount({40, 40}, fn -> scene.([exit]) end, [],
          unsupported_features: unquote(policy)
        )

      Headless.pixels_matching(&(&1 == start))
      send(pid, {:scene, fn -> row([], []) end})
      assert Headless.pixels() == start
      Headless.pixels_matching(&(&1 == last))
      Headless.pixels_matching(&(&1 == :binary.copy(<<0>>, 40 * 40 * 4)))
    end

    test "#{policy} clips a file and a direct image child to the same departing corners" do
      scene = fn fields ->
        axes = [width(px(40)), height(px(40))]
        art = "test_assets/single_axis_wide.svg"

        row([], [
          el([Background.image(art) | axes ++ fields], none()),
          el(axes ++ fields, image([image_fit(:cover) | axes], art))
        ])
      end

      end_key = [Border.rounded_each(12, 0, 8, 0)]
      exit = Animation.animate_exit([[Border.rounded(1)], end_key, end_key], 600, :linear)
      start = frame(scene.([]), 80, 40)
      last = frame(scene.(end_key), 80, 40)
      assert frame(scene.([exit]), 80, 40) == start

      for x <- [0, 40] do
        assert px(start, 80, x, 0) != <<0, 0, 0, 0>>
        assert px(last, 80, x, 0) == <<0, 0, 0, 0>>
      end

      {pid, _} =
        Headless.mount({80, 40}, fn -> scene.([exit]) end, [],
          unsupported_features: unquote(policy)
        )

      Headless.pixels_matching(&(&1 == start))
      send(pid, {:scene, fn -> row([], []) end})
      assert Headless.pixels() == start
      Headless.pixels_matching(&(&1 == last))
      Headless.pixels_matching(&(&1 == :binary.copy(<<0>>, 80 * 40 * 4)))
    end
  end

  for policy <- [:reject, :warn_and_skip], source <- [:base, :hover, :regular] do
    test "#{policy} blends the installed #{source} image into a color without fading the border or child" do
      art = Background.uncropped("test_assets/single_axis_wide.svg")

      fields =
        case unquote(source) do
          :base -> [art]
          :hover -> [Background.color(:white), Interactive.mouse_over([art])]
          :regular -> [Animation.animate([[art], [art]], 100, :linear)]
        end

      first_key = if unquote(source) == :base, do: art, else: Background.color(:green)
      exit = Animation.animate_exit([[first_key], [Background.color(:blue)]], 500, :linear)

      scene = row([], [panel([exit | fields])])
      first = frame(row([], [panel([art])]), 40, 40)
      last = frame(row([], [panel([Background.color(:blue)])]), 40, 40)
      assert frame(scene, 40, 40) == frame(row([], [panel(fields)]), 40, 40)

      {pid, r} =
        Headless.mount({40, 40}, fn -> scene end, [:pointer_button],
          unsupported_features: unquote(policy)
        )

      if unquote(source) == :hover do
        Headless.pixels()
        Headless.move(r, 10, 15)
      end

      Headless.pixels_matching(&(&1 == first))
      send(pid, {:scene, fn -> row([], []) end})
      assert Headless.pixels() == first

      mid =
        Headless.pixels_matching(fn p ->
          case px(p, 40, 10, 15) do
            <<red, 0, blue, 255>> when blue in 60..195 -> red + blue == 255
            _ -> false
          end
        end)

      <<_, _, blue, _>> = px(mid, 40, 10, 15)
      assert px(mid, 40, 10, 5) == <<0, 0, blue, blue>>
      assert px(mid, 40, 0, 0) == <<0, 0, 0, 0>>
      assert px(mid, 40, 1, 20) == <<255, 255, 0, 255>>
      assert px(mid, 40, 20, 20) == <<0, 255, 0, 255>>
      for phase <- [:press, :release], do: Headless.button(r, phase, 20, 20)
      assert_receive {:raw, {:pointer_button, {:left, :release, [], _}}}
      refute_received {:application, {:child, _}}
      Headless.pixels_matching(&(&1 == last))
      Headless.pixels_matching(&(&1 == :binary.copy(<<0>>, 40 * 40 * 4)))
    end
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} keeps a destination file hidden until the color exits" do
      art = Background.uncropped("test_assets/single_axis_wide.svg")
      blue = Background.color(:blue)
      exit = Animation.animate_exit([[Background.color(:green)], [art]], 480, :linear)
      plain = row([], [panel([blue])])
      scene = row([], [panel([blue, exit])])
      first = frame(plain, 40, 40)
      assert frame(scene, 40, 40) == first
      warm = row([], [panel([art])])
      last = frame(warm, 40, 40)

      {pid, _} =
        Headless.mount({40, 40}, fn -> warm end, [], unsupported_features: unquote(policy))

      Headless.pixels_matching(&(&1 == last))
      send(pid, {:scene, fn -> scene end})
      Headless.pixels_matching(&(&1 == first))
      send(pid, {:scene, fn -> row([], []) end})
      assert Headless.pixels() == first

      mid =
        Headless.pixels_matching(fn p ->
          case px(p, 40, 10, 15) do
            <<red, 0, blue, 255>> when blue in 60..195 -> red + blue == 255
            _ -> false
          end
        end)

      <<_, _, b, _>> = px(mid, 40, 10, 15)
      assert px(mid, 40, 10, 5) == <<0, 0, b, b>>
      assert px(mid, 40, 20, 20) == <<0, 255, 0, 255>>
      Headless.pixels_matching(&(&1 == last))
      Headless.pixels_matching(&(&1 == :binary.copy(<<0>>, 40 * 40 * 4)))
    end
  end

  for policy <- [:reject, :warn_and_skip], direction <- [:to_file, :from_file] do
    test "#{policy} blends a contained image and gradient #{direction} without changing other paint" do
      art = Background.uncropped("test_assets/single_axis_wide.svg")
      ramp = Background.color(gradient([:blue, :cyan], 0))
      warm = row([], [panel([art])])
      picture = frame(warm, 40, 40)
      colors = frame(row([], [panel([ramp])]), 40, 40)

      {base, rows, first, last} =
        case unquote(direction) do
          :to_file ->
            animated = Animation.animate([[ramp], [ramp]], 200, :linear, :loop)
            # Neither key declares the interrupted regular gradient.
            {animated, [[Background.color(:white)], [art]], colors, picture}

          :from_file ->
            {art, [[Background.color(:white)], [ramp]], picture, colors}
        end

      exit = Animation.animate_exit(rows, 500, :linear)
      scene = row([], [panel([base, exit])])
      assert frame(scene, 40, 40) == first

      {pid, _} =
        Headless.mount({40, 40}, fn -> warm end, [], unsupported_features: unquote(policy))

      Headless.pixels_matching(&(&1 == picture))
      send(pid, {:scene, fn -> scene end})
      Headless.pixels_matching(&(&1 == first))
      send(pid, {:scene, fn -> row([], []) end})
      assert Headless.pixels() == first

      mid =
        Headless.pixels_matching(fn p ->
          <<r, _, b, a>> = px(p, 40, 10, 15)
          b in 60..195 and r + b == 255 and a == 255
        end)

      <<_, _, share, _>> = px(mid, 40, 10, 15)

      for x <- [10, 30] do
        <<0, green, 255, 255>> = px(colors, 40, x, 5)
        <<0, g, ^share, ^share>> = px(mid, 40, x, 5)
        assert abs(g - green * share / 255) <= 1
      end

      assert px(mid, 40, 0, 0) == <<0, 0, 0, 0>>
      assert px(mid, 40, 1, 20) == <<255, 255, 0, 255>>
      assert px(mid, 40, 20, 20) == <<0, 255, 0, 255>>
      Headless.pixels_matching(&(&1 == last))
      Headless.pixels_matching(&(&1 == :binary.copy(<<0>>, 40 * 40 * 4)))
    end
  end

  test "only exits can mix solids and gradients with one file and fit" do
    file = Background.uncropped("test_assets/single_axis_wide.svg")
    solid = Background.color(:green)
    ramp = Background.color(gradient([:red, :blue]))
    assert panel([Animation.animate_exit([[file], [solid]], 100, :linear)])

    for conflict <- [
          Background.image("test_assets/single_axis_wide.svg"),
          Background.uncropped("test_assets/alpha_grid.png")
        ] do
      for peer <- [solid, ramp] do
        assert_raise ArgumentError, ~r/same source and fit/, fn ->
          panel([Animation.animate_exit([[peer], [file], [peer], [conflict]], 100, :linear)])
        end
      end
    end

    for keys <- [[solid, file, ramp], [ramp, file]] do
      assert panel([Animation.animate_exit(Enum.map(keys, &[&1]), 100, :linear)])
    end

    for run <- [&Animation.animate/3, &Animation.animate_enter/3], peer <- [solid, ramp] do
      assert_raise ArgumentError, ~r/compatible variant/, fn ->
        panel([run.([[peer], [file]], 100, :linear)])
      end
    end
  end

  test "file backgrounds require a block box, including in dormant styles" do
    file = Background.image("test_assets/single_axis_wide.svg")
    attrs = [width(px(20)), height(px(20)), file]

    for host <- [
          el(attrs, none()),
          row(attrs, []),
          column(attrs, []),
          wrapped_row(attrs, []),
          wrapped_column(attrs, []),
          paragraph([], [row(attrs, [])]),
          paragraph([], [el(attrs, none())]),
          paragraph([], [image([padding(10) | attrs], "test_assets/alpha_grid.png")])
        ] do
      assert px(frame(host, 20, 20), 20, 10, 10) == <<255, 0, 0, 255>>
    end

    alias Emerge.Engine.DiffState
    alias EmergeSkia.Native
    {full, base} = DiffState.diff_and_encode_binary(DiffState.new(), el(attrs, none()))
    r = Native.tree_new()
    assert {:ok, ^full} = Native.tree_upload_roundtrip(r, full)

    for bg <- [
          file,
          Animation.animate_exit([[Background.color(:red)], [file]], 100, :linear),
          Interactive.mouse_over([file]),
          Interactive.focused([file]),
          Interactive.mouse_down([file])
        ] do
      tree = paragraph([], [el([bg], text("span"))])
      {bad, _} = DiffState.diff_and_encode_binary(base, tree)
      assert {:error, reason} = Native.tree_patch(r, bad)
      assert reason =~ "file backgrounds require a block box"
      assert {:ok, ^full} = Native.tree_patch_roundtrip(r, <<>>)
    end

    floated = paragraph([], [el([align_left() | attrs], text(""))])
    assert px(frame(floated, 20, 20), 20, 10, 10) == <<255, 0, 0, 255>>
  end

  test "a file paints at the same layer as a solid fill between outer and inset shadows" do
    tree = fn bg ->
      el(
        [width(px(60)), height(px(48)), padding(8)],
        el(
          [
            width(px(40)),
            height(px(32)),
            Border.width(2),
            Border.color(:purple),
            Border.rounded(8),
            Border.shadow(color: :blue, size: 4, blur: 0, offset: {0, 0}),
            Border.inner_shadow(color: :black, size: 5, blur: 0, offset: {0, 0}),
            bg
          ],
          child(6, 6, :green, :child)
        )
      )
    end

    solid = frame(tree.(Background.color(:red)), 60, 48)
    art = frame(tree.(Background.image("test_assets/single_axis_wide.svg")), 60, 48)

    for {x, y, color} <- [
          {6, 24, <<0, 0, 255, 255>>},
          {11, 24, <<0, 0, 0, 255>>},
          {20, 24, <<255, 0, 0, 255>>},
          {28, 24, <<0, 255, 0, 255>>}
        ] do
      assert px(solid, 60, x, y) == color
      assert px(art, 60, x, y) == color
    end

    assert px(art, 60, 8, 24) == px(solid, 60, 8, 24)
    assert px(art, 60, 8, 8) == px(solid, 60, 8, 8)
  end

  test "a pending rounded background leaves the backdrop, child and following slot intact" do
    backdrop = fn attrs ->
      el([width(px(52)), height(px(36)), Background.color(:white)], scene(attrs))
    end

    clear = backdrop.(Background.color(color_rgba(0, 0, 0, 0))) |> frame(52, 36)
    assert px(clear, 52, 20, 16) == <<0, 255, 0, 255>>
    assert px(clear, 52, 41, 3) == <<0, 0, 255, 255>>

    for fit <- [:contain, :cover, :repeat],
        name <- ["missing.png", "test_assets/single_axis_wide.svg"] do
      tree = backdrop.(Background.image(name, fit: fit))
      assert frame(tree, 52, 36, asset_mode: :snapshot) == clear
    end

    failed = backdrop.(Background.image("missing.png")) |> frame(52, 36)
    assert px(failed, 52, 0, 0) == <<255, 255, 255, 255>>
    assert px(failed, 52, 20, 3) == <<254, 242, 242, 255>>
    assert px(failed, 52, 20, 16) == px(clear, 52, 20, 16)
  end

  @tag :tmp_dir
  test "an idle nested background presents an absolute file or its failure after one upload",
       %{tmp_dir: dir} do
    name = "test_assets/single_axis_wide.png"
    File.cp!(Application.app_dir(:emerge, "priv/" <> name), Path.join(dir, "ready.png"))

    for {file, logical} <- [{"ready.png", name}, {"absent.png", "missing.png"}] do
      build = fn src -> el([Background.color(:white)], scene(Background.image(src))) end
      expected = frame(build.(logical), 60, 48, assets: [decode_at_size: false])
      refute expected == frame(build.(logical), 60, 48, asset_mode: :snapshot)
      assert px(expected, 60, 20, 16) == <<0, 255, 0, 255>>
      assert px(expected, 60, 41, 3) == <<0, 0, 255, 255>>

      {:ok, r} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {60, 48}},
          renderer: [api: :raster],
          diagnostics: [stats: true],
          assets: [
            otp_app: :emerge,
            decode_at_size: false,
            runtime_paths: [enabled: true, allowlist: [dir], extensions: [".png"]]
          ]
        })

      try do
        EmergeSkia.upload_tree(r, build.(path(Path.expand(file, dir))))
        # Do not wake the backend with a capture, stats request or input.
        assert Headless.pixels_matching(&(&1 == expected)) == expected
        refute_receive {:emerge_skia_frame, _}, 150
        assert {:ok, %{timings: %{patch_tree_process: %{count: 1}}}} = EmergeSkia.stats(r, :peek)
      after
        :ok = EmergeSkia.stop(r)
      end
    end
  end

  @tag :tmp_dir
  test "a warm picture does not authorize a background path; snapshot and await remain distinct",
       %{tmp_dir: dir} do
    name = "test_assets/single_axis_wide.svg"
    abs = Path.expand("copy.svg", dir)
    xml = File.read!(Application.app_dir(:emerge, "priv/" <> name))
    File.write!(abs, xml)

    scene = fn src ->
      row([], [
        svg([width(px(12))], binary(xml)),
        el([width(px(24)), height(px(18)), Background.image(src)], none())
      ])
    end

    allowed = [assets: [runtime_paths: [enabled: true, allowlist: [abs], extensions: [".svg"]]]]
    good = frame(scene.(name), 40, 18)
    assert frame(scene.(path(abs)), 40, 18, allowed) == good
    assert px(good, 40, 14, 2) == <<255, 0, 0, 255>>
    denied = frame(scene.(path(abs)), 40, 18)
    assert denied == frame(scene.("missing.svg"), 40, 18)
    refute good == denied
    pending = frame(scene.(name), 40, 18, asset_mode: :snapshot)
    assert pending == frame(scene.("missing.svg"), 40, 18, asset_mode: :snapshot)
    refute pending == denied
    {v, _} = Headless.mount({40, 18}, fn -> scene.(name) end)
    Headless.pixels_matching(&(&1 == good))
    send(v, {:scene, fn -> scene.(path(abs)) end})
    assert Headless.pixels_matching(&(&1 == denied)) == denied
  end

  @tag :tmp_dir
  test "a huge intrinsic SVG tile fails without preventing a small cover draw", %{tmp_dir: dir} do
    abs = Path.expand("tile.svg", dir)

    File.write!(
      abs,
      ~s(<svg xmlns="http://www.w3.org/2000/svg" width="4097" height="4097"><rect width="4097" height="4097" fill="red"/></svg>)
    )

    allowed = [assets: [runtime_paths: [enabled: true, allowlist: [abs], extensions: [".svg"]]]]

    box = fn src, fit ->
      el([width(px(20)), height(px(20)), Background.image(src, fit: fit)], none())
    end

    assert frame(box.(path(abs), :cover), 20, 20, allowed) ==
             :binary.copy(<<255, 0, 0, 255>>, 400)

    assert frame(box.(path(abs), :repeat), 20, 20, allowed) ==
             frame(box.("missing.svg", :repeat), 20, 20)
  end

  defp scaled_tiles(tile, fit) do
    # Scale around the box center, then repeat the independently decoded
    # 5 by 3 bitmap. A nonrepeating axis stops after its first tile.
    for y <- -6..17, x <- -18..29, into: <<>> do
      if x not in 0..19 or y not in 0..11 or (fit == :repeat_x and y >= 3) or
           (fit == :repeat_y and x >= 5),
         do: <<0, 0, 0, 0>>,
         else: px(tile, 5, rem(x, 5), rem(y, 3))
    end
  end

  for fit <- [:repeat, :repeat_x, :repeat_y] do
    test "#{fit} preserves the 10 by 6 tile period before a half-scale paint transform" do
      source = "test_assets/alpha_grid.png"
      fit = unquote(fit)
      tile = frame(image([width(px(5)), height(px(3))], source), 5, 3)

      scene = fn ->
        row([width(px(48)), height(px(24))], [
          el([width(px(8))], none()),
          el(
            [
              width(px(40)),
              height(px(24)),
              Transform.scale(0.5),
              Background.image(source, fit: fit),
              Event.on_click(:tile)
            ],
            none()
          )
        ])
      end

      expected = scaled_tiles(tile, fit)
      assert frame(scene.(), 48, 24) == expected
      {_, r} = Headless.mount({48, 24}, scene, [:pointer_button], decode_at_size: true)
      Headless.pixels_matching(&(&1 == expected))
      BoxAssertions.click(r, {20.0, 8.0}, :tile, {4.0, 4.0})
    end
  end

  test "tile modes repeat only their declared axes and leave no internal seams at fractional display scale" do
    for {src, tw, th} <- [{"sample_assets/tile_quad.svg", 2, 2}, {"test_assets/media.bmp", 9, 8}],
        scale <- [1, 1.5],
        fit <- [:repeat, :repeat_x, :repeat_y] do
      tile = frame(image([], src), tw, th)
      tree = el([width(px(24)), height(px(20)), Background.image(src, fit: fit)], none())
      {w, h} = {round(24 * scale), round(20 * scale)}
      actual = frame(tree, w, h, scale: scale)

      expected =
        for y <- 0..(h - 1), x <- 0..(w - 1), into: <<>> do
          if (fit == :repeat_x and y >= th) or (fit == :repeat_y and x >= tw),
            do: <<0, 0, 0, 0>>,
            else: px(tile, tw, rem(x, tw), rem(y, th))
        end

      assert actual == expected
    end
  end
end
