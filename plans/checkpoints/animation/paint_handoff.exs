# Load the current BEAMs with either the current or a pre-bit-22 native library.
defmodule PaintHandoffProbe do
  use Emerge.UI
  import Bitwise

  defp tree(angle) do
    enter = Animation.animate_enter([[Transform.rotate(0)], [Transform.rotate(60)]], 400, :linear)
    goal = Animation.change([Transform.rotate(angle)], 300, :linear)
    bob = Animation.animate([[Transform.move_y(0)], [Transform.move_y(8)]], 800, :linear)

    card = fn extra ->
      el([width(px(20)), height(px(10)), enter, goal, Event.on_click(:box) | extra], none())
    end

    column([width(fill())], [
      card.([bob]),
      card.([Border.width(2), Interactive.focused([Border.color(:green)])])
    ])
  end

  def check!(current) do
    for policy <- [:reject, :warn_and_skip] do
      {:ok, r} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {80, 40}},
          renderer: [api: :raster, unsupported_features: policy],
          assets: [otp_app: :emerge]
        })

      try do
        {:ok, %{capabilities: caps}} = EmergeSkia.Native.renderer_info(r)
        ^current = match?({1, flags} when (flags &&& 4_194_304) != 0, caps[:animation_families])

        if !current and policy == :reject do
          try do
            EmergeSkia.upload_tree(r, tree(90))
            raise "unexpected admission"
          rescue
            e in RuntimeError -> true = String.contains?(e.message, "unsupported enter animation")
          end
        else
          check = fn %{children: [paired, styled]}, angle ->
            true =
              Map.has_key?(paired.attrs, :animate_change) and Map.has_key?(paired.attrs, :animate)

            ^current = Map.has_key?(paired.attrs, :animate_enter)
            ^current = Map.has_key?(styled.attrs, :animate_change)
            ^current = Map.has_key?(styled.attrs, :animate_enter)

            %{rotate: ^angle, focused: %{border_color: :green}, on_click: {_, :box}} =
              styled.attrs
          end

          {s, first} = EmergeSkia.upload_tree(r, tree(90))
          check.(first, 90)
          {_, next} = EmergeSkia.patch_tree(r, s, tree(180))
          check.(next, 180)
        end
      after
        EmergeSkia.stop(r)
      end
    end

    IO.puts("paint handoff full/sparse strict/skip verified (bit 22: #{current})")
  end
end

PaintHandoffProbe.check!(List.last(System.argv()) == "current")
