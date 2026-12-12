# Linux. One upload per fresh VM; compile the NIF before taking measurements.
# See plans/checkpoints/performance/clickable-rows-memory.md.
defmodule ClickableRowsMemory do
  use Emerge.UI
  alias Emerge.Config
  alias Emerge.Engine.{Patch, Reconcile}

  def run(count) when count in [256, 20_000] do
    {:ok, renderer} =
      EmergeSkia.start(%Config{
        output: %Config.Headless{target: self(), size: {320, 176}},
        renderer: [api: :raster, tree_headroom_percent: 80],
        assets: [otp_app: :emerge]
      })

    try do
      {idle_rss, _} = sample("renderer started")

      {result, {_, peak}} =
        case System.get_env("ROWS_PROFILE", "upload") do
          "upload" ->
            tree = fixture(count)
            sample("tree built")
            {submit(renderer, tree), sample("after submission")}

          "retained" ->
            profile_retained(renderer, count)

          "stages" ->
            profile_stages(renderer, count)

          "wire" when count == 20_000 ->
            bytes = File.read!(System.fetch_env!("WIRE_PATH"))
            sample("wire ready")
            {profile_submission(renderer, bytes), sample("after submission")}
        end

      if System.get_env("ROWS_EXPECT") == "frame" and result != "frame",
        do: raise("expected frame: #{result}")

      IO.puts("#{count} rows: #{result}; peak above started RSS: #{mib(peak - idle_rss)} MiB")
    after
      EmergeSkia.stop(renderer)
    end
  end

  defp fixture(n) do
    column(
      [width(px(320)), height(px(176)), scrollbar_y()],
      for i <- 1..n do
        row([key(i), width(px(320)), height(px(32)), Event.on_click({:note, i})], [
          text("Note #{i}"),
          text("label")
        ])
      end
    )
  end

  # Emit the normal v11 full upload and reconciled edit/restore patches for
  # the native heap gate. Producer allocations aren't native update costs.
  def content_edit_wires(n, path) when n in [256, 20_000] do
    alias Emerge.Engine.DiffState
    tree = fixture(n)
    {full, state, _} = DiffState.diff_and_encode(DiffState.new(), tree)
    changes = %{1 => "first", 3 => "third", n => "final"}

    rows =
      for row <- tree.children do
        case changes[row.key] do
          nil ->
            row

          label ->
            [note, right] = row.children
            %{row | children: [note, %{right | attrs: Map.put(right.attrs, :content, label)}]}
        end
      end

    {edit, next, _} = DiffState.diff_and_encode(state, %{tree | children: rows})
    true = :erts_debug.same(state.event_registry, next.event_registry)
    File.write!(path, full)
    File.write!(path <> ".edit", edit)
    {restore, _, _} = DiffState.diff_and_encode(next, tree)
    File.write!(path <> ".restore", restore)
  end

  defp submit(renderer, tree) do
    EmergeSkia.upload_tree(renderer, tree)
    await_frame()
  rescue
    e in RuntimeError ->
      if e.message == "renderer_upload failed: live transaction exceeds storage limit" do
        e.message
      else
        reraise e, __STACKTRACE__
      end
  end

  defp await_frame do
    receive do
      {:emerge_skia_frame, %VideoInterop.Frame{coded_width: 320, coded_height: 176}} -> "frame"
    after
      3_000 -> raise "accepted upload but no frame received"
    end
  end

  # Sample RSS with the public result still live but the temporary producer
  # terms eligible for collection. The term walk is AFTER the RSS samples.
  defp profile_retained(renderer, count) do
    {state, assigned} = retained = EmergeSkia.upload_tree(renderer, fixture(count))
    frame = await_frame()
    {_, frame_peak} = sample("frame with accepted state")
    :erlang.garbage_collect(self())
    {rss, gc_peak} = sample("after caller GC, before shutdown")
    bytes = shared_bytes(retained)

    if System.get_env("ROWS_LISTENER_LEDGER") do
      # These are accepted callback addresses. Include the reachable registry
      # exactly once, not the DiffState or the candidate on/off difference.
      registry = state.event_registry
      bindings = Enum.map(assigned.children, &Map.fetch!(&1.attrs, :on_click))
      # Subtract the diagnostic pair (3 words) and fresh list spine. Any
      # callback tuple shared with the registry is still counted only once.
      extra =
        shared_bytes({registry, bindings}) - shared_bytes(registry) -
          (3 + 2 * length(bindings)) * :erlang.system_info(:wordsize)

      IO.puts("listener_assigned extra=#{extra}")
      IO.puts("listener_registry routes=#{map_size(registry)} bytes=#{shared_bytes(registry)}")

      if System.get_env("ROWS_LISTENER_HANDOFF") do
        # The rule fits the window bank. Then exceed the per-row compiler
        # glyph extent without changing keys, callbacks, viewport or quotas.
        [row | rest] = assigned.children
        {attr, value} = Font.underline()
        ruled = %{row | attrs: Map.put(row.attrs, attr, value)}
        [label | more] = ruled.children
        longer = %{label | attrs: Map.put(label.attrs, :content, String.duplicate("x", 64))}
        grown = %{ruled | children: [longer | more]}

        Enum.reduce([ruled, grown], state, fn first, prev ->
          {next, _} =
            EmergeSkia.patch_tree(renderer, prev, %{assigned | children: [first | rest]})

          {session, rev} = prev.accepted
          true = next.accepted == {session, rev + 1}
          "frame" = await_frame()
          true = next.route_epoch == prev.route_epoch
          true = :erts_debug.same(registry, next.event_registry)
          next
        end)

        IO.puts("listener_handoff_frames shared_registry=true")
      end
    end

    IO.inspect({map_size(state.event_registry), bytes},
      label: "retained routes, shared term bytes"
    )

    {frame, {rss, Kernel.max(frame_peak, gc_peak)}}
  end

  # Diagnostic arms only. Same first-mount :assigned reconciliation, encoder and
  # native submission as TreeRenderer.upload/3, with process-wide checkpoints.
  defp profile_stages(renderer, count) do
    tree = fixture(count)
    sample("tree built")
    {root, ops, assigned, registry, _} = Reconcile.update(nil, tree, 1, %{}, :assigned)
    sample("reconciled")
    bytes = Patch.encode(ops)
    sample("encoded")
    result = profile_submission(renderer, bytes)
    final = sample("after submission")
    # Like the public path, keep the candidate outputs live across submission.
    IO.inspect({root.id, assigned.id, map_size(registry), byte_size(bytes)},
      label: "root, assigned ID, routes, wire bytes"
    )

    if path = System.get_env("WIRE_PATH"), do: File.write!(path, bytes)
    {result, final}
  end

  defp profile_submission(renderer, bytes) do
    # Select the expected boundary explicitly. Never count acceptance alone
    # as frame delivery, or a different refusal as the storage-limit control.
    result = EmergeSkia.Native.submit_revision(renderer, nil, bytes, false, nil)

    case System.get_env("ROWS_EXPECT", "frame") do
      "refusal" ->
        {:error, reason = "live transaction exceeds storage limit"} = result
        reason

      "frame" ->
        {:ok, {_, 1}} = result
        sample("native accepted")
        await_frame()
    end
  end

  defp shared_bytes(term), do: :erts_debug.size_shared(term) * :erlang.system_info(:wordsize)

  # One fresh renderer: first-frame floor, then the actual pre-install
  # handoff (not a sum of the two post-install frame measurements).
  def check_listener_budget do
    {log, status} =
      System.cmd("mix", ["run", "--no-compile", __ENV__.file],
        stderr_to_stdout: true,
        env: [
          {"ROWS_PROFILE", "retained"},
          {"ROWS_LISTENER_LEDGER", "1"},
          {"ROWS_LISTENER_HANDOFF", "1"},
          {"ROWS", "20000"},
          {"ROWS_EXPECT", "frame"}
        ]
      )

    IO.write(log)
    if status != 0, do: raise("public frame/retained-state probe failed")

    samples = fn re ->
      for fields <- Regex.scan(re, log, capture: :all_but_first),
          do: Enum.map(fields, &String.to_integer/1)
    end

    # Fail closed on missing/extra observations. Writer mounts/edit capacity
    # never shrinks in this session; the same number of records is reachable
    # on both sides. Count just ONE writer and ONE immutable directory.
    [[writer], [writer], [writer]] = samples.(~r/^listener_writer nodes=60001 bytes=(\d+)$/m)

    [[first_layout], [rule_layout], [grown_layout]] =
      samples.(~r/^listener_layout nodes=60001 bytes=(\d+)$/m)

    [[fitting, 0], [old, new]] = samples.(~r/^listener_handoff nodes=60001 old=(\d+) new=(\d+)$/m)
    true = new > 0
    [[registry]] = samples.(~r/^listener_registry routes=20000 bytes=(\d+)$/m)
    [[extra]] = samples.(~r/^listener_assigned extra=(\d+)$/m)
    [[]] = samples.(~r/^listener_handoff_frames shared_registry=true$/m)

    # Separate upper bound for these fields only. The cumulative bound even
    # allows all versioned records and blocks to survive both handoffs. Live
    # definition scratch is reserved once per draft, then freed by reset.
    [_, _, _] =
      drafts = samples.(~r/^listener_draft records=(\d+) blocks=(\d+) definitions=(\d+)$/m)

    versions = Enum.sum(for [r, b, _] <- drafts, do: r + b)
    definitions = Enum.max(for [_, _, d] <- drafts, do: d)

    IO.puts(
      "immutable input fields + block raw + staged definition flags <= #{versions + definitions} bytes (not additive to floor)"
    )

    first = first_layout + writer + registry + extra
    overlap = old + new + writer + registry
    fitting = fitting + writer + registry

    peak =
      Enum.max([
        first,
        fitting,
        overlap,
        writer + registry + Kernel.max(rule_layout, grown_layout)
      ])

    budget = 20 * 1024 * 1024
    IO.puts("first-frame listener backing >= #{first} bytes")

    IO.puts("underline handoff listener backing >= #{fitting} bytes; no replacement")

    IO.puts(
      "glyph growth handoff listener backing >= #{old} + #{new} + #{writer} + #{registry} = #{overlap} bytes"
    )

    if peak >= budget do
      raise "FAIL: combined peak listener lower bound exceeds or equals #{budget} bytes"
    else
      IO.puts("INCONCLUSIVE: a lower bound below #{budget} bytes cannot establish a pass")
      System.halt(2)
    end
  end

  # Compare reachable terms, not process RSS. Keep the scene identical apart
  # from :on_click. The registry shares values with VNodes; it isn't additive.
  def profile_listeners do
    tree = fixture(20_000)

    passive = %{
      tree
      | children:
          Enum.map(tree.children, fn row -> %{row | attrs: Map.delete(row.attrs, :on_click)} end)
    }

    for {label, scene} <- [passive: passive, clickable: tree] do
      {wire, state, _} = Emerge.Engine.encode_full(Emerge.Engine.diff_state_new(), scene)

      IO.inspect(
        %{
          rows: length(scene.children),
          routes: map_size(state.event_registry),
          candidate_heap_bytes: shared_bytes(state),
          registry_heap_bytes: shared_bytes(state.event_registry),
          wire_bytes: byte_size(wire)
        },
        label: Atom.to_string(label)
      )
    end
  end

  # Descriptor cardinalities, not a heap or renderer measurement. Reconcile
  # the public fixture so callback destinations are still available to compare.
  def profile_attributes(n) when n in [256, 20_000] do
    {root, _, _, _, _} = Reconcile.update(nil, fixture(n), 1, %{}, :binary)

    root.index.nodes
    |> Map.values()
    |> Enum.group_by(& &1.kind)
    |> Enum.sort_by(&elem(&1, 0))
    |> Enum.each(fn {kind, nodes} ->
      blocks = Enum.frequencies_by(nodes, & &1.native)
      count = fn f -> nodes |> Enum.frequencies_by(f) |> map_size() end

      IO.inspect(%{
        kind: kind,
        occurrences: length(nodes),
        authored_attrs: count.(& &1.attrs),
        own_tokens: count.(& &1.own),
        branch_tokens: count.(fn %{stamp: <<branch::32, _::32>>} -> branch end),
        native_blocks: map_size(blocks),
        raw_bytes: Enum.sum(for {raw, uses} <- blocks, do: byte_size(raw) * uses),
        unique_raw_bytes: Enum.sum(for {raw, _} <- blocks, do: byte_size(raw)),
        styles_without_content:
          count.(fn v -> Emerge.Engine.AttrCodec.encode_attrs(Map.delete(v.attrs, :content)) end)
      })
    end)
  end

  # Wire cost controls, not memory estimates. Sparse and all-unique edits
  # pay table framing; the repeated edit has the same occurrence records.
  def profile_attribute_patches(n) do
    leaf = fn id, label -> {:node, id, :text, %{content: label}, :same} end

    branch = fn label ->
      {:node, 1, :column, :same, for(i <- 1..n, do: {:child, leaf.(i + 1, label.(i))})}
    end

    for {name, target, body} <- [
          {:sparse, 2, leaf.(2, "edited")},
          {:all_unique, 1, branch.(&"Note #{&1}")},
          {:repeated, 1, branch.(fn _ -> "label" end)}
        ] do
      op = Patch.patch(target, body)
      wire = Patch.encode(op)
      <<"EMRG", 11, _::128, records::32, definitions::32, _::binary>> = wire

      IO.inspect(%{bytes: byte_size(wire), records: records, definitions: definitions},
        label: name
      )
    end
  end

  def profile_terms do
    # Keep term traversal (and its own scratch) out of the measured RSS runs.
    tree = fixture(20_000)
    {root, ops, assigned, registry, _} = Reconcile.update(nil, tree, 1, %{}, :assigned)
    i = root.index

    [
      input: tree,
      assigned: assigned,
      vnodes: %{root | index: nil},
      by_id: i.nodes,
      keys: i.keys,
      routes: registry,
      own: i.own,
      branch: i.branch,
      ancestry: i.ancestry,
      ops: ops
    ]
    |> Enum.reduce({[], 0}, fn {label, term}, {previous, words} ->
      terms = [term | previous]
      size = :erts_debug.size_shared(terms)
      bytes = (size - words) * :erlang.system_info(:wordsize)
      IO.puts("#{label}: #{bytes} additional BEAM heap bytes")
      {terms, size}
    end)

    :ok
  end

  defp sample(label) do
    status = File.read!("/proc/self/status")
    [_, rss] = Regex.run(~r/^VmRSS:\s+(\d+) kB$/m, status)
    [_, peak] = Regex.run(~r/^VmHWM:\s+(\d+) kB$/m, status)
    {rss, peak} = {String.to_integer(rss), String.to_integer(peak)}
    IO.puts("#{label}: VmRSS=#{mib(rss)} MiB, VmHWM=#{mib(peak)} MiB")
    if System.get_env("ROWS_ALLOCATOR") == "1", do: heap_sample()
    {rss, peak}
  end

  # A separate diagnostic run: do not sum allocator peaks that may have
  # occurred at different times. Report the single largest eheap block class.
  defp heap_sample do
    classes =
      for {:instance, id, types} <- :erlang.system_info({:allocator_sizes, :eheap_alloc}),
          {kind, fields} <- types,
          {:blocks, blocks} <- fields,
          {:eheap_alloc, sizes} <- blocks,
          {:size, now, _, max} <- sizes,
          do: {max, now, id, kind}

    {max, now, id, kind} = Enum.max(classes)
    {:memory, caller} = Process.info(self(), :memory)

    IO.puts(
      "caller=#{mib(caller / 1024)} MiB; eheap[#{id}].#{kind} blocks: " <>
        "now=#{mib(now / 1024)} MiB, lifetime max=#{mib(max / 1024)} MiB"
    )
  end

  defp mib(kib), do: Float.round(kib / 1024, 2)
end

case System.get_env("ROWS_PROFILE") do
  "content_edit_wires" ->
    ClickableRowsMemory.content_edit_wires(
      String.to_integer(System.get_env("ROWS", "20000")),
      System.fetch_env!("WIRE_PATH")
    )

  "attribute_patches" ->
    ClickableRowsMemory.profile_attribute_patches(
      String.to_integer(System.get_env("ROWS", "20000"))
    )

  "attributes" ->
    ClickableRowsMemory.profile_attributes(String.to_integer(System.get_env("ROWS", "20000")))

  "listener_budget" ->
    ClickableRowsMemory.check_listener_budget()

  "listeners" ->
    ClickableRowsMemory.profile_listeners()

  "terms" ->
    ClickableRowsMemory.profile_terms()

  _ ->
    ClickableRowsMemory.run(String.to_integer(System.get_env("ROWS", "20000")))
end
