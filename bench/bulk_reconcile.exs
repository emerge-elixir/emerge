# Run from the sibling demo, see plans/checkpoints/performance/bulk-reconciliation.md.
alias Emerge.Engine.{EventRegistry, Patch, Reconcile}
alias Emerge.Engine.Reconcile.Index

{:ok, state, _} = RetainedDemo.mount(preview: System.get_env("BULK_PREVIEW") == "1")
trees = Map.new([:notes, :departures], &{&1, RetainedDemo.render(%{state | tab: &1})})
history = [:notes, :departures, :notes, :departures, :notes]

Enum.reduce(history, {nil, %Index{}}, fn tab, {old, idx} ->
  tree = Map.fetch!(trees, tab)
  routes = %EventRegistry.Changes{registry: idx.routes}

  {us, {root, ops, nil, routes, _next}} =
    :timer.tc(fn -> Reconcile.update(old, tree, idx.next_id, routes, :binary, idx) end)

  {encode, bytes} = :timer.tc(fn -> Patch.encode(ops, idx.media, 11) end)
  sha = Base.encode16(:crypto.hash(:sha256, bytes), case: :lower)

  IO.puts(
    "bulk tab=#{tab} reconcile_us=#{us} encode_us=#{encode} nodes=#{map_size(root.index.nodes)} route_edits=#{map_size(routes.edits)} sha256=#{sha}"
  )

  {root, root.index}
end)
