defmodule Emerge.Runtime.Viewport.SubmitRoutesTest do
  use ExUnit.Case, async: true
  alias Emerge.Runtime.Viewport
  alias Emerge.Runtime.Viewport.State

  def wrap_payload(message, payload, kind), do: {:wrapped, self(), message, payload, kind}

  test "a tagged key selects the binding in its installed epoch; change still wraps a binary" do
    id = Emerge.Engine.NodeId.encode(17)
    kinds = [:key_down, :key_up, :key_press]
    renderer = make_ref()
    parent = self()

    routes = fn epoch ->
      sink = spawn_link(fn -> forward(parent) end)

      keys =
        Map.new(kinds, fn kind ->
          route = Emerge.UI.Event.key_route_id(kind, :enter, [], :exact)
          {{kind, route}, {sink, {epoch, kind}}}
        end)

      {sink, %{id => Map.put(keys, :change, {sink, :edited})}}
    end

    {old, a} = routes.(4)
    {new, b} = routes.(5)

    rt = %State{
      module: __MODULE__,
      renderer_generation: renderer,
      diff_state: %{event_registry: b}
    }

    rt = rt |> State.register(4, a) |> State.register(5, b)

    emit = fn runtime, epoch, kind, value ->
      message = {:emerge_skia_routed, epoch, {id, kind, value}}
      Viewport.handle_info({:emerge_viewport_renderer, renderer, message}, %{__emerge__: runtime})
    end

    for {pid, epoch} <- [{old, 4}, {new, 5}] do
      for kind <- kinds do
        route = Emerge.UI.Event.key_route_id(kind, :enter, [], :exact)
        emit.(rt, epoch, kind, route)
        assert_receive {^pid, {^epoch, ^kind}}
        emit.(State.retire(rt, epoch), epoch, kind, route)
        emit.(rt, 99, kind, route)
      end

      emit.(rt, epoch, :change, "hello")
      assert_receive {^pid, {:wrapped, ^parent, :edited, "hello", :change}}
      send(pid, :finish)
      assert_receive {^pid, :done}
      refute_received {^pid, _}
    end
  end

  defp forward(parent) do
    receive do
      :finish ->
        send(parent, {self(), :done})

      message ->
        send(parent, {self(), message})
        forward(parent)
    end
  end

  test "speculative, ready and installed callbacks can name the same ID without aliasing" do
    state = %State{module: __MODULE__}
    a = State.register(state, 10, %{1 => :a, 2 => :old})
    b = State.register(a, 11, %{1 => :b})
    c = State.register(b, 12, %{1 => :c})
    assert c.route_epochs[10][2] == :old
    assert c.route_epochs[11][1] == :b
    assert c.route_epochs[12][1] == :c
    # Whether B never started, lost at submission, or failed its handoff,
    # retiring B cannot change the routes of the installed or pending image.
    after_b = State.retire(c, 11)
    assert after_b.route_epochs == %{10 => %{1 => :a, 2 => :old}, 12 => %{1 => :c}}
    refute Map.has_key?(State.retire(after_b, 10).route_epochs, 10)
  end
end
