# MIX_ENV=test mix run --no-compile plans/checkpoints/animation/feedback-sites.exs
# Set HISTORICAL_FEEDBACK=1 for the matched main build; it must admit every site.
# This checks live admission and delivery,
# not historical projection counts or exact phase at a compositor callback.
defmodule FeedbackSites do
  use Emerge.UI
  alias Emerge.Config

  def run do
    for site <- [
          :control,
          :single_axis,
          :two_uniform,
          :weighted,
          :joint,
          :upward,
          :two_loops,
          :moving,
          :rotated,
          :numeric,
          :both,
          :slider,
          :wrapped_row,
          :column,
          :four_keys
        ] do
      tag = Atom.to_string(site)

      {:ok, r} =
        EmergeSkia.start(%Config{
          output: %Config.Headless{target: self(), size: {600, 240}, frame_message: tag},
          renderer: [api: :raster],
          assets: [otp_app: :emerge]
        })

      try do
        {s, _} = EmergeSkia.upload_tree(r, scene(site, false))
        first = frame(tag)

        if site in [:wrapped_row, :column, :four_keys] do
          # The width loop alone cannot remove the bottom of the 200px red box.
          bottom = fn data -> binary_part(data, 4 * (190 * 600 + 10), 4) end
          <<255, 0, 0, 255>> = bottom.(first)
          EmergeSkia.patch_tree(r, s, scene(site, true))
          true = Enum.any?(1..120, fn _ -> bottom.(frame(tag)) == <<0, 0, 0, 0>> end)
        else
          true = Enum.any?(1..12, fn _ -> frame(tag) != first end)
        end

        IO.inspect({site, :moving})
      rescue
        e in RuntimeError ->
          if site in [:control, :single_axis] or System.get_env("HISTORICAL_FEEDBACK") == "1",
            do: reraise(e, __STACKTRACE__)

          case Exception.message(e) do
            "renderer_upload failed: " <> reason -> IO.inspect({site, :upload, reason})
            "renderer_patch failed: " <> reason -> IO.inspect({site, :patch, reason})
            _ -> reraise e, __STACKTRACE__
          end
      after
        :ok = EmergeSkia.stop(r)
      end
    end
  end

  defp frame(tag) do
    receive do
      {^tag, %VideoInterop.Frame{storage: %VideoInterop.Binary{data: data}}}
      when byte_size(data) == 600 * 240 * 4 ->
        data
    after
      1500 -> raise "no frame for #{tag}"
    end
  end

  defp keys(start, ms, repeat, both \\ false) do
    sizes = fn v -> if both, do: [width(v), height(v)], else: [width(v)] end
    Animation.animate([sizes.(px(start)), sizes.(fill())], ms, :linear, repeat)
  end

  defp scene(site, final) when site in [:wrapped_row, :column, :four_keys] do
    build = if site == :column, do: &column/2, else: &wrapped_row/2
    widths = if site == :four_keys, do: [px(80), fill(), px(40), fill()], else: [px(80), fill()]

    attrs = [
      key(:owner),
      Background.color(:red),
      Animation.animate(Enum.map(widths, &[width(&1)]), 2000, :linear, :loop),
      Animation.change([height(if(final, do: content(), else: px(200)))], 1000, :linear)
    ]

    kids =
      for k <- 1..8,
          do: el([key(k), width(px(40)), height(px(20)), Background.color(:blue)], none())

    row([width(px(600)), height(px(600))], [build.(attrs, kids)])
  end

  defp scene(site, _) do
    fixed = [width(px(600)), height(px(600))]
    parent = Animation.animate([[width(px(600))], [width(px(800))]], 2000, :linear, :loop)

    red =
      [Background.color(:red), height(px(20))] ++
        if(site == :slider, do: [], else: [width(fill())])

    blue = [Background.color(:blue), width(fill()), height(fill())]
    peer = keys(200, 2000, :loop)
    finite = keys(40, 1000, :once)

    case site do
      :slider ->
        track = el([finite | red], none())
        filled = el([peer, height(px(10)), Background.color(:blue)], none())

        Input.slider(
          [
            parent,
            width(px(600)),
            height(px(100)),
            Slider.config(track: track, filled_track: filled)
          ],
          0.5
        )

      :single_axis ->
        row([keys(200, 2000, :loop) | fixed], [
          el([keys(40, 2000, :once) | red], none()),
          el(blue, none())
        ])

      :weighted ->
        weights = Animation.animate([[width(fill(1))], [width(fill(3))]], 2000, :linear, :loop)

        inner =
          row([weights | fixed], [el([keys(40, 2000, :once) | red], none()), el(blue, none())])

        row(fixed, [inner, el([width(fill()), height(fill()), Background.color(:green)], none())])

      site when site in [:joint, :upward, :both] ->
        {host, child} =
          case site do
            :joint ->
              {[keys(200, 2000, :loop, true)], keys(40, 2000, :once, true)}

            :upward ->
              {[
                 Animation.animate(
                   [[width(px(200)), height(px(200))], [width(content()), height(content())]],
                   1000,
                   :linear
                 )
               ], keys(40, 2000, :loop, true)}

            :both ->
              {[], keys(40, 1000, :once, true)}
          end

        row(host ++ fixed, [
          el([child, width(fill()), height(fill()), Background.color(:red)], none()),
          el(blue, none())
        ])

      _ ->
        host = if site in [:moving, :rotated], do: [parent | fixed], else: fixed
        a = if site == :rotated, do: [rotate(15), scale(1.25)], else: []

        b =
          if site == :numeric,
            do: [
              rotate(15),
              Animation.animate(
                [[width(px(200)), height(px(20))], [width(fill()), height(px(60))]],
                2000,
                :linear,
                :loop
              )
            ],
            else: [peer]

        more =
          if site in [:two_loops, :two_uniform] do
            third =
              Animation.animate(
                [[width(px(80))], [width(if(site == :two_loops, do: fill(2), else: fill()))]],
                1000,
                :linear,
                :loop
              )

            [el([third, width(fill()), height(fill()), Background.color(:green)], none())]
          else
            []
          end

        row(host, [el([finite | red] ++ a, none()), el(b ++ blue, none()) | more])
    end
  end
end

FeedbackSites.run()
