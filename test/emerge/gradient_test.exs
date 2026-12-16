defmodule Emerge.GradientTest do
  use ExUnit.Case, async: true
  use Emerge.UI

  alias Emerge.Engine.{AttrCodec, Patch, Serialization}

  test "constructs ordered gradients without resolving named atoms or changing alpha" do
    colors = [:red, color(:sky, 200), color_rgba(1, 2, 3, 0.5), :red]
    assert gradient(colors) == {:color_gradient, colors, 0}
    assert gradient(colors, -450) == {:color_gradient, colors, -450}
    assert Background.color(gradient(colors)) == {:background, {:color_gradient, colors, 0}}
    assert Code.ensure_loaded?(Background)
    refute function_exported?(Background, :gradient, 2)
    refute function_exported?(Background, :gradient, 3)
  end

  test "rejects malformed stops and angles at construction and direct encoding" do
    bad_colors = [
      [],
      [:red],
      :red,
      [:red, :blue | :bad],
      [:red, gradient([:black, :white])],
      [:red, {:color_rgb, {256, 0, 0}}],
      [:red, {:color_rgb, {0, 0.5, 0}}],
      [:red, {:color_rgba, {0, 0, 0, -1}}],
      [:red, {:color_rgba, {0, 0, 0, 0.5}}],
      [:red, "blue"]
    ]

    for colors <- bad_colors do
      assert_raise ArgumentError, fn -> gradient(colors) end

      assert_raise ArgumentError, fn ->
        AttrCodec.encode_attrs(%{background: {:color_gradient, colors, 0}})
      end
    end

    for angle <- [:bad, nil, "90", Integer.pow(10, 400)] do
      assert_raise ArgumentError, fn -> gradient([:red, :blue], angle) end

      assert_raise ArgumentError, fn ->
        AttrCodec.encode_attrs(%{background: {:color_gradient, [:red, :blue], angle}})
      end
    end
  end

  test "old raw gradient tuples are rejected, not normalized" do
    old = {:gradient, :black, :white, 0}
    assert_raise ArgumentError, fn -> el([Background.color(old)], none()) end
    assert_raise ArgumentError, fn -> AttrCodec.encode_attrs(%{background: old}) end
    assert_raise ArgumentError, fn -> AttrCodec.decode_attrs(<<0, 1, 12, 1>>) end
  end

  test "gradient wire format is count then ordered solid colors then f64 angle" do
    value = gradient([color_rgb(1, 2, 3), color_rgba(4, 5, 6, 0.5), :red], 90)

    bytes =
      <<0, 1, 12, 0, 3, 3::32, 0, 1, 2, 3, 1, 4, 5, 6, 128, 2, 3::16, "red", 90.0::float-64>>

    assert AttrCodec.encode_attrs(%{background: value}) == bytes
    assert AttrCodec.decode_attrs(bytes) == %{background: value}
  end

  test "stop counts are not truncated to 16 bits" do
    colors = List.duplicate(color_rgb(10, 20, 30), 65_536)
    attrs = %{background: gradient(colors, 1.0e300)}
    encoded = AttrCodec.encode_attrs(attrs)
    assert <<0, 1, 12, 0, 3, 65_536::32, _::binary>> = encoded
    assert AttrCodec.decode_attrs(encoded) == attrs
  end

  test "rejects impossible counts, truncated colors, and nonfinite angles" do
    for count <- [0, 1, 0xFFFFFFFF] do
      assert_raise ArgumentError, fn ->
        AttrCodec.decode_attrs(<<0, 1, 12, 0, 3, count::32, 0::64>>)
      end
    end

    for angle_bits <- [0x7FF0000000000000, 0xFFF0000000000000, 0x7FF8000000000000] do
      assert_raise ArgumentError, fn ->
        AttrCodec.decode_attrs(<<0, 1, 12, 0, 3, 2::32, 0, 1, 2, 3, 0, 4, 5, 6, angle_bits::64>>)
      end
    end

    assert_raise ArgumentError, fn ->
      AttrCodec.decode_attrs(<<0, 1, 12, 0, 3, 2::32, 99, 0::128>>)
    end
  end

  test "every color consumer works directly and in state styles" do
    for stops <- [[:red, :blue], [:red, :green, :blue], List.duplicate(:white, 4)] do
      value = gradient(stops)

      attrs = [
        Font.color(value),
        Border.color(value),
        Background.color(value),
        Border.shadow(color: value),
        Border.inner_shadow(color: value),
        Border.glow(value, 2)
      ]

      for style <- [
            &Function.identity/1,
            &Interactive.mouse_over/1,
            &Interactive.focused/1,
            &Interactive.mouse_down/1
          ] do
        element = el(List.wrap(style.(attrs)), text("gradient"))
        {encoded, _} = Serialization.encode(element)
        assert %Emerge.Engine.Element{} = Serialization.decode(encoded)
        svg = svg(List.wrap(style.([Svg.color(value)])), "sample_assets/tile_quad.svg")
        {encoded, _} = Serialization.encode(svg)
        assert %Emerge.Engine.Element{} = Serialization.decode(encoded)
      end
    end
  end

  test "real svg constructor validates color instead of bypassing it" do
    value = gradient([color_rgba(255, 255, 255, 0), color_rgba(255, 255, 255, 0)])
    assert svg([Svg.color(value)], "sample_assets/tile_quad.svg").attrs.svg_color == value

    for bad <- [
          {:color_gradient, [:red], 0},
          {:color_gradient, [:red, :blue], :bad},
          {:color_rgb, {999, 0, 0}}
        ] do
      assert_raise ArgumentError, fn -> svg([Svg.color(bad)], "sample_assets/tile_quad.svg") end

      for key <- [:background, :font_color, :border_color, :svg_color] do
        assert_raise ArgumentError, fn -> AttrCodec.encode_attrs(%{key => bad}) end
      end
    end
  end

  test "only exits can change background gradient stop counts" do
    first = Background.color(gradient([:red, :green, :blue]))
    last = Background.color(gradient([:black, :white, :red], 360))

    for animate <- [&Animation.animate/3, &Animation.animate_enter/3, &Animation.animate_exit/3] do
      attrs =
        el([animate.([[first], [last]], 200, :linear)], none()).attrs
        |> Emerge.Engine.Tree.Attrs.strip_runtime_attrs()

      assert attrs |> AttrCodec.encode_attrs() |> AttrCodec.decode_attrs() == attrs

      different = Background.color(gradient([:red, :blue]))
      frames = [[first], [different]]

      if animate == (&Animation.animate_exit/3) do
        attrs = el([animate.(frames, 200, :linear)], none()).attrs
        assert attrs.animate_exit.keyframes == Enum.map(frames, &Map.new/1)
      else
        assert_raise ArgumentError, ~r/compatible variant/, fn ->
          el([animate.(frames, 200, :linear)], none())
        end
      end
    end
  end

  test "shared color animation compatibility includes solid lifting and each shadow" do
    a = gradient([:red, :green, :blue])
    b = gradient([:white, :black, :red], 90)
    bad = gradient([:red, :blue])

    for color <- [
          &Background.color/1,
          &Font.color/1,
          &Border.color/1,
          &Svg.color/1,
          fn c -> Border.shadow(color: c) end,
          fn c -> Border.inner_shadow(color: c) end
        ],
        animate <- [&Animation.animate/3, &Animation.animate_enter/3, &Animation.animate_exit/3] do
      for pair <- [[a, b], [:red, a], [a, :blue]] do
        attr = animate.(Enum.map(pair, fn c -> [color.(c)] end), 200, :linear)

        attrs =
          svg([attr], "test_assets/gradient_mask.svg").attrs
          |> Emerge.Engine.Tree.Attrs.strip_runtime_attrs()

        assert attrs |> AttrCodec.encode_attrs() |> AttrCodec.decode_attrs() == attrs
      end

      for frames <- [
            [[color.(a)], [color.(bad)]],
            [[color.(:red)], [color.(a)], [color.(:blue)], [color.(bad)]]
          ] do
        build = fn -> svg([animate.(frames, 200, :linear)], "test_assets/gradient_mask.svg") end

        if animate == (&Animation.animate_exit/3) do
          attrs = Emerge.Engine.Tree.Attrs.strip_runtime_attrs(build.().attrs)
          assert attrs |> AttrCodec.encode_attrs() |> AttrCodec.decode_attrs() == attrs
        else
          assert_raise ArgumentError, build
        end
      end
    end
  end

  test "only exits can change stack length, within the wire count" do
    frames = [[Border.shadow()], [Border.inner_shadow(), Border.glow(:red, 3)]]

    for animate <- [&Animation.animate/3, &Animation.animate_enter/3] do
      assert_raise ArgumentError, ~r/box_shadow list length/, fn ->
        el([animate.(frames, 200, :linear)], none())
      end
    end

    encode = fn count ->
      stack = List.duplicate(Border.shadow(), count)

      el([Animation.animate_exit([[{:box_shadow, []}], stack], 200, :linear)], none()).attrs
      |> AttrCodec.encode_attrs()
    end

    assert %{animate_exit: %{keyframes: [%{box_shadow: []}, %{box_shadow: shadows}]}} =
             AttrCodec.decode_attrs(encode.(255))

    assert length(shadows) == 255
    assert_raise ArgumentError, ~r/at most 255 shadows/, fn -> encode.(256) end
  end

  test "full declarations and sparse attribute replacements use the same version" do
    tree = el([Background.color(gradient([:red, :green, :blue]))], none())
    {encoded, assigned} = Serialization.encode(tree)
    assert <<"EMRG", 11, _::binary>> = encoded
    assert Serialization.decode(encoded).attrs.background == assigned.attrs.background
    <<"EMRG", 11, body::binary>> = encoded
    assert_raise ArgumentError, fn -> Serialization.decode(<<"EMRG", 7, body::binary>>) end

    node = {:node, assigned.id, :el, %{background: gradient([:white, :black])}, :same}

    assert [
             {:patch, id,
              {:node, id, :el, %{background: {:color_gradient, [:white, :black], +0.0}}, :same}}
           ] =
             Patch.patch(assigned.id, node) |> Patch.encode() |> Patch.decode()
  end

  test "inserting a gradient subtree preserves its stops" do
    # The v9 insert_subtree assertion covered new descendants, not just a
    # set_attrs on an existing ID. Retained patches carry explicit child bodies.
    gradient = gradient([:red, :green, :blue], 0)
    child = el([key(:new), width(px(80)), height(fill()), Background.color(gradient)], none())
    peer = el([key(:kept), width(px(20)), height(fill()), Background.color(:white)], none())
    scene = fn kids -> row([width(px(100)), height(px(10))], kids) end

    {initial, state, _} =
      Emerge.Engine.encode_full(Emerge.Engine.diff_state_new(), scene.([peer]))

    {patch, _, assigned} = Emerge.Engine.diff_state_update(state, scene.([peer, child]))
    [full] = Patch.decode(initial)
    [op] = Patch.decode(patch)

    assert {:patch, _, {:node, _, :row, :same, [child: kept, child: {:node, _, :el, attrs, _}]}} =
             op

    assert is_integer(kept) and attrs.background == gradient
    opts = [width: 100, height: 10, otp_app: :emerge]
    want = EmergeSkia.TreeRenderer.render_to_pixels(assigned, opts, 5000)
    assert <<r, g, b, 255>> = binary_part(want, 60 * 4, 4)
    assert g > 245 and r < 10 and b < 10

    tree = EmergeSkia.Native.tree_new()
    assert {:ok, true} = EmergeSkia.Native.tree_upload(tree, Patch.encode(full))
    patch = Patch.encode(op)
    assert <<"EMRG", 11, _::binary>> = patch
    assert {:ok, wire} = EmergeSkia.Native.tree_patch_roundtrip(tree, patch)
    decoded = Serialization.decode(wire)
    assert [_, new] = decoded.children
    assert new.attrs.background == gradient
    assert EmergeSkia.TreeRenderer.render_to_pixels(decoded, opts, 5000) == want
  end
end
