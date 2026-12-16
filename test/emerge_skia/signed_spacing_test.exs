defmodule EmergeSkia.SignedSpacingTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  import Emerge.TestSupport.BoxAssertions
  alias Emerge.TestSupport.Headless

  @size {80, 80}
  @red 0xFF0000FF
  @blue 0x0000FFFF
  @black 0x000000FF

  defp box(color, w \\ px(20), h \\ px(20)) do
    el([width(w), height(h), Background.color(color), Event.on_click(color)], none())
  end

  defp detached(build) do
    EmergeSkia.TreeRenderer.render_to_pixels(
      build.(),
      [otp_app: :emerge, width: 80, height: 80],
      5000
    )
  end

  defp axes(:row, x, y), do: {x, y}
  defp axes(:column, x, y), do: {y, x}
  defp stack(:row, a, children), do: row(a, children)
  defp stack(:column, a, children), do: column(a, children)
  defp wrap(:row, a, children), do: wrapped_row(a, children)
  defp wrap(:column, a, children), do: wrapped_column(a, children)

  for axis <- [:row, :column] do
    test "#{axis} gaps can overlap, coincide or run backwards on an installed frame" do
      axis = unquote(axis)

      scene = fn gap ->
        fn ->
          stack(axis, [spacing(gap), width(px(80)), height(px(80)), padding(20)], [
            box(:red),
            box(:blue)
          ])
        end
      end

      {pid, r} = Headless.mount(@size, scene.(-5), [:pointer_button])

      for {gap, start, at} <- [{-5, 35, 37}, {-20, 20, 25}, {-30, 10, 23}, {0, 40, 42}] do
        build = scene.(gap)
        if gap != -5, do: send(pid, {:scene, build})
        {x, y} = axes(axis, start, 20)
        expected = frame(@size, [{20, 20, 20, 20, @red}, {x, y, 20, 20, @blue}])
        assert Headless.pixels() == expected
        assert detached(build) == expected
        click(r, axes(axis, at + 0.25, 23.5), :blue, axes(axis, at - start + 0.25, 3.5))
      end
    end

    test "wrapped #{axis} fits two exactly, then overlaps the next group on the cross axis" do
      axis = unquote(axis)
      {gx, gy} = axes(axis, -5, -8)

      scene = fn size ->
        fn ->
          {w, h} = axes(axis, size, 80)

          wrap(axis, [width(px(w)), height(px(h)), spacing_xy(gx, gy)], [
            box(:red),
            box(:blue),
            box(:black)
          ])
        end
      end

      {pid, r} = Headless.mount(@size, scene.(35), [:pointer_button])

      for {size, positions} <- [{35, [{15, 0}, {0, 12}]}, {34, [{0, 12}, {0, 24}]}] do
        build = scene.(size)
        if size == 34, do: send(pid, {:scene, build})

        boxes =
          Enum.zip_with([{0, 0} | positions], [@red, @blue, @black], fn {u, v}, color ->
            {x, y} = axes(axis, u, v)
            {x, y, 20, 20, color}
          end)

        expected = frame(@size, boxes)
        assert Headless.pixels() == expected
        assert detached(build) == expected
        {_, cross} = List.last(positions)
        click(r, axes(axis, 16.0, cross + 2.0), :black, axes(axis, 16.0, 2.0))
      end
    end
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy}: mixed exit gaps change line breaks before even placement" do
      scene = fn fields ->
        fn ->
          column([width(fill()), height(fill())], [
            wrapped_row([key(:group), width(px(50)), space_evenly() | fields], [
              box(:red),
              box(:blue),
              box(:black)
            ])
          ])
        end
      end

      target = [spacing_xy(-4, -6)]
      keys = [[spacing_xy(9, 8), spacing(0)], [spacing(3) | target], target]
      build = scene.([spacing(12), Animation.animate_exit(keys, 600, :linear)])

      start =
        frame(@size, [{0, 0, 20, 20, @red}, {0, 32, 20, 20, @blue}, {0, 64, 20, 20, @black}])

      last = frame(@size, [{0, 0, 20, 20, @red}, {30, 0, 20, 20, @blue}, {0, 14, 20, 20, @black}])
      assert detached(build) == start
      assert detached(scene.(target)) == last
      {pid, _} = Headless.mount(@size, build, [], unsupported_features: unquote(policy))
      Headless.pixels_matching(&(&1 == start))
      send(pid, {:scene, fn -> column([width(fill()), height(fill())], []) end})
      assert Headless.pixels() == start
      Headless.pixels_matching(&(&1 == last))
      Headless.pixels_matching(&(&1 == frame(@size, [])))
    end

    test "#{policy}: animation uses the winning gap in each row on mount and patch" do
      scene = fn rows ->
        fn ->
          row([width(fill()), height(fill()), Animation.animate(rows, 160, :linear)], [
            box(:red),
            box(:blue)
          ])
        end
      end

      a = [spacing_xy(2, 9), spacing(-5)]
      b = [spacing(-2), spacing_xy(8, 12)]
      forward = scene.([a, b])
      reverse = scene.([b, a])
      overlap = frame(@size, [{0, 0, 20, 20, @red}, {15, 0, 20, 20, @blue}])
      apart = frame(@size, [{0, 0, 20, 20, @red}, {28, 0, 20, 20, @blue}])
      assert detached(forward) == overlap
      assert detached(reverse) == apart

      {pid, r} =
        Headless.mount(@size, forward, [:pointer_button], unsupported_features: unquote(policy))

      assert Headless.pixels() == overlap
      Headless.pixels_matching(&(&1 == apart))
      click(r, {30.0, 4.0}, :blue, {2.0, 4.0})
      send(pid, {:scene, reverse})
      Headless.pixels_matching(&(&1 == overlap))
      click(r, {17.0, 4.0}, :blue, {2.0, 4.0})
    end
  end

  test "fill reclaims the gap, while space_evenly replaces it after allocation" do
    build = fn extra ->
      fn ->
        row([width(px(80)), height(px(20)), spacing(-6) | extra], [
          box(:red, fill()),
          box(:blue, px(20), px(12))
        ])
      end
    end

    for {extra, w} <- [{[], 66}, {[space_evenly()], 60}] do
      scene = build.(extra)
      expected = frame(@size, [{0, 0, w, 20, @red}, {60, 0, 20, 12, @blue}])
      assert detached(scene) == expected
      fresh(@size, scene, expected)
    end
  end

  test "text column blocks use the signed vertical gap even above the content origin" do
    build = fn ->
      text_column([width(px(80)), height(px(80)), spacing_xy(4, -26)], [box(:red), box(:blue)])
    end

    expected = frame(@size, [{0, 0, 20, 20, @red}, {0, -6, 20, 20, @blue}])
    assert detached(build) == expected
    {_, r} = Headless.mount(@size, build, [:pointer_button])
    assert Headless.pixels() == expected
    click(r, {2.0, 2.0}, :blue, {2.0, 8.0})
  end
end
