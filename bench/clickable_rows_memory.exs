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

          "stages" when count == 20_000 ->
            profile_stages(renderer)

          "wire" when count == 20_000 ->
            bytes = File.read!(System.fetch_env!("WIRE_PATH"))
            sample("wire ready")
            {profile_submission(renderer, bytes), sample("after submission")}
        end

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
    {state, _assigned} = retained = EmergeSkia.upload_tree(renderer, fixture(count))
    frame = await_frame()
    {_, frame_peak} = sample("frame with accepted state")
    :erlang.garbage_collect(self())
    {rss, gc_peak} = sample("after caller GC, before shutdown")
    bytes = :erts_debug.size_shared(retained) * :erlang.system_info(:wordsize)

    IO.inspect({map_size(state.event_registry), bytes},
      label: "retained routes, shared term bytes"
    )

    {frame, {rss, Kernel.max(frame_peak, gc_peak)}}
  end

  # Diagnostic arms only. Same first-mount :assigned reconciliation, encoder and
  # native submission as TreeRenderer.upload/3, with process-wide checkpoints.
  defp profile_stages(renderer) do
    tree = fixture(20_000)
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

    case System.get_env("ROWS_EXPECT", "refusal") do
      "refusal" ->
        {:error, reason = "live transaction exceeds storage limit"} = result
        reason

      "frame" ->
        {:ok, {_, 1}} = result
        sample("native accepted")
        await_frame()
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
      heap_bytes = fn term -> :erts_debug.size_shared(term) * :erlang.system_info(:wordsize) end

      IO.inspect(
        %{
          rows: length(scene.children),
          routes: map_size(state.event_registry),
          candidate_heap_bytes: heap_bytes.(state),
          registry_heap_bytes: heap_bytes.(state.event_registry),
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
      v10 = Patch.encode(op, %{}, 10)
      v11 = Patch.encode(op, %{}, 11)
      true = Patch.decode(v10) == Patch.decode(v11)
      IO.inspect({byte_size(v10), byte_size(v11)}, label: "#{name} bytes {v10, v11}")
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
  "attribute_patches" ->
    ClickableRowsMemory.profile_attribute_patches(
      String.to_integer(System.get_env("ROWS", "20000"))
    )

  "attributes" ->
    ClickableRowsMemory.profile_attributes(String.to_integer(System.get_env("ROWS", "20000")))

  "listeners" ->
    ClickableRowsMemory.profile_listeners()

  "terms" ->
    ClickableRowsMemory.profile_terms()

  _ ->
    ClickableRowsMemory.run(String.to_integer(System.get_env("ROWS", "20000")))
end
