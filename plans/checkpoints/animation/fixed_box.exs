defmodule FixedBoxProbe do
  use Emerge.UI

  def check! do
    tree =
      row([], [
        column(
          [
            width(px(40)),
            height(px(20)),
            Animation.animate([[scale(1)], [scale(2)]], 100, :linear)
          ],
          [el([Background.color(:red), Event.on_click(:button)], none())]
        )
      ])

    {:ok, renderer} =
      EmergeSkia.start(%Emerge.Config{
        output: %Emerge.Config.Headless{target: self(), size: {80, 40}},
        assets: [otp_app: :emerge],
        renderer: [api: :raster, unsupported_features: :warn_and_skip]
      })

    try do
      {state, %{children: [box]}} = EmergeSkia.upload_tree(renderer, tree)
      true = Map.has_key?(box.attrs, :animate)
      [{_, :button}] = Enum.map(box.children, & &1.attrs.on_click)
      editor = Input.text([Font.size(14), Event.on_change(:typed)], "Edit")
      next = update_in(tree.children, fn [box] -> [%{box | children: [editor]}] end)
      {_, %{children: [changed]}} = EmergeSkia.patch_tree(renderer, state, next)
      true = Map.has_key?(changed.attrs, :animate)
      :text_input = hd(changed.children).type

      IO.puts("Fixed box, ordinary editor layout and child listener verified")
    after
      EmergeSkia.stop(renderer)
    end
  end
end

FixedBoxProbe.check!()
