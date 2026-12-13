defmodule EmergeSkia.LiveAnimationHoverTest do
  use ExUnit.Case, async: false
  alias Emerge.TestSupport.Headless
  alias EmergeSkia.TestSupport.AnimatedHitCase, as: Scene

  if System.get_env("EMERGE_TEST_STAGES") == "headless" do
    test "stationary hover is selected on the first installed frame that enters the target" do
      {:ok, r} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {180, 82}},
          renderer: [api: :raster],
          assets: [otp_app: :emerge]
        })

      on_exit(fn -> EmergeSkia.stop(r) end)
      :ok = EmergeSkia.Native.renderer_stage_nif(r, :opportunity, false)
      :ok = EmergeSkia.set_input_target(r, self())
      :ok = Headless.move(r, 130.5, 41.5)
      EmergeSkia.upload_tree(r, Scene.tree())
      # One presenter sends all four observations directly to this mailbox.
      # Read in order so a later enter cannot satisfy an earlier frame.
      assert {:frame, 0, <<70, 96, 148, 255>>} = observation()
      assert {:installed, serial} = observation()
      first_entry(serial)

      Headless.pixels_matching(fn pixels ->
        binary_part(pixels, (41 * 180 + 130) * 4, 4) == <<96, 132, 188, 255>>
      end)
    end

    defp observation do
      receive do
        {:emerge_skia_frame, %VideoInterop.Frame{storage: %VideoInterop.Binary{data: pixels}}} ->
          edge = :binary.at(pixels, (41 * 180 + 130) * 4 + 3)
          {:frame, edge, binary_part(pixels, (41 * 180 + 64) * 4, 4)}

        {:emerge_skia_event, {_, kind, point}} ->
          {kind, point}

        {:emerge_stage, stage, serial, 1} when stage in [:installed, :hover_selected] ->
          {stage, serial}
      after
        1500 -> flunk("missing presenter observation")
      end
    end

    defp first_entry(previous) do
      assert {:frame, alpha, <<70, 96, 148, 255>>} = observation()
      # The pick is at the pixel center, but AA coverage is quantized.
      case observation() do
        {:installed, serial} ->
          assert serial > previous
          assert alpha <= 136
          first_entry(serial)

        {:mouse_enter, %{x: x, y: 41.5}} ->
          assert x >= 118.5 and x <= 130.5
          assert alpha >= 120
          assert {:hover_selected, serial} = observation()
          assert serial > previous
          assert {:installed, ^serial} = observation()
      end
    end
  end

  # The first render tells us where the target really was, including nesting,
  # scrolling and transforms. Never lay out a second copy to locate the cursor.
  defp start_scene(size, initial, animated) do
    {pid, r} = Headless.mount(size, initial || animated, [:pointer_move])
    first = Headless.pixels()

    first =
      if initial do
        send(pid, {:scene, animated})
        Headless.pixels()
      else
        first
      end

    {width, _} = size
    {offset, _} = :binary.match(first, :binary.copy(<<70, 96, 148, 255>>, 8))
    origin = div(offset, 4)
    {dx, dy} = Scene.probe(:newly_occupied_outside_host)
    point = {trunc(rem(origin, width) + dx), trunc(div(origin, width) + dy)}
    {pid, r, point, width}
  end

  defp hover({_, r, {x, y}, width}, within \\ 1400) do
    :ok = Headless.move(r, x, y)
    assert_receive {:raw, {:pointer_move, _}}
    assert_receive {:application, {:target_enter, %{x: _, y: _}}}, within
    await_paint(width, x, y, System.monotonic_time(:millisecond) + within)
  end

  defp await_paint(w, x, y, deadline) do
    pixels = Headless.pixels(max(deadline - System.monotonic_time(:millisecond), 0))

    if binary_part(pixels, (y * w + x) * 4, 4) != <<96, 132, 188, 255>> do
      assert System.monotonic_time(:millisecond) < deadline
      await_paint(w, x, y, deadline)
    end
  end

  for {label, size, initial, animated} <- [
        {"full upload", {180, 82}, nil, :tree},
        {"placeholder patch", {180, 82}, :placeholder_tree, :tree},
        {"page switch", {180, 82}, :page_switch_placeholder_tree, :page_switch_tree},
        {"nested page switch", {320, 260}, :demo_like_page_switch_placeholder_tree,
         :demo_like_tree},
        {"full wrapping row", {760, 260}, :demo_like_full_row_placeholder_tree,
         :demo_like_full_row_tree}
      ] do
    test "#{label} activates hover when animated paint reaches a static cursor" do
      start_scene(unquote(size), builder(unquote(initial)), builder(unquote(animated)))
      |> hover()
    end
  end

  defp builder(nil), do: nil
  defp builder(fun), do: fn -> apply(Scene, fun, []) end

  defp demo do
    start_scene(
      {320, 260},
      &Scene.demo_like_page_switch_placeholder_tree/0,
      &Scene.demo_like_tree/0
    )
  end

  @tag :full_sweep
  test "first activation is in the first loop, not a later loop" do
    hover(demo(), 1350)
  end

  @tag :full_sweep
  test "an element move that edits its log does not restart the animation" do
    {pid, r, {x, y}, width} = demo()
    :ok = Headless.move(r, x - 50, y)
    assert_receive {:application, {:probe, :target, _}}
    assert_receive {:application, {:target_enter, _}}
    send(pid, {:scene, fn -> Scene.demo_like_tree_with_log("Element move") end})
    Headless.pixels()
    hover({pid, r, {x, y}, width})
  end

  @tag :full_sweep
  test "raw move repatches while travelling right do not delay activation" do
    {pid, r, {x, y}, width} = demo()

    for dx <- [-60, -40, -20, 0] do
      :ok = Headless.move(r, x + dx, y)
      assert_receive {:raw, {:pointer_move, _}}
      if dx == -60, do: assert_receive({:application, {:target_enter, _}})
      send(pid, {:scene, fn -> Scene.demo_like_tree_with_log("Mouse #{x + dx}") end})
      Headless.pixels()
    end

    assert_receive {:application, {:target_leave, _}}, 1400
    assert_receive {:application, {:target_enter, _}}, 1400
    await_paint(width, x, y, System.monotonic_time(:millisecond) + 1400)
  end

  # Each phase starts from its own first displayed animation frame. A series
  # of sleeps on a single loop tests cumulative, not mount-relative phases.
  for phase <- 0..1350//50 do
    @tag :full_sweep
    test "cursor placement at #{phase}ms activates within one loop" do
      {_, r, _, _} = scene = demo()
      until_time(System.monotonic_time(:millisecond) + unquote(phase))
      hover(scene)
      :ok = Headless.move(r, 0, 0)
      assert_receive {:application, {:target_leave, _}}, 1400
    end
  end

  defp until_time(time) do
    if System.monotonic_time(:millisecond) < time do
      Headless.pixels()
      until_time(time)
    end
  end

  @tag :full_sweep
  test "hover does not clear while the animation still covers the cursor" do
    {_, _, {x, y}, w} = scene = demo()
    hover(scene)
    # The highlighted run must persist on consecutive frames; a premature
    # leave exposes the ordinary target fill under the same stationary cursor.
    assert_hover_until_uncovered(w, x, y, System.monotonic_time(:millisecond) + 1600)
  end

  defp assert_hover_until_uncovered(w, x, y, deadline) do
    frame = Headless.pixels()

    case binary_part(frame, (y * w + x) * 4, 4) do
      <<96, 132, 188, 255>> ->
        assert System.monotonic_time(:millisecond) < deadline
        assert_hover_until_uncovered(w, x, y, deadline)

      <<70, 96, 148, 255>> ->
        flunk("hover cleared over the target")

      _ ->
        assert_receive {:application, {:target_leave, _}}, 1400
    end
  end
end
