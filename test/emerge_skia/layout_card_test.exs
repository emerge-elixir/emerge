defmodule EmergeSkia.LayoutCardTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless
  alias EmergeSkia.TreeRenderer
  import ExUnit.CaptureLog

  defp sample(s, d), do: [scale(s), rotate(d)]

  defp track,
    do:
      Animation.animate(
        [sample(0.92, -10), sample(1.18, 14), sample(0.92, -10)],
        800,
        :ease_in_out,
        :loop
      )

  defp label, do: el([Font.size(14), Event.on_click(:label)], text("Animated"))

  defp scene(attrs, child \\ label()) do
    wrapped_row([width(fill()), spacing(24)], [
      el([width(px(160)), height(px(64))], none()),
      el(
        [width(px(160)), height(px(64)), Background.color(:red), padding(10) | attrs],
        column([width(fill()), center_y()], [child])
      ),
      el(
        [width(px(160)), height(px(64)), Background.color(:blue), Event.on_click(:follower)],
        none()
      )
    ])
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} moves the label card and wraps its clickable follower" do
      # At this width frame zero fits the follower, the largest sample doesn't.
      tree = scene([track()])
      opts = [otp_app: :emerge, width: 540, height: 180]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3],
          do: assert(render.(tree, opts, 5000) == render.(scene(sample(0.92, -10)), opts, 5000))

      {_, r} =
        Headless.mount({540, 180}, fn -> tree end, [], unsupported_features: unquote(policy))

      pixel = fn p, x, y -> binary_part(p, 4 * (540 * y + x), 4) end

      Headless.pixels_matching(fn p ->
        pixel.(p, 530, 12) == <<0, 0, 0, 0>> and pixel.(p, 400, 12) == <<0, 0, 255, 255>>
      end)

      Headless.pixels_matching(fn p -> pixel.(p, 530, 12) == <<0, 0, 255, 255>> end)
      Headless.pixels_matching(fn p -> pixel.(p, 10, 140) == <<0, 0, 255, 255>> end)
      for edge <- [:press, :release], do: Headless.button(r, edge, 10, 140)
      assert_receive {:follower, %{x: 10.0, y: y}}
      assert y >= 0 and y < 64
    end
  end

  test "an editor is not admitted as a transformed label" do
    tree = scene([track()], Input.text([Font.size(14)], "Edit"))

    for policy <- [:reject, :warn_and_skip] do
      {:ok, r} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {540, 180}},
          assets: [otp_app: :emerge],
          renderer: [api: :raster, unsupported_features: policy]
        })

      try do
        if policy == :reject do
          assert_raise RuntimeError, ~r/animated layout scale/, fn ->
            EmergeSkia.upload_tree(r, tree)
          end
        else
          assert capture_log(fn ->
                   {_, result} = EmergeSkia.upload_tree(r, tree)
                   [_, card, follower] = result.children
                   refute Map.has_key?(card.attrs, :animate)
                   assert hd(hd(card.children).children).type == :text_input
                   assert follower.attrs.on_click == {self(), :follower}
                 end) =~ "animate"
        end
      after
        EmergeSkia.stop(r)
      end
    end
  end
end
