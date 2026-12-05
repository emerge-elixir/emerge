# Disposable VM in the sibling demo, not a live application. See bulk-reconciliation.md.
alias Emerge.Engine.DiffState
alias Emerge.Engine.Reconcile
base = System.fetch_env!("BULK_BASE_EBIN")
new = System.fetch_env!("BULK_NEW_EBIN")
modules = [Reconcile, Reconcile.Labels, Emerge.Engine.AttrCodec]

load = fn dir ->
  for m <- modules do
    :code.purge(m)
    {:module, ^m} = :code.load_abs(String.to_charlist(Path.join(dir, Atom.to_string(m))))
  end
end

{:ok, state, _} = RetainedDemo.mount([])
trees = Map.new([:notes, :departures], &{&1, RetainedDemo.render(%{state | tab: &1})})

Enum.reduce(
  [:notes, :departures, :notes, :departures, :notes, nil, :departures],
  DiffState.new(),
  fn tab, s ->
    t = trees[tab]
    # Mix assigned, binary and routed histories, comparing *entire* states.
    fun =
      case tab do
        :departures -> &DiffState.diff_and_encode_routed/2
        nil -> &DiffState.diff_and_encode_binary/2
        :notes -> &DiffState.diff_and_encode/2
      end

    load.(base)
    expected = fun.(s, t)
    load.(new)
    actual = fun.(s, t)
    true = actual === expected
    IO.puts("exact #{inspect(tab)} #{byte_size(elem(actual, 0))}")
    elem(actual, 1)
  end
)
