# Run with the selected emerge ebin/priv pair first on the code path, e.g.
# MIX_ENV=test mix run --no-compile plans/checkpoints/animation/fixed_box_compat.exs -- sampled
# For a legacy NIF use current ebin with that library under its app's priv/native,
# in a separate VM. No source edits, spoofed feature flags, or running NIF swap.
defmodule FixedBoxCompat do
  use Emerge.UI
  import Bitwise
  alias EmergeSkia.Native

  def check!(version) when version in ["sampled", "v1", "legacy"] do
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
      {:ok, %{capabilities: caps}} = Native.renderer_info(renderer)
      expected = version != "legacy"
      sampled = version == "sampled"
      ^sampled = match?({1, flags} when (flags &&& 2) != 0, caps[:animation_families])
      ^expected = match?({1, flags} when (flags &&& 1) != 0, caps[:animation_families])
      {state, %{children: [box]}} = EmergeSkia.upload_tree(renderer, tree)
      ^expected = Map.has_key?(box.attrs, :animate)
      [{_, :button}] = Enum.map(box.children, & &1.attrs.on_click)
      editor = Input.text([Font.size(14), Event.on_change(:typed)], "Edit")
      next = update_in(tree.children, fn [box] -> [%{box | children: [editor]}] end)
      {_, %{children: [changed]}} = EmergeSkia.patch_tree(renderer, state, next)
      ^sampled = Map.has_key?(changed.attrs, :animate)
      :text_input = hd(changed.children).type

      IO.puts(
        "#{version}: fixed box=#{expected}; ordinary editor layout=#{sampled}; child listener preserved"
      )
    after
      EmergeSkia.stop(renderer)
    end
  end
end

FixedBoxCompat.check!(List.last(System.argv()))
