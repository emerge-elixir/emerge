defmodule EmergeSkia.SliderGeometryTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless

  defp sample(bytes, w, x, y), do: binary_part(bytes, 4 * (w * y + x), 4)

  defp custom(value, attrs \\ []) do
    track = el([height(px(6)), Background.color(:red)], none())
    filled = el([height(px(4)), Background.color(:blue)], none())

    thumb =
      el(
        [width(px(10)), height(px(12)), Background.color(:white), Event.on_click(:thumb)],
        none()
      )

    Input.slider(
      [
        width(px(100)),
        height(px(32)),
        padding(5),
        Slider.config(min: 10, max: 30, step: 5, track: track, filled_track: filled, thumb: thumb)
        | attrs
      ],
      value
    )
  end

  defp sampled_rail(w, policy) do
    track = el([height(px(6)), Background.color(:red), Event.on_click(:rail) | policy], none())
    blank = el([height(px(2))], none())
    thumb = el([width(px(10)), height(px(12))], none())

    Input.slider(
      [
        width(px(w)),
        height(px(32)),
        Slider.config(track: track, filled_track: blank, thumb: thumb)
      ],
      0.0
    )
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} imposes both slot widths while the rail moves, grows and responds to hover" do
      scene = fn animated ->
        width_loop = Animation.animate([[width(px(5))], [width(px(155))]], 400, :linear)

        run =
          Animation.animate(
            [
              [width(px(12)), height(px(4)), Transform.move_x(0)],
              [width(px(140)), height(px(12)), Transform.move_x(8)]
            ],
            400,
            :linear
          )

        cell = fn color ->
          el([width(fill()), height(fill()), Background.color(color)], none())
        end

        track = row([height(px(6)), if(animated, do: width_loop)], [cell.(:blue), cell.(:red)])

        filled =
          el(
            [
              height(px(4)),
              Background.color(:white),
              if(animated, do: run),
              Interactive.mouse_over([Background.color(:cyan)]),
              Event.on_click(:filled)
            ],
            none()
          )

        thumb = el([width(px(20)), height(px(20))], none())

        Input.slider(
          [
            width(px(120)),
            height(px(32)),
            Slider.config(track: track, filled_track: filled, thumb: thumb)
          ],
          0.25
        )
      end

      opts = [width: 120, height: 32, otp_app: :emerge]
      first = EmergeSkia.TreeRenderer.render_to_pixels(scene.(false), opts, 5000)
      assert sample(first, 120, 59, 16) == <<0, 0, 255, 255>>
      assert sample(first, 120, 60, 16) == <<255, 0, 0, 255>>
      assert EmergeSkia.TreeRenderer.render_to_pixels(scene.(true), opts, 5000) == first

      {pid, r} =
        Headless.mount({120, 32}, fn -> scene.(true) end, [],
          unsupported_features: unquote(policy)
        )

      assert Headless.pixels() == first
      [track, filled, _] = Headless.accepted_state(pid, 1).vdom.children
      assert track.attrs.animate
      assert filled.attrs.animate
      last = Headless.pixels_matching(&(sample(&1, 120, 42, 10) == <<255, 255, 255, 255>>))
      assert sample(last, 120, 43, 16) == <<0, 0, 255, 255>>
      :ok = Headless.move(r, 42, 16)
      Headless.pixels_matching(&(sample(&1, 120, 42, 16) == <<0, 255, 255, 255>>))
      for phase <- [:press, :release], do: Headless.button(r, phase, 42.0, 16.0)
      assert_receive {:application, {:filled, %{x: 24.0, y: 6.0}}}
    end

    test "#{policy} keeps the two symbolic rails at the moving slider’s imposed extents" do
      scene = fn ->
        rail = fn ink, start, ms, repeat ->
          el(
            [
              height(px(8)),
              Background.color(ink),
              Animation.animate([[width(px(start))], [width(fill())]], ms, :linear, repeat)
            ],
            none()
          )
        end

        thumb = el([width(px(10)), height(px(10))], none())

        Input.slider(
          [
            width(px(100)),
            height(px(32)),
            Animation.animate([[width(px(100))], [width(px(180))]], 800, :linear, :loop),
            Slider.config(
              track: rail.(:red, 5, 400, :once),
              filled_track: rail.(:blue, 10, 800, :loop),
              thumb: thumb
            )
          ],
          0.5
        )
      end

      Headless.mount({180, 32}, scene, [], unsupported_features: unquote(policy))

      travel = fn p, w ->
        sample(p, 180, div(w, 2) - 2, 16) == <<0, 0, 255, 255>> and
          sample(p, 180, div(w, 2) + 2, 16) == <<255, 0, 0, 255>> and
          sample(p, 180, w - 7, 16) == <<255, 0, 0, 255>> and
          sample(p, 180, w - 3, 16) == <<0, 0, 0, 0>>
      end

      Headless.pixels_matching(&travel.(&1, 100))
      Headless.pixels_matching(fn p -> Enum.any?(148..170, &travel.(p, &1)) end)
      Headless.pixels_matching(fn p -> Enum.any?(100..120, &travel.(p, &1)) end)
    end

    test "#{policy} keeps the slider travel while the rail's width and opacity sample advances" do
      run =
        Animation.animate(
          [[width(px(5)), Transform.alpha(0.25)], [width(px(15)), Transform.alpha(1.0)]],
          500,
          :linear
        )

      {pid, r} =
        Headless.mount({100, 32}, fn -> sampled_rail(100, [run]) end, [],
          unsupported_features: unquote(policy)
        )

      Headless.pixels_matching(fn p ->
        <<red, 0, 0, a>> = sample(p, 100, 91, 16)
        red == a and red in 64..220
      end)

      send(pid, {:scene, fn -> sampled_rail(80, [run]) end})

      Headless.pixels_matching(fn p ->
        sample(p, 100, 74, 16) == <<255, 0, 0, 255>> and sample(p, 100, 75, 16) == <<0, 0, 0, 0>>
      end)

      for phase <- [:press, :release], do: Headless.button(r, phase, 74.0, 16.0)
      assert_receive {:application, {:rail, %{x: 69.0, y: 3.0}}}
    end
  end

  test "detached rail still uses the imposed travel, with row zero's opacity" do
    run =
      Animation.animate(
        [[width(px(5)), Transform.alpha(0.5)], [width(px(15)), Transform.alpha(1.0)]],
        500,
        :linear
      )

    opts = [width: 100, height: 32, otp_app: :emerge]

    for render <- [
          &EmergeSkia.TreeRenderer.render_to_pixels/3,
          &EmergeSkia.TreeRenderer.render_to_png/3
        ] do
      assert render.(sampled_rail(80, [run]), opts, 5000) ==
               render.(sampled_rail(80, [Transform.alpha(0.5)]), opts, 5000)
    end
  end

  test "padded custom slots follow min-relative steps and their own click routes" do
    {pid, r} = Headless.mount({100, 32}, fn -> custom(9) end)
    pixels = Headless.pixels()
    assert sample(pixels, 100, 6, 16) == <<255, 255, 255, 255>>
    assert sample(pixels, 100, 55, 16) == <<255, 0, 0, 255>>

    for {v, thumb_x} <- [{18, 45}, {100, 85}] do
      send(pid, {:scene, fn -> custom(v) end})
      pixels = Headless.pixels_matching(&(sample(&1, 100, thumb_x, 16) == <<255, 255, 255, 255>>))
      assert sample(pixels, 100, 12, 16) == <<0, 0, 255, 255>>
      assert sample(pixels, 100, 12, 13) == <<255, 0, 0, 255>>
      assert sample(pixels, 100, 2, 16) == <<0, 0, 0, 0>>
      for phase <- [:press, :release], do: Headless.button(r, phase, thumb_x + 2.0, 12.0)
      assert_receive {:application, {:thumb, %{x: 2.0, y: 2.0}}}
    end
  end

  test "default continuous thumb and both tracks rotate with their host" do
    {pid, _} =
      Headless.mount({32, 100}, fn -> Input.slider([width(px(100)), rotate(90)], 0.0) end)

    pixels = Headless.pixels()
    assert sample(pixels, 32, 16, 9) == <<255, 255, 255, 255>>
    assert sample(pixels, 32, 16, 50) == <<226, 232, 240, 255>>

    for {v, y} <- [{0.25, 30}, {1.0, 91}] do
      send(pid, {:scene, fn -> Input.slider([width(px(100)), rotate(90)], v) end})
      pixels = Headless.pixels_matching(&(sample(&1, 32, 16, y) == <<255, 255, 255, 255>>))
      assert sample(pixels, 32, 16, 12) == <<14, 165, 233, 255>>
    end
  end

  test "compatibility keeps slider change and independently actionable slots" do
    {pid, r} =
      Headless.mount({100, 32}, fn -> custom(20, [Event.on_change(:change)]) end, [],
        unsupported_features: :warn_and_skip
      )

    assert sample(Headless.pixels(), 100, 50, 16) == <<255, 255, 255, 255>>
    assert Headless.accepted_state(pid, 1).vdom.kind == :slider
    for phase <- [:press, :release], do: Headless.button(r, phase, 47.0, 12.0)
    assert_receive {:application, {:thumb, %{x: 2.0, y: 2.0}}}
    refute_received {:application, {:change, _}}
    for phase <- [:press, :release], do: Headless.button(r, phase, 90.0, 15.0)
    assert_receive {:application, {:change, 30.0}}
    # A missing slot stays empty; the following thumb cannot become a rail.
    send(
      pid,
      {:scene, fn -> Input.slider([Slider.config(filled_track: video([], :stream))], 1.0) end}
    )

    # The preceding click can also put the old thumb at the right edge.
    # Wait for the replacement's empty video track as well as its thumb.
    assert Headless.accepted_state(pid, 2).vdom.kind == :slider

    assert Headless.pixels_matching(fn pixels ->
             sample(pixels, 100, 91, 16) == <<255, 255, 255, 255>> and
               sample(pixels, 100, 12, 16) != <<0, 0, 255, 255>>
           end)
  end
end
