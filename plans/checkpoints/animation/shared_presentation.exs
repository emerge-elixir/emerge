# Actual coupled/upward workload presentation, for one or 32 owners.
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

  defp tree(n, looping?, kind, owners) do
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

        tail = if looping?, do: leaf, else: cell([width(px(4))])
        row([width(fill()), height(px(4)) | parent], [leaf | List.duplicate(tail, owners - 1)])
      else
        foreign =
          cond do
            not looping? -> cell([width(px(4))], :red)
            owners == 32 -> cell([width(px(4)) | loop], :yellow)
            true -> cell([width(px(4)) | loop])
          end

        cells = List.duplicate(cell([width(px(4)), owner.(40, 1000, :once)]), owners)
        row([width(fill()), height(px(4))], cells ++ [foreign])
      end

    passive = cell([width(px(4))])

    column([width(fill()), height(fill())], [
      row,
      column(
        [width(fill()), height(content())],
        List.duplicate(passive, n - 3 - owners - if(kind == :coupled, do: 1, else: 0))
      )
    ])
  end

  defp frame(:headless, w, x) do
    receive do
      {:emerge_skia_frame, %VideoInterop.Frame{storage: %VideoInterop.Binary{data: data}}} ->
        strip = binary_part(data, 4 * w, w * 4)

        {for(<<v::32 <- strip>>, reduce: 0, do: (n -> n + if(v == 0x1E64C8FF, do: 1, else: 0))),
         binary_part(strip, x * 4, 16) == :binary.copy(<<255, 0, 0, 255>>, 4),
         for(<<v::32 <- strip>>, reduce: 0, do: (n -> n + if(v == 0xFFFF00FF, do: 1, else: 0)))}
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
     binary_part(strip, x * 3, 12) == :binary.copy(<<255, 0, 0>>, 4),
     for(<<v::24 <- strip>>, reduce: 0, do: (n -> n + if(v == 0xFFFF00, do: 1, else: 0)))}
  end

  defp wait({mode, w, x}, range, until, mark \\ false) do
    {blue, marked?, yellow} = frame(mode, w, x)
    n = if mark == :foreign, do: yellow, else: blue

    cond do
      n in range and marked? == (mark == true) ->
        n

      System.monotonic_time(:millisecond) >= until ->
        raise "expected #{inspect(range)}, last width #{n}"

      true ->
        wait({mode, w, x}, range, until, mark)
    end
  end

  def run(mode, n, kind, owners)
      when kind in [:coupled, :upward] and mode in [:headless, :raster, :opengl, :vulkan] and
             n >= owners + 5 and owners in [1, 32] do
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
      doc = tree(n, true, kind, owners)
      at = System.monotonic_time(:microsecond)
      {state, _} = EmergeSkia.upload_tree(r, doc)
      until = System.monotonic_time(:millisecond) + 4000

      {x, r1, r2, r3, settled} =
        cond do
          kind == :coupled and owners == 32 -> {w - 4, (w - 5)..w, 15..65, 75..205, w - 4}
          kind == :coupled -> {w - 4, 240..310, div(w, 2)..div(4 * w, 5), (w - 2)..w, w - 4}
          owners == 32 -> {0, 590..610, 820..960, (w - 30)..w, 124}
          true -> {0, 40..65, 105..115, 39..40, 0}
        end

      strip = {mode, w, x}
      first = wait(strip, r1, until)
      first_us = System.monotonic_time(:microsecond) - at
      foreign? = kind == :coupled and owners == 32
      channel = if foreign?, do: :foreign, else: false
      mid = wait(strip, r2, until, channel)
      release = wait(strip, r3, until, channel)

      if foreign? do
        low = wait(strip, 25..54, until, :foreign)
        wrap = wait(strip, 170..200, until, :foreign)
        IO.inspect({low, wrap}, label: "native loop before and after wrap")
      end

      # Color the withdrawn leaf red in this output-only control so a queued
      # near-terminal frame cannot be mistaken for installation of the patch.
      EmergeSkia.patch_tree(r, state, tree(n, false, kind, owners))
      low = if foreign?, do: settled - 32, else: settled
      final = wait(strip, low..settled, System.monotonic_time(:millisecond) + 4000, true)

      IO.inspect(%{
        workload: kind,
        output: mode,
        mounts: n,
        owners: owners,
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

{kind, owners} =
  case type do
    [] -> {:coupled, 1}
    ["upward"] -> {:upward, 1}
    ["coupled", "32"] -> {:coupled, 32}
    ["upward", "32"] -> {:upward, 32}
  end

SharedPresentation.run(String.to_existing_atom(api), String.to_integer(n), kind, owners)
