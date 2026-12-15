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
    attrs = fields([Font.size(12), Font.color(:red)], [Font.color(last), Font.size(21)], mode)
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

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} keeps size and solid ink together on containers and editors" do
      opts = [width: 120, height: 200, otp_app: :emerge]

      pixels = fn mode, color ->
        TreeRenderer.render_to_pixels(typography(mode, color), opts, 5000)
      end

      first = pixels.(:first, :blue)
      assert pixels.(:run, :blue) == first
      blue = pixels.(:last, :blue)
      green = pixels.(:last, :green)
      assert first != blue and blue != green

      {pid, _} =
        Headless.mount({120, 200}, fn -> typography(:run, :blue) end, [],
          unsupported_features: unquote(policy)
        )

      assert Headless.pixels() == first
      Headless.pixels_matching(&(&1 == blue))
      send(pid, {:scene, fn -> typography(:run, :green) end})
      Headless.pixels_matching(&(&1 == green))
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
