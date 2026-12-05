defmodule Emerge.Engine.BulkReconciliationTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.Engine.{DiffState, EventRegistry, Patch, Reconcile}

  # Detached import of the assigned occurrences always maintains its indexes
  # incrementally. Compare *entire* published indexes, including labels that
  # no longer occur, rather than only testing that new labels can be looked up.
  defp verify(old, tree) do
    {bytes, assigned_state, assigned} = DiffState.diff_and_encode(old, tree)
    {^bytes, next, edits} = DiffState.diff_and_encode_routed(old, tree)

    {oracle, ops, nil, changes, next_id} =
      Reconcile.update(
        old.vdom,
        assigned,
        old.next_id,
        %EventRegistry.Changes{registry: old.event_registry},
        :import,
        old.index
      )

    assert next.vdom === oracle
    assert next.vdom === assigned_state.vdom
    assert next.next_id == next_id
    assert next.event_registry === changes.registry and edits === changes.edits
    assert bytes == Patch.encode(ops, old.index.media)
    {next, edits}
  end

  test "bulk replacement counts survivors, retires only absences and preserves subsequent sparse edits" do
    media = binary("shared bytes")

    view = fn tab, label ->
      keys = if tab == :a, do: 1..900, else: 890..1700

      children =
        for k <- keys,
            do: row([key(k), Event.on_click({tab, k})], [text("#{rem(k, 11)}"), image([], media)])

      # A claimed descendant of a displaced owner, now reached via new unkeyed
      # parents. The early scroll declaration must resolve against *final* keys.
      column([], [
        el([scroll_y(:target)], none()),
        el([], column([key(tab)], [column([], children)])),
        el([Nearby.above(text("tip"))], el([key(:target), Event.on_click(label)], text("target")))
      ])
    end

    {a, _} = verify(DiffState.new(), view.(:a, :first))
    {b, _} = verify(a, view.(:b, :second))
    assert b.index.keys[899] == a.index.keys[899]
    refute Map.has_key?(b.index.keys, 1)
    assert Map.has_key?(a.event_registry, <<a.index.keys[1]::64>>)
    {sparse, edits} = verify(b, view.(:b, :third))
    assert map_size(edits) == 1 and sparse.vdom.stamp == b.vdom.stamp
    {back, _} = verify(sparse, view.(:a, :first))
    assert back.index.keys[1] > b.index.keys[1700]
    {_, cleared, _} = DiffState.diff_and_encode_routed(back, nil)
    {again, _} = verify(cleared, view.(:a, :first))
    assert again.index.keys[899] > back.index.keys[899]
  end

  test "bulk additions keep untouched branches and an invalid later claim cannot publish partial indexes" do
    fixed = el([key(:fixed), Event.on_click(:kept)], text("same"))
    tree = fn keys -> column([], [fixed | Enum.map(keys, &el([key(&1)], text("#{&1}")))]) end
    {old, _} = verify(DiffState.new(), tree.([]))
    large = Enum.to_list(1..700)

    assert_raise ArgumentError, ~r/duplicate explicit key/, fn ->
      DiffState.diff_and_encode_routed(old, tree.(large ++ [:fixed]))
    end

    {new, edits} = verify(old, tree.(large))
    assert edits == %{} and new.event_registry === old.event_registry
    assert new.index.keys.fixed == old.index.keys.fixed
    {_, back, deleted} = DiffState.diff_and_encode_routed(new, tree.([]))
    assert back.index.ancestry.values == old.index.ancestry.values and deleted == %{}
  end
end
