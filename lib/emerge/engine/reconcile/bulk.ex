defmodule Emerge.Engine.Reconcile.Bulk do
  @moduledoc false
  alias Emerge.Engine.{EventRegistry, Reconcile.Labels}

  # This is an index-construction policy, not a match or reuse decision. Even
  # a bad prediction must return the same fully counted, immutable snapshot.
  def threshold(:import, _, _), do: nil
  def threshold(_, next, old), do: next + threshold_size(old)

  defp threshold_size(old), do: max(512, div(map_size(old.nodes), 8))

  # If we already visited a large surviving prefix (e.g. append to a keyed
  # list), keep patching its indexes. Counting all seen keys, even new ones,
  # is a conservative O(1) policy signal; it is never used to assign an ID.
  def activate(ctx) do
    if MapSet.size(ctx.claims) + map_size(ctx.seen_keys) <= 2 * threshold_size(ctx.old) do
      %{ctx | bulk_sites: [], updated_nodes: []}
    else
      ctx
    end
  end

  def finish(ctx, root, displaced) do
    i = ctx.index

    {pairs, own, branch, ancestry, media} =
      collect(root, i.ancestry.by_token, {[], [], [], [], %{}})

    nodes = Map.new(pairs)

    routes =
      if displaced == [], do: ctx.routes, else: drop_routes(ctx.old.nodes, nodes, ctx.routes)

    {%{
       i
       | nodes: nodes,
         own: Labels.recount(i.own, own),
         branch: Labels.recount(i.branch, branch),
         ancestry: Labels.recount(i.ancestry, ancestry, ctx.bulk_sites),
         media: media
     }, routes}
  end

  # Walk the *settled* VNodes, not the authored declaration. Forward targets,
  # moves and unchanged children have already gone through ordinary matching.
  defp collect(n, indexed_sites, {pairs, own, branch, ancestry, media}) do
    <<b::32, a::32>> = n.stamp

    media =
      case n.native do
        {:media, _, digest, _} -> Map.update(media, digest, 1, &(&1 + 1))
        _ -> media
      end

    # Root token 0 has no entry. Newly issued unique sites are already in
    # bulk_sites with one reference; all other sites are counted here.
    ancestry = if is_map_key(indexed_sites, a), do: [a | ancestry], else: ancestry
    acc = {[{n.id, n} | pairs], [n.own, n.inherited | own], [b | branch], ancestry, media}
    acc = Enum.reduce(n.children, acc, &collect(&1, indexed_sites, &2))
    Enum.reduce(n.nearby, acc, fn {_, c}, acc -> collect(c, indexed_sites, acc) end)
  end

  defp drop_routes(old, nodes, routes) do
    Enum.reduce(old, routes, fn {id, node}, acc ->
      if map_size(node.events) != 0 and not is_map_key(nodes, id),
        do: EventRegistry.delete_node(acc, id),
        else: acc
    end)
  end
end
