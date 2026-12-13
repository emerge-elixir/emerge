# Opt-in socket test, not a physical seat. Build the small libwayland-server
# peer as described in plans/input-parity.md, then run this file in its own VM.
if peer = System.get_env("EMERGE_TEST_INPUT_PEER") do
  defmodule EmergeSkia.WaylandInputProtocolTest do
    use ExUnit.Case, async: false
    @peer peer
    defmodule View do
      use Emerge

      def mount(opts) do
        {:ok, %{to: opts[:to], field: {:first, ""}, kind: opts[:kind]},
         %Emerge.Config{
           output: %Emerge.Config.Window{backend: :wayland, size: {96, 48}},
           renderer: [api: :raster, raster_present: :cpu],
           input: [events: Map.get(%{mouse: [:pointer_button], size: [:resize]}, opts[:kind], [])],
           assets: [otp_app: :emerge]
         }}
      end

      def render(%{kind: :size}) do
        row([width(fill()), height(fill()), focus_on_mount(), Event.on_focus(:focused)], [
          el(
            [width(fill()), height(fill()), Background.color(:red), Event.on_click(:left)],
            none()
          ),
          el(
            [width(fill()), height(fill()), Background.color(:blue), Event.on_click(:right)],
            none()
          )
        ])
      end

      def render(%{kind: :bar}) do
        # Outer offset 60 puts the 32×64 port at (32,-30). After a quarter
        # turn its right edge is y=18 and local y runs from x=80 to x=16.
        column(
          [
            width(fill()),
            height(fill()),
            scrollbar_y(),
            scroll_y(0.5),
            focus_on_mount(),
            Event.on_focus(:focused),
            Event.on_scroll(:outer)
          ],
          [
            el([width(fill()), height(px(30))], none()),
            el(
              [
                center_x(),
                width(px(32)),
                height(px(64)),
                Transform.rotate(90),
                scrollbar_y(),
                scroll_y(0.25),
                Scroll.config(thumb: [visibility: :always, color: :green], track: :hit_only),
                Event.on_click(:body),
                Event.on_scroll(:inner)
              ],
              el([width(fill()), height(px(192)), Background.color(:blue)], none())
            ),
            el([width(fill()), height(px(74))], none())
          ]
        )
      end

      def render(%{kind: :target, field: {pose, _}}) do
        transform =
          case pose do
            :shift -> [Transform.move_x(28), Transform.move_y(-18)]
            :turn -> [Transform.rotate(90)]
            _ -> []
          end

        target =
          el(
            [
              width(px(64)),
              height(px(12)),
              Background.color(:red),
              Interactive.mouse_over([Background.color(:green)]),
              Event.on_mouse_move(:move),
              Event.on_mouse_enter(:over),
              Event.on_mouse_leave(:out) | transform
            ],
            none()
          )

        column(
          [
            width(fill()),
            height(fill()),
            Background.color(:white),
            scrollbar_y(),
            scroll_y(if(pose == :scroll, do: 18 / 96, else: 0.0)),
            focus_on_mount(),
            Event.on_focus(:focused)
          ],
          [
            el([width(fill()), height(px(20))], none()),
            el([width(fill()), height(px(56)), padding_xy(0, 10)], target),
            el([width(fill()), height(px(68))], none())
          ]
        )
      end

      def render(%{kind: :cursor, field: {phase, _}}) do
        focus = [focus_on_mount(), Event.on_focus(:focused)]

        panel =
          case phase do
            :first ->
              el(
                [width(px(64)), height(fill())],
                el(
                  [
                    width(px(32)),
                    height(fill()),
                    Background.color(:red),
                    Interactive.mouse_over([Background.color(:green)]),
                    Event.on_mouse_enter(:over),
                    Event.on_mouse_leave(:out)
                  ],
                  el([width(fill()), height(fill())], none())
                )
              )

            :style ->
              el(
                [
                  width(px(32)),
                  height(fill()),
                  Background.color(:yellow),
                  Interactive.mouse_over([Background.color(:green)])
                ],
                none()
              )

            phase ->
              start = [width(px(32)), Transform.move_x(0)]
              # Settle translation before the growing edge reaches the last probe.
              mid = [width(px(48)), Transform.move_x(8)]
              goal = [width(px(72)), Transform.move_x(8)]

              attrs =
                if phase == :grow,
                  do: [Animation.animate([start, mid, goal], 300, :linear)],
                  else: start

              el(
                [height(fill()), Background.color(:blue), Event.on_mouse_move(:panel) | attrs],
                none()
              )
          end

        el(
          [width(fill()), height(fill()), Nearby.in_front(panel) | focus],
          el(
            [
              width(fill()),
              height(fill()),
              Background.color(:white),
              if(phase == :first, do: Event.on_mouse_move(:paper))
            ],
            none()
          )
        )
      end

      def render(%{kind: :soft}) do
        row([width(fill()), height(fill())], [
          Input.multiline(
            [
              width(px(48)),
              height(fill()),
              focus_on_mount(),
              Event.on_focus(:focused),
              Event.on_change(:edit)
            ],
            ""
          ),
          el(
            [
              width(px(48)),
              height(fill()),
              Event.virtual_key(
                tap: {:text_and_key, "a", :a, []},
                hold: {:event, {self(), :held}},
                hold_ms: 500
              )
            ],
            none()
          )
        ])
      end

      def render(%{kind: :spaced_ime, field: {size, value}}) do
        Input.multiline(
          [
            key(:field),
            width(px(if(size == :wide, do: 80, else: 38))),
            height(fill()),
            Font.family("peer"),
            Font.size(16),
            Font.letter_spacing(4),
            Font.word_spacing(9),
            focus_on_mount(),
            Event.on_focus(:focused),
            Event.on_change(:edited)
          ],
          value
        )
      end

      def render(%{kind: kind, field: {phase, _}}) when kind in [:list_row, :nested_list_row] do
        nested? = kind == :nested_list_row
        h = if nested?, do: 30, else: 20

        children =
          if nested? do
            [
              Input.button(
                [
                  width(fill()),
                  height(fill()),
                  Interactive.mouse_over([Background.color(:red)]),
                  Event.on_click(:removed)
                ],
                paragraph([], [text("")])
              )
            ]
          else
            [text(""), text("")]
          end

        item =
          row(
            [
              key(:item),
              width(fill()),
              height(px(h)),
              Background.color(if(nested?, do: color_rgba(0, 0, 0, 0), else: :red)),
              Animation.animate_exit(
                [[Transform.move_y(0)], [Transform.move_y(-h)]],
                400,
                :linear
              )
            ],
            children
          )

        next =
          Input.button(
            [
              key(:next),
              width(fill()),
              height(px(h)),
              Background.color(:blue),
              focus_on_mount(),
              Event.on_focus(:focused),
              Event.on_click(:next)
            ],
            none()
          )

        column(
          [width(fill()), height(fill())],
          if(phase == :removed, do: [next], else: [item, next])
        )
      end

      def render(%{kind: :natural_offer}) do
        row([width(px(10)), height(px(48))], [
          column(
            [
              width(px(10)),
              height(fill()),
              Background.color(:blue),
              Animation.animate([[height(px(40))], [height(content())]], 800, :linear)
            ],
            [
              Input.button(
                [
                  width(px(10)),
                  height(px(4)),
                  Background.color(:red),
                  focus_on_mount(),
                  Event.on_focus(:focused),
                  Animation.animate([[height(px(8))], [height(fill())]], 1600, :linear, :loop)
                ],
                none()
              )
            ]
          )
        ])
      end

      def render(%{kind: :accordion, field: {phase, _}}), do: accordion(phase == :open, true)

      def render(%{kind: :paint_motion, field: {phase, _}}) do
        start = [Transform.move_x(0), Transform.move_y(0), Transform.scale(1), Transform.alpha(0)]

        goal = [
          Transform.move_x(60),
          Transform.move_y(4),
          Transform.scale(-1),
          Transform.alpha(1)
        ]

        attrs =
          if phase == :running, do: [Animation.animate([start, goal], 300, :linear)], else: start

        row([width(fill()), height(fill())], [
          Input.button(
            [
              width(px(20)),
              height(px(32)),
              Background.color(:blue),
              focus_on_mount(),
              Event.on_focus(:focused),
              Event.on_mouse_enter(:over),
              Event.on_mouse_down(:press),
              Event.on_mouse_move(:move) | attrs
            ],
            none()
          )
        ])
      end

      def render(%{kind: kind}) when kind in [:rotor, :size_motion] do
        rows =
          if kind == :rotor,
            do: [[rotate(0)], [rotate(90)]],
            else: [[width(px(40))], [width(px(16))]]

        row([width(fill()), height(fill())], [
          el(
            [
              width(px(40)),
              height(px(16)),
              Background.color(:red),
              Animation.animate(rows, 300, :linear)
            ],
            none()
          ),
          Input.button(
            [
              width(px(16)),
              height(px(32)),
              focus_on_mount(),
              Event.on_focus(:focused),
              Event.on_mouse_down(:marker),
              Background.color(:blue)
            ],
            none()
          )
        ])
      end

      def render(%{kind: :font_notice}) do
        Input.button(
          [
            width(fill()),
            height(fill()),
            Font.size(21),
            Font.family("peer"),
            focus_on_mount(),
            Event.on_focus(:focused)
          ],
          text("Ink 123")
        )
      end

      def render(%{kind: :styles}) do
        row([width(fill()), height(fill())], [
          Input.button(
            [
              width(px(48)),
              height(fill()),
              focus_on_mount(),
              Event.on_focus(:focused),
              Interactive.focused([Background.color(:red)]),
              Interactive.mouse_over([Transform.move_x(6)]),
              Interactive.mouse_down([Background.color(:green)])
            ],
            none()
          )
        ])
      end

      def render(%{kind: kind}) when kind in [:mouse, :mouse_unsubscribed] do
        subscribed? = kind == :mouse

        row([width(fill()), height(fill())], [
          Input.button(
            [
              width(px(48)),
              height(fill()),
              focus_on_mount(),
              Event.on_focus(:focused),
              Event.on_mouse_down(:down),
              Background.color(if(subscribed?, do: :red, else: :green)),
              if(subscribed?, do: Event.on_mouse_enter(:enter)),
              if(subscribed?, do: Event.on_mouse_leave(:leave))
            ],
            none()
          ),
          Input.text(
            [width(px(48)), height(fill()), Event.on_mouse_move(:move), Event.on_mouse_up(:up)],
            ""
          )
        ])
      end

      def render(%{kind: :slider}) do
        thumb = el([width(px(16)), height(px(16)), Background.color(:white)], none())

        Input.slider(
          [
            height(fill()),
            Slider.config(max: 100, step: 5, thumb: thumb),
            focus_on_mount(),
            Event.on_focus(:focused),
            Event.on_change(:volume)
          ],
          0
        )
      end

      def render(%{field: {id, value}, kind: kind}) do
        apply(Input, kind, [
          [
            key(id),
            focus_on_mount(),
            Event.on_focus(:focused),
            width(fill()),
            height(fill()),
            padding(4),
            Background.color(:white),
            Font.color(:black),
            Event.on_change(:edited),
            Event.on_key_down(:z, :blocked)
          ],
          value
        ])
      end

      def handle_input(event, s) do
        send(s.to, {:raw, event})
        {:noreply, s}
      end

      def accordion(open?, animate?) do
        h =
          if animate?,
            do: Animation.change([height(content())], 500, :linear),
            else: height(content())

        el(
          [width(fill()), height(fill())],
          column([width(fill())], [
            el(
              [width(fill()), h, Background.color(:red)],
              if(open?,
                do: paragraph([width(fill()), padding(6), Font.size(12)], [text("Open")]),
                else: none()
              )
            ),
            Input.button(
              [
                width(fill()),
                height(px(10)),
                Background.color(:blue),
                focus_on_mount(),
                Event.on_focus(:focused)
              ],
              none()
            )
          ])
        )
      end

      def handle_info({:field, f}, s), do: {:noreply, Viewport.rerender(%{s | field: f})}

      def handle_info(:unsubscribe, s),
        do: {:noreply, Viewport.rerender(%{s | kind: :mouse_unsubscribed})}

      def handle_info(msg, s) do
        send(s.to, {:routed, msg})
        {:noreply, s}
      end
    end

    defp start_peer(mode) do
      sock = System.fetch_env!("WAYLAND_DISPLAY")

      assert Path.type(sock) == :absolute && !File.exists?(sock),
             "supply an unused private socket path before starting Mix"

      p =
        Port.open({:spawn_executable, @peer}, [
          :binary,
          :exit_status,
          {:line, 8192},
          args: [sock, mode]
        ])

      assert_receive {^p, {:data, {:eol, "READY"}}}, 3000
      p
    end

    defp start(mode, kind \\ :text) do
      p = start_peer(mode)
      v = start_supervised!({View, [to: self(), kind: kind]})
      assert_receive {^p, {:data, {:eol, "FOCUS"}}}, 3000
      assert_receive {:routed, :focused}, 3000
      {p, v, Emerge.renderer(v)}
    end

    defp stop(p) do
      stop_supervised!(View)
      cmd(p, "quit")
      assert_receive {^p, {:exit_status, 0}}, 2000
    end

    defp cmd(p, line), do: Port.command(p, line <> "\n")

    test "configure and a malformed first upload do not present application content" do
      alias EmergeSkia.Native
      p = start_peer("slider")

      {:ok, r} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Window{backend: :wayland, size: {96, 48}},
          renderer: [api: :raster, raster_present: :cpu],
          input: [events: [:resize]],
          assets: [otp_app: :emerge]
        })

      try do
        reported(p, "FOCUS")
        reported(p, "FRAME")
        :ok = EmergeSkia.set_input_target(r, self())
        assert {:ok, {session, 0}} = Native.renderer_revision_nif(r, nil)
        cmd(p, "resize 144 72")
        assert_receive {:emerge_skia_event, {:resized, {144, 72, 1.0}}}, 2000
        # Wayland maps a transparent surface even at application revision zero.
        reported(p, "SIZE 144 72")
        reported(p, "FRAME")
        assert {:ok, clear} = EmergeSkia.render_to_pixels(r)
        assert clear == :binary.copy(<<0>>, 144 * 72 * 4)
        assert {:error, _} = Native.renderer_upload(r, <<0>>)
        assert {:ok, {^session, 0}} = Native.renderer_revision_nif(r, nil)
        assert {:ok, ^clear} = EmergeSkia.render_to_pixels(r)
        empty = <<"EMRG", 11, 0::64, 0::64, 0::32, 0::32>>
        assert :ok = Native.renderer_upload(r, empty)
        assert {:ok, {^session, 1}} = Native.renderer_revision_nif(r, nil)
        cmd(p, "resize 96 48")
        reported(p, "SIZE 96 48")
        reported(p, "FRAME")
        assert {:ok, smaller} = EmergeSkia.render_to_pixels(r)
        assert smaller == :binary.copy(<<0>>, 96 * 48 * 4)
        assert {:ok, {^session, 1}} = Native.renderer_revision_nif(r, nil)
      after
        EmergeSkia.stop(r)
        cmd(p, "quit")
        assert_receive {^p, {:exit_status, 0}}, 2000
      end
    end

    # If the peer's done raced an in-flight client rectangle commit, v3
    # requires the client to defer its state push until a matching done.
    defp reported(p, "TEXT " <> _ = text),
      do: await_context(p, text, System.monotonic_time(:millisecond) + 2000)

    defp reported(p, s), do: assert_receive({^p, {:data, {:eol, ^s}}}, 2000)

    defp await_context(p, text, deadline) do
      receive do
        {^p, {:data, {:eol, ^text}}} -> :ok
      after
        20 ->
          assert System.monotonic_time(:millisecond) < deadline,
                 "missing context #{inspect(text)}"

          cmd(p, "done")
          await_context(p, text, deadline)
      end
    end

    test "wl_pointer and wl_touch type into the focused editor without focusing the virtual key" do
      {p, _, _} = start("slider", :soft)
      for device <- ["POINTER", "TOUCH", "FRAME"], do: reported(p, device)
      cmd(p, "mouse_enter 75")
      cmd(p, "button 1")
      cmd(p, "button 0")
      assert_receive {:routed, {:edit, "a"}}, 2000
      cmd(p, "touch_down 75")
      cmd(p, "touch_up")
      assert_receive {:routed, {:edit, "aa"}}, 2000
      cmd(p, "touch_down 75")
      assert_receive {:routed, :held}, 2000
      cmd(p, "touch_up")
      cmd(p, "key 14 0")
      assert_receive {:routed, {:edit, "a"}}, 2000
      refute_received {:routed, _}
      stop(p)
    end

    test "wl_pointer under a still cursor sees the installed moved, mirrored button" do
      {p, v, r} = start("slider", :paint_motion)
      for device <- ["POINTER", "FRAME"], do: reported(p, device)
      cmd(p, "mouse_enter 70")
      send(v, {:field, {:running, ""}})
      assert_receive {:routed, {:over, _}}, 2000
      pixel(r, 70, <<0, 0, 255, 255>>)
      refute_received {:routed, {:move, _}}
      cmd(p, "button 1")
      assert_receive {:routed, {:press, %{x: x, y: y}}}, 2000
      assert_in_delta x, 10, 0.2
      assert_in_delta y, 12, 0.2
      cmd(p, "button 0")
      stop(p)
    end

    test "a regular layout turn moves the installed sibling and its wl_pointer origin" do
      {p, _, r} = start("slider", :rotor)
      for device <- ["POINTER", "FRAME"], do: reported(p, device)
      # Probe the exact final left edge, not merely a pixel somewhere inside the marker.
      pixel(r, 16, <<0, 0, 255, 255>>)
      cmd(p, "mouse_enter 20")
      cmd(p, "button 1")
      assert_receive {:routed, {:marker, %{x: 4.0, y: 24.0}}}, 2000
      cmd(p, "button 0")
      stop(p)
    end

    test "wl_pointer lands on the moved sibling after a regular pixel resize" do
      {p, _, r} = start("slider", :size_motion)
      for device <- ["POINTER", "FRAME"], do: reported(p, device)
      pixel(r, 16, <<0, 0, 255, 255>>)
      cmd(p, "mouse_enter 20")
      cmd(p, "button 1")
      assert_receive {:routed, {:marker, %{x: x, y: 24.0}}}, 2000
      assert_in_delta x, 4, 0.5
      cmd(p, "button 0")
      stop(p)
    end

    test "a viewport fill host presents the accordion and its follower in the same Wayland buffer" do
      {p, v, _r} = start("strip", :accordion)

      static = fn open? ->
        rgba =
          EmergeSkia.TreeRenderer.render_to_pixels(
            View.accordion(open?, false),
            [width: 96, height: 48, otp_app: :emerge],
            5000
          )

        for y <- 0..47, into: "" do
          case binary_part(rgba, (y * 96 + 1) * 4, 4) do
            <<255, 0, 0, 255>> -> "R"
            <<0, 0, 255, 255>> -> "B"
            _ -> "."
          end
        end
      end

      closed = static.(false)
      open = static.(true)

      assert closed =~ ~r/^B{10}\.+$/ and open =~ ~r/^R{18,}\.?B{9,10}\.+$/,
             inspect({closed, open})

      intermediate = &Regex.match?(~r/^R{5,15}\.?B{9,10}/, &1)
      wait_strip(p, &(&1 == closed))

      for {phase, goal} <- [{:open, open}, {:closed, closed}] do
        send(v, {:field, {phase, ""}})
        wait_strip(p, intermediate)
        wait_strip(p, &(&1 == goal))
      end

      stop(p)
    end

    test "a committed list dismissal holds its place until the follower advances" do
      {p, v, _r} = start("strip", :list_row)
      wait_strip(p, &Regex.match?(~r/^R{20}B{20}\.{8}$/, &1))
      send(v, {:field, {:removed, ""}})
      wait_strip(p, &Regex.match?(~r/^R{5,15}\.+B{20}\.{8}$/, &1))
      wait_strip(p, &Regex.match?(~r/^B{20}\.{28}$/, &1))
      stop(p)
    end

    test "a removed hovered button keeps its displayed ink without keeping its wl_pointer route" do
      {p, v, _} = start("pointer_strip", :nested_list_row)
      reported(p, "POINTER")
      cmd(p, "mouse_enter 4")
      wait_strip(p, &Regex.match?(~r/^R{30}B{18}$/, &1))
      send(v, {:field, {:removed, ""}})
      wait_strip(p, &Regex.match?(~r/^R{9,20}\.+B{18}$/, &1))
      wait_strip(p, &Regex.match?(~r/^B{30}\.{18}$/, &1))
      cmd(p, "button 1")
      cmd(p, "button 0")
      assert_receive {:routed, {:next, %{x: 4.0, y: 24.0}}}, 2000
      refute_received {:routed, {:removed, _}}
      stop(p)
    end

    test "the committed child fills from its current parent offer, not the viewport" do
      {p, _, _} = start("strip", :natural_offer)

      wait_strip(
        p,
        &(&1 == String.duplicate("R", 8) <> String.duplicate("B", 32) <> String.duplicate(".", 8))
      )

      # Around halfway the parent spans 24px; the child is a quarter of the
      # way from 8 to 24 (12px). Require both in the same committed buffer.
      wait_strip(p, &Regex.match?(~r/^R{11,12}\.?B{9,14}\.+$/, &1))
      wait_strip(p, &(&1 == String.duplicate("R", 8) <> String.duplicate(".", 40)))
      stop(p)
    end

    defp wait_strip(p, predicate, deadline \\ nil) do
      deadline = deadline || System.monotonic_time(:millisecond) + 2000
      remaining = deadline - System.monotonic_time(:millisecond)
      assert remaining > 0, "no matching committed strip"
      assert_receive {^p, {:data, {:eol, "STRIP " <> strip}}}, remaining
      unless predicate.(strip), do: wait_strip(p, predicate, deadline)
    end

    test "Wayland raster presents a registered face on an idle toplevel" do
      {p, _, r} = start("slider", :font_notice)
      reported(p, "FRAME")
      assert {:ok, base} = EmergeSkia.render_to_pixels(r)
      source = "test_assets/Lobster-Regular.ttf"

      expected =
        EmergeSkia.TreeRenderer.render_to_pixels(
          View.render(%{kind: :font_notice}),
          [
            otp_app: :emerge,
            width: 96,
            height: 48,
            assets: [fonts: [[family: "peer", source: source]]]
          ],
          5_000
        )

      refute base == expected

      assert :ok =
               EmergeSkia.load_font_file(
                 r,
                 "peer",
                 400,
                 false,
                 Application.app_dir(:emerge, "priv/" <> source)
               )

      await_changed(r, base, System.monotonic_time(:millisecond) + 2_000)
      assert {:ok, ^expected} = EmergeSkia.render_to_pixels(r)
      refute_received {:routed, :focused}
      stop(p)
    end

    defp default_cursor(p) do
      cmd(p, "cursor")
      reported(p, "CURSOR DEFAULT")
      refute_received {:routed, _}
    end

    test "configure resizes the committed window and remaps clicks without resetting the cursor" do
      {p, _, r} = start("slider", :size)
      for device <- ["POINTER", "FRAME"], do: reported(p, device)
      cmd(p, "mouse_enter 60")
      default_cursor(p)

      click = fn x, y, side, local ->
        cmd(p, "mouse_move #{x} #{y}")
        cmd(p, "button 1")
        cmd(p, "button 0")
        assert_receive {:routed, {^side, %{x: ^local, y: at}}}, 2000
        assert at == y
        default_cursor(p)
      end

      click.(60, 24, :right, 12.0)

      for {w, h, side, local, ink} <- [
            {144, 72, :left, 60.0, <<255, 0, 0, 255>>},
            {96, 48, :right, 12.0, <<0, 0, 255, 255>>}
          ] do
        cmd(p, "resize #{w} #{h}")
        assert_receive {:raw, {:resize, {^w, ^h, 1.0}}}, 2000
        reported(p, "SIZE #{w} #{h}")
        pixel(r, 60, ink)
        default_cursor(p)
        click.(60, 24, side, local)
        click.(w - 1, h - 1, :right, w / 2 - 1)
      end

      stop(p)
    end

    test "a scrolled quarter-turned thumb owns its grip and track until outside release" do
      {p, _, r} = start("slider", :bar)
      for device <- ["POINTER", "FRAME"], do: reported(p, device)
      blue = <<0, 0, 255, 255>>
      green = <<0, 255, 0, 255>>
      pixel(r, 58, blue)
      cmd(p, "mouse_enter 58")
      default_cursor(p)
      cmd(p, "mouse_move 58 16")
      pixel(r, 58, green)
      default_cursor(p)
      cmd(p, "mouse_move 58 5")
      pixel(r, 58, blue)
      cmd(p, "button 1")
      cmd(p, "button 0")
      assert_receive {:routed, {:body, %{x: 19.0, y: 22.0}}}, 2000
      default_cursor(p)

      # 24px thumb with 40px travel. Start at offset 10, grab 6px in.
      cmd(p, "mouse_move 64 16")
      pixel(r, 58, green)
      cmd(p, "button 1")
      cmd(p, "mouse_move 54 40")
      assert_receive {:routed, {:inner, %{y: 0.5}}}, 2000
      cmd(p, "mouse_move 44 40")
      assert_receive {:routed, {:inner, %{y: 0.75}}}, 2000
      cmd(p, "button 0")
      cmd(p, "mouse_move 38 16")
      pixel(r, 38, green)
      default_cursor(p)

      # A track press at local y=16 centers the thumb at offset 4.
      cmd(p, "mouse_move 64 16")
      pixel(r, 38, blue)
      cmd(p, "button 1")
      assert_receive {:routed, {:inner, %{y: 0.1}}}, 2000
      cmd(p, "mouse_move 48 36")
      assert_receive {:routed, {:inner, %{y: 0.5}}}, 2000
      cmd(p, "button 0")
      cmd(p, "mouse_move 48 16")
      pixel(r, 48, green)
      cmd(p, "button 1")
      cmd(p, "button 0")
      default_cursor(p)
      refute_receive {:routed, _}, 50
      stop(p)
    end

    test "scrolling and turning a nested target repick a still pointer before its next move" do
      {p, v, r} = start("slider", :target)
      for device <- ["POINTER", "FRAME"], do: reported(p, device)
      cmd(p, "mouse_enter 12")
      default_cursor(p)

      for {pose, local} <- [scroll: {34.0, 6.0}, shift: {6.0, 6.0}, turn: {14.0, 4.0}] do
        cmd(p, "mouse_move 12 36")
        assert_receive {:routed, {:move, %{x: 12.0, y: 6.0}}}, 2000
        assert_receive {:routed, {:over, %{x: 12.0, y: 6.0}}}, 2000
        default_cursor(p)
        send(v, {:field, {pose, ""}})
        assert_receive {:routed, {:out, %{x: 12.0, y: 6.0}}}, 2000
        pixel(r, 34, <<255, 0, 0, 255>>)
        cmd(p, "mouse_move 13 36")
        default_cursor(p)
        cmd(p, "mouse_move 34 18")
        {x, y} = local
        assert_receive {:routed, {:move, %{x: ^x, y: ^y}}}, 2000
        assert_receive {:routed, {:over, %{x: ^x, y: ^y}}}, 2000
        pixel(r, 34, <<0, 255, 0, 255>>)
        default_cursor(p)
        send(v, {:field, {:first, ""}})
        assert_receive {:routed, {:out, %{x: ^x, y: ^y}}}, 2000
        pixel(r, 34, <<255, 255, 255, 255>>)
        default_cursor(p)
        send(v, {:field, {pose, ""}})
        assert_receive {:routed, {:over, %{x: ^x, y: ^y}}}, 2000
        pixel(r, 34, <<0, 255, 0, 255>>)
        default_cursor(p)
        send(v, {:field, {:first, ""}})
        assert_receive {:routed, {:out, %{x: ^x, y: ^y}}}, 2000
        pixel(r, 34, <<255, 255, 255, 255>>)
        default_cursor(p)
      end

      stop(p)
    end

    test "the theme default remains selected through hover, blockers and a growing front panel" do
      {p, v, r} = start("slider", :cursor)
      for device <- ["POINTER", "FRAME"], do: reported(p, device)

      cmd(p, "mouse_enter 12")
      assert_receive {:routed, {:over, %{x: 12.0, y: 24.0}}}, 2000
      pixel(r, 12, <<0, 255, 0, 255>>)
      default_cursor(p)
      cmd(p, "mouse_move 25")
      default_cursor(p)
      cmd(p, "mouse_move 52")
      assert_receive {:routed, {:out, %{x: 52.0, y: 24.0}}}, 2000
      pixel(r, 12, <<255, 0, 0, 255>>)
      default_cursor(p)
      cmd(p, "mouse_move 82")
      assert_receive {:routed, {:paper, %{x: 82.0, y: 24.0}}}, 2000
      default_cursor(p)
      send(v, {:field, {:style, ""}})
      pixel(r, 12, <<255, 255, 0, 255>>)
      cmd(p, "mouse_move 16")
      pixel(r, 12, <<0, 255, 0, 255>>)
      default_cursor(p)
      send(v, {:field, {:small, ""}})
      pixel(r, 12, <<0, 0, 255, 255>>)

      for x <- [55, 70] do
        pixel(r, x, <<255, 255, 255, 255>>)
        cmd(p, "mouse_move #{x}")
        default_cursor(p)
      end

      send(v, {:field, {:grow, ""}})
      pixel(r, 79, <<0, 0, 255, 255>>)

      for x <- [55, 70] do
        cmd(p, "mouse_move #{x}")
        assert_receive {:routed, {:panel, %{x: local, y: 24.0}}}, 2000
        assert local == x - 8
        default_cursor(p)
      end

      stop(p)
    end

    test "Wayland press, outside release and hover transform install without mouse listeners" do
      {p, _, r} = start("slider", :styles)
      for device <- ["POINTER", "FRAME"], do: reported(p, device)
      pixel(r, 1, <<255, 0, 0, 255>>)
      cmd(p, "mouse_enter 16")
      pixel(r, 1, <<0, 0, 0, 0>>)
      cmd(p, "button 1")
      pixel(r, 16, <<0, 255, 0, 255>>)
      cmd(p, "mouse_move 72")
      pixel(r, 1, <<255, 0, 0, 255>>)
      cmd(p, "button 0")
      refute_receive {:routed, _}, 50
      stop(p)
    end

    defp pixel(r, x, expected),
      do: pixel(r, x, expected, System.monotonic_time(:millisecond) + 2000)

    defp pixel(r, x, expected, deadline) do
      assert System.monotonic_time(:millisecond) < deadline

      unless EmergeSkia.render_to_pixels(r, region: {x, 12, 1, 1}) == {:ok, expected} do
        Process.sleep(2)
        pixel(r, x, expected, deadline)
      end
    end

    test "wl_pointer routes left events at listener coordinates; other buttons remain raw" do
      {p, v, r} = start("slider", :mouse)
      for device <- ["POINTER", "FRAME"], do: reported(p, device)
      cmd(p, "mouse_enter 16")
      assert_receive {:routed, {:enter, %{x: 16.0, y: 24.0}}}, 2000

      for {code, button} <- [
            {273, :right},
            {274, :middle},
            {275, :back},
            {276, :forward},
            {277, :forward},
            {278, :back},
            {279, :other}
          ],
          {state, phase} <- [{1, :press}, {0, :release}] do
        cmd(p, "raw_button #{code} #{state}")
        assert_receive {:raw, {:pointer_button, {^button, ^phase, [], {16.0, 24.0}}}}, 2000
      end

      refute_received {:routed, _}
      cmd(p, "button 1")
      assert_receive {:routed, {:down, %{x: 16.0, y: 24.0}}}, 2000
      cmd(p, "mouse_move 65")
      assert_receive {:routed, {:leave, %{x: 65.0, y: 24.0}}}, 2000
      assert_receive {:routed, {:move, %{x: 17.0, y: 24.0}}}, 2000
      cmd(p, "button 0")
      assert_receive {:routed, {:up, %{x: 17.0, y: 24.0}}}, 2000

      cmd(p, "mouse_move 16")
      assert_receive {:routed, {:enter, _}}, 2000
      send(v, :unsubscribe)
      pixel(r, 16, <<0, 255, 0, 255>>)
      cmd(p, "mouse_move 65")
      assert_receive {:routed, {:move, _}}, 2000
      refute_received {:routed, _}
      stop(p)
    end

    test "wl_pointer and wl_touch capture the slider; focused wl_keyboard starts at its predicted value" do
      {p, _, r} = start("slider", :slider)
      for device <- ["POINTER", "TOUCH", "FRAME"], do: reported(p, device)
      assert {:ok, base} = EmergeSkia.render_to_pixels(r)
      cmd(p, "mouse_enter 48")
      cmd(p, "button 1")
      assert_receive {:routed, {:volume, 50.0}}, 2000
      cmd(p, "mouse_move 110")
      assert_receive {:routed, {:volume, 100.0}}, 2000
      cmd(p, "button 0")
      cmd(p, "touch_down 28")
      assert_receive {:routed, {:volume, 25.0}}, 2000
      cmd(p, "touch_move 68")
      assert_receive {:routed, {:volume, 75.0}}, 2000
      cmd(p, "touch_cancel")
      cmd(p, "key 105 0")
      assert_receive {:routed, {:volume, 70.0}}, 2000
      await_changed(r, base, System.monotonic_time(:millisecond) + 2000)
      refute_received {:routed, {:volume, _}}
      stop(p)
    end

    test "IME rectangle follows custom spaced preedit across a visual break and a wider patch" do
      {p, v, r} = start("ime", :spaced_ime)
      reported(p, "ENABLE")
      reported(p, "TEXT 0 0 ")

      mono =
        Path.expand(
          "../../native/emerge_skia/src/fonts/jetbrains-mono/JetBrainsMonoNL-Regular.ttf",
          __DIR__
        )

      assert :ok = EmergeSkia.load_font_file(r, "peer", 400, false, mono)
      cmd(p, "commit b ")
      cmd(p, "done")
      assert_receive {:routed, {:edited, "b "}}, 2000
      reported(p, "TEXT 2 2 b ")
      # Two 9.6 px advances plus one letter gap. No final gap after the space.
      assert_receive {^p, {:data, {:eol, "RECT 23 0 " <> _}}}, 2000
      cmd(p, "pre 1 1 b")
      cmd(p, "done")
      assert_receive {^p, {:data, {:eol, "RECT 9 " <> row}}}, 2000
      assert [y, _, _] = row |> String.split() |> Enum.map(&String.to_integer/1)
      assert y > 0
      refute_received {:routed, {:edited, _}}
      cmd(p, "commit b")
      cmd(p, "done")
      assert_receive {:routed, {:edited, "b b"}}, 2000
      send(v, {:field, {:wide, "b b"}})
      # 28.8 + two letter gaps of 4 and a word gap of 9, now on one row.
      assert_receive {^p, {:data, {:eol, "RECT 45 0 " <> _}}}, 2000
      stop(p)
    end

    test "multiline Enter belongs to the composition until acceptance" do
      {p, _, _} = start("ime", :multiline)
      reported(p, "ENABLE")
      reported(p, "TEXT 0 0 ")
      cmd(p, "pre 0 3 に")
      cmd(p, "done")
      cmd(p, "key 28 0")
      cmd(p, "commit 日本")
      cmd(p, "done")
      assert_receive {:routed, {:edited, "日本"}}, 1000
      reported(p, "TEXT 6 6 日本")
      cmd(p, "key 28 0")
      assert_receive {:routed, {:edited, "日本\n"}}, 1000
      cmd(p, "commit 猫")
      cmd(p, "done")
      assert_receive {:routed, {:edited, "日本\n猫"}}, 1000
      refute_received {:routed, {:edited, _}}
      stop(p)
    end

    test "a Wayland shm session advertises only CPU raster presentation" do
      {p, _, renderer} = start("keyboard")
      reported(p, "FRAME")

      assert {:ok,
              %{
                backend: :wayland,
                rendering_api: %{requested: :raster, selected: :raster},
                capabilities: %{gpu: false, raster_present: [:cpu]},
                vulkan_device: nil
              }} = EmergeSkia.renderer_info(renderer)

      stop(p)
    end

    test "wl_keyboard UTF-8 fallback without text-input-v3, including intercepted down" do
      {p, _, _} = start("keyboard")
      reported(p, "FRAME")
      cmd(p, "key 44 0")
      assert_receive {:routed, :blocked}, 1000
      cmd(p, "key 30 1")
      assert_receive {:routed, {:edited, "A"}}, 1000
      refute_received {:routed, {:edited, _}}
      stop(p)
    end

    test "v3 done, surrounding bytes, cursor rectangle, seat clipboard and a stale batch" do
      {p, v, r} = start("ime")
      reported(p, "ENABLE")
      reported(p, "TEXT 0 0 ")
      assert_receive {^p, {:data, {:eol, "RECT " <> box}}}, 2000
      assert [4, 4, w, h] = String.split(box) |> Enum.map(&String.to_integer/1)
      assert w >= 1 && h > 8
      assert {:ok, base} = EmergeSkia.render_to_pixels(r)
      cmd(p, "pre 0 3 に")
      cmd(p, "done")
      reported(p, "FRAME")
      await_changed(r, base, System.monotonic_time(:millisecond) + 2000)
      refute_received {:routed, {:edited, _}}
      cmd(p, "commit 日本")
      cmd(p, "done")
      assert_receive {:routed, {:edited, "日本"}}, 1000
      reported(p, "TEXT 6 6 日本")
      cmd(p, "del 3 0")
      cmd(p, "commit 語")
      cmd(p, "done")
      assert_receive {:routed, {:edited, "日語"}}, 1000
      reported(p, "TEXT 6 6 日語")
      # Ctrl+A
      cmd(p, "key 30 4")
      reported(p, "TEXT 6 0 日語")
      # Ctrl+X
      cmd(p, "key 45 4")
      assert_receive {:routed, {:edited, ""}}, 1000
      assert_receive {^p, {:data, {:eol, "COPIED " <> _}}}, 2000
      cmd(p, "read")
      reported(p, "OFFER 日語")
      cmd(p, "offer")
      cmd(p, "key 47 4")
      reported(p, "READ")
      cmd(p, "send 日本")
      assert_receive {:routed, {:edited, "日本"}}, 1000
      reported(p, "TEXT 6 6 日本")
      # Both a foreign pipe and a v3 batch are outstanding at replacement.
      cmd(p, "save")
      cmd(p, "commit stale")
      cmd(p, "key 47 4")
      reported(p, "READ")
      send(v, {:field, {:replacement, "new"}})
      reported(p, "DISABLE")
      reported(p, "ENABLE")
      reported(p, "TEXT 3 3 new")
      cmd(p, "send late")
      cmd(p, "old")
      cmd(p, "commit !")
      cmd(p, "done")
      assert_receive {:routed, {:edited, "new!"}}, 2000
      reported(p, "TEXT 4 4 new!")
      # Serial at the key press distinguishes its duplicate from the next
      # independent IM commit. Plain keys also work if no IM handles them.
      # A caret-only rectangle commit may still be in flight. Use the actual
      # serial preceding the key's new surrounding text, not the last one read here.
      cmd(p, "save_before_text")
      cmd(p, "key 30 0")
      assert_receive {:routed, {:edited, "new!a"}}, 1000
      reported(p, "TEXT 5 5 new!a")
      cmd(p, "commit a")
      cmd(p, "old")
      cmd(p, "commit 猫")
      cmd(p, "done")
      assert_receive {:routed, {:edited, "new!a猫"}}, 1000
      cmd(p, "commit late")
      cmd(p, "leave")
      cmd(p, "old")
      cmd(p, "enter")
      reported(p, "ENABLE")
      reported(p, "TEXT 8 8 new!a猫")
      cmd(p, "commit ?")
      cmd(p, "done")
      assert_receive {:routed, {:edited, "new!a猫?"}}, 1000
      refute_received {:routed, {:edited, _}}
      stop(p)
    end

    defp await_changed(r, base, deadline) do
      assert System.monotonic_time(:millisecond) < deadline
      assert {:ok, actual} = EmergeSkia.render_to_pixels(r)
      if actual == base, do: await_changed(r, base, deadline)
    end
  end
end
