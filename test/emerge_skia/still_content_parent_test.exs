defmodule EmergeSkia.StillContentParentTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias EmergeSkia.TreeRenderer

  test "a regular content parent exports its first declaration with its child's first declaration" do
    for {wrap, dim, cross, w, h, stride} <- [
          {&row/2, &width/1, &height/1, 80, 10, 4},
          {&column/2, &height/1, &width/1, 10, 80, 40}
        ],
        {from, to, end_at} <- [{px(50), content(), 50}, {content(), px(50), 8}] do
      policy = fn a, b, ms, repeat ->
        Animation.animate([[dim.(a)], [dim.(b)]], ms, :linear, repeat)
      end

      scene = fn size, child, parent_run, child_run ->
        wrap.([dim.(size), cross.(px(10)) | parent_run], [
          el([dim.(child), cross.(fill()), Background.color(:red) | child_run], none()),
          el([dim.(fill()), cross.(fill()), Background.color(:blue)], none())
        ])
      end

      opts = [otp_app: :emerge, width: w, height: h]

      active =
        scene.(px(60), fill(), [policy.(from, to, 1000, :once)], [
          policy.(px(8), fill(), 2000, :loop)
        ])

      ordinary = scene.(from, px(8), [], [])
      pixels = TreeRenderer.render_to_pixels(ordinary, opts, 5000)
      assert binary_part(pixels, 7 * stride, 4) == <<255, 0, 0, 255>>

      if end_at > 8,
        do: assert(binary_part(pixels, (end_at - 1) * stride, 4) == <<0, 0, 255, 255>>)

      assert binary_part(pixels, end_at * stride, 4) == <<0, 0, 0, 0>>
      assert TreeRenderer.render_to_pixels(active, opts, 5000) == pixels

      assert TreeRenderer.render_to_png(active, opts, 5000) ==
               TreeRenderer.render_to_png(ordinary, opts, 5000)
    end
  end
end
