# Run with the compiled sibling emerge_demo. See bench/README.md.
# This times changed PRIME output, not physical presentation or tab switches.
defmodule ShowcaseFrames do
  use Emerge.UI
  alias Emerge.Config
  alias EmergeDemo.{AppSelector, Showcase, Todo}

  @size {3840, 2160}
  @goal 240

  def run do
    for app <- [:emerge, :solve], do: {:ok, _} = Application.ensure_all_started(app)
    for app <- [Todo.App, Showcase.App, AppSelector.App], do: {:ok, _} = app.start_link([])
    select(AppSelector.App, :screens, :set_screen, :showcase)
    {:ok, state, config} = EmergeDemo.mount([])
    %{pages: pages} = Solve.Lookup.solve(Showcase.App, :pages)

    pages =
      case System.get_env("SHOWCASE_PAGE") do
        nil -> pages
        name -> [Enum.find(pages, &(to_string(&1.id) == name)) || raise("unknown page #{name}")]
      end

    frames = String.to_integer(System.get_env("FRAMES", "240"))
    true = frames > 0

    api =
      case System.get_env("API", "opengl") do
        "opengl" -> :opengl
        "vulkan" -> :vulkan
      end

    node = System.fetch_env!("EMERGE_DRM_TEST_RENDER_NODE")
    modifier = String.to_integer(System.get_env("PRIME_MODIFIER", "0"), 16)

    headroom =
      String.to_integer(
        System.get_env("HEADROOM", to_string(config.renderer.tree_headroom_percent))
      )

    cap = String.to_integer(System.get_env("CAP", "1000"))
    mode = System.get_env("SHOWCASE_MODE", "moving")
    true = mode in ["mount", "moving"]

    IO.puts(
      "# 3840x2160 mode=#{mode} cap=#{cap} api=#{api} device=#{node} frames=#{frames} headroom=#{headroom}"
    )

    if mode == "moving",
      do:
        IO.puts(
          "page,fps,p50_ms,p95_ms,over_budget,draw_avg_ms,gpu_avg_ms,gpu_samples,gpu_pending"
        )

    results =
      for %{id: page} <- pages do
        select(Showcase.App, :pages, :set_page, page)

        output = %Config.Headless{
          target: self(),
          size: @size,
          frames: %Config.PrimeFrames{device: node, modifiers: [modifier], max_in_flight: 1}
        }

        {:ok, renderer} =
          EmergeSkia.start(%{
            config
            | output: output,
              renderer: %{
                config.renderer
                | api: api,
                  target_fps: cap,
                  tree_headroom_percent: headroom
              },
              diagnostics: %Config.Diagnostics{stats: true}
          })

        try do
          {:ok, %{rendering_api: %{selected: ^api}}} = EmergeSkia.renderer_info(renderer)
          tree = if mode == "mount", do: EmergeDemo.render(state), else: scene(state)
          {diff, _} = EmergeSkia.upload_tree(renderer, tree)
          true = Map.has_key?(diff.index.keys, page)

          if mode == "mount" do
            receive_frame(page)
            IO.puts("#{page}: mounted")
          else
            for _ <- 1..48, do: receive_frame(page)
            {:ok, _} = EmergeSkia.stats(renderer, :reset)
            start = receive_frame(page)
            times = for _ <- 1..frames, do: receive_frame(page)
            {:ok, stats} = EmergeSkia.stats(renderer, :peek)
            report(page, start, times, stats)
          end
        rescue
          error ->
            IO.puts(:stderr, "#{page}: #{Exception.message(error)}")
            :error
        after
          :ok = drain(Task.async(fn -> EmergeSkia.stop(renderer) end))
        end
      end

    if :error in results, do: raise("incomplete Showcase run")
  end

  # Leave the actual tab at its full layout size. A small moving sibling
  # forces new ink even on otherwise static pages, without a BEAM edit loop.
  defp scene(state) do
    marker =
      el(
        [
          width(px(16)),
          height(px(8)),
          Background.color(:blue),
          Animation.animate(
            [[Transform.move_x(0)], [Transform.move_x(960)]],
            1000,
            :linear,
            :loop
          )
        ],
        none()
      )

    el([width(fill()), height(fill()), Nearby.in_front(marker)], EmergeDemo.render(state))
  end

  defp select(app, name, event, page) do
    current = Solve.Lookup.solve(app, name)

    if current.current != page do
      {pid, msg} = Solve.Lookup.event(current, event, page)
      send(pid, msg)

      receive do
        %Solve.Message{
          payload: %Solve.Update{controller_name: ^name, exposed_state: %{current: ^page}}
        } = change ->
          Solve.Lookup.handle_message(change)
      after
        5_000 -> raise "no Solve update for #{page}"
      end
    end
  end

  # A continuously animating producer can issue a lease just before stop.
  defp drain(%Task{ref: ref} = task) do
    receive do
      {:emerge_skia_frame, frame} ->
        :ok = VideoInterop.release(frame)
        drain(task)

      {^ref, result} ->
        Process.demonitor(ref, [:flush])
        result
    after
      10_000 -> raise "PRIME shutdown timed out"
    end
  end

  defp receive_frame(page) do
    receive do
      {:emerge_skia_frame, %VideoInterop.Frame{} = frame} ->
        now = System.monotonic_time(:nanosecond)
        :ok = VideoInterop.release(frame)
        @size = {frame.coded_width, frame.coded_height}
        now
    after
      10_000 -> raise "no PRIME frame for #{page}"
    end
  end

  defp report(page, start, times, stats) do
    {intervals, last} = Enum.map_reduce(times, start, fn t, prev -> {(t - prev) / 1.0e6, t} end)
    n = length(intervals)
    sorted = Enum.sort(intervals)
    pct = fn p -> Enum.at(sorted, ceil(n * p) - 1) end
    gpu = stats.gpu.render_elapsed

    row = [
      page,
      n * 1.0e9 / (last - start),
      pct.(0.5),
      pct.(0.95),
      Enum.count(intervals, &(&1 > 1000 / @goal)),
      stats.timings.render_draw.avg_ms,
      if(gpu.count > 0, do: gpu.avg_ms, else: "NA"),
      gpu.count,
      stats.gpu.pending_samples
    ]

    IO.puts(
      Enum.map_join(row, ",", fn
        x when is_float(x) -> Float.to_string(Float.round(x, 3))
        x -> to_string(x)
      end)
    )
  end
end

ShowcaseFrames.run()
