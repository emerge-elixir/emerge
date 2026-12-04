# Sizing experiment on trusted, full v10 fixture files. Not a production codec.
# elixir bench/attribute_table_wire.exs path/to/full.emrg ...
defmodule AttributeTableWire do
  def check(path) do
    original = File.read!(path)
    <<"EMRG", 10, 0::64, root::64, nodes::32, body::binary>> = original
    {count, defs, records} = collect(nodes, body, %{}, [], [])

    wire =
      IO.iodata_to_binary([
        <<"EMRG", 11, 0::64, root::64, nodes::32, count::32>>,
        defs,
        records
      ])

    <<"EMRG", 11, 0::64, ^root::64, ^nodes::32, ^count::32, rest::binary>> = wire
    {lookup, records} = read_defs(count, rest, %{})

    ^original =
      IO.iodata_to_binary([
        <<"EMRG", 10, 0::64, root::64, nodes::32>>,
        expand(nodes, records, lookup, [])
      ])

    IO.inspect(%{definitions: count, v10: byte_size(original), table_first: byte_size(wire)},
      label: path
    )
  end

  defp collect(0, <<>>, seen, defs, records),
    do: {map_size(seen), Enum.reverse(defs), Enum.reverse(records)}

  defp collect(
         n,
         <<id::64, kind, 3, len::32, raw::binary-size(len), rest::binary>>,
         seen,
         defs,
         records
       ) do
    {edges, rest} = edges(rest)
    key = {kind, raw}

    {index, seen, defs} =
      case seen do
        %{^key => i} ->
          {i, seen, defs}

        _ ->
          i = map_size(seen)
          {i, Map.put(seen, key, i), [[<<kind, len::32>>, raw] | defs]}
      end

    collect(n - 1, rest, seen, defs, [[<<id::64, kind, 3, index::32>>, edges] | records])
  end

  defp edges(
         <<c::16, kids::binary-size(c * 8), m::16, mounts::binary-size(m * 9), rest::binary>>
       ),
       do: {[<<c::16>>, kids, <<m::16>>, mounts], rest}

  defp read_defs(0, rest, lookup), do: {lookup, rest}

  defp read_defs(n, <<kind, len::32, raw::binary-size(len), rest::binary>>, lookup),
    do: read_defs(n - 1, rest, Map.put(lookup, map_size(lookup), {kind, raw}))

  defp expand(0, <<>>, _, acc), do: Enum.reverse(acc)

  defp expand(n, <<id::64, kind, 3, index::32, rest::binary>>, lookup, acc) do
    {^kind, raw} = Map.fetch!(lookup, index)
    {edges, rest} = edges(rest)
    expand(n - 1, rest, lookup, [[<<id::64, kind, 3, byte_size(raw)::32>>, raw, edges] | acc])
  end
end

Enum.each(System.argv(), &AttributeTableWire.check/1)
