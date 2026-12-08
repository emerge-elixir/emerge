# Emerge-only control: vary element count independently of strike count. No demo,
# formatter, scroll policy, hover or input device. Start in a fresh release-NIF VM.
defmodule LargeTreeMetrics do
  use Emerge.UI
  alias Emerge.Config

  @width 320
  @height 176
  @idle 48
  @active 224
  @labels {"Room", "Τιμή", "Склад", "café", "目録", "→", "e\u0301"}

  def run(rows, strikes) when rows >= strikes and strikes in 1..64 do
    {:ok, renderer} =
      EmergeSkia.start(%Config{
        output: %Config.Headless{target: self(), size: {@width, @height}},
        renderer: [api: :raster],
        assets: [otp_app: :emerge]
      })

    try do
      idle = el([key(:idle) | frame(@idle)], none())
      {state, _} = EmergeSkia.upload_tree(renderer, idle)
      await(@idle)

      Enum.reduce(1..3, state, fn round, state ->
        start = now()
        tree = page(rows, strikes)
        built = now()
        {next, assigned} = EmergeSkia.patch_tree(renderer, state, tree)
        accepted = now()
        pixels = await(@active)
        shown = now()
        true = length(assigned.children) == rows
        digest = Base.encode16(:crypto.hash(:sha256, pixels), case: :lower)

        IO.puts(
          "tree round=#{round} labels=#{rows} strikes=#{strikes} nodes=#{1 + 2 * rows} " <>
            "build_us=#{built - start} submit_us=#{accepted - built} " <>
            "frame_us=#{shown - start} sha256=#{digest}"
        )

        {reset, _} = EmergeSkia.patch_tree(renderer, next, idle)
        await(@idle)
        reset
      end)
    after
      EmergeSkia.stop(renderer)
    end
  end

  defp page(n, strikes) do
    column([key(:labels) | frame(@active)], for(i <- 0..(n - 1), do: label(i, rem(i, strikes))))
  end

  defp label(i, strike) do
    face = if rem(strike, 3) == 2, do: "monospace", else: "default"
    weight = if rem(strike, 2) == 0, do: Font.regular(), else: Font.bold()
    slant = if rem(strike, 4) == 3, do: [Font.italic()], else: []
    value = elem(@labels, rem(i, tuple_size(@labels))) <> " " <> Integer.to_string(i)
    el([Font.size(10 + 1.25 * strike), Font.family(face), weight | slant], text(value))
  end

  defp frame(v),
    do: [width(px(@width)), height(px(@height)), Background.color(color_rgb(v, v, v))]

  defp now, do: System.monotonic_time(:microsecond)
  defp await(value), do: await(value, System.monotonic_time(:millisecond) + 10_000)

  defp await(value, deadline) do
    remaining = deadline - System.monotonic_time(:millisecond)
    if remaining <= 0, do: raise("expected page was not shown")

    receive do
      {:emerge_skia_frame,
       %{coded_width: @width, coded_height: @height, storage: %VideoInterop.Binary{data: pixels}}} ->
        # Outside the short labels. Reject startup/previous-page frames.
        case binary_part(pixels, 4 * (@width - 1), 4) do
          <<^value, ^value, ^value, 255>> -> pixels
          _ -> await(value, deadline)
        end
    after
      remaining -> raise "no matching raster frame"
    end
  end
end

[rows, strikes] = Enum.map(System.argv(), &String.to_integer/1)
LargeTreeMetrics.run(rows, strikes)
