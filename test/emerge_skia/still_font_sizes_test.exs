defmodule EmergeSkia.StillFontSizesTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias EmergeSkia.TreeRenderer

  test "one-shot font metrics use the regular first row, never the transient font size" do
    regular =
      Animation.animate(
        [[Font.size(24), Font.letter_spacing(1.5)], [Font.letter_spacing(3), Font.size(36)]],
        500,
        :ease_in,
        :loop
      )

    enter = Animation.animate_enter([[Font.size(9)], [Font.size(15)]], 200, :linear)

    doc = fn attrs ->
      column([width(px(120)), height(fill())], [
        el([width(px(100)), Font.color(:red) | attrs], paragraph([], [text("Wide text here")])),
        el([width(fill()), height(px(6)), Background.color(:blue)], none())
      ])
    end

    opts = [width: 120, height: 100, otp_app: :emerge]
    small = doc.([Font.size(12)])
    big = doc.([Font.size(24), Font.letter_spacing(1.5)])

    for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3] do
      a = render.(small, opts, 5000)
      b = render.(big, opts, 5000)
      assert a != b

      for {policies, want} <- [
            {[enter], a},
            {[regular], b},
            {[enter, regular], b},
            {[regular, enter], b}
          ] do
        assert render.(doc.([Font.size(12) | policies]), opts, 5000) == want
      end
    end
  end
end
