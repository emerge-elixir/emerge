defmodule Emerge.Engine.Patch do
  @moduledoc """
  Diff and encode patch operations for Emerge.Engine.Element trees.
  """
  alias Emerge.Engine.{AttrCodec, Element, Reconcile}
  alias Emerge.Engine.Tree.Nearby

  @max_bytes 64 * 1024 * 1024
  @kinds ~w(row wrapped_row column el text none paragraph text_column image text_input video multiline slider wrapped_column)a
  @tags @kinds |> Enum.with_index(1) |> Map.new()
  @types Map.new(@tags, fn {kind, tag} -> {tag, kind} end)
  @type body ::
          nil
          | pos_integer()
          | {:node, pos_integer(), atom(), :same | map() | binary(), :same | [{atom(), body()}]}
  @type patch :: {:patch, non_neg_integer(), body()}
  @spec patch(non_neg_integer(), body()) :: patch()
  def patch(target, subtree), do: {:patch, target, subtree}
  @doc false
  def kind_tag!(kind), do: Map.fetch!(@tags, kind)

  def diff(%Element{} = old, %Element{} = new), do: Reconcile.diff_assigned(old, new)

  def full(%Element{} = n) do
    {:node, n.id, n.type, n.attrs, edges(n, &full/1)}
  end

  @doc false
  def edges(node, fun) do
    mounts = Enum.map(node.nearby, fn {tag, c} -> {tag, fun.(c)} end)
    List.foldr(node.children, mounts, fn c, tail -> [{:child, fun.(c)} | tail] end)
  end

  @spec encode(patch() | [patch()]) :: binary()
  def encode(patch, known \\ %{}), do: encode(patch, known, wire_version())

  # Older NIFs leave emrg_version/0 as the v10 stub. Encoding offline must
  # not require a loadable native library either.
  defp wire_version do
    if Code.ensure_loaded?(EmergeSkia.Native), do: EmergeSkia.Native.emrg_version(), else: 10
  end

  @doc false
  def encode([], _known, _version), do: <<>>
  def encode([op], known, version), do: encode(op, known, version)

  def encode({:patch, target, body}, known, version)
      when target in 0..0xFFFFFFFFFFFFFFFF and version in [10, 11] do
    table = if version == 11, do: {%{}, []}
    {records, count, _, table} = records(body, {[], 0, known, table})

    definitions =
      case table do
        nil -> []
        {index, blocks} -> [<<map_size(index)::32>>, Enum.reverse(blocks)]
      end

    wire = [
      <<"EMRG", version, target::64, id(body)::64, count::32>>,
      definitions,
      Enum.reverse(records)
    ]

    if IO.iodata_length(wire) > @max_bytes, do: raise(ArgumentError, "EMRG exceeds 64 MiB")
    IO.iodata_to_binary(wire)
  end

  defp id(nil), do: 0
  defp id({:node, id, _, _, _}), do: id(id)
  defp id(id) when id in 1..0xFFFFFFFFFFFFFFFF, do: id

  defp records({:node, id, kind, attrs, children}, {acc, n, known, table}) do
    tag = Map.fetch!(@tags, kind)
    {at, raw, known, table} = attribute(tag, attrs, known, table)

    {ch, order} =
      case children do
        :same -> {0, []}
        edges -> {2, encode_edges(edges)}
      end

    record = [<<id(id)::64, tag, at + ch>>, raw, order]
    acc = {[record | acc], n + 1, known, table}
    if ch == 0, do: acc, else: Enum.reduce(children, acc, fn {_, c}, acc -> records(c, acc) end)
  end

  defp records(_ref, acc), do: acc

  defp attribute(_, :same, known, table), do: {0, [], known, table}

  defp attribute(tag, {:own, token, native}, known, table),
    do: reference({tag, token}, tag, native, known, table)

  defp attribute(tag, attrs, known, table) when is_map(attrs),
    do: attribute(tag, AttrCodec.local(attrs, nil), known, table)

  defp attribute(tag, native, known, table),
    do: reference({tag, native}, tag, native, known, table)

  defp reference(_, _, native, known, nil) do
    {bytes, known} = field(native, known)
    {1, bytes, known, nil}
  end

  defp reference(key, tag, native, known, {index, defs} = table) do
    case index do
      %{^key => i} ->
        {1, <<i::32>>, known, table}

      _ ->
        i = map_size(index)
        {bytes, known} = field(native, known)
        {1, <<i::32>>, known, {Map.put(index, key, i), [[tag, bytes] | defs]}}
    end
  end

  defp field(raw, known) when is_binary(raw), do: {[<<byte_size(raw)::32>>, raw], known}

  defp field({:media, prefix, digest, bytes}, known) do
    if Map.has_key?(known, digest) do
      field(AttrCodec.reference(prefix, digest), known)
    else
      len = byte_size(prefix) + 37 + byte_size(bytes)

      {[<<len::32>>, prefix, <<3, digest::binary, byte_size(bytes)::32>>, bytes],
       Map.put(known, digest, true)}
    end
  end

  defp encode_edges(edges) do
    {ordinary, nearby} = Enum.split_while(edges, fn {tag, _} -> tag == :child end)

    [
      count(ordinary),
      Enum.map(ordinary, fn {_, c} -> <<id(c)::64>> end),
      count(nearby),
      Enum.map(nearby, fn {slot, c} -> <<Nearby.slot_tag(slot), id(c)::64>> end)
    ]
  end

  defp count(list) do
    case length(list) do
      n when n <= 65_535 -> <<n::16>>
      _ -> raise ArgumentError, "too many child edges"
    end
  end

  @spec decode(binary()) :: [patch()]
  def decode(<<>>), do: []

  def decode(<<"EMRG", version, target::64, root::64, count::32, rest::binary>>)
      when version in [10, 11] and count <= 1_000_000 and byte_size(rest) <= @max_bytes - 25 do
    {table, media, rest} =
      case {version, rest} do
        {10, _} -> {nil, %{}, rest}
        {11, <<n::32, bytes::binary>>} when n <= count -> read_table(bytes, n, [], %{})
        _ -> raise ArgumentError, "invalid attribute table"
      end

    {defs, media, <<>>} = read_records(rest, count, %{}, media, table)

    defs =
      if map_size(media) > 0 or target == 0 do
        Map.new(defs, fn
          {id, {kind, %{image_src: {:digest, key}} = attrs, edges}} ->
            src =
              Map.get(media, key) ||
                if(target == 0,
                  do: raise(ArgumentError, "undefined image source"),
                  else: {:digest, key}
                )

            {id, {kind, %{attrs | image_src: src}, edges}}

          entry ->
            entry
        end)
      else
        defs
      end

    {body, {remaining, _}} = expand(root, {defs, MapSet.new()})
    if map_size(remaining) != 0, do: raise(ArgumentError, "unreachable patch record")
    [patch(target, body)]
  end

  def decode(_), do: raise(ArgumentError, "expected EMRG version 10 or 11")

  defp read_table(bytes, 0, acc, media) do
    table = acc |> Enum.reverse() |> List.to_tuple()
    {{table, MapSet.new(), 0}, media, bytes}
  end

  defp read_table(<<tag, len::32, raw::binary-size(len), rest::binary>>, n, acc, media)
       when is_map_key(@types, tag) do
    attrs = AttrCodec.decode_attrs(raw)

    {media, expanded} =
      case attrs do
        %{image_src: {:bytes, data}} -> {remember_image(attrs, media), len - 4 - byte_size(data)}
        _ -> {media, len}
      end

    read_table(rest, n - 1, [{tag, attrs, expanded} | acc], media)
  end

  defp read_table(_, _, _, _), do: raise(ArgumentError, "invalid attribute definition")

  defp read_records(bytes, 0, defs, media, table) do
    if table do
      {entries, used, _} = table

      if MapSet.size(used) != tuple_size(entries),
        do: raise(ArgumentError, "unused attribute definition")
    end

    {defs, media, bytes}
  end

  defp read_records(<<id::64, tag, flags, bytes::binary>>, n, defs, media, table)
       when flags in 0..3 and id > 0 do
    if Map.has_key?(defs, id), do: raise(ArgumentError, "duplicate patch record")

    {attrs, bytes, table} =
      if flags in [1, 3], do: read_attribute(table, tag, bytes), else: {:same, bytes, table}

    {edges, bytes} = if flags >= 2, do: read_edges(bytes), else: {:same, bytes}
    media = if table, do: media, else: remember_image(attrs, media)

    read_records(
      bytes,
      n - 1,
      Map.put(defs, id, {Map.fetch!(@types, tag), attrs, edges}),
      media,
      table
    )
  end

  defp remember_image(%{image_src: {:bytes, data} = source}, media),
    do: Map.put(media, :crypto.hash(:sha256, data), source)

  defp remember_image(_, media), do: media

  defp read_attribute(nil, _, <<len::32, raw::binary-size(len), tail::binary>>),
    do: {AttrCodec.decode_attrs(raw), tail, nil}

  defp read_attribute({entries, used, size}, tag, <<i::32, tail::binary>>) do
    case i < tuple_size(entries) && elem(entries, i) do
      {^tag, attrs, len} when size + len <= @max_bytes ->
        {attrs, tail, {entries, MapSet.put(used, i), size + len}}

      _ ->
        raise ArgumentError, "invalid or oversized attribute table reference"
    end
  end

  defp read_edges(
         <<n::16, ordinary::binary-size(n * 8), m::16, nearby::binary-size(m * 9), rest::binary>>
       ) do
    mounts = for <<tag, id::64 <- nearby>>, do: {Nearby.slot_from_tag!(tag), id}

    {List.foldr(for(<<id::64 <- ordinary>>, do: id), mounts, fn id, acc ->
       [{:child, id} | acc]
     end), rest}
  end

  defp expand(0, state), do: {nil, state}

  defp expand(id, {defs, seen}) do
    if MapSet.member?(seen, id), do: raise(ArgumentError, "cycle or duplicate child")
    seen = MapSet.put(seen, id)

    case Map.pop(defs, id) do
      {nil, _} ->
        {id, {defs, seen}}

      {{kind, attrs, :same}, defs} ->
        {{:node, id, kind, attrs, :same}, {defs, seen}}

      {{kind, attrs, edges}, defs} ->
        {children, state} =
          Enum.map_reduce(edges, {defs, seen}, fn {tag, id}, state ->
            if id == 0, do: raise(ArgumentError, "zero child ID")
            {c, state} = expand(id, state)
            {{tag, c}, state}
          end)

        {{:node, id, kind, attrs, children}, state}
    end
  end
end
