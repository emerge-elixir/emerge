defmodule EmergeSkia.SampledStylesTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless
  alias EmergeSkia.TreeRenderer

  defp fields(first, last, mode) do
    case mode do
      :run -> [Animation.animate([first, last], 400, :linear)]
      :first -> first
      :last -> last
    end
  end

  defp tree(mode) do
    typography =
      fields([Font.size(10), Font.word_spacing(0)], [Font.size(17), Font.word_spacing(2)], mode)

    box =
      fields(
        [Background.color(:red), Border.shadow(color: :black), padding(1)],
        [Background.color(gradient([:red, :green])), Border.shadow(color: :green), padding(4)],
        mode
      )

    column([width(px(80))], [
      paragraph([width(fill()) | typography], [text("one two three four")]),
      row([width(fill()), height(px(18)) | box], [
        el([width(px(10)), height(px(6)), Background.color(:yellow)], none())
      ]),
      el(
        [width(fill()), height(px(10)), Background.color(:blue), Event.on_click(:follower)],
        none()
      )
    ])
  end

  defp typography(mode, last) do
    attrs =
      fields(
        [Font.size(12), Font.color(:red), Font.letter_spacing(-0.5), Font.word_spacing(0)],
        [Font.color(last), Font.size(21), Font.word_spacing(1), Font.letter_spacing(0.5)],
        mode
      )

    editor = [width(fill()), height(px(30)) | attrs]
    ink = fields([Font.color(:red)], [Font.color(last)], mode)

    column([width(fill())], [
      el(attrs, text("Label")),
      paragraph([width(fill()) | attrs], [text("one two three")]),
      Input.text(editor, "single"),
      Input.multiline(editor, "wrapped words"),
      Input.text([width(fill()), height(px(22)) | ink], "color only")
    ])
  end

  defp painted_type(mode, kind, dy \\ nil) do
    {background, font} =
      case kind do
        :solid -> {:blue, :white}
        :gradient -> {gradient([:blue, :black], 90), gradient([:white, :cyan])}
      end

    attrs =
      fields(
        [
          Font.size(10),
          Font.letter_spacing(-1),
          Font.word_spacing(0),
          Font.color(:red),
          Background.color(:white),
          Transform.move_x(0),
          Transform.alpha(1)
        ],
        [
          Transform.alpha(0.75),
          Transform.move_x(8),
          Background.color(background),
          Font.color(font),
          Font.word_spacing(2),
          Font.letter_spacing(1),
          Font.size(16)
        ],
        mode
      )

    attrs = if is_nil(dy), do: attrs, else: [dy | attrs]
    editor = [width(px(80)), height(px(26)) | attrs]

    column([width(px(96))], [
      el([Event.on_click(:label) | attrs], text("A B")),
      paragraph([width(px(78)) | attrs], [text("one two three")]),
      Input.text(editor, "single"),
      Input.multiline(editor, "wrap words")
    ])
  end

  defp inks(:solid), do: {:blue, :green}
  defp inks(:gradient), do: {gradient([:blue, :black], 90), gradient([:green, :red])}

  for policy <- [:reject, :warn_and_skip] do
    for kind <- [:solid, :gradient] do
      test "#{policy} keeps size and #{kind} ink together on containers and editors" do
        {blue_ink, green_ink} = inks(unquote(kind))
        opts = [width: 120, height: 200, otp_app: :emerge]

        pixels = fn mode, color ->
          TreeRenderer.render_to_pixels(typography(mode, color), opts, 5000)
        end

        first = pixels.(:first, blue_ink)
        assert pixels.(:run, blue_ink) == first
        blue = pixels.(:last, blue_ink)
        green = pixels.(:last, green_ink)
        assert first != blue and blue != green

        {pid, _} =
          Headless.mount({120, 200}, fn -> typography(:run, blue_ink) end, [],
            unsupported_features: unquote(policy)
          )

        assert Headless.pixels() == first
        Headless.pixels_matching(&(&1 == blue))
        send(pid, {:scene, fn -> typography(:run, green_ink) end})
        Headless.pixels_matching(&(&1 == green))
      end

      test "#{policy} reflows #{kind} typography during an independent pixel resize" do
        {from, to} = inks(unquote(kind))
        run = fn w -> Animation.change([width(px(w))], 300, :linear) end

        build = fn mode, size ->
          style =
            fields(
              [Font.size(10), Font.color(from), Font.letter_spacing(-1)],
              [Font.size(20), Font.color(to), Font.letter_spacing(1)],
              mode
            )

          column([width(fill())], [
            el([size | style], paragraph([width(fill())], [text("one two three four")])),
            el(
              [Event.on_click(:peer), width(fill()), height(px(10)), Background.color(:cyan)],
              none()
            )
          ])
        end

        render = fn mode, size ->
          TreeRenderer.render_to_pixels(
            build.(mode, size),
            [width: 120, height: 180, otp_app: :emerge],
            5000
          )
        end

        start = render.(:first, width(px(64)))
        finish = render.(:last, width(px(96)))
        assert render.(:run, run.(96)) == render.(:first, width(px(96)))

        {pid, r} =
          Headless.mount({120, 180}, fn -> build.(:run, run.(64)) end, [],
            unsupported_features: unquote(policy)
          )

        [owner, _] = Headless.accepted_state(pid, 1).vdom.children
        assert %{animate: _, animate_change: _} = owner.attrs
        Headless.pixels_matching(&(&1 == start))
        send(pid, {:scene, fn -> build.(:run, run.(96)) end})
        Headless.pixels_matching(&(&1 == finish))

        y =
          Enum.find(0..179, fn row ->
            binary_part(finish, 4 * row * 120, 4) == <<0, 255, 255, 255>>
          end)

        assert is_integer(y)
        # The first covered pixel need not be the fractional line boundary.
        pick = fn renderer ->
          for phase <- [:press, :release], do: Headless.button(renderer, phase, 4, y + 3)
          assert_receive {:application, {:peer, local}}
          local
        end

        actual = pick.(r)
        {_, plain} = Headless.mount({120, 180}, fn -> build.(:last, width(px(96))) end, [])
        Headless.pixels_matching(&(&1 == finish))
        assert actual == pick.(plain)
      end

      test "#{policy} keeps #{kind} typography while independently changing paint on boxes and editors" do
        kind = unquote(kind)

        render = fn mode, dy ->
          TreeRenderer.render_to_pixels(
            painted_type(mode, kind, dy),
            [width: 96, height: 180, otp_app: :emerge],
            5000
          )
        end

        change = fn y -> Animation.change([Transform.move_y(y)], 250, :linear) end
        first = render.(:first, Transform.move_y(0))
        last = render.(:last, Transform.move_y(8))
        assert render.(:run, change.(8)) == render.(:first, Transform.move_y(8))

        {pid, r} =
          Headless.mount({96, 180}, fn -> painted_type(:run, kind, change.(0)) end, [],
            unsupported_features: unquote(policy)
          )

        assert Enum.all?(
                 Headless.accepted_state(pid, 1).vdom.children,
                 &match?(%{animate: _, animate_change: _}, &1.attrs)
               )

        Headless.pixels_matching(&(&1 == first))
        send(pid, {:scene, fn -> painted_type(:run, kind, change.(8)) end})
        Headless.pixels_matching(&(&1 == last))
        for phase <- [:press, :release], do: Headless.button(r, phase, 12, 12)
        assert_receive {:application, {:label, %{x: 4.0, y: 4.0}}}
      end

      test "#{policy} keeps regular #{kind} paint and typography together on containers and editors" do
        kind = unquote(kind)

        pixels = fn mode ->
          TreeRenderer.render_to_pixels(
            painted_type(mode, kind),
            [width: 96, height: 180, otp_app: :emerge],
            5000
          )
        end

        first = pixels.(:first)
        last = pixels.(:last)
        assert first != last
        assert pixels.(:run) == first

        {pid, r} =
          Headless.mount({96, 180}, fn -> painted_type(:run, kind) end, [],
            unsupported_features: unquote(policy)
          )

        assert Enum.all?(
                 Headless.accepted_state(pid, 1).vdom.children,
                 &Map.has_key?(&1.attrs, :animate)
               )

        Headless.pixels_matching(&(&1 == first))
        Headless.pixels_matching(&(&1 != first and &1 != last))
        Headless.pixels_matching(&(&1 == last))
        for phase <- [:press, :release], do: Headless.button(r, phase, 12, 4)
        assert_receive {:application, {:label, %{x: 4.0, y: 4.0}}}
      end
    end

    test "#{policy} samples font size with shadow, opacity and spacing on one container" do
      first = [
        Font.size(10),
        Font.letter_spacing(-1),
        Border.shadow(color: :red),
        Transform.alpha(1)
      ]

      last = [
        Transform.alpha(0.7),
        Border.shadow(color: :blue),
        Font.letter_spacing(1),
        Font.size(20)
      ]

      tree = fn mode ->
        el(
          [width(px(80)) | fields(first, last, mode)],
          paragraph([width(fill())], [text("one two three")])
        )
      end

      pixels = fn mode ->
        TreeRenderer.render_to_pixels(
          tree.(mode),
          [width: 96, height: 100, otp_app: :emerge],
          5000
        )
      end

      start = pixels.(:first)
      finish = pixels.(:last)
      assert start != finish
      assert pixels.(:run) == start

      {pid, _} =
        Headless.mount({96, 100}, fn -> tree.(:run) end, [],
          unsupported_features: unquote(policy)
        )

      assert Headless.accepted_state(pid, 1).vdom.attrs.animate
      Headless.pixels_matching(&(&1 == start))
      Headless.pixels_matching(&(&1 != start and &1 != finish))
      Headless.pixels_matching(&(&1 == finish))
    end

    test "#{policy} samples text and compound box styles before ordinary flow and picking" do
      opts = [width: 80, height: 100, otp_app: :emerge]

      for draw <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3] do
        assert draw.(tree(:run), opts, 5000) == draw.(tree(:first), opts, 5000)
      end

      last = TreeRenderer.render_to_pixels(tree(:last), opts, 5000)
      y = Enum.find(0..99, fn y -> binary_part(last, 4 * 80 * y, 4) == <<0, 0, 255, 255>> end)
      assert is_integer(y)

      {_, plain} = Headless.mount({80, 100}, fn -> tree(:last) end, [])
      Headless.pixels_matching(&(&1 == last))

      pick = fn renderer ->
        for action <- [:press, :release], do: Headless.button(renderer, action, 3, y + 3)
        assert_receive {:application, {:follower, local}}
        local
      end

      expected = pick.(plain)

      {_, r} =
        Headless.mount({80, 100}, fn -> tree(:run) end, [], unsupported_features: unquote(policy))

      Headless.pixels_matching(&(&1 == last))
      assert pick.(r) == expected
    end
  end
end
