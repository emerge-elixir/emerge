defmodule EmergeSkia.BlockPaintAnimationTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.{BoxAssertions, Headless}

  @svg "test_assets/single_axis_wide.svg"
  @png "test_assets/alpha_grid.png"

  defp first, do: [Background.color(:blue), Font.color(:white) | start_pose()]

  defp start_pose do
    [
      Transform.move_x(0),
      Transform.move_y(0),
      Transform.alpha(1),
      Transform.rotate(0),
      Transform.scale(1)
    ]
  end

  defp last, do: last(:green, :yellow)

  defp last(font, background), do: end_pose() ++ [Font.color(font), Background.color(background)]

  defp end_pose do
    [
      Transform.scale(0.5),
      Transform.rotate(90),
      Transform.alpha(0.75),
      Transform.move_y(-2),
      Transform.move_x(4)
    ]
  end

  defp scene(fields) do
    attrs = [width(px(72)), height(px(40)), padding(4) | fields]

    column([width(fill()), height(fill())], [
      image([Event.on_click(:photo) | attrs], @png),
      svg([Svg.color(:green) | attrs], @svg),
      video(attrs, :preview),
      Input.text(attrs, "single"),
      Input.multiline(attrs, "two\nlines"),
      Input.slider([Slider.config(min: 10, max: 30, step: 2) | attrs], 16)
    ])
  end

  defp containers(fields) do
    attrs = [width(px(72)), height(px(40)), padding(4) | fields]

    column([width(fill()), height(fill())], [
      row([Event.on_click(:row) | attrs], [text("Row")]),
      column(attrs, [text("Column")]),
      wrapped_row(attrs, [text("Wrap")]),
      wrapped_column(attrs, [text("Wrap")]),
      paragraph(attrs, [text("Text")]),
      text_column(attrs, [paragraph([], [text("Text")])])
    ])
  end

  defp pixels(fields, build \\ &scene/1) do
    EmergeSkia.TreeRenderer.render_to_pixels(
      build.(fields),
      [width: 80, height: 240, otp_app: :emerge],
      5000
    )
  end

  test "a playing feed follows the sampled pose and its label inherits the sampled text color" do
    build = fn fields ->
      video([width(px(72)), height(px(40)), Nearby.below(el([], text("Label"))) | fields], :feed)
    end

    {pid, renderer} = Headless.mount({96, 80}, fn -> build.(last()) end)
    empty = Headless.pixels()
    Headless.accepted_state(pid, 1)
    sample = VideoInterop.Frame.binary(<<255, 0, 0>>, width: 1, height: 1, pixel_format: :rgb888)
    assert :ok = Emerge.submit_video_frame(pid, :feed, sample)
    final = Headless.pixels_matching(&(&1 != empty))
    # Only the inherited label can be green; the feed is red on yellow.
    assert Enum.any?(for(<<r, g, b, _ <- final>>, do: g > r and g > b))
    send(pid, {:scene, fn -> build.(first()) end})
    start = Headless.pixels_matching(&(&1 != final))
    assert binary_part(start, 4 * (96 * 20 + 36), 4) == <<255, 0, 0, 255>>
    send(pid, {:scene, fn -> build.([Animation.animate([first(), last()], 300, :linear)]) end})
    Headless.pixels_matching(&(&1 != start and &1 != final))
    Headless.pixels_matching(&(&1 == final))
    assert {:ok, ^final} = EmergeSkia.render_to_pixels(renderer)
  end

  defp single_material(:background, ink), do: Background.color(ink)
  defp single_material(:border, ink), do: Border.color(ink)
  defp single_material(:font, ink), do: Font.color(ink)

  defp single_material(:shadow, ink),
    do: Border.shadow(offset: {2, 2}, size: 2, blur: 3, color: ink)

  for policy <- [:reject, :warn_and_skip], kind <- [:background, :border, :font, :shadow] do
    test "#{policy} keeps standalone #{kind} material on media, editors and Slider" do
      first = single_material(unquote(kind), :red)
      last = single_material(unquote(kind), gradient([:green, :blue], 90))
      run = Animation.animate([[first], [last]], 400, :linear)
      attrs = fn field -> [Border.width(2), field] end
      start = pixels(attrs.(first))
      finish = pixels(attrs.(last))
      assert start != finish
      assert pixels(attrs.(run)) == start

      {pid, r} =
        Headless.mount({80, 240}, fn -> scene(attrs.(run)) end, [:pointer_button],
          unsupported_features: unquote(policy)
        )

      assert Enum.all?(
               Headless.accepted_state(pid, 1).vdom.children,
               &Map.has_key?(&1.attrs, :animate)
             )

      Headless.pixels_matching(&(&1 == start))
      Headless.pixels_matching(&(&1 != start and &1 != finish))
      Headless.pixels_matching(&(&1 == finish))
      BoxAssertions.click(r, {40.0, 12.0}, :photo, {40.0, 12.0})
    end
  end

  for policy <- [:reject, :warn_and_skip],
      group <- [:containers, :controls],
      mode <- [:standalone, :paired, :material] do
    test "#{policy} changes #{mode} paint on #{group} without resizing the boxes" do
      {build, target} =
        if unquote(group) == :controls, do: {&scene/1, :photo}, else: {&containers/1, :row}

      start = start_pose()
      finish = end_pose()
      ink = [Background.color(:blue), Font.color(:white)]

      {initial, last_ink} =
        case unquote(mode) do
          :standalone ->
            {ink, ink}

          :paired ->
            {ink, [Background.color(:yellow), Font.color(:green)]}

          :material ->
            initial = [Border.shadow(color: :black) | ink]

            final = [
              Border.shadow(color: gradient([:red, :green])),
              Background.color(gradient([:red, :yellow])),
              Font.color(gradient([:white, :cyan]))
            ]

            {initial, final}
        end

      paint =
        if unquote(mode == :standalone),
          do: initial,
          else: [Animation.animate([initial, last_ink], 700, :linear)]

      change = fn fields -> [Animation.change(fields, 400, :linear) | paint] end
      a = pixels(start ++ initial, build)
      b = pixels(finish ++ last_ink, build)
      assert pixels(change.(finish), build) == pixels(finish ++ initial, build)

      {pid, r} =
        Headless.mount({80, 240}, fn -> build.(change.(start)) end, [:pointer_button],
          unsupported_features: unquote(policy)
        )

      assert Enum.all?(
               Headless.accepted_state(pid, 1).vdom.children,
               &(Map.has_key?(&1.attrs, :animate_change) and
                   Map.has_key?(&1.attrs, :animate) == unquote(mode != :standalone))
             )

      Headless.pixels_matching(&(&1 == a))
      send(pid, {:scene, fn -> build.(change.(finish)) end})
      Headless.pixels_matching(&(&1 != a and &1 != b))
      Headless.pixels_matching(&(&1 == b))
      BoxAssertions.click(r, {40.0, 12.0}, target, {24.0, 20.0})
    end
  end

  for policy <- [:reject, :warn_and_skip], compound <- [false, true] do
    test "#{policy} keeps a regular SVG tint beside a paint change (compound: #{compound})" do
      build = fn attrs ->
        svg([width(px(72)), height(px(40)), Event.on_click(:icon) | attrs], @svg)
      end

      tint = fn color ->
        if unquote(compound),
          do: [Svg.color(color), Background.color(:white)],
          else: [Svg.color(color)]
      end

      first = tint.(:red)
      last = tint.(gradient([:blue, :green]))
      run = Animation.animate([first, last], 500, :linear)
      change = fn x -> [run, Animation.change([Transform.move_x(x)], 300, :linear)] end
      start = pixels(first, build)
      finish = pixels([Transform.move_x(8) | last], build)
      assert pixels(change.(8), build) == pixels([Transform.move_x(8) | first], build)

      {pid, r} =
        Headless.mount({80, 240}, fn -> build.(change.(0)) end, [:pointer_button],
          unsupported_features: unquote(policy)
        )

      assert %{animate: _, animate_change: _} = Headless.accepted_state(pid, 1).vdom.attrs
      Headless.pixels_matching(&(&1 == start))
      send(pid, {:scene, fn -> build.(change.(8)) end})
      Headless.pixels_matching(&(&1 == finish))
      BoxAssertions.click(r, {40.0, 12.0}, :icon, {32.0, 12.0})
    end
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} moves regular gradients and shadows with control paint and local picks" do
      a = [Border.shadow(color: :black), Border.color(:red) | first()]

      b = [
        Border.color(gradient([:yellow, :cyan])),
        Border.shadow(color: gradient([:red, :blue]))
        | last(gradient([:blue, :white]), gradient([:red, :green]))
      ]

      attrs = fn fields -> [Border.width(2) | fields] end
      start = pixels(attrs.(a))
      finish = pixels(attrs.(b))
      run = attrs.([Animation.animate([a, b], 400, :linear)])
      assert pixels(run) == start

      {pid, r} =
        Headless.mount({80, 240}, fn -> scene(run) end, [:pointer_button],
          unsupported_features: unquote(policy)
        )

      assert Enum.all?(
               Headless.accepted_state(pid, 1).vdom.children,
               &Map.has_key?(&1.attrs, :animate)
             )

      Headless.pixels_matching(&(&1 == start))
      Headless.pixels_matching(&(&1 != start and &1 != finish))
      Headless.pixels_matching(&(&1 == finish))
      BoxAssertions.click(r, {40.0, 12.0}, :photo, {24.0, 20.0})
    end

    test "#{policy} captures a paint entrance on media and controls and releases to the latest base" do
      enter = Animation.animate_enter([last(), last()], 700, :linear)
      captured = pixels(last())
      base = pixels(first())
      assert pixels([enter | first()]) == base
      restored = pixels([])
      refute restored in [base, captured]

      {pid, renderer} =
        Headless.mount({80, 240}, fn -> scene([enter | first()]) end, [:pointer_button],
          unsupported_features: unquote(policy)
        )

      Headless.pixels_matching(&(&1 == captured))
      BoxAssertions.click(renderer, {40.0, 12.0}, :photo, {24.0, 20.0})
      send(pid, {:scene, fn -> scene([]) end})
      Headless.pixels_matching(&(&1 == restored))
      BoxAssertions.click(renderer, {40.0, 12.0}, :photo, {40.0, 12.0})
    end

    test "#{policy} hands off from a transparent entrance to regular key zero on every box" do
      hidden = [Transform.alpha(0)]
      enter = Animation.animate_enter([hidden, hidden], 300, :linear)
      regular = Animation.animate([first(), last()], 400, :linear)
      start = pixels(first())
      final = pixels(last())
      blank = pixels(hidden)
      assert pixels([enter, regular]) == start

      Headless.mount({80, 240}, fn -> scene([enter, regular]) end, [],
        unsupported_features: unquote(policy)
      )

      Headless.pixels_matching(&(&1 == blank))
      Headless.pixels_matching(&(&1 == start))
      Headless.pixels_matching(&(&1 not in [blank, start, final]))
      Headless.pixels_matching(&(&1 == final))
    end

    test "#{policy} samples media and controls as whole boxes, including inverse picks and restored files" do
      base = [Background.image(@svg)]
      run = [Animation.animate([first(), last()], 400, :linear) | base]
      initial = pixels(first())
      final = pixels(last())
      restored = pixels(base)
      assert pixels(run) == initial
      assert restored != initial and initial != final

      {pid, renderer} =
        Headless.mount({80, 240}, fn -> scene(base) end, [:pointer_button],
          unsupported_features: unquote(policy)
        )

      Headless.pixels_matching(&(&1 == restored))
      send(pid, {:scene, fn -> scene(run) end})
      Headless.pixels_matching(&(&1 == initial))
      Headless.pixels_matching(&(&1 != initial and &1 != final and &1 != restored))
      Headless.pixels_matching(&(&1 == final))
      BoxAssertions.click(renderer, {40.0, 12.0}, :photo, {24.0, 20.0})
      send(pid, {:scene, fn -> scene(base) end})
      Headless.pixels_matching(&(&1 == restored))
      BoxAssertions.click(renderer, {40.0, 12.0}, :photo, {40.0, 12.0})
    end
  end
end
