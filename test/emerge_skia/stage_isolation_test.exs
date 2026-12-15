# Opt-in: build the matched NIF with stage-probes and run this file with
# EMERGE_TEST_STAGES=headless (or raster/opengl/vulkan on a private test seat).
if System.get_env("EMERGE_TEST_STAGES") in ~w(headless raster opengl vulkan) do
  defmodule EmergeSkia.StageIsolationTest do
    use ExUnit.Case, async: false
    alias EmergeSkia.Native

    @api Map.fetch!(
           %{
             "headless" => :headless,
             "raster" => :raster,
             "opengl" => :opengl,
             "vulkan" => :vulkan
           },
           System.fetch_env!("EMERGE_TEST_STAGES")
         )

    defmodule View do
      use Emerge

      def mount(opts) do
        to = Keyword.fetch!(opts, :to)
        api = Keyword.fetch!(opts, :api)

        output =
          if api == :headless,
            do: %Emerge.Config.Headless{target: to, size: {64, 64}},
            else: %Emerge.Config.Window{
              backend: :wayland,
              title: "Owner isolation",
              size: {64, 64}
            }

        {:ok, %{to: to, pose: {:white, :initial}},
         %Emerge.Config{
           output: output,
           renderer: [api: if(api == :headless, do: :raster, else: api)],
           input: [events: [:pointer_button, :resize]],
           assets: [otp_app: :emerge]
         }}
      end

      def render(%{pose: {:image, angle, msg}}) do
        el(
          [width(px(64)), height(px(64)), Background.color(:white), Event.on_click(:host)],
          el(
            [center_x(), center_y(), width(px(32)), height(px(32)), Border.rounded(2)],
            svg(
              [width(px(32)), height(px(32)), Transform.rotate(angle), Event.on_click(msg)],
              "test_assets/single_axis_square.svg"
            )
          )
        )
      end

      def render(%{pose: {:card, mode, msg}}) do
        turn =
          case mode do
            :layout -> rotate(90)
            :paint -> Transform.rotate(90)
            :moving -> Animation.animate([[rotate(0)], [rotate(90)]], 180, :linear)
            :resize -> Animation.animate([[width(px(40))], [width(px(16))]], 180, :linear)
          end

        row([width(px(64)), height(px(64)), Background.color(:white)], [
          el(
            [width(px(40)), height(px(16)), turn],
            el(
              [
                width(fill()),
                height(fill()),
                Transform.scale(-1),
                Background.color(:red),
                Event.on_click(msg)
              ],
              none()
            )
          ),
          el(
            [width(px(8)), height(px(8)), Background.color(:blue), Event.on_click(:marker)],
            none()
          )
        ])
      end

      def render(%{pose: {kind, color, route}}) when kind in [:entrance, :regular_start] do
        rows = [[Transform.move_x(48)], [Transform.move_x(0)]]

        motion =
          if kind == :entrance,
            do: Animation.animate_enter(rows, 250, :linear),
            else: Animation.animate(rows, 250, :linear)

        el(
          [
            key(:new_card),
            width(px(12)),
            height(fill()),
            Background.color(color),
            Event.on_click(route),
            motion
          ],
          none()
        )
      end

      def render(%{pose: {kind, show?}}) when kind in [:depart, :shrink_row] do
        kids =
          case {kind, show?} do
            {_, false} ->
              []

            {:shrink_row, true} ->
              [
                row(
                  [
                    key(:card),
                    width(px(24)),
                    height(fill()),
                    Background.color(:red),
                    Animation.animate_exit([[width(px(24))], [width(px(0))]], 400, :linear)
                  ],
                  [el([width(fill()), height(fill()), Event.on_click(:card)], none())]
                )
              ]

            {:depart, true} ->
              [
                el(
                  [
                    key(:card),
                    width(px(24)),
                    height(fill()),
                    Background.color(:red),
                    Event.on_click(:card),
                    Animation.animate_exit(
                      [[Transform.alpha(1)], [Transform.alpha(0)]],
                      400,
                      :linear
                    )
                  ],
                  none()
                )
              ]
          end

        row(
          [width(fill()), height(fill())],
          kids ++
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

      def render(%{pose: {kind, value, route}}) when kind in [:flowing_column, :image_column] do
        body =
          case kind do
            :flowing_column -> paragraph([width(fill())], [text(value)])
            :image_column -> image([width(fill())], value)
          end

        column([width(fill()), Font.size(8)], [
          column(
            [
              width(fill()),
              Animation.change([height(content())], 350, :linear),
              spacing(2),
              Background.color(:red)
            ],
            [
              body,
              paragraph([width(fill())], [text("footer")])
            ]
          ),
          el(
            [width(fill()), height(px(6)), Background.color(:blue), Event.on_click(route)],
            none()
          )
        ])
      end

      def render(%{pose: {:wrap_pool, route}}), do: render(%{pose: {:wrap_pool, nil, route}})

      def render(%{pose: {:wrap_pool, divider, route}}) do
        cell = fn w, color, msg, extra ->
          el(
            [width(w), height(px(10)), Background.color(color), Event.on_click(msg) | extra],
            none()
          )
        end

        run = fn w, ms, color ->
          repeat = if match?({:mixed, _}, divider) and color == :white, do: :loop, else: :once

          attrs =
            if route == :terminal,
              do: [],
              else: [Animation.animate([[width(px(w))], [width(fill())]], ms, :linear, repeat)]

          cell.(fill(), color, route, attrs)
        end

        wrapped_row([width(px(64)), spacing(2)], [
          run.(48, 200, :blue),
          case divider do
            nil -> cell.(px(26), :green, :divider, [])
            {:mixed, n} -> cell.(px(n), :green, :divider, [])
            {:label, word} -> el([width(content()), padding(1)], text(word))
            file -> image([height(px(18)), Event.on_click(:photo)], file)
          end,
          run.(2, 400, :white),
          cell.(px(46), :red, :tail, [])
        ])
      end

      def render(%{pose: {:title_row, word, route}}) do
        row([width(fill()), Font.size(8)], [
          row(
            [
              height(px(24)),
              spacing(2),
              Animation.change([width(content())], 350, :linear),
              Background.color(:red)
            ],
            [text(word), text("!")]
          ),
          el(
            [width(px(6)), height(px(24)), Background.color(:blue), Event.on_click(route)],
            none()
          )
        ])
      end

      def render(%{pose: {:width_change, w, route}}) do
        row([width(fill()), height(fill())], [
          el(
            [
              Animation.change([width(px(w))], 400, :linear),
              height(fill()),
              Background.color(:red),
              Event.on_click(:bar)
            ],
            none()
          ),
          el(
            [width(fill()), height(fill()), Background.color(:blue), Event.on_click(route)],
            none()
          )
        ])
      end

      def render(%{pose: {:soft, text}}) do
        column([], [
          Input.text(
            [width(fill()), height(px(32)), focus_on_mount(), Event.on_change(:edit)],
            ""
          ),
          el([width(fill()), height(px(32)), Event.virtual_key(tap: {:text, text})], none())
        ])
      end

      def render(%{pose: {:front, w, route}}) do
        events =
          if route == :silent,
            do: [],
            else: [
              Event.on_mouse_enter(route),
              Event.on_mouse_leave(:left),
              Event.on_mouse_move(:move),
              Event.on_mouse_up(:up)
            ]

        front =
          el(
            [
              Animation.change([width(px(w))], 240, :linear),
              height(px(20)),
              Transform.move_x(8),
              Background.color(:blue),
              Event.on_click({:front, route}) | events
            ],
            none()
          )

        el(
          [
            width(px(32)),
            height(fill()),
            Background.color(:red),
            Event.on_click(:under),
            Nearby.in_front(front)
          ],
          none()
        )
      end

      def render(%{pose: {:paired_hover, x, enter}}) do
        row([width(fill()), height(fill())], [
          el(
            [
              Animation.change([width(px(12))], 400, :linear),
              height(px(20)),
              Background.color(:blue),
              Animation.animate([[Transform.move_x(x)], [Transform.move_x(44)]], 1200, :linear),
              Interactive.mouse_over([Background.color(:green)]),
              Event.on_mouse_enter(enter),
              Event.on_mouse_leave(:out)
            ],
            none()
          )
        ])
      end

      def render(%{pose: {:enter_pair, axis, goal, msg}}) do
        {flow, dims, changes, shift} =
          case axis do
            :width ->
              {&row/2, fn n -> [width(px(n))] end,
               [Animation.change([width(px(goal))], 400, :linear), height(px(16))],
               &Transform.move_x/1}

            :turn ->
              {&row/2, fn n -> [width(px(n)), Transform.rotate(if n == 8, do: 0, else: 180)] end,
               [
                 height(px(16)),
                 Animation.change([width(px(goal))], 400, :linear),
                 Animation.change(
                   [Transform.rotate(%{32 => 0, 48 => 90, 40 => 360}[goal])],
                   150,
                   :linear
                 )
               ], &Transform.move_x/1}

            :height ->
              {&column/2, fn n -> [height(px(n))] end,
               [Animation.change([height(px(goal))], 400, :linear), width(px(16))],
               &Transform.move_y/1}

            :fade ->
              opacity = %{32 => 0.25, 48 => 0.75, 40 => 1.0}

              {&row/2, fn n -> [width(px(n)), Transform.alpha(if n == 8, do: 1.0, else: 0.5)] end,
               [
                 height(px(16)),
                 Animation.change([width(px(goal))], 200, :linear),
                 Animation.change([Transform.alpha(Map.fetch!(opacity, goal))], 400, :ease_in)
               ], &Transform.move_x/1}

            axis when axis in [:box, :box_fade] ->
              fade = fn goal -> if axis == :box_fade, do: [Transform.alpha(goal)], else: [] end
              goals = %{32 => 0.25, 48 => 0.75, 40 => 1.0}

              {&row/2,
               fn n ->
                 [width(px(n)), height(px(n / 2)) | fade.(if n == 8, do: 1.0, else: 0.5)]
               end,
               [
                 Animation.change([width(px(goal))], 200, :linear),
                 Animation.change([height(px(goal / 2))], 400, :linear)
               ] ++
                 Enum.map(fade.(Map.fetch!(goals, goal)), &Animation.change([&1], 350, :ease_in)),
               &Transform.move_x/1}
          end

        flow.([width(fill()), height(fill())], [
          el(
            changes ++
              [
                Background.color(:red),
                Animation.animate_enter([dims.(8), dims.(32)], 1, :linear),
                Animation.animate(
                  [
                    [shift.(8), Background.color(:blue)],
                    [shift.(16), Background.color(:blue)]
                  ],
                  300,
                  :linear
                ),
                Event.on_click(msg)
              ],
            none()
          )
        ])
      end

      def render(%{pose: {:held_style, id, color}}) do
        el(
          [
            key(id),
            width(px(32)),
            height(px(32)),
            Background.color(color),
            Event.on_mouse_down(id),
            Interactive.mouse_down([Background.color(:green)])
          ],
          none()
        )
      end

      def render(%{pose: {:mouse_row, order}}) do
        row(
          [],
          Enum.map(order, fn id ->
            el(
              [
                key(id),
                width(px(32)),
                height(px(32)),
                Event.on_mouse_enter({:enter, id}),
                Event.on_mouse_leave({:leave, id}),
                Event.on_mouse_up({:up, id}),
                Event.on_mouse_move({:move, id})
              ],
              none()
            )
          end)
        )
      end

      def render(%{pose: {:controlled_slider, max_value, width, value, route}}) do
        Input.slider(
          [
            width(px(width)),
            height(px(32)),
            Slider.config(max: max_value),
            Event.on_change(route)
          ],
          value
        )
      end

      def render(%{pose: {:slider, value, route}}) do
        thumb =
          el(
            [width(px(16)), height(px(16)), Background.color(:red), Event.on_click(route)],
            none()
          )

        Input.slider([height(px(32)), Slider.config(thumb: thumb)], value)
      end

      def render(%{pose: {:rail, mode, route}}) do
        el(
          [Scroll.config(thumb: :never, track: [visibility: mode, color: :green, width: 10])],
          el(
            [width(px(64)), height(px(64)), scrollbar_y(), Event.on_scroll(route)],
            el(
              [width(px(64)), height(px(200)), Background.color(:red), Event.on_click(route)],
              none()
            )
          )
        )
      end

      def render(%{pose: {:detour, color, route}}) do
        column([width(fill()), height(fill())], [
          el(
            [
              key(:marker),
              width(fill()),
              height(px(24)),
              Background.color(color),
              Event.on_click(route)
            ],
            none()
          ),
          Input.text([key(route), width(fill()), height(fill()), Event.on_change(route)], "")
        ])
      end

      def render(%{pose: {:editor, route, value}}),
        do:
          Input.text([key(:query), width(fill()), height(fill()), Event.on_change(route)], value)

      def render(%{pose: {:bindings, key_name, recipient}}),
        do:
          Input.text(
            [
              key(:query),
              width(fill()),
              height(fill()),
              Event.on_key_down(key_name, {recipient, :down}),
              Event.on_key_press(key_name, {recipient, :press})
            ],
            "x"
          )

      def render(%{pose: {:wrapped_reset, text}}), do: wrapped(38, :new, text)
      def render(%{pose: {:wrapped_field, w, route}}), do: wrapped(w, route, "abcdefg")

      def render(%{pose: {:spaced_editor, kind, w, gap, route}}),
        do:
          apply(Input, kind, [
            [
              key(:query),
              width(px(w)),
              height(fill()),
              Font.family("spaced"),
              Font.size(16),
              Font.letter_spacing(gap),
              Event.on_change(route)
            ],
            "iiii"
          ])

      def render(%{pose: :font_notice}),
        do:
          Input.text(
            [
              key(:query),
              width(fill()),
              height(fill()),
              Font.family("late"),
              Font.size(20),
              Event.on_change(:edit)
            ],
            "iiii"
          )

      def render(%{pose: {:edit_geometry, size, route}}),
        do:
          Input.text(
            [
              key(:query),
              width(fill()),
              height(fill()),
              Font.family(:monospace),
              Font.size(size),
              Event.on_change(route)
            ],
            "abcd"
          )

      def render(%{pose: :fling}),
        do:
          el(
            [width(fill()), height(px(64)), scrollbar_y(), Event.on_scroll(:pan)],
            el([width(fill()), height(px(10_064)), Background.color(:red)], none())
          )

      def render(%{pose: :feedback}) do
        row(
          [],
          for k <- [:a, :b] do
            el(
              [
                width(px(32)),
                height(px(64)),
                Background.color(:gray),
                Interactive.mouse_over([Background.color(:green)]),
                Event.on_mouse_enter({:enter, k}),
                Event.on_mouse_leave({:leave, k})
              ],
              none()
            )
          end
        )
      end

      def render(%{pose: {:listeners, sink, completed_key}}) do
        el(
          [
            width(fill()),
            height(fill()),
            Background.color(:red),
            Event.on_mouse_move({sink, :motion}),
            Event.on_key_down(:a, {sink, :down}),
            Event.on_key_up(:a, {sink, :up}),
            Event.on_key_press(completed_key, {sink, :completed})
          ],
          none()
        )
      end

      def render(%{pose: {:focus, msg, color}}),
        do:
          el(
            [
              width(fill()),
              height(fill()),
              Background.color(color),
              Event.on_focus({:focus, msg}),
              Event.on_press({:press, msg})
            ],
            none()
          )

      def render(%{pose: {:scroll, pos, route}}) do
        column(
          [width(px(64)), height(px(64)), scrollbar_y(), scroll_y(pos), Event.on_scroll(route)],
          Enum.map([:red, :blue], fn c ->
            el([width(px(64)), height(px(64)), Background.color(c), Event.on_click(c)], none())
          end)
        )
      end

      def render(%{pose: {:list, pos}}) do
        column(
          [width(px(64)), height(px(64)), scrollbar_y(), scroll_y(pos)],
          for i <- 0..63 do
            el(
              [
                key(i),
                width(px(64)),
                height(px(16)),
                Background.color(if(i < 60, do: :red, else: :blue)),
                Event.on_click({:row, i})
              ],
              none()
            )
          end
        )
      end

      def render(%{pose: {:packed_menu, sibling}}) do
        menu =
          el(
            [width(fill()), height(px(10)), Background.color(:green), Event.on_click(:menu)],
            none()
          )

        card = el([width(px(12)), height(px(20))], none())

        column([width(px(64)), height(px(64)), Background.color(:blue), Event.on_click(:paper)], [
          wrapped_column(
            [width(content()), height(fill()), spacing_xy(6, 4), Nearby.in_front(menu)],
            [card, card]
          ),
          el([width(px(8)), height(px(sibling))], none())
        ])
      end

      def render(%{pose: {:pack, words, msg}}) do
        row([width(fill()), height(fill())], [
          wrapped_column([width(content()), height(px(60)), spacing_xy(6, 4)], [
            paragraph([width(px(48))], [text(words)]),
            el(
              [width(px(20)), height(px(20)), Background.color(:red), Event.on_click(msg)],
              none()
            )
          ]),
          el(
            [width(fill()), height(px(8)), Background.color(:blue), Event.on_click(:peer)],
            none()
          )
        ])
      end

      def render(%{pose: {:row, h, msg}}) do
        row([width(px(64)), height(px(h))], [
          image([height(fill()), Event.on_click(msg)], "test_assets/single_axis_wide.png"),
          el(
            [width(px(8)), height(px(8)), Background.color(:blue), Event.on_click(:next)],
            none()
          )
        ])
      end

      def render(%{pose: {:share, h, msg}}) do
        column([height(px(48))], [
          image(
            [height(min(content(), fill())), Event.on_click(msg)],
            "test_assets/single_axis_wide.png"
          ),
          el(
            [width(px(64)), height(px(h)), Background.color(:blue), Event.on_click(:next)],
            none()
          )
        ])
      end

      def render(%{pose: {color, msg}}),
        do:
          el(
            [width(fill()), height(fill()), Background.color(color), Event.on_click(msg)],
            none()
          )

      defp wrapped(w, route, text),
        do:
          Input.multiline(
            [
              key(:memo),
              width(px(w)),
              height(fill()),
              Font.family(:monospace),
              Font.size(14),
              Event.on_change(route)
            ],
            text
          )

      def handle_input(e, s),
        do:
          (
            send(s.to, {:raw, e})
            {:noreply, s}
          )

      def handle_info({:pose, pose}, s), do: {:noreply, Viewport.rerender(%{s | pose: pose})}

      def handle_info(m, s),
        do:
          (
            send(s.to, {:routed, m})
            {:noreply, s}
          )
    end

    setup do
      v = start_supervised!({View, [api: @api, to: self()]})
      r = Emerge.renderer(v)
      selected = if @api == :headless, do: :raster, else: @api
      assert {:ok, %{rendering_api: %{selected: ^selected}}} = EmergeSkia.renderer_info(r)
      gate(r, :opportunity, false)
      send(v, {:pose, {:red, :a}})
      serial = stage(:installed, 2)
      output(r, :red)
      # Consume the setup capture before any test holds the next pin.
      stage(:pinned, 2)
      %{v: v, r: r, serial: serial}
    end

    test "text commits target the installed endpoint and route during replacement", %{v: v, r: r} do
      send(v, {:pose, {:editor, :old, "a"}})
      stage(:installed, 3)
      click_point(r, {8.0, 8.0})
      stage(:installed, 3)
      gate(r, :opportunity, true)
      send(v, {:pose, {:editor, :new, "Z"}})
      stage(:ready, 4)
      assert :ok = EmergeSkia.send_input(r, {:text_preedit, {"猫", {0, 1}}})
      assert :ok = EmergeSkia.send_input(r, {:text_commit, {"b", []}})
      assert_receive {:routed, {:old, "ab"}}
      assert :ok = EmergeSkia.send_input(r, {:text_preedit, {"に", nil}})
      gate(r, :opportunity, false)
      stage(:installed, 4)
      assert :ok = EmergeSkia.send_input(r, {:text_commit, {"!", []}})
      assert_receive {:routed, {:new, "Z!"}}
      refute_received {:routed, _}
    end

    test "focused key edges use installed bindings and installed callback epochs", %{v: v, r: r} do
      key = fn k, action -> assert :ok == EmergeSkia.send_input(r, {:key, {k, action, []}}) end
      send(v, {:pose, {:bindings, :b, :old}})
      stage(:installed, 3)
      click_point(r, {12.0, 5.0})
      gate(r, :opportunity, true)
      send(v, {:pose, {:bindings, :b, :new}})
      stage(:ready, 4)
      key.(:b, :press)
      assert_receive {:routed, {:old, :down}}
      gate(r, :opportunity, false)
      stage(:installed, 4)
      key.(:b, :release)
      assert_receive {:routed, {:new, :press}}
      key.(:b, :press)
      assert_receive {:routed, {:new, :down}}
      send(v, {:pose, {:bindings, :c, :last}})
      stage(:installed, 5)
      # An absent source cannot be resurrected by reinstalling the same matcher.
      send(v, {:pose, {:bindings, :b, :rebound}})
      stage(:installed, 6)
      key.(:b, :release)
      send(v, {:pose, {:bindings, :c, :last}})
      stage(:installed, 7)
      key.(:b, :release)
      key.(:c, :release)
      key.(:c, :press)
      key.(:c, :release)
      assert_receive {:routed, {:last, :down}}
      assert_receive {:routed, {:last, :press}}
      refute_received {:routed, _}
    end

    test "a width change installs multiline hit rows with their callback epoch", %{v: v, r: r} do
      send(v, {:pose, {:wrapped_field, 20, :old}})
      stage(:installed, 3)
      gate(r, :opportunity, true)
      send(v, {:pose, {:wrapped_field, 38, :new}})
      stage(:ready, 4)
      click_point(r, {0.5, 23.0})
      assert :ok = EmergeSkia.send_input(r, {:text_commit, {"!", []}})
      assert_receive {:routed, {:old, "ab!cdefg"}}
      gate(r, :opportunity, false)
      stage(:installed, 4)
      click_point(r, {0.5, 23.0})
      assert :ok = EmergeSkia.send_input(r, {:text_commit, {"?", []}})
      assert_receive {:routed, {:new, "ab!c?defg"}}
      refute_received {:routed, _}
    end

    test "navigation can outrun presentation but not the installed wrap width", %{v: v, r: r} do
      send(v, {:pose, {:wrapped_field, 20, :old}})
      stage(:installed, 3)
      gate(r, :opportunity, true)
      send(v, {:pose, {:wrapped_field, 38, :new}})
      stage(:ready, 4)
      click_point(r, {0.5, 3.0})
      commit = fn s -> assert :ok == EmergeSkia.send_input(r, {:text_commit, {s, []}}) end
      press = fn k -> assert :ok == EmergeSkia.send_input(r, {:key, {k, :press, []}}) end
      commit.("XYZ")
      assert_receive {:routed, {:old, "XYZabcdefg"}}
      press.(:arrow_down)
      commit.("!")
      assert_receive {:routed, {:old, "XYZab!cdefg"}}
      gate(r, :opportunity, false)
      stage(:installed, 4)
      press.(:home)
      press.(:end)
      commit.("?")
      assert_receive {:routed, {:new, "XYZab!cd?efg"}}
      refute_received {:routed, _}
    end

    test "a pending editor touch cannot pick into a replacement", %{v: v, r: r} do
      send(v, {:pose, {:wrapped_field, 38, :old}})
      stage(:installed, 3)

      touch = fn phase ->
        assert :ok == EmergeSkia.send_input(r, {:touch, {1, phase, {0.0, 5.0}}})
      end

      touch.(:down)
      gate(r, :opportunity, true)
      send(v, {:pose, {:wrapped_reset, "XYZ"}})
      stage(:ready, 4)
      gate(r, :opportunity, false)
      stage(:installed, 4)
      touch.(:up)
      assert :ok == EmergeSkia.send_input(r, {:text_commit, {"!", []}})
      assert_receive {:routed, {:new, "XYZ!"}}
      refute_received {:routed, _}
    end

    test "slider slot pixels and click route move together at install", %{v: v, r: r} do
      send(v, {:pose, {:slider, 0.0, :old}})
      stage(:installed, 3)
      gate(r, :opportunity, true)
      send(v, {:pose, {:slider, 1.0, :new}})
      stage(:ready, 4)
      assert {:ok, <<255, 0, 0, 255>>} = EmergeSkia.render_to_pixels(r, region: {4, 12, 1, 1})
      click_point(r, {4.0, 12.0})
      assert_receive {:routed, {:old, %{x: 4.0, y: 4.0}}}, 2000
      gate(r, :opportunity, false)
      stage(:installed, 4)
      assert {:ok, <<0, 0, 0, 0>>} = EmergeSkia.render_to_pixels(r, region: {4, 12, 1, 1})
      click_point(r, {52.0, 12.0})
      assert_receive {:routed, {:new, %{x: 4.0, y: 4.0}}}, 2000
    end

    test "pointer picks use the installed editor's pen positions and route", %{v: v, r: r} do
      send(v, {:pose, {:edit_geometry, 10, :old}})
      stage(:installed, 3)
      gate(r, :opportunity, true)
      send(v, {:pose, {:edit_geometry, 30, :new}})
      stage(:ready, 4)
      click_point(r, {18.0, 5.0})
      assert :ok = EmergeSkia.send_input(r, {:text_commit, {"!", []}})
      assert_receive {:routed, {:old, "abc!d"}}
      gate(r, :opportunity, false)
      stage(:installed, 4)
      click_point(r, {18.0, 5.0})
      assert :ok = EmergeSkia.send_input(r, {:text_commit, {"?", []}})
      assert_receive {:routed, {:new, "a?bc!d"}}
      refute_received {:routed, _}
    end

    if @api == :headless do
      defp check_detour(r, color, route, expected) do
        output(r, color)
        click(r, route)
        click_point(r, {48.0, 40.0})
        assert :ok = EmergeSkia.send_input(r, {:text_commit, {"!", []}})
        assert_receive {:routed, {^route, ^expected}}, 2000
        refute_received {:routed, _}
      end

      for final <- [:red, :blue], middle <- [:reject, :installed] do
        test "stalled B (#{middle}) before #{final}: pixels, clicks and editor change only on install",
             %{v: v, r: r} do
          send(v, {:pose, {:detour, :red, :original}})
          stage(:installed, 3)
          gate(r, :claimed, true)
          send(v, {:pose, {:detour, :green, :middle}})
          claim = stage(:claimed, 4)
          gate(r, :opportunity, true)
          send(v, {:pose, {:detour, unquote(final), :last}})
          stage(:ready, 5)
          check_detour(r, :red, :original, "!")

          if unquote(middle == :reject), do: gate(r, :reject, true)
          gate(r, :claimed, false)
          assert stage(unquote(middle), 4) == claim

          if unquote(middle == :reject) do
            check_detour(r, :red, :original, "!!")
          else
            check_detour(r, :green, :middle, "!")
          end

          gate(r, :opportunity, false)
          stage(:installed, 5)
          check_detour(r, unquote(final), :last, "!")
        end
      end

      test "a ready exit still leaves clicks on the installed card; its visible ghost does not",
           %{v: v, r: r} do
        send(v, {:pose, {:depart, true}})
        stage(:installed, 3)
        gate(r, :opportunity, true)
        send(v, {:pose, {:depart, false}})
        stage(:ready, 4)
        click_point(r, {8.0, 4.0})
        assert_receive {:routed, {:card, %{x: 8.0, y: 4.0}}}
        gate(r, :opportunity, false)
        stage(:installed, 4)
        click_point(r, {8.0, 4.0})
        await_pixel(r, 4, {8, 4, 1, 1}, <<0, 0, 255, 255>>)
        refute_received {:routed, {:card, _}}
        click_point(r, {8.0, 4.0})
        assert_receive {:routed, {:peer, %{x: 8.0, y: 4.0}}}
      end

      defp await_follower(r, revision) do
        click_point(r, {8.0, 4.0})

        receive do
          {:routed, {:peer, %{x: 8.0, y: 4.0}}} -> :ok
          {:routed, {:card, _}} -> flunk("a ghost received a click")
        after
          10 ->
            stage(:installed, revision)
            await_follower(r, revision)
        end
      end

      test "an unseen shrinking container keeps its live routes until the cut installs", %{
        v: v,
        r: r
      } do
        send(v, {:pose, {:shrink_row, true}})
        stage(:installed, 3)
        gate(r, :opportunity, true)
        send(v, {:pose, {:shrink_row, false}})
        stage(:ready, 4)
        Process.sleep(450)
        click_point(r, {8.0, 4.0})
        assert_receive {:routed, {:card, %{x: 8.0, y: 4.0}}}
        gate(r, :opportunity, false)
        stage(:installed, 4)
        click_point(r, {8.0, 4.0})
        refute_received {:routed, {:card, _}}
        # The follower runs from x=24 to x=0. Only its installed terminal
        # inverse gives local x=8 at the original red coordinate.
        await_follower(r, 4)
      end

      for kind <- [:entrance, :regular_start] do
        test "holding the first ready #{kind} past its duration does not consume its clock", %{
          v: v,
          r: r
        } do
          gate(r, :opportunity, true)
          send(v, {:pose, {unquote(kind), :blue, :new}})
          stage(:ready, 3)
          Process.sleep(300)
          click_point(r, {52.0, 4.0})
          assert_receive {:routed, {:a, _}}
          gate(r, :opportunity, false)
          stage(:installed, 3)
          # Look at the first blue delivered frame, not whichever frame is current
          # by the time the test process runs. Initial solid host frames are red/white.
          assert_receive {:emerge_skia_frame,
                          %{
                            storage: %VideoInterop.Binary{
                              data: <<0, 0, 0, 0, _::binary-size(188), 0, 0, 255, 255, _::binary>>
                            }
                          }},
                         1000

          assert_receive {:emerge_skia_frame,
                          %{
                            storage: %VideoInterop.Binary{
                              data: <<0, 0, 0, 0, _::binary-size(92), 0, 0, 255, 255, _::binary>>
                            }
                          }},
                         1000

          await_pixel(r, 3, {4, 4, 1, 1}, <<0, 0, 255, 255>>)
          click_point(r, {4.0, 4.0})
          assert_receive {:routed, {:new, _}}
        end
      end

      for axis <- [:width, :height, :box, :fade, :box_fade, :turn] do
        test "rejecting the #{axis} entrance release starts neither successor", %{v: v, r: r} do
          axis = unquote(axis)
          point = if unquote(axis != :height), do: &{&1, 2.0}, else: &{2.0, &1}
          gate(r, :opportunity, true)
          send(v, {:pose, {:enter_pair, axis, 32, :original}})
          stage(:ready, 3)
          send(v, {:pose, {:enter_pair, axis, 48, :entering}})
          stage(:ready, 4)
          gate(r, :commands, true)
          gate(r, :opportunity, false)
          first = stage(:installed, 4)
          # The installed first extent starts the 1ms entrance. Its next sampled
          # opportunity is the release, with row zero and the pending dimension source.
          gate(r, :claimed, true)
          gate(r, :commands, false)
          assert_receive {:emerge_stage, :claimed, release, 4} when release > first, 5000
          gate(r, :opportunity, true)
          send(v, {:pose, {:enter_pair, axis, 40, :latest}})
          stage(:ready, 5)
          gate(r, :reject, true)
          gate(r, :claimed, false)
          assert stage(:reject, 4) == release
          Process.sleep(450)
          assert {:ok, <<255, 0, 0, 255>>} = EmergeSkia.render_to_pixels(r, region: {2, 2, 1, 1})
          click_point(r, point.(2.0))
          {u, vlocal} = point.(2.0)
          assert_receive {:routed, {:entering, %{x: ^u, y: ^vlocal}}}
          gate(r, :commands, true)
          gate(r, :opportunity, false)
          stage(:installed, 5)
          refute_received {:emerge_stage, :installed, ^release, 4}
          # Hold the following draw so we can inspect this exact installation.
          blue =
            if unquote(axis in [:fade, :box_fade]),
              do: <<0, 0, 128, 128>>,
              else: <<0, 0, 255, 255>>

          expected =
            :binary.copy(<<0, 0, 0, 0>>, 8) <>
              :binary.copy(blue, 32) <> <<0, 0, 0, 0>>

          region = if unquote(axis != :height), do: {0, 2, 41, 1}, else: {2, 0, 1, 41}
          assert {:ok, ^expected} = EmergeSkia.render_to_pixels(r, region: region)

          if unquote(axis in [:box, :box_fade]) do
            assert {:ok, <<^blue::binary-size(4), 0, 0, 0, 0>>} =
                     EmergeSkia.render_to_pixels(r, region: {12, 15, 1, 2})
          end

          click_point(r, point.(10.0))
          assert_receive {:routed, {:latest, %{x: release_x, y: release_y}}}
          # A half turn covers the same blue rectangle but reverses the local pick.
          {ex, ey} = if unquote(axis == :turn), do: {30, 14}, else: {2, 2}
          assert_in_delta release_x, ex, 0.001
          assert_in_delta release_y, ey, 0.001
          gate(r, :commands, false)

          {x, y} = point.(55)
          await_pixel(r, 5, {trunc(x), trunc(y), 1, 1}, <<0, 0, 255, 255>>)

          if unquote(axis in [:box, :box_fade]),
            do: await_pixel(r, 5, {52, 19, 1, 1}, <<0, 0, 255, 255>>)

          click_point(r, point.(52.0))
          assert_receive {:routed, {:latest, %{x: lx, y: ly}}}
          {ex, ey} = point.(36.0)
          assert_in_delta lx, ex, 0.5
          assert_in_delta ly, ey, 0.5
        end
      end

      test "an unseen wrap line cannot move a pick or advance either fill clock", %{v: v, r: r} do
        point = {34.0, 3.0}
        region = {34, 3, 1, 1}
        gate(r, :opportunity, true)
        send(v, {:pose, {:wrap_pool, :discarded}})
        stage(:ready, 3)
        send(v, {:pose, {:wrap_pool, :latest}})
        stage(:ready, 4)
        Process.sleep(450)
        click_point(r, point)
        assert_receive {:routed, {:a, %{x: 34.0, y: 3.0}}}
        gate(r, :commands, true)
        gate(r, :opportunity, false)
        stage(:installed, 4)
        assert {:ok, <<0, 0, 255, 255>>} = EmergeSkia.render_to_pixels(r, region: region)
        click_point(r, point)
        assert_receive {:routed, {:latest, %{x: 34.0, y: 3.0}}}
        gate(r, :commands, false)
        # Terminal first line is [17, 26, 17] with two 2px gaps.
        await_pixel(r, 4, {63, 3, 1, 1}, <<255, 255, 255, 255>>)
        click_point(r, point)
        assert_receive {:routed, {:divider, %{x: 15.0, y: 3.0}}}
        refute_received {:routed, {:discarded, _}}
      end

      test "an unseen mixed wrap forecast neither starts the loop nor moves the pick", %{
        v: v,
        r: r
      } do
        gate(r, :opportunity, true)
        send(v, {:pose, {:wrap_pool, {:mixed, 26}, :discarded}})
        stage(:ready, 3)
        send(v, {:pose, {:wrap_pool, {:mixed, 64}, :latest}})
        stage(:ready, 4)
        Process.sleep(450)
        click_point(r, {34.0, 3.0})
        assert_receive {:routed, {:a, %{x: 34.0, y: 3.0}}}
        gate(r, :commands, true)
        gate(r, :opportunity, false)
        stage(:installed, 4)
        # Finite width 48, divider occupies line two, looping width 2. Compare
        # both boundaries before the first receipt has had a chance to advance.
        for {x, y, rgba} <- [
              {47, 3, <<0, 0, 255, 255>>},
              {48, 3, <<0, 0, 0, 0>>},
              {1, 26, <<255, 255, 255, 255>>},
              {2, 26, <<0, 0, 0, 0>>}
            ] do
          assert {:ok, ^rgba} = EmergeSkia.render_to_pixels(r, region: {x, y, 1, 1})
        end

        click_point(r, {1.0, 26.0})
        assert_receive {:routed, {:latest, %{x: 1.0, y: 2.0}}}
        gate(r, :commands, false)
        await_pixel(r, 4, {63, 3, 1, 1}, <<0, 0, 255, 255>>)
        refute_received {:routed, {:discarded, _}}
      end

      test "a measured but uninstalled label does not change a wrap pick", %{v: v, r: r} do
        # A fixed point in the final white cell belongs to that cell in both
        # layouts, but the wider label moves its origin to the right.
        region = {0, 0, 64, 64}

        terminal = fn title ->
          EmergeSkia.TreeRenderer.render_to_pixels(
            View.render(%{pose: {:wrap_pool, {:label, title}, :terminal}}),
            [otp_app: :emerge, width: 64, height: 64],
            5000
          )
        end

        left = fn bytes ->
          Enum.find(0..63, fn x ->
            binary_part(bytes, 4 * (256 + x), 4) == <<255, 255, 255, 255>>
          end)
        end

        old = terminal.("WW")
        new = terminal.("WWW")
        a = left.(old)
        b = left.(new)
        assert b > a + 2
        point = {b + 2.0, 4.0}
        send(v, {:pose, {:wrap_pool, {:label, "WW"}, :old}})
        stage(:installed, 3)
        await_pixel(r, 3, region, old)
        gate(r, :opportunity, true)
        send(v, {:pose, {:wrap_pool, {:label, "WWW"}, :latest}})
        stage(:ready, 4)
        click_point(r, point)
        assert_receive {:routed, {:old, %{x: old_x, y: 4.0}}}
        assert_in_delta old_x, b + 2 - a, 1
        gate(r, :opportunity, false)
        stage(:installed, 4)
        await_pixel(r, 4, region, new)
        click_point(r, point)
        assert_receive {:routed, {:latest, %{x: new_x, y: 4.0}}}
        assert_in_delta new_x, 2, 1
      end

      test "an unseen image aspect cannot move the installed wrap-line pick", %{v: v, r: r} do
        old = "test_assets/alpha_grid.png"
        new = "test_assets/single_axis_wide.png"

        terminal = fn file ->
          EmergeSkia.TreeRenderer.render_to_pixels(
            View.render(%{pose: {:wrap_pool, file, :terminal}}),
            [otp_app: :emerge, width: 64, height: 64],
            5000
          )
        end

        region = {0, 0, 64, 64}
        point = {49.5, 4.0}
        send(v, {:pose, {:wrap_pool, old, :old}})
        stage(:installed, 3)
        await_pixel(r, 3, region, terminal.(old))
        gate(r, :opportunity, true)
        send(v, {:pose, {:wrap_pool, new, :latest}})
        stage(:ready, 4)
        click_point(r, point)
        assert_receive {:routed, {:old, %{x: 0.5, y: 4.0}}}
        gate(r, :opportunity, false)
        stage(:installed, 4)
        await_pixel(r, 4, region, terminal.(new))
        click_point(r, point)
        assert_receive {:routed, {:photo, %{x: 35.5, y: 4.0}}}
      end

      for kind <- [:flowing_column, :image_column, :title_row] do
        test "an uninstalled #{kind} edit cannot move the follower or supply a source", %{
          v: v,
          r: r
        } do
          check_uninstalled_edit(v, r, unquote(kind))
        end
      end

      defp check_uninstalled_edit(v, r, kind) do
        {region, axis, point, offset} =
          if kind == :title_row,
            do: {{0, 2, 64, 1}, :x, fn x -> {x + 2.0, 2.0} end, fn x -> 4 * (128 + x) end},
            else: {{62, 0, 1, 64}, :y, fn y -> {2.0, y + 2.0} end, fn y -> 4 * (64 * y + 62) end}

        marker = fn pixels ->
          Enum.find(0..63, fn i -> binary_part(pixels, offset.(i), 4) == <<0, 0, 255, 255>> end)
        end

        installed = fn ->
          {:ok, p} = EmergeSkia.render_to_pixels(r, region: {0, 0, 64, 64})
          marker.(p)
        end

        {old, discarded, new} =
          case kind do
            :title_row ->
              {"S", "Something long", "Labels"}

            :image_column ->
              {"test_assets/single_axis_wide.png", "test_assets/alpha_inverse.png",
               "test_assets/alpha_grid.png"}

            :flowing_column ->
              {"one", String.duplicate("text wraps into another line", 4),
               "text wraps into another line"}
          end

        stripe = fn pixels ->
          for i <- 0..63, into: <<>>, do: binary_part(pixels, offset.(i), 4)
        end

        ordinary = fn value ->
          plain = View.render(%{pose: {kind, value, :latest}})

          EmergeSkia.TreeRenderer.render_to_pixels(
            plain,
            [otp_app: :emerge, width: 64, height: 64],
            5000
          )
        end

        terminal = ordinary.(new)
        goal = marker.(terminal)
        expected = stripe.(terminal)

        send(v, {:pose, {kind, old, :old}})
        stage(:installed, 3)
        await_pixel(r, 3, region, stripe.(ordinary.(old)))
        source = installed.()
        assert is_integer(goal) and goal > source
        gate(r, :opportunity, true)

        revision =
          if kind != :image_column do
            send(v, {:pose, {kind, discarded, :discarded}})
            stage(:ready, 4)
            5
          else
            # Opening the image and delivering its pixels can produce multiple
            # ready scenes for this single revision while installation is held.
            4
          end

        send(v, {:pose, {kind, new, :latest}})
        stage(:ready, revision)
        click_point(r, point.(source))
        assert_receive {:routed, {:old, %{^axis => old_local}}}
        Process.sleep(400)
        gate(r, :commands, true)
        gate(r, :opportunity, false)
        stage(:installed, revision)
        assert installed.() == source
        click_point(r, point.(source))
        assert_receive {:routed, {:latest, %{^axis => ^old_local}}}
        gate(r, :commands, false)
        await_pixel(r, revision, region, expected)
        click_point(r, point.(goal))
        assert_receive {:routed, {:latest, %{^axis => local}}}
        assert_in_delta local, 2.0, 1.0
        refute_received {:routed, {:discarded, _}}
      end

      test "an unseen width-change target cannot become a replacement's source or click origin",
           %{v: v, r: r} do
        send(v, {:pose, {:width_change, 12, :old_peer}})
        stage(:installed, 3)
        gate(r, :opportunity, true)
        send(v, {:pose, {:width_change, 52, :unseen_peer}})
        stage(:ready, 4)
        send(v, {:pose, {:width_change, 30, :new_peer}})
        stage(:ready, 5)
        click_point(r, {36.0, 6.0})
        assert_receive {:routed, {:old_peer, %{x: 24.0, y: 6.0}}}
        gate(r, :opportunity, false)
        stage(:installed, 5)
        # If 52 was used as source this point is red on the first frame.
        assert {:ok, <<0, 0, 255, 255>>} = EmergeSkia.render_to_pixels(r, region: {42, 6, 1, 1})
        await_pixel(r, 5, {29, 6, 1, 1}, <<255, 0, 0, 255>>)
        click_point(r, {36.0, 6.0})
        assert_receive {:routed, {:new_peer, %{x: 6.0, y: 6.0}}}, 2000
        refute_received {:routed, {:unseen_peer, _}}
      end

      defp register_mono(r) do
        mono =
          Path.expand(
            "../../native/emerge_skia/src/fonts/jetbrains-mono/JetBrainsMonoNL-Regular.ttf",
            __DIR__
          )

        :ok = EmergeSkia.load_font_file(r, "spaced", 400, false, mono)
        stage(:installed, 2)
      end

      test "predicted multiline selection uses the installed spacing, strike and width", %{
        r: r,
        v: v
      } do
        register_mono(r)
        send(v, {:pose, {:spaced_editor, :multiline, 36, 4, :old}})
        stage(:installed, 3)
        gate(r, :opportunity, true)
        send(v, {:pose, {:spaced_editor, :multiline, 64, 0, :new}})
        stage(:ready, 4)
        click_point(r, {0.0, 3.0})
        :ok = EmergeSkia.send_input(r, {:text_commit, {"XYZ", []}})
        assert_receive {:routed, {:old, "XYZiiii"}}
        # Old lines: XY | Zi | ii | i. The new width/spacing would fit six.
        :ok = EmergeSkia.send_input(r, {:key, {:arrow_down, :press, [:shift]}})
        :ok = EmergeSkia.send_input(r, {:text_commit, {"!", []}})
        assert_receive {:routed, {:old, "XYZ!ii"}}
        gate(r, :opportunity, false)
        stage(:installed, 4)
        :ok = EmergeSkia.send_input(r, {:key, {:end, :press, []}})
        :ok = EmergeSkia.send_input(r, {:text_commit, {"?", []}})
        assert_receive {:routed, {:new, "XYZ!ii?"}}
      end

      test "ready letter spacing leaves the installed custom editor stops and route alone", %{
        r: r,
        v: v
      } do
        register_mono(r)
        send(v, {:pose, {:spaced_editor, :text, 64, 0, :old}})
        stage(:installed, 3)
        gate(r, :opportunity, true)
        send(v, {:pose, {:spaced_editor, :text, 64, 10, :new}})
        stage(:ready, 4)
        click_point(r, {16.0, 5.0})
        :ok = EmergeSkia.send_input(r, {:text_commit, {"!", []}})
        assert_receive {:routed, {:old, "ii!ii"}}
        gate(r, :opportunity, false)
        stage(:installed, 4)
        click_point(r, {22.0, 5.0})
        :ok = EmergeSkia.send_input(r, {:text_commit, {"?", []}})
        assert_receive {:routed, {:new, "i?i!ii"}}
      end

      test "a ready font notice cannot change installed editor picks", %{v: v, r: r} do
        send(v, {:pose, :font_notice})
        installed = stage(:installed, 3)
        assert {:ok, prior} = EmergeSkia.render_to_pixels(r)
        gate(r, :opportunity, true)

        path =
          Path.expand(
            "../../native/emerge_skia/src/fonts/jetbrains-mono/JetBrainsMonoNL-Regular.ttf",
            __DIR__
          )

        assert :ok = EmergeSkia.load_font_file(r, "late", 400, false, path)
        assert_receive {:emerge_stage, :ready, serial, 3} when serial > installed, 5000
        assert {:ok, ^prior} = EmergeSkia.render_to_pixels(r)
        click_point(r, {10.0, 5.0})
        assert :ok = EmergeSkia.send_input(r, {:text_commit, {"!", []}})
        assert_receive {:routed, {:edit, "ii!ii"}}
        gate(r, :opportunity, false)
        stage(:installed, 3)
        click_point(r, {17.0, 5.0})
        assert :ok = EmergeSkia.send_input(r, {:text_commit, {"?", []}})
        assert_receive {:routed, {:edit, "i?i!ii"}}
      end

      test "virtual taps use the installed descriptor; a changed key cancels the pending tap", %{
        r: r,
        v: v
      } do
        touch = fn phase ->
          assert :ok == EmergeSkia.send_input(r, {:touch, {1, phase, {12, 48}}})
        end

        send(v, {:pose, {:soft, "A"}})
        stage(:installed, 3)
        gate(r, :opportunity, true)
        send(v, {:pose, {:soft, "B"}})
        stage(:ready, 4)
        touch.(:down)
        touch.(:up)
        assert_receive {:routed, {:edit, "A"}}
        touch.(:down)
        gate(r, :opportunity, false)
        stage(:installed, 4)
        touch.(:up)
        touch.(:down)
        touch.(:up)
        assert_receive {:routed, {:edit, "AB"}}
        refute_received {:routed, _}
      end

      test "only installed front growth reaches a stationary pointer; withdrawal keeps the pixels",
           %{r: r, v: v} do
        point = {28.0, 5.0}
        assert :ok = EmergeSkia.send_input(r, {:pointer_move, point})
        gate(r, :claimed, true)
        send(v, {:pose, {:front, 40, :discarded}})
        claim = stage(:claimed, 3)
        send(v, {:pose, {:front, 8, :over}})
        stage(:ready, 4)
        gate(r, :opportunity, true)
        gate(r, :reject, true)
        gate(r, :claimed, false)
        assert stage(:reject, 3) == claim
        refute_received {:routed, _}
        gate(r, :opportunity, false)
        stage(:installed, 4)
        assert {:ok, <<255, 0, 0, 255>>} = EmergeSkia.render_to_pixels(r, region: {28, 5, 1, 1})
        click_point(r, point)
        assert_receive {:routed, {:under, %{x: 28.0, y: 5.0}}}
        send(v, {:pose, {:front, 40, :over}})
        assert_receive {:routed, {:over, %{x: 20.0, y: 5.0}}}, 1500
        refute_received {:routed, _}
        await_pixel(r, 5, {47, 5, 1, 1}, <<0, 0, 255, 255>>)

        for x <- [42.0, 28.0] do
          local = x - 8.0
          :ok = EmergeSkia.send_input(r, {:pointer_move, {x, 5.0}})
          assert_receive {:routed, {:move, %{x: ^local, y: 5.0}}}
        end

        click_point(r, point)
        assert_receive {:routed, {:up, %{x: 20.0, y: 5.0}}}
        assert_receive {:routed, {:front, :over, %{x: 20.0, y: 5.0}}}
        assert {:ok, before} = EmergeSkia.render_to_pixels(r)
        send(v, {:pose, {:front, 40, :silent}})
        stage(:installed, 6)
        assert {:ok, ^before} = EmergeSkia.render_to_pixels(r)
        click_point(r, point)
        assert_receive {:routed, {:front, :silent, %{x: 20.0, y: 5.0}}}
        :ok = EmergeSkia.send_input(r, {:pointer_enter, false})
        refute_receive {:routed, _}, 40
      end

      test "a rejected paired pose under a stationary pointer cannot activate hover", %{
        r: r,
        v: v
      } do
        assert :ok = EmergeSkia.send_input(r, {:pointer_move, {28.0, 5.0}})
        gate(r, :claimed, true)
        send(v, {:pose, {:paired_hover, 24, :discarded}})
        claim = stage(:claimed, 3)
        send(v, {:pose, {:paired_hover, 20, :over}})
        stage(:ready, 4)
        gate(r, :opportunity, true)
        gate(r, :reject, true)
        gate(r, :claimed, false)
        assert stage(:reject, 3) == claim
        assert {:ok, <<255, 0, 0, 255>>} = EmergeSkia.render_to_pixels(r, region: {28, 5, 1, 1})
        refute_received {:routed, _}
        gate(r, :opportunity, false)
        stage(:installed, 4)
        refute_received {:emerge_stage, :installed, _, 3}
        assert_receive {:routed, {:over, %{x: 8.0, y: 5.0}}}, 1500
        await_pixel(r, 4, {28, 5, 1, 1}, <<0, 255, 0, 255>>)
        assert_receive {:routed, {:out, _}}, 1500
        await_pixel(r, 4, {55, 5, 1, 1}, <<0, 0, 255, 255>>)
        refute_received {:routed, {:discarded, _}}
        refute_received {:routed, {:over, _}}
      end

      test "press selection on an installed attachment cannot style its ready replacement", %{
        r: r,
        v: v
      } do
        send(v, {:pose, {:held_style, :old, :red}})
        stage(:installed, 3)
        gate(r, :opportunity, true)
        send(v, {:pose, {:held_style, :new, :blue}})
        stage(:ready, 4)
        button_at(r, :press, {5.0, 5.0})
        assert_receive {:routed, {:old, %{x: 5.0, y: 5.0}}}
        output(r, :red)
        gate(r, :opportunity, false)
        stage(:installed, 4)
        output(r, :blue)
        button_at(r, :release, {5.0, 5.0})
        button_at(r, :press, {5.0, 5.0})
        assert_receive {:routed, {:new, _}}
        await_pixel(r, 4, {5, 5, 1, 1}, <<0, 255, 0, 255>>)
      end

      test "a ready replacement cannot withdraw an installed listener; removal sends no final leave",
           %{v: v, r: r} do
        send(v, {:pose, {:mouse_row, [:a, :b]}})
        stage(:installed, 3)
        assert :ok = EmergeSkia.send_input(r, {:pointer_move, {39.5, 7.0}})
        assert_receive {:routed, {:enter, :b, %{x: 7.5, y: 7.0}}}
        assert_receive {:routed, {:move, :b, _}}
        gate(r, :opportunity, true)
        send(v, {:pose, {:mouse_row, [:new, :replacement]}})
        stage(:ready, 4)
        button_at(r, :release, {39.5, 7.0})
        assert_receive {:routed, {:up, :b, %{x: 7.5, y: 7.0}}}
        assert :ok = EmergeSkia.send_input(r, {:pointer_enter, false})
        assert_receive {:routed, {:leave, :b, %{x: 7.5, y: 7.0}}}
        assert :ok = EmergeSkia.send_input(r, {:pointer_move, {39.5, 7.0}})
        assert_receive {:routed, {:move, :b, _}}
        assert_receive {:routed, {:enter, :b, _}}
        gate(r, :opportunity, false)
        stage(:installed, 4)
        assert_receive {:routed, {:enter, :replacement, %{x: 7.5, y: 7.0}}}
        button_at(r, :release, {39.5, 7.0})
        assert_receive {:routed, {:up, :replacement, _}}
        refute_received {:routed, _}
      end

      test "held slider uses installed rail, range and route, never writes through replacement",
           %{v: v, r: r} do
        send(v, {:pose, {:controlled_slider, 100, 64, 0, :old}})
        stage(:installed, 3)
        button_at(r, :press, {9.0, 16.0})
        gate(r, :opportunity, true)
        send(v, {:pose, {:controlled_slider, 1, 50, 0, :new}})
        stage(:ready, 4)
        assert :ok = EmergeSkia.send_input(r, {:pointer_move, {32.0, 16.0}})
        assert_receive {:routed, {:old, 50.0}}, 2000
        gate(r, :opportunity, false)
        stage(:installed, 4)

        assert {:ok, <<255, 255, 255, 255>>} =
                 EmergeSkia.render_to_pixels(r, region: {9, 16, 1, 1})

        assert :ok = EmergeSkia.send_input(r, {:pointer_move, {41.0, 16.0}})
        button_at(r, :release, {41.0, 16.0})
        button_at(r, :press, {25.0, 16.0})
        assert_receive {:routed, {:new, 0.5}}, 2000
        button_at(r, :release, {25.0, 16.0})
        refute_received {:routed, {:new, 1.0}}
      end

      for source <- [:mouse, :touch] do
        @source source
        test "a #{@source} release trajectory waits for installation rather than queuing missed ticks",
             %{
               v: v,
               r: r
             } do
          send(v, {:pose, :fling})
          stage(:installed, 3)
          gate(r, :opportunity, true)

          contact = fn phase, y ->
            assert :ok == Emerge.TestSupport.Headless.contact(r, @source, phase, 5, y)
          end

          contact.(:down, 45)
          Process.sleep(16)
          contact.(:move, -155)
          assert_receive {:routed, {:pan, %{y: 0.02}}}
          contact.(:up, -155)
          assert_receive {:routed, {:pan, %{y: first}}} when first > 0.02, 1_000
          refute_receive {:routed, {:pan, _}}, 120
          gate(r, :opportunity, false)
          assert_receive {:routed, {:pan, %{y: next}}} when next > first, 1_000
        end
      end

      test "a staged inherited rail does not claim its gutter until installed", %{v: v, r: r} do
        send(v, {:pose, {:rail, :never, :old}})
        stage(:installed, 3)
        gate(r, :opportunity, true)
        send(v, {:pose, {:rail, :always, :new}})
        stage(:ready, 4)
        click_point(r, {60.0, 45.0})
        assert_receive {:routed, {:old, %{x: 60.0, y: 45.0}}}
        gate(r, :opportunity, false)
        stage(:installed, 4)
        click_point(r, {60.0, 45.0})
        assert_receive {:routed, {:new, %{y: pos}}} when pos > 0.0 and pos <= 1.0
        refute_received {:routed, {:new, %{x: 60.0}}}
      end

      test "A to B to A during a held layout coalesces pixels but not hover edges", %{v: v, r: r} do
        send(v, {:pose, :feedback})
        start = stage(:installed, 3)
        gate(r, :layout, true)
        move = fn x -> assert :ok = EmergeSkia.send_input(r, {:pointer_move, {x, 7}}) end
        move.(3)
        assert_receive {:emerge_stage, :layout, held, 3} when held > start, 1000
        move.(35)
        move.(3)

        actual =
          for _ <- 1..5 do
            assert_receive {:routed, event}, 1000
            event
          end

        local = %{x: 3.0, y: 7.0}

        assert actual == [
                 {:enter, :a, local},
                 {:leave, :a, %{x: 35.0, y: 7.0}},
                 {:enter, :b, local},
                 {:leave, :b, %{x: -29.0, y: 7.0}},
                 {:enter, :a, local}
               ]

        gate(r, :layout, false)
        assert stage(:installed, 3) == held
        output(r, :green)

        assert {:ok, <<128, 128, 128, 255>>} =
                 EmergeSkia.render_to_pixels(r, region: {35, 5, 1, 1})

        next = held + 1
        refute_receive {:emerge_stage, :layout, ^next, 3}, 80
        refute_received {:routed, _}
      end

      test "callback-only handoff keeps a held selector but does not switch its sink before installation",
           %{v: v, r: r} do
        parent = self()
        new = start_supervised!({Task, fn -> forward(parent) end})
        send(v, {:pose, {:listeners, parent, :a}})
        stage(:installed, 3)
        key = fn name, edge -> assert :ok = EmergeSkia.send_input(r, {:key, {name, edge, []}}) end
        move = fn -> assert :ok = EmergeSkia.send_input(r, {:pointer_move, {3.0, 7.0}}) end
        key.(:tab, :press)
        gate(r, :opportunity, true)
        send(v, {:pose, {:listeners, new, :a}})
        stage(:ready, 4)
        move.()
        assert_receive {:motion, %{x: 3.0, y: 7.0}}
        key.(:a, :press)
        assert_receive :down
        gate(r, :claimed, true)
        gate(r, :opportunity, false)
        claim = stage(:claimed, 4)
        gate(r, :opportunity, true)
        gate(r, :reject, true)
        gate(r, :claimed, false)
        assert stage(:reject, 4) == claim
        move.()
        assert_receive {:motion, %{x: 3.0, y: 7.0}}
        refute_received {:new_sink, _}
        gate(r, :opportunity, false)
        stage(:installed, 4)
        key.(:a, :release)
        assert_receive {:new_sink, first}
        assert_receive {:new_sink, second}
        assert {first, second} == {:up, :completed}
        move.()
        assert_receive {:new_sink, {:motion, %{x: 3.0, y: 7.0}}}
        key.(:a, :press)
        assert_receive {:new_sink, :down}
        send(v, {:pose, {:listeners, new, :b}})
        stage(:installed, 5)
        key.(:a, :release)
        assert_receive {:new_sink, :up}
        key.(:b, :release)
        # A later ordinary motion is a mailbox barrier for the new sink.
        move.()
        assert_receive {:new_sink, final}
        assert final == {:motion, %{x: 3.0, y: 7.0}}
        refute_received :completed
        refute_received {:raw, {:pointer_move, _}}
        refute_received {:raw, {:key, _}}
      end

      defp forward(parent) do
        receive do
          m ->
            send(parent, {:new_sink, m})
            forward(parent)
        end
      end

      test "a held focus registry cannot change payload-free key routes until installation", %{
        v: v,
        r: r
      } do
        send(v, {:pose, {:focus, :old, :red}})
        stage(:installed, 3)
        gate(r, :opportunity, true)
        send(v, {:pose, {:focus, :new, :blue}})
        stage(:ready, 4)
        assert :ok = EmergeSkia.send_input(r, {:key, {:tab, :press, []}})
        assert_receive {:routed, {:focus, :old}}
        assert :ok = EmergeSkia.send_input(r, {:key, {:enter, :press, []}})
        assert_receive {:routed, {:press, :old}}
        output(r, :red)
        gate(r, :opportunity, false)
        stage(:installed, 4)
        output(r, :blue)
        assert :ok = EmergeSkia.send_input(r, {:key, {:enter, :press, []}})
        assert_receive {:routed, {:press, :new}}
        refute_received {:routed, {:focus, :new}}
      end
    end

    test "two computed command sets before a draw claim replay only the newer one", %{v: v, r: r} do
      gate(r, :commands, true)
      send(v, {:pose, {:green, :b}})
      stage(:computed, 3)
      send(v, {:pose, {:blue, :c}})
      c = stage(:computed, 4)
      click(r, :a)
      gate(r, :commands, false)
      assert stage(:drawing, 4) == c
      assert stage(:installed, 4) == c
      refute_received {:emerge_stage, :drawing, _, 3}
      output(r, :blue)
      click(r, :c)
    end

    test "two completed images before the opportunity install only the newer pixels and routes",
         %{v: v, r: r} do
      gate(r, :opportunity, true)
      send(v, {:pose, {:green, :b}})
      stage(:ready, 3)
      send(v, {:pose, {:blue, :c}})
      c = stage(:ready, 4)
      output(r, :red)
      click(r, :a)
      gate(r, :opportunity, false)
      assert stage(:installed, 4) == c
      refute_received {:emerge_stage, :installed, _, 3}
      output(r, :blue)
      click(r, :c)
    end

    test "a held then rejected image turn keeps the installed pixels, inverse and callback together",
         %{
           v: v,
           r: r
         } do
      point = {32.0, 13.0}
      send(v, {:pose, {:image, 0, :old_art}})
      stage(:installed, 3)
      # Readiness may install a second frame of the same revision.
      await_pixel(r, 3, {32, 32, 1, 1}, <<255, 0, 0, 255>>)
      gate(r, :opportunity, true)
      send(v, {:pose, {:image, 45, :new_art}})
      stage(:ready, 4)

      old = fn ->
        assert {:ok, <<255, 255, 255, 255>>} =
                 EmergeSkia.render_to_pixels(r, region: {32, 13, 1, 1})

        click_point(r, point)
        assert_receive {:routed, {:host, %{x: 32.0, y: 13.0}}}, 2000
      end

      old.()
      gate(r, :claimed, true)
      gate(r, :opportunity, false)
      claim = stage(:claimed, 4)
      gate(r, :opportunity, true)
      gate(r, :reject, true)
      gate(r, :claimed, false)
      assert stage(:reject, 4) == claim
      old.()
      gate(r, :opportunity, false)
      stage(:installed, 4)
      assert {:ok, <<255, 0, 0, 255>>} = EmergeSkia.render_to_pixels(r, region: {32, 13, 1, 1})

      click_point(r, point)
      assert_receive {:routed, {:new_art, %{x: lx, y: ly}}}, 2000
      assert_in_delta lx, 16 - 19 / :math.sqrt(2), 0.002
      assert_in_delta ly, lx, 0.002
    end

    test "a ready animation cannot move the installed click route, even after a refused handoff",
         %{v: v, r: r} do
      check_ready_card(v, r, :moving)
    end

    test "a refused pixel resize leaves clicks on the installed scene", %{v: v, r: r} do
      check_ready_card(v, r, :resize)
    end

    defp check_ready_card(v, r, mode) do
      gate(r, :opportunity, true)
      send(v, {:pose, {:card, mode, :child}})
      stage(:ready, 3)
      click(r, :a)
      gate(r, :claimed, true)
      gate(r, :opportunity, false)
      claim = stage(:claimed, 3)
      gate(r, :opportunity, true)
      gate(r, :reject, true)
      gate(r, :claimed, false)
      assert stage(:reject, 3) == claim
      click(r, :a)
      gate(r, :opportunity, false)
      await_pixel(r, 3, {16, 4, 1, 1}, <<0, 0, 255, 255>>)
      click_point(r, {20.0, 4.0})
      assert_receive {:routed, {:marker, %{x: x, y: 4.0}}}, 2000
      assert_in_delta x, 4.0, 0.5
    end

    test "a refused layout turn cannot install its nested inverse or callback", %{v: v, r: r} do
      point = {20.0, 4.0}
      region = {20, 4, 1, 1}
      send(v, {:pose, {:card, :paint, :old}})
      stage(:installed, 3)
      gate(r, :opportunity, true)
      send(v, {:pose, {:card, :layout, :turned}})
      stage(:ready, 4)

      old = fn ->
        assert {:ok, <<255, 0, 0, 255>>} = EmergeSkia.render_to_pixels(r, region: region)
        click_point(r, point)
        assert_receive {:routed, {:old, %{x: 24.0, y: 8.0}}}, 2000
      end

      old.()
      gate(r, :claimed, true)
      gate(r, :opportunity, false)
      claim = stage(:claimed, 4)
      gate(r, :opportunity, true)
      gate(r, :reject, true)
      gate(r, :claimed, false)
      assert stage(:reject, 4) == claim
      old.()
      gate(r, :opportunity, false)
      stage(:installed, 4)
      assert {:ok, <<0, 0, 255, 255>>} = EmergeSkia.render_to_pixels(r, region: region)
      click_point(r, point)
      assert_receive {:routed, {:marker, %{x: 4.0, y: 4.0}}}, 2000
      click_point(r, {8.0, 36.0})
      assert_receive {:routed, {:turned, %{x: 4.0, y: 8.0}}}, 2000
      # A callback-only edit still waits for its own installation.
      gate(r, :opportunity, true)
      send(v, {:pose, {:card, :layout, :rerouted}})
      stage(:ready, 5)
      click_point(r, {8.0, 36.0})
      assert_receive {:routed, {:turned, %{x: 4.0, y: 8.0}}}, 2000
      gate(r, :opportunity, false)
      stage(:installed, 5)
      click_point(r, {8.0, 36.0})
      assert_receive {:routed, {:rerouted, %{x: 4.0, y: 8.0}}}, 2000
    end

    test "rejected paragraph packing cannot publish its new card or displace the installed peer",
         %{v: v, r: r} do
      region = {57, 3, 1, 1}
      send(v, {:pose, {:pack, "AA BB", :short}})
      stage(:installed, 3)
      gate(r, :opportunity, true)
      send(v, {:pose, {:pack, "AA BB CC DD EE", :long}})
      stage(:ready, 4)

      old = fn ->
        assert {:ok, <<0, 0, 255, 255>>} = EmergeSkia.render_to_pixels(r, region: region)
        click_point(r, {57.0, 3.0})
        assert_receive {:routed, {:peer, %{x: 9.0, y: 3.0}}}, 2000
      end

      old.()
      gate(r, :claimed, true)
      gate(r, :opportunity, false)
      claim = stage(:claimed, 4)
      gate(r, :opportunity, true)
      gate(r, :reject, true)
      gate(r, :claimed, false)
      assert stage(:reject, 4) == claim
      old.()
      gate(r, :opportunity, false)
      stage(:installed, 4)
      assert {:ok, <<255, 0, 0, 255>>} = EmergeSkia.render_to_pixels(r, region: region)
      click_point(r, {57.0, 3.0})
      assert_receive {:routed, {:long, %{x: 3.0, y: 3.0}}}, 2000
    end

    test "a ready height edit does not move an installed image or its sibling", %{v: v, r: r} do
      region = {34, 3, 1, 1}
      send(v, {:pose, {:row, 16, :old_image}})
      stage(:installed, 3)
      await_pixel(r, 3, region, <<0, 0, 255, 255>>)
      gate(r, :opportunity, true)
      send(v, {:pose, {:row, 24, :new_image}})
      stage(:ready, 4)
      assert {:ok, <<0, 0, 255, 255>>} = EmergeSkia.render_to_pixels(r, region: region)
      click_point(r, {34.0, 3.0})
      assert_receive {:routed, {:next, %{x: 2.0, y: 3.0}}}, 2000
      gate(r, :opportunity, false)
      stage(:installed, 4)
      assert {:ok, <<255, 0, 0, 255>>} = EmergeSkia.render_to_pixels(r, region: region)
      click_point(r, {34.0, 3.0})
      assert_receive {:routed, {:new_image, %{x: 34.0, y: 3.0}}}, 2000
    end

    test "a rejected bounded Column share retains the installed sibling and its local click", %{
      v: v,
      r: r
    } do
      region = {30, 36, 1, 1}
      send(v, {:pose, {:share, 16, :old}})
      stage(:installed, 3)
      await_pixel(r, 3, region, <<0, 0, 255, 255>>)
      gate(r, :opportunity, true)
      send(v, {:pose, {:share, 8, :grown}})
      stage(:ready, 4)

      old = fn ->
        assert {:ok, <<0, 0, 255, 255>>} = EmergeSkia.render_to_pixels(r, region: region)
        click_point(r, {30.0, 36.0})
        assert_receive {:routed, {:next, %{x: 30.0, y: 4.0}}}, 2000
      end

      old.()
      gate(r, :claimed, true)
      gate(r, :opportunity, false)
      claim = stage(:claimed, 4)
      gate(r, :opportunity, true)
      gate(r, :reject, true)
      gate(r, :claimed, false)
      assert stage(:reject, 4) == claim
      old.()
      gate(r, :opportunity, false)
      stage(:installed, 4)
      assert {:ok, <<255, 0, 0, 255>>} = EmergeSkia.render_to_pixels(r, region: region)
      click_point(r, {30.0, 36.0})
      assert_receive {:routed, {:grown, %{x: 30.0, y: 36.0}}}, 2000
    end

    test "B hands off while C is still drawing into a different target", %{v: v, r: r} do
      gate(r, :opportunity, true)
      send(v, {:pose, {:green, :b}})
      b = stage(:ready, 3)
      gate(r, :drawing, true)
      send(v, {:pose, {:blue, :c}})
      c = stage(:drawing, 4)
      gate(r, :opportunity, false)
      assert stage(:installed, 3) == b
      refute_received {:emerge_stage, :ready, _, 4}
      output(r, :green)
      click(r, :b)
      gate(r, :drawing, false)
      assert stage(:installed, 4) == c
      output(r, :blue)
      click(r, :c)
      # Change nothing but the BEAM listener. The older map cannot win.
      send(v, {:pose, {:blue, :d}})
      stage(:installed, 5)
      output(r, :blue)
      click(r, :d)
    end

    test "a press does not survive a skipped absence and remount of the same wire ID", %{r: r} do
      button(r, :press)
      assert_receive {:raw, {:pointer_button, {:left, :press, [], _}}}
      gate(r, :commands, true)

      assert :ok =
               Native.renderer_patch(
                 r,
                 Emerge.Engine.Patch.encode(Emerge.Engine.Patch.patch(1, nil))
               )

      stage(:computed, 3)

      {wire, _} =
        Emerge.Engine.DiffState.diff_and_encode_binary(
          Emerge.Engine.DiffState.new(),
          View.render(%{pose: {:blue, :a}})
        )

      assert :ok = Native.renderer_upload(r, wire)
      stage(:computed, 4)
      gate(r, :commands, false)
      stage(:installed, 4)
      output(r, :blue)
      button(r, :release)
      assert_receive {:raw, {:pointer_button, {:left, :release, [], _}}}
      refute_receive {:routed, {:a, _}}
      click(r, :a)
    end

    test "a definitely unsubmitted claim installs neither pixels nor callback routes", %{
      r: r,
      v: v
    } do
      gate(r, :claimed, true)
      send(v, {:pose, {:green, :b}})
      b = stage(:claimed, 3)
      send(v, {:pose, {:blue, :c}})
      stage(:ready, 4)
      click(r, :a)
      gate(r, :opportunity, true)
      gate(r, :reject, true)
      gate(r, :claimed, false)
      assert stage(:reject, 3) == b
      output(r, :red)
      click(r, :a)
      gate(r, :opportunity, false)
      stage(:installed, 4)
      refute_received {:emerge_stage, :installed, _, 3}
      output(r, :blue)
      click(r, :c)
    end

    test "delayed capture reads the installation it pinned, not a later frame", %{v: v, r: r} do
      gate(r, :pinned, true)
      read = Task.async(fn -> EmergeSkia.render_to_pixels(r, region: {5, 5, 1, 1}) end)
      stage(:pinned, 2)
      send(v, {:pose, {:blue, :c}})
      stage(:installed, 3)
      click(r, :c)
      gate(r, :pinned, false)
      assert {:ok, <<255, 0, 0, 255>>} = Task.await(read)
      output(r, :blue)
    end

    test "concurrent screenshots share a read without replacing an earlier pinned frame", %{
      v: v,
      r: r
    } do
      gate(r, :pinned, true)
      opts = [region: {5, 5, 1, 1}]
      read = fn -> Task.async(fn -> EmergeSkia.render_to_pixels(r, opts) end) end
      red = read.()
      stage(:pinned, 2)
      gate(r, :capture_queued, true)
      send(v, {:pose, {:blue, :c}})
      blue = stage(:installed, 3)
      readers = for _ <- 1..8, do: read.()
      for _ <- readers, do: stage(:capture_queued, 0)
      gate(r, :pinned, false)
      assert {:ok, <<255, 0, 0, 255>>} = Task.await(red)
      assert Task.await_many(readers) == List.duplicate({:ok, <<0, 0, 255, 255>>}, 8)
      assert stage(:pinned, 3) == blue
      refute_received {:emerge_stage, :pinned, _, _}
    end

    if @api == :headless do
      test "caller death in FEED and after a directory slice releases the writer and all private state",
           %{r: r, v: v} do
        {:ok, {session, 2}} = Native.renderer_revision_nif(r, nil)
        parent = self()
        wire = wide_replacement()
        {{doc, _}, {workspace, _}, {media, _}} = Native.renderer_storage_nif(r)

        for gate <- [:feed, :sliced] do
          gate(r, gate, true)

          {pid, mon} =
            spawn_monitor(fn -> Native.submit_revision(r, {session, 2}, wire, false, parent) end)

          stage(gate, 3)
          assert {:error, :busy} = Native.renderer_patch(r, wire)
          click(r, :a)
          pools_progress()
          Process.exit(pid, :kill)
          assert_receive {:DOWN, ^mon, :process, ^pid, :killed}
          assert_receive {:emerge_skia_credit, ^session}, 2_000
          assert {:ok, {^session, 2}} = Native.renderer_revision_nif(r, nil)

          {{used, doc_peak}, {^workspace, workspace_peak}, {^media, _}} =
            Native.renderer_storage_nif(r)

          assert used <= doc and doc_peak > doc
          if gate == :sliced, do: assert(workspace_peak > workspace)
          refute_received {:emerge_skia_credit, ^session}
          gate(r, gate, false)
        end

        send(v, {:pose, {:blue, :c}})
        stage(:installed, 3)
        output(r, :blue)
        click(r, :c)
      end

      test "expiry before commit and a lost reply after commit have distinct outcomes", %{r: r} do
        gate(r, :short_lease, true)
        gate(r, :sliced, true)
        pending = Task.async(fn -> Native.renderer_patch(r, wide_replacement()) end)
        stage(:sliced, 3)
        assert {:error, "edit ticket expired"} = Task.await(pending)
        assert {:ok, {session, 2}} = Native.renderer_revision_nif(r, nil)
        gate(r, :short_lease, false)
        gate(r, :sliced, false)
        gate(r, :applied, true)

        {pid, mon} =
          spawn_monitor(fn ->
            Native.renderer_patch(r, Emerge.Engine.Patch.encode(Emerge.Engine.Patch.patch(1, 1)))
          end)

        stage(:applied, 3)
        Process.exit(pid, :kill)
        assert_receive {:DOWN, ^mon, :process, ^pid, :killed}
        assert {:ok, {^session, 3}} = Native.renderer_revision_nif(r, nil)
        gate(r, :applied, false)
        stage(:installed, 3)
        output(r, :red)
        click(r, :a)
      end

      test "a new output generation replays the installed view without an edit, unlike capture",
           %{r: r, v: v, serial: serial} do
        assert {:ok, base} = Native.renderer_revision_nif(r, nil)
        assert {:ok, pixels} = EmergeSkia.render_to_pixels(r)
        assert stage(:pinned, 2) == serial
        assert_receive {:emerge_skia_frame, %{storage: %{data: ^pixels}}}
        assert_received {:emerge_stage, :layout, ^serial, 2}

        for next <- (serial + 1)..(serial + 2) do
          gate(r, :replay, true)
          assert stage(:layout, 2) == next
          assert stage(:installed, 2) == next
          assert_receive {:emerge_skia_frame, %{storage: %{data: ^pixels}}}
          assert {:ok, ^base} = Native.renderer_revision_nif(r, nil)
          click(r, :a)
          output(r, :red)
          assert stage(:pinned, 2) == next
        end

        send(v, {:pose, {:blue, :b}})
        assert stage(:installed, 3) == serial + 3
        refute_received {:emerge_stage, :installed, _, 2}
        refute_received {:emerge_skia_frame, %{storage: %{data: ^pixels}}}
        output(r, :blue)
        click(r, :b)
      end

      test "a full screenshot queue waits within the original timeout", %{r: r} do
        gate(r, :pinned, true)
        opts = [region: {2, 2, 1, 1}]
        reader = fn -> Task.async(fn -> EmergeSkia.render_to_pixels(r, opts) end) end
        pin = reader.()
        stage(:pinned, 2)
        gate(r, :capture_queued, true)
        expired = Task.async(fn -> EmergeSkia.render_to_pixels(r, [{:timeout, 250} | opts]) end)
        stage(:capture_queued, 0)
        readers = for _ <- 1..31, do: reader.()
        for _ <- readers, do: stage(:capture_queued, 0)
        assert {:error, "screenshot timed out"} = EmergeSkia.render_to_png(r, timeout: 50)
        assert {:error, "screenshot timed out"} = Task.await(expired)
        gate(r, :pinned, false)
        assert Task.await_many([pin | readers]) == List.duplicate({:ok, <<255, 0, 0, 255>>}, 32)
        stage(:pinned, 2)
        refute_received {:emerge_stage, :pinned, _, _}
        refute_received {:emerge_stage, :capture_queued, _, _}
      end

      test "an expired screenshot cannot cancel queued RGB and PNG readers", %{v: v, r: r} do
        gate(r, :pinned, true)
        read = Task.async(fn -> EmergeSkia.render_to_pixels(r, timeout: 250) end)
        stage(:pinned, 2)
        gate(r, :capture_queued, true)
        send(v, {:pose, {:blue, :b}})
        stage(:installed, 3)
        click(r, :b)
        png = Task.async(fn -> EmergeSkia.render_to_png(r, region: {5, 5, 2, 1}) end)
        assert {:error, "screenshot timed out"} = Task.await(read)

        rgb =
          Task.async(fn ->
            EmergeSkia.render_to_pixels(r, region: {5, 5, 1, 1}, pixel_format: :rgb888)
          end)

        stage(:capture_queued, 0)
        stage(:capture_queued, 0)
        gate(r, :pinned, false)
        assert {:ok, <<0, 0, 255>>} = Task.await(rgb)

        assert {:ok, <<137, "PNG", _::binary-size(12), 2::32, 1::32, _::binary>>} =
                 Task.await(png)

        output(r, :blue)
      end

      defp saturate_with_pinned_reader(r, v) do
        assert {:ok, %{session_id: id}} = EmergeSkia.renderer_status(r)
        gate(r, :pinned, true)
        read = Task.async(fn -> EmergeSkia.render_to_pixels(r) end)
        stage(:pinned, 2)
        gate(r, :layout, true)
        send(v, {:pose, {:green, :b}})
        stage(:layout, 3)

        for {color, msg, revision} <- [{:red, :c, 4}, {:blue, :d, 5}] do
          send(v, {:pose, {color, msg}})
          stage(:applied, revision)
        end

        assert {:error, :busy} = Native.renderer_patch(r, <<255>>)
        {id, read}
      end

      test "presenter panic cancels a pinned reader and survives cleanup with both successors full",
           %{r: r, v: v} do
        {id, read} = saturate_with_pinned_reader(r, v)
        gate(r, :panic_presenter, true)
        assert {:error, "renderer is stopped"} = Task.await(read)
        refute EmergeSkia.running?(r)

        for _ <- 1..2 do
          assert :ok = EmergeSkia.stop(r, timeout: 2000)

          assert {:ok,
                  %{
                    session_id: ^id,
                    state: :stopped,
                    cleanup_complete: true,
                    failure: %{
                      reason: "renderer worker panicked",
                      scope: :session,
                      recovery: :after_cleanup
                    }
                  }} = EmergeSkia.renderer_status(r)
        end

        for rev <- 3..5, do: refute_received({:emerge_stage, :installed, _, ^rev})
      end

      test "stop wakes a pinned reader and every waiter while both successor slots are full", %{
        r: r,
        v: v
      } do
        {id, read} = saturate_with_pinned_reader(r, v)
        gate(r, :capture_queued, true)
        others = for _ <- 1..4, do: Task.async(fn -> EmergeSkia.render_to_png(r) end)
        for _ <- others, do: stage(:capture_queued, 0)
        tasks = for _ <- 1..4, do: Task.async(fn -> EmergeSkia.stop(r, timeout: 2000) end)
        assert {:error, "renderer is stopped"} = Task.await(read)
        assert Task.await_many(others) == List.duplicate({:error, "renderer is stopped"}, 4)
        assert [:ok, :ok, :ok, :ok] = Task.await_many(tasks)

        assert {:ok, %{session_id: ^id, state: :stopped, cleanup_complete: true, failure: nil}} =
                 EmergeSkia.renderer_status(r)

        assert :ok = EmergeSkia.stop(r)
        for rev <- 3..5, do: refute_received({:emerge_stage, :installed, _, ^rev})
      end

      test "stop cancels an incomplete draft and a restarted session rejects its base", %{r: r} do
        {:ok, old} = Native.renderer_revision_nif(r, nil)
        gate(r, :sliced, true)
        pending = Task.async(fn -> Native.renderer_patch(r, wide_replacement()) end)
        stage(:sliced, 3)
        assert :ok = EmergeSkia.stop(r)
        assert {:error, "renderer is stopping"} = Task.await(pending)

        assert {:ok, next} =
                 EmergeSkia.start(%Emerge.Config{
                   output: %Emerge.Config.Headless{target: self(), size: {4, 4}},
                   renderer: [api: :raster],
                   assets: [otp_app: :emerge]
                 })

        on_exit(fn -> EmergeSkia.stop(next) end)
        assert {:error, :stale_base} = Native.submit_revision(next, old, <<>>, false, nil)
        assert {:ok, {_, 0}} = Native.renderer_revision_nif(next, nil)
      end

      test "a stalled layout accepts two successors; full refuses before inspecting wire", %{
        r: r,
        v: v
      } do
        gate(r, :layout, true)
        send(v, {:pose, {:green, :b}})
        stage(:layout, 3)

        for {color, msg, revision} <- [{:red, :c, 4}, {:blue, :d, 5}] do
          send(v, {:pose, {color, msg}})
          stage(:applied, revision)
        end

        assert {:ok, {session, 5}} = Native.renderer_revision_nif(r, nil)
        # Malformed, large and bit-offset. It must not get as far as decoding.
        bad = unaligned(:binary.copy(<<255>>, 4 * 1024 * 1024))
        assert {:error, :busy} = Native.renderer_patch(r, bad)
        assert {:error, :stale_base} = Native.submit_revision(r, {session, 4}, bad, false, nil)
        send(v, {:pose, {:green, :e}})
        output(r, :red)
        click(r, :a)
        gate(r, :layout, false)
        stage(:installed, 6)
        output(r, :green)
        click(r, :e)
      end

      test "an abandoned private draft cannot publish; prior layout and draw still progress", %{
        r: r,
        v: v
      } do
        gate(r, :commands, true)
        send(v, {:pose, {:green, :b}})
        stage(:computed, 3)
        gate(r, :writer, true)
        {writer, mon} = spawn_monitor(fn -> Native.submit_revision(r, nil, <<>>, true, nil) end)
        stage(:writer, 4)
        assert {:error, :busy} = Native.renderer_patch(r, <<255>>)
        gate(r, :commands, false)
        stage(:installed, 3)
        output(r, :green)
        click(r, :b)
        Process.exit(writer, :kill)
        assert_receive {:DOWN, ^mon, :process, ^writer, :killed}
        assert {:ok, {session, 3}} = Native.renderer_revision_nif(r, nil)
        send(v, {:pose, {:blue, :c}})
        gate(r, :writer, false)
        stage(:installed, 4)
        output(r, :blue)
        click(r, :c)
        # Once admitted, the same malformed but bit-offset input fails cleanly.
        assert {:error, why} = Native.renderer_patch(r, unaligned(<<255::size(8 * 5000)>>))
        assert is_binary(why)
        assert {:ok, {^session, 4}} = Native.renderer_revision_nif(r, nil)
      end

      defp unaligned(bytes) do
        size = byte_size(bytes)
        bits = <<1::1, bytes::binary, 0::7>>
        <<_::1, result::binary-size(^size), _::7>> = bits
        result
      end

      test "a claimed frame is immutable and neither dirty pool waits for its delivery", %{
        v: v,
        r: r
      } do
        gate(r, :claimed, true)
        send(v, {:pose, {:green, :b}})
        b = stage(:claimed, 3)
        send(v, {:pose, {:blue, :c}})
        c = stage(:ready, 4)
        output(r, :red)
        click(r, :a)
        pools_progress()
        assert :ok == EmergeSkia.set_log_target(r, nil)
        gate(r, :claimed, false)
        assert stage(:installed, 3) == b
        assert stage(:installed, 4) == c
        output(r, :blue)
      end
    end

    defp wide_replacement do
      children = for id <- 2000..2299, do: {:child, {:node, id, :none, %{}, []}}
      Emerge.Engine.Patch.encode(Emerge.Engine.Patch.patch(1, {:node, 1000, :row, %{}, children}))
    end

    defp pools_progress do
      wire = <<"EMRG", 11, 0::64, 0::64, 0::32, 0::32>>
      cpu = Task.async(fn -> Native.tree_roundtrip(wire) end)

      io =
        Task.async(fn ->
          :prim_file.read_file(Application.app_dir(:emerge, "priv/test_assets/alpha_grid.png"))
        end)

      Process.send_after(self(), :beat, 0)
      assert_receive :beat
      assert {:ok, ^wire} = Task.await(cpu)
      assert {:ok, <<137, "PNG", _::binary>>} = Task.await(io)
    end

    defp gate(r, s, hold), do: assert(:ok == Native.renderer_stage_nif(r, s, hold))

    defp stage(s, revision) do
      assert_receive {:emerge_stage, ^s, serial, ^revision}, 5_000
      serial
    end

    defp await_pixel(r, revision, region, pixel) do
      unless EmergeSkia.render_to_pixels(r, region: region) == {:ok, pixel} do
        stage(:installed, revision)
        await_pixel(r, revision, region, pixel)
      end
    end

    defp output(r, color) do
      pixel =
        %{red: <<255, 0, 0, 255>>, green: <<0, 255, 0, 255>>, blue: <<0, 0, 255, 255>>}[color]

      assert {:ok, ^pixel} = EmergeSkia.render_to_pixels(r, region: {5, 5, 1, 1})
    end

    if @api == :headless do
      test "a packed host and its fill-width menu change installed pixels and hits together", %{
        v: v,
        r: r
      } do
        send(v, {:pose, {:packed_menu, 20}})
        stage(:installed, 3)
        gate(r, :opportunity, true)
        send(v, {:pose, {:packed_menu, 21}})
        stage(:ready, 4)

        old = fn ->
          assert {:ok, <<0, 0, 255, 255>>} = EmergeSkia.render_to_pixels(r, region: {25, 5, 1, 1})
          click_point(r, {25.0, 5.0})
          assert_receive {:routed, {:paper, %{x: 25.0, y: 5.0}}}
        end

        old.()
        gate(r, :claimed, true)
        gate(r, :opportunity, false)
        claim = stage(:claimed, 4)
        gate(r, :opportunity, true)
        gate(r, :reject, true)
        gate(r, :claimed, false)
        assert stage(:reject, 4) == claim
        old.()
        gate(r, :opportunity, false)
        stage(:installed, 4)
        assert {:ok, <<0, 255, 0, 255>>} = EmergeSkia.render_to_pixels(r, region: {25, 5, 1, 1})
        click_point(r, {25.0, 5.0})
        assert_receive {:routed, {:menu, %{x: 25.0, y: 5.0}}}
      end

      test "a held or rejected long-list jump cannot install its window's pixels or routes", %{
        v: v,
        r: r
      } do
        send(v, {:pose, {:list, 0.0}})
        stage(:installed, 3)
        gate(r, :opportunity, true)
        # 960px of overflow → 956.25px. Both the row and its local Y
        # differ at the same screen pixel once this candidate is installed.
        send(v, {:pose, {:list, 255 / 256}})
        stage(:ready, 4)

        row = fn color, index, local_y ->
          output(r, color)
          click_point(r, {5.0, 5.0})
          assert_receive {:routed, {:row, ^index, %{x: 5.0, y: ^local_y}}}, 2000
        end

        row.(:red, 0, 5.0)
        gate(r, :claimed, true)
        gate(r, :opportunity, false)
        claim = stage(:claimed, 4)
        gate(r, :opportunity, true)
        gate(r, :reject, true)
        gate(r, :claimed, false)
        assert stage(:reject, 4) == claim
        row.(:red, 0, 5.0)
        gate(r, :opportunity, false)
        stage(:installed, 4)
        row.(:blue, 60, 1.25)
      end

      test "wheel bursts use the installed scroll route; held or rejected app jumps cannot replay older input",
           %{v: v, r: r} do
        wheel = fn ->
          assert :ok == EmergeSkia.send_input(r, {:pointer_scroll, {{0, -16}, {5, 5}}})
        end

        send(v, {:pose, {:scroll, 0.0, :old}})
        stage(:installed, 3)
        gate(r, :commands, true)
        wheel.()
        assert_receive {:routed, {:old, %{y: 0.25}}}
        wheel.()
        assert_receive {:routed, {:old, %{y: 0.5}}}
        send(v, {:pose, {:scroll, 0.25, :echo}})
        stage(:computed, 4)
        output(r, :red)
        gate(r, :commands, false)
        stage(:installed, 4)
        assert {:ok, <<0, 0, 255, 255>>} = EmergeSkia.render_to_pixels(r, region: {5, 40, 1, 1})
        gate(r, :opportunity, true)
        # A non-echo is an app replacement. Hold it after drawing, while the
        # display still owns the older attachment, geometry and callback route.
        send(v, {:pose, {:scroll, 1.0, :new}})
        stage(:ready, 5)
        wheel.()
        assert_receive {:routed, {:echo, %{y: 0.75}}}
        gate(r, :claimed, true)
        gate(r, :opportunity, false)
        claim = stage(:claimed, 5)
        gate(r, :opportunity, true)
        gate(r, :reject, true)
        gate(r, :claimed, false)
        assert stage(:reject, 5) == claim
        output(r, :red)
        click_point(r, {5.0, 5.0})
        assert_receive {:routed, {:red, %{y: 37.0}}}
        gate(r, :opportunity, false)
        stage(:installed, 5)
        output(r, :blue)
        click_point(r, {5.0, 5.0})
        assert_receive {:routed, {:blue, %{y: 5.0}}}
        wheel.()
        refute_receive {:routed, {:new, _}}, 20
        assert :ok == EmergeSkia.send_input(r, {:pointer_scroll, {{0, 16}, {5, 5}}})
        assert_receive {:routed, {:new, %{y: 0.75}}}
      end

      defp button_at(r, phase, point),
        do: assert(:ok == EmergeSkia.send_input(r, {:pointer_button, {:left, phase, [], point}}))
    else
      test "four held target leases stop a fifth draw, not edits, input or capture", %{r: r, v: v} do
        gate(r, :retain_targets, true)

        for {n, color} <- Enum.zip(3..6, [:green, :blue, :red, :green]) do
          send(v, {:pose, {color, n}})
          id = stage(:retain_targets, n)
          assert stage(:installed, n) == id
        end

        send(v, {:pose, {:blue, 7}})
        c = stage(:computed, 7)
        click(r, 6)
        output(r, :green)
        pools_progress()
        refute_received {:emerge_stage, :ready, _, 7}
        gate(r, :retain_targets, false)
        assert stage(:installed, 7) == c
        output(r, :blue)
        click(r, 7)
      end

      test "an uncertain reported handoff stops the output instead of installing or retrying it",
           %{r: r, v: v} do
        gate(r, :uncertain, true)
        send(v, {:pose, {:blue, :c}})
        c = stage(:uncertain, 3)
        assert :ok = EmergeSkia.stop(r)

        assert {:ok, %{cleanup_complete: true, failure: %{reason: "uncertain handoff (probe)"}}} =
                 EmergeSkia.renderer_status(r)

        refute_received {:emerge_stage, :installed, ^c, 3}
      end

      test "a fractional configure invalidates an unfinished proof and unstarted handoff, not the installed image",
           %{r: r, v: v} do
        sway(~s([title="^Owner isolation$"] floating enable, resize set 101 75))
        assert_receive {:raw, {:resize, {101, 75, 1.0}}}, 2_000
        wait_size(r, 101, 75)
        gate(r, :claimed, true)
        send(v, {:pose, {:green, :b}})
        stage(:claimed, 3)
        gate(r, :opportunity, true)
        gate(r, :sliced, true)
        pending = Task.async(fn -> Native.renderer_patch(r, wide_replacement()) end)
        stage(:sliced, 4)
        on_exit(fn -> sway("output HEADLESS-1 scale 1") end)
        sway("output HEADLESS-1 scale 1.5")
        assert_receive {:raw, {:resize, {152, 113, 1.5}}}, 3_000
        assert {:error, :busy} = Task.await(pending)
        assert {:ok, {_, 3}} = Native.renderer_revision_nif(r, nil)
        gate(r, :sliced, false)
        gate(r, :claimed, false)
        assert {:ok, pixels} = EmergeSkia.render_to_pixels(r)
        assert byte_size(pixels) == 101 * 75 * 4
        output(r, :red)
        point = fraction_pointer()
        {ax, ay} = mapped_click(point, :a, 1.0)
        send(v, {:pose, {:blue, :c}})
        stage(:ready, 4)
        gate(r, :opportunity, false)
        stage(:installed, 4)
        wait_size(r, 152, 113)
        output(r, :blue)
        {cx, cy} = mapped_click(point, :c, 1.5)
        assert_in_delta cx, ax * 152 / 101, 0.002
        assert_in_delta cy, ay * 113 / 75, 0.002
        pools_progress()
      end

      if @api in [:opengl, :vulkan] do
        test "a successful handoff reported after configure installs its own pixels, mapping and routes",
             %{r: r, v: v} do
          sway(~s([title="^Owner isolation$"] floating enable, resize set 101 75))
          assert_receive {:raw, {:resize, {101, 75, 1.0}}}, 2_000
          wait_size(r, 101, 75)
          gate(r, :handed, true)
          send(v, {:pose, {:green, :b}})
          b = stage(:handed, 3)
          gate(r, :opportunity, true)
          on_exit(fn -> sway("output HEADLESS-1 scale 1") end)
          sway("output HEADLESS-1 scale 1.5")
          assert_receive {:raw, {:resize, {152, 113, 1.5}}}, 3_000
          send(v, {:pose, {:blue, :c}})
          stage(:computed, 4)
          point = fraction_pointer()
          {ax, ay} = mapped_click(point, :a, 1.0)
          gate(r, :handed, false)
          assert stage(:installed, 3) == b
          wait_size(r, 101, 75)
          output(r, :green)
          assert {^ax, ^ay} = mapped_click(point, :b, 1.0)
          gate(r, :opportunity, false)
          stage(:installed, 4)
          wait_size(r, 152, 113)
          output(r, :blue)
          {cx, cy} = mapped_click(point, :c, 1.5)
          assert_in_delta cx, ax * 152 / 101, 0.002
          assert_in_delta cy, ay * 113 / 75, 0.002
        end
      end

      # The isolated virtual pointer speaks normalized 720x500, not logical
      # surface units. Reuse exactly the same physical point on both installs.
      defp fraction_pointer do
        %{"x" => x, "y" => y} = box(sway_query("get_tree"))

        [%{"rect" => %{"width" => w, "height" => h}}] =
          Enum.filter(sway_query("get_outputs"), &(&1["name"] == "HEADLESS-1"))

        {round((x + 45) * 720 / w), round((y + 35) * 500 / h)}
      end

      defp mapped_click({x, y}, msg, scale) do
        for {action, bit} <- [press: 1, release: 0] do
          File.write!(System.fetch_env!("EMERGE_STAGE_POINTER"), "#{x} #{y} #{bit}\n")
          assert_receive {:raw, {:pointer_button, {:left, ^action, [], {px, py}}}}, 2_000
          {px, py}
        end
        |> List.last()
        |> then(fn {px, py} ->
          assert_receive {:routed, {^msg, %{x: lx, y: ly}}}, 2_000
          assert_in_delta lx, px / scale, 0.002
          assert_in_delta ly, py / scale, 0.002
          {px, py}
        end)
      end

      defp sway_query(key) do
        assert System.fetch_env!("CARDS_TEST_DESKTOP") == System.fetch_env!("XDG_RUNTIME_DIR")

        {json, 0} =
          System.cmd(Path.join(System.fetch_env!("TOOLS"), "swaymsg"), ["-r", "-t", key])

        :json.decode(json)
      end

      defp wait_size(r, w, h, tries \\ 150)
      defp wait_size(_r, w, h, 0), do: flunk("no installation at #{w}x#{h}")

      defp wait_size(r, w, h, n) do
        case EmergeSkia.render_to_pixels(r) do
          {:ok, p} when byte_size(p) == w * h * 4 ->
            :ok

          _ ->
            Process.sleep(10)
            wait_size(r, w, h, n - 1)
        end
      end

      defp sway(command) do
        assert System.fetch_env!("CARDS_TEST_DESKTOP") == System.fetch_env!("XDG_RUNTIME_DIR")
        {json, 0} = System.cmd(Path.join(System.fetch_env!("TOOLS"), "swaymsg"), ["-r", command])
        assert Enum.all?(:json.decode(json), & &1["success"])
      end

      # Only the explicitly supplied, isolated Wayland virtual pointer may
      # generate input. Never drive the user's desktop.
      defp button_at(_r, phase, {px, py}) do
        %{"x" => x, "y" => y} = box(sway_query("get_tree"))

        File.write!(
          System.fetch_env!("EMERGE_STAGE_POINTER"),
          "#{x + round(px)} #{y + round(py)} #{if phase == :press, do: 1, else: 0}\n"
        )
      end

      defp box(%{"name" => "Owner isolation", "rect" => rect}), do: rect
      defp box(n), do: Enum.find_value(n["nodes"] ++ n["floating_nodes"], &box/1)
    end

    defp button(r, phase), do: button_at(r, phase, {5.0, 5.0})

    defp click_point(r, point) do
      for phase <- [:press, :release] do
        button_at(r, phase, point)
        assert_receive {:raw, {:pointer_button, {:left, ^phase, [], ^point}}}, 2_000
      end
    end

    defp click(r, msg) do
      click_point(r, {5.0, 5.0})
      assert_receive {:routed, {^msg, %{x: 5.0, y: 5.0}}}, 2_000
    end
  end
end
