defmodule EmergeSkia.InputBoundariesTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp tap(r, type, x, excursion) do
    for {phase, y} <- [down: 30, move: excursion, move: 30, up: 30] do
      :ok = Headless.contact(r, type, phase, x, y)
    end
  end

  test "returning after slop keeps only a mouse click without a pan target" do
    port = fn id, h ->
      column(
        [
          width(px(40)),
          height(px(50)),
          scrollbar_y(),
          Scroll.config(thumb: :never),
          Event.on_scroll({:port, id})
        ],
        [
          el([width(fill()), height(px(h)), Event.on_click(id)], none())
        ]
      )
    end

    {_, r} =
      Headless.mount({120, 50}, fn ->
        row([], [
          el([width(px(40)), height(px(50)), Event.on_click(:plain)], none()),
          port.(:fits, 50),
          port.(:long, 150)
        ])
      end)

    Headless.pixels()
    tap(r, :touch, 10, 26)
    assert_receive {:application, {:plain, %{x: 10.0, y: 30.0}}}
    tap(r, :touch, 10, 10)
    tap(r, :mouse, 90, 10)
    assert_receive {:application, {:port, :long, %{y: y}}} when y > 0
    tap(r, :mouse, 50, 10)
    assert_receive {:application, {:fits, %{x: 10.0, y: 30.0}}}
    refute_received {:application, {:plain, _}}
    refute_received {:application, {:long, _}}
    refute_received {:application, {:port, :fits, _}}
    tap(r, :mouse, 10, 10)
    assert_receive {:application, {:plain, %{x: 10.0, y: 30.0}}}
  end

  defp field(id, auto) do
    attrs = [
      key(id),
      width(fill()),
      height(px(24)),
      Font.size(14),
      Event.on_focus({:focus, id}),
      Event.on_change(id)
    ]

    Input.text(if(auto, do: [focus_on_mount() | attrs], else: attrs), "éb")
  end

  defp fields(phase) do
    last = if phase == :mount, do: :new, else: :third

    column(
      [
        width(fill()),
        height(fill()),
        Background.color(if phase == :edit, do: :blue, else: :white)
      ],
      [field(:first, true), field(:second, true), field(last, phase != :initial)]
    )
  end

  defp check_start(r, id) do
    for k <- [:home, :backspace], do: :ok = EmergeSkia.send_input(r, {:key, {k, :press, []}})
    :ok = EmergeSkia.send_input(r, {:text_commit, {"X", []}})
    assert_receive {:application, {^id, "Xéb"}}
    refute_received {:application, {^id, _}}
  end

  test "first autofocus wins a tie, an attribute edit cannot steal it, a later mount can" do
    {pid, r} = Headless.mount({128, 72}, fn -> fields(:initial) end)
    Headless.pixels()
    assert_receive {:application, {:focus, :first}}
    send(pid, {:scene, fn -> fields(:edit) end})
    Headless.pixels_matching(&match?(<<0, 0, 255, 255, _::binary>>, &1))
    check_start(r, :first)
    refute_received {:application, {:focus, _}}
    send(pid, {:scene, fn -> fields(:mount) end})
    assert_receive {:application, {:focus, :new}}
    check_start(r, :new)
  end

  if System.get_env("EMERGE_TEST_STAGES") == "headless" do
    defp gate(r, s, hold), do: assert(:ok == EmergeSkia.Native.renderer_stage_nif(r, s, hold))

    test "rejected autofocus handoff leaves the installed editor and return click live" do
      {pid, r} =
        Headless.mount({128, 72}, fn ->
          column([width(fill())], [
            field(:old, true),
            el([key(:card), width(fill()), height(px(48)), Event.on_click(:card)], none())
          ])
        end)

      Headless.pixels()
      assert_receive {:application, {:focus, :old}}
      gate(r, :opportunity, true)
      send(pid, {:scene, fn -> fields(:initial) end})
      assert_receive {:emerge_stage, :ready, _, 2}, 2000
      gate(r, :claimed, true)
      gate(r, :opportunity, false)
      assert_receive {:emerge_stage, :claimed, claim, 2}, 2000
      gate(r, :opportunity, true)
      gate(r, :reject, true)
      gate(r, :claimed, false)
      assert_receive {:emerge_stage, :reject, ^claim, 2}, 2000
      check_start(r, :old)
      tap(r, :mouse, 10, 46)
      assert_receive {:application, {:card, %{x: 10.0, y: 6.0}}}
      refute_received {:application, {:focus, _}}
      gate(r, :opportunity, false)
      assert_receive {:emerge_stage, :installed, _, 2}, 2000
      assert_receive {:application, {:focus, :first}}
      check_start(r, :first)
    end
  end
end
