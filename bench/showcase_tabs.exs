# Run in the compiled sibling emerge_demo, not in Emerge. See plans/showcase-tab-diff.md.
# Default: time real Layout → Interaction clicks. The verified return to Layout is only a reset.
# TAB_BACKEND=wayland measures hardware OpenGL on a private seat; default is headless raster.
# TAB_FRAMES=0 isolates producer stages; TAB_WORKLOAD=survey restores the older headless control.
Mix.ensure_application!(:tools)
Code.require_file("support/showcase_wayland.exs", __DIR__)

defmodule ShowcaseTabs do
  alias Emerge.Engine.{EventRegistry, Patch, Reconcile}
  alias Emerge.Engine.Reconcile.Index
  alias EmergeDemo.{AppSelector, Showcase, Todo}

  def run do
    for app <- [Todo.App, Showcase.App, AppSelector.App], do: {:ok, _} = app.start_link([])
    select(AppSelector.App, :screens, :set_screen, :showcase)
    {:ok, state, config} = EmergeDemo.mount([])

    rounds = System.get_env("TAB_ROUNDS", "5") |> String.to_integer()
    true = rounds > 0

    mode = if System.get_env("TAB_FRAMES", "1") == "1", do: :frames, else: :stages
    switches = switches(mode, rounds, System.get_env("TAB_WORKLOAD", "interaction"))

    case {System.get_env("TAB_BACKEND", "headless"), mode} do
      {"wayland", :frames} ->
        ShowcaseWayland.run(state, config, switches)

      {"headless", _} ->
        config = %{
          config
          | renderer: %{config.renderer | api: :raster, unsupported_features: :warn_and_skip},
            output: %Emerge.Config.Headless{target: self(), size: {800, 600}}
        }

        if mode == :frames,
          do: frames(state, config, switches),
          else: stages(state, config, switches)

      _ ->
        raise ArgumentError, "use TAB_BACKEND=wayland for live clicks, headless for frames/stages"
    end
  end

  defp switches(mode, rounds, workload) do
    pages =
      case {workload, mode} do
        {"interaction", _} ->
          [:interaction, :layout]

        {"survey", :frames} ->
          [:text, :layout, :interaction, :layout]

        {"survey", :stages} ->
          [:text, :layout, :interaction, :interaction, :layout, :animation, :layout]

        _ ->
          raise ArgumentError, "TAB_WORKLOAD must be interaction or survey"
      end

    # Every cycle starts and ends on Layout. Install and verify nil-marked
    # resets normally, but don't include them in the samples.
    edges = Enum.zip([:layout | pages], pages)

    for round <- 1..rounds, {from, page} <- edges do
      {from, page, if(workload == "survey" or page == :interaction, do: round)}
    end
  end

  defp time(nil, fun), do: {nil, fun.()}
  defp time(_sample, fun), do: :timer.tc(fun)

  defp stages(state, config, switches) do
    {:ok, renderer} = EmergeSkia.start(config)

    try do
      true = EmergeSkia.Native.skips_features?(renderer)

      IO.puts(
        "producer source=#{Reconcile.__info__(:compile)[:source]} OTP=#{System.otp_release()} Elixir=#{System.version()}"
      )

      start = step(:empty, :layout, nil, state, renderer, nil)

      Enum.reduce(switches, start, fn {from, page, sample}, root ->
        if from != page, do: select(Showcase.App, :pages, :set_page, page)
        step(from, page, root, state, renderer, sample)
      end)
    after
      EmergeSkia.stop(renderer)
    end
  end

  defp select(app, name, event, page) do
    {pid, msg} = app |> Solve.Lookup.solve(name) |> Solve.Lookup.event(event, page)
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

  defp step(from, page, old, state, renderer, round) do
    idx = if old, do: old.index, else: %Index{}
    routes = %EventRegistry.Changes{registry: idx.routes}
    {build, tree} = time(round, fn -> EmergeDemo.render(state) end)

    {project, projected} =
      time(round, fn -> EmergeSkia.FeatureProjection.project(renderer, tree) end)

    update = fn -> Reconcile.update(old, projected, idx.next_id, routes, :binary, idx) end

    {reconcile, {root, ops, nil, changes, _next}} =
      if System.get_env("TAB_PROFILE") == "1" and round == 1 do
        profile(from, page, update)
      else
        time(round, update)
      end

    {encode, wire} = time(round, fn -> Patch.encode(ops, idx.media) end)
    true = Map.has_key?(root.index.keys, page)

    if from == page do
      <<>> = wire
      true = changes.edits == %{}
    else
      <<"EMRG", 11, _::binary>> = wire
    end

    if round do
      IO.puts(
        "tab round=#{round} from=#{from} to=#{page} build_us=#{build} project_us=#{project} reconcile_us=#{reconcile} encode_us=#{encode} nodes=#{map_size(root.index.nodes)} bytes=#{byte_size(wire)} route_edits=#{map_size(changes.edits)}"
      )

      if System.get_env("TAB_SHAPE") == "1", do: shape(from, page, idx, root.index, wire)
    end

    root
  end

  # Deliberately separate from timing sessions: scanning the result also changes the caller's heap.
  defp shape(from, page, old, idx, wire) do
    fresh = for {id, node} <- idx.nodes, not is_map_key(old.nodes, id), do: node
    attrs = MapSet.new(fresh, & &1.attrs)

    simple =
      Enum.count(fresh, fn node ->
        case Map.delete(node.attrs, :__attrs_hash) do
          a when map_size(a) == 0 -> true
          %{font_color: _} = a when map_size(a) == 1 -> true
          _ -> false
        end
      end)

    kept = map_size(idx.nodes) - length(fresh)

    {records, defs} =
      case wire do
        <<"EMRG", 11, _target::64, _root::64, records::32, defs::32, _::binary>> ->
          {records, defs}

        <<>> ->
          {0, 0}
      end

    # Candidate for a single styled text run, not proof of layout equivalence.
    wrapped_tokens =
      for %{kind: :paragraph, attrs: %{font: "monospace", font_size: 13}, children: cs} <- fresh,
          %{kind: :el, key: nil, nearby: [], attrs: style, children: [leaf]} <- cs,
          %{kind: :text, key: nil, nearby: [], children: [], attrs: text} <- [leaf],
          Map.keys(style) --
            [:font_color, :font_weight, :font_style, :font_underline, :__attrs_hash] == [],
          Map.keys(text) -- [:content, :__attrs_hash] == [],
          reduce: 0 do
        count -> count + 1
      end

    IO.puts(
      "shape from=#{from} to=#{page} kept=#{kept} fresh=#{length(fresh)} retired=#{map_size(old.nodes) - kept} fresh_attr_maps=#{MapSet.size(attrs)} empty_or_color_only=#{simple} wrapped_tokens=#{wrapped_tokens} records=#{records} definitions=#{defs} routes=#{map_size(idx.routes)}"
    )
  end

  defp frames(state, config, switches) do
    {:ok, viewport} = EmergeDemo.start_link(output: config.output, renderer: config.renderer)

    try do
      renderer = Emerge.renderer(viewport)
      tabs = tab_buttons(renderer, state, {800, 600})
      digest(:layout, await_active(tabs.layout))

      Enum.each(switches, fn {from, page, round} ->
        {{x, y}, _} = button = Map.fetch!(tabs, page)

        click = fn ->
          time(round, fn ->
            for edge <- [:press, :release] do
              :ok = EmergeSkia.send_input(renderer, {:pointer_button, {:left, edge, [], {x, y}}})
            end

            await_active(button)
          end)
        end

        {{us, pixels}, extra} =
          if round && System.get_env("TAB_PROFILE") == "1",
            do: profile_click(viewport, click),
            else: {click.(), ""}

        digest(page, pixels)

        if round,
          do: IO.puts("frame round=#{round} from=#{from} to=#{page} click_us=#{us}#{extra}")
      end)
    after
      GenServer.stop(viewport)
    end
  end

  def profile_click(viewport, click) do
    calls = [
      {EmergeDemo, :render, 1},
      {EmergeSkia.FeatureProjection, :project, 2},
      {Reconcile, :update, 6},
      {Patch, :encode, 2}
    ]

    {result, total, lines} = trace(:call_time, calls, viewport, click)
    # Exactly one call per stage on the actual viewport process, in this click.
    %{render: build, project: project, update: reconcile, encode: encode} =
      Map.new(lines, fn {_mod, {name, _arity}, 1, us, _, _} -> {name, us} end)

    {result,
     " producer_us=#{total} build_us=#{build} project_us=#{project} reconcile_us=#{reconcile} encode_us=#{encode}"}
  end

  def digest(page, pixels) do
    if System.get_env("TAB_DIGEST") == "1" do
      sha = Base.encode16(:crypto.hash(:sha256, pixels), case: :lower)
      IO.puts("pixels tab=#{page} sha256=#{sha}")
    end
  end

  # Locate the actual routed tab buttons once, outside measurement, using the same
  # initial declaration and size. Sample the flat active fill, not a glyph or hover color.
  def tab_buttons(renderer, state, {width, height}) do
    tree = EmergeSkia.FeatureProjection.project(renderer, EmergeDemo.render(state))

    {wire, initial} =
      Emerge.Engine.DiffState.diff_and_encode_binary(Emerge.Engine.diff_state_new(), tree)

    native = EmergeSkia.Native.tree_new()
    {:ok, _} = EmergeSkia.Native.tree_upload(native, wire)
    {:ok, boxes} = EmergeSkia.Native.tree_layout(native, width * 1.0, height * 1.0, 1.0)

    for {id, x, y, w, h} <- boxes,
        %{press: {_pid, {:solve_event, :set_page, page}}} <- [initial.event_registry[id]],
        into: %{} do
      cy = round(y + h / 2)
      {page, {{round(x + w / 2), cy}, {round(x + 6), cy}}}
    end
  end

  defp await_active({_, {x, y}}),
    do: await_active(4 * (y * 800 + x), System.monotonic_time(:millisecond) + 5_000)

  defp await_active(offset, deadline) do
    remaining = deadline - System.monotonic_time(:millisecond)
    if remaining <= 0, do: raise("active tab was not installed")

    receive do
      {:emerge_skia_frame, %{storage: %VideoInterop.Binary{data: pixels}}} ->
        # The raster can dither this fill by one channel level. Inactive and hover
        # fills (white and 248/249/252) remain outside this range.
        case binary_part(pixels, offset, 4) do
          <<r, g, b, 255>> when r in 237..239 and g in 242..244 and b >= 254 -> pixels
          _ -> await_active(offset, deadline)
        end
    after
      remaining -> raise "no active-tab frame"
    end
  end

  defp profile(from, page, update) do
    patterns =
      for mod <- [
            Reconcile,
            Reconcile.Bulk,
            Reconcile.Children,
            Reconcile.Labels,
            Emerge.Engine.AttrCodec,
            Emerge.Engine.AttrValidation,
            EventRegistry
          ],
          do: {mod, :_, :_}

    {result, total, lines} = trace(:call_memory, patterns, self(), update)
    IO.puts("profile from=#{from} to=#{page} attributed_words=#{total}")

    Enum.each(lines, fn {mod, {fun, arity}, calls, words, _, _} ->
      IO.puts("  #{inspect(mod)}.#{fun}/#{arity} calls=#{calls} words=#{words}")
    end)

    {:traced, result}
  end

  defp trace(type, patterns, pid, measured) do
    {:ok, profiler} = :tprof.start_link(%{type: type, session: :tabs})

    try do
      for {mod, fun, arity} <- patterns do
        Code.ensure_loaded!(mod)
        n = :tprof.set_pattern(profiler, mod, fun, arity)
        true = is_integer(n) and n > 0
      end

      1 = :tprof.enable_trace(profiler, pid, %{set_on_spawn: false})
      result = measured.()
      1 = :tprof.disable_trace(profiler, pid, %{set_on_spawn: false})

      %{all: {^type, total, lines}} =
        profiler |> :tprof.collect() |> :tprof.inspect(:total, {:measurement, :descending})

      {result, total, lines}
    after
      :tprof.stop(profiler)
    end
  end
end

ShowcaseTabs.run()
