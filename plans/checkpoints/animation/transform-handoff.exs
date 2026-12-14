# MIX_ENV=test mix run --no-compile on each matched checkout. A live
# entrance survives withdrawal; no declaration contains both transforms.
defmodule TransformHandoff do
  use Emerge.UI
  alias Emerge.Config

  def run do
    for {field, layout, paint, first, last} <- [
          {:scale, &scale/1, &Transform.scale/1, 1, 2},
          {:turn, &rotate/1, &Transform.rotate/1, 0, 90}
        ],
        {kind, enter, next} <- [{:layout, layout, paint}, {:paint, paint, layout}] do
      opening = Animation.animate_enter([[enter.(first)], [enter.(last)]], 600, :linear)
      follow = Animation.animate([[next.(first)], [next.(last)]], 600, :linear)
      compare({field, kind}, opening, follow)
    end

    compare(
      :held,
      Animation.animate_enter(
        [[width(px(40)), scale(1)], [width(fill()), scale(2)]],
        600,
        :linear
      ),
      Animation.animate([[Transform.scale(1)], [Transform.scale(0.5)]], 600, :linear)
    )
  end

  defp compare(label, opening, follow) do
    tag = inspect(label)

    {:ok, r} =
      EmergeSkia.start(%Config{
        output: %Config.Headless{target: self(), size: {600, 50}, frame_message: tag},
        renderer: [api: :raster],
        assets: [otp_app: :emerge]
      })

    try do
      {s, _} = EmergeSkia.upload_tree(r, scene(label, opening))
      first = for _ <- 1..5, do: frame(tag)
      true = Enum.all?(first, &is_tuple/1)
      EmergeSkia.patch_tree(r, s, scene(label, follow))

      rest =
        Stream.repeatedly(fn -> frame(tag) end)
        |> Stream.take(240)
        |> Enum.take_while(&is_tuple/1)

      if length(rest) == 240, do: raise("handoff did not drain")
      samples = first ++ rest
      verify(label, samples)
      IO.inspect({label, Enum.take_every(samples, 10), List.last(samples)})
    rescue
      e in RuntimeError ->
        case Exception.message(e) do
          "renderer_upload failed: " <> reason -> IO.inspect({label, :upload, reason})
          "renderer_patch failed: " <> reason -> IO.inspect({label, :patch, reason})
          _ -> reraise e, __STACKTRACE__
        end
    after
      :ok = EmergeSkia.stop(r)
    end
  end

  defp scene(label, policy) do
    {length, peer} =
      if label == :held do
        {fill(),
         [width(fill()), Animation.animate([[width(px(40))], [width(fill())]], 1200, :linear)]}
      else
        {px(40), [width(px(12))]}
      end

    row([key(:row), width(px(600)), height(px(50))], [
      el([key(:target), width(length), height(px(20)), Background.color(:red), policy], none()),
      el([key(:peer), height(px(10)), Background.color(:blue) | peer], none())
    ])
  end

  # First blue x, blue width, number of pixels with red ink.
  defp frame(tag) do
    receive do
      {^tag, %VideoInterop.Frame{storage: %VideoInterop.Binary{data: data}}} ->
        <<line::binary-size(2400), _::binary>> = data
        xs = for <<p::32 <- line>>, do: p == 0x0000FFFF

        red =
          for <<r, 0, 0, _ <- data>>, r > 0, reduce: 0 do
            n -> n + 1
          end

        {Enum.find_index(xs, & &1), Enum.count(xs, & &1), red}
    after
      500 -> nil
    end
  end

  defp verify(:held, samples) do
    held = Enum.filter(samples, fn {_, b, _} -> b in 190..270 end)
    true = held != [] and Enum.all?(held, &match?({300, _, 12_000}, &1))
    true = Enum.any?(samples, fn {x, b, red} -> x == 300 and b == 300 and red in 2500..4500 end)
    {300, 300, 1500} = List.last(samples)
  end

  defp verify({field, kind}, samples) do
    {40, 12, 800} = hd(samples)
    {x, 12, _} = List.last(samples)

    expected =
      case {kind, field} do
        {:layout, _} -> 40
        {:paint, :scale} -> 80
        {:paint, :turn} -> 20
      end

    true = x == expected
    moved = fn {at, _, _} -> if field == :scale, do: at > 55, else: at < 34 end

    painted = fn {at, _, red} ->
      at == 40 and if(field == :scale, do: red > 1000, else: red < 750)
    end

    {a, b} = if kind == :layout, do: {moved, painted}, else: {painted, moved}
    true = samples |> Enum.drop_while(&(not a.(&1))) |> Enum.any?(b)
  end
end

TransformHandoff.run()
