defmodule EmergeSkia.Compatibility do
  @moduledoc false
  import Bitwise
  require Logger
  alias Emerge.Engine.{AttrCodec, Element, Patch, ScrollTarget}
  alias Emerge.Engine.Tree.{Attrs, Nearby}
  alias Emerge.UI.Internal.Validation
  alias EmergeSkia.Native

  # Only whole, known features without a retained implementation. This is not a
  # rescue around encode/submit. Remove entries when the renderer gains support.
  @attributes [
    animate_change: "Animation.change/3",
    animate: "Animation.animate/4",
    animate_enter: "Animation.animate_enter/4",
    animate_exit: "Animation.animate_exit/4",
    font_letter_spacing: "Font.letter_spacing/1",
    font_word_spacing: "Font.word_spacing/1"
  ]
  @states [:mouse_over, :focused, :mouse_down]
  @mouse_listeners [
    :on_mouse_down,
    :on_mouse_up,
    :on_mouse_enter,
    :on_mouse_leave,
    :on_mouse_move
  ]
  @spacing [:font_letter_spacing, :font_word_spacing]
  @gradient_names ~w(black white red blue green cyan magenta yellow orange purple pink gray grey navy teal)a
  @max_change_width 1 <<< 64
  @row_lifecycle_bit 1 <<< 60
  @subtree_exit_bit 1 <<< 63
  @sampled_layout_family 2
  @paired_paint_family 4
  @paired_fields_family 8
  @paired_style_family 16
  @width_handoff_family 32
  @height_handoff_family 64
  @box_handoff_family 128
  @opacity_handoff_family 256
  @box_opacity_handoff_family 512
  @content_column_family 1024
  @image_column_family 2048
  @content_row_family 4096
  @wrapped_forward_family 131_072
  @wrapped_image_family 262_144
  @wrapped_text_family 524_288
  @intrinsic_tree_family 1_048_576
  @measured_pool_family 2_097_152
  @lifecycle_family 16_777_216
  @typography_family 33_554_432
  @material_box_family 67_108_864
  @containers [:el, :row, :column, :wrapped_row, :wrapped_column, :paragraph, :text_column]
  @mixed_wrap_family 8_388_608
  @paint_handoff_family 4_194_304
  @mixed_row_family 8192
  @mixed_pool_family 16384
  @translation_handoff_family 32768
  @style_alpha_family 65536
  @fixed_box_family 1
  @box_family_mask @sampled_layout_family ||| @fixed_box_family
  @metric_inputs [font_size: 4, font_letter_spacing: 1, font_word_spacing: 2]
  @block_boxes [:el, :row, :column, :wrapped_row, :wrapped_column]
  @scale_card_bit 1 <<< 62
  @wrap_line 4
  @nested_row_exit_bit 1 <<< 61
  @adjacent_lengths_bit 1 <<< 36
  @fill_enter_bit 1 <<< 34
  @fill_enter_change_bit 1 <<< 35
  @omitted Keyword.keys(@attributes)
  @kinds [:video]
  @features @omitted ++ @kinds ++ [:custom_font]
  @bits @features |> Enum.with_index() |> Map.new(fn {k, i} -> {k, 1 <<< i} end)
  @bundled [
    :default,
    :monospace,
    :"sans-serif",
    "default",
    "sans-serif",
    "monospace",
    "JetBrains Mono NL",
    "JetBrains Mono",
    :"JetBrains Mono NL",
    :"JetBrains Mono"
  ]

  def project(r, %Element{} = tree) when is_reference(r) do
    if enabled?(r) do
      {families, video?} = renderer_capabilities(r)

      {projected, ctx} =
        visit(
          tree,
          %{
            seen: MapSet.new(),
            count: 0,
            warnings: 0,
            regular_scope: regular_scope(),
            enter?: Native.enter_translations?(),
            extensions: Native.animation_extensions(),
            families: families,
            video?: video?,
            exit?: Native.exit_translations?(),
            pixel_change?: Native.pixel_width_change?(),
            label?: Native.content_label_change?(),
            accordion?: Native.content_accordion_change?(),
            legacy_fonts?: not Native.registered_fonts?(),
            legacy_spacing?: not Native.font_spacing?()
          },
          0,
          false,
          :root,
          {:root, 3, :root, 0}
        )

      warn(r, ctx.warnings)
      # An initially absent viewport has no draw. A skipped root, on the
      # other hand, should present a blank frame even on the first upload.
      projected || Emerge.UI.none()
    else
      tree
    end
  end

  def project(_renderer, tree), do: tree

  # Optional field, not a new NIF export: old BEAM modules still load a new NIF.
  defp renderer_capabilities(r) do
    case Native.renderer_info(r) do
      {:ok, %{capabilities: caps}} ->
        families =
          case caps[:animation_families] do
            {1, flags} when is_integer(flags) and flags >= 0 -> flags
            _ -> 0
          end

        {families, caps[:binary_video] == true}

      _ ->
        {0, false}
    end
  end

  # Previously built native libraries only support strict submission.
  def enabled?(renderer) do
    Native.skips_features?(renderer)
  catch
    :error, :nif_not_loaded -> false
  end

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
  defp description(:video), do: "skipping unsupported video/2 subtree"
  defp description(key), do: "skipping unsupported #{Keyword.fetch!(@attributes, key)} attribute"

  defp visit(%Element{} = e, ctx, depth, hidden?, site, {host, incoming, edge, inherited}) do
    if depth > 512 or ctx.count >= 1_000_000,
      do: raise(ArgumentError, "tree exceeds depth or node limit")

    if depth == 0 && Map.has_key?(e.attrs, :animate_exit),
      do: raise(ArgumentError, "animate_exit is not allowed on the viewport root")

    tag = Patch.kind_tag!(e.type)
    ctx = claim(%{ctx | count: ctx.count + 1}, e.key)
    check_shape!(e.type, e.children)
    site = projected_site(site, e)
    wide? = site == :wide_metrics or (ctx.label? and not label_metrics?(e.attrs))

    {attrs, mask} =
      attributes(
        e,
        ctx,
        if(
          wide? and
            site not in [
              :allocation_row,
              :keyframe_row,
              :height_pool,
              :keyframe_column,
              :fill_enter_row
            ],
          do: :wide_metrics,
          else: site
        ),
        {host, incoming, edge, inherited}
      )

    {hidden?, warnings} =
      cond do
        hidden? -> {true, ctx.warnings}
        e.type in @kinds and not ctx.video? -> {true, ctx.warnings ||| Map.fetch!(@bits, e.type)}
        true -> {false, ctx.warnings ||| mask}
      end

    ctx = %{ctx | warnings: warnings}
    if hidden?, do: validate_hidden!(e, tag, attrs)
    # Derive offers from the surviving parent policy. Skipping a parent clock
    # need not remove a legal child clock in the now-static pool.
    e = if mask == 0, do: e, else: %{e | attrs: attrs}
    group = if e.type == :slider, do: :slot, else: :child

    child_site =
      cond do
        (ctx.extensions &&& @fill_enter_bit) != 0 and fill_enter_row?(e, ctx.extensions) ->
          :fill_enter_row

        upward = upward_site(e, ctx.extensions, {host, incoming}) ->
          upward

        allocation =
            (ctx.extensions &&& 16) != 0 and
              allocation_site(e, ctx.extensions, ctx.families, {host, incoming}) ->
          allocation

        wide? ->
          :wide_metrics

        e.type == :row and (ctx.families &&& @intrinsic_tree_family) != 0 and
          offer_host?(e) and match?({:px, _}, e.attrs[:width]) and
            match?({:px, _}, e.attrs[:height]) ->
          :fixed_row

        ctx.accordion? ->
          height_site(e, site, ctx.extensions)

        true ->
          e.type
      end

    metrics =
      if (ctx.families &&& @box_family_mask) == @fixed_box_family,
        do: metric_inputs(e.attrs, inherited),
        else: 0

    {children, ctx} =
      edges(
        e.children,
        ctx,
        depth,
        hidden?,
        group,
        child_site,
        {e.type, child_offers(e, incoming, ctx.extensions),
         if(
           e.type in @block_boxes and
             not (e.type == :el and edge != :nearby and host == :paragraph and
                    e.attrs[:align_x] in [nil, :center]),
           do: :block,
           else: :ordinary
         ), metrics}
      )

    {nearby, ctx} =
      edges(
        e.nearby,
        ctx,
        depth,
        hidden?,
        :nearby,
        if(wide?, do: :wide_metrics, else: :nearby),
        {e.type, 0, :nearby, metrics}
      )

    {if(!hidden?, do: %{e | attrs: attrs, children: children, nearby: nearby}), ctx}
  end

  defp claim(ctx, nil), do: ctx

  defp claim(ctx, key) do
    if MapSet.member?(ctx.seen, key),
      do: raise(ArgumentError, "duplicate explicit key: #{inspect(key)}")

    %{ctx | seen: MapSet.put(ctx.seen, key)}
  end

  defp edges([], ctx, _, _, _, _, _), do: {[], ctx}

  defp edges(items, ctx, depth, hidden?, group, site, host) do
    {rev, ctx, _, _} =
      Enum.reduce(items, {[], ctx, nil, 0}, fn item, {acc, ctx, mode, n} ->
        if n >= 65_535, do: raise(ArgumentError, "too many children or nearby mounts")
        {slot, e} = edge(group, item)
        keyed = not is_nil(e.key)

        if mode != nil and mode != keyed,
          do: raise(ArgumentError, "mixed keyed and unkeyed #{group} siblings")

        host =
          if group == :slot and n < 2, do: {:slider_rail, 0, :slot, elem(host, 3)}, else: host

        {child, ctx} = visit(e, ctx, depth + 1, hidden?, site, host)

        acc =
          cond do
            # Preserve the three fixed positions, even when a slot is video.
            is_nil(child) and group == :slot and not hidden? ->
              [%{Emerge.UI.none() | key: e.key} | acc]

            is_nil(child) ->
              acc

            group in [:child, :slot] ->
              [child | acc]

            true ->
              [{slot, child} | acc]
          end

        {acc, ctx, keyed, n + 1}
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

  defp height_site(%{type: :el, attrs: %{width: :fill, height: :fill}} = e, :root, ext)
       when (ext &&& 1 <<< 59) != 0 do
    if offer_host?(e), do: :fixed_height_host, else: :el
  end

  defp height_site(%{type: type, attrs: a}, parent, _) when type in [:el, :column] do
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

  defp height_site(%{type: type}, _, _), do: type

  defp accordion?(%{type: :el, attrs: a, children: [body]}, :accordion_column) do
    a[:width] == :fill and a[:height] == :content and unpadded?(a) and no_overrides?(a) and
      is_nil(a[:layout_scale]) and accordion_body?(body)
  end

  defp accordion?(_, _), do: false

  defp content_column?(
         %{type: :column, attrs: a, children: children},
         :accordion_column,
         %{height: _} = fields,
         families
       )
       when map_size(fields) == 1 do
    (families &&& @content_column_family) != 0 and a[:height] == :content and a[:width] == :fill and
      is_nil(a[:animate_exit]) and natural_body?(Map.delete(a, :animate_change)) and
      Enum.all?(children, &column_member?(&1, families))
  end

  defp content_column?(_, _, _, _), do: false

  defp column_member?(%{type: :image, attrs: a}, families) do
    (families &&& @image_column_family) != 0 and natural_body?(a) and is_nil(a[:animate_enter]) and
      is_nil(a[:animate_exit]) and
      (a[:width] == :fill or match?({:px, w} when w <= @max_change_width, a[:width]))
  end

  defp column_member?(child, families),
    do:
      accordion_body?(child) or
        ((families &&& @intrinsic_tree_family) != 0 and intrinsic_member?(child, :height))

  defp content_row?(%{type: :row, attrs: a, children: kids}, site, %{width: _} = fields, families)
       when site in [:row, :wrapped_row] and map_size(fields) == 1 do
    (families &&& @content_row_family) != 0 and
      (site == :row or (families &&& @mixed_row_family) != 0) and a[:width] == :content and
      match?({:px, h} when h <= @max_change_width, a[:height]) and
      natural_body?(Map.drop(a, [:height, :animate_change])) and is_nil(a[:animate_enter]) and
      is_nil(a[:animate_exit]) and
      Enum.all?(kids, fn
        %{type: :image, attrs: t} ->
          (families &&& @mixed_row_family) != 0 and t[:width] in [nil, :content] and
            (pixel_operand?(t[:height]) or
               ((families &&& @intrinsic_tree_family) != 0 and t[:height] == :fill)) and
            natural_body?(Map.delete(t, :height)) and is_nil(t[:animate_enter]) and
            is_nil(t[:animate_exit])

        %{type: :text, attrs: t} ->
          natural_text?(t)

        child ->
          (families &&& @intrinsic_tree_family) != 0 and
            intrinsic_member?(child, :width_at_height)
      end)
  end

  defp content_row?(_, _, _, _), do: false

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
      Enum.all?([a[:padding], a[:spacing], a[:spacing_xy]], &bounded_edges?/1)
  end

  defp bounded_edges?(nil), do: true
  defp bounded_edges?(n) when is_number(n), do: n >= 0 and n <= 65536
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

  defp wrap_role(%{type: :image, attrs: a, nearby: []}, families) do
    if (families &&& @wrapped_image_family) != 0 and a[:width] in [nil, :content] and
         match?({:px, h} when h <= @max_change_width, a[:height]) and
         natural_geometry?(a) and is_nil(a[:animate]) and zero_insets?(a[:border_width]) and
         bounded_edges?(a[:padding]),
       do: :content
  end

  defp wrap_role(%{type: :text, attrs: a, nearby: []}, families) do
    if (families &&& @wrapped_text_family) != 0 and natural_text?(a), do: :content
  end

  defp wrap_role(c, families) do
    measured? = (families &&& @measured_pool_family) != 0
    role = c.attrs[:width] && upward_role(c, :width, measured?)

    cond do
      role in [:fill, :pixel, :finite] ->
        role

      measured? and role == :loop ->
        :loop

      (families &&& @intrinsic_tree_family) != 0 and intrinsic_member?(c, :width) ->
        :content

      measured? and not match?({:px, _}, c.attrs[:width]) and independent_bound?(c.attrs[:width]) and
          intrinsic_member?(%{c | attrs: Map.put(c.attrs, :width, :content)}, :width) ->
        :fill

      true ->
        nil
    end
  end

  defp allocation_site(
         %{type: :wrapped_row, attrs: a, nearby: []} = e,
         _ext,
         families,
         {_host, incoming}
       )
       when (families &&& @wrapped_forward_family) != 0 do
    definite? =
      pixel_operand?(a[:width]) or
        ((families &&& @measured_pool_family) != 0 and a[:width] == :fill and
           (incoming &&& 1) != 0)

    if definite? and offer_host?(e) and
         natural_geometry?(a) and a[:space_evenly] != true and
         wrap_owners?(e, families),
       do: :keyframe_row
  end

  defp allocation_site(
         %{type: kind, attrs: a, children: kids} = e,
         ext,
         families,
         {host, incoming}
       )
       when kind in [:row, :column] do
    {axis, change, regular, gate} =
      if kind == :row,
        do: {:width, :allocation_row, :keyframe_row, 262_144},
        else: {:height, :height_pool, :keyframe_column, 1_048_576}

    fixed? = match?({:px, v} when v <= @max_change_width, a[axis])

    offered? =
      (ext &&& 134_217_728) != 0 and a[axis] == :fill and (incoming &&& axis_bit(axis)) != 0 and
        offer_host?(e)

    moving? = moving_main?(e, ext, {host, incoming})

    bounded_moving? =
      moving? and
        Enum.count_until(kids, &(is_nil(&1.attrs[:animate]) or paint_peer?(&1, ext)), 2) < 2

    if (((fixed? or offered?) and is_nil(a[:animate])) or bounded_moving?) and
         (kind == :row or
            ((ext &&& 524_288) != 0 and
               Enum.any?(kids, &(&1.attrs[:animate] || &1.attrs[:animate_change])))) do
      paired? =
        fixed? and is_nil(a[:animate]) and (ext &&& 1 <<< 51) != 0 and
          Enum.count_until(kids, 9) <= 8

      changes = if paired?, do: change, else: {:plain_changes, axis, change}

      Enum.reduce_while(kids, :passive, fn %{type: k, attrs: c} = child, mode ->
        literal? = fill_length?(c[axis]) or match?({:px, _}, c[axis])

        cond do
          k != :el or
            not is_nil(c[:layout_rotate]) or not is_nil(c[:layout_scale]) or
              (not is_nil(c[:animate_enter]) and
                 ((ext &&& @fill_enter_bit) == 0 or not fill_enter?(c.animate_enter))) ->
            {:halt, nil}

          kind == :column and not independent_column_child?(child) ->
            {:halt, nil}

          not paired? and fill_length?(c[axis]) and
            match?(%{^axis => _} = p when map_size(p) == 1, c[:animate_change]) and
              paint_peer?(child, ext) ->
            # Without the fill change, this is still an independent paint peer.
            {:cont, mode}

          (is_nil(c[:animate]) or paint_peer?(child, ext)) and is_nil(c[:animate_change]) and
              (literal? or ((ext &&& 8_388_608) != 0 and independent_bound?(c[axis]))) ->
            {:cont, mode}

          literal? and mode in [:passive, change] and
            match?(%{^axis => _} = p when map_size(p) == 1, c[:animate_change]) and
              (is_nil(c[:animate]) or
                 ((ext &&& 1 <<< 51) != 0 and is_nil(c[:animate_enter]) and
                    paired_paint?(c, c.animate_change, ext, families))) ->
            {:cont, change}

          mode in [:passive, :joint, :one_special, :without_special] and (ext &&& gate) != 0 and
            is_nil(c[:animate_change]) and
            is_nil(c[:animate_exit]) and no_overrides?(c) and c[:scrollbar_x] != true and
              c[:scrollbar_y] != true ->
            joint =
              if mode in [:one_special, :without_special], do: :without_special, else: :joint

            case pool_keys(child, axis, ext, literal?) do
              :pixels ->
                if fixed? and offer_host?(e) and no_overrides?(a) and forward_in_pair?(kids, axis),
                  do: {:cont, :joint},
                  else: {:halt, nil}

              special when special in [:turn, :return, :feedback] ->
                partners =
                  (forward_in_pair?(kids, axis) and
                     (special != :feedback or
                        ((ext &&& 1 <<< 48) != 0 and Enum.all?(kids, &allocation_leaf?/1)))) or
                    (special == :return and two_returns?(kids, axis)) or
                    (special == :feedback and many_finite?(e, axis, ext, families))

                cond do
                  (fixed? or (special == :feedback and offered? and (ext &&& 1 <<< 55) != 0)) and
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
        _ when not fixed? or moving? -> nil
        :passive when kind == :row -> changes
        :passive -> nil
        ^change -> changes
        mode -> mode
      end
    end
  end

  defp allocation_site(_, _, _, _), do: nil

  # The current renderer streams each goal line. Older forecasts need the
  # bounded single-line proof; neither case permits competing loops.
  defp wrap_owners?(%{children: kids} = row, families) do
    roles =
      Enum.reduce_while(kids, 0, fn c, mask ->
        case wrap_role(c, families) do
          :finite -> {:cont, mask ||| 2}
          :loop when (mask &&& 1) == 0 -> {:cont, mask ||| 1}
          role when role in [:fill, :pixel, :content] -> {:cont, mask}
          _ -> {:halt, :invalid}
        end
      end)

    case roles do
      3 when (families &&& @mixed_wrap_family) != 0 -> true
      3 -> one_forecast_line?(row, families)
      n -> n in [1, 2]
    end
  end

  defp one_forecast_line?(%{attrs: a, children: kids}, families) do
    {horizontal, _} = a[:spacing_xy] || {a[:spacing] || 0, 0}

    (families &&& @measured_pool_family) != 0 and horizontal == 0 and
      Enum.count_until(kids, 34) in 2..33 and
      Enum.reduce_while(kids, 0, fn c, owners ->
        case c.attrs[:width] && upward_role(c, :width) do
          :loop when (owners &&& 1) == 0 -> {:cont, owners ||| 1}
          :finite -> {:cont, owners ||| 2}
          _ -> {:halt, :invalid}
        end
      end) == 3
  end

  defp allocation_leaf?(%{type: :el, nearby: [], children: children, attrs: attrs}) do
    Enum.all?(children, fn c ->
      c.type == :none and c.children == [] and c.nearby == [] and
        Map.drop(c.attrs, [:__attrs_hash]) == %{}
    end) and no_overrides?(attrs) and is_nil(attrs[:animate_enter]) and
      is_nil(attrs[:animate_exit]) and attrs[:scrollbar_x] != true and attrs[:scrollbar_y] != true
  end

  defp allocation_leaf?(_), do: false

  defp paint_peer?(%{attrs: %{animate: spec}} = e, ext) when (ext &&& 1 <<< 44) != 0 do
    allocation_leaf?(e) and
      Enum.all?(Emerge.Engine.AttrValidation.normalize_animation!(spec).keyframes, fn row ->
        Map.keys(row) -- [:move_x, :move_y, :rotate, :scale, :alpha] == []
      end)
  end

  defp paint_peer?(_, _), do: false

  defp natural_parent?(
         %{type: kind, attrs: a, children: kids, nearby: []},
         %{keyframes: [first, last], repeat: repeat},
         ext,
         {host, incoming}
       )
       when (ext &&& 1 <<< 52) != 0 and kind in [:row, :column] and repeat in [:once, 1] do
    axis = if kind == :row, do: :width, else: :height
    literal? = fn row -> map_size(row) == 1 and match?({:px, v} when v <= 65_536, row[axis]) end

    to_content? = literal?.(first) and last == %{axis => :content}
    from_content? = first == %{axis => :content} and literal?.(last)

    natural_geometry?(a) and zero_insets?(a[:padding]) and zero_insets?(a[:border_width]) and
      ((to_content? and many_upward?(kids, axis, ext) and natural_site?(host, incoming, axis, a) and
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
                  ((ext &&& 1 <<< 56) != 0 and natural_site?(host, incoming, axis, a) and
                     not is_nil(child.attrs[axis]) and upward_role(child, axis) in [:loop, :pixel] and
                     no_gaps?(a)))

           [left, right] when host == :root and (ext &&& 1 <<< 53) != 0 ->
             (to_content? or from_content?) and a[:space_evenly] != true and
               zero_insets?(a[:spacing]) and zero_insets?(a[:spacing_xy]) and
               (Enum.all?([left, right], &natural_fill_cell?(&1, axis)) or
                  (to_content? and (ext &&& 1 <<< 54) != 0 and
                     upward_roles(left, right, axis) in [[:fill, :loop], [:fill, :pixel]]))

           _ ->
             false
         end)
  end

  defp natural_parent?(_, _, _, _), do: false

  defp many_finite?(%{attrs: a, children: kids, nearby: []}, axis, ext, families)
       when (ext &&& 1 <<< 58) != 0 do
    mixed = (families &&& @mixed_pool_family) != 0

    (no_gaps?(a) or (mixed and a[:space_evenly] != true)) and Enum.count_until(kids, 34) in 3..33 and
      Enum.reduce_while(kids, 0, fn c, n ->
        case not is_nil(c.attrs[axis]) && upward_role(c, axis) do
          :loop when (n &&& 1) == 0 -> {:cont, n ||| 1}
          :finite -> {:cont, n ||| 2}
          :pixel when mixed -> {:cont, n}
          _ -> {:halt, :invalid}
        end
      end) == 3
  end

  defp many_finite?(_, _, _, _), do: false

  defp many_upward?(kids, axis, ext),
    do:
      (ext &&& 1 <<< 57) != 0 and Enum.count_until(kids, 33) in 2..32 and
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
  defp upward_site(%{type: kind, attrs: a, children: kids} = e, ext, incoming)
       when (ext &&& 1 <<< 54) != 0 and kind in [:row, :column] do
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
             ext,
             incoming
           ) and
             Enum.any?(kids, &(upward_role(&1, axis) == :loop)),
           do: site
    end
  end

  defp upward_site(_, _, _), do: nil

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
            {:px, v} when v <= 65536 -> :pixel
            _ -> nil
          end

        %{repeat: rep, keyframes: [%{^axis => {:px, v}} = first, %{^axis => goal} = last]}
        when (goal == :fill or
                (weighted? and rep != :loop and is_tuple(goal) and elem(goal, 0) == :fill)) and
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

  defp moving_main?(%{type: k, attrs: %{animate: spec} = a} = e, ext, {host, incoming})
       when k in [:row, :column] and (ext &&& 268_435_456) != 0 do
    axis = if k == :row, do: :width, else: :height

    rows = Emerge.Engine.AttrValidation.normalize_animation!(spec).keyframes

    viewport? =
      ((host == :root and (ext &&& 1_073_741_824) != 0) or
         (k == :row and host == :column and (incoming &&& 1) != 0 and (ext &&& 1 <<< 37) != 0) or
         (k == :column and host == :row and (incoming &&& 2) != 0 and a[:align_y] in [nil, :top] and
            (ext &&& 1 <<< 38) != 0)) and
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

  defp moving_main?(_, _, _), do: false

  defp cross_loop?(e, %{keyframes: [a, b], repeat: :loop}, ext, host, incoming)
       when (ext &&& 1 <<< 38) != 0 and host in [:column, :row] and map_size(a) == 1 and
              map_size(b) == 1 do
    axis = if host == :column, do: :width, else: :height

    (incoming &&& axis_bit(axis)) != 0 and (axis == :width or e.attrs[:align_y] in [nil, :top]) and
      match?({:px, n} when n <= @max_change_width, a[axis]) and b[axis] == :fill and
      viewport_cell?(e) and no_overrides?(e.attrs) and
      (match?({:px, _}, e.attrs[axis]) or fill_length?(e.attrs[axis])) and
      is_nil(e.attrs[:animate_enter]) and is_nil(e.attrs[:animate_change]) and
      is_nil(e.attrs[:animate_exit])
  end

  defp cross_loop?(_, _, _, _, _), do: false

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

  defp child_offers(%{type: kind, attrs: a} = e, incoming, ext)
       when kind in [:el, :column, :row] and (ext &&& 134_217_728) != 0 do
    if offer_host?(e) do
      Enum.reduce([:width, :height], 0, fn axis, mask ->
        bit = axis_bit(axis)

        if {kind, axis} not in [{:row, :width}, {:column, :height}] and
             (match?({:px, v} when v <= @max_change_width, a[axis]) or
                (a[axis] == :fill and (incoming &&& bit) != 0)), do: mask ||| bit, else: mask
      end)
    else
      0
    end
  end

  # A Nearby of the same host does not participate in its wrap line.
  defp child_offers(%{type: :wrapped_row}, _, _), do: @wrap_line
  defp child_offers(_, _, _), do: 0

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

  defp pool_keys(%{attrs: %{animate: spec} = attrs, children: kids} = e, axis, ext, literal?) do
    spec = Emerge.Engine.AttrValidation.normalize_animation!(spec)
    rows = spec.keyframes

    natural? =
      (ext &&& 2_097_152) != 0 and Enum.any?(rows, &(&1[axis] == :content)) and
        Enum.all?(kids, &natural_child?(&1, axis))

    max_rows = if (ext &&& 4_194_304) != 0, do: 32, else: 2

    valid? =
      (literal? or (natural? and attrs[axis] in [nil, :content])) and length(rows) <= max_rows and
        (natural? or Enum.any?(rows, &fill_length?(&1[axis]))) and
        Enum.all?(rows, fn row ->
          map_size(row) == 1 and
            ((natural? and row[axis] == :content) or fill_length?(row[axis]) or
               match?({:px, v} when v <= @max_change_width, row[axis]))
        end)

    pixels =
      ((spec.repeat in [:once, 1] and (ext &&& 1 <<< 45) != 0) or
         (spec.repeat == :loop and (ext &&& 1 <<< 47) != 0)) and literal? and length(rows) == 2 and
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
          when (ext &&& @adjacent_lengths_bit) != 0 and spec.repeat in [:once, 1] ->
            :turn

          [%{^axis => start}, %{^axis => goal}]
          when (ext &&& 67_108_864) != 0 ->
            joint_start? =
              match?({:px, _}, start) or ((ext &&& 536_870_912) != 0 and fill_length?(start))

            cond do
              (ext &&& 1 <<< 46) != 0 and spec.repeat in [:once, 1] and fill_length?(start) and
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
                if (ext &&& 2_147_483_648) != 0, do: :joint, else: :solo

              (ext &&& 4_294_967_296) != 0 ->
                :restart

              true ->
                :solo
            end

          _ ->
            :solo
        end

      true ->
        nil
    end
  end

  defp pool_keys(_, _, _, _), do: nil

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
    Enum.all?([:font_size, :font_letter_spacing, :font_word_spacing], fn k ->
      case attrs do
        %{^k => n} -> is_number(n) and n >= 0 and n <= 65536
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
         %{
           regular_scope: scope,
           families: families,
           enter?: enter?,
           extensions: extensions,
           exit?: exit?,
           pixel_change?: pixel_change?,
           label?: label?,
           accordion?: accordion?,
           legacy_fonts?: legacy_fonts?,
           legacy_spacing?: legacy_spacing?
         },
         site,
         {host, incoming, edge, inherited}
       ) do
    current_handoff? = (families &&& @paint_handoff_family) != 0
    entries = if current_handoff?, do: policy_order(attrs), else: attrs

    {kept, mask} =
      Enum.reduce(entries, {attrs, 0}, fn
        {:animate_change, val}, {kept, mask} when pixel_change? ->
          attrs = if current_handoff?, do: kept, else: attrs
          fields = Validation.validate_projection_attr!(:animate_change, val)

          literal? =
            is_nil(attrs[:animate_exit]) and
              Enum.all?(fields, fn {f, _} ->
                f not in [:width, :height] or match?({:px, _}, attrs[f])
              end)

          styles =
            size_styles?(
              attrs,
              extensions,
              literal? and (families &&& @style_alpha_family) != 0 and
                not Map.has_key?(fields, :alpha),
              literal? and (families &&& @paint_handoff_family) != 0
            )

          supported_axis? =
            case fields do
              %{width: _, height: _} when map_size(fields) == 2 ->
                (extensions &&& 2048) != 0 and
                  Enum.all?(
                    [:width, :height],
                    &match?({:px, n} when n <= @max_change_width, attrs[&1])
                  ) and styles

              %{width: _} when map_size(fields) == 1 ->
                (match?({:px, x} when x <= @max_change_width, attrs[:width]) and
                   styles) or
                  (site == :allocation_row and fill_length?(attrs[:width]) and
                     styles) or (label? and label?(element, site))

              %{height: _} when map_size(fields) == 1 ->
                ((extensions &&& 2) != 0 and
                   match?({:px, h} when h <= @max_change_width, attrs[:height]) and
                   styles) or
                  (site == :height_pool and fill_length?(attrs[:height]) and
                     styles) or
                  (accordion? and accordion?(element, site))

              _ ->
                false
            end

          supported_fields? =
            (extensions &&& 16384) != 0 and styles and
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
            (content_column?(element, site, fields, families) or
               content_row?(element, site, fields, families) or
               (kind == :el and (supported_axis? or supported_fields?))) and
              (is_nil(attrs[:animate]) or paired_paint?(attrs, fields, extensions, families)) and
              not Map.has_key?(attrs, :layout_rotate) and
              attrs[:scrollbar_x] != true and attrs[:scrollbar_y] != true

          if qualified?,
            do: {kept, mask},
            else: {Map.delete(kept, :animate_change), mask ||| @bits.animate_change}

        {:animate_exit, val}, {kept, mask} when exit? ->
          spec = Emerge.Engine.AttrValidation.normalize_animation!(:animate_exit, val)

          axes = exit_axes(spec, attrs, extensions)

          turning? =
            (families &&& @sampled_layout_family) != 0 and is_list(axes) and axes != [] and
              not is_nil(attrs[:animate]) and
              Map.has_key?(
                hd(Emerge.Engine.AttrValidation.normalize_animation!(attrs.animate).keyframes),
                :layout_rotate
              )

          if not turning? and spec.repeat == :once and not is_nil(axes) and
               (exit_card?(element, host, extensions, axes) or
                  ((families &&& @lifecycle_family) != 0 and kind in @containers)),
             do: {kept, mask},
             else: {Map.delete(kept, :animate_exit), mask ||| @bits.animate_exit}

        {:animate_enter, val}, {kept, mask} when enter? ->
          # Old renderers retain their historical choice between a pair and an entrance.
          attrs = if current_handoff?, do: kept, else: attrs
          spec = Emerge.Engine.AttrValidation.normalize_animation!(:animate_enter, val)

          row? =
            kind == :row and (extensions &&& @row_lifecycle_bit) != 0 and
              is_nil(attrs[:animate]) and is_nil(attrs[:animate_change]) and
              enter_paint?(spec, false)

          if (kind == :el or row? or
                ((families &&& @lifecycle_family) != 0 and kind in @containers and
                   is_nil(attrs[:animate_change]) and entrance?(spec, extensions, families) and
                   successor?(attrs[:animate], extensions, families))) and
               enter_styles?(attrs, spec, extensions, families, kind) and
               enter_successor?(attrs, extensions, families) and
               (is_nil(attrs[:animate_change]) or
                  change_entrance?(%{element | attrs: attrs}, spec, extensions, families)) and
               ((extensions &&& 1) != 0 or spec.repeat in [:once, 1]) and
               (entrance?(spec, extensions, families) or
                  pixel_entrance?(spec, attrs, extensions, families) or
                  (site == :fill_enter_row and fill_enter?(val))),
             do: {kept, mask},
             else: {Map.delete(kept, :animate_enter), mask ||| @bits.animate_enter}

        {:animate, val}, {kept, mask} when scope != :none ->
          spec = Emerge.Engine.AttrValidation.normalize_animation!(val)

          # The parent checked the whole pool, including each regular owner.
          if rail_width?(host, element, spec, extensions) and
               (cross_loop?(element, spec, extensions, host, incoming) or
                  site in [:keyframe_row, :keyframe_column] or
                  natural_parent?(element, spec, extensions, {host, incoming}) or
                  moving_main?(element, extensions, {host, incoming}) or
                  regular?(kind, attrs, spec, scope) or
                  ((families &&& @sampled_layout_family) != 0 and
                     sampled_transform?(element, spec, extensions)) or
                  ((families &&& @box_family_mask) == @fixed_box_family and
                     box_transform?(element, spec, edge == :block, inherited)) or
                  scaled_regular?(element, spec, extensions, {host, incoming}, families) or
                  extended_regular?(kind, attrs, spec, extensions, families)),
             do: {kept, mask},
             else: {Map.delete(kept, :animate), mask ||| @bits.animate}

        {key, val}, {kept, mask}
        when key in @omitted and (key not in @spacing or legacy_spacing?) ->
          Validation.validate_projection_attr!(key, val)
          {Map.delete(kept, key), mask ||| Map.fetch!(@bits, key)}

        {key, val}, state when key in @mouse_listeners or key == :virtual_key ->
          Validation.validate_projection_attr!(key, val)
          state

        {key, style}, {kept, mask} when key in @states ->
          style = Emerge.Engine.AttrValidation.normalize_state_style!(key, style)
          {next, warnings} = project_paint(style, legacy_fonts?, legacy_spacing?)
          {Map.put(kept, key, next), mask ||| warnings}

        {:font, f}, {kept, mask} when legacy_fonts? and f not in @bundled ->
          {Map.put(kept, :font, fallback_font!(f)), mask ||| @bits.custom_font}

        _, state ->
          state
      end)

    if mask == 0 do
      {attrs, 0}
    else
      Validation.validate_attr_conflicts!(attrs, owner(kind))
      {Map.put(kept, :__attrs_hash, Attrs.attrs_hash(kept)), mask}
    end
  end

  defp rail_width?(
         :slider_rail,
         %{type: k, attrs: a},
         %{keyframes: [%{width: _} = row | _] = rows},
         ext
       ) do
    (ext &&& 1 <<< 49) != 0 and k == :el and Map.keys(row) -- [:width, :alpha] == [] and
      Enum.all?(rows, &match?({:px, v} when v <= 65_536, &1.width)) and
      is_nil(a[:animate_enter]) and is_nil(a[:animate_exit]) and no_overrides?(a) and
      is_nil(a[:layout_rotate]) and is_nil(a[:layout_scale]) and a[:scrollbar_x] != true and
      a[:scrollbar_y] != true
  end

  defp rail_width?(_, _, _, _), do: true

  defp paired_paint?(attrs, fields, ext, families) do
    spec = Emerge.Engine.AttrValidation.normalize_animation!(attrs.animate)
    first = hd(spec.keyframes)

    axis =
      case Map.keys(fields) do
        [i] when i in [:width, :height] -> i
        _ -> nil
      end

    # The historical opacity + fill pair has its own allocation proof. Group
    # admission never borrows it for a second field or a different paint table.
    legacy =
      axis != nil and (ext &&& 1 <<< 50) != 0 and Map.keys(first) == [:alpha] and
        (match?({:px, v} when v <= @max_change_width, attrs[axis]) or
           ((ext &&& 1 <<< 51) != 0 and fill_length?(attrs[axis])))

    family = if axis, do: @paired_paint_family, else: @paired_fields_family

    styles? =
      no_overrides?(attrs) or
        ((families &&& @paired_style_family) != 0 and
           size_styles?(
             attrs,
             ext,
             (families &&& @style_alpha_family) != 0 and not Map.has_key?(fields, :alpha) and
               not Map.has_key?(first, :alpha),
             (families &&& @paint_handoff_family) != 0
           ) and
           (is_nil(axis) or match?({:px, _}, attrs[axis])) and
           Enum.all?(@states, fn key ->
             Enum.all?(Map.get(attrs, key, %{}), fn {field, _} ->
               not Map.has_key?(first, field)
             end)
           end))

    not ((families &&& @material_box_family) != 0 and compound_table?(spec)) and styles? and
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
      (legacy or
         ((families &&& family) != 0 and
            Enum.all?(Map.keys(fields), fn f ->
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
            extended_regular?(:el, attrs, spec, ext, families)))
  end

  defp exit_axes(%{keyframes: [first | _] = rows} = spec, attrs, ext) do
    axes = Enum.filter([:width, :height], &Map.has_key?(first, &1))

    cond do
      axes == [] and enter_paint?(spec) ->
        []

      axes != [] and (ext &&& 16_777_216) != 0 and is_nil(attrs[:layout_rotate]) and
        Enum.all?(axes, &match?({:px, v} when v <= 65_536, attrs[&1])) and
        Enum.all?(rows, fn row -> Enum.all?(axes, &match?({:px, v} when v <= 65_536, row[&1])) end) and
          enter_paint?(%{spec | keyframes: Enum.map(rows, &Map.drop(&1, axes))}) ->
        axes

      true ->
        nil
    end
  end

  # A ghost is a visual ownership boundary. Only older renderers need a shape test.
  defp exit_card?(_, _, extensions, []) when (extensions &&& @subtree_exit_bit) != 0, do: true

  defp exit_card?(%{type: :el}, _, extensions, _) when (extensions &&& @subtree_exit_bit) != 0,
    do: true

  defp exit_card?(%{type: kind, attrs: a, children: kids, nearby: []}, host, extensions, axes)
       when kind in [:el, :row] and host in [:row, :column, :el] do
    hold? = (extensions &&& 33_554_432) != 0

    site? =
      kind == :el or
        ((extensions &&& @row_lifecycle_bit) != 0 and axes == [] and
           Enum.count_until(kids, 9) <= 8 and is_nil(a[:animate]) and is_nil(a[:animate_change]))

    site? and exit_box?(a) and abs(a[:move_x] || 0) <= 65_536 and abs(a[:move_y] || 0) <= 65_536 and
      (is_nil(a[:animate]) or ((extensions &&& 8192) != 0 and successor?(a.animate, extensions)) or
         (hold? and
            pixel_entrance?(
              Emerge.Engine.AttrValidation.normalize_animation!(a.animate),
              a,
              extensions
            ))) and
      (is_nil(a[:animate_change]) or
         ((extensions &&& 32768) != 0 and
            Enum.all?(
              Map.keys(a.animate_change),
              &(&1 in [:move_x, :move_y, :alpha] or &1 in axes or
                  (hold? and &1 in [:width, :height] and match?({:px, v} when v <= 65_536, a[&1])))
            ))) and
      if kind == :row and (extensions &&& @nested_row_exit_bit) != 0 do
        exit_members(kids, 15, :row) != :invalid
      else
        Enum.all?(kids, fn c ->
          c.type in [:text, :none] and c.nearby == [] and exit_box?(c.attrs) and
            is_nil(c.attrs[:animate_enter]) and is_nil(c.attrs[:animate]) and
            is_nil(c.attrs[:animate_change])
        end)
      end
  end

  defp exit_card?(_, _, _, _), do: false

  defp exit_members([], room, _parent), do: room

  defp exit_members([c | rest], room, parent)
       when room > 0 and c.type in [:text, :none, :el, :row, :paragraph] and
              (parent != :paragraph or c.type == :text) do
    a = c.attrs

    with true <-
           c.nearby == [] and exit_box?(Map.drop(a, @states)) and
             Enum.all?([:animate, :animate_change, :animate_enter, :animate_exit], &is_nil(a[&1])) and
             Enum.all?(@states, fn key ->
               style = Map.get(a, key, %{})

               exit_box?(style) and
                 Enum.all?([:font, :font_weight, :font_style, :font_size], &is_nil(style[&1]))
             end),
         n when is_integer(n) <- exit_members(c.children, room - 1, c.type) do
      exit_members(rest, n, parent)
    else
      _ -> :invalid
    end
  end

  defp exit_members(_, _, _), do: :invalid

  defp exit_box?(a),
    do:
      no_overrides?(a) and is_nil(a[:layout_scale]) and a[:scrollbar_x] != true and
        a[:scrollbar_y] != true and is_nil(a[:scroll_x]) and is_nil(a[:scroll_y]) and
        is_nil(a[:scroll_position_x]) and is_nil(a[:scroll_position_y]) and
        not file_background?(a)

  defp file_background?(a),
    do: match?({:image, _, _}, a[:background]) or match?({:image, _}, a[:background])

  # Resolve the transient before falling back to ordinary regular/change pools.
  # If it can't share the site, its plain width still participates in those pools.
  defp fill_enter_row?(%{type: :row, attrs: %{width: {:px, n}} = a, children: kids} = row, ext)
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
               ((ext &&& @fill_enter_change_bit) != 0 and match?({:px, _}, c[:width]) and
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

  defp fill_enter_row?(_, _), do: false

  defp fill_enter?(nil), do: false

  defp fill_enter?(value) do
    match?(
      %{keyframes: [%{width: {:px, n}} = a, %{width: :fill} = b], repeat: repeat}
      when n <= 65_536 and map_size(a) == 1 and map_size(b) == 1 and repeat in [:once, 1],
      Emerge.Engine.AttrValidation.normalize_animation!(:animate_enter, value)
    )
  end

  # Preserve an older NIF's working paint/change pair in preference to
  # capturing an entrance it cannot hand off. Pre-pair NIFs can instead
  # retain the older enter-to-regular handoff.
  defp change_entrance?(%{attrs: a} = el, %{keyframes: [first | _]} = enter, ext, families) do
    captured = Enum.filter([:width, :height], &Map.has_key?(first, &1))

    fade? = Map.has_key?(a.animate_change, :alpha)
    translates? = Enum.any?([:move_x, :move_y], &Map.has_key?(a.animate_change, &1))

    paint? =
      Enum.any?([:rotate, :scale], &Map.has_key?(a.animate_change, &1)) or
        (captured == [] and fade? and not translates?)

    family =
      case captured do
        _ when paint? -> @paint_handoff_family
        _ when translates? -> @translation_handoff_family
        [:width] when fade? -> @opacity_handoff_family
        [_ | _] when fade? -> @box_opacity_handoff_family
        [:width] -> @width_handoff_family
        [:height] -> @height_handoff_family
        [:width, :height] -> @box_handoff_family
        [] -> 0
      end

    eligible? =
      Enum.all?(a.animate_change, fn
        {f, _} when f in [:alpha, :move_x, :move_y, :rotate, :scale] ->
          (captured != [] or translates? or paint?) and Map.has_key?(first, f) and is_number(a[f])

        {axis, _} ->
          axis in captured and match?({:px, goal} when goal <= @max_change_width, a[axis])
      end)

    captured_run? =
      if captured == [],
        do: (translates? or paint?) and entrance?(enter, ext, families),
        else: pixel_entrance?(enter, a, ext, families)

    cond do
      !eligible? || (paint? and (families &&& @paint_handoff_family) == 0) ||
        (translates? and (families &&& @translation_handoff_family) == 0) ||
        a[:animate_exit] || a[:layout_scale] ->
        false

      is_nil(a[:animate]) ->
        viewport_cell?(el) and
          ((not translates? and not fade? and captured == [:width] and
              (ext &&& 8_589_934_592) != 0) or
             ((families &&& family) != 0 and captured_run?))

      true ->
        successor?(a.animate, ext, families) and captured_run? and
          ((families &&& family) != 0 or not paired_paint?(a, a.animate_change, ext, families))
    end
  end

  defp enter_styles?(attrs, %{keyframes: [first | _]}, ext, families, kind) do
    regular =
      if attrs[:animate],
        do: hd(Emerge.Engine.AttrValidation.normalize_animation!(attrs.animate).keyframes),
        else: %{}

    owned = Map.merge(first, regular) |> Map.merge(attrs[:animate_change] || %{})

    transforms? =
      (is_nil(attrs[:layout_rotate]) or not Map.has_key?(first, :rotate)) and
        (is_nil(attrs[:layout_scale]) or not Map.has_key?(first, :scale))

    transforms? and
      (no_overrides?(attrs) or
         (((kind == :el and (families &&& @paint_handoff_family) != 0) or
             (kind in @containers and (families &&& @lifecycle_family) != 0)) and
            is_nil(attrs[:animate_exit]) and
            size_styles?(attrs, ext, true, true) and
            Enum.all?(@states, fn key ->
              Enum.all?(Map.get(attrs, key, %{}), fn {f, _} -> not Map.has_key?(owned, f) end)
            end)))
  end

  defp enter_successor?(attrs, extensions, families) do
    successor?(attrs[:animate], extensions, families) or
      ((extensions &&& 131_072) != 0 and
         pixel_entrance?(
           Emerge.Engine.AttrValidation.normalize_animation!(attrs.animate),
           attrs,
           extensions,
           families
         ))
  end

  defp successor?(val, extensions, families \\ 0)
  defp successor?(nil, _, _), do: true

  defp successor?(val, extensions, families) do
    (extensions &&& 128) != 0 and
      entrance?(Emerge.Engine.AttrValidation.normalize_animation!(val), extensions, families)
  end

  defp pixel_entrance?(%{keyframes: [first | _] = rows} = spec, attrs, extensions, families \\ 0) do
    axes = Enum.filter([:width, :height], &Map.has_key?(first, &1))

    (extensions &&& 65536) != 0 and axes != [] and
      (is_nil(attrs[:animate_exit]) or
         ((extensions &&& 33_554_432) != 0 and
            Enum.all?(axes, &match?({:px, v} when v <= 65_536, attrs[&1])))) and
      is_nil(attrs[:layout_rotate]) and attrs[:scrollbar_x] != true and
      attrs[:scrollbar_y] != true and Enum.all?(axes, &match?({:px, _}, attrs[&1])) and
      Enum.all?(rows, fn row -> Enum.all?(axes, &match?({:px, v} when v <= 65_536, row[&1])) end) and
      entrance?(%{spec | keyframes: Enum.map(rows, &Map.drop(&1, axes))}, extensions, families)
  end

  defp entrance?(spec, extensions, families) do
    transforms? = (families &&& @paint_handoff_family) != 0
    paint? = &enter_paint?(&1, transforms?)
    paint?.(spec) or solid_policy?(spec, extensions, paint?)
  end

  defp enter_paint?(%{keyframes: rows}, transforms? \\ false) do
    Enum.all?(rows, fn row ->
      Enum.all?(row, fn
        {:alpha, _} -> true
        {axis, v} when axis in [:move_x, :move_y] -> abs(v) <= 65_536
        {:rotate, _} -> transforms?
        {:scale, v} -> transforms? and abs(v) <= 65_536
        _ -> false
      end)
    end)
  end

  defp regular_scope do
    cond do
      Native.regular_materials?() -> :materials
      Native.regular_pixel_sizes?() -> :pixels
      Native.regular_transforms?() -> :transforms
      Native.regular_turns?() -> :turns
      true -> :none
    end
  end

  # Direct row lookup needs a common stride up to (but not including) the
  # last row. The terminal color may therefore use a different wire format.
  defp solid_policy?(%{keyframes: [first | _] = rows} = spec, extensions, supported?, extra \\ []) do
    keys = Enum.filter([:background, :font_color] ++ extra, &Map.has_key?(first, &1))

    if (extensions &&& 64) != 0 and keys != [] do
      widths =
        Enum.map(rows, fn row ->
          Enum.reduce_while(keys, 0, fn key, n ->
            case row[key] do
              {:color_rgb, _} -> {:cont, n + 4}
              {:color_rgba, _} -> {:cont, n + 5}
              name when is_atom(name) -> {:cont, n + 3 + byte_size(Atom.to_string(name))}
              _ -> {:halt, :unsupported}
            end
          end)
        end)

      :unsupported not in widths and
        (length(Enum.uniq(Enum.drop(widths, -1))) == 1 or
           ((extensions &&& 1 <<< 43) != 0 and length(rows) <= 32)) and
        supported?.(%{spec | keyframes: Enum.map(rows, &Map.drop(&1, keys))})
    else
      false
    end
  end

  defp scaled_regular?(
         %{type: :el, attrs: attrs} = element,
         %{keyframes: [first | _] = rows} = spec,
         extensions,
         site,
         families
       ) do
    Map.has_key?(first, :layout_scale) and (extensions &&& 4096) != 0 and
      not Map.has_key?(first, :scale) and is_nil(attrs[:scale]) and
      not Enum.any?(
        [:background, :border_color, :font_color],
        &match?({:color_gradient, _, _}, first[&1])
      ) and
      ((families &&& @sampled_layout_family) != 0 or
         legacy_scale_site?(element, first, rows, extensions, site, families)) and
      Enum.all?(rows, &(&1.layout_scale >= 1 / 65536 and &1.layout_scale <= 65536)) and
      extended_regular?(
        :el,
        attrs,
        %{spec | keyframes: Enum.map(rows, &Map.delete(&1, :layout_scale))},
        extensions,
        0
      )
  end

  defp scaled_regular?(_, _, _, _, _), do: false

  # Only older libraries magnify a previous local layout. Never inspect a
  # descendant or an inherited metric to admit a current-renderer scale.
  defp legacy_scale_site?(
         %{nearby: [], children: children, attrs: attrs},
         first,
         rows,
         extensions,
         {host, incoming},
         families
       ) do
    host not in [:text_column, :paragraph] and
      not match?({:image, _, _}, attrs[:background]) and
      not match?({:image, _}, attrs[:background]) and
      not Enum.any?(
        [
          :scrollbar_x,
          :scrollbar_y,
          :scroll_x,
          :scroll_y,
          :scroll_position_x,
          :scroll_position_y
        ],
        &attrs[&1]
      ) and
      (Enum.all?(children, fn c ->
         c.type == :none and c.nearby == [] and Map.drop(c.attrs, [:__attrs_hash]) == %{}
       end) or
         ((families &&& @fixed_box_family) == 0 and (extensions &&& @scale_card_bit) != 0 and
            {host, incoming} == {:wrapped_row, @wrap_line} and
            scale_card?(attrs, children, first, rows)))
  end

  defp legacy_scale_site?(_, _, _, _, _, _), do: false

  defp sampled_transform?(%{attrs: a}, %{keyframes: [first | _] = rows}, extensions) do
    Map.keys(first) -- [:layout_scale, :layout_rotate] == [] and size_styles?(a, extensions) and
      (not Map.has_key?(first, :layout_rotate) or
         (match?({:px, _}, a[:width]) and match?({:px, _}, a[:height]) and is_nil(a[:rotate]))) and
      (not Map.has_key?(first, :layout_scale) or
         (is_nil(a[:scale]) and
            Enum.all?(rows, &(&1.layout_scale >= 1 / 65536 and &1.layout_scale <= 65536))))
  end

  defp box_transform?(
         %{type: k, attrs: a} = e,
         %{keyframes: [first | _] = rows},
         block_edge?,
         inherited
       )
       when k in @block_boxes do
    match?({:px, _}, a[:width]) and match?({:px, _}, a[:height]) and
      Map.keys(first) -- [:layout_scale, :layout_rotate] == [] and no_overrides?(a) and
      is_nil(a[:animate_enter]) and is_nil(a[:animate_change]) and
      (not Map.has_key?(first, :layout_scale) or
         (block_edge? and not file_background?(a) and is_nil(a[:rotate]) and
            is_nil(a[:scale]) and
            not exit_size?(a) and
            Enum.all?(rows, &(&1.layout_scale >= 0.25 and &1.layout_scale <= 4)) and
            local_inputs?(
              e,
              inherited,
              0
            )))
  end

  defp box_transform?(_, _, _, _), do: false

  defp exit_size?(%{animate_exit: val}) do
    %{keyframes: [first | _]} =
      Emerge.Engine.AttrValidation.normalize_animation!(:animate_exit, val)

    Map.has_key?(first, :width) or Map.has_key?(first, :height)
  end

  defp exit_size?(_), do: false

  # Carry only possible device-space sources. Shadow a source on a new local
  # declaration (including zero spacing). No per-node sidecar or ancestor walk.
  defp metric_inputs(a, inherited)
       when not is_map_key(a, :font_size) and not is_map_key(a, :font_letter_spacing) and
              not is_map_key(a, :font_word_spacing) and not is_map_key(a, :animate) and
              not is_map_key(a, :mouse_over) and not is_map_key(a, :mouse_down) and
              not is_map_key(a, :focused),
       do: inherited

  defp metric_inputs(a, inherited) do
    Enum.reduce(@metric_inputs, inherited, fn {key, bit}, inputs ->
      supplies? = fn style ->
        not is_nil(style[key]) and (key == :font_size or style[key] != 0)
      end

      cond do
        supplies?.(a) or Enum.any?(@states, &supplies?.(a[&1] || %{})) ->
          inputs ||| bit

        key in @spacing and a[:animate] != nil and animated_metric?(a.animate, key) ->
          inputs ||| bit

        Map.has_key?(a, key) ->
          inputs &&& bnot(bit)

        true ->
          inputs
      end
    end)
  end

  defp animated_metric?(%{keyframes: [first | _]}, key), do: not is_nil(first[key])

  defp tiled?(%{background: {:image, _, fit}}), do: fit in [:repeat, :repeat_x, :repeat_y]
  defp tiled?(_), do: false

  defp local_inputs?(_, _, depth) when depth > 512, do: false

  defp local_inputs?(%{type: kind, nearby: [], attrs: a, children: kids}, external, depth) do
    external =
      if external == 0,
        do: 0,
        else:
          Enum.reduce(@metric_inputs, external, fn {key, bit}, m ->
            if Map.has_key?(a, key), do: m &&& bnot(bit), else: m
          end)

    (depth == 0 or
       Enum.all?([:animate, :animate_change, :animate_enter, :animate_exit], &is_nil(a[&1]))) and
      kind not in [:paragraph, :multiline, :text_input] and (external == 0 or kind != :text) and
      (kind != :image or (match?({:px, _}, a[:width]) and match?({:px, _}, a[:height]))) and
      Enum.all?(@states, fn k ->
        style = Map.get(a, k, %{})

        not tiled?(style) and
          Enum.all?([:font_size, :font, :font_weight, :font_style], &is_nil(style[&1]))
      end) and not tiled?(a) and
      not Enum.any?(
        [
          :scrollbar_x,
          :scrollbar_y,
          :scroll_x,
          :scroll_y,
          :scroll_position_x,
          :scroll_position_y
        ],
        &a[&1]
      ) and
      Enum.all?(kids, &local_inputs?(&1, external, depth + 1))
  end

  defp local_inputs?(_, _, _), do: false

  defp scale_card?(attrs, [%{type: :column, children: labels} = col], first, rows) do
    match?({:px, _}, attrs[:width]) and match?({:px, _}, attrs[:height]) and
      Enum.sort(Map.keys(first)) == [:layout_rotate, :layout_scale] and no_overrides?(attrs) and
      Enum.all?([:animate_enter, :animate_exit, :animate_change], &is_nil(attrs[&1])) and
      Enum.all?(rows, &(&1.layout_scale >= 0.25 and &1.layout_scale <= 4)) and label_box?(col) and
      labels != [] and Enum.count_until(labels, 9) <= 8 and
      Enum.all?(labels, fn
        %{type: :el, children: [%{type: :text} = text]} = label ->
          not is_nil(label.attrs[:font_size]) and label_box?(label) and label_box?(text)

        _ ->
          false
      end)
  end

  defp scale_card?(_, _, _, _), do: false

  defp label_box?(%{attrs: a, nearby: []}),
    do:
      exit_box?(a) and
        Enum.all?([:animate, :animate_change, :animate_enter, :animate_exit], &is_nil(a[&1]))

  defp label_box?(_), do: false

  # Eligible tracks may compose disjoint interaction paint.
  @box_keys [:padding, :spacing, :spacing_xy, :border_width, :border_radius]
  @inks [:background, :border_color, :font_color, :svg_color]
  defp compound_table?(%{keyframes: [first | _] = rows}) do
    map_size(first) >= 2 and
      (Map.has_key?(first, :box_shadow) or Map.has_key?(first, :svg_color) or
         Enum.any?(rows, fn row -> Enum.any?(@inks, &match?({:color_gradient, _, _}, row[&1])) end))
  end

  defp compound_material?(kind, attrs, %{keyframes: [first | _] = rows} = spec, extensions) do
    compound_table?(spec) and (kind in @containers or kind == :image) and
      (not Map.has_key?(first, :svg_color) or (kind == :image and attrs[:svg_expected] == true)) and
      size_styles?(attrs, extensions, true, true) and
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

  defp extended_regular?(kind, attrs, %{keyframes: [first | _]} = spec, extensions, families) do
    gaps = if (extensions &&& 256) != 0, do: [:font_letter_spacing, :font_word_spacing], else: []
    metrics = [:padding, :spacing, :spacing_xy] ++ gaps
    fields = Map.keys(first)

    cond do
      (families &&& @material_box_family) != 0 and compound_table?(spec) ->
        compound_material?(kind, attrs, spec, extensions)

      kind != :el and kind in @containers and (families &&& @lifecycle_family) != 0 and
          entrance?(spec, extensions, families) ->
        no_overrides?(attrs) or
          (is_nil(attrs[:animate_exit]) and size_styles?(attrs, extensions, true, true) and
             Enum.all?(@states, fn key ->
               Enum.all?(Map.get(attrs, key, %{}), fn {f, _} -> not Map.has_key?(first, f) end)
             end))

      (extensions &&& 4) == 0 or
          not size_styles?(
            attrs,
            extensions,
            (families &&& @style_alpha_family) != 0 and kind == :el and
              is_nil(attrs[:animate_exit]) and
                fields -- [:background, :font_color, :move_x, :move_y, :rotate, :scale] == [],
            (families &&& @paint_handoff_family) != 0 and kind == :el and
              is_nil(attrs[:animate_exit]) and :border_color not in fields
          ) ->
        false

      (families &&& @typography_family) != 0 and fields -- [:font_size | gaps] == [] and
          kind in (@containers ++ [:text, :text_input, :multiline]) ->
        true

      (extensions &&& 1 <<< 42) != 0 and kind == :el and
        match?({:image, _, _}, first[:background]) and
          fields -- [:background, :move_x, :move_y, :alpha] == [] ->
        no_overrides?(attrs) and is_nil(attrs[:animate_exit]) and
          Enum.all?(spec.keyframes, &(&1.background == first.background))

      (extensions &&& 1 <<< 41) != 0 and kind == :el and fields == [:box_shadow] and
        length(spec.keyframes) <= 32 and length(first.box_shadow) <= 8 ->
        no_overrides?(attrs) and
          Enum.all?(spec.keyframes, fn row ->
            Enum.all?(row.box_shadow, fn shadow ->
              inline_solid?(shadow.color) or inline_gradient?(shadow.color)
            end)
          end)

      (extensions &&& 1 <<< 39) != 0 and
        fields in [[:background], [:font_color], [:border_color], [:svg_color]] and
        length(spec.keyframes) <= 32 and
          gradient_table?(spec.keyframes, hd(fields), extensions) ->
        no_overrides?(attrs) and
          if fields == [:svg_color],
            do: kind == :image and attrs[:svg_expected] == true,
            else: kind == :el

      kind == :el and (extensions &&& 1024) != 0 and
        fields in [[:background], [:font_color], [:border_color]] and
          match?({:color_gradient, _, _}, first[hd(fields)]) ->
        no_overrides?(attrs) and uniform_colors?(spec.keyframes, hd(fields))

      kind == :el ->
        mode =
          cond do
            (extensions &&& 32) != 0 -> :port
            (extensions &&& 8) != 0 -> :box
            true -> :pixels
          end

        borders? = (extensions &&& 512) != 0
        direct = if borders?, do: [:border_radius, :border_width | gaps], else: gaps

        spec =
          if Enum.any?(fields, &(&1 in direct)),
            do: %{spec | keyframes: Enum.map(spec.keyframes, &Map.drop(&1, direct))},
            else: spec

        plain = Map.drop(attrs, @states)

        regular?(:el, plain, spec, mode) or
          solid_policy?(
            spec,
            extensions,
            &regular?(:el, plain, &1, mode),
            if(borders?, do: [:border_color], else: [])
          )

      kind in [:text, :paragraph, :text_column] ->
        fields -- gaps == []

      kind in [:row, :column, :wrapped_row, :wrapped_column] ->
        (extensions &&& 8) != 0 and fields -- metrics == []

      true ->
        false
    end
  end

  defp regular?(kind, attrs, %{keyframes: [first | _] = rows}, :materials) do
    case {kind, Map.keys(first)} do
      {:image, [:svg_color]} ->
        attrs[:svg_expected] == true and no_overrides?(attrs) and
          uniform_colors?(rows, :svg_color)

      {:el, [:box_shadow]} ->
        no_overrides?(attrs) and uniform_colors?(rows, :box_shadow)

      _ ->
        regular?(kind, attrs, %{keyframes: rows}, :pixels)
    end
  end

  # Normalization already requires identical key sets across keyframes.
  defp regular?(:el, attrs, %{keyframes: [first | _] = rows}, scope) do
    fields = Map.keys(first)
    sizes = Enum.filter(fields, &(&1 in [:width, :height]))
    fixed? = fn axis -> axis in sizes or match?({:px, _}, Map.get(attrs, axis)) end

    supported? =
      case scope do
        :turns ->
          fixed?.(:width) and fixed?.(:height) and fields in [[:rotate], [:layout_rotate]]

        mode when mode in [:transforms, :pixels, :box, :port] ->
          (not Map.has_key?(first, :layout_rotate) or (fixed?.(:width) and fixed?.(:height))) and
            Enum.all?(
              fields --
                (sizes ++
                   if(mode in [:box, :port], do: [:padding, :spacing, :spacing_xy], else: [])),
              &(&1 in [:move_x, :move_y, :rotate, :layout_rotate, :scale, :alpha])
            ) and
            pixel_rows?(sizes, mode, attrs, rows)
      end

    supported? and no_overrides?(attrs)
  end

  defp regular?(_, _, _, _), do: false

  # The native sampler addresses equal-size rows directly. Do not retain a
  # partial track when the wire format or stop count changes between rows.
  defp gradient_table?(rows, key, ext) do
    lifted =
      (ext &&& 1 <<< 40) != 0 and
        (key == :svg_color or Enum.any?(rows, &match?({:color_gradient, _, _}, &1[key])))

    Enum.all?(rows, fn row ->
      inline_gradient?(row[key]) or (lifted and inline_solid?(row[key]))
    end)
  end

  defp inline_gradient?({:color_gradient, stops, _}) when length(stops) in 2..256,
    do: Enum.all?(stops, &inline_solid?/1)

  defp inline_gradient?(_), do: false
  defp inline_solid?({tag, _}) when tag in [:color_rgba, :color_rgb], do: true
  defp inline_solid?(name), do: name in @gradient_names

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

  defp size_styles?(attrs, extensions, allow_alpha \\ false, allow_border \\ false) do
    if (extensions &&& 4) == 0 do
      no_overrides?(attrs)
    else
      Enum.all?(@states, fn key ->
        Enum.all?(Map.get(attrs, key, %{}), fn {field, color} ->
          (field == :alpha and allow_alpha and is_number(color) and color >= 0 and color <= 1) or
            ((field in [:background, :font_color] or (field == :border_color and allow_border)) and
               (is_atom(color) or match?({kind, _} when kind in [:color_rgb, :color_rgba], color)))
        end)
      end)
    end
  end

  defp no_overrides?(attrs), do: Enum.all?(@states, fn key -> Map.get(attrs, key, %{}) == %{} end)

  defp pixel_rows?([], _, _, _), do: true

  defp pixel_rows?(axes, mode, attrs, rows) when mode in [:pixels, :box, :port] do
    (mode == :port or (attrs[:scrollbar_x] != true and attrs[:scrollbar_y] != true)) and
      Enum.all?(rows, fn row -> Enum.all?(axes, &match?({:px, _}, row[&1])) end)
  end

  defp pixel_rows?(_, _, _, _), do: false

  defp project_paint(style, legacy_fonts?, legacy_spacing?) do
    Enum.reduce(style, {style, 0}, fn
      {key, _}, {attrs, mask} when key in @spacing and legacy_spacing? ->
        {Map.delete(attrs, key), mask ||| Map.fetch!(@bits, key)}

      {:font, f}, {attrs, mask} when legacy_fonts? and f not in @bundled ->
        {Map.put(attrs, :font, fallback_font!(f)), mask ||| @bits.custom_font}

      _, state ->
        state
    end)
  end

  defp fallback_font!(f) do
    name = if is_atom(f) and not is_nil(f), do: Atom.to_string(f), else: f

    unless is_binary(name) and byte_size(name) in 1..65_535 and String.valid?(name),
      do: raise(ArgumentError, "invalid font family")

    :default
  end

  defp owner(:slider), do: "Input.slider/2"
  defp owner(:text_input), do: "Input.text/2"
  defp owner(:multiline), do: "Input.multiline/2"
  defp owner(k), do: Atom.to_string(k)

  # Validate even what doesn't get mounted. Strip only the kind's validated
  # intrinsic payload; common box/paint fields still go through the native codec.
  defp validate_hidden!(e, tag, attrs) do
    {tag, attrs} =
      case e do
        %{type: :video, attrs: %{video_target: target, image_fit: fit}}
        when is_binary(target) and fit in [:contain, :cover] ->
          unless byte_size(target) in 1..65_535 and String.valid?(target),
            do: raise(ArgumentError, "invalid video target")

          case Map.fetch(attrs, :image_size) do
            :error ->
              :ok

            {:ok, {w, h}}
            when is_number(w) and is_number(h) and w >= 0 and h >= 0 and w <= 3.4028234e38 and
                   h <= 3.4028234e38 ->
              :ok

            _ ->
              raise ArgumentError, "invalid video size hint"
          end

          {Patch.kind_tag!(:none), Map.drop(attrs, [:video_target, :image_fit, :image_size])}

        %{type: k} when k in @kinds ->
          raise ArgumentError, "invalid #{k} declaration"

        _ ->
          {tag, attrs}
      end

    attrs =
      Enum.reduce([:scroll_position_x, :scroll_position_y], attrs, fn axis, attrs ->
        case Map.fetch(attrs, axis) do
          {:ok, v} when not is_float(v) ->
            key = Emerge.UI.Scroll.validate_position!(v)
            Map.put(attrs, axis, %ScrollTarget{key: key, id: 0, declaration: 1})

          _ ->
            attrs
        end
      end)

    case Native.validate_skipped_attributes(tag, AttrCodec.encode_attrs(attrs)) do
      {:ok, true} -> :ok
      {:error, why} -> raise ArgumentError, "invalid skipped subtree: #{why}"
    end
  end
end
