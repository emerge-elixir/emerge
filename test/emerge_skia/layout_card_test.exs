defmodule EmergeSkia.LayoutCardTest do
  use ExUnit.Case, async: true
  use Emerge.UI
  alias Emerge.TestSupport.Headless
  alias EmergeSkia.TreeRenderer

  defp sample(s, d), do: [scale(s), rotate(d)]

  defp track,
    do:
      Animation.animate(
        [sample(0.92, -10), sample(1.18, 14), sample(0.92, -10)],
        800,
        :ease_in_out,
        :loop
      )

  defp label, do: el([Font.size(14), Event.on_click(:label)], text("Animated"))

  defp scene(attrs, child \\ label()) do
    wrapped_row([width(fill()), spacing(24)], [
      el([width(px(160)), height(px(64))], none()),
      el(
        [width(px(160)), height(px(64)), Background.color(:red), padding(10) | attrs],
        column([width(fill()), center_y()], [child])
      ),
      el(
        [width(px(160)), height(px(64)), Background.color(:blue), Event.on_click(:follower)],
        none()
      )
    ])
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} moves the label card and wraps its clickable follower" do
      # At this width frame zero fits the follower, the largest sample doesn't.
      tree = scene([track()])
      opts = [otp_app: :emerge, width: 540, height: 180]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3],
          do: assert(render.(tree, opts, 5000) == render.(scene(sample(0.92, -10)), opts, 5000))

      {_, r} =
        Headless.mount({540, 180}, fn -> tree end, [], unsupported_features: unquote(policy))

      pixel = fn p, x, y -> binary_part(p, 4 * (540 * y + x), 4) end

      Headless.pixels_matching(fn p ->
        pixel.(p, 530, 12) == <<0, 0, 0, 0>> and pixel.(p, 400, 12) == <<0, 0, 255, 255>>
      end)

      Headless.pixels_matching(fn p -> pixel.(p, 530, 12) == <<0, 0, 255, 255>> end)
      Headless.pixels_matching(fn p -> pixel.(p, 10, 140) == <<0, 0, 255, 255>> end)
      for edge <- [:press, :release], do: Headless.button(r, edge, 10, 140)
      assert_receive {:follower, %{x: 10.0, y: y}}
      assert y >= 0 and y < 64
    end
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} scales a two-child Column in a Row and installs both local picks" do
      scene = fn transform ->
        row([width(px(120)), height(px(60))], [
          column([transform, width(px(40)), height(px(24))], [
            image([width(px(8)), height(px(8))], "test_assets/alpha_grid.png"),
            el(
              [width(px(12)), height(px(8)), Background.color(:red), Event.on_click(:button)],
              none()
            )
          ]),
          el(
            [width(px(8)), height(px(12)), Background.color(:blue), Event.on_click(:after_box)],
            none()
          )
        ])
      end

      tree = scene.(Animation.animate([[scale(0.5)], [scale(2)]], 400, :linear, :once))
      opts = [otp_app: :emerge, width: 120, height: 60]

      for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3],
          do: assert(render.(tree, opts, 5000) == render.(scene.(scale(0.5)), opts, 5000))

      {_, r} =
        Headless.mount({120, 60}, fn -> tree end, [], unsupported_features: unquote(policy))

      pixel = fn p, x, y -> binary_part(p, 4 * (120 * y + x), 4) end
      Headless.pixels_matching(fn p -> pixel.(p, 20, 2) == <<0, 0, 255, 255>> end)

      Headless.pixels_matching(fn p ->
        pixel.(p, 87, 2) == <<0, 0, 255, 255>> and pixel.(p, 20, 22) == <<255, 0, 0, 255>>
      end)

      for edge <- [:press, :release], do: Headless.button(r, edge, 20, 22)
      assert_receive {:button, %{x: 10.0, y: 3.0}}
      for edge <- [:press, :release], do: Headless.button(r, edge, 84, 5)
      assert_receive {:after_box, %{x: 4.0, y: 5.0}}
    end
  end

  test "a nested Slider keeps its installed travel as its container scales" do
    thumb = el([width(px(20)), height(px(20)), Background.color(:white)], none())

    slider =
      Input.slider(
        [
          width(fill()),
          height(fill()),
          Slider.config(max: 100, thumb: thumb),
          Event.on_change(:volume)
        ],
        0
      )

    policy = Animation.animate([[scale(1)], [scale(2)]], 360, :linear, :once)

    tree =
      row([], [
        el([width(px(120)), height(px(30)), policy], slider),
        el([width(px(8)), height(px(10)), Background.color(:blue)], none())
      ])

    {_, r} = Headless.mount({260, 64}, fn -> tree end, [], unsupported_features: :warn_and_skip)

    Headless.pixels_matching(fn p ->
      binary_part(p, 4 * (260 * 5 + 247), 4) == <<0, 0, 255, 255>>
    end)

    assert :ok = Headless.button(r, :press, 170, 30)
    assert_receive {:volume, 75.0}
    assert :ok = Headless.button(r, :release, 170, 30)
  end

  test "an inherited device spacing and a locally shadowed spacing both retain the policy" do
    make = fn local ->
      row([Font.letter_spacing(4)], [
        el(
          [
            width(px(40)),
            height(px(24)),
            Animation.animate([[scale(1)], [scale(2)]], 250, :linear, :once)
          ],
          el(local, text("AB"))
        )
      ])
    end

    for policy <- [:reject, :warn_and_skip], local <- [[], [Font.letter_spacing(0)]] do
      {:ok, r} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {80, 40}},
          assets: [otp_app: :emerge],
          renderer: [api: :raster, unsupported_features: policy]
        })

      try do
        {_, tree} = EmergeSkia.upload_tree(r, make.(local))
        assert Map.has_key?(hd(tree.children).attrs, :animate)
      after
        EmergeSkia.stop(r)
      end
    end
  end

  test "device-sized editor and tiled ink retain live animation and use ordinary detached key zero" do
    for child <- [
          Input.text([Font.size(14)], "Edit"),
          el(
            [width(px(80)), height(px(24)), Background.tiled("test_assets/alpha_grid.png")],
            none()
          )
        ] do
      check_device_operand(child)
    end
  end

  defp check_device_operand(child) do
    tree = scene([track()], child)
    opts = [otp_app: :emerge, width: 540, height: 180]

    for render <- [&TreeRenderer.render_to_pixels/3, &TreeRenderer.render_to_png/3],
        do:
          assert(
            render.(tree, opts, 5000) == render.(scene(sample(0.92, -10), child), opts, 5000)
          )

    for policy <- [:reject, :warn_and_skip] do
      {:ok, r} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {540, 180}},
          assets: [otp_app: :emerge],
          renderer: [api: :raster, unsupported_features: policy]
        })

      try do
        {_, result} = EmergeSkia.upload_tree(r, tree)
        [_, card, follower] = result.children
        assert Map.has_key?(card.attrs, :animate)
        assert hd(hd(card.children).children).type == child.type
        assert follower.attrs.on_click == {self(), :follower}
      after
        EmergeSkia.stop(r)
      end
    end
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} leaves the installed scene and accepted state alone on unfunded sampled metrics" do
      {:ok, r} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{
            target: self(),
            size: {80, 40},
            frame_message: "sample_room"
          },
          assets: [otp_app: :emerge],
          renderer: [
            api: :raster,
            unsupported_features: unquote(policy),
            workspace_limit_bytes: 1_048_576,
            tree_headroom_percent: 0
          ]
        })

      on_exit(fn -> EmergeSkia.stop(r) end)

      make = fn attrs ->
        column(attrs, Enum.map(1..10, fn i -> el([Font.size(10 + i)], text("sample")) end))
      end

      {state, _} = EmergeSkia.upload_tree(r, make.([]))
      assert_receive {"sample_room", _}, 2000
      assert {:ok, before} = EmergeSkia.render_to_pixels(r)

      assert_raise RuntimeError, ~r/exceeds storage limit/, fn ->
        EmergeSkia.patch_tree(
          r,
          state,
          make.([Animation.animate([[scale(1)], [scale(2)]], 500, :linear)])
        )
      end

      assert {:ok, ^before} = EmergeSkia.render_to_pixels(r)
      {next, _} = EmergeSkia.patch_tree(r, state, make.([scale(1.25)]))
      refute next.accepted == state.accepted
    end
  end

  test "tiled ink keeps its device pitch through a fractional live sample" do
    make = fn attr ->
      el(
        [attr, width(px(42)), height(px(24))],
        el(
          [width(fill()), height(fill()), Background.tiled("test_assets/alpha_grid.png")],
          none()
        )
      )
    end

    opts = [otp_app: :emerge, width: 80, height: 48]
    plain = fn scale -> TreeRenderer.render_to_pixels(make.(scale(scale)), opts, 5000) end
    first = plain.(1)
    last = plain.(1.5)
    assert byte_size(first) == 80 * 48 * 4 and first != last

    Headless.mount({80, 48}, fn ->
      make.(Animation.animate([[scale(1)], [scale(1.5)]], 300, :linear, :once))
    end)

    Headless.pixels_matching(&(&1 == first))
    Headless.pixels_matching(&(&1 == last))
  end

  for policy <- [:reject, :warn_and_skip] do
    test "#{policy} can scale a Slider owner without changing its range or step" do
      thumb = el([width(px(20)), height(px(20)), Background.color(:white)], none())

      tree =
        row([], [
          Input.slider(
            [
              width(px(120)),
              height(px(30)),
              Animation.animate([[scale(0.75)], [scale(2)]], 300, :linear, :once),
              Slider.config(min: 5, max: 105, step: 5, thumb: thumb),
              Event.on_change(:volume)
            ],
            5
          ),
          el([width(px(8)), height(px(10)), Background.color(:blue)], none())
        ])

      {_, r} =
        Headless.mount({260, 64}, fn -> tree end, [], unsupported_features: unquote(policy))

      Headless.pixels_matching(fn p ->
        binary_part(p, 4 * (260 * 5 + 247), 4) == <<0, 0, 255, 255>>
      end)

      assert :ok = Headless.button(r, :press, 170, 30)
      assert_receive {:volume, 80.0}
      assert :ok = Headless.button(r, :release, 170, 30)
    end
  end

  test "a turning column child needs a definite cross offer even after a parent edit" do
    exit = Animation.animate_exit([[rotate(0)], [rotate(90)]], 200, :linear)

    scene = fn size ->
      el(
        [width(size)],
        column([width(fill(3)), height(px(48))], [
          el([width(fill(0.5)), height(px(16)), exit, Event.on_click(:box)], none())
        ])
      )
    end

    options = [otp_app: :emerge, width: 80, height: 48]

    assert_raise RuntimeError, ~r/independent cross offer/, fn ->
      TreeRenderer.render_to_pixels(scene.(content()), options, 5000)
    end

    for policy <- [:reject, :warn_and_skip] do
      {:ok, r} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {80, 48}},
          assets: [otp_app: :emerge],
          renderer: [api: :raster, unsupported_features: policy]
        })

      try do
        {state, %{children: [%{children: [box]}]}} = EmergeSkia.upload_tree(r, scene.(px(32)))
        assert Map.has_key?(box.attrs, :animate_exit)
        assert box.attrs.width == {:fill, 0.5}

        {state, %{children: [%{children: [box]}]}} =
          EmergeSkia.patch_tree(r, state, scene.(fill(2)))

        assert Map.has_key?(box.attrs, :animate_exit)

        state =
          if policy == :reject do
            assert_raise RuntimeError, ~r/independent cross offer/, fn ->
              EmergeSkia.patch_tree(r, state, scene.(content()))
            end

            state
          else
            {{next, %{children: [%{children: [box]}]}}, log} =
              ExUnit.CaptureLog.with_log(fn ->
                EmergeSkia.patch_tree(r, state, scene.(content()))
              end)

            assert log =~ "skipping unsupported Animation.animate_exit/4"
            refute Map.has_key?(box.attrs, :animate_exit)
            assert box.attrs.on_click == {self(), :box}
            next
          end

        {_, %{children: [%{children: [box]}]}} =
          EmergeSkia.patch_tree(r, state, scene.({:min, px(30), px(40)}))

        assert Map.has_key?(box.attrs, :animate_exit)
      after
        EmergeSkia.stop(r)
      end
    end
  end

  test "an omitted column width that requests fill needs explicit content width to turn on exit" do
    exit = Animation.animate_exit([[rotate(0)], [rotate(90)]], 200, :linear)

    scene = fn fields ->
      el(
        [],
        column([height(px(24)), exit | fields], [el([width(fill()), height(px(10))], none())])
      )
    end

    for policy <- [:reject, :warn_and_skip] do
      {:ok, r} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {80, 48}},
          assets: [otp_app: :emerge],
          renderer: [api: :raster, unsupported_features: policy]
        })

      try do
        {state, %{children: [col]}} = EmergeSkia.upload_tree(r, scene.([width(content())]))
        assert Map.has_key?(col.attrs, :animate_exit)

        if policy == :reject do
          assert_raise RuntimeError, ~r/automatic fill/, fn ->
            EmergeSkia.patch_tree(r, state, scene.([]))
          end
        else
          {{_, %{children: [col]}}, log} =
            ExUnit.CaptureLog.with_log(fn -> EmergeSkia.patch_tree(r, state, scene.([])) end)

          assert log =~ "skipping unsupported Animation.animate_exit/4"
          refute Map.has_key?(col.attrs, :animate_exit)
        end
      after
        EmergeSkia.stop(r)
      end
    end
  end

  test "a pixel exit keeps the regular layout turn and listener under both policies" do
    scene = fn target ->
      row([], [
        el(
          [
            width(px(40)),
            height(px(24)),
            Event.on_click(:box),
            Animation.animate([[rotate(0)], [rotate(45)]], 300, :linear),
            Animation.animate_exit([[width(px(40))], [width(px(target))]], 200, :linear)
          ],
          none()
        )
      ])
    end

    for policy <- [:reject, :warn_and_skip] do
      {:ok, r} =
        EmergeSkia.start(%Emerge.Config{
          output: %Emerge.Config.Headless{target: self(), size: {80, 48}},
          assets: [otp_app: :emerge],
          renderer: [api: :raster, unsupported_features: policy]
        })

      try do
        {_, %{children: [box]}} =
          if policy == :reject do
            assert_raise RuntimeError, ~r/unsupported live exit/, fn ->
              EmergeSkia.upload_tree(r, scene.(65_537))
            end

            EmergeSkia.upload_tree(r, scene.(0))
          else
            {{state, %{children: [box]}}, log} =
              ExUnit.CaptureLog.with_log(fn -> EmergeSkia.upload_tree(r, scene.(65_537)) end)

            assert log =~ "skipping unsupported Animation.animate_exit/4"
            assert Map.has_key?(box.attrs, :animate)
            refute Map.has_key?(box.attrs, :animate_exit)
            assert box.attrs.on_click == {self(), :box}
            EmergeSkia.patch_tree(r, state, scene.(0))
          end

        assert Map.has_key?(box.attrs, :animate)
        assert Map.has_key?(box.attrs, :animate_exit)
        assert box.attrs.on_click == {self(), :box}
      after
        EmergeSkia.stop(r)
      end
    end
  end
end
