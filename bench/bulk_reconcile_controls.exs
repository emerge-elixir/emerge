# MIX_ENV=test mix run --no-start bench/bulk_reconcile_controls.exs
# Complete routed update (including encode); do not compare this column to isolated reconcile time.
defmodule BulkControl do
  use Emerge.UI
  alias Emerge.Engine.DiffState

  defp trees(n) do
    rows = Enum.to_list(1..n)

    t = fn order, msg, labels ->
      column(
        [],
        for k <- order do
          label = if k in labels, do: "changed #{k}", else: "label #{k}"
          el([key(k), Event.on_click(if(k == n, do: msg, else: k))], text(label))
        end
      )
    end

    all = t.(rows, n, [])

    [
      noop: all,
      label: t.(rows, n, [n]),
      callback: t.(rows, :changed, [n]),
      sparse: t.(rows, :changed, [n, 3, 1]),
      reverse: t.(Enum.reverse(rows), n, []),
      mixed: t.([n + 1 | tl(rows)], n, []),
      append: t.(rows ++ Enum.to_list((n + 1)..(n + div(n, 2))), n, []),
      reset: all
    ]
  end

  def run(n) do
    history = trees(n)
    initial = DiffState.new(Keyword.fetch!(history, :noop))

    for _i <- 1..8, reduce: initial do
      state ->
        Enum.reduce(history, state, fn {name, tree}, prior -> step(prior, tree, n, name) end)
    end
  end

  defp step(s, t, n, name) do
    {us, {bytes, next, _}} = :timer.tc(fn -> DiffState.diff_and_encode_routed(s, t) end)
    IO.puts("ctrl #{n} #{name} #{us} #{:erlang.crc32(bytes)}")
    next
  end
end

Enum.each([16, 128, 256, 1024, 5000], &BulkControl.run/1)
