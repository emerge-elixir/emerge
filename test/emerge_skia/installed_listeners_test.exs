defmodule EmergeSkia.InstalledListenersTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  # Receive the next callback, not the first matching one. Selective receives
  # alone can't distinguish move/enter or release/completion ordering.
  defp trace(expected) do
    actual =
      for _ <- expected do
        assert_receive {:application, message}, 1000
        message
      end

    assert actual == expected
  end

  defp box(attrs), do: el([width(px(40)), height(px(40)) | attrs], none())

  defp stroke(r, key, action, mods \\ []),
    do: EmergeSkia.send_input(r, {:key, {key, action, mods}})

  test "hover changes only the selected ancestry, surrounding ordinary mouse input" do
    {_, r} =
      Headless.mount({80, 40}, fn ->
        row(
          [
            Event.on_mouse_enter(:root_in),
            Event.on_mouse_leave(:root_out),
            Event.on_mouse_move(:root_move)
          ],
          [
            box([
              Event.on_mouse_move(:move),
              Event.on_mouse_enter(:in_a),
              Event.on_mouse_leave(:out_a),
              Event.on_mouse_down(:down_a),
              Event.on_mouse_up(:up_a),
              Event.on_click(:tap),
              Event.on_press(:press)
            ]),
            box([
              Event.on_mouse_enter(:in_b),
              Event.on_mouse_leave(:out_b),
              Event.on_mouse_up(:up_b)
            ])
          ]
        )
      end)

    Headless.pixels()
    a = %{x: 3.0, y: 7.0}
    assert :ok = Headless.move(r, 3, 7)
    trace([{:move, a}, {:root_in, a}, {:in_a, a}])
    assert :ok = Headless.button(r, :press, 3, 7)
    trace([{:down_a, a}])
    assert :ok = Headless.button(r, :release, 43, 7)
    trace([{:out_a, %{x: 43.0, y: 7.0}}, {:up_b, a}, {:in_b, a}])
    assert :ok = Headless.move(r, 44, 8)
    assert :ok = Headless.move(r, 3, 7)
    trace([{:out_b, %{x: -37.0, y: 7.0}}, {:move, a}, {:in_a, a}])
    for phase <- [:press, :release], do: assert(:ok = Headless.button(r, phase, 3, 7))
    trace([{:down_a, a}, {:up_a, a}, {:tap, a}, :press])
    assert :ok = EmergeSkia.send_input(r, {:pointer_enter, false})
    trace([{:root_out, a}, {:out_a, a}])

    for phase <- [:down, :up],
        do: assert(:ok = EmergeSkia.send_input(r, {:touch, {7, phase, {3, 7}}}))

    trace([{:tap, a}, :press])
    refute_receive {:application, _}, 30
    refute_received {:raw, _}
  end

  defp before_first_frame do
    alias Emerge.Config

    {:ok, r} =
      EmergeSkia.start(%Config{
        output: %Config.Headless{target: self(), size: {40, 40}},
        renderer: [api: :raster],
        input: [events: [:pointer_move, :pointer_button, :pointer_enter, :focus]],
        assets: [otp_app: :emerge]
      })

    on_exit(fn -> EmergeSkia.stop(r) end)
    :ok = EmergeSkia.set_input_target(r, self())
    :ok = Headless.move(r, 4, 6)
    assert_receive {:emerge_skia_event, {:cursor_pos, {4.0, 6.0}}}, 1000
    :ok = Headless.button(r, :press, 8, 3)
    assert_receive {:emerge_skia_event, {:cursor_button, {:left, 1, [], {8.0, 3.0}}}}, 1000
    r
  end

  defp first_frame(r) do
    EmergeSkia.upload_tree(
      r,
      box([
        Event.on_mouse_enter(:enter),
        Event.on_mouse_move(:move),
        Event.on_mouse_down(:down),
        Event.on_mouse_up(:up),
        Event.on_click(:click)
      ])
    )

    assert_receive {:emerge_skia_frame, _}, 1000
  end

  test "the first installation uses the last real pointer sample, not a replayed move or press" do
    r = before_first_frame()
    first_frame(r)
    p = %{x: 8.0, y: 3.0}
    assert_receive {:emerge_skia_event, {id, :mouse_enter, ^p}}, 1000
    :ok = Headless.button(r, :release, 8, 3)
    assert_receive {:emerge_skia_event, {:cursor_button, {:left, 0, [], {8.0, 3.0}}}}, 1000
    assert_receive {:emerge_skia_event, {^id, :mouse_up, ^p}}, 1000
    refute_receive {:emerge_skia_event, _}, 30
  end

  test "exit or blur before first install forgets the sample, even after regaining the window" do
    for {kind, raw} <- [pointer_enter: :cursor_entered, focus: :focused] do
      r = before_first_frame()

      for inside <- [false, true] do
        :ok = EmergeSkia.send_input(r, {kind, inside})
        assert_receive {:emerge_skia_event, {^raw, ^inside}}, 1000
      end

      first_frame(r)
      :ok = Headless.move(r, 10, 12)
      assert_receive {:emerge_skia_event, {:cursor_pos, {10.0, 12.0}}}, 1000
      p = %{x: 10.0, y: 12.0}
      assert_receive {:emerge_skia_event, {id, :mouse_move, ^p}}, 1000
      assert_receive {:emerge_skia_event, {^id, :mouse_enter, ^p}}, 1000
      refute_receive {:emerge_skia_event, _}, 30
    end
  end

  test "a kept leaf changes its interested parents without leaving and entering itself" do
    group = fn id, children ->
      row(
        [
          key(id),
          width(px(40)),
          height(px(40)),
          Event.on_mouse_enter({:enter, id}),
          Event.on_mouse_leave({:leave, id})
        ],
        children
      )
    end

    build = fn left, right ->
      kept =
        box([
          key(:leaf),
          Event.on_mouse_enter(:enter_leaf),
          Event.on_mouse_leave(:leave_leaf),
          Event.on_mouse_move(:move)
        ])

      row([], [group.(left, [kept]), group.(right, [])])
    end

    {v, r} = Headless.mount({80, 40}, fn -> build.(:a, :b) end)
    Headless.pixels()
    p = %{x: 3.0, y: 7.0}
    :ok = Headless.move(r, 3, 7)
    trace([{:move, p}, {:enter, :a, p}, {:enter_leaf, p}])
    send(v, {:scene, fn -> build.(:b, :a) end})
    # Leave uses A's departing frame, not its new position to the right.
    trace([{:leave, :a, p}, {:enter, :b, p}])
    refute_receive {:application, _}, 30
  end

  test "paragraph continuation moves share one hover owner; the empty line end is not part of it" do
    {_, r} =
      Headless.mount({80, 80}, fn ->
        paragraph(
          [
            width(px(64)),
            padding(4),
            Font.size(16),
            Font.family(:monospace),
            Event.on_mouse_move(:paper)
          ],
          [
            el(
              [
                padding(2),
                Event.on_mouse_move(:move),
                Event.on_mouse_enter(:enter),
                Event.on_mouse_leave(:leave)
              ],
              text("AAA BBB C")
            )
          ]
        )
      end)

    Headless.pixels()
    :ok = Headless.move(r, 8, 8)
    trace([{:move, %{x: 4.0, y: 4.0}}, {:enter, %{x: 4.0, y: 4.0}}])
    :ok = Headless.move(r, 48, 36)
    trace([{:move, %{x: 44.0, y: 32.0}}])
    :ok = Headless.move(r, 48, 8)
    trace([{:leave, %{x: 44.0, y: 4.0}}, {:paper, %{x: 48.0, y: 8.0}}])
    refute_receive {:application, _}, 30
  end

  test "a stationary scroll uses the departing row's coordinates without inventing motion" do
    build = fn pos ->
      column(
        [width(px(40)), height(px(40)), scrollbar_y(), scroll_y(pos)],
        for i <- 0..3 do
          box([
            key(i),
            Event.on_mouse_enter({:in, i}),
            Event.on_mouse_leave({:out, i}),
            Event.on_mouse_move({:move, i})
          ])
        end
      )
    end

    {v, r} = Headless.mount({40, 40}, fn -> build.(0.0) end)
    Headless.pixels()
    assert :ok = Headless.move(r, 3, 7)
    p = %{x: 3.0, y: 7.0}
    trace([{:move, 0, p}, {:in, 0, p}])
    send(v, {:scene, fn -> build.(1.0) end})
    trace([{:out, 0, p}, {:in, 3, p}])
    refute_receive {:application, _}, 30
    refute_received {:raw, _}
  end

  defp painted(rgb, x \\ 2) do
    Headless.pixels_matching(&(binary_part(&1, 4 * (38 * 80 + x), 4) == <<rgb::24, 255>>))
  end

  test "installed paint feedback merges by field; only real transitions send callbacks" do
    {_, r} =
      Headless.mount({80, 40}, fn ->
        row([], [
          el(
            [
              width(px(40)),
              height(px(40)),
              Background.color(:gray),
              Font.color(:black),
              Interactive.mouse_over([Background.color(:green), Font.underline()]),
              Interactive.focused([Background.color(:blue)]),
              Interactive.mouse_down([Background.color(:red)]),
              Event.on_key_down(:a, :key_a)
            ],
            text("Hi")
          ),
          box([Interactive.focused([Background.color(:yellow)]), Event.on_mouse_up(:up_b)])
        ])
      end)

    base = painted(0x808080)
    :ok = Headless.move(r, 4, 9)
    _green = painted(0x00FF00)
    :ok = stroke(r, :tab, :press)
    over_focus = painted(0x0000FF)
    :ok = Headless.button(r, :press, 4, 9)
    painted(0xFF0000)
    :ok = Headless.button(r, :release, 4, 9)
    assert painted(0x0000FF) == over_focus
    :ok = Headless.move(r, 44, 9)
    focus = painted(0x0000FF)

    refute focus == over_focus,
           "leave must remove the underline even though focus still supplies the blue fill"

    # The otherwise passive focus style on B is not a Tab stop.
    :ok = stroke(r, :tab, :press)
    :ok = stroke(r, :a, :press)
    trace([:key_a])
    :ok = EmergeSkia.send_input(r, {:focus, false})
    assert painted(0x808080) == base
    refute_receive {:application, _}, 30
    refute_received {:raw, _}
  end

  test "style-only mounts track presses independently of hover and of the release recipient" do
    build = fn id, hover ->
      row([], [
        box([
          key(id),
          Background.color(:gray),
          Interactive.mouse_over([Background.color(hover)]),
          Interactive.mouse_down([Background.color(:red)])
        ]),
        box([key(:neighbor), Event.on_mouse_up(:up)])
      ])
    end

    {v, r} = Headless.mount({80, 40}, fn -> build.(:original, :green) end)
    painted(0x808080)
    :ok = Headless.move(r, 3, 4)
    painted(0x00FF00)
    :ok = Headless.button(r, :press, 3, 4)
    painted(0xFF0000)
    :ok = Headless.move(r, 45, 6)
    painted(0x808080)
    :ok = Headless.button(r, :release, 45, 6)
    trace([{:up, %{x: 5.0, y: 6.0}}])
    :ok = Headless.move(r, 3, 4)
    painted(0x00FF00)
    send(v, {:scene, fn -> build.(:original, :blue) end})
    painted(0x0000FF)
    :ok = Headless.button(r, :press, 3, 4)
    painted(0xFF0000)
    send(v, {:scene, fn -> build.(:replacement, :yellow) end})
    painted(0xFFFF00)
    :ok = Headless.button(r, :release, 3, 4)
    :ok = EmergeSkia.send_input(r, {:pointer_enter, false})
    painted(0x808080)
    refute_receive {:application, _}, 30
    refute_received {:raw, _}
  end

  test "drag capture and ordinary mouse events keep independent recipients" do
    {_, r} =
      Headless.mount({80, 40}, fn ->
        row([], [
          box([Event.on_drag(:drag), Event.on_mouse_leave(:away), Event.on_mouse_down(:down)]),
          box([Event.on_mouse_enter(:over), Event.on_mouse_move(:move), Event.on_mouse_up(:up)])
        ])
      end)

    Headless.pixels()
    :ok = Headless.move(r, 2, 6)
    :ok = Headless.button(r, :press, 2, 6)
    trace([{:down, %{x: 2.0, y: 6.0}}, {:drag, %{phase: :start, x: 2.0, y: 6.0}}])
    :ok = Headless.move(r, 49, 8)

    trace([
      {:away, %{x: 49.0, y: 8.0}},
      {:move, %{x: 9.0, y: 8.0}},
      {:over, %{x: 9.0, y: 8.0}},
      {:drag, %{phase: :move, x: 49.0, y: 8.0}}
    ])

    :ok = Headless.button(r, :release, 50, 10)
    trace([{:up, %{x: 10.0, y: 10.0}}, {:drag, %{phase: :end, x: 50.0, y: 10.0}}])
    :ok = Headless.button(r, :release, 51, 9)
    trace([{:up, %{x: 11.0, y: 9.0}}])
    refute_receive {:application, _}, 30
  end

  test "a scrollbar owns its track, not the row beside it or a later ordinary release" do
    {_, r} =
      Headless.mount({40, 40}, fn ->
        column([width(px(40)), height(px(40)), scrollbar_y()], [
          box([
            Event.on_mouse_enter(:enter),
            Event.on_mouse_leave(:leave),
            Event.on_mouse_down(:down),
            Event.on_mouse_up(:up),
            Event.on_mouse_move(:move)
          ]),
          box([])
        ])
      end)

    Headless.pixels()
    p = %{x: 8.0, y: 7.0}
    :ok = Headless.move(r, 8, 7)
    trace([{:move, p}, {:enter, p}])
    :ok = Headless.move(r, 39, 7)
    trace([{:leave, %{x: 39.0, y: 7.0}}])
    :ok = Headless.button(r, :press, 39, 7)
    :ok = Headless.button(r, :release, 8, 7)
    trace([{:up, p}, {:enter, p}])
    :ok = Headless.button(r, :release, 8, 7)
    trace([{:up, p}])
    refute_receive {:application, _}, 30
  end

  test "a listenerless Nearby shield occludes and uncovers the stationary hover target" do
    build = fn shield ->
      overlay = if shield, do: [Nearby.in_front(box([Background.color(:blue)]))], else: []

      box([
        Background.color(:gray),
        Interactive.mouse_over([Background.color(:green)]),
        Event.on_mouse_move(:move),
        Event.on_mouse_enter(:in),
        Event.on_mouse_leave(:out) | overlay
      ])
    end

    {v, r} = Headless.mount({80, 40}, fn -> build.(false) end)
    painted(0x808080)
    :ok = Headless.move(r, 8, 3)
    p = %{x: 8.0, y: 3.0}
    trace([{:move, p}, {:in, p}])
    painted(0x00FF00)
    send(v, {:scene, fn -> build.(true) end})
    trace([{:out, p}])
    painted(0x0000FF)
    send(v, {:scene, fn -> build.(false) end})
    trace([{:in, p}])
    painted(0x00FF00)
    refute_receive {:application, _}, 30
    refute_received {:raw, _}
  end

  test "styled font ink and strike, border ink and stroke match independent authored frames" do
    size = [width(px(80)), height(px(40)), Border.width(3), Font.size(16)]
    base = [Background.color(:gray), Border.solid(), Border.color(:blue), Font.color(:white)]

    over = [
      Background.color(gradient([:white, :green])),
      Border.dashed(),
      Border.color(gradient([:yellow, :red])),
      Font.color(gradient([:black, :blue])),
      Font.strike()
    ]

    filled = fn attrs -> el(size ++ attrs, text("Mixture")) end

    expected = fn attrs ->
      EmergeSkia.TreeRenderer.render_to_pixels(
        filled.(attrs),
        [width: 80, height: 40, otp_app: :emerge],
        5_000
      )
    end

    plain = expected.(base)
    active = expected.(over)
    refute active == plain
    {_, r} = Headless.mount({80, 40}, fn -> filled.([Interactive.mouse_over(over) | base]) end)
    Headless.pixels_matching(&(&1 == plain))
    :ok = Headless.move(r, 7, 4)
    Headless.pixels_matching(&(&1 == active))
    :ok = EmergeSkia.send_input(r, {:pointer_enter, false})
    Headless.pixels_matching(&(&1 == plain))
    refute_receive {:application, _}, 30
  end

  test "a styled SVG tint, translucent group and shadow use the same paint as authored fields" do
    base = [Svg.color(:blue)]

    over = [
      Svg.color(gradient([:red, :yellow])),
      Transform.alpha(0.6),
      Border.shadow(color: :navy, offset: {2, 1}, blur: 3, size: 2)
    ]

    scene = fn attrs ->
      el(
        [width(px(80)), height(px(40)), Background.color(:white)],
        svg(
          [center_x(), center_y(), width(px(24)), height(px(24)) | attrs],
          "test_assets/gradient_mask.svg"
        )
      )
    end

    pixels = fn attrs ->
      EmergeSkia.TreeRenderer.render_to_pixels(
        scene.(attrs),
        [width: 80, height: 40, otp_app: :emerge],
        5_000
      )
    end

    plain = pixels.(base)
    active = pixels.(over)
    refute active == plain
    {_, r} = Headless.mount({80, 40}, fn -> scene.([Interactive.mouse_over(over) | base]) end)
    Headless.pixels_matching(&(&1 == plain))
    :ok = Headless.move(r, 40, 20)
    Headless.pixels_matching(&(&1 == active))
    :ok = Headless.move(r, 5, 3)
    Headless.pixels_matching(&(&1 == plain))
    refute_receive {:application, _}, 30
  end

  test "focused key slots respect declaration order, deduplicate repeats and finish after ordinary up" do
    build = fn id ->
      row([], [
        box([
          key(id),
          Event.on_key_down([key: :a, mods: [:ctrl], match: :all], :broad),
          Event.on_key_down([key: :a, mods: [:shift, :ctrl]], :narrow),
          Event.on_key_down(:tab, :not_tab),
          Event.on_key_up(:a, :plain_up),
          Event.on_key_up([key: :a, mods: [:ctrl], match: :all], :up),
          Event.on_key_press([key: :a, mods: [:ctrl], match: :all], :completed),
          Event.on_key_press(:b, :b)
        ]),
        box([
          key(:second),
          Event.on_focus(:second),
          Event.on_key_down(:enter, :not_enter),
          Event.on_press(:activate)
        ])
      ])
    end

    {v, r} = Headless.mount({80, 40}, fn -> build.(:first) end)
    Headless.pixels()
    assert :ok = stroke(r, :a, :release)
    assert :ok = stroke(r, :tab, :press)
    assert :ok = stroke(r, :a, :release)
    trace([:plain_up])
    mods = [:ctrl, :shift]
    for _ <- 1..2, do: assert(:ok = stroke(r, :a, :press, mods))
    assert :ok = stroke(r, :a, :release, mods)
    trace([:broad, :broad, :up, :completed])
    # A mismatched up clears a press, and reusing a numeric slot after a
    # remount cannot resurrect an incomplete press.
    assert :ok = stroke(r, :a, :press, mods)
    assert :ok = stroke(r, :a, :release)
    assert :ok = stroke(r, :a, :release, mods)
    trace([:broad, :plain_up, :up])
    assert :ok = stroke(r, :b, :press)
    assert :ok = stroke(r, :tab, :press)
    assert :ok = stroke(r, :enter, :press)
    trace([:second, :activate])
    assert :ok = stroke(r, :tab, :press)
    assert :ok = stroke(r, :b, :release)
    assert :ok = stroke(r, :b, :press)
    send(v, {:scene, fn -> build.(:replaced) end})
    Headless.pixels()
    for phase <- [:press, :release], do: assert(:ok = Headless.button(r, phase, 3, 7))
    assert :ok = stroke(r, :b, :release)
    assert :ok = stroke(r, :b, :press)
    assert :ok = stroke(r, :b, :release)
    trace([:b])
    refute_receive {:application, _}, 30
    refute_received {:raw, _}
  end
end
