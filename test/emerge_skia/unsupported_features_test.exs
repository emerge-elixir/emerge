defmodule EmergeSkia.UnsupportedFeaturesTest do
  use ExUnit.Case
  use Emerge.UI
  import ExUnit.CaptureLog
  alias Emerge.Config
  alias Emerge.TestSupport.Headless
  alias EmergeSkia.Native

  test "four-key drivers keep the policy on the chosen occurrence through interruption and withdrawal" do
    for policy <- [:reject, :warn_and_skip],
        kind <- [:wrapped_row, :paragraph, :text_column, :slider],
        vertical <- [false, true],
        cross <- [false, true] do
      tag = inspect({policy, kind, vertical, cross})
      {:ok, r} = EmergeSkia.start(put_in(config(policy).output.frame_message, tag))
      {driver, consumer} = if vertical, do: {&height/1, &width/1}, else: {&width/1, &height/1}
      rail = el([height(px(2)), Background.color(:red)], none())
      thumb = el([width(px(4)), height(px(4))], none())

      cells =
        for id <- 1..8 do
          el(
            [
              key(id),
              driver.(px(4)),
              consumer.(px(2)),
              Background.color(:blue) | if(kind == :paragraph, do: [align_left()], else: [])
            ],
            none()
          )
        end

      scene = fn goal, moving ->
        keys =
          if moving,
            do:
              Animation.animate(
                Enum.map([px(8), fill(), px(4), fill()], &[driver.(&1)]),
                2000,
                :linear,
                :loop
              ),
            else: driver.(fill())

        change = Animation.change([consumer.(goal)], 800, :linear)
        attrs = [keys, if(cross, do: consumer.(content()), else: change)]

        card =
          case kind do
            :slider ->
              Input.slider(
                [Slider.config(track: rail, filled_track: rail, thumb: thumb) | attrs],
                0.5
              )

            :wrapped_row ->
              wrapped_row(attrs, cells)

            :paragraph ->
              paragraph(attrs, cells)

            :text_column ->
              text_column(attrs, cells)
          end

        row([driver.(px(60)), if(cross, do: change, else: consumer.(px(60)))], [card])
      end

      try do
        Enum.reduce(
          [{px(20), true}, {content(), true}, {px(24), true}, {px(24), false}],
          nil,
          fn {target, moving}, state ->
            tree = scene.(target, moving)

            {next, projected} =
              if state,
                do: EmergeSkia.patch_tree(r, state, tree),
                else: EmergeSkia.upload_tree(r, tree)

            if moving, do: assert_receive({^tag, %VideoInterop.Frame{}}, 1500)
            [child] = projected.children
            assert Map.has_key?(child.attrs, :animate) == moving
            assert Map.has_key?(child.attrs, :animate_change) == not cross
            assert Map.has_key?(projected.attrs, :animate_change) == cross
            next
          end
        )
      after
        EmergeSkia.stop(r)
      end
    end
  end

  test "projected feedback keeps both regular declarations and the moving offer" do
    for policy <- [:reject, :warn_and_skip], numeric <- [false, true] do
      r = start(config(policy))
      host = Animation.animate([[width(px(60))], [width(px(80))]], 400, :linear, :loop)
      red = Animation.animate([[width(px(4))], [width(fill())]], 200, :linear)

      blue =
        if numeric,
          do:
            Animation.animate(
              [[width(px(20)), height(px(2))], [width(fill()), height(px(6))]],
              400,
              :linear,
              :loop
            ),
          else: Animation.animate([[width(px(20))], [width(fill())]], 400, :linear, :loop)

      tree =
        row([width(px(60)), height(px(24)) | if(numeric, do: [], else: [host])], [
          el(
            [
              width(fill()),
              height(px(4)),
              red,
              Background.color(:red) | if(numeric, do: [], else: [rotate(15), scale(1.25)])
            ],
            none()
          ),
          el(
            [
              blue,
              width(fill()),
              height(px(6)),
              Background.color(:blue) | if(numeric, do: [rotate(15)], else: [])
            ],
            none()
          )
        ])

      {_, projected} = EmergeSkia.upload_tree(r, tree)
      assert projected.attrs[:animate] == tree.attrs[:animate]

      assert Enum.map(projected.children, & &1.attrs.animate) ==
               Enum.map(tree.children, & &1.attrs.animate)

      pixels =
        EmergeSkia.TreeRenderer.render_to_pixels(
          tree,
          [width: 60, height: 24, otp_app: :emerge],
          5000
        )

      assert byte_size(pixels) == 60 * 24 * 4
    end
  end

  defp config(policy, fonts \\ []) do
    %Config{
      output: %Config.Headless{target: self(), size: {60, 24}},
      renderer: [api: :raster, unsupported_features: policy],
      assets: [otp_app: :emerge, fonts: fonts]
    }
  end

  defp start(cfg) do
    {:ok, r} = EmergeSkia.start(cfg)
    on_exit(fn -> EmergeSkia.stop(r) end)
    r
  end

  defp assert_skip(feature, fun) do
    {result, log} = with_log([level: :warning], fun)
    assert log =~ "skipping unsupported Animation.#{feature}/"
    result
  end

  defp upload_skipping(renderer, tree, feature) do
    assert_skip(feature, fn -> EmergeSkia.upload_tree(renderer, tree) end)
  end

  defp shown(color, msg) do
    Input.button(
      [
        key(:button),
        width(fill()),
        height(fill()),
        Background.color(color),
        Event.on_press(msg),
        Interactive.mouse_over([Font.underline()]),
        Event.on_mouse_move(:move)
      ],
      none()
    )
  end

  defp video_overlay do
    overlay = el([width(px(60)), height(px(24)), Event.on_press(:overlay)], none())

    el = video([key(:video), Nearby.in_front(overlay)], :feed)
    %{el | attrs: Map.put(el.attrs, :image_size, {0, 0})}
  end

  test "alignment remains a placement attribute, not a discrete keyframe" do
    loop = Animation.animate([[align_left()], [align_right()]], 100, :linear, :loop)

    assert_raise ArgumentError, ~r/only supports animatable attributes; got :align_x/, fn ->
      el([loop], text("Aligned"))
    end
  end

  test "an upward forecast never borrows a third or Nearby edge; keep the legal fixed pair after projection" do
    run = Animation.animate([[width(px(40))], [width(fill())]], 600, :linear, :loop)
    child = el([height(px(10)), run, Event.on_click(:owner)], none())
    fill = el([width(fill()), height(px(10))], none())

    make = fn attrs, kids ->
      row(
        [
          width(px(60)),
          height(px(10)),
          Animation.animate([[width(px(200))], [width(content())]], 300, :linear) | attrs
        ],
        kids
      )
    end

    extra =
      el(
        [
          width(px(5)),
          height(px(10)),
          Animation.animate([[Transform.alpha(1.0)], [Transform.alpha(0.5)]], 300, :linear)
        ],
        none()
      )

    for {attrs, kids} <- [
          {[], [child, fill, extra]},
          {[Nearby.in_front(extra)], [fill, child]},
          {[], [child, child]}
        ] do
      tree = make.(attrs, kids)
      strict = start(config(:reject))

      assert_raise RuntimeError, ~r/renderer_upload failed:/, fn ->
        EmergeSkia.upload_tree(strict, tree)
      end

      skip = start(config(:warn_and_skip))
      {_, assigned} = upload_skipping(skip, tree, :animate)
      refute assigned.attrs[:animate]
      assert assigned.attrs.width == {:px, 60}
      assert Enum.any?(assigned.children, &(&1.attrs[:on_click] == {self(), :owner}))

      case assigned do
        %{children: [first, _, last]} ->
          refute first.attrs[:animate]
          assert last.attrs[:animate]

        %{nearby: [_]} ->
          assert List.last(assigned.children).attrs[:animate]
          assert elem(hd(assigned.nearby), 1).attrs[:animate]

        _ ->
          assert Enum.all?(assigned.children, &is_nil(&1.attrs[:animate]))
      end
    end
  end

  test "a symbolic inner size skips the whole parent distribution policy, not the cell or its listener" do
    cell = fn inner ->
      el(
        [width(fill()), height(px(10)), Event.on_click(:cell)],
        el([width(inner), height(px(10))], none())
      )
    end

    tree =
      row(
        [
          width(px(80)),
          height(px(10)),
          Animation.animate([[width(content())], [width(px(60))]], 500, :linear)
        ],
        [cell.(px(15)), cell.(fill())]
      )

    strict = start(config(:reject))
    permissive = start(config(:warn_and_skip))

    assert_raise RuntimeError, ~r/two independent fill cells/, fn ->
      EmergeSkia.upload_tree(strict, tree)
    end

    assert capture_log(fn ->
             {_, projected} = EmergeSkia.upload_tree(permissive, tree)
             refute Map.has_key?(projected.attrs, :animate)
             assert projected.attrs.width == {:px, 80}
             assert [a, b] = projected.children

             assert a.attrs.width == :fill and b.attrs.on_click == {self(), :cell} and
                      hd(b.children).attrs.width == :fill
           end) =~ "Animation.animate"
  end

  test "a finite literal child cannot masquerade as the independent loop of a content parent" do
    parent = Animation.animate([[width(px(40))], [width(content())]], 300, :linear)
    child = Animation.animate([[width(px(10))], [width(px(30))]], 600, :linear)

    doc =
      row([width(px(20)), height(px(10)), parent], [
        el([width(px(10)), height(px(10)), child, Event.on_click(:leaf)], none())
      ])

    strict = start(config(:reject))
    permissive = start(config(:warn_and_skip))

    assert_raise RuntimeError, ~r/content parent requires one ordinary looping pixel leaf/, fn ->
      EmergeSkia.upload_tree(strict, doc)
    end

    assert capture_log(fn ->
             {_, result} = EmergeSkia.upload_tree(permissive, doc)
             refute Map.has_key?(result.attrs, :animate)
             assert result.attrs.width == {:px, 20}
             assert hd(result.children).attrs.animate == hd(doc.children).attrs.animate
             assert hd(result.children).attrs.on_click == {self(), :leaf}
           end) =~ "Animation.animate"
  end

  test "out-of-scope foreign loops keep all eligible finite peers in either order" do
    cell = fn repeat ->
      el(
        [
          width(px(4)),
          height(px(10)),
          Event.on_click(:leaf),
          Animation.animate([[width(px(40))], [width(fill())]], 600, :linear, repeat)
        ],
        none()
      )
    end

    for {finite, loops} <- [{33, 1}, {2, 2}], reverse <- [false, true] do
      list = List.duplicate(cell.(:once), finite) ++ List.duplicate(cell.(:loop), loops)
      kids = if reverse, do: Enum.reverse(list), else: list
      doc = row([width(px(600)), height(px(10))], kids)
      strict = start(config(:reject))
      permissive = start(config(:warn_and_skip))

      assert_raise RuntimeError, ~r/regular fill width requires passive allocation peers/, fn ->
        EmergeSkia.upload_tree(strict, doc)
      end

      assert capture_log(fn ->
               {_, pool} = EmergeSkia.upload_tree(permissive, doc)

               for {old, new} <- Enum.zip(kids, pool.children) do
                 spec = Emerge.Engine.AttrValidation.normalize_animation!(old.attrs.animate)

                 if spec.repeat == :loop,
                   do: refute(Map.has_key?(new.attrs, :animate)),
                   else: assert(new.attrs.animate == old.attrs.animate)

                 assert new.attrs.on_click == {self(), :leaf} and new.attrs.width == {:px, 4}
               end
             end) =~ "Animation.animate"
    end
  end

  test "a thirty-third competing upward clock does not partially install the group" do
    parent = Animation.animate([[width(px(600))], [width(content())]], 300, :linear)
    loop = Animation.animate([[width(px(40))], [width(fill())]], 600, :linear, :loop)
    leaf = el([width(px(4)), height(px(10)), loop, Event.on_click(:leaf)], none())

    legal =
      el(
        [
          width(px(10)),
          height(px(10)),
          Animation.animate([[Transform.alpha(1.0)], [Transform.alpha(0.5)]], 500, :linear)
        ],
        none()
      )

    doc =
      column([width(px(600)), height(px(20))], [
        row([width(fill()), height(px(10)), parent], List.duplicate(leaf, 33)),
        legal
      ])

    strict = start(config(:reject))
    permissive = start(config(:warn_and_skip))
    assert_raise RuntimeError, ~r/content parent/, fn -> EmergeSkia.upload_tree(strict, doc) end

    assert capture_log(fn ->
             {_, projected} = EmergeSkia.upload_tree(permissive, doc)
             [pool, sibling] = projected.children
             assert pool.attrs.width == :fill
             refute Map.has_key?(pool.attrs, :animate)
             assert length(pool.children) == 33

             assert Enum.all?(pool.children, fn c ->
                      c.attrs.width == {:px, 4} and c.attrs.on_click == {self(), :leaf} and
                        not Map.has_key?(c.attrs, :animate)
                    end)

             assert sibling.attrs.animate == legal.attrs.animate
           end) =~ "Animation.animate"
  end

  test "captured paint transforms and disjoint focus ink survive full and sparse projection" do
    make = fn angle, enter ->
      el(
        [
          width(px(24)),
          height(px(12)),
          Background.color(:red),
          Border.width(2),
          Animation.change([Transform.rotate(angle)], 300, :linear),
          Animation.change([Transform.scale(1.5)], 600, :ease_in),
          Animation.animate([[Transform.move_y(2)], [Transform.move_y(12)]], 800, :linear),
          Interactive.focused([Border.color(:green), Transform.alpha(0.5)]),
          Event.on_click(:box)
        ] ++
          if(enter,
            do: [
              Animation.animate_enter(
                [
                  [Transform.rotate(0), Transform.scale(1)],
                  [Transform.rotate(60), Transform.scale(2)]
                ],
                400,
                :linear
              )
            ],
            else: []
          ),
        none()
      )
    end

    for policy <- [:reject, :warn_and_skip] do
      r = start(config(policy))
      cold = make.(90, true)
      {state, kept} = EmergeSkia.upload_tree(r, cold)
      assert kept.attrs == cold.attrs
      next = make.(180, false)
      {_, kept} = EmergeSkia.patch_tree(r, state, next)
      assert kept.attrs == next.attrs
    end

    # Detached render has no mount or change clock: regular row zero over the authored targets.
    opts = [otp_app: :emerge, width: 60, height: 24]

    plain =
      el(
        [
          width(px(24)),
          height(px(12)),
          Background.color(:red),
          Border.width(2),
          Transform.rotate(90),
          Transform.scale(1.5),
          Transform.move_y(2)
        ],
        none()
      )

    for render <- [
          &EmergeSkia.TreeRenderer.render_to_pixels/3,
          &EmergeSkia.TreeRenderer.render_to_png/3
        ] do
      assert render.(make.(90, true), opts, 5000) == render.(plain, opts, 5000)
    end
  end

  defp assert_kept(tree) do
    for policy <- [:reject, :warn_and_skip] do
      {_, kept} = EmergeSkia.upload_tree(start(config(policy)), tree)
      assert Map.delete(kept.attrs, :__attrs_hash) == Map.delete(tree.attrs, :__attrs_hash)
    end
  end

  test "focus can mask the regular border color after a paired entrance" do
    enter = Animation.animate_enter([[Transform.rotate(0)], [Transform.rotate(45)]], 400, :linear)

    card =
      el(
        [
          width(px(16)),
          height(px(10)),
          Border.width(2),
          Animation.change([Transform.rotate(90)], 600, :ease_in),
          Animation.animate([[Border.color(:red)], [Border.color(:blue)]], 800, :linear),
          enter,
          Interactive.focused([Border.color(:green)]),
          Event.on_click(:card)
        ],
        none()
      )

    assert_kept(card)
  end

  test "a pressed color can mask captured ink without removing the turn handoff" do
    tree =
      el(
        [
          width(px(12)),
          height(px(12)),
          Event.on_click(:box),
          Interactive.mouse_down([Background.color(:red)]),
          Animation.animate_enter(
            [
              [Background.color(:green), Transform.rotate(10)],
              [Background.color(:blue), Transform.rotate(30)]
            ],
            400,
            :linear
          ),
          Animation.change([Transform.rotate(90)], 300, :linear)
        ],
        none()
      )

    assert_kept(tree)
  end

  test "a dimension entrance cannot take over an uncaptured axis or a paint change" do
    for {axes, targets} <- [
          {[&height/1], [width(px(20))]},
          {[&width/1], [height(px(20))]},
          {[&height/1], [height(px(20)), Transform.alpha(1.0)]},
          {[&width/1], [width(px(20)), Transform.alpha(1.0)]},
          {[&width/1, &height/1], [width(px(20)), height(px(20)), Transform.alpha(1.0)]}
        ] do
      # Animation.change already declares the target dimension.
      fixed = Keyword.drop(Enum.map(axes, & &1.(px(12))), Keyword.keys(targets))

      card =
        el(
          fixed ++
            [
              Animation.animate_enter(
                Enum.map([6, 12], fn n -> Enum.map(axes, & &1.(px(n))) end),
                400,
                :linear
              ),
              Animation.animate([[Transform.move_x(1)], [Transform.move_x(12)]], 800, :linear),
              Animation.change(targets, 600, :linear),
              Event.on_click(:card)
            ],
          none()
        )

      strict = start(config(:reject))

      assert_raise RuntimeError, ~r/unsupported composition/, fn ->
        EmergeSkia.upload_tree(strict, card)
      end

      skip = start(config(:warn_and_skip))

      assert capture_log(fn ->
               {_, kept} = EmergeSkia.upload_tree(skip, card)

               assert Map.delete(kept.attrs, :__attrs_hash) ==
                        Map.drop(card.attrs, [:__attrs_hash, :animate_enter])
             end) =~ "Animation.animate_enter"
    end
  end

  test "a paired font color clock survives a matching focus style" do
    regular = Animation.animate([[Font.color(:red)], [Font.color(:blue)]], 800, :linear)

    card =
      el(
        [
          Animation.change([width(px(20)), height(px(8))], 400, :linear),
          regular,
          Interactive.mouse_over([Background.color(:green)]),
          Interactive.focused([Font.color(:white)]),
          Event.on_click(:card)
        ],
        none()
      )

    assert_kept(card)
  end

  test "a mixed change without a matching allocation site is refused or skipped as a unit" do
    strict = start(config(:reject))
    skip = start(config(:warn_and_skip))

    card =
      el(
        [
          Animation.change([width(fill()), height(px(60))], 300, :ease_out),
          Event.on_click(:card)
        ],
        none()
      )

    assert_raise RuntimeError, ~r/fill-width change requires/, fn ->
      EmergeSkia.upload_tree(strict, card)
    end

    assert_raise RuntimeError, ~r/fill-width change requires/, fn ->
      EmergeSkia.TreeRenderer.render_to_pixels(
        card,
        [otp_app: :emerge, width: 120, height: 120],
        5000
      )
    end

    assert capture_log(fn ->
             {_, kept} = EmergeSkia.upload_tree(skip, card)
             refute Map.has_key?(kept.attrs, :animate_change)

             assert {kept.attrs.width, kept.attrs.height, kept.attrs.on_click} ==
                      {fill(), px(60), {self(), :card}}
           end) =~ "Animation.change"
  end

  test "a regular paint clock doesn't admit a partially supported change group" do
    regular = Animation.animate([[Transform.move_x(0)], [Transform.move_x(8)]], 500, :linear)

    card =
      el(
        [
          Animation.change([width(px(20)), height(fill())], 600, :linear),
          regular,
          Event.on_click(:card)
        ],
        none()
      )

    strict = start(config(:reject))

    assert_raise RuntimeError, ~r/group size requires a literal pixel dimension/, fn ->
      EmergeSkia.upload_tree(strict, card)
    end

    skip = start(config(:warn_and_skip))

    assert capture_log(fn ->
             {_, kept} = EmergeSkia.upload_tree(skip, card)
             refute Map.has_key?(kept.attrs, :animate_change)
             assert kept.attrs.animate == card.attrs.animate

             assert {kept.attrs.width, kept.attrs.height, kept.attrs.on_click} ==
                      {{:px, 20}, fill(), {self(), :card}}
           end) =~ "Animation.change"
  end

  test "an oversized disjoint fill pool keeps the alpha, plain share, listener and a legal sibling change" do
    ink = Animation.animate([[Transform.alpha(1.0)], [Transform.alpha(0.5)]], 500, :linear)

    candidate =
      el([Animation.change([width(fill(3))], 800, :linear), ink, Event.on_click(:click)], none())

    peer = el([Animation.change([width(fill())], 600, :ease_in)], none())

    tree =
      row([width(px(80)), height(fill())], [
        candidate,
        peer | List.duplicate(el([width(px(1))], none()), 7)
      ])

    strict = start(config(:reject))
    permissive = start(config(:warn_and_skip))

    assert_raise RuntimeError, ~r/disjoint fill change supports at most eight/, fn ->
      EmergeSkia.upload_tree(strict, tree)
    end

    assert capture_log(fn ->
             {_, %{children: [changed, sibling | _]}} = EmergeSkia.upload_tree(permissive, tree)
             refute Map.has_key?(changed.attrs, :animate_change)
             assert changed.attrs.animate == candidate.attrs.animate

             assert changed.attrs.width == candidate.attrs.width and
                      changed.attrs.on_click == {self(), :click}

             assert sibling.attrs.animate_change == peer.attrs.animate_change
           end) =~ "Animation.change"
  end

  test "unqualified rail width skips the whole table, but keeps the plain rail and click" do
    strict = start(config(:reject))
    permissive = start(config(:warn_and_skip))

    run =
      Animation.animate(
        [[width(px(5)), Transform.alpha(0.5)], [width(px(65_537)), Transform.alpha(1.0)]],
        500,
        :linear
      )

    rail = el([height(px(6)), Background.color(:red), run, Event.on_click(:rail)], none())
    tree = Input.slider([width(fill()), Slider.config(track: rail)], 0.0)

    assert_raise RuntimeError, ~r/slider owns track widths/, fn ->
      EmergeSkia.upload_tree(strict, tree)
    end

    assert capture_log(fn ->
             {_, %{children: [projected | _]}} = EmergeSkia.upload_tree(permissive, tree)
             refute Map.has_key?(projected.attrs, :animate)
             assert projected.attrs.background == rail.attrs.background
             assert projected.attrs.on_click == {self(), :rail}
           end) =~ "Animation.animate"
  end

  test "a regular font-size table keeps its live clock and listener in both modes" do
    strict = start(config(:reject))
    permissive = start(config(:warn_and_skip))

    tree =
      el(
        [
          Font.size(12),
          Event.on_press(:font),
          Animation.animate(
            [[Font.size(24), Font.letter_spacing(1)], [Font.size(36), Font.letter_spacing(2)]],
            500,
            :linear
          )
        ],
        text("Type")
      )

    for r <- [strict, permissive] do
      {_, projected} = EmergeSkia.upload_tree(r, tree)
      assert Map.has_key?(projected.attrs, :animate)
      assert projected.attrs.font_size == 12
      assert projected.attrs.on_press == {self(), :font}
    end
  end

  test "policy belongs to the session; warnings are deduplicated across callers, raw EMRG stays strict" do
    permissive = start(config(:warn_and_skip))
    strict = start(%{config(:reject) | renderer: [api: :raster]})
    tree = row([width(fill()), height(fill())], [video_overlay(), shown(:red, :ok)])

    motion =
      Animation.animate(
        [[width(px(5)), Transform.move_x(20)], [width(fill()), Transform.move_x(40)]],
        100,
        :linear
      )

    unsupported = el([width(px(12)), motion], none())

    log =
      capture_log(fn ->
        1..4
        |> Task.async_stream(fn _ ->
          EmergeSkia.FeatureProjection.project(permissive, unsupported)
        end)
        |> Enum.each(fn {:ok, projected} ->
          refute Map.has_key?(projected.attrs, :animate)
        end)

        {_, assigned} = EmergeSkia.upload_tree(permissive, tree)
        assert %{key: :button, attrs: attrs} = List.last(assigned.children)
        assert Map.has_key?(attrs, :on_mouse_move)
        assert Map.has_key?(attrs, :on_press)
        assert Map.has_key?(attrs, :mouse_over)
        Headless.pixels()
      end)

    refute log =~ "Event.on_mouse_move/1"

    assert length(String.split(log, "Animation.animate/4")) == 2
    refute log =~ "video/2"
    refute log =~ "Interactive.mouse_over/1"

    {_, assigned} = EmergeSkia.upload_tree(strict, tree)
    assert [%{type: :video}, _] = assigned.children
    {raw, _, _} = Emerge.Engine.encode_full(Emerge.Engine.diff_state_new(), tree)
    assert {:ok, _} = Native.tree_upload(Native.tree_new(), raw)

    {bad, _, _} = Emerge.Engine.encode_full(Emerge.Engine.diff_state_new(), unsupported)
    assert {:error, reason} = Native.tree_upload(Native.tree_new(), bad)
    assert reason =~ "unsupported animation keyframe field"
    assert {:error, ^reason} = Native.renderer_upload(start(config(:warn_and_skip)), bad)
  end

  test "routed video respects installed capabilities, preserves sibling identity and installs new callbacks" do
    {pid, r} =
      Headless.mount(
        {60, 24},
        fn -> row([width(fill()), height(fill())], [video_overlay(), shown(:red, :first)]) end,
        [],
        unsupported_features: :warn_and_skip
      )

    red = Headless.pixels()
    assert binary_part(red, 0, 4) == <<255, 0, 0, 255>>
    old = Headless.accepted_state(pid, 1)
    assert length(old.vdom.children) == 2
    button = List.last(old.vdom.children)
    assert map_size(old.event_registry) == 2
    press(r)
    assert_receive {:application, :overlay}
    target = self()

    log =
      capture_log(fn ->
        send(
          pid,
          {:scene,
           fn ->
             send(target, :invalid_scene)
             row([], [video_overlay(), %{shown(:blue, :invalid) | key: :video}])
           end}
        )

        assert_receive :invalid_scene
        assert Headless.accepted_state(pid, 1).accepted == old.accepted
        assert {:ok, ^red} = EmergeSkia.render_to_pixels(r)
        press(r)
        assert_receive {:application, :overlay}
      end)

    assert log =~ "duplicate explicit key"

    send(
      pid,
      {:scene,
       fn ->
         row([width(fill()), height(fill())], [shown(:blue, :second), video([key(:video)], :feed)])
       end}
    )

    Headless.pixels_matching(&(&1 == :binary.copy(<<0, 0, 255, 255>>, 60 * 24)))
    new = Headless.accepted_state(pid, 2)
    assert length(new.vdom.children) == 2
    updated = hd(new.vdom.children)
    assert updated.id == button.id
    assert map_size(new.event_registry) == 1
    press(r)
    assert_receive {:application, :second}
    send(pid, {:scene, fn -> video([], :feed) end})
    assert Headless.pixels_matching(&(&1 == :binary.copy(<<0, 0, 0, 0>>, 60 * 24)))
    assert Headless.accepted_state(pid, 3).event_registry == %{}
    press(r)
    refute_receive {:application, _}, 50
  end

  defp press(r) do
    for phase <- [:press, :release], do: assert(:ok == Headless.button(r, phase, 4.0, 4.0))
  end

  test "invalid and over-limit edits leave accepted pixels and revision usable" do
    r = start(config(:warn_and_skip))
    {state, _} = EmergeSkia.upload_tree(r, shown(:red, :old))
    red = Headless.pixels()
    assert binary_part(red, 0, 4) == <<255, 0, 0, 255>>
    skipped = video_overlay()
    malformed = %{skipped | nearby: [{:in_front, %{text("x") | attrs: %{content: <<255>>}}}]}

    assert_raise RuntimeError, ~r/invalid UTF-8/, fn ->
      EmergeSkia.patch_tree(r, state, malformed)
    end

    assert_raise ArgumentError, ~r/duplicate explicit key/, fn ->
      EmergeSkia.patch_tree(r, state, row([], [skipped, %{shown(:red, :ok) | key: :video}]))
    end

    bad = shown(:red, :ok)

    assert_raise ArgumentError, fn ->
      EmergeSkia.patch_tree(r, state, %{bad | attrs: Map.put(bad.attrs, :on_mouse_move, :bad)})
    end

    assert_raise KeyError, fn ->
      EmergeSkia.patch_tree(r, state, %{bad | attrs: Map.put(bad.attrs, :unknown_field, 99)})
    end

    assert_raise RuntimeError, ~r/device range/, fn ->
      EmergeSkia.patch_tree(r, state, el([width(px(1.0e100)), Interactive.focused([])], none()))
    end

    assert_raise ArgumentError, ~r/invalid virtual key/, fn ->
      EmergeSkia.patch_tree(r, state, el([Event.virtual_key(tap: {:text, <<255>>})], none()))
    end

    many_editors = column([Interactive.focused([])], List.duplicate(Input.multiline([], ""), 24))

    assert_raise RuntimeError, ~r/exceeds storage limit/, fn ->
      EmergeSkia.patch_tree(r, state, many_editors)
    end

    assert {:ok, ^red} = EmergeSkia.render_to_pixels(r)
    {next, _} = EmergeSkia.patch_tree(r, state, shown(:blue, :new))
    assert elem(next.accepted, 1) == 2
    assert Headless.pixels_matching(&(&1 != red))
  end

  test "policy is explicit, startup-only and limited to retained sessions" do
    strict = Config.Normalize.config!(config(:reject))
    skip = Config.Normalize.config!(config(:warn_and_skip))
    assert_raise ArgumentError, ~r/startup-only/, fn -> Config.Changes.validate!(strict, skip) end

    assert_raise ArgumentError, ~r/unsupported_features/, fn ->
      EmergeSkia.start(config(:ignore))
    end

    prime = %{skip.output | frames: %Config.PrimeFrames{}}

    assert_raise ArgumentError, ~r/:warn_and_skip requires/, fn ->
      EmergeSkia.start(%{skip | output: prime})
    end
  end

  test "a mixed unsupported regular policy never becomes a partial movement" do
    motion =
      Animation.animate(
        [[width(px(5)), Transform.move_x(20)], [width(fill()), Transform.move_x(40)]],
        100,
        :linear
      )

    tree =
      el(
        [width(px(12)), height(px(10)), Background.color(:red), Event.on_click(:click), motion],
        none()
      )

    strict = start(config(:reject))

    assert_raise RuntimeError, ~r/unsupported animation keyframe field/, fn ->
      EmergeSkia.upload_tree(strict, tree)
    end

    permissive = start(config(:warn_and_skip))

    assert capture_log(fn ->
             {_, assigned} = EmergeSkia.upload_tree(permissive, tree)
             assert %{width: {:px, 12}, on_click: _} = assigned.attrs
             refute Map.has_key?(assigned.attrs, :animate)
             frame = Headless.pixels()
             assert binary_part(frame, 0, 4) == <<255, 0, 0, 255>>
             assert binary_part(frame, 20 * 4, 4) == <<0, 0, 0, 0>>
           end) =~ "skipping unsupported"
  end

  test "a fill-sized regular pool cannot inherit an offer through a split, Nearby or dependent wrapper" do
    strict = start(config(:reject))
    permissive = start(config(:warn_and_skip))
    run = Animation.animate([[width(px(5))], [width(fill())]], 300, :linear)
    child = el([width(px(9)), height(fill()), Event.on_click(:click), run], none())

    pool =
      row([width(fill()), height(px(10))], [child, el([width(fill()), height(fill())], none())])

    parent_run = Animation.animate([[Transform.move_x(1)], [Transform.move_x(4)]], 300, :linear)

    assert_skip(:animate, fn ->
      for {tree, slot} <- [
            {row([width(px(60))], [pool]), :child},
            {el([width(content())], pool), :child},
            {el([width(fill()), rotate(10)], pool), :child},
            {el([width(fill()), scale(2)], pool), :child},
            {el([width(fill()), scrollbar_x()], pool), :child},
            {el([width(fill()), parent_run], pool), :child},
            {el([width(fill()), Nearby.in_front(pool)], none()), :nearby}
          ] do
        assert_raise RuntimeError, ~r/renderer_upload failed:/, fn ->
          EmergeSkia.upload_tree(strict, tree)
        end

        projected = EmergeSkia.FeatureProjection.project(permissive, tree)
        assert projected.attrs == tree.attrs

        kept =
          case slot do
            :child ->
              hd(projected.children)

            :nearby ->
              {_, e} = hd(projected.nearby)
              e
          end

        assert %{attrs: %{width: {:px, 9}, on_click: _} = attrs} = hd(kept.children)
        refute Map.has_key?(attrs, :animate)
      end
    end)
  end

  test "a rapidly changing offer cannot add an endpoint scan across passive peers" do
    parent = Animation.animate([[width(px(40))], [width(px(60))]], 400, :linear)
    child = Animation.animate([[width(px(8))], [width(fill())]], 200, :linear)
    owner = el([width(px(9)), height(fill()), Event.on_click(:click), child], none())
    peer = el([width(fill()), height(fill())], none())
    tree = row([width(fill()), height(fill()), parent], [owner, peer, peer])

    assert_raise RuntimeError,
                 ~r/moving regular length pool supports at most one passive peer/,
                 fn -> EmergeSkia.upload_tree(start(config(:reject)), tree) end

    {_, assigned} = upload_skipping(start(config(:warn_and_skip)), tree, :animate)
    assert assigned.attrs.animate == tree.attrs.animate
    assert [%{attrs: %{width: {:px, 9}, on_click: _} = attrs}, _, _] = assigned.children
    refute Map.has_key?(attrs, :animate)
  end

  test "a joint fill restart is bounded without dropping the unrelated parent motion or listener" do
    reset = Animation.animate([[width(fill())], [width(fill(3))]], 500, :linear, 2)
    slow = Animation.animate([[width(px(5))], [width(fill())]], 1200, :linear)
    moving = Animation.animate([[width(px(40))], [width(px(60))]], 800, :linear)
    first = el([width(px(10)), height(fill()), Event.on_click(:first), reset], none())
    second = el([width(px(5)), height(fill()), slow], none())
    peer = el([width(fill()), height(fill())], none())

    for {extra, peers} <- [{[], 7}, {[moving], 0}] do
      tree =
        row([width(px(60)), height(px(10)) | extra], [first, second | List.duplicate(peer, peers)])

      assert_raise RuntimeError,
                   ~r/repeating fill starts require a stationary pool with at most eight direct children/,
                   fn -> EmergeSkia.upload_tree(start(config(:reject)), tree) end

      {_, kept} = upload_skipping(start(config(:warn_and_skip)), tree, :animate)
      assert kept.attrs[:animate] == tree.attrs[:animate]
      assert %{attrs: %{width: {:px, 10}, on_click: _} = plain} = hd(kept.children)
      refute Map.has_key?(plain, :animate)
    end
  end

  test "a symbolic main-axis table needs the viewport itself, not just another definite offer" do
    strict = start(config(:reject))

    widget = fn keys ->
      parent = Animation.animate(Enum.map(keys, &[width(&1)]), 300, :linear)
      child = Animation.animate([[width(px(6))], [width(fill())]], 600, :linear)

      row([width(px(45)), height(px(10)), parent, Event.on_click(:parent)], [
        el([width(px(6)), height(fill()), child], none()),
        el([width(fill()), height(fill())], none())
      ])
    end

    bad_root = widget.([content(), px(20)])
    nested = widget.([fill(), px(20)])

    for {tree, nested?} <- [
          {bad_root, false},
          {%{nested | children: [hd(nested.children), el([width(fill())], text("dependent"))]},
           false},
          {widget.([px(20), fill(2)]), false},
          {el([width(px(60))], nested), true}
        ] do
      assert_raise RuntimeError, ~r/renderer_upload failed:/, fn ->
        EmergeSkia.upload_tree(strict, tree)
      end

      {_, projected} = upload_skipping(start(config(:warn_and_skip)), tree, :animate)
      kept = if nested?, do: hd(projected.children), else: projected
      assert %{width: {:px, 45}, on_click: _} = kept.attrs
      refute Map.has_key?(kept.attrs, :animate)
      assert hd(kept.children).attrs.animate == hd(nested.children).attrs.animate
    end
  end

  test "skipping a scroll port's size clock preserves independent material and interaction ink" do
    run =
      Animation.animate(
        [[Background.color(:red)], [Background.color(gradient([:red, :blue]))]],
        400,
        :linear
      )

    attrs = [
      Animation.change([width(px(40))], 400, :linear),
      height(px(24)),
      run,
      Interactive.mouse_over([Border.color(:cyan)]),
      Border.width(2),
      Event.on_click(:ink)
    ]

    assert_kept(el(attrs, none()))
    tree = el([scrollbar_y() | attrs], none())

    assert_raise RuntimeError, ~r/renderer_upload failed:/, fn ->
      EmergeSkia.upload_tree(start(config(:reject)), tree)
    end

    {_, assigned} = upload_skipping(start(config(:warn_and_skip)), tree, :change)
    refute Map.has_key?(assigned.attrs, :animate_change)
    assert assigned.attrs.animate == tree.attrs.animate
    assert %{width: {:px, 40}, scrollbar_y: true, on_click: _, mouse_over: _} = assigned.attrs
  end

  test "regular font metrics pair with paint and literal changes, not a content target" do
    run =
      Animation.animate(
        [
          [Font.color(gradient([:red, :green])), Font.size(12)],
          [Font.color(gradient([:blue, :white])), Font.size(16)]
        ],
        400,
        :linear
      )

    build = fn targets ->
      el(
        [
          Animation.change(targets, 400, :linear),
          run,
          Interactive.mouse_over([Font.color(:cyan)])
        ],
        text("Ink")
      )
    end

    assert_kept(build.([Transform.alpha(0.5)]))
    assert_kept(build.([height(px(24))]))
    assert_kept(build.([width(px(40)), height(px(24))]))

    for other <- [[], [Transform.alpha(0.5)]] do
      assert_kept(build.([width(px(40)) | other]))
      tree = build.([width(content()) | other])
      strict = start(config(:reject))

      reason =
        if other == [],
          do: ~r/unsupported composition/,
          else: ~r/group size requires a literal pixel dimension/

      assert_raise RuntimeError, reason, fn ->
        EmergeSkia.upload_tree(strict, tree)
      end

      {_, kept} = upload_skipping(start(config(:warn_and_skip)), tree, :change)

      assert Map.delete(kept.attrs, :__attrs_hash) ==
               Map.drop(tree.attrs, [:__attrs_hash, :animate_change])
    end
  end

  test "unqualified material tables are rejected or skipped without changing the base ink" do
    rgb = color_rgb(40, 100, 200)
    source = "test_assets/gradient_mask.svg"

    for {first, last} <- [
          {gradient(List.duplicate(rgb, 257)), gradient(List.duplicate(rgb, 257), 90)},
          {rgb, gradient(List.duplicate(rgb, 257))}
        ] do
      strict = start(config(:reject))
      permissive = start(config(:warn_and_skip))

      tree =
        svg(
          [
            Svg.color(:red),
            Animation.animate([[Svg.color(first)], [Svg.color(last)]], 250, :linear)
          ],
          source
        )

      assert_raise RuntimeError, ~r/material keyframes|gradient|uniform RGB/, fn ->
        EmergeSkia.upload_tree(strict, tree)
      end

      {_, assigned} = upload_skipping(permissive, tree, :animate)
      refute Map.has_key?(assigned.attrs, :animate)
      assert assigned.attrs.svg_color == tree.attrs.svg_color
    end
  end

  test "a regular pixel-size policy on a scrollport keeps its complete track" do
    motion =
      Animation.animate(
        [[width(px(5)), Transform.alpha(0)], [width(px(50)), Transform.alpha(1)]],
        100,
        :linear
      )

    attrs = [scrollbar_x(), width(px(18)), height(px(10)), Background.color(:red), motion]
    tree = el(attrs, none())
    strict = start(config(:reject))

    permissive = start(config(:warn_and_skip))

    for r <- [strict, permissive] do
      {_, assigned} = EmergeSkia.upload_tree(r, tree)
      assert assigned.attrs.animate == tree.attrs.animate
      assert assigned.attrs.scrollbar_x
    end
  end

  test "animation change keeps its target width; supported spacing, virtual keys and adjacent events survive" do
    r = start(config(:warn_and_skip))

    child =
      el(
        [
          Event.virtual_key(tap: {:text, "a"}),
          Event.on_focus(:focus),
          Font.letter_spacing(1),
          Animation.change([width(px(7))], 100, :linear)
        ],
        none()
      )

    {_, assigned} = EmergeSkia.upload_tree(r, child)
    assert %{width: {:px, 7}, on_focus: _, virtual_key: _} = assigned.attrs

    assert assigned.attrs.font_letter_spacing == 1
    assert %{width: %{duration: 100, curve: :linear}} = assigned.attrs.animate_change

    Headless.pixels()
  end

  test "unqualified exit leaves the target, entrance and listener intact" do
    enter = Animation.animate_enter([[Transform.alpha(0)], [Transform.alpha(1)]], 250, :linear)

    exit =
      Animation.animate_exit(
        [[width(px(5)), Transform.alpha(1)], [width(fill()), Transform.alpha(0)]],
        200,
        :linear
      )

    card =
      el(
        [width(px(24)), Background.color(:red), Event.on_click(:saved), enter, exit],
        text("bye")
      )

    tree = row([], [card])
    strict = start(config(:reject))
    permissive = start(config(:warn_and_skip))

    assert_raise RuntimeError, ~r/unsupported live exit/, fn ->
      EmergeSkia.upload_tree(strict, tree)
    end

    {_, assigned} = upload_skipping(permissive, tree, :animate_exit)
    assert [kept] = assigned.children

    assert Map.delete(kept.attrs, :__attrs_hash) ==
             Map.drop(card.attrs, [:__attrs_hash, :animate_exit])
  end

  test "a permissive solid entrance delivers its own ink before releasing to base" do
    renderer = start(config(:warn_and_skip))

    tree =
      el(
        [
          width(px(20)),
          height(px(10)),
          Background.color(:green),
          Animation.animate_enter(
            [[Background.color(:red)], [Background.color(:blue)]],
            250,
            :linear
          )
        ],
        none()
      )

    {_, assigned} = EmergeSkia.upload_tree(renderer, tree)
    assert assigned.attrs.animate_enter == tree.attrs.animate_enter
    assert binary_part(Headless.pixels(), 0, 4) == <<255, 0, 0, 255>>
    Headless.pixels_matching(&(binary_part(&1, 0, 4) == <<0, 255, 0, 255>>))
  end

  # Each renderer needs its own mailbox: a late terminal frame from one policy
  # must not be mistaken for the other policy's first entrance frame.
  for policy <- [:reject, :warn_and_skip] do
    test "#{policy}: a paired entrance hands off to the regular run on binary headless" do
      r = start(config(unquote(policy)))

      tree =
        el(
          [
            width(px(5)),
            height(px(10)),
            Background.color(:red),
            Animation.animate_enter(
              [[Background.color(:blue)], [Background.color(:red)]],
              100,
              :linear
            ),
            Animation.animate([[Transform.move_x(10)], [Transform.move_x(32)]], 220, :linear)
          ],
          none()
        )

      {_, assigned} = EmergeSkia.upload_tree(r, tree)

      assert Map.take(assigned.attrs, [:animate, :animate_enter]) ==
               Map.take(tree.attrs, [:animate, :animate_enter])

      assert binary_part(Headless.pixels(), 0, 4) == <<0, 0, 255, 255>>
      Headless.pixels_matching(&(binary_part(&1, 40, 4) == <<255, 0, 0, 255>>))
      Headless.pixels_matching(&(binary_part(&1, 128, 4) == <<255, 0, 0, 255>>))
    end
  end

  test "a pixel entrance moves its follower before releasing to the authored width" do
    enter = Animation.animate_enter([[width(px(5))], [width(px(25))]], 350, :linear)

    host =
      row([width(px(60)), height(px(10))], [
        el([width(px(30)), height(fill()), Background.color(:red), enter], none()),
        el([width(fill()), height(fill()), Background.color(:blue)], none())
      ])

    for policy <- [:reject, :warn_and_skip] do
      r = start(config(policy))
      {_, assigned} = EmergeSkia.upload_tree(r, host)
      assert hd(assigned.children).attrs.animate_enter

      Headless.pixels_matching(fn p ->
        binary_part(p, 12 * 4, 4) == <<255, 0, 0, 255>> and
          binary_part(p, 24 * 4, 4) == <<0, 0, 255, 255>>
      end)

      Headless.pixels_matching(&(binary_part(&1, 29 * 4, 4) == <<255, 0, 0, 255>>))
    end
  end

  test "a regular width starts at its first row after the mounted entrance" do
    enter = Animation.animate_enter([[height(px(2))], [height(px(8))]], 220, :linear)
    regular = Animation.animate([[width(px(16))], [width(px(36))]], 500, :linear)

    tree =
      row([width(px(50)), height(px(10))], [
        el([width(px(8)), height(px(8)), enter, regular, Background.color(:red)], none()),
        el([width(fill()), height(fill()), Background.color(:blue)], none())
      ])

    for policy <- [:reject, :warn_and_skip] do
      r = start(config(policy))
      {_, assigned} = EmergeSkia.upload_tree(r, tree)
      owner = hd(assigned.children)
      assert owner.attrs.animate_enter && owner.attrs.animate
      Headless.pixels_matching(&(binary_part(&1, 9 * 4, 4) == <<0, 0, 255, 255>>))

      Headless.pixels_matching(fn p ->
        binary_part(p, 20 * 4, 4) == <<255, 0, 0, 255>> and
          binary_part(p, 30 * 4, 4) == <<0, 0, 255, 255>>
      end)

      Headless.pixels_matching(&(binary_part(&1, 35 * 4, 4) == <<255, 0, 0, 255>>))
    end
  end

  for repeat <- [:once, :loop] do
    test "a third slot keeps the standalone #{repeat} literal track but not its unqualified fill peer" do
      children =
        for {goal, key} <- [{fill(), :fill}, {px(24), :literal}] do
          el(
            [
              key(key),
              width(goal),
              height(fill()),
              Animation.animate(
                [[width(px(8))], [width(goal)]],
                900,
                :linear,
                if(key == :literal, do: unquote(repeat), else: :once)
              ),
              Event.on_click(key)
            ],
            none()
          )
        end

      extra = el([key(:extra), width(px(4))], none())

      for kids <- [children ++ [extra], Enum.reverse([extra | children])] do
        tree = row([width(px(60)), height(fill())], kids)

        assert_raise RuntimeError, ~r/finite literal peer/, fn ->
          EmergeSkia.upload_tree(start(config(:reject)), tree)
        end

        {_, projected} = upload_skipping(start(config(:warn_and_skip)), tree, :animate)

        for {old, new} <- Enum.zip(kids, projected.children) do
          want = if old.key == :fill, do: Map.delete(old.attrs, :animate), else: old.attrs
          assert Map.delete(new.attrs, :__attrs_hash) == Map.delete(want, :__attrs_hash)
        end
      end
    end
  end

  for {special, last, error} <- [
        {:turn, 6, ~r/adjacent length keys/},
        {:return, 6, ~r/fill-to-pixel pairs/}
      ] do
    test "a third slot does not admit #{special} sibling keys or remove their ordinary targets" do
      kids =
        for keys <- [
              if(unquote(special) == :turn,
                do: [px(8), fill(), px(unquote(last))],
                else: [fill(3), px(unquote(last))]
              ),
              [px(8), fill()]
            ] do
          run = Animation.animate(Enum.map(keys, &[width(&1)]), 900, :linear)
          el([width(List.last(keys)), height(fill()), Event.on_click(:owner), run], none())
        end

      tree = row([width(px(60)), height(fill())], kids ++ [el([width(px(4))], none())])

      assert_raise RuntimeError, unquote(Macro.escape(error)), fn ->
        EmergeSkia.upload_tree(start(config(:reject)), tree)
      end

      for children <- [tree.children, Enum.reverse(tree.children)] do
        {_, projected} =
          upload_skipping(start(config(:warn_and_skip)), %{tree | children: children}, :animate)

        for {old, new} <- Enum.zip(children, projected.children) do
          # Only the pair-specific policy conflicts. Its plain 6px slot permits
          # the ordinary two-key sibling to run beside it and the 4px peer.
          expected =
            if old.attrs[:width] == px(6), do: Map.delete(old.attrs, :animate), else: old.attrs

          assert Map.delete(new.attrs, :__attrs_hash) == Map.delete(expected, :__attrs_hash)
        end
      end
    end
  end

  test "a loop and finite owners keep their clocks in a wrap with one guaranteed goal line" do
    children =
      for {ms, repeat} <- [{600, :once}, {1000, :once}, {800, :loop}] do
        el(
          [
            width(fill()),
            height(px(10)),
            Event.on_click(ms),
            Animation.animate([[width(px(40))], [width(fill())]], ms, :linear, repeat)
          ],
          none()
        )
      end

    tree = wrapped_row([width(px(90)), spacing_xy(0, 4)], children)

    for policy <- [:warn_and_skip, :reject] do
      {_, accepted} = EmergeSkia.upload_tree(start(config(policy)), tree)
      assert Enum.all?(accepted.children, &Map.has_key?(&1.attrs, :animate))
    end
  end

  test "a wrapped fill clock admits a measured label wrapper but not a width-dependent child" do
    run = Animation.animate([[width(px(10))], [width(fill())]], 600, :linear)
    width_owner = el([width(fill()), height(px(10)), run, Event.on_click(:moving)], none())

    tree =
      wrapped_row([width(px(90))], [
        width_owner,
        el([width(content()), Event.on_click(:label)], el([width(fill())], text("label")))
      ])

    direct = wrapped_row([width(px(90))], [width_owner, el([width(content())], text("label"))])
    strict = start(config(:reject))
    {s, _} = EmergeSkia.upload_tree(strict, direct)

    assert_raise RuntimeError, ~r/fill-width change requires/, fn ->
      EmergeSkia.patch_tree(strict, s, tree)
    end

    {_, %{children: [still, _]}} = EmergeSkia.patch_tree(strict, s, direct)
    assert Map.has_key?(still.attrs, :animate)

    skip = start(config(:warn_and_skip))
    {s, _} = EmergeSkia.upload_tree(skip, direct)
    {s, projected} = assert_skip(:animate, fn -> EmergeSkia.patch_tree(skip, s, tree) end)
    assert [moving, label] = projected.children
    refute Map.has_key?(moving.attrs, :animate)
    assert %{width: :fill, on_click: {_, :moving}} = moving.attrs
    assert %{width: :content, on_click: {_, :label}} = label.attrs
    assert [child] = label.children
    assert child.attrs.width == :fill
    assert hd(child.children).attrs.content == "label"
    {_, %{children: [again, _]}} = EmergeSkia.patch_tree(skip, s, direct)
    assert Map.has_key?(again.attrs, :animate)
  end

  test "a patch cannot turn an independent wrap image into an offered-height charge" do
    run = Animation.animate([[width(px(10))], [width(fill())]], 600, :linear)

    make = fn h ->
      wrapped_row([width(px(60))], [
        el([width(fill()), height(px(10)), run, Event.on_click(:moving)], none()),
        image([width(content()), height(h), Event.on_click(:photo)], "test_assets/alpha_grid.png")
      ])
    end

    for policy <- [:reject, :warn_and_skip] do
      r = start(config(policy))
      {s, _} = EmergeSkia.upload_tree(r, make.(px(12)))

      s =
        if policy == :reject do
          assert_raise RuntimeError, ~r/fill-width change requires/, fn ->
            EmergeSkia.patch_tree(r, s, make.(fill()))
          end

          s
        else
          {s, %{children: [moving, photo]}} =
            assert_skip(:animate, fn -> EmergeSkia.patch_tree(r, s, make.(fill())) end)

          refute Map.has_key?(moving.attrs, :animate)
          assert %{width: :fill, on_click: {_, :moving}} = moving.attrs
          assert %{width: :content, height: :fill, on_click: {_, :photo}} = photo.attrs
          s
        end

      {_, %{children: [moving, _]}} = EmergeSkia.patch_tree(r, s, make.(px(16)))
      assert Map.has_key?(moving.attrs, :animate)
    end
  end

  test "a passive pixel slot preserves finite and looping siblings in either order" do
    children =
      for repeat <- [:once, :loop],
          do:
            el(
              [
                key(repeat),
                width(fill()),
                height(fill()),
                Event.on_click(repeat),
                Animation.animate([[width(px(8))], [width(fill())]], 900, :linear, repeat)
              ],
              none()
            )

    extra = el([key(:extra), width(px(4))], none())

    for kids <- [children ++ [extra], Enum.reverse(children ++ [extra])] do
      tree = row([width(px(60)), height(fill())], kids)

      for policy <- [:reject, :warn_and_skip] do
        {_, projected} = EmergeSkia.upload_tree(start(config(policy)), tree)

        for {old, new} <- Enum.zip(kids, projected.children) do
          assert Map.delete(old.attrs, :__attrs_hash) == Map.delete(new.attrs, :__attrs_hash)
        end
      end
    end
  end

  test "an unsupported fill entrance leaves its plain width, listener and a legal sibling run" do
    enter = Animation.animate_enter([[width(px(20))], [width(fill())]], 400, :linear)
    owner = el([width(px(50)), height(fill()), enter, Event.on_click(:owner)], none())
    peer = el([width(fill()), height(fill())], none())

    regular =
      el(
        [
          width(fill()),
          height(fill()),
          Animation.animate([[width(px(10))], [width(fill())]], 300, :linear)
        ],
        none()
      )

    for {wrap, peers} <- [
          {&column/2, [peer]},
          {&row/2, List.duplicate(peer, 8)},
          {&row/2, [regular]}
        ] do
      scene = wrap.([width(px(60)), height(px(24))], [owner | peers])
      strict = start(config(:reject))

      assert_raise RuntimeError,
                   ~r/Row allocation|stationary pixel Row|passive allocation peers/,
                   fn -> EmergeSkia.upload_tree(strict, scene) end

      {_, projected} = upload_skipping(start(config(:warn_and_skip)), scene, :animate_enter)
      [first | rest] = projected.children

      assert Map.delete(first.attrs, :__attrs_hash) ==
               Map.drop(owner.attrs, [:__attrs_hash, :animate_enter])

      assert Enum.map(rest, & &1.attrs[:animate]) == Enum.map(peers, & &1.attrs[:animate])
    end
  end

  test "a fill entrance cannot hand its Row slot to a two-axis change" do
    owner =
      el(
        [
          Animation.change([width(px(40)), height(px(16))], 300, :linear),
          Event.on_click(:saved),
          Animation.animate_enter([[width(px(8))], [width(fill())]], 200, :linear)
        ],
        none()
      )

    tree = row([width(px(100))], [owner, el([width(fill())], none())])

    assert_raise RuntimeError, ~r/fill entrance/, fn ->
      EmergeSkia.upload_tree(start(config(:reject)), tree)
    end

    {_, projected} = upload_skipping(start(config(:warn_and_skip)), tree, :animate_enter)

    assert Map.delete(hd(projected.children).attrs, :__attrs_hash) ==
             Map.drop(owner.attrs, [:__attrs_hash, :animate_enter])
  end

  test "a conflicting entrance outside the pixel-width handoff is skipped, not its change target" do
    for {field, kid} <- [{&height/1, none()}, {&width/1, text("child")}] do
      tree =
        el(
          [
            height(px(10)),
            Animation.change([width(px(32))], 300, :linear),
            Event.on_click(:saved),
            Animation.animate_enter([[field.(px(8))], [field.(px(24))]], 200, :linear)
          ],
          kid
        )

      assert_raise RuntimeError, ~r/enter/, fn ->
        EmergeSkia.upload_tree(start(config(:reject)), tree)
      end

      {_, projected} = upload_skipping(start(config(:warn_and_skip)), tree, :animate_enter)

      assert Map.delete(projected.attrs, :__attrs_hash) ==
               Map.drop(tree.attrs, [:__attrs_hash, :animate_enter])
    end
  end

  test "an unqualified enter is omitted as a whole, not partially played" do
    for {rows, repeat} <- [
          {[
             [Transform.move_y(12), rotate(0)],
             [Transform.move_y(0), rotate(90)]
           ], :once},
          {[[Transform.scale(1)], [Transform.scale(65_537)]], :loop},
          {[[Transform.move_x(65_537)], [Transform.move_x(0)]], :once}
        ] do
      strict = start(config(:reject))
      permissive = start(config(:warn_and_skip))

      tree =
        el(
          [
            width(px(10)),
            height(px(10)),
            Background.color(:red),
            Event.on_click(:saved),
            Animation.animate_enter(rows, 250, :linear, repeat)
          ],
          none()
        )

      assert_raise RuntimeError, ~r/unsupported enter animation/, fn ->
        EmergeSkia.upload_tree(strict, tree)
      end

      {_, assigned} = upload_skipping(permissive, tree, :animate_enter)

      assert Map.delete(assigned.attrs, :__attrs_hash) ==
               Map.drop(tree.attrs, [:__attrs_hash, :animate_enter])
    end
  end

  test "regular layout scale charges the row on the installed frame under both policies" do
    tree =
      row([width(px(60)), height(px(24))], [
        el(
          [
            width(px(10)),
            height(px(8)),
            Background.color(:red),
            Animation.animate([[scale(1)], [scale(2)]], 250, :linear)
          ],
          none()
        ),
        el([width(fill()), height(fill()), Background.color(:blue)], none())
      ])

    for policy <- [:reject, :warn_and_skip] do
      r = start(config(policy))
      {_, assigned} = EmergeSkia.upload_tree(r, tree)
      assert Map.has_key?(hd(assigned.children).attrs, :animate)
      assert binary_part(Headless.pixels(), 15 * 4, 4) == <<0, 0, 255, 255>>

      Headless.pixels_matching(
        &(binary_part(&1, 19 * 4, 4) == <<255, 0, 0, 255>> and
            binary_part(&1, 20 * 4, 4) == <<0, 0, 255, 255>>)
      )
    end
  end

  test "a paired literal change is kept whole and interpolates both dimensions" do
    tree = fn n ->
      el(
        [Animation.change([width(px(n)), height(px(n))], 250, :linear), Background.color(:red)],
        none()
      )
    end

    area = fn frame -> for(<<255, 0, 0, 255 <- frame>>, reduce: 0, do: (a -> a + 1)) end

    for policy <- [:reject, :warn_and_skip] do
      r = start(config(policy))
      {state, assigned} = EmergeSkia.upload_tree(r, tree.(4))
      assert map_size(assigned.attrs.animate_change) == 2
      assert area.(Headless.pixels()) == 16
      EmergeSkia.patch_tree(r, state, tree.(20))
      Headless.pixels_matching(&(area.(&1) in 17..399))
      Headless.pixels_matching(&(area.(&1) == 400))
    end
  end

  test "paint change keeps its installed translation and independent alpha clock" do
    tree = fn x, a ->
      el(
        [
          width(px(10)),
          height(px(10)),
          Background.color(:red),
          Animation.change([Transform.move_x(x)], 220, :linear),
          Animation.change([Transform.alpha(a)], 440, :linear)
        ],
        none()
      )
    end

    for policy <- [:reject, :warn_and_skip] do
      r = start(config(policy))
      {state, assigned} = EmergeSkia.upload_tree(r, tree.(0, 1))
      assert map_size(assigned.attrs.animate_change) == 2
      assert binary_part(Headless.pixels(), 0, 4) == <<255, 0, 0, 255>>
      EmergeSkia.patch_tree(r, state, tree.(25, 0.2))

      Headless.pixels_matching(fn p ->
        <<_, _, _, a>> = binary_part(p, 25 * 4, 4)
        binary_part(p, 0, 4) == <<0, 0, 0, 0>> and a in 80..220
      end)

      Headless.pixels_matching(&(binary_part(&1, 25 * 4, 4) == <<51, 0, 0, 51>>))
    end
  end

  test "a mixed change policy is skipped or refused as a whole; both authored targets survive projection" do
    tree = el([Animation.change([width(px(7)), height(content())], 100, :linear)], none())
    strict = start(config(:reject))

    assert_raise RuntimeError, ~r/unsupported change policy/, fn ->
      EmergeSkia.upload_tree(strict, tree)
    end

    {_, assigned} = upload_skipping(start(config(:warn_and_skip)), tree, :change)
    assert %{width: {:px, 7}, height: :content} = assigned.attrs
    refute Map.has_key?(assigned.attrs, :animate_change)
  end

  test "unsupported accordion sites keep the authored height, body and listener, not a partial policy" do
    strict = start(config(:reject))
    permissive = start(config(:warn_and_skip))

    panel = fn body ->
      el(
        [
          width(fill()),
          Animation.change([height(content())], 100, :linear),
          Event.on_click(:details)
        ],
        body
      )
    end

    assert_skip(:change, fn ->
      for {wrap, body} <- [
            {&row([width(fill())], [&1]), none()},
            {&column([width(fill())], [&1]),
             paragraph([width(fill()), height(fill())], [text("two lines")])},
            {&column([width(fill())], [&1]), column([], [text("nested")])}
          ] do
        tree = wrap.(panel.(body))

        assert_raise RuntimeError, ~r/renderer_upload failed:/, fn ->
          EmergeSkia.upload_tree(strict, tree)
        end

        assert %{
                 children: [%{attrs: %{height: :content, on_click: _} = attrs, children: [^body]}]
               } =
                 EmergeSkia.FeatureProjection.project(permissive, tree)

        refute Map.has_key?(attrs, :animate_change)
      end
    end)
  end

  test "a content-height Column cannot take a child whose height depends on the owner" do
    owner =
      column(
        [
          width(fill()),
          Animation.change([height(content())], 400, :linear),
          Event.on_click(:body)
        ],
        [
          paragraph([width(fill())], [text("first")]),
          paragraph([width(fill()), height(fill())], [text("second")])
        ]
      )

    tree = column([width(fill())], [owner])
    strict = start(config(:reject))

    assert_raise RuntimeError, ~r/content height Column/, fn ->
      EmergeSkia.upload_tree(strict, tree)
    end

    permissive = start(config(:warn_and_skip))
    {_, %{children: [kept]}} = upload_skipping(permissive, tree, :change)

    assert Map.delete(kept.attrs, :__attrs_hash) ==
             Map.drop(owner.attrs, [:__attrs_hash, :animate_change])

    assert Enum.map(kept.children, & &1.attrs) == Enum.map(owner.children, & &1.attrs)
  end

  test "a fill child cannot supply a multi-child content width; skip only the refused Row change" do
    change = Animation.change([width(content())], 400, :linear)
    child = el([width(fill()), Event.on_click(:child)], none())
    owner = row([height(px(30)), change, Event.on_click(:owner)], [text("first"), child])
    label = el([change], text("label"))
    tree = row([width(fill())], [owner, label])
    strict = start(config(:reject))

    assert_raise RuntimeError, ~r/content width Row/, fn ->
      EmergeSkia.upload_tree(strict, tree)
    end

    {_, %{children: [kept, sibling]}} =
      upload_skipping(start(config(:warn_and_skip)), tree, :change)

    assert Map.has_key?(sibling.attrs, :animate_change)

    assert Map.drop(kept.attrs, [:__attrs_hash]) ==
             Map.drop(owner.attrs, [:__attrs_hash, :animate_change])

    assert Enum.map(kept.children, & &1.attrs) == Enum.map(owner.children, & &1.attrs)
  end

  test "a Row with regular paint skips only the unsupported change on a scroll port" do
    attrs = [
      width(px(60)),
      height(px(24)),
      Event.on_click(:row),
      Interactive.mouse_over([Background.color(:red)]),
      Animation.animate([[Transform.move_x(0)], [Transform.move_x(8)]], 400, :linear),
      Animation.change([Transform.alpha(0.5)], 300, :linear)
    ]

    assert_kept(row(attrs, [text("Ink")]))
    tree = row([scrollbar_y() | attrs], [text("Ink")])

    strict = start(config(:reject))

    assert_raise RuntimeError, ~r/unsupported composition of regular and change policies/, fn ->
      EmergeSkia.upload_tree(strict, tree)
    end

    {_, kept} = upload_skipping(start(config(:warn_and_skip)), tree, :change)

    assert Map.delete(kept.attrs, :__attrs_hash) ==
             Map.drop(tree.attrs, [:__attrs_hash, :animate_change])
  end

  test "an alpha override preserves an independent width change and opacity or translation clock" do
    change = Animation.change([width(px(24))], 400, :linear)
    state = Interactive.focused([Transform.alpha(0.25)])

    build = fn f ->
      el(
        [height(px(16)), change, state, Animation.animate([[f.(0)], [f.(1)]], 400, :linear)],
        none()
      )
    end

    assert_kept(build.(&Transform.alpha/1))
    assert_kept(build.(&Transform.move_x/1))

    assert_kept(
      el(
        [
          width(px(24)),
          height(px(16)),
          state,
          Animation.change([Transform.alpha(1)], 400, :linear),
          Animation.animate([[Background.color(:red)], [Background.color(:blue)]], 800, :linear)
        ],
        none()
      )
    )
  end

  test "an image driven by height cannot supply a content-height Column operand" do
    tree =
      column([width(fill())], [
        column(
          [
            width(fill()),
            Animation.change([height(content())], 400, :linear),
            Event.on_click(:owner)
          ],
          [image([height(fill()), Event.on_click(:picture)], "test_assets/alpha_grid.png")]
        )
      ])

    strict = start(config(:reject))

    assert_raise RuntimeError, ~r/content height Column/, fn ->
      EmergeSkia.upload_tree(strict, tree)
    end

    {_, %{children: [kept]}} = upload_skipping(start(config(:warn_and_skip)), tree, :change)
    assert Map.has_key?(kept.attrs, :on_click) and not Map.has_key?(kept.attrs, :animate_change)
    assert kept.attrs.height == :content

    assert [
             %{
               attrs: %{
                 image_src: "test_assets/alpha_grid.png",
                 height: :fill,
                 on_click: {_, :picture}
               }
             }
           ] = kept.children
  end

  test "a nested fill or Nearby edge cannot stand in for the accordion's viewport offer" do
    strict = start(config(:reject))
    permissive = start(config(:warn_and_skip))
    fill_host = [width(fill()), height(fill())]
    body = paragraph([width(fill())], [text("Details")])
    attrs = [width(fill()), Event.on_click(:details)]
    change = Animation.change([height(content())], 300, :linear)
    panel = fn length -> column([width(fill())], [el([length | attrs], body)]) end

    assert_skip(:change, fn ->
      for wrap <- [
            fn col -> el(fill_host, el(fill_host, col)) end,
            fn col -> el([Nearby.in_front(col) | fill_host], none()) end,
            fn col -> el([Scroll.scrollbar_y() | fill_host], col) end
          ] do
        doc = wrap.(panel.(change))

        assert_raise RuntimeError, ~r/content height change requires/, fn ->
          EmergeSkia.upload_tree(strict, doc)
        end

        assert EmergeSkia.FeatureProjection.project(permissive, doc) ==
                 wrap.(panel.(height(content())))
      end
    end)
  end

  test "unqualified text width policies keep the plain declaration but not a partial clock" do
    permissive = start(config(:warn_and_skip))
    strict = start(config(:reject))
    change = Animation.change([width(content())], 100, :linear)

    assert_skip(:change, fn ->
      for {wrap, card} <- [
            {&column([], [&1]), el([change], text("S"))},
            {&row([Font.letter_spacing(-1)], [&1]), el([change], text("S"))},
            {&row([], [&1]), el([change, Border.width(1)], text("S"))},
            {&row([], [&1]), el([change, Interactive.mouse_over([Font.size(33)])], text("S"))},
            {&row([], [&1]), el([change], el([], text("S")))}
          ] do
        tree = wrap.(card)

        assert_raise RuntimeError, ~r/renderer_upload failed:/, fn ->
          EmergeSkia.upload_tree(strict, tree)
        end

        assert %{children: [%{attrs: %{width: :content} = attrs}]} =
                 EmergeSkia.FeatureProjection.project(permissive, tree)

        refute Map.has_key?(attrs, :animate_change)
      end
    end)
  end

  test "both policies render a registered font; a missing or invalid file still fails" do
    font = fn path -> [[family: "custom", source: path, weight: 400]] end
    cfg = config(:warn_and_skip, font.("test_assets/Lobster-Regular.ttf"))

    refute capture_log(fn ->
             frames =
               for policy <- [:reject, :warn_and_skip] do
                 r = start(%{cfg | renderer: [api: :raster, unsupported_features: policy]})
                 tree = el([Font.family("custom")], text("Todo"))
                 {state, _} = EmergeSkia.upload_tree(r, tree)
                 custom = Headless.pixels()
                 EmergeSkia.patch_tree(r, state, el([Font.family(:default)], text("Todo")))
                 refute Headless.pixels() == custom
                 custom
               end

             assert Enum.uniq(frames) |> length() == 1
           end) =~ "custom font unavailable"

    assert {:error, {:font_asset_read_failed, _}} =
             EmergeSkia.start(config(:warn_and_skip, font.("no_file.ttf")))

    relative = "test_assets/invalid-#{System.unique_integer([:positive])}.ttf"
    path = Application.app_dir(:emerge, "priv/" <> relative)
    File.write!(path, "not a font", [:exclusive])
    on_exit(fn -> File.rm!(path) end)

    assert {:error, {:font_asset_load_failed, %{reason: "invalid custom font data"}}} =
             EmergeSkia.start(config(:warn_and_skip, font.(relative)))
  end

  test "nested paint keeps supported leaves while spacing and custom-family policies stay explicit" do
    strict = start(config(:reject))
    skip = start(config(:warn_and_skip))

    tree =
      el(
        [
          Interactive.mouse_over([
            Background.color(:red),
            Font.word_spacing(2),
            Font.family("custom")
          ])
        ],
        none()
      )

    EmergeSkia.upload_tree(strict, tree)
    assert is_binary(Headless.pixels())

    log =
      capture_log(fn ->
        {_, assigned} = EmergeSkia.upload_tree(skip, tree)

        assert assigned.attrs.mouse_over == %{
                 background: :red,
                 font: "custom",
                 font_word_spacing: 2
               }

        assert is_binary(Headless.pixels())
      end)

    refute log =~ "Font.word_spacing/1"
    refute log =~ "custom font unavailable"
    refute log =~ "skipping unsupported Interactive"
  end
end
