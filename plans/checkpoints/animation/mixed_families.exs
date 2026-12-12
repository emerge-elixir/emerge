defmodule MixedFamiliesProbe do
  use Emerge.UI

  defp trees(n) do
    enter = Animation.animate_enter([[Transform.move_x(2)], [Transform.move_x(18)]], 400, :linear)
    slide = Animation.change([Transform.move_x(n)], 800, :ease_in)
    bob = Animation.animate([[Transform.move_y(0)], [Transform.move_y(8)]], 400, :linear)

    cell = fn ms, repeat ->
      el(
        [
          width(fill()),
          height(px(10)),
          Animation.animate([[width(px(10))], [width(fill())]], ms, :linear, repeat)
        ],
        none()
      )
    end

    column([width(fill())], [
      wrapped_row([width(px(120))], [
        row(
          [
            height(px(24)),
            Animation.change([width(content())], 400, :linear),
            Event.on_click(:title)
          ],
          [text("a#{n}"), image([height(px(20))], "test_assets/alpha_grid.png")]
        )
      ]),
      row([width(px(120)), spacing(2)], [
        cell.(400, :once),
        el([width(px(n)), height(px(10))], none()),
        cell.(800, :loop)
      ]),
      el([width(px(24)), height(px(24)), slide, enter, bob, Event.on_click(:slide)], none()),
      el(
        [
          height(px(24)),
          Animation.change([width(px(n))], 400, :linear),
          bob,
          Interactive.focused([Transform.alpha(0.5)]),
          Event.on_click(:fade)
        ],
        none()
      )
    ])
  end

  def check! do
    {:ok, r} =
      EmergeSkia.start(%Emerge.Config{
        output: %Emerge.Config.Headless{target: self(), size: {180, 100}},
        assets: [otp_app: :emerge],
        renderer: [api: :raster, unsupported_features: :warn_and_skip]
      })

    try do
      check = fn tree, n ->
        [%{children: [title]}, %{children: [once, passive, loop]}, slide, fade] = tree.children
        true = Map.has_key?(title.attrs, :animate_change)
        %{width: :content, on_click: {_, :title}} = title.attrs
        true = Map.has_key?(once.attrs, :animate)
        true = Map.has_key?(loop.attrs, :animate)
        %{width: {:px, ^n}} = passive.attrs
        true = Map.has_key?(slide.attrs, :animate_enter)
        true = Map.has_key?(slide.attrs, :animate_change) and Map.has_key?(slide.attrs, :animate)
        true = Map.has_key?(fade.attrs, :animate_change)
        true = Map.has_key?(fade.attrs, :animate)
        %{focused: %{alpha: 0.5}, on_click: {_, :fade}} = fade.attrs
      end

      {state, cold} = EmergeSkia.upload_tree(r, trees(20))
      check.(cold, 20)
      {_, next} = EmergeSkia.patch_tree(r, state, trees(30))
      check.(next, 30)
      IO.puts("Full and sparse mixed-family projection verified")
    after
      EmergeSkia.stop(r)
    end
  end
end

MixedFamiliesProbe.check!()
