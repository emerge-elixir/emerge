defmodule EmergeSkia.AttributeOwnersTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  @png "test_assets/single_axis_wide.png"
  @svg "test_assets/single_axis_wide.svg"

  defp media(attrs) do
    [image(attrs, @png), svg(attrs, @svg), video(attrs, :preview)]
  end

  defp inputs(attrs) do
    [
      Input.text(attrs, "A"),
      Input.multiline(attrs, "B"),
      Input.slider([Slider.config(min: 0, max: 10, step: 1) | attrs], 5)
    ]
  end

  defp scene(fit, attrs \\ []) do
    box = [width(px(32)), height(px(32))]

    column(attrs, [
      row([], media([image_fit(fit) | box])),
      row([], inputs([Event.on_change(:changed) | box]))
    ])
  end

  defp containers(attr) do
    [
      scene(:contain, [attr]),
      el([attr, Background.image(@png)], none()),
      row([attr], []),
      wrapped_row([attr], []),
      wrapped_column([attr], []),
      paragraph([attr], [text("A")]),
      text_column([attr], [paragraph([], [text("A")])])
    ]
  end

  defp still(tree) do
    EmergeSkia.TreeRenderer.render_to_pixels(
      tree,
      [width: 96, height: 64, otp_app: :emerge],
      5000
    )
  end

  defp installed(renderer, tree) do
    expected = still(tree)
    assert Headless.pixels_matching(&(&1 == expected))
    assert {:ok, ^expected} = EmergeSkia.render_to_pixels(renderer)
    expected
  end

  defp reject(trees, reason) do
    {:ok, renderer} =
      EmergeSkia.start(%Emerge.Config{
        output: %Emerge.Config.Headless{target: self(), size: {96, 64}},
        renderer: [api: :raster],
        assets: [otp_app: :emerge]
      })

    on_exit(fn -> EmergeSkia.stop(renderer) end)

    for tree <- trees do
      assert_raise RuntimeError, reason, fn -> still(tree) end
      assert_raise RuntimeError, reason, fn -> EmergeSkia.upload_tree(renderer, tree) end
    end

    {state, _} = EmergeSkia.upload_tree(renderer, scene(:contain))
    before = installed(renderer, scene(:contain))

    for tree <- trees do
      assert_raise RuntimeError, reason, fn -> EmergeSkia.patch_tree(renderer, state, tree) end
      assert {:ok, ^before} = EmergeSkia.render_to_pixels(renderer)
    end

    EmergeSkia.patch_tree(renderer, state, scene(:cover))
    refute installed(renderer, scene(:cover)) == before
  end

  test "only foreground media own image_fit, even on a container with a file background" do
    trees =
      for fit <- [:contain, :cover],
          attr = image_fit(fit),
          tree <- containers(attr) ++ inputs([attr]),
          do: tree

    reject(trees, ~r|image_fit/1 requires image/2, svg/2 or video/2|)
  end

  test "only editors and sliders own on_change, not their parent or a media element" do
    attr = Event.on_change(:unexpected)

    reject(
      containers(attr) ++ media([attr]),
      ~r|Event\.on_change/1 requires Input\.text/2, Input\.multiline/2 or Input\.slider/2|
    )
  end
end
