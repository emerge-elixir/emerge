defmodule EmergeSkia.FontSizeAdmissionTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp strip(kind, last) do
    row(
      [width(fill()), height(fill())],
      for i <- 1..65 do
        size = Font.size(if i == 65, do: last, else: 8 + i / 8)
        attr = if kind == :focus, do: Interactive.focused([size]), else: size
        marker = if i == 65 and last == 24, do: :blue, else: :red

        el(
          [key(i), width(px(12)), height(fill()), attr, Background.color(marker)],
          if(kind == :empty, do: none(), else: text("i"))
        )
      end
    )
  end

  for kind <- [:label, :empty, :focus] do
    test "#{kind}: the 65th distinct size works on a cold frame and a kept owner" do
      kind = unquote(kind)
      scene = fn last -> fn -> strip(kind, last) end end
      initial = scene.(12)
      changed = scene.(24)
      {pid, _} = Headless.mount({780, 32}, initial)

      for build <- [nil, changed, initial] do
        if build, do: send(pid, {:scene, build})
        scene = build || initial

        expected =
          EmergeSkia.TreeRenderer.render_to_pixels(
            scene.(),
            [otp_app: :emerge, width: 780, height: 32],
            5000
          )

        assert Headless.pixels() == expected
      end
    end
  end
end
