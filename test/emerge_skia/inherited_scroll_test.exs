defmodule EmergeSkia.InheritedScrollTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.Engine.AttrCodec
  alias Emerge.TestSupport.Headless

  test "scroll configs merge by leaf and missing values stay absent on wire" do
    attrs =
      el(
        [
          Scroll.config(thumb: [color: :red, width: 6]),
          Scroll.config(thumb: :while_scrolling, hide_after: 40)
        ],
        none()
      ).attrs

    assert %{scroll_config: config} = AttrCodec.decode_attrs(AttrCodec.encode_attrs(attrs))

    assert config == %{
             {:thumb, :color} => color_rgba(255, 0, 0, 1.0),
             {:thumb, :width} => 6.0,
             {:thumb, :visibility} => :while_scrolling,
             hide_after: 40
           }

    refute Map.has_key?(el([Scroll.config()], none()).attrs, :scroll_config)

    for invalid <- [
          [thumb: [width: -2]],
          [fade: 60_001],
          [track: [color: :bogus]],
          [fade_ms: 10],
          [thumb: :hit_only],
          [rubber_band: 1],
          [fade: 0, fade: 10]
        ] do
      assert_raise ArgumentError, fn -> Scroll.config(invalid) end
    end
  end

  test "an ancestor-only policy edit emits one shallow record, not descendant copies" do
    alias Emerge.Engine.DiffState
    ports = [port(:left, []), port(:right, [])]
    view = fn attrs -> row(attrs, ports) end
    {plain, _, _} = DiffState.diff_and_encode(DiffState.new(), view.([]))
    {empty, _, _} = DiffState.diff_and_encode(DiffState.new(), view.([Scroll.config()]))
    assert empty == plain

    {wire, state, _} =
      DiffState.diff_and_encode(DiffState.new(), view.([Scroll.config(rubber_band: false)]))

    refute wire == plain

    for opts <- [[deceleration: :ios], []] do
      {patch, _, _} = DiffState.diff_and_encode(state, view.([Scroll.config(opts)]))
      assert <<"EMRG", 11, 1::64, 1::64, 1::32, 1::32, _::binary>> = patch
    end
  end

  defp port(id, attrs) do
    el(
      [
        key(id),
        width(px(60)),
        height(px(60)),
        scrollbar_y(),
        Background.color(:white),
        Event.on_scroll(id) | attrs
      ],
      el(
        [width(px(60)), height(px(260)), Background.color(:blue), Event.on_click({:body, id})],
        none()
      )
    )
  end

  defp pixel(p, w, x, y), do: binary_part(p, 4 * (w * y + x), 4)
  @red <<255, 0, 0, 255>>
  @blue <<0, 0, 255, 255>>
  @green <<0, 255, 0, 255>>
  @white <<255, 255, 255, 255>>
  defp click(r, x, y) do
    for phase <- [:press, :release], do: :ok = Headless.button(r, phase, x, y)
  end

  test "two ports inherit colors, gaps and timing independently; ancestor edits replace installed chrome" do
    build = fn color ->
      row(
        [
          Scroll.config(
            track: [visibility: :always, width: 8, gap: 2, color: :green],
            thumb: [color: color, width: 4, gap: 4],
            hide_after: 80,
            fade: 40
          )
        ],
        [
          port(:left, []),
          port(:right, [Scroll.config(thumb: :while_scrolling, track: :never)])
        ]
      )
    end

    {v, r} = Headless.mount({120, 60}, fn -> build.(:red) end)
    p = Headless.pixels()
    assert pixel(p, 120, 54, 10) == @red
    assert pixel(p, 120, 51, 40) == @green
    assert pixel(p, 120, 59, 40) == @blue
    assert pixel(p, 120, 114, 10) == @blue
    click(r, 59, 40)
    assert_receive {:application, {:body, :left, %{x: 59.0, y: 40.0}}}
    :ok = EmergeSkia.send_input(r, {:pointer_scroll, {{0, -20}, {80, 20}}})
    assert_receive {:application, {:right, %{y: 0.1}}}
    Headless.pixels_matching(&(pixel(&1, 120, 114, 12) == @red))
    Headless.pixels_matching(&(pixel(&1, 120, 114, 12) == @blue))
    send(v, {:scene, fn -> build.(:white) end})
    p = Headless.pixels_matching(&(pixel(&1, 120, 54, 10) == @white))
    assert pixel(p, 120, 114, 12) == @blue
    click(r, 114, 12)
    assert_receive {:application, {:body, :right, %{x: 54.0, y: 32.0}}}
  end

  test "changing a grabbed thumb from always to timed keeps the grip and does not jump" do
    build = fn mode, color, gap ->
      port(:pane, [
        Scroll.config(
          thumb: [visibility: mode, color: color, width: 5, gap: gap],
          track: :never,
          hide_after: 0,
          fade: 0
        )
      ])
    end

    {v, r} = Headless.mount({60, 60}, fn -> build.(:always, :red, 0) end)
    Headless.pixels()
    :ok = Headless.button(r, :press, 58, 8)
    send(v, {:scene, fn -> build.(:while_scrolling, :green, 6) end})
    p = Headless.pixels_matching(&(pixel(&1, 60, 51, 8) == @green))
    assert pixel(p, 60, 58, 8) == @blue
    refute_received {:application, {:pane, _}}
    :ok = Headless.move(r, 58, 26)
    assert_receive {:application, {:pane, %{y: 0.5}}}
    :ok = Headless.button(r, :release, 58, 26)
    Headless.pixels_matching(&(pixel(&1, 60, 51, 26) == @blue))
  end

  test "elastic edge moves the pixels without changing logical progress, then springs to rest" do
    {_, r} =
      Headless.mount({120, 60}, fn ->
        row([Scroll.config(thumb: :never, track: :never)], [
          port(:soft, [Scroll.config(rubber_band: true, deceleration: :ios)]),
          port(:hard, [])
        ])
      end)

    p = Headless.pixels()
    assert pixel(p, 120, 20, 5) == @blue
    :ok = Headless.contact(r, :touch, :down, 20, 10)
    :ok = Headless.contact(r, :touch, :move, 20, 55)
    p = Headless.pixels_matching(&(pixel(&1, 120, 20, 5) == @white))
    assert pixel(p, 120, 80, 5) == @blue
    :ok = Headless.contact(r, :touch, :up, 20, 55)
    Headless.pixels_matching(&(pixel(&1, 120, 20, 0) == @blue))
    refute_receive {:application, {:soft, _}}, 50
    click(r, 20, 10)
    assert_receive {:application, {:body, :soft, %{y: 10.0}}}
  end
end
