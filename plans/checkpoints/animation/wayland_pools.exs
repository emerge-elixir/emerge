# On an isolated scale-1 1280x720 compositor with a fullscreen surface at (0,0):
# MIX_ENV=test mix run plans/checkpoints/animation/wayland_pools.exs vulkan
# Append offer for a unary offer, moving for a pixel parent, or joint for mixed sibling starts.
# repeat shows the two independent charges over a finite reset.
# viewport-row and viewport-column exercise the actual window-root constraint.
# One screencopy contains both edges; this does not measure scanout or FPS.
defmodule WaylandPools do
  use Emerge.UI

  def run(api, mode)
      when mode in [
             nil,
             "offer",
             "moving",
             "joint",
             "adjacent",
             "repeat",
             "fill-repeat",
             "enter-change",
             "fill-enter-change",
             "fill-enter",
             "cross-row",
             "independent",
             "paint-peer",
             "literal-peer",
             "literal-loop",
             "fill-loop",
             "offered-loop",
             "pixel-goals",
             "withdraw",
             "reoffer",
             "slider-rail",
             "opacity-size",
             "opacity-share",
             "natural-loop",
             "unary-loop",
             "distribution",
             "upward-loop",
             "competing-loops",
             "finite-group",
             "viewport-row",
             "viewport-column"
           ] do
    {:ok, r} =
      EmergeSkia.start(%Emerge.Config{
        output: %Emerge.Config.Window{backend: :wayland, size: {1280, 720}},
        renderer: [api: api, target_fps: 60],
        assets: [otp_app: :emerge]
      })

    try do
      {:ok, %{rendering_api: %{selected: ^api}}} = EmergeSkia.renderer_info(r)

      cond do
        mode in ["cross-row", "viewport-row", "viewport-column"] ->
          viewport(r, api, mode)

        mode in ["distribution", "upward-loop", "competing-loops", "finite-group"] ->
          cell = fn color ->
            el(
              [width(fill()), height(px(10)), Background.color(color)],
              el([width(px(20)), height(px(10))], none())
            )
          end

          group = fn start ->
            kids =
              for {ink, first, ms, repeat} <- [
                    {:red, 40, 1500, :once},
                    {:green, 120, 900, :once},
                    {:blue, start, 3000, :loop}
                  ],
                  do:
                    el(
                      [
                        width(px(4)),
                        height(px(10)),
                        Background.color(ink),
                        Animation.animate(
                          [[width(px(first))], [width(fill())]],
                          ms,
                          :linear,
                          repeat
                        )
                      ],
                      none()
                    )

            column([width(px(600)), height(px(10))], [row([width(fill()), height(px(10))], kids)])
          end

          tree =
            cond do
              mode == "finite-group" ->
                group.(200)

              mode == "distribution" ->
                row(
                  [
                    width(px(10)),
                    height(px(10)),
                    Background.color(:green),
                    Animation.animate([[width(content())], [width(px(600))]], 1600, :linear)
                  ],
                  [cell.(:red), cell.(:blue)]
                )

              mode == "competing-loops" ->
                children =
                  for {ink, start, ms} <- [{:red, 40, 3200}, {:blue, 120, 1280}],
                      do:
                        el(
                          [
                            width(px(4)),
                            height(px(10)),
                            Background.color(ink),
                            Animation.animate(
                              [[width(px(start))], [width(fill())]],
                              ms,
                              :linear,
                              :loop
                            )
                          ],
                          none()
                        )

                column([width(px(600)), height(px(10))], [
                  row(
                    [
                      width(fill()),
                      height(px(10)),
                      Background.color(:green),
                      Animation.animate([[width(px(600))], [width(content())]], 1600, :linear)
                    ],
                    children
                  )
                ])

              true ->
                row(
                  [
                    width(px(10)),
                    height(px(10)),
                    Background.color(:green),
                    Animation.animate([[width(px(200))], [width(content())]], 1600, :linear)
                  ],
                  [
                    el(
                      [
                        height(px(10)),
                        Background.color(:red),
                        Animation.animate(
                          [[width(px(40))], [width(fill())]],
                          3200,
                          :linear,
                          :loop
                        )
                      ],
                      none()
                    ),
                    el([width(fill()), height(px(10)), Background.color(:blue)], none())
                  ]
                )
            end

          {state, _} = EmergeSkia.upload_tree(r, tree)

          capture = fn ->
            {"P6\n600 1\n255\n" <> rgb, 0} =
              System.cmd("grim", ["-g", "0,5 600x1", "-t", "ppm", "-"])

            pixels = for <<v::24 <- rgb>>, do: v

            {Enum.count(pixels, &(&1 == 0xFF0000)), Enum.count(pixels, &(&1 == 0xFF)),
             Enum.count(pixels, &(&1 in [0x8000, 0xFF00]))}
          end

          cond do
            mode == "finite-group" ->
              start =
                await(
                  fn {r, b, g} -> r in 39..50 and b in 199..225 and g in 119..135 end,
                  capture
                )

              mid =
                await(
                  fn {r, b, g} -> r > 65 and g > 135 and b > 210 and r + g + b < 565 end,
                  capture
                )

              release = await(fn {r, b, g} -> abs(r - g) <= 1 and r + b + g >= 598 end, capture)
              EmergeSkia.patch_tree(r, state, group.(80))
              patched = await(fn {r, b, g} -> r > 248 and g > 248 and b in 78..95 end, capture)
              IO.inspect({api, start, mid, release, patched}, label: mode)

            mode == "competing-loops" ->
              start =
                await(fn {a, b, g} -> a in 39..55 and b in 119..151 and g > 360 end, capture)

              mid = await(fn {a, b, g} -> a > 65 and b > 145 and g > 60 end, capture)
              released = await(fn {a, b, g} -> a > 55 and b > 85 and g == 0 end, capture)
              before_wrap = await(fn {_, b, g} -> b < 94 and g > 2 end, capture)
              later = await(fn {a, b, g} -> (a + b) in 158..160 and g == 0 end, capture)
              IO.inspect({api, start, mid, released, before_wrap, later}, label: mode)

            mode == "upward-loop" ->
              start = await(fn {a, b, _} -> a in 39..43 and b > 142 end, capture)
              mid = await(fn {a, b, g} -> a >= 43 and b in 65..110 and g == 0 end, capture)
              release = await(fn {a, b, g} -> a in 29..31 and b in 8..11 and g == 0 end, capture)
              later = await(fn {a, b, g} -> a in 20..24 and b in 15..20 and g == 0 end, capture)
              IO.inspect({api, start, mid, release, later}, label: mode)

            true ->
              initial = await(fn {a, b, g} -> a in 20..24 and b in 20..24 and g < 45 end, capture)

              mid =
                await(fn {a, b, g} -> a in 80..105 and abs(a - b) < 2 and g > 120 end, capture)

              last = await(&(&1 == {300, 300, 0}), capture)
              IO.inspect({api, initial, mid, last}, label: mode)
          end

        mode in ["natural-loop", "unary-loop"] ->
          unary = mode == "unary-loop"

          tree =
            row(
              [
                width(px(10)),
                height(px(10)),
                Background.color(:blue),
                Animation.animate([[width(px(200))], [width(content())]], 1500, :linear)
              ],
              [
                el(
                  [
                    width(px(8)),
                    height(px(10)),
                    Background.color(:red),
                    Animation.animate(
                      [[width(px(40))], [width(if(unary, do: fill(), else: px(120)))]],
                      3000,
                      :linear,
                      :loop
                    )
                  ],
                  none()
                )
              ]
            )

          tree = if unary, do: column([width(px(240)), height(px(10))], [tree]), else: tree
          EmergeSkia.upload_tree(r, tree)
          capture = fn -> strip_colors(240) end
          initial = await(fn {r, b} -> r in 40..49 and b > 110 end, capture)
          mid = await(fn {r, b} -> r in 53..72 and b in 20..95 end, capture)

          # Both runs finish the parent at the child's first pixel key. A
          # continuing child cannot expand the clip on its next wrap.
          last = await(fn {r, b} -> r == 40 and b == 0 end, capture)
          IO.inspect({api, initial, mid, last}, label: mode)

        mode in ["opacity-size", "opacity-share"] ->
          tree = fn goal ->
            el(
              [width(px(600)), height(px(10)), Background.color(:black)],
              row([width(px(600)), height(fill())], [
                el(
                  [
                    height(fill()),
                    Background.color(:red),
                    Animation.change(
                      [
                        width(
                          if(mode == "opacity-share" and goal == 300, do: fill(), else: px(goal))
                        )
                      ],
                      900,
                      :linear
                    ),
                    Animation.animate(
                      [[Transform.alpha(0.25)], [Transform.alpha(0.75)]],
                      700,
                      :linear,
                      :loop
                    )
                  ],
                  none()
                ),
                el([width(fill()), height(fill()), Background.color(:blue)], none())
              ])
            )
          end

          cap = fn ->
            {"P6\n600 1\n255\n" <> rgb, 0} =
              System.cmd("grim", ["-g", "0,5 600x1", "-t", "ppm", "-"])

            <<r, 0, 0, _::binary>> = rgb
            {r, for(<<0, 0, 255 <- rgb>>, do: 1) |> length()}
          end

          {s, _} = EmergeSkia.upload_tree(r, tree.(40))
          await(fn {r, b} -> r in 64..191 and b == 560 end, cap)
          EmergeSkia.patch_tree(r, s, tree.(300))
          mid = await(fn {r, b} -> r in 64..191 and b in 330..500 end, cap)
          {last, _} = a = await(fn {r, b} -> r in 64..191 and b == 300 end, cap)
          b = await(fn {r, b} -> abs(r - last) > 12 and b == 300 end, cap)
          IO.inspect({api, mid, a, b}, label: mode)

        mode == "slider-rail" ->
          tree = fn width ->
            anim =
              Animation.animate(
                [[width(px(10)), Transform.alpha(0.25)], [width(px(210)), Transform.alpha(1)]],
                1500,
                :linear
              )

            rail = el([height(px(10)), Background.color(:red), anim], none())

            slider =
              Slider.config(
                track: rail,
                filled_track: none(),
                thumb: el([width(px(40)), height(px(10))], none())
              )

            Input.slider([width(px(width)), height(px(10)), slider], 0)
          end

          cap = fn ->
            {"P6\n600 1\n255\n" <> rgb, 0} =
              System.cmd("grim", ["-g", "0,5 600x1", "-t", "ppm", "-"])

            for x <- [20, 479, 480, 579], do: :binary.decode_unsigned(binary_part(rgb, x * 3, 3))
          end

          {s, _} = EmergeSkia.upload_tree(r, tree.(600))

          a =
            await(
              fn [c, d, e, f] ->
                c == d and d == e and e == f and c in 0x400000..0xE00000 and rem(c, 65536) == 0
              end,
              cap
            )

          EmergeSkia.patch_tree(r, s, tree.(500))
          b = await(fn [c, d, e, f] -> c == 0xFF0000 and d == c and e != c and f != c end, cap)
          IO.inspect({api, a, b}, label: mode)

        mode == "reoffer" ->
          scene = fn extent ->
            kids =
              for {ink, ms} <- [{:red, 1000}, {:blue, 2000}],
                  do:
                    el(
                      [
                        width(fill()),
                        height(fill()),
                        Background.color(ink),
                        Animation.animate([[width(px(40))], [width(fill())]], ms, :linear)
                      ],
                      none()
                    )

            row([width(px(extent)), height(px(20))], kids)
          end

          {s, _} = EmergeSkia.upload_tree(r, scene.(600))
          cap = fn -> strip_colors(800) end
          m = await(fn {a, b} -> a == 300 and b in 170..185 end, cap)
          EmergeSkia.patch_tree(r, s, scene.(800))
          h = await(fn {a, b} -> a in 320..360 and b in 200..335 end, cap)
          e = await(&(&1 == {400, 400}), cap)
          IO.inspect({api, m, h, e}, label: mode)

        mode == "withdraw" ->
          scene = fn held ->
            row(
              [width(px(600)), height(px(20))],
              for {goal, base, ms, ink} <- [
                    {fill(3), if(held, do: fill(3), else: px(50)), if(held, do: 1000), :red},
                    {fill(), fill(), 2000, :green},
                    {fill(), fill(), nil, :blue}
                  ] do
                run =
                  if ms,
                    do: [Animation.animate([[width(px(40))], [width(goal)]], ms, :linear)],
                    else: []

                el([width(base), height(fill()), Background.color(ink) | run], none())
              end
            )
          end

          {s, _} = EmergeSkia.upload_tree(r, scene.(true))

          cap = fn -> strip_colors(600) end

          m = await(fn {a, b} -> a == 360 and b in 150..161 end, cap)
          EmergeSkia.patch_tree(r, s, scene.(false))
          h = await(fn {a, b} -> a == 50 and b in 430..470 end, cap)
          e = await(&(&1 == {50, 275}), cap)
          IO.inspect({api, m, h, e}, label: mode)

        mode in ["literal-peer", "pixel-goals"] ->
          {rows, mid, held, terminal} =
            if mode == "pixel-goals",
              do:
                {[{fill(3), px(40), 1000, :red}, {fill(), px(100), 2000, :blue}],
                 {220..270, 134..141}, {40, 115..125}, {40, 100}},
              else:
                {[{px(40), fill(), 1000, :red}, {px(40), px(140), 2000, :blue}],
                 {200..280, 58..75}, {460, 90..110}, {460, 140}}

          tree =
            row(
              [width(px(600)), height(px(20))],
              for {start, target, ms, ink} <- rows do
                el(
                  [
                    width(target),
                    height(fill()),
                    Background.color(ink),
                    Animation.animate([[width(start)], [width(target)]], ms, :linear)
                  ],
                  none()
                )
              end
            )

          EmergeSkia.upload_tree(r, tree)

          cap = fn -> strip_colors(600) end

          m = await(fn {a, b} -> a in elem(mid, 0) and b in elem(mid, 1) end, cap)
          h = await(fn {a, b} -> a == elem(held, 0) and b in elem(held, 1) end, cap)
          e = await(&(&1 == terminal), cap)
          IO.inspect({api, m, h, e}, label: mode)

        mode in ["literal-loop", "fill-loop", "offered-loop"] ->
          feedback = mode != "literal-loop"

          tree =
            row(
              [width(if(mode == "offered-loop", do: fill(), else: px(600))), height(px(20))],
              for {to, ink, period, repeat} <- [
                    {fill(), :red, 1000, :once},
                    {if(feedback, do: fill(), else: px(140)), :blue,
                     if(feedback, do: 2000, else: 800), :loop}
                  ] do
                el(
                  [
                    width(to),
                    height(fill()),
                    Background.color(ink),
                    Animation.animate([[width(px(40))], [width(to)]], period, :linear, repeat)
                  ],
                  none()
                )
              end
            )

          tree =
            if mode == "offered-loop",
              do: column([width(px(600)), height(px(20))], [tree]),
              else: tree

          EmergeSkia.upload_tree(r, tree)
          cap = fn -> strip_colors(600) end

          m =
            if feedback,
              do: await(fn {a, b} -> a in 170..295 and b in 105..195 and a + b < 550 end, cap),
              else: await(fn {a, b} -> a in 170..285 and b in 71..107 end, cap)

          # Require blue at the last pixel. At a fractional red/blue boundary
          # one pixel belongs to neither exact-color count.
          filled = fn -> strip_colors(600, :blue_edge) end
          held = if feedback, do: 215..290, else: 100..130
          h = await(fn {a, b} -> (a + b) in 599..600 and b in held end, filled)
          e = await(fn {a, b} -> (a + b) in 599..600 and b in 40..65 end, filled)
          IO.inspect({api, m, h, e}, label: mode)

        mode == "paint-peer" ->
          finite = Animation.animate([[width(px(40))], [width(fill())]], 1200, :linear)

          paint =
            Animation.animate(
              [[Transform.alpha(1.0)], [Transform.alpha(0.25)]],
              800,
              :linear,
              :loop
            )

          tree =
            row([width(px(600)), height(px(20)), Background.color(:black)], [
              el([width(fill()), height(fill()), Background.color(:red), finite], none()),
              el([width(fill()), height(fill()), Background.color(:blue), paint], none())
            ])

          EmergeSkia.upload_tree(r, tree)

          cap = fn ->
            {"P6\n600 1\n255\n" <> rgb, 0} =
              System.cmd("grim", ["-g", "0,5 600x1", "-t", "ppm", "-"])

            {Enum.count(for(<<v::24 <- rgb>>, do: v), &(&1 == 0xFF0000)),
             :binary.at(rgb, 3 * 590 + 2)}
          end

          mid = await(fn {red, blue} -> red in 120..240 and blue in 65..230 end, cap)
          a = await(fn {red, blue} -> red == 300 and blue in 65..115 end, cap)
          b = await(fn {red, blue} -> red == 300 and blue in 210..255 end, cap)
          IO.inspect({api, mid, a, b}, label: "paint peer (red extent, blue channel)")

        mode == "independent" ->
          independent(r, api)

        mode == "fill-enter" ->
          scene = fn w, run ->
            enter =
              if run,
                do: [Animation.animate_enter([[width(px(20))], [width(fill())]], 1500, :linear)],
                else: []

            row([width(px(600)), height(px(20))], [
              el([width(w), height(fill()), Background.color(:red) | enter], none()),
              el([width(fill()), height(fill()), Background.color(:blue)], none())
            ])
          end

          {s, _} = EmergeSkia.upload_tree(r, scene.(fill(), true))
          first = await(fn {a, _} -> a in 20..50 end)
          EmergeSkia.patch_tree(r, s, scene.(px(70), false))
          mid = await(fn {a, _} -> a in 150..180 end)
          late = await(fn {a, _} -> a in 260..290 end)
          await(fn {a, _} -> a == 70 end)

          IO.inspect({api, elem(first, 0), elem(mid, 0), elem(late, 0), 70},
            label: "captured fill entrance"
          )

        mode in ["enter-change", "fill-enter-change"] ->
          fill? = mode == "fill-enter-change"
          last = if fill?, do: fill(), else: px(40)

          scene = fn w ->
            target =
              if w == :mount,
                do: width(last),
                else: Animation.change([width(px(w))], 800, :linear)

            row([width(px(600)), height(px(20))], [
              el(
                [
                  target,
                  height(fill()),
                  Background.color(:red),
                  Animation.animate_enter([[width(px(20))], [width(last)]], 1500, :linear)
                ],
                none()
              ),
              el([width(fill()), height(fill()), Background.color(:blue)], none())
            ])
          end

          [initial_range, during_range, release_range, change_range] =
            if fill?,
              do: [20..50, 90..125, 295..300, 165..185],
              else: [20..24, 26..31, 40..40, 44..47]

          {s, _} = EmergeSkia.upload_tree(r, scene.(:mount))
          first = await(fn {a, _} -> a in initial_range end)
          {s, _} = EmergeSkia.patch_tree(r, s, scene.(100))
          during = await(fn {a, _} -> a in during_range end)
          EmergeSkia.patch_tree(r, s, scene.(50))
          release = await(fn {a, _} -> a in release_range end)
          change = await(fn {a, _} -> a in change_range end)
          terminal = await(fn {a, _} -> a == 50 end)
          IO.inspect({api, first, during, release, change, terminal}, label: "deferred width")

        mode == "adjacent" ->
          {state, _} = EmergeSkia.upload_tree(r, joint(false, :adjacent))
          await(&(&1 == {40, 40}))
          EmergeSkia.patch_tree(r, state, joint(true, :adjacent))
          turn = await(fn {a, b} -> a in 285..300 and b in 157..192 end)
          after_turn = await(fn {a, b} -> a in 150..190 and b in 325..402 end)
          await(&(&1 == {40, 560}))
          IO.inspect({api, turn, after_turn, {40, 560}}, label: "adjacent sibling charges")

        mode == "fill-repeat" ->
          {state, _} = EmergeSkia.upload_tree(r, joint(false, :fill_repeat))
          await(&(&1 == {560, 40}))
          EmergeSkia.patch_tree(r, state, joint(true, :fill_repeat))
          low = await(fn {a, b} -> a in 450..480 and b in 65..78 end)
          wrap = await(fn {a, b} -> a in 512..522 and b in 77..83 end)
          held = await(fn {a, b} -> a == 450 and b in 115..143 end)
          await(&(&1 == {450, 150}))
          IO.inspect({api, low, wrap, held, {450, 150}}, label: "repeated fill start")

        mode == "repeat" ->
          {state, _} = EmergeSkia.upload_tree(r, joint(false, :repeat))
          await(&(&1 == {40, 40}))
          EmergeSkia.patch_tree(r, state, joint(true, :repeat))
          await(fn {a, b} -> a in 200..290 and b in 90..125 end)
          reset = await(fn {a, b} -> a in 40..92 and b in 125..146 end)
          held = await(fn {a, b} -> a == 300 and b in 215..260 end)
          await(&(&1 == {300, 300}))
          IO.inspect({api, reset, held, {300, 300}}, label: "finite repeat (Row A, Column B)")

        mode == "joint" ->
          {state, _} = EmergeSkia.upload_tree(r, joint(false))
          await(&(&1 == {560, 40}))
          EmergeSkia.patch_tree(r, state, joint(true))
          middle = await(fn {a, b} -> a in 490..520 and b in 58..78 end)
          held = await(fn {a, b} -> a == 450 and b in 96..115 end)
          await(&(&1 == {450, 150}))

          IO.inspect({api, middle, held, {450, 150}},
            label: "mixed sibling allocations (Row A, Column B)"
          )

        mode == "moving" ->
          {state, _} = EmergeSkia.upload_tree(r, moving(false))
          await(&(&1 == {40, 240}))
          EmergeSkia.patch_tree(r, state, moving(true))
          middle = await(fn {w, h} -> w in 165..195 and h in 165..195 end)
          late = await(fn {w, h} -> w in 218..248 and h in 110..142 end)
          {260, 100} = await(&(&1 == {260, 100}))
          IO.inspect({api, middle, late, {260, 100}}, label: "moving parent, red child extents")

        true ->
          {state, _} = EmergeSkia.upload_tree(r, scene(false, mode))
          await(fn {w, h} -> w == 40 and h == 180 end)
          EmergeSkia.patch_tree(r, state, scene(true, mode))
          up = await(fn {w, h} -> w in 80..150 and h in 45..140 end)
          peak = await(fn {w, h} -> w in 174..180 and h in 20..28 end)
          down = await(fn {w, h} -> w in 65..130 and h in 100..215 end)
          {20, 270} = await(&(&1 == {20, 270}))

          IO.inspect({api, up, peak, down, {20, 270}},
            label: "compositor red extents (Row, Column)"
          )
      end
    after
      EmergeSkia.stop(r)
    end
  end

  defp independent(r, api) do
    tree = fn active ->
      run = fn n, ms, repeat ->
        if active,
          do: [Animation.animate([[width(px(n))], [width(fill())]], ms, :linear, repeat)],
          else: []
      end

      band =
        row([width(px(240)), height(px(10)) | run.(240, 1600, :loop)], [
          el(
            [width(px(40)), height(fill()), Background.color(:red) | run.(40, 650, :once)],
            none()
          ),
          el([width(fill()), height(fill()), Background.color(:blue)], none())
        ])

      free =
        el(
          [width(px(100)), height(px(10)), Background.color(:green) | run.(100, 3200, :loop)],
          none()
        )

      column([width(px(600)), height(px(20))], [band, free])
    end

    capture = fn ->
      {ppm, 0} = System.cmd("grim", ["-g", "0,0 600x20", "-t", "ppm", "-"])
      <<"P6\n600 20\n255\n", rgb::binary>> = ppm

      count = fn y, ink ->
        for(<<p::24 <- binary_part(rgb, y * 1800, 1800)>>, do: p) |> Enum.count(&(&1 == ink))
      end

      {count.(4, 0xFF0000), count.(4, 0x0000FF), count.(14, 0x00FF00)}
    end

    {s, _} = EmergeSkia.upload_tree(r, tree.(false))
    await(&(&1 == {40, 200, 100}), capture)
    {s, _} = EmergeSkia.patch_tree(r, s, tree.(true))
    peak = await(fn {a, b, c} -> a in 245..295 and abs(a - b) <= 1 and c in 267..356 end, capture)
    wrap = await(fn {a, b, c} -> a in 120..150 and abs(a - b) <= 1 and c in 345..405 end, capture)
    EmergeSkia.patch_tree(r, s, tree.(false))
    await(&(&1 == {40, 200, 100}), capture)
    IO.inspect({api, peak, wrap}, label: "independent cross allocations")
  end

  defp viewport(r, api, mode) do
    {wrap, dim, cross, extent, crop, header} =
      if mode != "viewport-column",
        do: {&row/2, &width/1, &height/1, 1280, "0,6 1280x1", "P6\n1280 1\n255\n"},
        else: {&column/2, &height/1, &width/1, 720, "6,0 1x720", "P6\n1 720\n255\n"}

    extent = if mode == "cross-row", do: 600, else: extent

    scene = fn active ->
      parent =
        if active,
          do: [Animation.animate([[dim.(px(240))], [dim.(fill())]], 2000, :linear)],
          else: []

      child =
        if active,
          do: [Animation.animate([[dim.(px(40))], [dim.(fill())]], 1000, :linear)],
          else: []

      band =
        wrap.([dim.(px(240)), cross.(px(12)) | parent], [
          el([dim.(px(40)), cross.(fill()), Background.color(:red) | child], none()),
          el([dim.(fill()), cross.(fill()), Background.color(:blue)], none())
        ])

      if mode == "cross-row", do: column([width(px(extent)), height(px(12))], [band]), else: band
    end

    capture = fn ->
      {ppm, 0} = System.cmd("grim", ["-g", crop, "-t", "ppm", "-"])
      n = byte_size(header)
      <<^header::binary-size(^n), rgb::binary>> = ppm
      colors = for <<r::24 <- rgb>>, do: r
      {Enum.count(colors, &(&1 == 0xFF0000)), Enum.count(colors, &(&1 in [0xFF0000, 0x0000FF]))}
    end

    {state, _} = EmergeSkia.upload_tree(r, scene.(false))
    await(&(&1 == {40, 240}), capture)
    EmergeSkia.patch_tree(r, state, scene.(true))
    # After the child finishes, it should still own half of the *moving* root.
    held =
      await(
        fn {a, total} ->
          total > div(extent + 240, 2) + 10 and total < extent - 10 and abs(2 * a - total) <= 2
        end,
        capture
      )

    terminal = await(&(&1 == {div(extent, 2), extent}), capture)
    IO.inspect({api, mode, held, terminal}, label: "viewport child and root extents")
  end

  # Transpose and swap the children so each red band reports a different
  # participant. Blue behind the pool also fills any unallocated tail.
  defp joint(active?, mode \\ :once) do
    bands =
      for {wrap, dim, cross, order} <- [
            {&row/2, &width/1, &height/1, [:a, :b]},
            {&column/2, &height/1, &width/1, [:b, :a]}
          ] do
        kids =
          for {key, i} <- Enum.with_index(order) do
            {from, to, ms, repeat} =
              case {mode, key} do
                {:adjacent, _} -> {px(40), fill(), 1600, :once}
                {:fill_repeat, :a} -> {fill(1), fill(3), 1000, 2}
                {:fill_repeat, :b} -> {px(40), fill(), 3000, :once}
                {:repeat, :a} -> {px(40), fill(), 1000, 2}
                {:repeat, :b} -> {px(40), fill(), 3000, :once}
                {:once, :a} -> {fill(1), fill(3), 1200, :once}
                {:once, :b} -> {px(40), fill(), 2400, :once}
              end

            keys = if mode == :adjacent and key == :a, do: [from, to, from], else: [from, to]

            run =
              if active?,
                do: [Animation.animate(Enum.map(keys, &[dim.(&1)]), ms, :linear, repeat)],
                else: []

            el(
              [
                dim.(from),
                cross.(fill()),
                Background.color(if(i == 0, do: :red, else: :blue)) | run
              ],
              none()
            )
          end

        wrap.([dim.(px(600)), cross.(px(20)), Background.color(:blue)], kids)
      end

    column([width(fill()), height(fill())], bands)
  end

  defp moving(active?) do
    bands =
      for {wrap, dim, cross, from, to, initial} <- [
            {&row/2, &width/1, &height/1, 200, 520, 40},
            {&column/2, &height/1, &width/1, 520, 200, 240}
          ] do
        # Without motion each fill-sized pool gets a literal unary main offer.
        # Both children reach fill first and must follow the actual moving offer.
        parent =
          if active?,
            do: [Animation.animate([[dim.(px(from))], [dim.(px(to))]], 2400, :linear)],
            else: []

        child =
          if active?,
            do: [Animation.animate([[dim.(px(initial))], [dim.(fill())]], 800, :linear)],
            else: []

        el(
          [dim.(px(600)), cross.(px(20)), Background.color(:blue)],
          el(
            [dim.(px(from)), cross.(fill())],
            wrap.([dim.(fill()), cross.(fill()) | parent], [
              el([dim.(px(initial)), cross.(fill()), Background.color(:red) | child], none()),
              el([dim.(fill()), cross.(fill()), Background.color(color_rgb(0, 255, 0))], none())
            ])
          )
        )
      end

    column([width(fill()), height(fill())], bands)
  end

  defp scene(active?, mode) do
    bands =
      for {wrap, dim, cross, initial, keys} <- [
            {&row/2, &width/1, &height/1, 40, [px(40), fill(), content()]},
            {&column/2, &height/1, &width/1, 180, [fill(), content(), fill(3)]}
          ] do
        run =
          if active?,
            do: [Animation.animate(Enum.map(keys, &[dim.(&1)]), 2400, :linear)],
            else: []

        kids = [
          el(
            [dim.(px(initial)), cross.(fill()), Background.color(:red) | run],
            el([dim.(px(20)), cross.(fill())], none())
          ),
          el(
            [dim.(min(px(240), fill(3))), cross.(fill()), Background.color(color_rgb(0, 255, 0))],
            none()
          ),
          el([dim.(fill()), cross.(fill()), Background.color(:blue)], none())
        ]

        box = [dim.(px(600)), cross.(px(20))]

        if mode == "offer",
          do: el(box, wrap.([dim.(fill()), cross.(fill())], kids)),
          else: wrap.(box, kids)
      end

    column([width(fill()), height(fill())], bands)
  end

  defp await(pred, capture \\ &capture/0) do
    until = System.monotonic_time(:millisecond) + 8000

    Enum.reduce_while(Stream.repeatedly(capture), nil, fn v, _ ->
      cond do
        pred.(v) -> {:halt, v}
        System.monotonic_time(:millisecond) >= until -> raise "missing edge: last #{inspect(v)}"
        true -> {:cont, nil}
      end
    end)
  end

  defp strip_colors(width, edge \\ :any) do
    {ppm, 0} = System.cmd("grim", ["-g", "0,5 #{width}x1", "-t", "ppm", "-"])
    prefix = "P6\n#{width} 1\n255\n"
    n = byte_size(prefix)
    <<^prefix::binary-size(^n), rgb::binary>> = ppm
    values = for <<v::24 <- rgb>>, do: v

    if edge == :any or List.last(values) == 0x0000FF,
      do: {Enum.count(values, &(&1 == 0xFF0000)), Enum.count(values, &(&1 == 0x0000FF))},
      else: {0, 0}
  end

  defp capture do
    {"P6\n600 620\n255\n" <> rgb, 0} = System.cmd("grim", ["-g", "0,0 600x620", "-t", "ppm", "-"])

    edge = fn off, step ->
      colors = Enum.map(0..599, fn i -> binary_part(rgb, 3 * (off + step * i), 3) end)
      n = Enum.count(colors, &(&1 in [<<255, 0, 0>>, <<0, 255, 0>>, <<0, 0, 255>>]))

      if n >= 596 and List.last(colors) == <<0, 0, 255>>,
        do: length(Enum.take_while(colors, &(&1 == <<255, 0, 0>>)))
    end

    {edge.(600 * 6, 1), edge.(600 * 20 + 6, 600)}
  end
end

WaylandPools.run(
  Map.fetch!(
    %{"raster" => :raster, "opengl" => :opengl, "vulkan" => :vulkan},
    List.first(System.argv())
  ),
  Enum.at(System.argv(), 1)
)
