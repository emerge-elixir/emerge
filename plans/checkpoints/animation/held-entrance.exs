# Run on each matched checkout with MIX_ENV=test mix run --no-compile.
# Set HISTORICAL_HANDOFF=1 on main to check its separate regular clocks.
# Output samples are {red extent, blue extent, red alpha byte}. These are
# actor observations, not the clock assertions in the native fixtures.
defmodule HeldEntrance do
  use Emerge.UI
  alias Emerge.Config

  def run do
    for mode <- [:solo, :siblings, :base, :change, :regular, :vertical] do
      tag = Atom.to_string(mode)
      size = if mode == :vertical, do: {1, 600}, else: {600, 1}

      {:ok, r} =
        EmergeSkia.start(%Config{
          output: %Config.Headless{target: self(), size: size, frame_message: tag},
          renderer: [api: :raster],
          assets: [otp_app: :emerge]
        })

      try do
        {state, _} = EmergeSkia.upload_tree(r, scene(mode, false))
        samples = collect(tag, r, state, [], System.monotonic_time(:millisecond) + 5500)
        if samples == [], do: raise("no frames")
        held = Enum.filter(samples, fn {w, b, _} -> w == 300 and b in 181..285 end)

        if mode in [:regular, :vertical] and System.get_env("HISTORICAL_HANDOFF") != "1" do
          true = List.last(samples) == {40, 560, 51}

          true =
            Enum.any?(samples, fn {r, b, a} ->
              r in 145..195 and b in 310..430 and abs(a - (51 + (r - 40) * 204 / 260)) < 2
            end)
        else
          verify(mode, held, List.last(samples))
        end

        IO.inspect(
          {mode, length(samples), List.first(samples), List.first(held), List.last(held),
           List.last(samples)}
        )
      rescue
        e in RuntimeError ->
          case Exception.message(e) do
            "renderer_upload failed: " <> reason when mode not in [:solo, :regular, :vertical] ->
              IO.inspect({mode, :refused, reason})

            _ ->
              reraise e, __STACKTRACE__
          end
      after
        :ok = EmergeSkia.stop(r)
      end
    end
  end

  defp verify(:solo, [], {300, 300, 255}), do: :ok
  defp verify(:siblings, [_ | _], {300, 300, 255}), do: :ok

  defp verify(:base, [_ | _] = held, {300, 300, 64}),
    do: true = Enum.all?(held, &(elem(&1, 2) == 64))

  defp verify(mode, held, {w, b, 51}) do
    true = {w, b} == if(mode == :change, do: {200, 400}, else: {40, 560})
    true = elem(hd(held), 2) > elem(List.last(held), 2)
  end

  defp scene(mode, edit?) do
    {lane, length, cross} =
      if mode == :vertical,
        do: {&column/2, &height/1, &width/1},
        else: {&row/2, &width/1, &height/1}

    frames =
      case mode do
        :base ->
          [[length.(px(40)), Transform.alpha(0.1)], [length.(fill()), Transform.alpha(0.9)]]

        m when m in [:change, :regular, :vertical] ->
          [[length.(px(40)), Transform.alpha(0)], [length.(fill()), Transform.alpha(1)]]

        _ ->
          [[length.(px(40))], [length.(fill())]]
      end

    next =
      case mode do
        :base ->
          [length.(fill()), Transform.alpha(0.25)]

        :change when edit? ->
          [Animation.change([length.(px(200)), Transform.alpha(0.2)], 1000, :linear)]

        :change ->
          [length.(px(40)), Transform.alpha(1)]

        m when m in [:regular, :vertical] ->
          [
            length.(fill()),
            Animation.animate(
              [[length.(fill()), Transform.alpha(1)], [length.(px(40)), Transform.alpha(0.2)]],
              1000,
              :linear
            )
          ]

        _ ->
          [length.(fill())]
      end

    peer =
      if mode == :solo,
        do: [],
        else: [Animation.animate([[length.(px(40))], [length.(fill())]], 2000, :linear)]

    lane.([key(:root), length.(px(600)), cross.(px(1))], [
      el(
        [
          key(:owner),
          cross.(fill()),
          Background.color(:red),
          Animation.animate_enter(frames, 1000, :linear) | next
        ],
        none()
      ),
      el([key(:peer), length.(fill()), cross.(fill()), Background.color(:blue) | peer], none())
    ])
  end

  defp collect(tag, r, state, acc, deadline) do
    if System.monotonic_time(:millisecond) > deadline, do: raise("did not drain")

    receive do
      {^tag, %VideoInterop.Frame{storage: %VideoInterop.Binary{data: data}}} ->
        <<_, _, _, a, _::binary>> = data
        true = byte_size(data) == 2400

        red =
          for <<red, 0, 0, _ <- data>>, red > 0, reduce: 0 do
            n -> n + 1
          end

        blue =
          for <<0, 0, 255, 255 <- data>>, reduce: 0 do
            n -> n + 1
          end

        state =
          if tag == "change" and state != nil and red >= 150 do
            EmergeSkia.patch_tree(r, state, scene(:change, true))
            nil
          else
            state
          end

        collect(tag, r, state, [{red, blue, a} | acc], deadline)
    after
      700 -> Enum.reverse(acc)
    end
  end
end

HeldEntrance.run()
