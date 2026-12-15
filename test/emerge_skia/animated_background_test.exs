defmodule EmergeSkia.AnimatedBackgroundTest do
  use ExUnit.Case, async: false
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp owner(kind, attrs) when kind in [:el, :resizing_el], do: el(attrs, none())
  defp owner(:row, attrs), do: row(attrs, [])
  defp owner(:column, attrs), do: column(attrs, [])
  defp owner(:wrapped_row, attrs), do: wrapped_row(attrs, [])

  defp scene(kind, attrs, w \\ 20) do
    column([width(px(80)), height(px(48))], [
      owner(kind, [width(px(w)), height(px(24)) | attrs])
    ])
  end

  defp still(tree) do
    EmergeSkia.TreeRenderer.render_to_pixels(
      tree,
      [width: 80, height: 48, otp_app: :emerge],
      3000
    )
  end

  defp keyframes(:resizing_el, first, last),
    do: {[[first, width(px(20))], [last, width(px(16))]], 16}

  defp keyframes(_, first, last), do: {[[first], [last]], 20}

  for kind <- [:el, :row, :column, :wrapped_row, :resizing_el],
      helper <- [:animate, :animate_enter],
      source <- [:ready, :missing] do
    test "#{kind} installs #{helper} over a #{source} file and restores the artwork" do
      art =
        case unquote(source) do
          :ready -> Background.image("test_assets/single_axis_wide.png")
          :missing -> Background.image("missing.png", fit: :repeat)
        end

      # The PNG is solid red. Neither animated endpoint should match it.
      kind = unquote(kind)
      green = Background.color(:green)
      blue = Background.color(:blue)
      {frames, final_width} = keyframes(kind, green, blue)
      policy = Animation.unquote(helper)(frames, 100, :linear)
      animated = scene(kind, [art, policy])
      plain = scene(kind, [art])
      first = still(scene(kind, [green]))
      expected = still(plain)
      refute first == expected
      assert still(animated) == if(unquote(helper) == :animate, do: first, else: expected)

      {:ok, renderer} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {80, 48}},
          renderer: [api: :raster],
          assets: [otp_app: :emerge]
        })

      try do
        {state, _} = EmergeSkia.upload_tree(renderer, animated)
        assert Headless.pixels() == first

        if unquote(helper) == :animate do
          final = still(scene(kind, [blue], final_width))
          assert Headless.pixels_matching(&(&1 == final)) == final
          EmergeSkia.patch_tree(renderer, state, plain)
        end

        assert Headless.pixels_matching(&(&1 == expected)) == expected
      after
        EmergeSkia.stop(renderer)
      end
    end
  end
end
