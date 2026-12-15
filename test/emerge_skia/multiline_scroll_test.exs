defmodule EmergeSkia.MultilineScrollTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  @value "AAAA\nBB\nCCC\nD\nE\nFF\nGG\nHHHH"
  @green <<0, 255, 0, 255>>
  @white <<255, 255, 255, 255>>
  defp sample(p, x, y), do: binary_part(p, (96 * y + x) * 4, 4)
  defp wheel(r, dx, dy), do: EmergeSkia.send_input(r, {:pointer_scroll, {{dx, dy}, {6, 12}}})
  defp keypress(r, k), do: EmergeSkia.send_input(r, {:key, {k, :press, []}})
  defp commit(r), do: EmergeSkia.send_input(r, {:text_commit, {"!", []}})

  defp click(r, x, y) do
    for phase <- [:press, :release], do: assert(:ok == Headless.button(r, phase, x, y))
  end

  defp field(y, value \\ @value) do
    Input.multiline(
      [
        width(px(80)),
        height(px(48)),
        padding(4),
        Font.size(14),
        Font.family(:monospace),
        Background.color(:white),
        scrollbar_x(),
        scrollbar_y(),
        scroll_y(y),
        Scroll.config(thumb: [visibility: :always, color: :green, width: 5], track: :never),
        Event.on_scroll(:field),
        Event.on_change(:change)
      ],
      value
    )
  end

  defp still(tree) do
    EmergeSkia.TreeRenderer.render_to_pixels(
      tree,
      [width: 96, height: 64, otp_app: :emerge],
      5000
    )
  end

  defp installed(r, tree) do
    expected = still(tree)
    assert Headless.pixels_matching(&(&1 == expected))
    assert {:ok, ^expected} = EmergeSkia.render_to_pixels(r)
    expected
  end

  test "media and single-line scrollbar refusals preserve the installed editor and revision" do
    {:ok, renderer} =
      EmergeSkia.start(%Emerge.Config{
        output: %Emerge.Config.Headless{target: self(), size: {96, 64}},
        renderer: [api: :raster],
        assets: [otp_app: :emerge]
      })

    on_exit(fn -> EmergeSkia.stop(renderer) end)
    editor = field(0.0)
    {state, _} = EmergeSkia.upload_tree(renderer, editor)
    before = installed(renderer, editor)

    for axes <- [[scrollbar_x()], [scrollbar_y()], [scrollbar_x(), scrollbar_y()]],
        {tree, reason} <- [
          {image(axes, "test_assets/alpha_grid.png"), ~r/image and SVG scrollbars/},
          {svg(axes, "test_assets/single_axis_wide.svg"), ~r/image and SVG scrollbars/},
          {Input.text(axes, "abc"), ~r/single-line inputs reveal the caret/}
        ] do
      assert_raise RuntimeError, reason, fn -> still(tree) end
      assert_raise RuntimeError, reason, fn -> EmergeSkia.patch_tree(renderer, state, tree) end
      assert {:ok, ^before} = EmergeSkia.render_to_pixels(renderer)
    end

    EmergeSkia.patch_tree(renderer, state, field(1.0))
    refute installed(renderer, field(1.0)) == before
  end

  test "wheel and thumb move wrapped ink and installed picks, without moving the editor" do
    {pid, r} = Headless.mount({96, 64}, fn -> field(0.0) end)
    first = installed(r, field(0.0))
    assert sample(first, 77, 6) == @green
    assert sample(first, 77, 42) == @white
    assert :ok = wheel(r, 0, -200)
    assert_receive {:application, {:field, %{x: +0.0, y: 1.0}}}
    last = installed(r, field(1.0))
    assert sample(last, 77, 6) == @white
    assert sample(last, 77, 42) == @green
    send(pid, {:scene, fn -> field(1.0) end})
    Headless.accepted_state(pid, 2)
    assert :ok = Headless.button(r, :press, 77, 40)
    assert :ok = Headless.move(r, 77, 2)
    assert :ok = Headless.button(r, :release, 77, 2)
    assert_receive {:application, {:field, %{y: +0.0}}}
    installed(r, field(0.0))
    assert :ok = wheel(r, 0, -200)
    assert_receive {:application, {:field, %{y: 1.0}}}
    installed(r, field(1.0))
    click(r, 4, 40)
    assert :ok = commit(r)
    assert_receive {:application, {:change, "AAAA\nBB\nCCC\nD\nE\nFF\nGG\n!HHHH"}}
  end

  test "manual scrolling survives focus; moving the caret reveals it without emitting a scroll" do
    {_, r} = Headless.mount({96, 64}, fn -> field(0.0) end)
    installed(r, field(0.0))
    assert :ok = keypress(r, :tab)
    Headless.pixels_matching(&(sample(&1, 77, 42) == @green))
    refute_received {:application, {:field, _}}
    assert :ok = wheel(r, 0, 200)
    assert_receive {:application, {:field, %{y: +0.0}}}
    installed(r, field(0.0))
    assert :ok = keypress(r, :arrow_left)
    Headless.pixels_matching(&(sample(&1, 77, 42) == @green))
    refute_received {:application, {:field, _}}
    assert :ok = commit(r)
    assert_receive {:application, {:change, "AAAA\nBB\nCCC\nD\nE\nFF\nGG\nHHH!H"}}
  end

  test "enabling vertical scrolling preserves an already revealed caret and keeps progress on blur" do
    scene = fn axes ->
      Input.multiline(
        [
          width(px(80)),
          height(px(48)),
          padding(4),
          Font.size(14),
          Font.family(:monospace),
          Background.color(:white),
          Scroll.config(thumb: [visibility: :always, color: :green]),
          Event.on_scroll(:field) | axes
        ],
        @value
      )
    end

    {pid, r} = Headless.mount({96, 64}, fn -> scene.([]) end)
    first = installed(r, scene.([]))
    assert :ok = keypress(r, :tab)
    bottom = Headless.pixels_matching(&(&1 != first))
    send(pid, {:scene, fn -> scene.([scrollbar_y()]) end})
    enabled = Headless.pixels_matching(&(sample(&1, 77, 42) == @green))

    for y <- 4..43 do
      at = 96 * y * 4
      assert binary_part(enabled, at, 60 * 4) == binary_part(bottom, at, 60 * 4)
    end

    assert :ok = EmergeSkia.send_input(r, {:focus, false})
    installed(r, scene.([scrollbar_y(), scroll_y(1.0)]))
    refute_received {:application, {:field, _}}
  end

  test "touch panning a vertical field defers the caret and does not change its value" do
    scene = fn y ->
      Input.multiline(
        [
          width(px(80)),
          height(px(48)),
          scrollbar_y(),
          scroll_y(y),
          Scroll.config(rubber_band: false, thumb: :always),
          Event.on_change(:change),
          Event.on_scroll(:pan)
        ],
        @value
      )
    end

    {_, r} = Headless.mount({96, 64}, fn -> scene.(0.0) end)
    first = installed(r, scene.(0.0))
    assert :ok = Headless.contact(r, :touch, :down, 20, 42)
    assert Headless.pixels() == first
    assert :ok = Headless.contact(r, :touch, :move, 20, 6)
    assert_receive {:application, {:pan, %{y: y}}} when y > 0.0
    refute installed(r, scene.(y)) == first
    assert :ok = Headless.contact(r, :touch, :up, 20, 6)
    refute_received {:application, {:change, _}}
  end

  test "a nested editor bubbles at its limit and a shorter replacement drops the bars" do
    scene = fn value ->
      column([width(fill()), height(fill()), scrollbar_y(), Event.on_scroll(:page)], [
        field(0.0, value),
        el([height(px(120)), width(fill()), Background.color(:red)], none())
      ])
    end

    {pid, r} = Headless.mount({96, 64}, fn -> scene.(@value) end)
    installed(r, scene.(@value))
    assert :ok = wheel(r, 0, -200)
    assert_receive {:application, {:field, %{y: 1.0}}}
    Headless.pixels_matching(&(sample(&1, 77, 42) == @green))
    assert :ok = wheel(r, 0, -10)
    assert_receive {:application, {:page, %{y: y}}} when y > 0.0
    assert :ok = wheel(r, 0, 200)
    assert_receive {:application, {:field, %{y: +0.0}}}
    assert :ok = wheel(r, 0, 200)
    assert_receive {:application, {:page, %{y: +0.0}}}
    send(pid, {:scene, fn -> scene.("a") end})
    short = installed(r, scene.("a"))
    assert sample(short, 77, 6) == @white
    assert :ok = wheel(r, 0, -10)
    assert_receive {:application, {:page, _}}
    refute_received {:application, {:field, _}}
  end

  test "horizontal scrolling reveals the other half of an oversized glyph and moves its midpoint" do
    scene = fn x ->
      Input.multiline(
        [
          width(px(12)),
          height(px(64)),
          Font.size(44),
          Font.align_right(),
          Background.color(:white),
          scrollbar_x(),
          scroll_x(x),
          Event.on_change(:edit),
          Event.on_scroll(:horizontal)
        ],
        "W"
      )
    end

    {_, r} = Headless.mount({96, 64}, fn -> scene.(0.0) end)
    first = installed(r, scene.(0.0))
    assert :ok = wheel(r, -100, 0)
    assert_receive {:application, {:horizontal, %{x: 1.0, y: +0.0}}}
    last = installed(r, scene.(1.0))
    refute first == last
    click(r, 5, 10)
    assert :ok = commit(r)
    assert_receive {:application, {:edit, "W!"}}
  end
end
