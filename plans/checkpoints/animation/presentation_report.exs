# Read stderr from a presentation-probes raster Wayland run. Only count the
# moving revision; an idle frame or a withdrawal isn't a missed refresh.
defmodule PresentationReport do
  def run(path) do
    rows =
      File.stream!(path)
      |> Enum.filter(&String.starts_with?(&1, "PRESENT "))
      |> Enum.map(fn line ->
        ["PRESENT", tag | args] = String.split(line)
        {tag, Enum.map(args, &String.to_integer/1)}
      end)

    ids = for {"commit", [id, 1, 1, _ | _]} <- rows, into: MapSet.new(), do: id
    selected = Enum.filter(rows, fn {_, [id | _]} -> MapSet.member?(ids, id) end)

    shown =
      for {"shown", [id, sec, nsec, period, seq, flags]} <- selected,
          do: {id, sec * 1_000_000_000 + nsec, period, seq, flags}

    drops = for {"discarded", [id]} <- selected, do: id
    done = Enum.map(shown, &elem(&1, 0)) ++ drops
    true = MapSet.new(done) == ids and length(done) == MapSet.size(ids)
    synced = for {"output", [id, out]} <- selected, do: {id, out}
    [_output] = synced |> Enum.map(&elem(&1, 1)) |> Enum.uniq()
    true = MapSet.subset?(MapSet.new(shown, &elem(&1, 0)), MapSet.new(synced, &elem(&1, 0)))
    [period] = shown |> Enum.map(&elem(&1, 2)) |> Enum.uniq()
    true = length(shown) > 1

    gaps =
      shown
      |> Enum.chunk_every(2, 1, :discard)
      |> Enum.map(fn [{_, t, _, s, _}, {_, u, _, ss, _}] ->
        true = u > t
        {u - t, ss - s}
      end)

    exact =
      Enum.all?(shown, fn {_, _, _, seq, _} -> seq > 0 end) and
        Enum.all?(gaps, fn {_, d} -> d > 0 end)

    lost = if exact, do: Enum.sum(for {_, d} <- gaps, do: d - 1)
    ns = Enum.map(gaps, &elem(&1, 0))
    n = length(gaps)

    reference =
      if period > 0,
        do: period,
        else:
          if(exact, do: Enum.sum(ns) / (n + lost), else: raise("no output period or sequence"))

    long = Enum.count(ns, &(2 * &1 >= 3 * reference))

    IO.inspect(%{
      committed: MapSet.size(ids),
      buffer_sizes: for({"commit", [_, _, _, _, w, h]} <- selected, do: {w, h}) |> Enum.uniq(),
      presented: length(shown),
      discarded: length(drops),
      feedback_flags: Enum.map(shown, &elem(&1, 4)) |> Enum.uniq(),
      presentation_hz: n * 1.0e9 / Enum.sum(ns),
      reported_period_ns: period,
      sequence_hz: if(exact, do: (n + lost) * 1.0e9 / Enum.sum(ns), else: :unknown),
      skipped_refreshes: lost || :sequence_unavailable,
      skipped_percent: if(exact, do: 100 * lost / (lost + n), else: :unknown),
      gaps_at_least_1_5_periods: long,
      long_gap_percent: 100 * long / n,
      longest_gap_ms: Enum.max(ns) / 1.0e6
    })
  end
end

[path] = System.argv()
PresentationReport.run(path)
