defmodule EmergeSkia.FeatureProjection do
  @moduledoc false
  import Bitwise
  require Logger
  alias Emerge.Engine.Element
  alias Emerge.Engine.Tree.{Attrs, Nearby}
  alias Emerge.UI.Internal.Validation
  alias EmergeSkia.Native

  # :warn_and_skip omits entire unsupported policies before reconciliation.
  # It must not swallow malformed input or admission failures.
  @attributes [
    animate_change: "Animation.change/3",
    animate: "Animation.animate/4",
    animate_enter: "Animation.animate_enter/4",
    animate_exit: "Animation.animate_exit/4"
  ]
  @states [:mouse_over, :focused, :mouse_down]
  @mouse_listeners [
    :on_mouse_down,
    :on_mouse_up,
    :on_mouse_enter,
    :on_mouse_leave,
    :on_mouse_move
  ]
  @max_change_width 1 <<< 64
  # Low bits fund allocation clocks; the high pair only proves that a
  # rotation exit can read an independent cross-axis offer.
  @turn_width 4
  @turn_height 8
  @containers [:el, :row, :column, :wrapped_row, :wrapped_column, :paragraph, :text_column]
  @paint_boxes @containers ++ [:image, :video, :text_input, :multiline, :slider]
  @typography_owners @containers ++ [:text, :text_input, :multiline]
  @metrics [:font_size, :font_letter_spacing, :font_word_spacing]
  @solid_paint [
    :background,
    :font_color,
    :border_color,
    :move_x,
    :move_y,
    :rotate,
    :scale,
    :alpha
  ]
  @features Keyword.keys(@attributes) ++ [:custom_font]
  @bits @features |> Enum.with_index() |> Map.new(fn {k, i} -> {k, 1 <<< i} end)

  def project(r, %Element{} = tree) when is_reference(r) do
    if Native.skips_features?(r) do
      ctx = %{seen: MapSet.new(), count: 0, warnings: 0}
      {projected, ctx} = visit(tree, ctx, 0, :root, {:root, 3 ||| @turn_width ||| @turn_height})
      warn(r, ctx.warnings)
      projected
    else
      tree
    end
  end

  def project(_renderer, tree), do: tree

  def warn_font(r), do: warn(r, @bits.custom_font)
  defp warn(_, 0), do: :ok

  defp warn(r, mask) do
    fresh = Native.claim_feature_warnings(r, mask)

    for key <- @features, (fresh &&& Map.fetch!(@bits, key)) != 0 do
      Logger.warning(
        "Emerge renderer: #{description(key)} (unsupported_features: :warn_and_skip)"
      )
    end

    :ok
  end

  defp description(:custom_font), do: "custom font unavailable; using a bundled font"
  defp description(key), do: "skipping unsupported #{Keyword.fetch!(@attributes, key)} attribute"

  defp visit(%Element{} = e, ctx, depth, site, {host, incoming}) do
    if depth > 512 or ctx.count >= 1_000_000,
      do: raise(ArgumentError, "tree exceeds depth or node limit")

    if depth == 0 && Map.has_key?(e.attrs, :animate_exit),
      do: raise(ArgumentError, "animate_exit is not allowed on the viewport root")

    ctx = claim(%{ctx | count: ctx.count + 1}, e.key)
    check_shape!(e.type, e.children)
    site = projected_site(site, e)
    wide? = site == :wide_metrics or not label_metrics?(e.attrs)

    {attrs, mask} =
      attributes(
        e,
        if(
          wide? and
            site not in [
              :allocation_row,
              :keyframe_row,
              :height_pool,
              :keyframe_column,
              :fill_enter_row,
              :reflow_driver,
              :weighted_lane,
              :fill_entrance_pair
            ],
          do: :wide_metrics,
          else: site
        ),
        {host, incoming}
      )

    ctx = %{ctx | warnings: ctx.warnings ||| mask}
    # Derive offers from the surviving parent policy. Skipping a parent clock
    # need not remove a legal child clock in the now-static pool.
    e = if mask == 0, do: e, else: %{e | attrs: attrs}
    group = if e.type == :slider, do: :slot, else: :child

    child_site =
      cond do
        reflow_lane?(e) ->
          :reflow_driver

        weighted_lane?(e) ->
          :weighted_lane

        (site == :weighted_lane and e.type in [:row, :column]) or loop_pair?(e) or
          projected_pair?(e, {host, incoming}) or paired_box?(e, host) ->
          if e.type == :row, do: :keyframe_row, else: :keyframe_column

        fill_entrance_pair?(e) ->
          :fill_entrance_pair

        fill_enter_row?(e) ->
          :fill_enter_row

        upward = upward_site(e, {host, incoming}) ->
          upward

        allocation = allocation_site(e, {host, incoming}) ->
          allocation

        wide? ->
          :wide_metrics

        e.type == :row and
          offer_host?(e) and match?({:px, _}, e.attrs[:width]) and
            match?({:px, _}, e.attrs[:height]) ->
          :fixed_row

        true ->
          height_site(e, site)
      end

    {children, ctx} =
      edges(e.children, ctx, depth, group, child_site, {e.type, child_offers(e, incoming)})

    {nearby, ctx} =
      edges(
        e.nearby,
        ctx,
        depth,
        :nearby,
        if(wide?, do: :wide_metrics, else: :nearby),
        {e.type, 0}
      )

    {%{e | children: children, nearby: nearby}, ctx}
  end

  defp claim(ctx, nil), do: ctx

  defp claim(ctx, key) do
    if MapSet.member?(ctx.seen, key),
      do: raise(ArgumentError, "duplicate explicit key: #{inspect(key)}")

    %{ctx | seen: MapSet.put(ctx.seen, key)}
  end

  defp edges([], ctx, _, _, _, _), do: {[], ctx}

  defp edges(items, ctx, depth, group, site, host) do
    {rev, ctx, _, _} =
      Enum.reduce(items, {[], ctx, nil, 0}, fn item, {acc, ctx, mode, n} ->
        if n >= 65_535, do: raise(ArgumentError, "too many children or nearby mounts")
        {slot, e} = edge(group, item)
        keyed = not is_nil(e.key)

        if mode != nil and mode != keyed,
          do: raise(ArgumentError, "mixed keyed and unkeyed #{group} siblings")

        host =
          if group == :slot and n < 2, do: {:slider_rail, 0}, else: host

        {child, ctx} = visit(e, ctx, depth + 1, site, host)
        item = if group == :nearby, do: {slot, child}, else: child
        {[item | acc], ctx, keyed, n + 1}
      end)

    {Enum.reverse(rev), ctx}
  end

  defp edge(group, %Element{} = e) when group in [:child, :slot], do: {:child, e}

  defp edge(:nearby, {slot, %Element{} = e}) do
    Nearby.slot_tag(slot)
    {slot, e}
  end

  defp check_shape!(:slider, [track, filled, _]) do
    if Map.has_key?(track.attrs, :width) or Map.has_key?(filled.attrs, :width),
      do: raise(ArgumentError, "slider owns track widths")
  end

  defp check_shape!(:slider, _), do: raise(ArgumentError, "slider requires three slots")

  defp check_shape!(k, [_ | _]) when k in [:none, :image, :text, :text_input, :multiline, :video],
    do: raise(ArgumentError, "leaf has children")

  defp check_shape!(:el, [_, _ | _]), do: raise(ArgumentError, "El supports at most one child")
  defp check_shape!(_, children) when is_list(children), do: :ok

  defp height_site(%{type: :el, attrs: %{width: :fill, height: :fill}} = e, :root) do
    if offer_host?(e), do: :fixed_height_host, else: :el
  end

  defp height_site(%{type: type, attrs: a}, parent) when type in [:el, :column] do
    independent? =
      (a[:width] == :fill or match?({:px, _}, a[:width])) and is_nil(a[:layout_rotate]) and
        is_nil(a[:animate]) and is_nil(a[:animate_change])

    cond do
      independent? and type == :el and match?({:px, _}, a[:height]) ->
        :fixed_height_host

      independent? and type == :column and parent in [:root, :fixed_height_host] and
          a[:height] in [nil, :content] ->
        :accordion_column

      true ->
        type
    end
  end

  defp height_site(%{type: type}, _), do: type

  defp accordion?(%{type: :el, attrs: a, children: [body]}, :accordion_column) do
    a[:width] == :fill and a[:height] == :content and unpadded?(a) and no_overrides?(a) and
      is_nil(a[:layout_scale]) and accordion_body?(body)
  end

  defp accordion?(_, _), do: false

  defp content_column?(
         %{type: :column, attrs: a, children: children},
         :accordion_column,
         %{height: _} = fields
       )
       when map_size(fields) == 1 do
    a[:height] == :content and a[:width] == :fill and
      is_nil(a[:animate_exit]) and natural_body?(Map.delete(a, :animate_change)) and
      Enum.all?(children, &column_member?(&1))
  end

  defp content_column?(_, _, _), do: false

  defp column_member?(%{type: :image, attrs: a}) do
    natural_body?(a) and is_nil(a[:animate_enter]) and
      is_nil(a[:animate_exit]) and
      (a[:width] == :fill or match?({:px, w} when w <= @max_change_width, a[:width]))
  end

  defp column_member?(child),
    do:
      accordion_body?(child) or
        intrinsic_member?(child, :height)

  defp content_row?(%{type: :row, attrs: a, children: kids}, site, %{width: _} = fields)
       when site in [:row, :wrapped_row] and map_size(fields) == 1 do
    a[:width] == :content and
      match?({:px, h} when h <= @max_change_width, a[:height]) and
      natural_body?(Map.drop(a, [:height, :animate_change])) and is_nil(a[:animate_enter]) and
      is_nil(a[:animate_exit]) and
      Enum.all?(kids, fn
        %{type: :image, attrs: t} ->
          t[:width] in [nil, :content] and
            (pixel_operand?(t[:height]) or
               t[:height] == :fill) and
            natural_body?(Map.delete(t, :height)) and is_nil(t[:animate_enter]) and
            is_nil(t[:animate_exit])

        %{type: :text, attrs: t} ->
          natural_text?(t)

        child ->
          intrinsic_member?(child, :width_at_height)
      end)
  end

  defp content_row?(_, _, _), do: false

  # Width is read before division; height may use an ordinary, settled width
  # but must not depend on the sampled height. No new layout path on either side.
  defp intrinsic_member?(%{nearby: [_ | _]}, _), do: false
  defp intrinsic_member?(%{type: :text, attrs: a}, _), do: natural_text?(a)
  defp intrinsic_member?(%{type: :paragraph} = e, :height), do: accordion_body?(e)

  defp intrinsic_member?(%{type: :image, attrs: a}, axis) do
    natural_geometry?(a) and natural_body?(Map.delete(a, :height)) and
      case axis do
        which when which in [:width, :width_at_height] ->
          a[:width] in [nil, :content] and
            (pixel_operand?(a[:height]) or (which == :width_at_height and a[:height] == :fill))

        :height ->
          a[:height] in [nil, :content] and (a[:width] == :fill or pixel_operand?(a[:width]))
      end
  end

  defp intrinsic_member?(%{type: kind, attrs: a, children: kids, nearby: []}, axis)
       when kind in [:none, :el, :row, :column, :wrapped_row] do
    cross? =
      kind in [:el, :row] and
        (pixel_operand?(a[:height]) or (axis == :width_at_height and a[:height] == :fill))

    child_axis =
      if axis == :height, do: :height, else: if(cross?, do: :width_at_height, else: :width)

    (kind != :wrapped_row or axis == :height) and
      (a[:width] in [nil, :content] or pixel_operand?(a[:width]) or
         (axis == :height and a[:width] == :fill)) and
      (a[:height] in [nil, :content] or pixel_operand?(a[:height]) or
         (cross? and axis == :width_at_height)) and
      natural_geometry?(a) and natural_body?(Map.delete(a, :height)) and
      Enum.all?(kids, &intrinsic_member?(&1, child_axis))
  end

  defp intrinsic_member?(_, _), do: false
  defp pixel_operand?({:px, v}), do: v <= @max_change_width
  defp pixel_operand?(_), do: false

  defp natural_text?(a),
    do:
      a[:width] in [nil, :content] and natural_body?(a) and unpadded?(a) and
        is_nil(a[:animate_enter]) and is_nil(a[:animate_exit]) and
        not String.contains?(a[:content] || "", ["\n", "\r"])

  defp accordion_body?(%{type: :none, attrs: a}), do: natural_body?(a) and unpadded?(a)

  defp accordion_body?(%{type: :paragraph, attrs: a, children: [%{type: :text, attrs: t}]}) do
    natural_body?(a) and a[:width] == :fill and natural_body?(t) and unpadded?(t) and
      t[:width] in [nil, :content] and t[:align_x] in [nil, :center] and
      not String.contains?(t[:content] || "", ["\n", "\r"])
  end

  defp accordion_body?(_), do: false

  defp natural_body?(a) do
    a[:height] in [nil, :content] and is_nil(a[:layout_scale]) and is_nil(a[:layout_rotate]) and
      is_nil(a[:animate]) and
      is_nil(a[:animate_change]) and no_overrides?(a) and
      a[:scrollbar_x] != true and a[:scrollbar_y] != true and label_metrics?(a) and
      zero_edges?(a[:border_width]) and
      bounded_edges?(a[:padding]) and bounded_gap?(a[:spacing]) and bounded_gap?(a[:spacing_xy])
  end

  defp bounded_gap?({x, y}), do: bounded_gap?(x) and bounded_gap?(y)
  defp bounded_gap?(n) when is_number(n), do: abs(n) <= 65_536
  defp bounded_gap?(n), do: is_nil(n)

  defp bounded_edges?(nil), do: true
  defp bounded_edges?(n) when is_number(n), do: n >= 0 and n <= 65_536
  defp bounded_edges?(t) when is_tuple(t), do: Enum.all?(Tuple.to_list(t), &bounded_edges?/1)
  defp bounded_edges?(_), do: false

  # Omitting a conflicting pair-only policy may leave its forward peer in
  # an ordinary two-key pool. Keep that peer; never shorten the rejected table.
  defp projected_site({:without_special, axis, regular}, %{attrs: %{animate: spec}}) do
    spec = Emerge.Engine.AttrValidation.normalize_animation!(spec)

    case spec.keyframes do
      [%{^axis => {:px, _}}, %{^axis => :fill}] when spec.repeat == :loop -> nil
      [%{^axis => {:px, _}}, %{^axis => :fill}, %{^axis => {:px, _}}] -> nil
      [%{^axis => start}, %{^axis => {:px, _}}] -> if fill_length?(start), do: nil, else: regular
      _ -> regular
    end
  end

  defp projected_site({:without_special, _, regular}, _), do: regular

  defp projected_site({:plain_changes, axis, change}, %{attrs: a}) do
    if a[:animate] && fill_length?(a[axis]), do: nil, else: change
  end

  defp projected_site(:fixed_row, %{type: :column}), do: :fixed_height_host
  defp projected_site(:fixed_row, _), do: :row
  defp projected_site(site, _), do: site

  defp wrap_role(%{type: :image, attrs: a, nearby: []}) do
    if a[:width] in [nil, :content] and
         match?({:px, h} when h <= @max_change_width, a[:height]) and
         natural_geometry?(a) and is_nil(a[:animate]) and zero_insets?(a[:border_width]) and
         bounded_edges?(a[:padding]),
       do: :content
  end

  defp wrap_role(%{type: :text, attrs: a, nearby: []}) do
    if natural_text?(a), do: :content
  end

  defp wrap_role(c) do
    role = c.attrs[:width] && upward_role(c, :width, true)

    cond do
      role in [:fill, :pixel, :finite, :loop] ->
        role

      intrinsic_member?(c, :width) ->
        :content

      not match?({:px, _}, c.attrs[:width]) and independent_bound?(c.attrs[:width]) and
          intrinsic_member?(%{c | attrs: Map.put(c.attrs, :width, :content)}, :width) ->
        :fill

      true ->
        nil
    end
  end

  defp allocation_site(
         %{type: :wrapped_row, attrs: a, nearby: []} = e,
         {_host, incoming}
       ) do
    definite? =
      pixel_operand?(a[:width]) or
        (a[:width] == :fill and
           (incoming &&& 1) != 0)

    if definite? and offer_host?(e) and
         natural_geometry?(a) and a[:space_evenly] != true and
         wrap_owners?(e),
       do: :keyframe_row
  end

  defp allocation_site(
         %{type: kind, attrs: a, children: kids} = e,
         {host, incoming}
       )
       when kind in [:row, :column] do
    {axis, change, regular} =
      if kind == :row,
        do: {:width, :allocation_row, :keyframe_row},
        else: {:height, :height_pool, :keyframe_column}

    fixed? = match?({:px, v} when v <= @max_change_width, a[axis])

    offered? =
      a[axis] == :fill and (incoming &&& axis_bit(axis)) != 0 and
        offer_host?(e)

    change_host? = fixed? or (offered? and host == :root and no_overrides?(a))

    moving? = moving_main?(e, {host, incoming})

    bounded_moving? =
      moving? and
        Enum.count_until(kids, &(is_nil(&1.attrs[:animate]) or paint_peer?(&1)), 2) < 2

    if (((fixed? or offered?) and is_nil(a[:animate])) or bounded_moving?) and
         (kind == :row or
            Enum.any?(kids, &(&1.attrs[:animate] || &1.attrs[:animate_change]))) do
      paired? =
        change_host? and is_nil(a[:animate]) and Enum.count_until(kids, 9) <= 8

      changes = if paired?, do: change, else: {:plain_changes, axis, change}

      Enum.reduce_while(kids, :passive, fn %{type: k, attrs: c} = child, mode ->
        literal? = fill_length?(c[axis]) or match?({:px, _}, c[axis])

        cond do
          k != :el or
            not is_nil(c[:layout_rotate]) or not is_nil(c[:layout_scale]) or
              (not is_nil(c[:animate_enter]) and
                 not fill_enter?(c.animate_enter)) ->
            {:halt, nil}

          kind == :column and not independent_column_child?(child) ->
            {:halt, nil}

          not paired? and fill_length?(c[axis]) and
            match?(%{^axis => _} = p when map_size(p) == 1, c[:animate_change]) and
              paint_peer?(child) ->
            # Without the fill change, this is still an independent paint peer.
            {:cont, mode}

          (is_nil(c[:animate]) or paint_peer?(child)) and is_nil(c[:animate_change]) and
              (literal? or independent_bound?(c[axis])) ->
            {:cont, mode}

          literal? and mode in [:passive, change] and
            match?(%{^axis => _} = p when map_size(p) == 1, c[:animate_change]) and
              (is_nil(c[:animate]) or
                 (is_nil(c[:animate_enter]) and
                    paired_paint?(c, c.animate_change))) ->
            {:cont, change}

          mode in [:passive, :joint, :one_special, :without_special] and
            is_nil(c[:animate_change]) and
            is_nil(c[:animate_exit]) and no_overrides?(c) and c[:scrollbar_x] != true and
              c[:scrollbar_y] != true ->
            joint =
              if mode in [:one_special, :without_special], do: :without_special, else: :joint

            case pool_keys(child, axis, literal?) do
              :pixels ->
                if fixed? and offer_host?(e) and no_overrides?(a) and forward_in_pair?(kids, axis),
                  do: {:cont, :joint},
                  else: {:halt, nil}

              special when special in [:turn, :return, :feedback] ->
                partners =
                  (forward_in_pair?(kids, axis) and
                     (special != :feedback or
                        Enum.all?(kids, &allocation_leaf?/1))) or
                    (special == :return and two_returns?(kids, axis)) or
                    (special == :feedback and many_finite?(e, axis))

                cond do
                  (fixed? or (special == :feedback and offered?)) and
                    no_overrides?(a) and offer_host?(e) and
                      partners ->
                    {:cont, :joint}

                  mode == :passive ->
                    {:cont, :one_special}

                  mode in [:joint, :one_special, :without_special] ->
                    {:cont, :without_special}

                  true ->
                    {:halt, nil}
                end

              :restart ->
                # Only this joint scope needs bounded source projections.
                cond do
                  not moving? and Enum.count_until(kids, 9) <= 8 -> {:cont, joint}
                  mode == :passive -> {:cont, regular}
                  true -> {:halt, nil}
                end

              :joint ->
                {:cont, joint}

              :solo when mode == :passive ->
                {:cont, regular}

              _ ->
                {:halt, nil}
            end

          true ->
            {:halt, nil}
        end
      end)
      |> case do
        :joint -> regular
        :one_special -> regular
        :without_special -> {:without_special, axis, regular}
        ^regular -> regular
        _ when not change_host? or moving? -> nil
        :passive when kind == :row -> changes
        :passive -> nil
        ^change -> changes
        mode -> mode
      end
    end
  end

  defp allocation_site(_, _), do: nil

  # Each goal line may contain finite owners and at most one loop.
  defp wrap_owners?(%{children: kids}) do
    roles =
      Enum.reduce_while(kids, 0, fn c, mask ->
        case wrap_role(c) do
          :finite -> {:cont, mask ||| 2}
          :loop when (mask &&& 1) == 0 -> {:cont, mask ||| 1}
          role when role in [:fill, :pixel, :content] -> {:cont, mask}
          _ -> {:halt, :invalid}
        end
      end)

    roles in [1, 2, 3]
  end

  defp allocation_leaf?(%{type: :el, nearby: [], children: children, attrs: attrs}) do
    Enum.all?(children, fn c ->
      c.type == :none and c.children == [] and c.nearby == [] and
        Map.drop(c.attrs, [:__attrs_hash]) == %{}
    end) and no_overrides?(attrs) and is_nil(attrs[:animate_enter]) and
      is_nil(attrs[:animate_exit]) and attrs[:scrollbar_x] != true and attrs[:scrollbar_y] != true
  end

  defp allocation_leaf?(_), do: false

  defp paint_peer?(%{attrs: %{animate: spec}} = e) do
    allocation_leaf?(e) and
      Enum.all?(Emerge.Engine.AttrValidation.normalize_animation!(spec).keyframes, fn row ->
        Map.keys(row) -- [:move_x, :move_y, :rotate, :scale, :alpha] == []
      end)
  end

  defp paint_peer?(_), do: false

  defp natural_parent?(
         %{type: kind, attrs: a, children: kids, nearby: []},
         %{keyframes: [first, last], repeat: repeat},
         {host, incoming}
       )
       when kind in [:row, :column] and repeat in [:once, 1] do
    axis = if kind == :row, do: :width, else: :height
    literal? = fn row -> map_size(row) == 1 and match?({:px, v} when v <= 65_536, row[axis]) end

    to_content? = literal?.(first) and last == %{axis => :content}
    from_content? = first == %{axis => :content} and literal?.(last)

    natural_geometry?(a) and zero_insets?(a[:padding]) and zero_insets?(a[:border_width]) and
      ((to_content? and many_upward?(kids, axis) and natural_site?(host, incoming, axis, a) and
          no_gaps?(a)) or
         case kids do
           [child] ->
             to_content? and
               ((host == :root and viewport_cell?(child) and natural_geometry?(child.attrs) and
                   case child.attrs[:animate] &&
                          Emerge.Engine.AttrValidation.normalize_animation!(child.attrs.animate) do
                     %{repeat: :loop, keyframes: [from, to]} -> literal?.(from) and literal?.(to)
                     _ -> false
                   end) or
                  (natural_site?(host, incoming, axis, a) and
                     not is_nil(child.attrs[axis]) and upward_role(child, axis) in [:loop, :pixel] and
                     no_gaps?(a)))

           [left, right] when host == :root ->
             (to_content? or from_content?) and a[:space_evenly] != true and
               zero_insets?(a[:spacing]) and zero_insets?(a[:spacing_xy]) and
               (Enum.all?([left, right], &natural_fill_cell?(&1, axis)) or
                  (to_content? and
                     upward_roles(left, right, axis) in [[:fill, :loop], [:fill, :pixel]]))

           _ ->
             false
         end)
  end

  defp natural_parent?(_, _, _), do: false

  defp many_finite?(%{attrs: a, children: kids, nearby: []}, axis) do
    a[:space_evenly] != true and Enum.count_until(kids, 34) in 3..33 and
      Enum.reduce_while(kids, 0, fn c, n ->
        case not is_nil(c.attrs[axis]) && upward_role(c, axis) do
          :loop when (n &&& 1) == 0 -> {:cont, n ||| 1}
          :finite -> {:cont, n ||| 2}
          :pixel -> {:cont, n}
          _ -> {:halt, :invalid}
        end
      end) == 3
  end

  defp many_finite?(_, _), do: false

  defp many_upward?(kids, axis),
    do:
      Enum.count_until(kids, 33) in 2..32 and
        Enum.all?(kids, fn c -> not is_nil(c.attrs[axis]) and upward_role(c, axis) == :loop end)

  defp no_gaps?(a),
    do: a[:space_evenly] != true and zero_insets?(a[:spacing]) and zero_insets?(a[:spacing_xy])

  defp natural_site?(host, incoming, axis, a),
    do:
      host == :root or
        ((incoming &&& axis_bit(axis)) != 0 and
           ((axis == :width and host == :column) or
              (axis == :height and host == :row and a[:align_y] in [nil, :top])))

  # Derive the offer after projection: withdrawing the parent can leave an
  # ordinary fixed pair. Its loop retains the rest of its current interval.
  defp upward_site(%{type: kind, attrs: a, children: kids} = e, incoming)
       when kind in [:row, :column] do
    axis = if kind == :row, do: :width, else: :height
    site = if kind == :row, do: :keyframe_row, else: :keyframe_column

    case a[:animate] do
      nil ->
        with [left, right] <- kids,
             true <-
               natural_geometry?(a) and offer_host?(e) and
                 match?({:px, v} when v <= @max_change_width, a[axis]),
             [:fill, :loop] <- upward_roles(left, right, axis),
             do: site,
             else: (_ -> nil)

      spec ->
        if natural_parent?(
             e,
             Emerge.Engine.AttrValidation.normalize_animation!(spec),
             incoming
           ) and
             Enum.any?(kids, &(upward_role(&1, axis) == :loop)),
           do: site
    end
  end

  defp upward_site(_, _), do: nil

  defp upward_roles(left, right, axis),
    do: Enum.sort([upward_role(left, axis), upward_role(right, axis)])

  defp upward_role(%{attrs: a} = e, axis, weighted? \\ false) do
    if allocation_leaf?(e) and natural_geometry?(a) and zero_insets?(a[:padding]) and
         zero_insets?(a[:border_width]) and a[:align_x] in [nil, :left] and
         a[:align_y] in [nil, :top] do
      case a[:animate] && Emerge.Engine.AttrValidation.normalize_animation!(a.animate) do
        nil ->
          case a[axis] do
            :fill -> :fill
            {:px, v} when v <= 65_536 -> :pixel
            _ -> nil
          end

        %{repeat: rep, keyframes: [%{^axis => {:px, v}} = first, %{^axis => goal} = last]}
        when (goal == :fill or
                (((weighted? == true and rep != :loop) or (weighted? == :loops and rep == :loop)) and
                   is_tuple(goal) and elem(goal, 0) == :fill)) and
               rep in [:loop, :once, 1] and map_size(first) == 1 and map_size(last) == 1 and
               v <= @max_change_width ->
          if is_nil(a[axis]) or fill_length?(a[axis]) or match?({:px, _}, a[axis]),
            do: if(rep == :loop, do: :loop, else: :finite)

        _ ->
          nil
      end
    end
  end

  defp natural_geometry?(a) do
    no_overrides?(a) and
      Enum.all?(
        [:animate_enter, :animate_exit, :animate_change, :layout_rotate, :layout_scale],
        &is_nil(a[&1])
      ) and a[:scrollbar_x] != true and a[:scrollbar_y] != true
  end

  defp natural_fill_cell?(%{type: :el, attrs: a, nearby: [], children: [leaf]}, axis) do
    a[axis] == :fill and a[:align_x] in [nil, :left] and a[:align_y] in [nil, :top] and
      is_nil(a[:animate]) and natural_geometry?(a) and
      zero_insets?(a[:padding]) and zero_insets?(a[:border_width]) and
      viewport_cell?(leaf) and natural_geometry?(leaf.attrs) and is_nil(leaf.attrs[:animate]) and
      Enum.all?([:width, :height], &match?({:px, v} when v <= 65_536, leaf.attrs[&1]))
  end

  defp natural_fill_cell?(_, _), do: false

  defp zero_insets?({x, y}), do: x == 0 and y == 0
  defp zero_insets?({t, r, b, l}), do: t == 0 and r == 0 and b == 0 and l == 0
  defp zero_insets?(value), do: is_nil(value) or value == 0

  defp moving_main?(%{type: k, attrs: %{animate: spec} = a} = e, {host, incoming})
       when k in [:row, :column] do
    axis = if k == :row, do: :width, else: :height

    rows = Emerge.Engine.AttrValidation.normalize_animation!(spec).keyframes

    viewport? =
      (host == :root or
         (k == :row and host == :column and (incoming &&& 1) != 0) or
         (k == :column and host == :row and (incoming &&& 2) != 0 and a[:align_y] in [nil, :top])) and
        length(rows) <= 32 and
        Enum.any?(rows, &(&1[axis] == :fill)) and e.nearby == [] and
        Enum.all?(e.children, &viewport_cell?/1)

    is_nil(a[:layout_rotate]) and is_nil(a[:layout_scale]) and no_overrides?(a) and
      a[:scrollbar_x] != true and a[:scrollbar_y] != true and
      Enum.all?(rows, fn row ->
        map_size(row) == 1 and
          (match?({:px, v} when v <= 65_536, row[axis]) or (viewport? and row[axis] == :fill))
      end)
  end

  defp moving_main?(_, _), do: false

  defp cross_loop?(e, %{keyframes: [a, b], repeat: :loop}, host, incoming)
       when host in [:column, :row] and map_size(a) == 1 and
              map_size(b) == 1 do
    axis = if host == :column, do: :width, else: :height

    (incoming &&& axis_bit(axis)) != 0 and (axis == :width or e.attrs[:align_y] in [nil, :top]) and
      match?({:px, n} when n <= @max_change_width, a[axis]) and b[axis] == :fill and
      viewport_cell?(e) and no_overrides?(e.attrs) and
      (match?({:px, _}, e.attrs[axis]) or fill_length?(e.attrs[axis])) and
      is_nil(e.attrs[:animate_enter]) and is_nil(e.attrs[:animate_change]) and
      is_nil(e.attrs[:animate_exit])
  end

  defp cross_loop?(_, _, _, _), do: false

  defp viewport_cell?(%{type: :el, attrs: a, children: kids, nearby: []}) do
    is_nil(a[:layout_rotate]) and is_nil(a[:layout_scale]) and a[:scrollbar_x] != true and
      a[:scrollbar_y] != true and
      Enum.all?(kids, fn k ->
        k.type == :none and k.children == [] and k.nearby == [] and offer_host?(k)
      end)
  end

  defp viewport_cell?(_), do: false

  defp axis_bit(:width), do: 1
  defp axis_bit(:height), do: 2

  defp offer_host?(%{attrs: a}),
    do:
      is_nil(a[:layout_rotate]) and is_nil(a[:layout_scale]) and is_nil(a[:animate]) and
        is_nil(a[:animate_change]) and is_nil(a[:animate_enter]) and a[:scrollbar_x] != true and
        a[:scrollbar_y] != true

  defp child_offers(%{type: kind, attrs: a} = e, incoming)
       when kind in [:el, :column, :row] do
    plain? = offer_host?(e)

    axes =
      case kind do
        :row -> [:height]
        :column -> [:width]
        :el -> [:width, :height]
      end

    Enum.reduce(axes, 0, fn axis, mask ->
      bit = axis_bit(axis)
      turn = bit <<< 2

      case a[axis] do
        {:px, n} when plain? and n <= @max_change_width -> mask ||| turn ||| bit
        {:px, _} -> mask ||| turn
        :fill when plain? -> mask ||| (incoming &&& (turn ||| bit))
        :fill -> mask ||| (incoming &&& turn)
        {:fill, _} -> mask ||| (incoming &&& turn)
        length -> if fixed_pixels?(length), do: mask ||| turn, else: mask
      end
    end)
  end

  defp child_offers(_, _), do: 0

  # The native length reader folds bounds made solely of pixels to a constant.
  defp fixed_pixels?({op, a, b}) when op in [:min, :max],
    do: fixed_pixels?(a) and fixed_pixels?(b)

  defp fixed_pixels?({:px, _}), do: true
  defp fixed_pixels?(_), do: false

  defp independent_column_child?(%{type: kind, attrs: a, children: kids}) do
    kind not in [:image, :wrapped_column] and is_nil(a[:layout_rotate]) and
      Enum.all?(kids, &independent_column_child?/1)
  end

  defp natural_child?(%{type: k, attrs: a} = e, axis) do
    (axis == :height and accordion_body?(e)) or
      (is_nil(a[:animate]) and is_nil(a[:animate_change]) and is_nil(a[:animate_enter]) and
         no_overrides?(a) and
         is_nil(a[:layout_rotate]) and is_nil(a[:layout_scale]) and label_metrics?(a) and
         ((k in [:el, :text, :none] and match?({:px, v} when v <= @max_change_width, a[axis])) or
            (k in [:text, :none] and a[axis] in [nil, :content] and
               not String.contains?(a[:content] || "", ["\n", "\r"]))))
  end

  defp forward_in_pair?([_, _] = kids, axis) do
    Enum.any?(kids, fn %{attrs: attrs} ->
      not is_nil(attrs[:animate]) and
        match?(
          %{keyframes: [%{^axis => {:px, _}}, %{^axis => :fill}], repeat: n} when n in [:once, 1],
          Emerge.Engine.AttrValidation.normalize_animation!(attrs.animate)
        )
    end)
  end

  defp forward_in_pair?(_, _), do: false

  defp two_returns?([_, _] = kids, axis),
    do:
      Enum.all?(kids, fn c ->
        case c.attrs[:animate] &&
               Emerge.Engine.AttrValidation.normalize_animation!(c.attrs.animate) do
          %{repeat: rep, keyframes: [%{^axis => from}, %{^axis => {:px, _}}]}
          when rep in [:once, 1] ->
            fill_length?(from)

          _ ->
            false
        end
      end)

  defp two_returns?(_, _), do: false

  defp pool_keys(%{attrs: %{animate: spec} = attrs, children: kids} = e, axis, literal?) do
    spec = Emerge.Engine.AttrValidation.normalize_animation!(spec)
    rows = spec.keyframes

    natural? =
      Enum.any?(rows, &(&1[axis] == :content)) and
        Enum.all?(kids, &natural_child?(&1, axis))

    valid? =
      (literal? or (natural? and attrs[axis] in [nil, :content])) and length(rows) <= 32 and
        (natural? or Enum.any?(rows, &fill_length?(&1[axis]))) and
        Enum.all?(rows, fn row ->
          map_size(row) == 1 and
            ((natural? and row[axis] == :content) or fill_length?(row[axis]) or
               match?({:px, v} when v <= @max_change_width, row[axis]))
        end)

    pixels =
      (spec.repeat in [:once, 1] or
         spec.repeat == :loop) and literal? and length(rows) == 2 and
        allocation_leaf?(e) and
        Enum.all?(
          rows,
          &match?(
            %{^axis => {:px, v}} = row when map_size(row) == 1 and v <= 65_536,
            &1
          )
        )

    cond do
      pixels ->
        :pixels

      valid? ->
        case rows do
          [%{^axis => {:px, _}}, %{^axis => :fill}, %{^axis => {:px, _}}]
          when spec.repeat in [:once, 1] ->
            :turn

          [%{^axis => start}, %{^axis => goal}] ->
            joint_start? =
              match?({:px, _}, start) or fill_length?(start)

            cond do
              spec.repeat in [:once, 1] and fill_length?(start) and
                  match?({:px, _}, goal) ->
                :return

              match?({:px, _}, start) and goal == :fill and spec.repeat == :loop ->
                :feedback

              not joint_start? or not fill_length?(goal) ->
                :solo

              spec.repeat in [:once, 1] ->
                :joint

              not is_integer(spec.repeat) ->
                :solo

              match?({:px, _}, start) ->
                :joint

              true ->
                :restart
            end

          _ ->
            :solo
        end

      true ->
        nil
    end
  end

  defp pool_keys(_, _, _), do: nil

  defp projected_pair?(%{type: k, attrs: a, children: [one, two], nearby: []} = e, context)
       when k in [:row, :column] do
    {axis, cross} = if k == :row, do: {:width, :height}, else: {:height, :width}
    moving = not is_nil(a[:animate]) and moving_main?(e, context)

    role = fn %{attrs: attrs} = c ->
      plain = Map.drop(attrs, [:layout_rotate, :layout_scale])

      if allocation_leaf?(c) and natural_geometry?(plain) and unpadded?(plain) and
           not is_nil(attrs[axis]) do
        case attrs[:animate] && Emerge.Engine.AttrValidation.normalize_animation!(attrs.animate) do
          %{
            keyframes: [
              %{^axis => {:px, n}, ^cross => {:px, m}} = first,
              %{^axis => :fill, ^cross => {:px, p}}
            ],
            repeat: :loop
          }
          when map_size(first) == 2 and n <= 65_536 and m <= 65_536 and p <= 65_536 ->
            if is_nil(attrs[:layout_scale]), do: :numeric

          _ ->
            case upward_role(%{c | attrs: plain}, axis) do
              :finite -> if attrs == plain or match?({:px, _}, attrs[cross]), do: :finite
              :loop when attrs == plain -> :loop
              _ -> nil
            end
        end
      end
    end

    natural_geometry?(a) and a[:space_evenly] != true and pixel_operand?(a[axis]) and
      (moving or is_nil(a[:animate])) and
      case Enum.sort([role.(one), role.(two)]) do
        [:finite, :numeric] ->
          true

        [:finite, :loop] ->
          moving or
            Enum.any?([one, two], fn c ->
              not is_nil(c.attrs[:layout_rotate]) or not is_nil(c.attrs[:layout_scale])
            end)

        _ ->
          false
      end
  end

  defp projected_pair?(_, _), do: false

  defp reflow_lane?(%{
         type: :row,
         attrs: host,
         children: [%{type: kind, attrs: a, children: [_ | _] = kids, nearby: []}]
       })
       when kind in [:wrapped_row, :column, :paragraph, :text_column, :slider] and
              (is_map_key(host, :animate_change) or is_map_key(a, :animate_change)) do
    parent = Map.has_key?(host, :animate_change)
    {owner, other} = if parent, do: {host, a}, else: {a, host}
    policy = owner.animate_change

    with [axis] when axis in [:width, :height] <- Map.keys(policy),
         driver = if(axis == :height, do: :width, else: :height),
         true <- kind != :column or driver == :width do
      is_nil(host[:animate]) and is_nil(other[:animate_change]) and
        natural_geometry?(Map.delete(host, :animate_change)) and
        natural_geometry?(Map.delete(a, :animate_change)) and
        unpadded?(a) and pixel_operand?(host[driver]) and
        (not parent or (unpadded?(host) and a[axis] == :content)) and
        (pixel_operand?(owner[axis]) or owner[axis] == :content) and
        reflow_keys?(a, driver, owner[axis]) and reflow_cells?(kind, kids)
    else
      _ -> false
    end
  end

  defp reflow_lane?(_), do: false

  defp reflow_keys?(%{animate: spec}, driver, _) do
    rows = Emerge.Engine.AttrValidation.normalize_animation!(spec).keyframes

    length(rows) <= 32 and
      Enum.with_index(rows)
      |> Enum.all?(fn {row, i} ->
        map_size(row) == 1 and
          if rem(i, 2) == 0,
            do: match?({:px, n} when n <= 65_536, row[driver]),
            else: row[driver] == :fill
      end)
  end

  defp reflow_keys?(a, driver, target), do: a[driver] == :fill and pixel_operand?(target)

  defp reflow_cells?(:slider, [track, filled, thumb]),
    do: Enum.all?([track, filled, thumb], &(upward_role(&1, :height) == :pixel))

  defp reflow_cells?(_, kids),
    do:
      Enum.all?(kids, fn c ->
        upward_role(c, :width) == :pixel and upward_role(c, :height) == :pixel
      end)

  defp loop_pair?(%{type: k, attrs: a, children: [_, _, _] = kids, nearby: []})
       when k in [:row, :column] do
    axis = if k == :row, do: :width, else: :height

    natural_geometry?(a) and is_nil(a[:animate]) and pixel_operand?(a[axis]) and
      a[:space_evenly] != true and
      Enum.all?(kids, &(not is_nil(&1.attrs[axis]))) and
      Enum.sort(Enum.map(kids, &upward_role(&1, axis, :loops))) == [:finite, :loop, :loop]
  end

  defp loop_pair?(_), do: false

  defp weighted_lane?(%{type: k, attrs: a, children: [one, two], nearby: []})
       when k in [:row, :column] do
    axis = if k == :row, do: :width, else: :height

    parent = fn
      %{type: ^k, attrs: %{animate: spec} = attrs, children: [l, r], nearby: []} ->
        rows = Emerge.Engine.AttrValidation.normalize_animation!(spec).keyframes

        natural_geometry?(attrs) and match?([_, _], rows) and
          Enum.all?(rows, &(map_size(&1) == 1 and fill_length?(&1[axis]))) and
          Enum.any?(rows, &match?({:fill, _}, &1[axis])) and
          upward_roles(l, r, axis) == [:fill, :finite]

      _ ->
        false
    end

    natural_geometry?(a) and is_nil(a[:animate]) and pixel_operand?(a[axis]) and
      a[:space_evenly] != true and
      ((parent.(one) and upward_role(two, axis) == :fill) or
         (parent.(two) and upward_role(one, axis) == :fill))
  end

  defp weighted_lane?(_), do: false

  defp paired_box?(%{type: k, attrs: a, children: kids, nearby: []}, host)
       when k in [:row, :column] and length(kids) in 1..2 do
    role = fn %{attrs: attrs} = c ->
      if viewport_cell?(c) and natural_geometry?(attrs) and unpadded?(attrs) and
           attrs[:align_x] in [nil, :left] and attrs[:align_y] in [nil, :top] do
        cond do
          box_goal(attrs) == :fill ->
            :moving

          is_nil(attrs[:animate]) and attrs[:width] == :fill and attrs[:height] == :fill ->
            :passive

          true ->
            :invalid
        end
      end
    end

    natural_geometry?(a) and a[:space_evenly] != true and zero_insets?(a[:spacing]) and
      ((is_nil(a[:animate]) and pixel_operand?(a[:width]) and pixel_operand?(a[:height])) or
         (host == :root and unpadded?(a) and box_goal(a) in [:fill, :content])) and
      Enum.map(kids, role) in [[:moving], [:moving, :passive], [:passive, :moving]]
  end

  defp paired_box?(_, _), do: false

  defp box_goal(%{animate: anim}) do
    case Emerge.Engine.AttrValidation.normalize_animation!(anim) do
      %{
        keyframes: [
          %{width: {:px, w}, height: {:px, h}} = first,
          %{width: goal, height: goal} = last
        ],
        repeat: r
      }
      when map_size(first) == 2 and map_size(last) == 2 and w <= 65_536 and h <= 65_536 and
             (goal == :fill or (goal == :content and r in [:once, 1])) ->
        goal

      _ ->
        nil
    end
  end

  defp box_goal(_), do: nil

  defp fill_entrance_pair?(%{type: kind, attrs: a, children: [x, y]} = lane)
       when kind in [:row, :column] do
    axis = if kind == :row, do: :width, else: :height

    match?({:px, v} when v <= @max_change_width, a[axis]) and offer_host?(lane) and
      no_overrides?(a) and
      ((entering_cell?(x, axis) and forward_peer?(y, axis)) or
         (entering_cell?(y, axis) and forward_peer?(x, axis)))
  end

  defp fill_entrance_pair?(_), do: false

  defp entering_cell?(%{attrs: %{animate_enter: entrance} = a} = cell, axis) do
    viewport_cell?(cell) and no_overrides?(a) and is_nil(a[:animate_exit]) and
      case a[axis] do
        :fill ->
          is_nil(a[:animate_change]) and paired_keys?(entrance, a, axis)

        {:px, n} when n <= @max_change_width ->
          is_nil(a[:animate]) and
            (is_nil(a[:animate_change]) or
               match?(
                 %{^axis => _, alpha: _} = fields when map_size(fields) == 2,
                 a[:animate_change]
               )) and
            fade_keys?(
              Emerge.Engine.AttrValidation.normalize_animation!(:animate_enter, entrance),
              axis,
              :enter
            )

        _ ->
          false
      end
  end

  defp entering_cell?(_, _), do: false

  defp paired_keys?(entrance, attrs, axis) do
    regular = attrs[:animate]
    enter = Emerge.Engine.AttrValidation.normalize_animation!(:animate_enter, entrance)

    if is_nil(regular) do
      (axis == :width and fill_enter_keys?(enter)) or fade_keys?(enter, axis, :enter) or
        scale_fill_keys?(enter, attrs, axis)
    else
      fade_keys?(enter, axis, :enter) and
        fade_keys?(Emerge.Engine.AttrValidation.normalize_animation!(regular), axis, :return)
    end
  end

  defp scale_fill_keys?(%{keyframes: [first, last], repeat: r}, attrs, axis)
       when r in [:once, 1] do
    cross = if axis == :width, do: :height, else: :width

    match?({:px, n} when n <= 65_536, attrs[cross]) and
      match?({:px, n} when n <= 65_536, first[axis]) and last[axis] == :fill and
      is_nil(attrs[:scale]) and
      Enum.all?([first, last], fn row ->
        map_size(row) == 2 and is_number(row[:layout_scale]) and row.layout_scale >= 1 / 65_536 and
          row.layout_scale <= 65_536
      end)
  end

  defp scale_fill_keys?(_, _, _), do: false

  defp fade_keys?(%{keyframes: [first, last], repeat: repeat}, axis, phase)
       when repeat in [:once, 1] do
    {pixel, fill} = if phase == :enter, do: {first, last}, else: {last, first}

    match?({:px, n} when n <= 65_536, pixel[axis]) and fill[axis] == :fill and
      Enum.all?([first, last], fn row ->
        map_size(row) == 2 and is_number(row[:alpha]) and row.alpha >= 0 and row.alpha <= 1
      end)
  end

  defp fade_keys?(_, _, _), do: false

  defp forward_peer?(%{attrs: %{animate: regular} = a} = cell, axis) do
    viewport_cell?(cell) and no_overrides?(a) and is_nil(a[:animate_enter]) and
      is_nil(a[:animate_exit]) and is_nil(a[:animate_change]) and
      (fill_length?(a[axis]) or match?({:px, _}, a[axis])) and
      match?(
        %{keyframes: [%{^axis => {:px, n}} = x, %{^axis => :fill} = y], repeat: r}
        when n <= @max_change_width and map_size(x) == 1 and map_size(y) == 1 and r in [:once, 1],
        Emerge.Engine.AttrValidation.normalize_animation!(regular)
      )
  end

  defp forward_peer?(_, _), do: false

  defp independent_bound?({op, a, b}) when op in [:min, :max],
    do: independent_bound?(a) and independent_bound?(b)

  defp independent_bound?({:px, _}), do: true
  defp independent_bound?(v), do: fill_length?(v)

  defp fill_length?(width), do: width == :fill or match?({:fill, _}, width)

  defp label?(%{attrs: owner, children: [%{type: :text, attrs: text}]}, site)
       when site in [:row, :root] do
    owner[:width] == :content and unpadded?(owner) and unpadded?(text) and label_metrics?(text) and
      not Map.has_key?(text, :layout_scale) and not Map.has_key?(text, :layout_rotate) and
      not String.contains?(text[:content] || "", ["\n", "\r"]) and
      (text[:width] in [nil, :content] or
         match?({:px, x} when x <= @max_change_width, text[:width])) and no_overrides?(text) and
      label_styles?(owner)
  end

  defp label?(_, _), do: false

  defp box_change?(kind, attrs, fields)
       when map_size(fields) == 1 and kind in [:el, :row, :column] do
    plain? =
      is_nil(attrs[:animate]) and is_nil(attrs[:animate_enter]) and is_nil(attrs[:animate_exit]) and
        is_nil(attrs[:layout_rotate]) and is_nil(attrs[:layout_scale]) and no_overrides?(attrs)

    case fields do
      %{padding: _} ->
        plain? and zero_edges?(attrs[:border_width]) and bounded_padding?(attrs[:padding])

      _ ->
        {cross, main} = if kind == :column, do: {:width, :height}, else: {:height, :width}

        kind != :el and plain? and Map.has_key?(fields, cross) and pixel_operand?(attrs[cross]) and
          attrs[main] == :fill and attrs[:scrollbar_x] != true and attrs[:scrollbar_y] != true
    end
  end

  defp box_change?(_, _, _), do: false

  defp bounded_padding?(n) when is_number(n), do: n >= 0 and n <= 65_536
  defp bounded_padding?(v) when is_tuple(v), do: Enum.all?(Tuple.to_list(v), &bounded_padding?/1)
  defp bounded_padding?(v) when is_map(v), do: Enum.all?(Map.values(v), &bounded_padding?/1)
  defp bounded_padding?(_), do: false

  defp unpadded?(attrs), do: zero_edges?(attrs[:padding]) and zero_edges?(attrs[:border_width])
  defp zero_edges?(nil), do: true
  defp zero_edges?(n) when is_number(n), do: n == 0

  defp zero_edges?(values) when is_tuple(values),
    do: values |> Tuple.to_list() |> Enum.all?(&(&1 == 0))

  defp zero_edges?(values) when is_map(values), do: Enum.all?(values, fn {_, n} -> n == 0 end)
  defp zero_edges?(_), do: false

  defp label_metrics?(attrs)
       when not is_map_key(attrs, :font_size) and not is_map_key(attrs, :font_letter_spacing) and
              not is_map_key(attrs, :font_word_spacing) and not is_map_key(attrs, :mouse_over) and
              not is_map_key(attrs, :mouse_down) and not is_map_key(attrs, :focused),
       do: true

  defp label_metrics?(attrs) do
    narrow_metrics?(attrs) and
      Enum.all?(@states, fn key ->
        case attrs do
          %{^key => style} when is_map(style) -> narrow_metrics?(style)
          _ -> true
        end
      end)
  end

  defp narrow_metrics?(attrs) do
    Enum.all?(@metrics, fn k ->
      case attrs do
        %{^k => n} -> is_number(n) and n >= 0 and n <= 65_536
        %{} -> true
      end
    end)
  end

  defp label_styles?(attrs) do
    Enum.all?(@states, fn key ->
      case Map.get(attrs, key, %{}) do
        %{background: color} = style when map_size(style) == 1 ->
          is_atom(color) or match?({kind, _} when kind in [:color_rgb, :color_rgba], color)

        style ->
          style == %{}
      end
    end)
  end

  # Project the regular table before judging its change partner, then the entrance
  # against the policies that survived. A rejected clock no longer owns a channel.
  # Static and single-policy declarations need no ordering or list construction.
  defp policy_order(attrs)
       when (is_map_key(attrs, :animate) and is_map_key(attrs, :animate_change)) or
              (is_map_key(attrs, :animate_enter) and
                 (is_map_key(attrs, :animate) or is_map_key(attrs, :animate_change))) do
    keys = [:animate, :animate_change, :animate_enter]

    Enum.reduce(Enum.reverse(keys), Map.to_list(Map.drop(attrs, keys)), fn key, rest ->
      if Map.has_key?(attrs, key), do: [{key, Map.fetch!(attrs, key)} | rest], else: rest
    end)
  end

  defp policy_order(attrs), do: attrs

  defp attributes(
         %{attrs: attrs, type: kind} = element,
         site,
         {host, incoming}
       ) do
    entries = policy_order(attrs)

    {kept, mask} =
      Enum.reduce(entries, {attrs, 0}, fn
        {:animate_change, val}, {kept, mask} ->
          attrs = kept
          fields = Validation.validate_projection_attr!(:animate_change, val)

          literal? =
            is_nil(attrs[:animate_exit]) and
              Enum.all?(fields, fn {f, _} ->
                f not in [:width, :height] or match?({:px, _}, attrs[f])
              end)

          styles = size_styles?(attrs, literal?, literal?)

          supported_axis? =
            case fields do
              %{width: _, height: _} when map_size(fields) == 2 ->
                Enum.all?(
                  [:width, :height],
                  &match?({:px, n} when n <= @max_change_width, attrs[&1])
                ) and styles

              %{width: _} when map_size(fields) == 1 ->
                (match?({:px, x} when x <= @max_change_width, attrs[:width]) and
                   styles) or
                  (site == :allocation_row and fill_length?(attrs[:width]) and
                     styles) or label?(element, site)

              %{height: _} when map_size(fields) == 1 ->
                (match?({:px, h} when h <= @max_change_width, attrs[:height]) and
                   styles) or
                  (site == :height_pool and fill_length?(attrs[:height]) and
                     styles) or
                  accordion?(element, site)

              _ ->
                false
            end

          supported_fields? =
            styles and
              not Enum.any?(
                [:scroll_position_x, :scroll_position_y, :scroll_x, :scroll_y],
                &attrs[&1]
              ) and
              Enum.all?(fields, fn {name, _} ->
                case {name, Map.get(attrs, name)} do
                  {axis, {:px, v}} when axis in [:width, :height] ->
                    v <= @max_change_width

                  {axis, v} when axis in [:move_x, :move_y, :scale] and is_number(v) ->
                    abs(v) <= 65_536 and (axis != :scale or is_nil(attrs[:layout_scale]))

                  {:alpha, v} when is_number(v) ->
                    v >= 0 and v <= 1

                  {:rotate, v} when is_number(v) ->
                    true

                  _ ->
                    false
                end
              end)

          qualified? =
            (content_column?(element, site, fields) or
               content_row?(element, site, fields) or
               (kind == :el and (supported_axis? or supported_fields?))) and
              (is_nil(attrs[:animate]) or paired_paint?(attrs, fields)) and
              not Map.has_key?(attrs, :layout_rotate) and
              attrs[:scrollbar_x] != true and attrs[:scrollbar_y] != true

          if qualified? or box_change?(kind, attrs, fields) or site == :reflow_driver or
               reflow_lane?(element),
             do: {kept, mask},
             else: {Map.delete(kept, :animate_change), mask ||| @bits.animate_change}

        {:animate_exit, val}, {kept, mask} ->
          spec = Emerge.Engine.AttrValidation.normalize_animation!(:animate_exit, val)

          axes =
            if content_lifecycle?(kind, attrs, spec, :exit),
              do: [:height],
              else: exit_axes(spec, element, {host, incoming})

          if spec.repeat == :once and not is_nil(axes) and
               (axes == [] or kind in @containers),
             do: {kept, mask},
             else: {Map.delete(kept, :animate_exit), mask ||| @bits.animate_exit}

        {key, _}, state when site == :fill_entrance_pair and key in [:animate_enter, :animate] ->
          state

        {:animate_enter, val}, {kept, mask} ->
          attrs = kept
          spec = Emerge.Engine.AttrValidation.normalize_animation!(:animate_enter, val)

          if content_lifecycle?(kind, attrs, spec, :enter) or
               ((kind == :el or
                   (kind in @paint_boxes and
                      is_nil(attrs[:animate_change]) and entrance?(spec) and
                      successor?(attrs[:animate]))) and
                  enter_styles?(attrs, spec) and
                  enter_successor?(attrs) and
                  (is_nil(attrs[:animate_change]) or
                     change_entrance?(%{element | attrs: attrs}, spec)) and
                  (entrance?(spec) or
                     pixel_entrance?(spec, attrs) or
                     layout_entrance?(element, spec) or
                     (site == :fill_enter_row and fill_enter?(val)))),
             do: {kept, mask},
             else: {Map.delete(kept, :animate_enter), mask ||| @bits.animate_enter}

        {:animate, val}, {kept, mask} ->
          spec = Emerge.Engine.AttrValidation.normalize_animation!(val)

          # The parent checked the whole pool, including each regular owner.
          if symbolic_rail?(host, element, spec) or
               (rail_width?(host, element, spec) and
                  (paired_box?(element, host) or cross_loop?(element, spec, host, incoming) or
                     site in [:reflow_driver, :weighted_lane, :keyframe_row, :keyframe_column] or
                     natural_parent?(element, spec, {host, incoming}) or
                     moving_main?(element, {host, incoming}) or
                     regular?(kind, attrs, spec) or
                     sampled_transform?(element, spec) or
                     scaled_regular?(element, spec) or
                     extended_regular?(kind, attrs, spec))),
             do: {kept, mask},
             else: {Map.delete(kept, :animate), mask ||| @bits.animate}

        {key, val}, state when key in @mouse_listeners or key == :virtual_key ->
          Validation.validate_projection_attr!(key, val)
          state

        {key, style}, {kept, mask} when key in @states ->
          style = Emerge.Engine.AttrValidation.normalize_state_style!(key, style)
          {Map.put(kept, key, style), mask}

        _, state ->
          state
      end)

    if mask == 0 do
      {attrs, 0}
    else
      Validation.validate_attr_conflicts!(attrs, owner(element))
      {Map.put(kept, :__attrs_hash, Attrs.attrs_hash(kept)), mask}
    end
  end

  defp symbolic_rail?(:slider_rail, %{type: :el, attrs: a}, %{
         keyframes: [%{width: {:px, n}} = first, %{width: :fill}],
         repeat: r
       })
       when n <= 65_536 and map_size(first) == 1 and r in [:loop, :once, 1],
       do: is_nil(a[:width]) and natural_geometry?(a)

  defp symbolic_rail?(_, _, _), do: false

  defp rail_width?(
         :slider_rail,
         %{type: k, attrs: a},
         %{keyframes: [%{width: _} = row | _] = rows}
       ) do
    k == :el and Map.keys(row) -- [:width, :alpha] == [] and
      Enum.all?(rows, &match?({:px, v} when v <= 65_536, &1.width)) and
      is_nil(a[:animate_enter]) and is_nil(a[:animate_exit]) and no_overrides?(a) and
      is_nil(a[:layout_rotate]) and is_nil(a[:layout_scale]) and a[:scrollbar_x] != true and
      a[:scrollbar_y] != true
  end

  defp rail_width?(_, _, _), do: true

  defp paired_paint?(attrs, fields) do
    spec = Emerge.Engine.AttrValidation.normalize_animation!(attrs.animate)
    first = hd(spec.keyframes)

    axis =
      case Map.keys(fields) do
        [i] when i in [:width, :height] -> i
        _ -> nil
      end

    # The opacity + fill pair has its own allocation proof. Group
    # admission never borrows it for a second field or a different paint table.
    opacity_pair? =
      axis != nil and Map.keys(first) == [:alpha] and
        (match?({:px, v} when v <= @max_change_width, attrs[axis]) or
           fill_length?(attrs[axis]))

    styles? =
      no_overrides?(attrs) or
        (size_styles?(attrs, true, true) and (is_nil(axis) or match?({:px, _}, attrs[axis])))

    not compound_table?(spec) and styles? and
      Enum.all?(
        [
          :animate_exit,
          :layout_scale,
          :scroll_position_x,
          :scroll_position_y,
          :scroll_x,
          :scroll_y
        ],
        &is_nil(attrs[&1])
      ) and
      (opacity_pair? or
         (Enum.all?(Map.keys(fields), fn f ->
            not Map.has_key?(first, f) and
              (f not in [:width, :height] or
                 match?({:px, v} when v <= @max_change_width, attrs[f]))
          end) and
            Map.keys(first) --
              [
                :move_x,
                :move_y,
                :rotate,
                :scale,
                :alpha,
                :background,
                :border_color,
                :font_color,
                :box_shadow
              ] == [] and
            not match?({:image, _, _}, first[:background]) and
            extended_regular?(:el, attrs, spec)))
  end

  defp content_lifecycle?(:column, %{width: :fill, height: :content} = a, spec, direction) do
    is_nil(a[:animate]) and is_nil(a[:animate_change]) and is_nil(a[:layout_rotate]) and
      is_nil(a[:layout_scale]) and no_overrides?(a) and content_keys?(spec, direction) and
      (direction == :enter or is_nil(a[:animate_enter]) or
         content_keys?(
           Emerge.Engine.AttrValidation.normalize_animation!(:animate_enter, a.animate_enter),
           :enter
         ))
  end

  defp content_lifecycle?(_, _, _, _), do: false

  defp content_keys?(%{repeat: :once, keyframes: [first, last]}, direction)
       when map_size(first) == 1 and map_size(last) == 1 do
    {pixel, natural} = if direction == :enter, do: {first, last}, else: {last, first}
    match?(%{height: {:px, n}} when n <= 65_536, pixel) and natural == %{height: :content}
  end

  defp content_keys?(_, _), do: false

  @inks [:background, :border_color, :font_color, :svg_color]
  defp exit_axes(
         %{keyframes: [first | _] = rows} = spec,
         %{attrs: attrs, type: kind} = element,
         site
       ) do
    # Metrics and normalized geometry have fixed sizes. Only ink can vary.
    metrics = Enum.filter(@metrics, &Map.has_key?(first, &1))
    transforms = Enum.filter([:layout_scale, :layout_rotate], &Map.has_key?(first, &1))
    inks = Enum.filter([:box_shadow | @inks], &Map.has_key?(first, &1))

    fields =
      Enum.filter(
        [:border_radius, :border_width, :padding, :spacing, :spacing_xy],
        &Map.has_key?(first, &1)
      ) ++ inks

    size? = Map.has_key?(first, :width) or Map.has_key?(first, :height)
    turn? = :layout_rotate in transforms or (size? and turning?(attrs))

    if (not turn? or turn_box?(element, first, site)) and
         (metrics == [] or kind in @typography_owners) and
         (fields == [] or kind in @paint_boxes or fields == [:font_color]) and
         (:svg_color not in inks or (kind == :image and attrs[:svg_expected] == true)) and
         (inks == [] or (paint_rows?(rows, inks, :exit) and exit_source?(attrs, inks))) do
      fields = transforms ++ metrics ++ fields
      keys = if fields == [], do: rows, else: Enum.map(rows, &Map.drop(&1, fields))
      exit_lengths(%{spec | keyframes: keys}, attrs)
    end
  end

  defp pixel_box?(attrs), do: match?(%{width: {:px, _}, height: {:px, _}}, attrs)

  defp turn_box?(%{attrs: attrs} = element, first, site) do
    Enum.all?([:width, :height], fn axis ->
      match?({:px, _}, attrs[axis]) or
        (not Map.has_key?(first, axis) and
           (attrs[axis] in [nil, :content] or
              (fill_length?(attrs[axis]) and cross_offer?(axis, site))))
    end) and not (is_nil(attrs[:width]) and auto_fill_column?(element))
  end

  defp cross_offer?(:height, {:row, incoming}), do: (incoming &&& @turn_height) != 0
  defp cross_offer?(:width, {:column, incoming}), do: (incoming &&& @turn_width) != 0
  defp cross_offer?(_, _), do: false

  defp auto_fill_column?(%{type: type, children: children}) when type in [:column, :text_column],
    do: Enum.any?(children, &contains_fill?(&1.attrs[:width]))

  defp auto_fill_column?(_), do: false

  defp contains_fill?({op, a, b}) when op in [:min, :max],
    do: contains_fill?(a) or contains_fill?(b)

  defp contains_fill?(length), do: fill_length?(length)

  defp turning?(attrs) do
    not is_nil(attrs[:layout_rotate]) or
      (not is_nil(attrs[:animate]) and
         Map.has_key?(
           hd(Emerge.Engine.AttrValidation.normalize_animation!(attrs.animate).keyframes),
           :layout_rotate
         ))
  end

  defp exit_lengths(%{keyframes: [first | _] = rows} = spec, attrs) do
    axes = Enum.filter([:width, :height], &Map.has_key?(first, &1))

    cond do
      axes == [] and lifecycle_paint?(spec) ->
        []

      axes != [] and
        Enum.all?(axes, &match?({:px, v} when v <= 65_536, attrs[&1])) and
        Enum.all?(rows, fn row -> Enum.all?(axes, &match?({:px, v} when v <= 65_536, row[&1])) end) and
          lifecycle_paint?(%{spec | keyframes: Enum.map(rows, &Map.drop(&1, axes))}) ->
        axes

      true ->
        nil
    end
  end

  defp paint_exit?(nil), do: true

  defp paint_exit?(exit) do
    %{keyframes: [first | _]} =
      Emerge.Engine.AttrValidation.normalize_animation!(:animate_exit, exit)

    not Map.has_key?(first, :width) and not Map.has_key?(first, :height)
  end

  defp exit_source?(attrs, inks) do
    supported? = fn row ->
      Enum.all?(inks, fn key ->
        case row[key] do
          shadows when key == :box_shadow and is_list(shadows) ->
            Enum.all?(shadows, &(inline_solid?(&1.color) or inline_gradient?(&1.color)))

          {:color_gradient, _, _} = g ->
            inline_gradient?(g)

          _ ->
            true
        end
      end)
    end

    supported?.(attrs) and
      Enum.all?(@states, fn key ->
        not Map.has_key?(attrs, key) or
          supported?.(Emerge.Engine.AttrValidation.normalize_state_style!(key, attrs[key]))
      end) and
      (is_nil(attrs[:animate]) or
         Enum.all?(
           Emerge.Engine.AttrValidation.normalize_animation!(attrs.animate).keyframes,
           supported?
         ))
  end

  # Resolve the transient before falling back to ordinary regular/change pools.
  # If it can't share the site, its plain width still participates in those pools.
  defp fill_enter_row?(%{type: :row, attrs: %{width: {:px, n}} = a, children: kids} = row)
       when n <= @max_change_width do
    offer_host?(row) and no_overrides?(a) and Enum.count_until(kids, 9) <= 8 and
      Enum.reduce_while(kids, false, fn %{attrs: c} = e, seen ->
        cond do
          is_nil(c[:animate_enter]) and e.type == :el and is_nil(c[:animate]) and
            is_nil(c[:animate_change]) and is_nil(c[:layout_scale]) and is_nil(c[:layout_rotate]) and
              independent_bound?(c[:width]) ->
            {:cont, seen}

          !seen and viewport_cell?(e) and no_overrides?(c) and is_nil(c[:animate]) and
            (is_nil(c[:animate_change]) or
               (match?({:px, _}, c[:width]) and
                  match?(%{width: _} = policy when map_size(policy) == 1, c[:animate_change]))) and
            is_nil(c[:animate_exit]) and
            (c[:width] == :fill or match?({:px, v} when v <= @max_change_width, c[:width])) and
              fill_enter?(c[:animate_enter]) ->
            {:cont, true}

          true ->
            {:halt, false}
        end
      end)
  end

  defp fill_enter_row?(_), do: false

  defp fill_enter?(nil), do: false

  defp fill_enter?(value) do
    fill_enter_keys?(Emerge.Engine.AttrValidation.normalize_animation!(:animate_enter, value))
  end

  defp fill_enter_keys?(spec) do
    match?(
      %{keyframes: [%{width: {:px, n}} = a, %{width: :fill} = b], repeat: repeat}
      when n <= 65_536 and map_size(a) == 1 and map_size(b) == 1 and repeat in [:once, 1],
      spec
    )
  end

  defp change_entrance?(%{attrs: a} = el, %{keyframes: [first | _]} = enter) do
    captured = Enum.filter([:width, :height], &Map.has_key?(first, &1))

    fade? = Map.has_key?(a.animate_change, :alpha)
    translates? = Enum.any?([:move_x, :move_y], &Map.has_key?(a.animate_change, &1))

    paint? =
      Enum.any?([:rotate, :scale], &Map.has_key?(a.animate_change, &1)) or
        (captured == [] and fade? and not translates?)

    eligible? =
      Enum.all?(a.animate_change, fn
        {f, _} when f in [:alpha, :move_x, :move_y, :rotate, :scale] ->
          (captured != [] or translates? or paint?) and Map.has_key?(first, f) and is_number(a[f])

        {axis, _} ->
          axis in captured and match?({:px, goal} when goal <= @max_change_width, a[axis])
      end)

    captured_run? =
      if captured == [],
        do: (translates? or paint?) and entrance?(enter),
        else: pixel_entrance?(enter, a)

    cond do
      !eligible? || a[:animate_exit] || a[:layout_scale] ->
        false

      is_nil(a[:animate]) ->
        viewport_cell?(el) and
          ((not translates? and not fade? and captured == [:width]) or
             captured_run?)

      true ->
        successor?(a.animate) and captured_run?
    end
  end

  defp enter_styles?(attrs, %{keyframes: [first | _]}) do
    transforms? =
      (is_nil(attrs[:layout_rotate]) or not Map.has_key?(first, :rotate)) and
        (is_nil(attrs[:layout_scale]) or not Map.has_key?(first, :scale))

    transforms? and
      (no_overrides?(attrs) or
         (is_nil(attrs[:animate_exit]) and size_styles?(attrs, true, true)))
  end

  defp enter_successor?(attrs) do
    successor?(attrs[:animate]) or
      pixel_entrance?(
        Emerge.Engine.AttrValidation.normalize_animation!(attrs.animate),
        attrs
      )
  end

  defp successor?(nil), do: true

  defp successor?(val) do
    entrance?(Emerge.Engine.AttrValidation.normalize_animation!(val))
  end

  defp pixel_entrance?(%{keyframes: [first | _] = rows} = spec, attrs) do
    axes = Enum.filter([:width, :height], &Map.has_key?(first, &1))

    axes != [] and
      (is_nil(attrs[:animate_exit]) or
         Enum.all?(axes, &match?({:px, v} when v <= 65_536, attrs[&1]))) and
      is_nil(attrs[:layout_rotate]) and attrs[:scrollbar_x] != true and
      attrs[:scrollbar_y] != true and Enum.all?(axes, &match?({:px, _}, attrs[&1])) and
      Enum.all?(rows, fn row -> Enum.all?(axes, &match?({:px, v} when v <= 65_536, row[&1])) end) and
      entrance?(%{spec | keyframes: Enum.map(rows, &Map.drop(&1, axes))})
  end

  defp entrance?(spec) do
    lifecycle_paint?(spec) or solid_policy?(spec, &lifecycle_paint?/1)
  end

  defp lifecycle_paint?(%{keyframes: rows}) do
    Enum.all?(rows, fn row ->
      Enum.all?(row, fn
        {:alpha, _} -> true
        {axis, v} when axis in [:move_x, :move_y] -> abs(v) <= 65_536
        {:rotate, _} -> true
        {:scale, v} -> abs(v) <= 65_536
        _ -> false
      end)
    end)
  end

  # Direct row lookup needs a common stride up to (but not including) the
  # last row. The terminal color may therefore use a different wire format.
  defp solid_policy?(%{keyframes: [first | _] = rows} = spec, supported?) do
    keys = Enum.filter([:background, :font_color, :border_color], &Map.has_key?(first, &1))

    keys != [] and solid_rows?(rows, keys) and
      supported?.(%{spec | keyframes: Enum.map(rows, &Map.drop(&1, keys))})
  end

  defp solid_rows?(rows, keys), do: paint_rows?(rows, keys, :solid)

  defp paint_rows?(rows, keys, mode) do
    widths =
      Enum.map(rows, fn row ->
        Enum.reduce_while(keys, 0, fn key, n ->
          case row[key] do
            shadows when mode == :exit and key == :box_shadow ->
              case shadow_bytes(shadows) do
                :unsupported -> {:halt, :unsupported}
                bytes -> {:cont, n + bytes}
              end

            {:image, src, _} when mode == :exit and key == :background ->
              {:cont, n + 4 + file_name_bytes(src)}

            {:color_gradient, stops, _} = g when mode == :exit ->
              if inline_gradient?(g),
                do: {:cont, n + 13 + Enum.sum_by(stops, &solid_bytes/1)},
                else: {:halt, :unsupported}

            color ->
              if inline_solid?(color),
                do: {:cont, n + solid_bytes(color)},
                else: {:halt, :unsupported}
          end
        end)
      end)

    :unsupported not in widths and
      (length(rows) <= 32 or length(Enum.uniq(Enum.drop(widths, -1))) == 1)
  end

  defp shadow_bytes(shadows) do
    Enum.reduce_while(shadows, 1, fn %{color: color}, n ->
      cond do
        inline_solid?(color) ->
          {:cont, n + 33 + solid_bytes(color)}

        inline_gradient?(color) ->
          {:color_gradient, stops, _} = color
          {:cont, n + 33 + 13 + Enum.sum_by(stops, &solid_bytes/1)}

        true ->
          {:halt, :unsupported}
      end
    end)
  end

  defp solid_bytes({:color_rgb, _}), do: 4
  defp solid_bytes({:color_rgba, _}), do: 5
  defp solid_bytes(name), do: 3 + byte_size(Atom.to_string(name))

  defp file_name_bytes(%Emerge.Assets.Ref{path: path}), do: byte_size(path)
  defp file_name_bytes({:path, path}), do: byte_size(path)
  defp file_name_bytes(name), do: byte_size(to_string(name))

  defp scaled_regular?(
         %{type: :el, attrs: attrs},
         %{keyframes: [first | _] = rows} = spec
       ) do
    Map.has_key?(first, :layout_scale) and not Map.has_key?(first, :scale) and
      is_nil(attrs[:scale]) and
      not Enum.any?(
        [:background, :border_color, :font_color],
        &match?({:color_gradient, _, _}, first[&1])
      ) and
      Enum.all?(rows, &(&1.layout_scale >= 1 / 65_536 and &1.layout_scale <= 65_536)) and
      extended_regular?(
        :el,
        attrs,
        %{spec | keyframes: Enum.map(rows, &Map.delete(&1, :layout_scale))},
        true
      )
  end

  defp scaled_regular?(_, _), do: false

  defp layout_entrance?(%{attrs: a} = el, %{keyframes: [first | _]} = spec) do
    map_size(first) == 1 and viewport_cell?(el) and no_overrides?(a) and
      Enum.all?([:width, :height], &match?({:px, n} when n <= 65_536, a[&1])) and
      Enum.all?([:animate, :animate_exit, :animate_change, :rotate, :scale], &is_nil(a[&1])) and
      sampled_transform?(el, spec)
  end

  defp sampled_transform?(%{attrs: a}, %{keyframes: [first | _] = rows}) do
    Map.keys(first) -- [:layout_scale, :layout_rotate] == [] and size_styles?(a) and
      (not Map.has_key?(first, :layout_rotate) or
         (pixel_box?(a) and is_nil(a[:rotate]))) and
      (not Map.has_key?(first, :layout_scale) or
         (is_nil(a[:scale]) and
            Enum.all?(rows, &(&1.layout_scale >= 1 / 65_536 and &1.layout_scale <= 65_536))))
  end

  # Material tables still require disjoint interaction paint.
  @box_keys [:padding, :spacing, :spacing_xy, :border_width, :border_radius]
  defp compound_table?(%{keyframes: [first | _] = rows}) do
    map_size(first) >= 2 and
      (Map.has_key?(first, :box_shadow) or Map.has_key?(first, :svg_color) or
         Enum.any?(rows, fn row -> Enum.any?(@inks, &match?({:color_gradient, _, _}, row[&1])) end))
  end

  defp compound_material?(kind, attrs, %{keyframes: [first | _] = rows} = spec) do
    compound_table?(spec) and (kind in @containers or kind == :image) and
      (not Map.has_key?(first, :svg_color) or (kind == :image and attrs[:svg_expected] == true)) and
      size_styles?(attrs, true, true) and
      Enum.all?(@states, fn key ->
        Enum.all?(Map.get(attrs, key, %{}), fn {f, _} -> not Map.has_key?(first, f) end)
      end) and
      Enum.all?(rows, fn row ->
        Enum.all?(row, fn
          {field, _} when field in @box_keys ->
            true

          {field, v} when field in @inks ->
            inline_solid?(v) or inline_gradient?(v)

          {:box_shadow, slots} ->
            length(slots) <= 8 and
              Enum.all?(slots, &(inline_solid?(&1.color) or inline_gradient?(&1.color)))

          _ ->
            false
        end)
      end)
  end

  defp extended_regular?(kind, attrs, %{keyframes: [first | _]} = spec, scaled? \\ false) do
    gaps = [:font_letter_spacing, :font_word_spacing]

    metrics = [:padding, :spacing, :spacing_xy] ++ gaps
    fields = Map.keys(first)

    cond do
      not scaled? and compound_table?(spec) ->
        compound_material?(kind, attrs, spec)

      not scaled? and kind != :el and kind in @paint_boxes and entrance?(spec) ->
        no_overrides?(attrs) or
          (is_nil(attrs[:animate_exit]) and size_styles?(attrs, true, true)) or
          (kind not in @containers and size_styles?(attrs))

      not size_styles?(
        attrs,
        kind == :el and is_nil(attrs[:animate_exit]) and
            (:alpha in fields or (not scaled? and fields -- @solid_paint == [])),
        kind == :el and is_nil(attrs[:animate_exit]) and (not scaled? or :border_color in fields)
      ) ->
        false

      not scaled? and fields -- [:font_size, :font_color | gaps] == [] and
        kind in @typography_owners and
          (:font_color not in fields or solid_rows?(spec.keyframes, [:font_color])) ->
        true

      kind == :el and
        match?({:image, _, _}, first[:background]) and
          fields -- [:background, :move_x, :move_y, :alpha] == [] ->
        no_overrides?(attrs) and paint_exit?(attrs[:animate_exit]) and
          Enum.all?(spec.keyframes, &(&1.background == first.background))

      kind == :el and fields == [:box_shadow] and
        length(spec.keyframes) <= 32 and length(first.box_shadow) <= 8 ->
        no_overrides?(attrs) and
          Enum.all?(spec.keyframes, fn row ->
            Enum.all?(row.box_shadow, fn shadow ->
              inline_solid?(shadow.color) or inline_gradient?(shadow.color)
            end)
          end)

      fields in [[:background], [:font_color], [:border_color], [:svg_color]] and
        length(spec.keyframes) <= 32 and
          gradient_table?(spec.keyframes, hd(fields)) ->
        no_overrides?(attrs) and
          if fields == [:svg_color],
            do: kind == :image and attrs[:svg_expected] == true,
            else: kind == :el

      kind == :el and fields in [[:background], [:font_color], [:border_color]] and
          match?({:color_gradient, _, _}, first[hd(fields)]) ->
        no_overrides?(attrs) and uniform_colors?(spec.keyframes, hd(fields))

      kind == :el ->
        direct = [:border_radius, :border_width | gaps]

        spec =
          if Enum.any?(fields, &(&1 in direct)),
            do: %{spec | keyframes: Enum.map(spec.keyframes, &Map.drop(&1, direct))},
            else: spec

        supported? = &pixel_policy?(attrs, &1, :port)
        supported?.(spec) or solid_policy?(spec, supported?)

      kind in [:text, :paragraph, :text_column] ->
        fields -- gaps == []

      kind in [:row, :column, :wrapped_row, :wrapped_column] ->
        fields -- metrics == []

      true ->
        false
    end
  end

  defp regular?(:slider, attrs, %{keyframes: [first | _] = rows}) do
    Map.keys(first) in [[:width], [:height]] and natural_geometry?(attrs) and
      Enum.all?(rows, fn row -> match?([{:px, v}] when v <= 65_536, Map.values(row)) end)
  end

  defp regular?(kind, attrs, %{keyframes: [first | _] = rows} = spec) do
    case {kind, Map.keys(first)} do
      {:image, [:svg_color]} ->
        attrs[:svg_expected] == true and no_overrides?(attrs) and
          uniform_colors?(rows, :svg_color)

      {:el, [:box_shadow]} ->
        no_overrides?(attrs) and uniform_colors?(rows, :box_shadow)

      {:el, _} ->
        no_overrides?(attrs) and pixel_policy?(attrs, spec, :pixels)

      _ ->
        false
    end
  end

  # Normalization already requires identical key sets across keyframes.
  defp pixel_policy?(attrs, %{keyframes: [first | _] = rows}, scope) do
    fields = Map.keys(first)
    sizes = Enum.filter(fields, &(&1 in [:width, :height]))
    fixed? = fn axis -> axis in sizes or match?({:px, _}, Map.get(attrs, axis)) end

    box = if scope == :port, do: [:padding, :spacing, :spacing_xy], else: []

    (not Map.has_key?(first, :layout_rotate) or (fixed?.(:width) and fixed?.(:height))) and
      Enum.all?(
        fields -- (sizes ++ box),
        &(&1 in [:move_x, :move_y, :rotate, :layout_rotate, :scale, :alpha])
      ) and
      pixel_rows?(sizes, scope, attrs, rows)
  end

  # The native sampler addresses equal-size rows directly. Do not retain a
  # partial track when the wire format or stop count changes between rows.
  defp gradient_table?(rows, key) do
    lifted =
      key == :svg_color or Enum.any?(rows, &match?({:color_gradient, _, _}, &1[key]))

    Enum.all?(rows, fn row ->
      inline_gradient?(row[key]) or (lifted and inline_solid?(row[key]))
    end)
  end

  defp inline_gradient?({:color_gradient, stops, _}) when length(stops) in 2..256,
    do: Enum.all?(stops, &inline_solid?/1)

  defp inline_gradient?(_), do: false
  defp inline_solid?({tag, _}) when tag in [:color_rgba, :color_rgb], do: true
  # The native color reader resolves the same names as static paint. An
  # invalid name is a declaration error, not a feature to skip.
  defp inline_solid?(name), do: is_atom(name)

  defp uniform_colors?(rows, key) do
    [first | _] = rows

    colors = fn row ->
      case row[key] do
        {:color_gradient, stops, _}
        when key in [:svg_color, :font_color, :border_color, :background] and length(stops) <= 256 ->
          stops

        shadows when key == :box_shadow ->
          Enum.map(shadows, & &1.color)

        _ ->
          :unsupported
      end
    end

    case colors.(first) do
      [{format, _} | _] when format in [:color_rgba, :color_rgb] ->
        Enum.all?(rows, fn row ->
          case colors.(row) do
            values when is_list(values) -> Enum.all?(values, &match?({^format, _}, &1))
            _ -> false
          end
        end)

      [] when key == :box_shadow ->
        Enum.all?(rows, &(&1[key] == []))

      _ ->
        false
    end
  end

  defp size_styles?(attrs, allow_alpha \\ false, allow_border \\ false) do
    Enum.all?(@states, fn key ->
      Enum.all?(Map.get(attrs, key, %{}), fn {field, color} ->
        (field == :alpha and allow_alpha and is_number(color) and color >= 0 and color <= 1) or
          ((field in [:background, :font_color] or (field == :border_color and allow_border)) and
             (is_atom(color) or match?({kind, _} when kind in [:color_rgb, :color_rgba], color)))
      end)
    end)
  end

  defp no_overrides?(attrs), do: Enum.all?(@states, fn key -> Map.get(attrs, key, %{}) == %{} end)
  defp pixel_rows?([], _, _, _), do: true

  defp pixel_rows?(axes, mode, attrs, rows) do
    (mode == :port or (attrs[:scrollbar_x] != true and attrs[:scrollbar_y] != true)) and
      Enum.all?(rows, fn row -> Enum.all?(axes, &match?({:px, _}, row[&1])) end)
  end

  defp owner(%{type: :image, attrs: %{svg_expected: true}}), do: "svg/2"
  defp owner(%{type: :slider}), do: "Input.slider/2"
  defp owner(%{type: :text_input}), do: "Input.text/2"
  defp owner(%{type: :multiline}), do: "Input.multiline/2"
  defp owner(%{type: kind}), do: Atom.to_string(kind)
end
