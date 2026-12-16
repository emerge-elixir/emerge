defmodule Emerge.AnimationChangeTest do
  use ExUnit.Case, async: true
  use Emerge.UI

  alias Emerge.Engine.{AttrCodec, AttrValidation, Serialization}
  alias EmergeSkia.Native

  test "layout and paint transforms cannot be combined across lifecycle specs in one declaration" do
    for {layout, paint, name} <- [
          {scale(2), Transform.scale(1.5), "scale"},
          {rotate(90), Transform.rotate(45), "rotate"}
        ],
        [enter, other] <- [[layout, paint], [paint, layout]],
        next <- [
          other,
          Animation.animate([[other], [other]], 250, :linear),
          Animation.animate_exit([[other], [other]], 250, :linear)
        ],
        opening = Animation.animate_enter([[enter], [enter]], 250, :linear),
        attrs <- [[opening, next], [next, opening]] do
      assert_raise ArgumentError,
                   ~r/does not allow layout #{name}\/1 together with Transform.#{name}\/1/,
                   fn -> el(attrs, none()) end
    end
  end

  test "only exits normalize mixed corner variants, leaving uniform tables compact" do
    uniform = [Border.rounded(3)]
    corners = [Border.rounded_each(1, 2, 3, 4)]
    rows = List.duplicate(uniform, 31) ++ [corners, uniform]

    for animate <- [&Animation.animate/3, &Animation.animate_enter/3] do
      assert_raise ArgumentError, ~r/border_radius in the same variant/, fn ->
        el([animate.(rows, 300, :linear)], none())
      end
    end

    for frames <- [rows, Enum.reverse(rows), [corners, uniform], [uniform, uniform]] do
      attrs = el([Animation.animate_exit(frames, 300, :linear)], none()).attrs
      first = hd(attrs.animate_exit.keyframes)
      expected = if frames == [uniform, uniform], do: 3, else: {3, 3, 3, 3}
      assert first.border_radius == if(hd(frames) == corners, do: {1, 2, 3, 4}, else: expected)
      assert List.last(attrs.animate_exit.keyframes).border_radius == expected

      assert AttrCodec.decode_attrs(AttrCodec.encode_attrs(attrs)) ==
               Emerge.Engine.Tree.Attrs.strip_runtime_attrs(attrs)
    end
  end

  test "only exits mix uniform, xy, per-edge and mapped padding" do
    uniform = [padding(2)]
    xy = [padding_xy(5, 3)]
    edges = [padding_each(1, 2, 3, 4)]
    mapped = %{padding: %{top: 4, right: 3, bottom: 2, left: 1}}
    frames = List.duplicate(uniform, 30) ++ [xy, mapped, edges]
    attrs = el([Animation.animate_exit(frames, 320, :linear)], none()).attrs

    assert Enum.map(attrs.animate_exit.keyframes, & &1.padding) ==
             List.duplicate({2, 2, 2, 2}, 30) ++ [{3, 5, 3, 5}, {4, 3, 2, 1}, {1, 2, 3, 4}]

    assert AttrCodec.decode_attrs(AttrCodec.encode_attrs(attrs)) ==
             Emerge.Engine.Tree.Attrs.strip_runtime_attrs(attrs)

    for {frame, v} <- [{uniform, 2}, {mapped, mapped.padding}] do
      spec = Animation.animate_exit([frame, frame], 100, :linear)
      assert hd(el([spec], none()).attrs.animate_exit.keyframes).padding == v
    end

    for animate <- [&Animation.animate/3, &Animation.animate_enter/3],
        rows <- [[uniform, edges], [xy, uniform], [mapped, xy]] do
      assert_raise ArgumentError, ~r/padding in the same variant/, fn ->
        el([animate.(rows, 300, :linear)], none())
      end
    end
  end

  test "mixed border widths expand in edge order on exit only" do
    uniform = [Border.width(2), Border.rounded_each(4, 3, 2, 1)]
    sides = [Border.rounded(3), Border.width_each(1, 2, 3, 4)]
    rows = List.duplicate(uniform, 31) ++ [sides, uniform]
    attrs = el([Animation.animate_exit(rows, 300, :linear)], none()).attrs

    assert %{border_width: {2, 2, 2, 2}, border_radius: {4, 3, 2, 1}} =
             hd(attrs.animate_exit.keyframes)

    assert %{border_width: {1, 2, 3, 4}, border_radius: {3, 3, 3, 3}} =
             Enum.at(attrs.animate_exit.keyframes, -2)

    assert AttrCodec.decode_attrs(AttrCodec.encode_attrs(attrs)) ==
             Emerge.Engine.Tree.Attrs.strip_runtime_attrs(attrs)

    for animate <- [&Animation.animate/3, &Animation.animate_enter/3] do
      assert_raise ArgumentError, ~r/border_width in the same variant/, fn ->
        el([animate.([[Border.width(1)], [Border.width_each(1, 2, 3, 4)]], 100, :linear)], none())
      end
    end
  end

  test "a transform change policy still excludes the opposite static transform" do
    for {layout, paint} <- [{scale(2), Transform.scale(0.5)}, {rotate(90), Transform.rotate(-90)}],
        [target, other] <- [[layout, paint], [paint, layout]] do
      assert_raise ArgumentError, ~r/does not allow layout/, fn ->
        el([Animation.change([target], 100, :linear), other], none())
      end
    end
  end

  test "change keeps ordinary targets and independent field policies" do
    node =
      el(
        [
          Animation.change([width(fill())], 1000, :linear),
          Animation.change([height(px(60))], 200, :ease_out)
        ],
        none()
      )

    assert node.attrs.width == :fill
    assert node.attrs.height == {:px, 60}

    assert node.attrs.animate_change == %{
             width: %{duration: 1000, curve: :linear},
             height: %{duration: 200, curve: :ease_out}
           }

    assert AttrCodec.decode_attrs(AttrCodec.encode_attrs(node.attrs)) ==
             Emerge.Engine.Tree.Attrs.strip_runtime_attrs(node.attrs)
  end

  test "one change call assigns a shared policy to multiple attributes" do
    node = el([Animation.change([width(content()), height(px(60))], 1000, :linear)], text("S"))

    assert node.attrs.width == :content
    assert node.attrs.height == {:px, 60}

    assert node.attrs.animate_change == %{
             width: %{duration: 1000, curve: :linear},
             height: %{duration: 1000, curve: :linear}
           }
  end

  test "list entries keep last-write ordering within and across change calls" do
    ExUnit.CaptureIO.capture_io(:stderr, fn ->
      node =
        el(
          [
            Animation.change(
              [width(px(40)), width(fill()), height(px(60)), spacing(4), spacing_xy(8, 12)],
              1000,
              :linear
            ),
            Animation.change([height(px(80))], 200, :ease_out),
            width(px(70))
          ],
          none()
        )

      assert node.attrs.width == {:px, 70}
      assert node.attrs.height == {:px, 80}
      assert node.attrs.spacing_xy == {8, 12}
      refute Map.has_key?(node.attrs, :spacing)

      assert node.attrs.animate_change == %{
               height: %{duration: 200, curve: :ease_out},
               spacing_xy: %{duration: 1000, curve: :linear}
             }
    end)
  end

  test "empty change lists are no-ops and malformed lists fail eagerly" do
    assert el([Animation.change([], 1000, :linear)], none()).attrs == el([], none()).attrs

    for attrs <- [
          nil,
          width(fill()),
          %{width: :fill},
          [nil],
          [width(fill()), nil],
          [[width(fill())]]
        ] do
      assert_raise ArgumentError, fn -> Animation.change(attrs, 1000, :linear) end
    end

    assert_raise ArgumentError, fn -> Animation.change([], 0, :linear) end
    assert_raise ArgumentError, fn -> Animation.change([width(fill())], 1000, :invalid) end

    # Raw public attr tuples go through the same list validation.
    assert_raise ArgumentError, fn ->
      el([{:animate_change, {width(fill()), 1000, :linear}}], none())
    end

    assert_raise ArgumentError, ~r/cannot own the same field/, fn ->
      el(
        [
          Animation.animate([[height(px(20))], [height(px(60))]], 1000, :linear),
          Animation.change([width(fill()), height(px(60))], 1000, :linear)
        ],
        none()
      )
    end
  end

  test "plain attributes clear policies and spacing aliases obey last write" do
    warnings =
      ExUnit.CaptureIO.capture_io(:stderr, fn ->
        node =
          el(
            [
              Animation.change([width(fill())], 1000, :linear),
              width(px(70)),
              Animation.change([spacing_xy(10, 20)], 500, :linear),
              spacing(5)
            ],
            none()
          )

        refute Map.has_key?(node.attrs, :animate_change)
        refute Map.has_key?(node.attrs, :spacing_xy)
        assert node.attrs.spacing == 5
      end)

    assert warnings =~ "last value wins"

    node =
      el(
        [
          Animation.change([spacing(10)], 500, :linear),
          Animation.change([spacing_xy(20, 30)], 1000, :ease_in)
        ],
        none()
      )

    assert node.attrs.animate_change == %{spacing_xy: %{duration: 1000, curve: :ease_in}}
    refute Map.has_key?(node.attrs, :spacing)
  end

  test "each keyframe keeps the last spacing declaration before comparing fields" do
    for owner <- [:animate, :animate_enter, :animate_exit],
        rows <- [
          [[spacing(10), spacing_xy(-5, 6)], [spacing_xy(2, 3), spacing(4), nil]],
          [%{spacing_xy: {-5, 6}, spacing: nil}, [spacing(4), {:spacing_xy, nil}]]
        ] do
      spec = %{keyframes: rows, duration: 200, curve: :linear}
      attrs = %{owner => spec}
      normalized = el([{owner, spec}], none()).attrs[owner]
      assert normalized.keyframes == [%{spacing_xy: {-5, 6}}, %{spacing_xy: {4, 4}}]
      assert AttrCodec.decode_attrs(AttrCodec.encode_attrs(attrs)) == %{owner => normalized}
    end

    uniform = Animation.animate([[spacing_xy(5, 6), spacing(-2)], [spacing(8)]], 100, :linear)
    assert el([uniform], none()).attrs.animate.keyframes == [%{spacing: -2}, %{spacing: 8}]
  end

  test "spacing aliases cannot hide ambiguous maps, missing keys or another clock" do
    ambiguous = %{spacing: 1, spacing_xy: {2, 3}}

    assert_raise ArgumentError, ~r/keyframe 2 map cannot set both :spacing and :spacing_xy/, fn ->
      el([Animation.animate([[spacing(4)], ambiguous], 100, :linear)], none())
    end

    rows = [[spacing_xy(1, 2), spacing(3)], [spacing(4), spacing_xy(5, 6)]]

    assert_raise ArgumentError, ~r/keyframe 3 must use the same attribute set/, fn ->
      el([Animation.animate(rows ++ [[padding(5)]], 100, :linear)], none())
    end

    for key <- [spacing(7), spacing_xy(7, 8)] do
      assert_raise ArgumentError, ~r/animate and change cannot own the same field/, fn ->
        el([Animation.animate(rows, 100, :linear), Animation.change([key], 120, :linear)], none())
      end
    end
  end

  test "canonical policy collisions reject either owner order and late fields" do
    timing = %{duration: 500, curve: :linear}

    for {left, right} <- [
          {spacing(4), spacing_xy(8, 12)},
          {scale(2), Transform.scale(1.5)},
          {rotate(45), Transform.rotate(15)}
        ],
        [{a, _} = from, {b, _} = to] <- [[left, right], [right, left]] do
      # An already normalized map cannot contain two owners, even though
      # the builder resolves successive spacing declarations by list order.
      competing = Map.new([from, to]) |> Map.put(:animate_change, %{a => timing, b => timing})

      assert_raise ArgumentError, ~r/transform aliases/, fn ->
        AttrCodec.encode_attrs(competing)
      end

      regular = Animation.animate([[from], [from]], 1000, :linear)
      change = Animation.change([to], 500, :linear)

      for attrs <- [[regular, change], [change, regular]] do
        assert_raise ArgumentError, ~r/animate and change cannot own the same field/, fn ->
          el(attrs, none())
        end
      end

      late =
        Animation.animate([[Transform.alpha(1.0)], [Transform.alpha(0.5), from]], 1000, :linear)

      assert_raise ArgumentError, ~r/keyframe 2 must use the same attribute set/, fn ->
        el([change, late], none())
      end
    end
  end

  test "spacing aliases replace one policy while opacity and fill keep separate owners" do
    for [first, {field, value} = last] <- [
          [spacing(4), spacing_xy(8, 12)],
          [spacing_xy(8, 12), spacing(4)]
        ] do
      node =
        el(
          [Animation.change([first], 100, :linear), Animation.change([last], 200, :ease_in)],
          none()
        )

      assert Map.take(node.attrs, [:spacing, :spacing_xy]) == %{field => value}
      assert node.attrs.animate_change == %{field => %{duration: 200, curve: :ease_in}}
    end

    ink = Animation.animate([[Transform.alpha(0.0)], [Transform.alpha(1.0)]], 1000, :linear)
    width = Animation.change([width(fill())], 500, :linear)

    [a, b] =
      for attrs <- [[ink, width], [width, ink]] do
        node = el(attrs, none())

        assert %{
                 animate: %{duration: 1000},
                 animate_change: %{width: %{duration: 500}},
                 width: :fill
               } = node.attrs

        AttrCodec.encode_attrs(node.attrs)
      end

    assert a == b
  end

  test "invalid policies and conflicting owners fail before encoding" do
    for attr <- [nil, {:width, nil}, {:on_change, :event}],
        do: assert_raise(ArgumentError, fn -> Animation.change([attr], 1000, :linear) end)

    for duration <- [0, -1, :bad],
        do:
          assert_raise(ArgumentError, fn ->
            Animation.change([width(fill())], duration, :linear)
          end)

    for attrs <- [
          %{animate_change: %{width: %{duration: 1000, curve: :linear}}},
          %{width: :fill, animate_change: %{width: %{duration: 1000}}},
          %{
            spacing: 4,
            spacing_xy: {4, 4},
            animate_change: %{
              spacing: %{duration: 1, curve: :linear},
              spacing_xy: %{duration: 1, curve: :linear}
            }
          }
        ],
        do: assert_raise(ArgumentError, fn -> AttrCodec.encode_attrs(attrs) end)

    assert_raise ArgumentError, ~r/cannot own the same field/, fn ->
      el(
        [
          Animation.animate([[width(px(40))], [width(fill())]], 1000, :linear),
          Animation.change([width(fill())], 500, :linear)
        ],
        none()
      )
    end
  end

  test "changes preserve non-length compatibility checks" do
    before = %{padding: 4}

    after_attrs = %{
      padding: {1, 2, 3, 4},
      animate_change: %{padding: %{duration: 1000, curve: :linear}}
    }

    assert_raise ArgumentError, ~r/padding/, fn ->
      AttrValidation.validate_change_update!(before, after_attrs)
    end

    assert :ok =
             AttrValidation.validate_change_update!(%{width: {:px, 40}}, %{
               width: :fill,
               animate_change: %{width: %{duration: 1000, curve: :linear}}
             })
  end

  test "min/max stay static and are rejected as animation endpoints or change sources" do
    for field <- [:width, :height], bound <- [:min, :max] do
      value = {bound, {:px, 50}, :fill}
      node = el([{field, value}], none())
      assert node.attrs[field] == value

      assert AttrCodec.decode_attrs(AttrCodec.encode_attrs(%{field => value})) == %{
               field => value
             }

      for owner <- [:animate, :animate_enter, :animate_exit],
          frames <- [
            [%{field => value}, %{field => :fill}],
            [%{field => :fill}, %{field => value}]
          ] do
        assert_raise ArgumentError, ~r/cannot animate min\/max/, fn ->
          AttrCodec.encode_attrs(%{
            owner => %{keyframes: frames, duration: 1000, curve: :linear, repeat: :once}
          })
        end
      end

      assert_raise ArgumentError, ~r/cannot animate min\/max/, fn ->
        Animation.change([{field, value}], 1000, :linear)
      end

      assert_raise ArgumentError, ~r/cannot animate min\/max/, fn ->
        AttrValidation.validate_change_update!(%{field => value}, %{
          field => :fill,
          :animate_change => %{field => %{duration: 1000, curve: :linear}}
        })
      end
    end
  end

  test "public change policies survive EMRG native decoding and first mount is immediate" do
    node = el([Animation.change([width(px(70)), height(px(30))], 1000, :linear)], none())
    {binary, assigned} = Serialization.encode(node)
    assert {:ok, ^binary} = Native.tree_roundtrip(binary)
    resource = Native.tree_new()
    assert {:ok, true} = Native.tree_upload(resource, binary)
    assert {:ok, frames} = Native.tree_layout(resource, 600, 100, 1.0)
    id = Emerge.Engine.NodeId.encode(assigned.id)
    assert {^id, _x, _y, 70.0, 30.0} = Enum.find(frames, &(elem(&1, 0) == id))
  end
end
