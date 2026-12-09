# Single fullscreen surface on a private 1280x720, scale-1 wlroots output.
defmodule ShowcaseWayland do
  @size {1280, 720}
  @timeout_us 10_000_000
  @compile {:no_warn_undefined, ShowcaseTabs}

  def run(state, config, switches) do
    if System.get_env("TAB_WORKLOAD", "interaction") != "interaction",
      do: raise(ArgumentError, "the Wayland probe measures only Layout → Interaction")

    pointer = System.fetch_env!("TAB_POINTER") |> Path.expand()
    port = Port.open({:spawn_executable, pointer}, [:binary, :exit_status, {:line, 128}])

    try do
      ack!(port, "ready")

      config = %{
        config
        | renderer: %{config.renderer | api: :opengl, unsupported_features: :warn_and_skip},
          output: %Emerge.Config.Window{
            backend: :wayland,
            size: @size,
            title: "Showcase click probe"
          },
          diagnostics: [stats: true, logs: []]
      }

      mount_start = now()
      {:ok, viewport} = EmergeDemo.start_link(config: config)

      try do
        renderer = Emerge.renderer(viewport)

        {:ok,
         %{
           backend: :wayland,
           rendering_api: %{requested: :opengl, selected: :opengl},
           capabilities: %{gpu: true}
         }} = EmergeSkia.renderer_info(renderer)

        {:ok, %{enabled: true, version: 25}} = EmergeSkia.stats(renderer)

        if System.get_env("TAB_MOUNT") == "1" do
          # Attribute startup separately, before the detached layout used to
          # locate the buttons can warm Skia's process-wide font cache.
          mount = wait_edit(renderer, now(), now() + @timeout_us)
          IO.puts("seat mount_us=#{mount.hi - mount_start}")
        end

        tabs = ShowcaseTabs.tab_buttons(renderer, state, @size)
        initial = wait_edit(renderer, now(), now() + @timeout_us)

        IO.puts(
          "seat api=opengl size=1280x720 display_hz=#{initial.stats.frames.display_fps} layout=#{inspect(tabs.layout)} interaction=#{inspect(tabs.interaction)}"
        )

        verify(tabs, :layout, :interaction, :inactive, :mount)

        Enum.each(switches, fn {from, page, round} ->
          {{x, y}, _} = tabs[page]
          command!(port, "move #{x} #{y} 1280 720")
          # The old tab must still be active and the destination must actually
          # be hovered before sending a button. No pointer motion in the clock.
          verify(tabs, from, page, :hover, :motion)
          {:ok, {session, before_rev}} = EmergeSkia.Native.renderer_revision_nif(renderer, nil)
          rev = before_rev + 1
          profile? = !is_nil(round) and System.get_env("TAB_PROFILE") == "1"
          if profile?, do: IO.puts("target round=#{round} rev=#{rev} from=#{from} to=#{page}")
          {:ok, _} = EmergeSkia.stats(renderer, :reset)

          click = fn ->
            t = now()
            command!(port, "click")
            seen = wait_edit(renderer, t, t + @timeout_us)
            %{seen | hi: seen.hi - t, lo: seen.lo - t}
          end

          {seen, profile} =
            if profile?,
              do: ShowcaseTabs.profile_click(viewport, click),
              else: {click.(), ""}

          # Exactly one edit, accepted handoff, and matching surface callback.
          # Native hover/press draws have no accepted edit and cannot end this wait.
          %{
            pipeline: %{count: 1},
            pipeline_submit_to_tree_start: %{count: 1},
            pipeline_submit_to_swap: %{count: 1}
          } = seen.stats.timings

          {:ok, {^session, ^rev}} = EmergeSkia.Native.renderer_revision_nif(renderer, nil)
          verify(tabs, page, from, :inactive, :click)

          if round do
            IO.puts(
              "wayland round=#{round} from=#{from} to=#{page} click_us=#{seen.hi} poll_span_us=#{seen.hi - seen.lo}#{profile}"
            )

            if profile? do
              for {name, %{count: count, avg_ms: ms}} <- Enum.sort(seen.stats.timings),
                  count > 0 do
                IO.puts(
                  "native round=#{round} metric=#{name} count=#{count} sum_us=#{round(1000 * ms * count)}"
                )
              end
            end
          end
        end)
      after
        GenServer.stop(viewport)
      end
    after
      if Port.info(port), do: Port.close(port)
    end
  end

  defp now, do: System.monotonic_time(:microsecond)

  defp command!(port, cmd) do
    true = Port.command(port, cmd <> "\n")
    ack!(port, "ok")
  end

  defp ack!(port, reply) do
    receive do
      {^port, {:data, {:eol, ^reply}}} -> :ok
      {^port, other} -> raise "virtual pointer: #{inspect(other)}"
    after
      5000 -> raise "no virtual pointer acknowledgement"
    end
  end

  defp wait_edit(renderer, previous, deadline) do
    before_read = now()
    {:ok, stats} = EmergeSkia.stats(renderer, :peek)
    seen = now()

    cond do
      stats.timings.pipeline.count > 0 ->
        %{hi: seen, lo: previous, stats: stats}

      seen >= deadline ->
        t = stats.timings
        p = stats.counters.pipeline

        raise "no matched accepted-edit callback; accepted=#{t.pipeline_submit_to_tree_start.count} accepted_handoffs=#{t.pipeline_submit_to_swap.count} scenes=#{p.scenes_constructed} overwrites=#{p.render_queue_overwrites}. No click time recorded."

      true ->
        Process.sleep(1)
        wait_edit(renderer, before_read, deadline)
    end
  end

  defp verify(tabs, active, other, expected, phase) do
    points = for page <- [active, other], do: elem(tabs[page], 1)
    [{a, b}, {c, d}] = points
    full = phase == :mount or (phase == :click and System.get_env("TAB_DIGEST") == "1")
    rect = {min(a, c), min(b, d), abs(a - c) + 1, abs(b - d) + 1}
    check_pixels(if(full, do: :output, else: rect), points, active, expected, now() + @timeout_us)
  end

  defp check_pixels(rect, points, active, expected, deadline) do
    # No crop on mount: reject an unexpected output extent before injecting a button.
    {x, y, w, h, crop} =
      case rect do
        :output -> {0, 0, elem(@size, 0), elem(@size, 1), []}
        {x, y, w, h} -> {x, y, w, h, ["-g", "#{x},#{y} #{w}x#{h}"]}
      end

    {ppm, 0} =
      System.cmd("timeout", ["5", "grim", "-s", "1", "-t", "ppm"] ++ crop ++ ["-"],
        env: [{"WAYLAND_DEBUG", nil}]
      )

    header = "P6\n#{w} #{h}\n255\n"
    n = byte_size(header)
    <<^header::binary-size(^n), rgb::binary>> = ppm
    true = byte_size(rgb) == w * h * 3
    colors = for {px, py} <- points, do: binary_part(rgb, ((py - y) * w + px - x) * 3, 3)

    case Enum.map(colors, &fill/1) do
      [:active, ^expected] ->
        if rect == :output, do: ShowcaseTabs.digest(active, rgb)

      _ ->
        if now() >= deadline,
          do:
            raise(
              "compositor did not show #{active}/#{expected} at #{inspect(points)}: #{inspect(colors)}"
            )

        check_pixels(rect, points, active, expected, deadline)
    end
  end

  defp fill(<<r, g, b>>) when r in 237..239 and g in 242..244 and b >= 254, do: :active
  defp fill(<<r, g, b>>) when r in 247..249 and g in 248..250 and b in 251..253, do: :hover
  defp fill(<<r, g, b>>) when r >= 254 and g >= 254 and b >= 254, do: :inactive
  defp fill(_), do: :other
end
