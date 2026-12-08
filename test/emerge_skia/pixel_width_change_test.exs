defmodule EmergeSkia.PixelWidthChangeTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.{Headless, BoxAssertions}

  defp scene(w) do
    row([width(fill()), height(fill())], [
      el(
        [
          Animation.change([width(px(w))], 350, :ease_in_out),
          height(fill()),
          Background.color(:red),
          Event.on_mouse_enter(:over),
          Event.on_click(:card)
        ],
        none()
      ),
      el(
        [
          width(fill()),
          height(fill()),
          Background.color(:blue),
          Event.on_mouse_move(:sample),
          Event.on_click(:peer)
        ],
        none()
      )
    ])
  end

  # A cubic tail can already rasterize to the terminal pixels while the
  # installed local origin is a fraction of a pixel short. Probe the actual
  # installed origin, not wall time. Every retry needs a new matching frame;
  # the click itself is still sent once and must have the exact local point.
  defp terminal_origin(renderer, x, local, pixels, y, left \\ 10) do
    Headless.move(renderer, x, y)
    assert_receive {:raw, {:pointer_move, _}}
    assert_receive {:application, {:sample, %{x: actual, y: ^y}}}

    unless actual == local do
      assert_in_delta actual, local, 0.5
      assert left > 0
      assert Headless.pixels() == pixels
      terminal_origin(renderer, x, local, pixels, y + 0.125, left - 1)
    end
  end

  defp assert_pending_width(policy, endpoint) do
    symbolic? = endpoint == :fill
    last = if symbolic?, do: fill(), else: px(40)

    build = fn w, animated ->
      attrs =
        if animated do
          [
            if(w == :mount,
              do: width(last),
              else: Animation.change([width(px(w))], 400, :linear)
            ),
            Animation.animate_enter([[width(px(20))], [width(last)]], 700, :linear)
          ]
        else
          [width(px(w))]
        end

      row([width(if(symbolic?, do: px(120), else: fill())), height(fill())], [
        el([height(fill()), Background.color(:red) | attrs], none()),
        el(
          [
            width(fill()),
            height(fill()),
            Background.color(:blue),
            Event.on_mouse_move(:sample),
            Event.on_click(:peer)
          ],
          none()
        )
      ])
    end

    opts = [width: 120, height: 12, otp_app: :emerge]
    pixels = fn w -> EmergeSkia.TreeRenderer.render_to_pixels(build.(w, false), opts, 5000) end
    start = pixels.(20)
    goal = pixels.(50)
    assert goal == EmergeSkia.TreeRenderer.render_to_pixels(build.(50, true), opts, 5000)

    assert EmergeSkia.TreeRenderer.render_to_png(build.(50, true), opts, 5000) ==
             EmergeSkia.TreeRenderer.render_to_png(build.(50, false), opts, 5000)

    {pid, r} =
      Headless.mount({120, 12}, fn -> build.(:mount, true) end, [:pointer_button, :pointer_move],
        unsupported_features: policy
      )

    assert Headless.pixels() == start
    send(pid, {:scene, fn -> build.(100, true) end})
    Headless.accepted_state(pid, 2)
    inside = fn frame, x -> binary_part(frame, 4 * x, 4) == <<255, 0, 0, 255>> end
    {lo, hi} = if symbolic?, do: {26, 40}, else: {24, 35}
    Headless.pixels_matching(&(inside.(&1, lo) and not inside.(&1, hi)))
    send(pid, {:scene, fn -> build.(50, true) end})
    Headless.accepted_state(pid, 3)
    if symbolic?, do: Headless.pixels_matching(&inside.(&1, 59))
    {lo, hi} = if symbolic?, do: {53, 57}, else: {42, 48}
    Headless.pixels_matching(&(inside.(&1, lo) and not inside.(&1, hi)))
    Headless.pixels_matching(&(&1 == goal))
    terminal_origin(r, 60.0, 10.0, goal, 8.0)
    BoxAssertions.click(r, {60.0, 6.0}, :peer, {10.0, 6.0})
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} resolves a mounted fill entrance then releases its Row slot" do
      build = fn base, entering ->
        run =
          if entering,
            do: [Animation.animate_enter([[width(px(20))], [width(fill())]], 700, :linear)],
            else: []

        row([width(px(120)), height(fill())], [
          el([width(base), height(fill()), Background.color(:red) | run], none()),
          el(
            [width(fill()), height(fill()), Background.color(:blue), Event.on_click(:peer)],
            none()
          )
        ])
      end

      opts = [width: 120, height: 12, otp_app: :emerge]

      pixels = fn w ->
        EmergeSkia.TreeRenderer.render_to_pixels(build.(px(w), false), opts, 5000)
      end

      start = pixels.(20)
      released = pixels.(10)
      fill_endpoint = pixels.(60)

      assert EmergeSkia.TreeRenderer.render_to_png(build.(px(10), true), opts, 5000) ==
               EmergeSkia.TreeRenderer.render_to_png(build.(px(10), false), opts, 5000)

      assert EmergeSkia.TreeRenderer.render_to_pixels(build.(px(10), true), opts, 5000) ==
               released

      {pid, r} =
        Headless.mount({120, 12}, fn -> build.(fill(), true) end, [:pointer_button],
          unsupported_features: unquote(policy)
        )

      assert Headless.pixels() == start
      send(pid, {:scene, fn -> build.(px(10), false) end})
      Headless.accepted_state(pid, 2)

      Headless.pixels_matching(fn frame ->
        binary_part(frame, 4 * 48, 4) == <<255, 0, 0, 255>> and
          binary_part(frame, 4 * 58, 4) == <<0, 0, 255, 255>>
      end)

      Headless.pixels_matching(&(&1 == fill_endpoint))
      Headless.pixels_matching(&(&1 == released))
      BoxAssertions.click(r, {60.0, 6.0}, :peer, {50.0, 6.0})
    end

    for endpoint <- [:fill, :pixel] do
      test "#{policy} keeps only the last width submitted during a #{endpoint} entrance" do
        assert_pending_width(unquote(policy), unquote(endpoint))
      end
    end

    test "#{policy} reflows the peer and installs hits as width changes without app ticks" do
      pixels = fn w ->
        EmergeSkia.TreeRenderer.render_to_pixels(
          scene(w),
          [width: 180, height: 40, otp_app: :emerge],
          5000
        )
      end

      a = pixels.(20)
      b = pixels.(150)
      refute a == b

      {pid, r} =
        Headless.mount({180, 40}, fn -> scene(20) end, [:pointer_move, :pointer_button],
          unsupported_features: unquote(policy)
        )

      assert Headless.pixels() == a
      Headless.move(r, 70, 10)
      assert_receive {:raw, {:pointer_move, _}}
      send(pid, {:scene, fn -> scene(150) end})
      Headless.pixels_matching(&(&1 != a and &1 != b))
      assert_receive {:application, {:over, _}}, 1500
      Headless.pixels_matching(&(&1 == b))
      terminal_origin(r, 160.0, 10.0, b, 15.0)
      BoxAssertions.click(r, {160.0, 12.0}, :peer, {10.0, 12.0})
      send(pid, {:scene, fn -> scene(20) end})
      Headless.pixels_matching(&(&1 != a and &1 != b))
      Headless.pixels_matching(&(&1 == a))
      terminal_origin(r, 70.0, 50.0, a, 18.0)
      BoxAssertions.click(r, {70.0, 12.0}, :peer, {50.0, 12.0})
      assert %{accepted: {_, 3}} = Headless.accepted_state(pid, 3)
    end
  end
end
