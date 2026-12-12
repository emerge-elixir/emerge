defmodule Emerge.Engine.SharedAttributesTest do
  use ExUnit.Case, async: true
  alias Emerge.Engine.{DiffState, Patch}
  use Emerge.UI

  test "plain content encodes exactly like a filtered declaration, regardless of runtime hash" do
    alias Emerge.Engine.AttrCodec

    for text <- ["", "hello", "駅 – 🚉"] do
      raw = AttrCodec.encode_attrs(%{content: text, __layer: 3})
      assert AttrCodec.encode_attrs(%{content: text}) == raw
      assert AttrCodec.encode_attrs(%{content: text, __attrs_hash: 0}) == raw
      refute AttrCodec.encode_attrs(%{content: text, __attrs_hash: 0, font_size: 11}) == raw
    end
  end

  test "indexes are local to emitted records; callback identities are not interned" do
    view = fn keys ->
      column([], Enum.map(keys, &row([key(&1), Event.on_click({:note, &1})], [])))
    end

    {wire, state, assigned} = DiffState.diff_and_encode(DiffState.new(), view.([:a, :b]))
    assert <<"EMRG", 11, 0::64, 1::64, 3::32, 2::32, _::binary>> = wire
    op = Patch.patch(0, Patch.full(assigned))
    assert Patch.encode(op) == wire
    assert {:ok, ^wire} = EmergeSkia.Native.tree_roundtrip(wire)

    for {id, label} <- [{2, :a}, {3, :b}] do
      assert :ok == DiffState.dispatch_click(state, <<id::64>>)
      assert_receive {:note, ^label}
    end

    {order, _, _} = DiffState.diff_and_encode(state, view.([:b, :a]))
    assert <<"EMRG", 11, 1::64, 1::64, 1::32, 0::32, _::binary>> = order
  end

  test "only the current header is accepted, even for an empty tree" do
    assert <<"EMRG", 11, rest::binary>> = Patch.encode(Patch.patch(0, nil))

    for version <- [10, 12] do
      bad = <<"EMRG", version, rest::binary>>
      assert_raise ArgumentError, fn -> Patch.decode(bad) end
      assert {:error, "expected EMRG version 11"} = EmergeSkia.Native.tree_roundtrip(bad)
    end
  end

  test "a reference cannot claim a different kind, or name an absent definition" do
    for {kind, index} <- [{1, 0}, {4, 1}] do
      bytes =
        <<"EMRG", 11, 0::64, 1::64, 1::32, 1::32, 4, 2::32, 0::16, 1::64, kind, 3, index::32,
          0::32>>

      assert_raise ArgumentError, ~r/attribute table reference/, fn -> Patch.decode(bytes) end
      assert {:error, _} = EmergeSkia.Native.tree_roundtrip(bytes)
    end
  end

  test "a shared inline image has one payload, including through detached native export" do
    png = File.read!(Application.app_dir(:emerge, "priv/test_assets/alpha_grid.png"))
    image = fn id -> {:node, id, :image, %{image_src: {:bytes, png}}, []} end
    body = {:node, 1, :row, %{}, [child: image.(2), child: image.(3)]}
    wire = Patch.encode(Patch.patch(0, body))
    assert <<"EMRG", 11, 0::64, 1::64, 3::32, 2::32, _::binary>> = wire
    assert length(:binary.matches(wire, png)) == 1
    assert [{:patch, 0, ^body}] = Patch.decode(wire)
    assert {:ok, ^wire} = EmergeSkia.Native.tree_roundtrip(wire)
  end
end
