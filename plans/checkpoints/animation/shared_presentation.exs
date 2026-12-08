# Actual coupled workload: one finite owner, one loop, remaining leaves passive.
# MIX_ENV=test mix run --no-start --no-compile plans/checkpoints/animation/shared_presentation.exs headless 5000
# Or: <raster|opengl|vulkan> 5000 on a fullscreen scale-1 1280x720 Cage display.
defmodule SharedPresentation do
  use Emerge.UI
  @ink 0x1E64C8
  defp cell(attrs, ink \\ Emerge.UI.Color.color_rgb(30, 100, 200)) do
    # The reference's El leaves have no Empty child.
    %{
      el([height(px(4)), Background.color(ink) | attrs], none())
      | children: []
    }
  end

  defp tree(n, looping?, kind) do
    owner = fn first, ms, repeat ->
      Animation.animate([[width(px(first))], [width(fill())]], ms, :linear, repeat)
    end

    loop = if looping?, do: [owner.(200, 2000, :loop)], else: []

    row =
      if kind == :upward do
        parent =
          if looping?,
            do: [Animation.animate([[width(px(600))], [width(content())]], 1000, :linear)],
            else: []

        leaf =
          if looping?,
            do: cell([width(px(4)), owner.(40, 2000, :loop)]),
            else: cell([width(px(4))], :red)

        row([width(fill()), height(px(4)) | parent], [leaf])
      else
        row([width(fill()), height(px(4))], [
          cell([width(px(4)), owner.(40, 1000, :once)]),
          if(looping?, do: cell([width(px(4)) | loop]), else: cell([width(px(4))], :red))
        ])
      end

    passive = cell([width(px(4))])

    column([width(fill()), height(fill())], [
      row,
      column(
        [width(fill()), height(content())],
        List.duplicate(passive, n - if(kind == :coupled, do: 5, else: 4))
      )
    ])
  end

  defp frame(:headless, w, x) do
    receive do
      {:emerge_skia_frame, %VideoInterop.Frame{storage: %VideoInterop.Binary{data: data}}} ->
        strip = binary_part(data, 4 * w, w * 4)

        {for(<<v::32 <- strip>>, reduce: 0, do: (n -> n + if(v == 0x1E64C8FF, do: 1, else: 0))),
         binary_part(strip, x * 4, 16) == :binary.copy(<<255, 0, 0, 255>>, 4)}
    after
      4000 -> raise "no binary frame"
    end
  end

  defp frame(_, w, x) do
    prefix = "P6\n#{w} 1\n255\n"
    sz = byte_size(prefix)

    {<<^prefix::binary-size(^sz), strip::binary>>, 0} =
      System.cmd("grim", ["-g", "0,1 #{w}x1", "-t", "ppm", "-"])

    {for(<<v::24 <- strip>>, reduce: 0, do: (n -> n + if(v == @ink, do: 1, else: 0))),
     binary_part(strip, x * 3, 12) == :binary.copy(<<255, 0, 0>>, 4)}
  end

  defp wait({mode, w, x}, range, until, mark \\ false) do
    {n, marked?} = frame(mode, w, x)

    cond do
      n in range and marked? == mark ->
        n

      System.monotonic_time(:millisecond) >= until ->
        raise "expected #{inspect(range)}, last width #{n}"

      true ->
        wait({mode, w, x}, range, until, mark)
    end
  end

  def run(mode, n, kind)
      when kind in [:coupled, :upward] and mode in [:headless, :raster, :opengl, :vulkan] and
             n >= 6 do
    {w, output, api} =
      if mode == :headless,
        do: {1024, %Emerge.Config.Headless{target: self(), size: {1024, 1024}}, :raster},
        else: {1280, %Emerge.Config.Window{backend: :wayland, size: {1280, 720}}, mode}

    {:ok, r} =
      EmergeSkia.start(%Emerge.Config{
        output: output,
        assets: [otp_app: :emerge],
        renderer: [api: api, target_fps: 120]
      })

    try do
      {:ok, %{rendering_api: %{selected: ^api}}} = EmergeSkia.renderer_info(r)
      doc = tree(n, true, kind)
      at = System.monotonic_time(:microsecond)
      {state, _} = EmergeSkia.upload_tree(r, doc)
      until = System.monotonic_time(:millisecond) + 4000

      {x, r1, r2, r3, settled} =
        if kind == :coupled,
          do: {w - 4, 240..310, div(w, 2)..div(4 * w, 5), (w - 2)..w, w - 4},
          else: {0, 40..65, 105..130, 40..62, 0}

      strip = {mode, w, x}
      first = wait(strip, r1, until)
      first_us = System.monotonic_time(:microsecond) - at
      mid = wait(strip, r2, until)
      release = wait(strip, r3, until)
      # Color the withdrawn leaf red in this output-only control so a queued
      # near-terminal frame cannot be mistaken for installation of the patch.
      EmergeSkia.patch_tree(r, state, tree(n, false, kind))
      final = wait(strip, settled..settled, System.monotonic_time(:millisecond) + 4000, true)

      IO.inspect(%{
        workload: kind,
        output: mode,
        mounts: n,
        width: w,
        ink_counts: [first, mid, release, final],
        submit_to_first_observation_us: first_us
      })
    after
      EmergeSkia.stop(r)
    end
  end
end

[api, n | type] = System.argv()

kind =
  case type do
    [] -> :coupled
    ["upward"] -> :upward
  end

SharedPresentation.run(String.to_existing_atom(api), String.to_integer(n), kind)
