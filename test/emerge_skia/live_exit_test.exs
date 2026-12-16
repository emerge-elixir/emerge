defmodule EmergeSkia.LiveExitTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp strip(show?, policy, base \\ 24) do
    departed =
      if show? do
        [
          el(
            [
              key(:card),
              width(px(base)),
              height(fill()),
              Background.color(:red),
              Event.on_press(:card)
              | List.wrap(policy)
            ],
            text("bye")
          )
        ]
      else
        []
      end

    strip_with(departed)
  end

  defp strip_with(departed) do
    row(
      [width(fill()), height(fill())],
      departed ++
        [
          el(
            [
              key(:peer),
              width(fill()),
              height(fill()),
              Background.color(:blue),
              Event.on_click(:peer)
            ],
            none()
          )
        ]
    )
  end

  defp run(:regular, rows), do: Animation.animate(rows, 640, :linear, :loop)
  defp run(:entrance, rows), do: Animation.animate_enter(rows, 640, :linear, :loop)

  defp ink(p, x), do: binary_part(p, x * 4, 4)

  test "a regular paint card can depart under the permissive policy" do
    regular =
      Animation.animate(
        [[Background.color(:green)], [Background.color(:green)]],
        500,
        :linear,
        :loop
      )

    exit = Animation.animate_exit([[Transform.alpha(1)], [Transform.alpha(0)]], 250, :linear)

    {pid, _} =
      Headless.mount({80, 16}, fn -> strip(true, [regular, exit]) end, [],
        unsupported_features: :warn_and_skip
      )

    assert ink(Headless.pixels(), 23) == <<0, 255, 0, 255>>
    send(pid, {:scene, fn -> strip(false, []) end})

    Headless.pixels_matching(fn p ->
      case ink(p, 23) do
        <<0, g, 0, a>> -> a in 15..230 and g > 0
        _ -> false
      end
    end)

    Headless.pixels_matching(&(ink(&1, 1) == <<0, 0, 255, 255>>))
  end

  defp color_exit(fields, destination \\ :green) do
    exit =
      Animation.animate_exit(
        [[Background.color(:red)], [Background.color(destination)]],
        400,
        :linear
      )

    card = el([key(:card), width(px(24)), height(fill()), exit | fields], none())
    strip_with([card])
  end

  defp detached(tree) do
    EmergeSkia.TreeRenderer.render_to_pixels(
      tree,
      [otp_app: :emerge, width: 80, height: 16],
      5000
    )
  end

  defp exit_after_rejected_patch(
         policy,
         tree,
         valid,
         invalid \\ :unknown,
         reason \\ ~r/unsupported named color unknown/
       ) do
    first = detached(tree.(valid))

    assert_raise RuntimeError, reason, fn ->
      detached(tree.(invalid))
    end

    {:ok, renderer} =
      EmergeSkia.start(%Emerge.Config{
        output: %Emerge.Config.Headless{target: self(), size: {80, 16}},
        renderer: [api: :raster, unsupported_features: policy],
        assets: [otp_app: :emerge]
      })

    on_exit(fn -> EmergeSkia.stop(renderer) end)
    {state, accepted} = EmergeSkia.upload_tree(renderer, tree.(valid))
    assert hd(accepted.children).attrs.animate_exit
    assert Headless.pixels() == first

    assert_raise RuntimeError, reason, fn ->
      EmergeSkia.patch_tree(renderer, state, tree.(invalid))
    end

    assert {:ok, ^first} = EmergeSkia.render_to_pixels(renderer)
    EmergeSkia.patch_tree(renderer, state, strip(false, []))
    assert Headless.pixels() == first
    first
  end

  defp clear_to_green(policy, tree) do
    first = exit_after_rejected_patch(policy, tree, :green)
    assert ink(first, 0) == <<0, 0, 0, 0>>

    Headless.pixels_matching(fn p ->
      case ink(p, 0) do
        <<0, g, 0, a>> when a in 50..220 -> abs(g - a * a / 255) <= 1
        _ -> false
      end
    end)
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} fades in missing outer and inner shadows without fading the box" do
      outer = Border.shadow(offset: {16, 0}, blur: 0, color: :red)
      inner = Border.inner_shadow(offset: {4, 0}, blur: 0, color: :blue)

      exit =
        Animation.animate_exit(
          [[Border.glow(:white, 3)], [inner, outer], [inner, outer]],
          600,
          :linear
        )

      scene = fn fields ->
        card =
          el(
            [key(:card), width(px(24)), height(px(16)), Background.color(:green) | fields],
            none()
          )

        row([width(fill()), height(fill())], [card])
      end

      first = detached(scene.([]))
      last = detached(scene.([outer, inner]))
      assert detached(scene.([exit])) == first

      {pid, _} =
        Headless.mount({80, 16}, fn -> scene.([exit]) end, [],
          unsupported_features: unquote(policy)
        )

      Headless.pixels_matching(&(&1 == first))
      send(pid, {:scene, fn -> row([width(fill()), height(fill())], []) end})
      assert Headless.pixels() == first

      mid =
        Headless.pixels_matching(fn p ->
          case ink(p, 30) do
            <<r, 0, 0, r>> when r in 40..210 -> true
            _ -> false
          end
        end)

      assert ink(mid, 10) == <<0, 255, 0, 255>>
      assert <<0, g, b, 255>> = ink(mid, 1)
      assert (g + b) in 254..256 and b in 40..210
      Headless.pixels_matching(&(&1 == last))
      Headless.pixels_matching(&(&1 == :binary.copy(<<0>>, 80 * 16 * 4)))
    end

    test "#{policy} validates later shadow colors and retries from the installed gradient" do
      tree = fn color ->
        start = Border.inner_shadow(offset: {8, 0}, blur: 0, color: gradient([:red, :red]))

        target =
          Border.inner_shadow(offset: {8, 0}, blur: 0, color: gradient([:blue, color, :blue]))

        exit =
          Animation.animate_exit(
            [[Border.glow(:white, 2)], [target, Border.shadow()]],
            600,
            :linear
          )

        strip_with([el([key(:card), width(px(24)), height(fill()), start, exit], none())])
      end

      first = exit_after_rejected_patch(unquote(policy), tree, :blue)
      assert ink(first, 1) == <<255, 0, 0, 255>>

      Headless.pixels_matching(fn p ->
        case ink(p, 1) do
          <<r, 0, b, 255>> when b in 40..210 -> (r + b) in 254..256
          _ -> false
        end
      end)
    end

    test "#{policy} a turning row fill keeps its local share and content cap" do
      panel = fn fields ->
        strip_with([
          el(
            [
              key(:card),
              width({:min, content(), fill(2)}),
              height(px(8)),
              Background.color(:green) | fields
            ],
            el([width(px(30)), height(px(6)), Background.color(:red)], none())
          )
        ])
      end

      target = [rotate(90), padding(2)]
      exit = Animation.animate_exit([[rotate(10), padding(1)], target, target], 600, :linear)
      tree = panel.([exit])
      first = detached(panel.([]))
      last = detached(panel.(target))
      assert detached(tree) == first
      assert ink(first, 30) == <<0, 0, 255, 255>>
      # The turned box occupies 8 px across, but its local share is 30 + 4.
      assert ink(last, 33) == <<0, 0, 0, 0>>
      assert ink(last, 34) == <<0, 0, 255, 255>>

      {pid, _} =
        Headless.mount({80, 16}, fn -> tree end, [], unsupported_features: unquote(policy))

      assert Headless.pixels() == first
      send(pid, {:scene, fn -> strip_with([]) end})
      assert Headless.pixels() == first
      Headless.pixels_matching(&(&1 == last))
      Headless.pixels_matching(&(ink(&1, 0) == <<0, 0, 255, 255>>))
    end

    test "#{policy} a turning paragraph fills its column and measures its own height" do
      scene = fn cards ->
        column(
          [width(px(40)), height(px(80))],
          cards ++
            [el([key(:peer), width(fill()), height(fill()), Background.color(:blue)], none())]
        )
      end

      panel = fn size, fields ->
        scene.([
          paragraph(
            [key(:card), width(size), height(content()), Background.color(:red) | fields],
            [text("Hi Hi Hi Hi")]
          )
        ])
      end

      render = fn tree ->
        EmergeSkia.TreeRenderer.render_to_pixels(
          tree,
          [otp_app: :emerge, width: 40, height: 80],
          5000
        )
      end

      target = [rotate(90), Font.size(10), padding(2)]

      exit =
        Animation.animate_exit(
          [[rotate(45), Font.size(9), padding(1)], target, target],
          600,
          :linear
        )

      tree = panel.(fill(0.5), [Font.size(8), exit])
      first = render.(panel.(fill(), [Font.size(8)]))
      last = render.(panel.(fill(), target))
      assert render.(tree) == first
      assert ink(first, 39 * 40) == <<0, 0, 255, 255>>
      refute ink(last, 39 * 40) == <<0, 0, 255, 255>>
      assert ink(last, 40 * 40) == <<0, 0, 255, 255>>

      {pid, _} =
        Headless.mount({40, 80}, fn -> tree end, [], unsupported_features: unquote(policy))

      assert Headless.pixels() == first
      send(pid, {:scene, fn -> scene.([]) end})
      assert Headless.pixels() == first
      Headless.pixels_matching(&(&1 == last))
      Headless.pixels_matching(&(ink(&1, 0) == <<0, 0, 255, 255>>))
    end

    test "#{policy} a turning row child fills the row height without scaling it twice" do
      scene = fn w, h, fields ->
        strip_with([
          el([key(:card), width(px(w)), height(h), Background.color(:red) | fields], none())
        ])
      end

      target = [rotate(90), width(px(6)), scale(2)]

      exit =
        Animation.animate_exit(
          [[rotate(45), width(px(1)), scale(1)], target, target],
          600,
          :linear
        )

      tree = scene.(10, fill(2), [exit])
      first = detached(scene.(10, fill(), []))
      last = detached(scene.(6, fill(), [rotate(90), scale(2)]))
      assert detached(tree) == first
      assert ink(first, 10) == <<0, 0, 255, 255>>
      assert ink(last, 15) == <<255, 0, 0, 255>>
      assert ink(last, 16) == <<0, 0, 255, 255>>

      {pid, _} =
        Headless.mount({80, 16}, fn -> tree end, [], unsupported_features: unquote(policy))

      assert Headless.pixels() == first
      send(pid, {:scene, fn -> strip_with([]) end})
      assert Headless.pixels() == first
      Headless.pixels_matching(&(&1 == last))
      Headless.pixels_matching(&(ink(&1, 0) == <<0, 0, 255, 255>>))
    end

    test "#{policy} a badge measures both content dimensions as its padding and angle change" do
      scene = fn fields ->
        strip_with([
          el(
            [key(:badge), width(content()), height(content()), Background.color(:green) | fields],
            el([width(px(10)), height(px(4)), Background.color(:red)], none())
          )
        ])
      end

      target = [rotate(90), padding(2)]
      exit = Animation.animate_exit([[rotate(45), padding(1)], target, target], 600, :linear)
      tree = scene.([exit])
      first = detached(scene.([]))
      last = detached(scene.(target))
      assert detached(tree) == first
      assert ink(first, 9) == <<255, 0, 0, 255>>
      assert ink(last, 7) == <<0, 255, 0, 255>>
      assert ink(last, 8) == <<0, 0, 255, 255>>

      {pid, _} =
        Headless.mount({80, 16}, fn -> tree end, [], unsupported_features: unquote(policy))

      assert Headless.pixels() == first
      send(pid, {:scene, fn -> strip_with([]) end})
      assert Headless.pixels() == first
      Headless.pixels_matching(&(&1 == last))
      Headless.pixels_matching(&(ink(&1, 0) == <<0, 0, 255, 255>>))
    end

    test "#{policy} a turning wrapped column repacks its content width at each height" do
      scene = fn h, fields ->
        cells =
          Enum.map([:red, :green, :red], fn c ->
            el([width(px(6)), height(px(5)), Background.color(c)], none())
          end)

        strip_with([
          wrapped_column([key(:card), width(content()), height(px(h)) | fields], cells)
        ])
      end

      target = [height(px(10)), rotate(90)]
      exit = Animation.animate_exit([[height(px(5)), rotate(45)], target, target], 600, :linear)
      tree = scene.(15, [exit])
      first = detached(scene.(15, []))
      last = detached(scene.(10, [rotate(90)]))
      assert detached(tree) == first
      assert ink(first, 8) == <<0, 0, 255, 255>>
      refute ink(last, 8) == <<0, 0, 255, 255>>

      {pid, _} =
        Headless.mount({80, 16}, fn -> tree end, [], unsupported_features: unquote(policy))

      assert Headless.pixels() == first
      send(pid, {:scene, fn -> strip_with([]) end})
      assert Headless.pixels() == first
      Headless.pixels_matching(&(&1 == last))
      Headless.pixels_matching(&(ink(&1, 0) == <<0, 0, 255, 255>>))
    end

    test "#{policy} layout rotation measures the wrapped content height at the exiting width" do
      leading =
        el([key(:leading), width(fill()), height(fill()), Background.color(:green)], none())

      scene = fn w, fields ->
        strip_with([
          leading,
          paragraph(
            [
              key(:card),
              width(px(w)),
              height(content()),
              Font.size(8),
              Background.color(:red) | fields
            ],
            [text("Hi Hi Hi Hi")]
          )
        ])
      end

      target = [width(px(22)), rotate(90)]
      exit = Animation.animate_exit([[width(px(8)), rotate(-45)], target, target], 600, :linear)
      tree = scene.(46, [exit])
      first = detached(scene.(46, []))
      last = detached(scene.(22, [rotate(90)]))
      assert detached(tree) == first
      refute last == detached(scene.(46, [rotate(90)]))

      {pid, _} =
        Headless.mount({80, 16}, fn -> tree end, [], unsupported_features: unquote(policy))

      assert Headless.pixels() == first
      send(pid, {:scene, fn -> strip_with([leading]) end})
      assert Headless.pixels() == first
      Headless.pixels_matching(&(&1 == last))
      Headless.pixels_matching(&(ink(&1, 41) == <<0, 0, 255, 255>>))
    end

    test "#{policy} layout rotation and local pixel dimensions share a scaled exit" do
      scene = fn w, h, fields ->
        strip_with([
          el([key(:card), width(px(w)), height(px(h)), Background.color(:red) | fields], none())
        ])
      end

      target = [rotate(90), width(px(8)), height(px(12)), scale(2)]

      exit =
        Animation.animate_exit(
          [[width(px(4)), height(px(2)), scale(1), rotate(0)], target, target],
          600,
          :linear
        )

      tree = scene.(12, 6, [rotate(45), exit])
      first = detached(scene.(12, 6, [rotate(45)]))
      last = detached(scene.(8, 12, [rotate(90), scale(2)]))
      assert detached(tree) == first
      assert ink(first, 20) == <<0, 0, 255, 255>>
      assert ink(last, 20) == <<255, 0, 0, 255>>

      {pid, _} =
        Headless.mount({80, 16}, fn -> tree end, [], unsupported_features: unquote(policy))

      assert Headless.pixels() == first
      send(pid, {:scene, fn -> strip_with([]) end})
      assert Headless.pixels() == first
      Headless.pixels_matching(&(&1 == last))
      Headless.pixels_matching(&(ink(&1, 0) == <<0, 0, 255, 255>>))
    end

    test "#{policy} a layout turn exit reserves the rotated footprint from the displayed angle" do
      scene = fn fields ->
        strip_with([
          el([key(:card), width(px(16)), height(px(8)), Background.color(:red) | fields], none())
        ])
      end

      exit = Animation.animate_exit([[rotate(18)], [rotate(450)], [rotate(450)]], 600, :linear)
      tree = scene.([rotate(360), exit])
      start = detached(scene.([]))
      last = detached(scene.([rotate(90)]))
      assert detached(tree) == start
      assert ink(start, 12) == <<255, 0, 0, 255>>
      assert ink(last, 12) == <<0, 0, 255, 255>>

      {pid, _} =
        Headless.mount({80, 16}, fn -> tree end, [], unsupported_features: unquote(policy))

      assert Headless.pixels() == start
      send(pid, {:scene, fn -> strip_with([]) end})
      assert Headless.pixels() == start
      Headless.pixels_matching(&(&1 == last))
      Headless.pixels_matching(&(ink(&1, 0) == <<0, 0, 255, 255>>))
    end

    test "#{policy} a rejected layout turn patch preserves the combined scale and color exit" do
      scene = fn color ->
        target = fn ink -> [rotate(-90), scale(2), Background.color(ink)] end
        rows = List.duplicate(target.(:green), 32) ++ [target.(color)]
        exit = Animation.animate_exit(rows, 600, :linear)

        strip_with([
          el([key(:card), width(px(8)), height(px(6)), Background.color(:red), exit], none())
        ])
      end

      first = exit_after_rejected_patch(unquote(policy), scene, :green)
      assert ink(first, 10) == <<0, 0, 255, 255>>

      target =
        detached(
          strip_with([
            el(
              [
                key(:card),
                width(px(8)),
                height(px(6)),
                rotate(-90),
                scale(2),
                Background.color(:green)
              ],
              none()
            )
          ])
        )

      Headless.pixels_matching(&(&1 == target))
    end

    test "#{policy} layout scale exits move the fill peer from the installed scale" do
      scene = fn fields ->
        strip_with([
          el([key(:card), width(px(24)), height(px(8)), Background.color(:red) | fields], none())
        ])
      end

      exit = Animation.animate_exit([[scale(0.25)], [scale(2)], [scale(2)]], 600, :linear)
      tree = scene.([scale(1.5), exit])
      start = detached(scene.([scale(1.5)]))
      last = detached(scene.([scale(2)]))
      assert detached(tree) == start
      assert ink(start, 36) == <<0, 0, 255, 255>>
      assert ink(last, 36) == <<255, 0, 0, 255>>

      {pid, _} =
        Headless.mount({80, 16}, fn -> tree end, [], unsupported_features: unquote(policy))

      assert Headless.pixels() == start
      send(pid, {:scene, fn -> strip_with([]) end})
      assert Headless.pixels() == start
      Headless.pixels_matching(&(&1 == last))
      Headless.pixels_matching(&(ink(&1, 0) == <<0, 0, 255, 255>>))
    end

    test "#{policy} rejects an out-of-range final layout scale without dropping the exit" do
      scene = fn last ->
        rows = List.duplicate([scale(2)], 32) ++ [[scale(last)]]
        exit = Animation.animate_exit(rows, 600, :linear)

        strip_with([
          el([key(:card), width(px(24)), height(fill()), Background.color(:red), exit], none())
        ])
      end

      exit_after_rejected_patch(
        unquote(policy),
        scene,
        2,
        65_537,
        ~r/animated layout scale outside supported range/
      )

      Headless.pixels_matching(&(ink(&1, 36) == <<255, 0, 0, 255>>))
    end

    test "#{policy} exits from inherited typography and preserves a child's overrides" do
      scene = fn fields ->
        row(
          [
            width(fill()),
            height(fill()),
            Font.size(10),
            Font.letter_spacing(-1),
            Font.word_spacing(2),
            Font.color(:red)
          ],
          [
            row([key(:group) | fields], [
              text("Hi a"),
              el(
                [Font.size(9), Font.letter_spacing(0), Font.word_spacing(0), Font.color(:blue)],
                text("fix")
              )
            ])
          ]
        )
      end

      target = [Font.size(14), Font.letter_spacing(1), Font.word_spacing(-1), Font.color(:green)]

      keys = [
        [Font.size(30), Font.letter_spacing(4), Font.word_spacing(4), Font.color(:white)],
        target,
        target
      ]

      tree = scene.([Animation.animate_exit(keys, 600, :linear)])
      start = detached(scene.([]))
      last = detached(scene.(target))
      assert detached(tree) == start
      assert start != last

      {pid, _} =
        Headless.mount({80, 16}, fn -> tree end, [], unsupported_features: unquote(policy))

      Headless.pixels_matching(&(&1 == start))

      send(
        pid,
        {:scene,
         fn -> row([width(fill()), height(fill()), Font.size(20), Font.color(:black)], []) end}
      )

      assert Headless.pixels() == start
      Headless.pixels_matching(&(&1 == last))
    end

    test "#{policy} a rejected final key preserves the signed spacing exit and its peer" do
      scene = fn name ->
        first = [spacing(3), Background.color(:red)]
        last = [spacing_xy(-4, 6), Background.color(:red)]

        rows =
          List.duplicate(first, 16) ++
            List.duplicate(last, 16) ++ [[Background.color(name), spacing(-4)]]

        strip_with([
          row(
            [
              key(:group),
              height(fill()),
              spacing_xy(2, 6),
              Background.color(:red),
              Animation.animate_exit(rows, 640, :linear)
            ],
            [
              el([width(px(10)), height(fill()), Background.color(:green)], none()),
              el([width(px(10)), height(fill()), Background.color(:yellow)], none())
            ]
          )
        ])
      end

      first = exit_after_rejected_patch(unquote(policy), scene, :red)
      assert ink(first, 10) == <<255, 0, 0, 255>>
      assert ink(first, 21) == <<255, 255, 0, 255>>

      Headless.pixels_matching(fn p ->
        ink(p, 6) == <<255, 255, 0, 255>> and ink(p, 15) == <<255, 255, 0, 255>> and
          ink(p, 16) == <<0, 0, 255, 255>>
      end)
    end

    test "#{policy} padding and border exits reflow the child and its fill peer together" do
      scene = fn fields ->
        strip_with([
          el(
            [key(:card), Background.color(:red), Border.color(:yellow) | fields],
            el([width(px(10)), height(px(4)), Background.color(:green)], none())
          )
        ])
      end

      start = [padding_each(1, 2, 1, 3), Border.width_each(0, 1, 2, 1)]
      target = [padding_xy(6, 2), Border.width(2)]
      rows = [[padding(8), Border.width(4)], target, [Border.width(2), padding_each(2, 6, 2, 6)]]
      tree = scene.([Animation.animate_exit(rows, 600, :linear) | start])
      first = detached(scene.(start))
      last = detached(scene.(target))
      assert detached(tree) == first

      {pid, _} =
        Headless.mount({80, 16}, fn -> tree end, [], unsupported_features: unquote(policy))

      Headless.pixels_matching(&(&1 == first))
      send(pid, {:scene, fn -> strip_with([]) end})
      assert Headless.pixels() == first
      Headless.pixels_matching(&(&1 == last))
      gone = detached(strip_with([]))
      Headless.pixels_matching(&(&1 == gone))
    end

    test "#{policy} preserves a long padding exit across a rejected patch" do
      scene = fn name ->
        keys = [padding(1), Background.color(:red)]
        last = [Background.color(name), padding_each(3, 2, 1, 6)]

        rows =
          List.duplicate(keys, 16) ++
            List.duplicate([Background.color(:red), padding_each(3, 2, 1, 6)], 16) ++ [last]

        strip_with([
          el(
            [
              key(:card),
              width(px(24)),
              height(fill()),
              Background.color(:red),
              Animation.animate_exit(rows, 640, :linear)
            ],
            el([width(fill()), height(fill()), Background.color(:green)], none())
          )
        ])
      end

      first = exit_after_rejected_patch(unquote(policy), scene, :red)
      assert ink(first, 0) == <<0, 255, 0, 255>>

      Headless.pixels_matching(fn p ->
        binary_part(p, 4 * (8 * 80 + 5), 8) == <<255, 0, 0, 255, 0, 255, 0, 255>>
      end)
    end

    test "#{policy} moves a fill peer with the exiting content box and keeps its padding" do
      scene = fn fields ->
        card =
          el(
            [
              key(:card),
              padding_each(1, 2, 1, 3),
              Background.color(:red),
              Border.color(:yellow) | fields
            ],
            el([width(px(10)), height(px(4)), Background.color(:green)], none())
          )

        strip_with([card])
      end

      start = Border.width_each(0, 1, 2, 1)
      last = Border.width_each(2, 4, 2, 6)
      exit = Animation.animate_exit([[Border.width(8)], [last], [last]], 600, :linear)
      tree = scene.([exit, Interactive.mouse_over([start])])
      first = detached(scene.([]))
      shown = detached(scene.([start]))
      target = detached(scene.([last]))
      assert detached(tree) == first

      {pid, renderer} =
        Headless.mount({80, 16}, fn -> tree end, [], unsupported_features: unquote(policy))

      Headless.pixels_matching(&(&1 == first))
      Headless.move(renderer, 5, 3)
      Headless.pixels_matching(&(&1 == shown))
      send(pid, {:scene, fn -> strip_with([]) end})
      assert Headless.pixels() == shown
      Headless.pixels_matching(&(&1 == target))
      gone = detached(strip_with([]))
      Headless.pixels_matching(&(&1 == gone))
    end

    test "#{policy} retains installed widths after a rejected border color and retries" do
      tree = fn name ->
        keys = [Border.width(1), Border.color(:red)]
        target = [Border.color(name), Border.width_each(2, 0, 0, 5)]
        exit = Animation.animate_exit(List.duplicate(keys, 32) ++ [target], 600, :linear)

        strip_with([
          el(
            [
              key(:card),
              width(px(24)),
              height(fill()),
              Background.color(:green),
              Border.width(1),
              Border.color(:yellow),
              exit
            ],
            none()
          )
        ])
      end

      first = exit_after_rejected_patch(unquote(policy), tree, :red)
      assert ink(first, 0) == <<255, 255, 0, 255>>

      Headless.pixels_matching(fn p ->
        binary_part(p, 4 * (8 * 80 + 4), 8) == <<255, 0, 0, 255, 0, 255, 0, 255>>
      end)
    end

    test "#{policy} pairs displayed corners independently without moving the peer" do
      scene = fn fields ->
        strip_with([
          el(
            [
              key(:card),
              width(px(24)),
              height(px(16)),
              Background.color(:red),
              Border.width_each(1, 2, 3, 1),
              Border.color(:yellow),
              Border.glow(:green, 2) | fields
            ],
            none()
          )
        ])
      end

      source = Border.rounded_each(0, 7, 0, 7)
      target = Border.rounded_each(7, 0, 7, 0)
      exit = Animation.animate_exit([[Border.rounded(3)], [target], [target]], 500, :linear)
      tree = scene.([exit, Interactive.mouse_over([source])])
      first = detached(scene.([]))
      shown = detached(scene.([source]))
      last = detached(scene.([target]))
      assert detached(tree) == first

      {pid, renderer} =
        Headless.mount({80, 16}, fn -> tree end, [], unsupported_features: unquote(policy))

      Headless.pixels_matching(&(&1 == first))
      Headless.move(renderer, 10, 8)
      Headless.pixels_matching(&(&1 == shown))
      send(pid, {:scene, fn -> strip_with([]) end})
      assert Headless.pixels() == shown
      Headless.pixels_matching(&(&1 == last))
      gone = detached(strip_with([]))
      Headless.pixels_matching(&(&1 == gone))
    end

    test "#{policy} validates later corner exits before replacing an installed square" do
      tree = fn name ->
        keys = [Border.rounded(8), Border.color(:red)]
        target = [Border.color(name), Border.rounded_each(8, 0, 0, 8)]
        exit = Animation.animate_exit(List.duplicate(keys, 32) ++ [target], 600, :linear)

        strip_with([
          el([key(:card), width(px(24)), height(fill()), Background.color(:green), exit], none())
        ])
      end

      first = exit_after_rejected_patch(unquote(policy), tree, :red)
      assert ink(first, 0) == <<0, 255, 0, 255>>

      Headless.pixels_matching(fn p ->
        ink(p, 0) == <<0, 0, 0, 0>> and ink(p, 10) == <<0, 255, 0, 255>>
      end)
    end

    test "#{policy} turns and scales a departing card around its center without moving its peer" do
      fields = fn turn, zoom ->
        [
          Transform.rotate(turn),
          Transform.scale(zoom),
          Background.color(gradient([:red, :yellow]))
        ]
      end

      card = fn attrs ->
        el([key(:card), width(px(24)), height(px(16)), Event.on_click(:card) | attrs], none())
      end

      still = fn turn, zoom -> detached(strip_with([card.(fields.(turn, zoom))])) end
      dest = fields.(450, 0.5)
      exit = Animation.animate_exit([fields.(-80, 2), dest, dest], 500, :linear)

      scene =
        strip_with([card.([exit, Interactive.mouse_over(fields.(360, 1)) | fields.(0, 0.75)])])

      first = still.(0, 0.75)
      shown = still.(360, 1)
      last = still.(450, 0.5)
      assert detached(scene) == first

      {pid, renderer} =
        Headless.mount({80, 16}, fn -> scene end, [], unsupported_features: unquote(policy))

      Headless.pixels_matching(&(&1 == first))
      Headless.move(renderer, 10, 8)
      Headless.pixels_matching(&(&1 == shown))
      send(pid, {:scene, fn -> strip_with([]) end})
      assert Headless.pixels() == shown
      Headless.pixels_matching(&(&1 == last))
      gone = detached(strip_with([]))
      Headless.pixels_matching(&(&1 == gone))
    end

    test "#{policy} exits from the inherited hover gradient rather than a new parent color" do
      source = Font.color(gradient([:red, :yellow, :red], 0))
      target = Font.color(gradient([:blue, :cyan], 90))
      exit = Animation.animate_exit([[Font.color(:green)], [target]], 500, :linear)

      scene = fn parent, fields ->
        kids = if fields, do: [el([key(:card) | fields], text("Hello"))], else: []
        row([width(fill()), height(fill()) | parent], kids)
      end

      attrs = [Font.color(:black), Interactive.mouse_over([source])]
      first = detached(scene.([source], []))

      {pid, r} =
        Headless.mount({80, 16}, fn -> scene.(attrs, [exit]) end, [],
          unsupported_features: unquote(policy)
        )

      assert Headless.pixels() == detached(scene.(attrs, [exit]))
      Headless.move(r, 10, 5)
      Headless.pixels_matching(&(&1 == first))
      send(pid, {:scene, fn -> scene.([Font.color(:white)], nil) end})
      assert Headless.pixels() == first

      Headless.pixels_matching(fn pixels ->
        Enum.any?(for(<<r, _, b, 255 <- pixels>>, do: {r, b}), fn {r, b} ->
          b in 40..210 and (r + b) in 254..256
        end)
      end)

      Headless.pixels_matching(&(&1 == :binary.copy(<<0>>, 80 * 16 * 4)))
    end

    test "#{policy} checks the last typography key before replacing the installed policy" do
      frame = fn color ->
        [Font.size(13), Font.letter_spacing(-1), Font.word_spacing(2), Font.color(color)]
      end

      strip = fn fields ->
        strip_with([el([key(:card), height(fill()) | fields], text("Hi a"))])
      end

      scene = fn name ->
        keys = List.duplicate(frame.(:green), 32) ++ [frame.(name)]
        strip.([Font.size(9), Animation.animate_exit(keys, 600, :linear)])
      end

      exit_after_rejected_patch(unquote(policy), scene, :green)
      target = detached(strip.(frame.(:green)))
      Headless.pixels_matching(&(&1 == target))
    end

    test "#{policy} validates later font stops and retains the accepted revision for retry" do
      scene = fn name ->
        exit =
          Animation.animate_exit(
            [[Font.color(:green)], [Font.color(gradient([name, :cyan], 90))]],
            450,
            :linear
          )

        strip_with([
          el([key(:card), width(px(24)), height(fill()), Font.color(:red), exit], text("Hi"))
        ])
      end

      exit_after_rejected_patch(unquote(policy), scene, :blue)
      Headless.pixels_matching(&(ink(&1, 0) == <<0, 0, 255, 255>>))
    end

    test "#{policy} starts a border exit from clear and does not change the inset" do
      scene = fn name ->
        exit = Animation.animate_exit([[Border.color(:red)], [Border.color(name)]], 450, :linear)

        card =
          el(
            [key(:card), width(px(24)), height(fill()), Border.width(2), exit],
            el([width(fill()), height(fill()), Background.color(:white)], none())
          )

        strip_with([card])
      end

      mid = clear_to_green(unquote(policy), scene)

      assert ink(mid, 2 * 80 + 2) == <<255, 255, 255, 255>>
      assert ink(mid, 24) == <<0, 0, 255, 255>>
      Headless.pixels_matching(&(ink(&1, 0) == <<0, 0, 255, 255>>))
    end

    test "#{policy} crossfades the installed hover border while the background changes" do
      ramp = Border.color(gradient([:red, :yellow, :red], 0))
      target = Border.color(gradient([:blue, :cyan], 90))

      exit =
        Animation.animate_exit(
          [[Border.color(:green), Background.color(:green)], [Background.color(:white), target]],
          500,
          :linear
        )

      fields = [Border.color(:black), Interactive.mouse_over([ramp]), exit]

      scene = fn extra ->
        strip_with([
          el(
            [
              key(:card),
              width(px(24)),
              height(fill()),
              Border.width(3),
              Background.color(:black) | extra
            ],
            none()
          )
        ])
      end

      shown = detached(scene.([ramp]))

      {pid, r} =
        Headless.mount({80, 16}, fn -> scene.(fields) end, [],
          unsupported_features: unquote(policy)
        )

      assert Headless.pixels() == detached(scene.(fields))
      Headless.move(r, 10, 5)
      Headless.pixels_matching(&(&1 == shown))
      send(pid, {:scene, fn -> strip(false, []) end})
      assert Headless.pixels() == shown

      Headless.pixels_matching(fn p ->
        case ink(p, 10) do
          <<r, _, b, 255>> when b in 40..210 ->
            <<x, x, x, 255>> = ink(p, 8 * 80 + 10)
            (r + b) in 254..256 and abs(x - b) <= 1

          _ ->
            false
        end
      end)

      Headless.pixels_matching(&(ink(&1, 0) == <<0, 0, 255, 255>>))
    end

    test "#{policy} starts a background exit from clear, not its authored red key" do
      clear_to_green(unquote(policy), &color_exit([], &1))

      Headless.pixels_matching(&(ink(&1, 0) == <<0, 0, 255, 255>>))
    end

    test "#{policy} crossfades different stop counts from the installed hover gradient" do
      source = Background.color(gradient([:red, :yellow, :red], 0))
      target = Background.color(gradient([:blue, :cyan], 90))
      exit = Animation.animate_exit([[source], [target]], 480, :linear)
      fields = [Background.color(:white), Interactive.mouse_over([source]), exit]
      card = fn attrs -> el([key(:card), width(px(24)), height(fill()) | attrs], none()) end
      scene = strip_with([card.(fields)])
      front = detached(strip_with([card.([source])]))

      {pid, r} =
        Headless.mount({80, 16}, fn -> scene end, [], unsupported_features: unquote(policy))

      assert Headless.pixels() == detached(scene)
      Headless.move(r, 10, 5)
      Headless.pixels_matching(&(&1 == front))
      send(pid, {:scene, fn -> strip(false, []) end})
      assert Headless.pixels() == front

      Headless.pixels_matching(fn p ->
        case ink(p, 10) do
          <<r, _, b, 255>> when b in 40..210 -> (r + b) in 254..256
          _ -> false
        end
      end)

      Headless.pixels_matching(&(ink(&1, 0) == <<0, 0, 255, 255>>))
    end

    test "#{policy} validates later gradient stops and keeps the accepted color for retry" do
      tree = fn name -> color_exit([Background.color(:blue)], gradient([name, :yellow], 0)) end
      exit_after_rejected_patch(unquote(policy), tree, :red)

      Headless.pixels_matching(fn p ->
        case ink(p, 8) do
          <<r, _, b, 255>> when r in 40..210 -> (r + b) in 254..256
          _ -> false
        end
      end)
    end

    test "#{policy} shrinks and recolors from the installed regular key" do
      regular = run(:regular, [[Background.color(:green)], [Background.color(:green)]])

      exit =
        Animation.animate_exit(
          [
            [Background.color(:red), width(px(60)), Transform.alpha(0)],
            [width(px(0)), Transform.alpha(0), Background.color(:white)]
          ],
          480,
          :linear
        )

      scene = strip(true, [regular, exit])
      first = detached(scene)
      assert ink(first, 22) == <<0, 255, 0, 255>>

      {pid, _} =
        Headless.mount({80, 16}, fn -> scene end, [], unsupported_features: unquote(policy))

      assert Headless.pixels() == first
      send(pid, {:scene, fn -> strip(false, []) end})
      assert Headless.pixels() == first

      Headless.pixels_matching(fn p ->
        case ink(p, 1) do
          <<r, a, r, a>> when a in 80..195 and r > 0 -> ink(p, 21) == <<0, 0, 255, 255>>
          _ -> false
        end
      end)

      Headless.pixels_matching(&(ink(&1, 0) == <<0, 0, 255, 255>>))
    end

    test "#{policy} blends from installed hover ink after the route is gone" do
      scene =
        color_exit([Background.color(:white), Interactive.mouse_over([Background.color(:blue)])])

      {pid, r} =
        Headless.mount({80, 16}, fn -> scene end, [], unsupported_features: unquote(policy))

      assert Headless.pixels() == detached(scene)
      Headless.move(r, 10, 5)
      Headless.pixels_matching(&(ink(&1, 10) == <<0, 0, 255, 255>>))
      send(pid, {:scene, fn -> strip(false, []) end})

      Headless.pixels_matching(fn p ->
        case ink(p, 10) do
          <<0, g, b, 255>> when g in 40..210 -> (g + b) in 254..256
          _ -> false
        end
      end)

      Headless.pixels_matching(&(ink(&1, 10) == <<0, 0, 255, 255>>))
    end

    for kind <- [:regular, :entrance] do
      test "#{policy} freezes the displayed #{kind} pixel width for a paint-only cut" do
        spec = run(unquote(kind), [[width(px(20))], [width(px(44))]])
        exit = Animation.animate_exit([[Transform.alpha(1)], [Transform.alpha(0)]], 480, :linear)

        {pid, _} =
          Headless.mount({80, 16}, fn -> strip(true, [exit, spec], 4) end, [],
            unsupported_features: unquote(policy)
          )

        Headless.pixels_matching(fn p ->
          ink(p, 25) == <<255, 0, 0, 255>> and ink(p, 40) == <<0, 0, 255, 255>>
        end)

        send(pid, {:scene, fn -> strip(false, []) end})

        Headless.pixels_matching(fn p ->
          case ink(p, 19) do
            <<a, 0, 0, a>> when a in 20..220 -> ink(p, 45) == <<0, 0, 255, 255>>
            _ -> false
          end
        end)

        Headless.pixels_matching(&(ink(&1, 1) == <<0, 0, 255, 255>>))
      end
    end

    test "#{policy} shrinks the departing slot before its fill peer takes the released pixels" do
      exit =
        Animation.animate_exit(
          [[width(px(80)), Transform.alpha(1)], [width(px(2)), Transform.alpha(0)]],
          550,
          :linear
        )

      {pid, r} =
        Headless.mount({80, 16}, fn -> strip(true, exit) end, [:pointer_button],
          unsupported_features: unquote(policy)
        )

      assert ink(Headless.pixels(), 23) == <<255, 0, 0, 255>>
      send(pid, {:scene, fn -> strip(false, []) end})

      Headless.pixels_matching(fn p ->
        case ink(p, 4) do
          <<a, 0, 0, a>> when a in 80..195 -> ink(p, 21) == <<0, 0, 255, 255>>
          _ -> false
        end
      end)

      for phase <- [:press, :release], do: Headless.button(r, phase, 1, 1)
      assert_receive {:raw, {:pointer_button, {:left, :release, [], _}}}
      refute_received {:application, :card}
      Headless.pixels_matching(&(ink(&1, 0) == <<0, 0, 255, 255>>))
      for phase <- [:press, :release], do: Headless.button(r, phase, 6, 6)
      assert_receive {:application, {:peer, %{x: 6.0, y: 6.0}}}
    end

    test "#{policy} fades an interrupted change from the displayed offset" do
      exit = Animation.animate_exit([[Transform.alpha(1)], [Transform.alpha(0)]], 350, :linear)

      card = fn x ->
        strip(true, [Animation.change([Transform.move_x(x)], 900, :linear), exit])
      end

      {pid, _} =
        Headless.mount({80, 16}, fn -> card.(0) end, [], unsupported_features: unquote(policy))

      assert ink(Headless.pixels(), 0) == <<255, 0, 0, 255>>
      send(pid, {:scene, fn -> card.(20) end})

      Headless.pixels_matching(fn p ->
        ink(p, 0) == <<0, 0, 0, 0>> and ink(p, 10) == <<255, 0, 0, 255>>
      end)

      send(pid, {:scene, fn -> strip(false, []) end})

      Headless.pixels_matching(fn p ->
        case ink(p, 18) do
          <<r, 0, 0, r>> -> r in 20..220 and ink(p, 0) == <<0, 0, 0, 0>>
          _ -> false
        end
      end)

      Headless.pixels_matching(&(ink(&1, 1) == <<0, 0, 255, 255>>))
    end

    test "#{policy} keeps a fading removal in layout without its press route" do
      exit =
        Animation.animate_exit(
          [[Transform.move_x(0), Transform.alpha(1)], [Transform.move_x(10), Transform.alpha(0)]],
          450,
          :linear
        )

      {pid, r} =
        Headless.mount({80, 16}, fn -> strip(true, exit) end, [:pointer_button],
          unsupported_features: unquote(policy)
        )

      assert ink(Headless.pixels(), 23) == <<255, 0, 0, 255>>
      for edge <- [:press, :release], do: Headless.button(r, edge, 18, 8)
      assert_receive {:application, :card}
      assert_receive {:raw, {:pointer_button, {:left, :release, [], _}}}
      send(pid, {:scene, fn -> strip(false, exit) end})

      Headless.pixels_matching(fn p ->
        <<_, _, _, a>> = ink(p, 23)
        ink(p, 1) == <<0, 0, 0, 0>> and a in 15..230 and ink(p, 50) == <<0, 0, 255, 255>>
      end)

      for edge <- [:press, :release], do: Headless.button(r, edge, 18, 8)
      assert_receive {:raw, {:pointer_button, {:left, :release, [], _}}}
      refute_received {:application, :card}
      Headless.pixels_matching(&(ink(&1, 1) == <<0, 0, 255, 255>>))
      for edge <- [:press, :release], do: Headless.button(r, edge, 5, 8)
      assert_receive {:application, {:peer, %{x: 5.0, y: 8.0}}}
      refute_received {:application, :card}
      assert %{accepted: {_, 2}} = Headless.accepted_state(pid, 2)
    end
  end
end
