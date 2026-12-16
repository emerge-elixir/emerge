defmodule Emerge.Engine.AttrValidation do
  @moduledoc false

  alias Emerge.Engine.AttrSchema

  @decorative_state_key_set AttrSchema.decorative_state_key_set()
  @state_style_key_set AttrSchema.state_style_key_set()
  @animatable_key_set AttrSchema.animatable_key_set()

  def normalize_state_style!(style_key, attrs) when is_list(attrs) do
    Enum.reduce(attrs, %{}, fn attr, acc ->
      case normalize_state_style_attr!(style_key, attr) do
        :skip -> acc
        {key, value} -> put_decorative_attr(acc, key, value)
      end
    end)
  end

  def normalize_state_style!(style_key, attrs) when is_map(attrs) do
    Enum.reduce(attrs, %{}, fn {key, value}, acc ->
      case normalize_state_style_attr!(style_key, {key, value}) do
        :skip -> acc
        {key, value} -> put_decorative_attr(acc, key, value)
      end
    end)
  end

  def normalize_state_style!(style_key, other) do
    raise ArgumentError,
          "#{style_key} must be a list/map of decorative attributes, got: #{inspect(other)}"
  end

  def drop_spacing_alias(attrs, :spacing), do: Map.delete(attrs, :spacing_xy)
  def drop_spacing_alias(attrs, :spacing_xy), do: Map.delete(attrs, :spacing)
  def drop_spacing_alias(attrs, _key), do: attrs

  def normalize_animation!(spec), do: normalize_animation!(:animate, spec)

  def normalize_animation!(owner, %{} = spec)
      when owner in [:animate, :animate_enter, :animate_exit] do
    owner_name = Atom.to_string(owner)
    keyframes = Map.get(spec, :keyframes)
    duration = Map.get(spec, :duration)
    curve = Map.get(spec, :curve)
    repeat = Map.get(spec, :repeat, :once)

    validate_animation_duration!(owner_name, duration)
    validate_animation_curve!(owner_name, curve)
    validate_animation_repeat!(owner_name, repeat)

    normalized_keyframes = normalize_animation_keyframes!(owner_name, keyframes)

    %{
      keyframes: normalized_keyframes,
      duration: duration,
      curve: curve,
      repeat: repeat
    }
  end

  def normalize_animation!(owner, other)
      when owner in [:animate, :animate_enter, :animate_exit] do
    owner_name = Atom.to_string(owner)

    raise ArgumentError,
          "#{owner_name} expects a map with :keyframes, :duration, :curve, and optional :repeat, got: #{inspect(other)}"
  end

  def normalize_change!(attrs, duration, curve) when is_list(attrs) do
    validate_animation_duration!("change", duration)
    validate_animation_curve!("change", curve)
    policy = %{duration: duration, curve: curve}

    Enum.map(attrs, fn attr ->
      case normalize_animation_attr!("change", attr) do
        {key, value} -> {key, value, policy}
        _ -> raise ArgumentError, "change expects non-nil animatable attributes"
      end
    end)
  end

  def normalize_change!(attrs, _duration, _curve) do
    raise ArgumentError, "change expects a list of animatable attributes, got: #{inspect(attrs)}"
  end

  def normalize_change_policies!(policies) when is_map(policies) do
    Map.new(policies, fn {key, policy} ->
      unless MapSet.member?(@animatable_key_set, key),
        do: raise(ArgumentError, "invalid change field: #{inspect(key)}")

      unless is_map(policy) and map_size(policy) == 2 and Map.has_key?(policy, :duration) and
               Map.has_key?(policy, :curve),
             do: raise(ArgumentError, "change policy expects :duration and :curve")

      %{duration: duration, curve: curve} = policy
      validate_animation_duration!("change", duration)
      validate_animation_curve!("change", curve)
      {key, %{duration: duration, curve: curve}}
    end)
  end

  def normalize_change_policies!(_), do: raise(ArgumentError, "change policies must be a map")

  def validate_change_attrs!(attrs) do
    policies = normalize_change_policies!(Map.get(attrs, :animate_change, %{}))

    if map_size(policies) > 0 do
      regular_fields =
        case Map.get(attrs, :animate) do
          nil ->
            []

          spec ->
            normalize_animation!(:animate, spec).keyframes
            |> Enum.flat_map(&Map.keys/1)
            |> Enum.uniq()
        end

      _owned_fields =
        Enum.reduce(policies, [], fn {field, _}, seen ->
          unless Map.has_key?(attrs, field) and
                   normalize_animation_attr!("change", {field, attrs[field]}) != :skip,
                 do:
                   raise(
                     ArgumentError,
                     "change policy requires a non-nil target for #{inspect(field)}"
                   )

          if Enum.any?(seen, &animation_fields_conflict?(&1, field)),
            do:
              raise(
                ArgumentError,
                "change policies cannot own the same field or transform aliases"
              )

          if Enum.any?(regular_fields, &animation_fields_conflict?(&1, field)),
            do: raise(ArgumentError, "animate and change cannot own the same field")

          [field | seen]
        end)
    end

    attrs
  end

  defp animation_fields_conflict?(a, b) do
    a == b or (a in [:spacing, :spacing_xy] and b in [:spacing, :spacing_xy]) or
      (a in [:scale, :layout_scale] and b in [:scale, :layout_scale]) or
      (a in [:rotate, :layout_rotate] and b in [:rotate, :layout_rotate])
  end

  def validate_change_update!(before, after_attrs) do
    Enum.each(Map.get(after_attrs, :animate_change, %{}), fn {key, _policy} ->
      with {:ok, a} <- Map.fetch(before, key), {:ok, b} <- Map.fetch(after_attrs, key) do
        validate_animation_compatibility!("change", key, a, b, 2)
      end
    end)

    :ok
  end

  def normalize_decorative_value!(attrs_owner, :background, value) do
    validate_background!(attrs_owner, value)
    value
  end

  def normalize_decorative_value!(attrs_owner, :border_radius, value) do
    validate_radius!(attrs_owner, :border_radius, value)
    value
  end

  def normalize_decorative_value!(attrs_owner, :border_width, value) do
    validate_border_width!(attrs_owner, value)
    value
  end

  def normalize_decorative_value!(attrs_owner, :border_style, value) do
    validate_border_style!(attrs_owner, value)
    value
  end

  def normalize_decorative_value!(attrs_owner, key, value)
      when key in [:border_color, :font_color, :svg_color] do
    validate_color_attr!(attrs_owner, key, value)
    value
  end

  def normalize_decorative_value!(attrs_owner, :font, value) do
    validate_font_attr!(attrs_owner, value)
    value
  end

  def normalize_decorative_value!(attrs_owner, key, value)
      when key in [:font_weight, :font_style] do
    validate_atom_attr!(attrs_owner, key, value)
    value
  end

  def normalize_decorative_value!(attrs_owner, key, value)
      when key in [
             :font_size,
             :move_x,
             :move_y,
             :rotate,
             :scale,
             :alpha,
             :font_letter_spacing,
             :font_word_spacing
           ] do
    validate_number_attr!(attrs_owner, key, value)
    value
  end

  def normalize_decorative_value!(attrs_owner, key, value)
      when key in [:font_underline, :font_strike] do
    validate_boolean_attr!(attrs_owner, key, value)
    value
  end

  def normalize_decorative_value!(attrs_owner, :text_align, value) do
    validate_text_align!(attrs_owner, value)
    value
  end

  def normalize_decorative_value!(attrs_owner, :box_shadow, value) do
    normalize_box_shadow!(attrs_owner, value)
  end

  defp normalize_state_style_attr!(_style_key, nil), do: :skip

  defp normalize_state_style_attr!(style_key, {key, value}) when is_atom(key) do
    cond do
      MapSet.member?(@state_style_key_set, key) ->
        raise ArgumentError, "#{style_key} does not support nested #{key}"

      MapSet.member?(@decorative_state_key_set, key) ->
        skip_nil_or(value, fn -> {key, normalize_decorative_value!(style_key, key, value)} end)

      true ->
        raise ArgumentError,
              "#{style_key} only supports decorative attributes; got #{inspect(key)}. Allowed: #{AttrSchema.decorative_state_keys_message()}"
    end
  end

  defp normalize_state_style_attr!(style_key, other) do
    raise ArgumentError,
          "#{style_key}/1 expects decorative attributes as {key, value} tuples, got: #{inspect(other)}"
  end

  defp normalize_animation_keyframes!(owner_name, keyframes) when is_list(keyframes) do
    normalized =
      keyframes
      |> Enum.with_index(1)
      |> Enum.map(fn {keyframe, index} ->
        case normalize_animation_keyframe!(owner_name, keyframe, index) do
          %{box_shadow: reversed} = row -> %{row | box_shadow: Enum.reverse(reversed)}
          row -> row
        end
      end)
      |> normalize_spacing_track()
      |> normalize_exit_quad(owner_name, :border_radius)
      |> normalize_exit_quad(owner_name, :border_width)

    if length(normalized) < 2 do
      raise ArgumentError, "#{owner_name} expects at least 2 keyframes"
    end

    [first | rest] = normalized
    first_keys = first |> Map.keys() |> MapSet.new()

    # Compare files across intervening solid or gradient keys.
    reference =
      if owner_name == "animate_exit" and Map.has_key?(first, :background) do
        material = Enum.find(normalized, first, &match?({:image, _, _}, &1[:background]))
        %{first | background: material.background}
      else
        first
      end

    if MapSet.size(first_keys) == 0 do
      raise ArgumentError, "#{owner_name} keyframes must not be empty"
    end

    Enum.with_index(rest, 2)
    |> Enum.each(fn {keyframe, index} ->
      key_set = keyframe |> Map.keys() |> MapSet.new()

      if key_set != first_keys do
        raise ArgumentError,
              "#{owner_name} keyframe #{index} must use the same attribute set as keyframe 1"
      end

      Enum.each(reference, fn {key, first_value} ->
        validate_animation_compatibility!(
          owner_name,
          key,
          first_value,
          Map.fetch!(keyframe, key),
          index
        )
      end)
    end)

    _gradient_counts =
      normalized
      |> Enum.with_index(1)
      |> Enum.reduce(%{}, fn {attrs, index}, counts ->
        attrs =
          if owner_name == "animate_exit",
            do:
              Map.drop(attrs, [:background, :border_color, :font_color, :svg_color, :box_shadow]),
            else: attrs

        attrs
        |> Enum.flat_map(&gradient_stop_counts/1)
        |> Enum.reduce(counts, fn {slot, count}, counts ->
          case Map.fetch(counts, slot) do
            {:ok, previous} when previous != count ->
              raise ArgumentError,
                    "#{owner_name} keyframe #{index} must keep #{inspect(slot)} gradient stop counts compatible"

            _ ->
              Map.put(counts, slot, count)
          end
        end)
      end)

    normalized
  end

  defp normalize_animation_keyframes!(owner_name, other) do
    raise ArgumentError,
          "#{owner_name} expects :keyframes to be a list of keyframe attr lists/maps, got: #{inspect(other)}"
  end

  # Keep uniform tables unchanged. When the winning gap changes form, use
  # one pair per row so key validation and native sampling see a single field.
  defp normalize_spacing_track([first | rest] = rows)
       when is_map_key(first, :spacing) or is_map_key(first, :spacing_xy) do
    other = if Map.has_key?(first, :spacing), do: :spacing_xy, else: :spacing

    if Enum.any?(rest, &Map.has_key?(&1, other)) do
      Enum.map(rows, fn
        %{spacing: gap} = row -> row |> Map.delete(:spacing) |> Map.put(:spacing_xy, {gap, gap})
        row -> row
      end)
    else
      rows
    end
  end

  defp normalize_spacing_track(rows), do: rows

  # Keep uniform tables compact. Mixed exit keys need four independent
  # operands and a constant-width field even for long tables.
  defp normalize_exit_quad([first | rest] = rows, "animate_exit", key)
       when is_map_key(first, key) do
    uniform = is_number(first[key])

    if Enum.any?(rest, &(is_number(&1[key]) != uniform)) do
      Enum.map(rows, fn
        %{^key => r} = row when is_number(r) -> %{row | key => {r, r, r, r}}
        row -> row
      end)
    else
      rows
    end
  end

  defp normalize_exit_quad(rows, _owner, _key), do: rows

  defp gradient_stop_counts({key, {:color_gradient, colors, _}}), do: [{key, length(colors)}]

  defp gradient_stop_counts({:box_shadow, shadows}) do
    shadows
    |> Enum.with_index()
    |> Enum.flat_map(fn {shadow, index} ->
      gradient_stop_counts({{:box_shadow, index}, shadow.color})
    end)
  end

  defp gradient_stop_counts(_), do: []

  defp normalize_animation_keyframe!(owner_name, attrs, index) when is_list(attrs) do
    Enum.reduce(attrs, %{}, fn attr, acc ->
      case normalize_animation_attr!("#{owner_name} keyframe #{index}", attr) do
        :skip -> acc
        {key, value} -> put_animation_attr(acc, key, value)
      end
    end)
  end

  defp normalize_animation_keyframe!(owner_name, attrs, index) when is_map(attrs) do
    if not is_nil(attrs[:spacing]) and not is_nil(attrs[:spacing_xy]) do
      raise ArgumentError,
            "#{owner_name} keyframe #{index} map cannot set both :spacing and :spacing_xy; use a list for ordered overrides"
    end

    Enum.reduce(attrs, %{}, fn {key, value}, acc ->
      case normalize_animation_attr!("#{owner_name} keyframe #{index}", {key, value}) do
        :skip -> acc
        {key, value} -> put_animation_attr(acc, key, value)
      end
    end)
  end

  defp normalize_animation_keyframe!(owner_name, other, index) do
    raise ArgumentError,
          "#{owner_name} keyframe #{index} must be a list/map of animatable attrs, got: #{inspect(other)}"
  end

  defp normalize_animation_attr!(_attrs_owner, nil), do: :skip

  defp normalize_animation_attr!(attrs_owner, {key, value}) when is_atom(key) do
    if !MapSet.member?(@animatable_key_set, key) do
      raise ArgumentError,
            "#{attrs_owner} only supports animatable attributes; got #{inspect(key)}. Allowed: #{AttrSchema.animatable_keys_message()}"
    end

    skip_nil_or(value, fn ->
      normalized =
        case key do
          :width ->
            validate_length!(attrs_owner, :width, value)
            value

          :height ->
            validate_length!(attrs_owner, :height, value)
            value

          :padding ->
            validate_padding!(attrs_owner, value)
            normalize_padding(value)

          :spacing ->
            validate_number_attr!(attrs_owner, :spacing, value)
            value

          :spacing_xy ->
            validate_spacing_xy!(attrs_owner, value)
            value

          :border_radius ->
            validate_radius!(attrs_owner, :border_radius, value)
            value

          :border_width ->
            validate_border_width!(attrs_owner, value)
            value

          :background ->
            case normalize_decorative_value!(attrs_owner, key, value) do
              {:image, source} -> {:image, source, :cover}
              other -> other
            end

          :layout_scale ->
            validate_layout_scale_attr!(attrs_owner, value)
            value

          :layout_rotate ->
            validate_layout_rotate_attr!(attrs_owner, value)
            value

          _ ->
            normalize_decorative_value!(attrs_owner, key, value)
        end

      {key, normalized}
    end)
  end

  defp normalize_animation_attr!(attrs_owner, other) do
    raise ArgumentError,
          "#{attrs_owner} expects animatable attributes as {key, value} tuples, got: #{inspect(other)}"
  end

  defp put_animation_attr(acc, :box_shadow, value) do
    Map.put(acc, :box_shadow, Enum.reverse(value, Map.get(acc, :box_shadow, [])))
  end

  defp put_animation_attr(acc, key, value) do
    acc
    |> drop_spacing_alias(key)
    |> Map.put(key, value)
    |> validate_animation_transform_conflicts!()
  end

  defp validate_animation_transform_conflicts!(attrs) do
    if Map.has_key?(attrs, :layout_scale) and Map.has_key?(attrs, :scale) do
      raise ArgumentError,
            "animation keyframes do not allow layout scale/1 together with Transform.scale/1"
    end

    if Map.has_key?(attrs, :layout_rotate) and Map.has_key?(attrs, :rotate) do
      raise ArgumentError,
            "animation keyframes do not allow layout rotate/1 together with Transform.rotate/1"
    end

    attrs
  end

  defp skip_nil_or(nil, _fun), do: :skip
  defp skip_nil_or(_value, fun), do: fun.()

  defp validate_animation_compatibility!(owner, key, first, other, _index)
       when key in [:width, :height] do
    validate_length!(owner, key, first)
    validate_length!(owner, key, other)
  end

  defp validate_animation_compatibility!(owner_name, :padding, first, other, index) do
    if padding_shape(first) != padding_shape(other) do
      raise ArgumentError,
            "#{owner_name} keyframe #{index} must keep :padding in the same variant as keyframe 1"
    end
  end

  defp validate_animation_compatibility!(
         _owner_name,
         :spacing_xy,
         {_x1, _y1},
         {_x2, _y2},
         _index
       ),
       do: :ok

  defp validate_animation_compatibility!(owner_name, :spacing_xy, _first, _other, index),
    do:
      raise(
        ArgumentError,
        "#{owner_name} keyframe #{index} must keep :spacing_xy as a {x, y} tuple"
      )

  defp validate_animation_compatibility!(owner_name, :border_radius, first, other, index) do
    if radius_shape(first) != radius_shape(other) do
      raise ArgumentError,
            "#{owner_name} keyframe #{index} must keep :border_radius in the same variant as keyframe 1"
    end
  end

  defp validate_animation_compatibility!(owner_name, :border_width, first, other, index) do
    if border_width_shape(first) != border_width_shape(other) do
      raise ArgumentError,
            "#{owner_name} keyframe #{index} must keep :border_width in the same variant as keyframe 1"
    end
  end

  defp validate_animation_compatibility!(
         "animate_exit",
         :background,
         {:image, _, _} = file,
         other,
         index
       ) do
    unless file == other or valid_color?(other) or match?({:color_gradient, _, _}, other) do
      raise ArgumentError,
            "animate_exit keyframe #{index} must use a color, gradient or image with the same source and fit"
    end
  end

  # An exit can crossfade rendered gradients when the stops cannot be paired.
  defp validate_animation_compatibility!(
         "animate_exit",
         key,
         {:color_gradient, _, _},
         {:color_gradient, _, _},
         _index
       )
       when key in [:background, :border_color, :font_color, :svg_color],
       do: :ok

  defp validate_animation_compatibility!(owner_name, :background, first, other, index) do
    if !compatible_background?(first, other) do
      raise ArgumentError,
            "#{owner_name} keyframe #{index} must keep :background in a compatible variant with keyframe 1"
    end
  end

  defp validate_animation_compatibility!(owner, key, first, other, index)
       when key in [:font_color, :border_color, :svg_color] do
    unless compatible_color?(first, other) do
      raise ArgumentError,
            "#{owner} keyframe #{index} must keep #{inspect(key)} gradient stop counts compatible"
    end
  end

  defp validate_animation_compatibility!("animate_exit", :box_shadow, _, _, _), do: :ok

  defp validate_animation_compatibility!(owner_name, :box_shadow, first, other, index) do
    if length(first) != length(other) or
         not Enum.all?(Enum.zip(first, other), fn {a, b} ->
           compatible_color?(a.color, b.color)
         end) do
      raise ArgumentError,
            "#{owner_name} keyframe #{index} must keep :box_shadow list length and gradient stop counts compatible with keyframe 1"
    end
  end

  defp validate_animation_compatibility!(_owner_name, _key, _first, _other, _index), do: :ok

  defp validate_animation_duration!(_owner_name, duration)
       when is_number(duration) and duration > 0,
       do: :ok

  defp validate_animation_duration!(owner_name, duration) do
    raise ArgumentError,
          "#{owner_name} expects :duration to be a positive number of milliseconds, got: #{inspect(duration)}"
  end

  defp validate_animation_curve!(_owner_name, curve)
       when curve in [:linear, :ease_in, :ease_out, :ease_in_out],
       do: :ok

  defp validate_animation_curve!(owner_name, curve) do
    raise ArgumentError,
          "#{owner_name} expects :curve to be :linear, :ease_in, :ease_out, or :ease_in_out, got: #{inspect(curve)}"
  end

  defp validate_animation_repeat!("animate_exit", :once), do: :ok

  defp validate_animation_repeat!("animate_exit", repeat) do
    raise ArgumentError,
          "animate_exit expects :repeat to be :once, got: #{inspect(repeat)}"
  end

  defp validate_animation_repeat!(_owner_name, :once), do: :ok
  defp validate_animation_repeat!(_owner_name, :loop), do: :ok

  defp validate_animation_repeat!(_owner_name, repeat)
       when is_integer(repeat) and repeat > 0,
       do: :ok

  defp validate_animation_repeat!(owner_name, repeat) do
    raise ArgumentError,
          "#{owner_name} expects :repeat to be :once, :loop, or a positive integer, got: #{inspect(repeat)}"
  end

  defp compatible_background?({:image, source_a, fit_a}, {:image, source_b, fit_b}),
    do: source_a == source_b and fit_a == fit_b

  defp compatible_background?(first, other), do: compatible_color?(first, other)

  defp compatible_color?({:color_gradient, a, _}, {:color_gradient, b, _}),
    do: length(a) == length(b)

  defp compatible_color?({:color_gradient, _, _}, solid), do: valid_color?(solid)
  defp compatible_color?(solid, {:color_gradient, _, _}), do: valid_color?(solid)
  defp compatible_color?(a, b), do: valid_color?(a) and valid_color?(b)

  defp normalize_padding({vertical, horizontal}), do: {vertical, horizontal, vertical, horizontal}
  defp normalize_padding(value), do: value

  defp padding_shape(value) when is_number(value), do: :uniform
  defp padding_shape({_top, _right, _bottom, _left}), do: :sides
  defp padding_shape(%{top: _top, right: _right, bottom: _bottom, left: _left}), do: :map

  defp radius_shape(value) when is_number(value), do: :uniform
  defp radius_shape({_tl, _tr, _br, _bl}), do: :corners

  defp border_width_shape(value) when is_number(value), do: :uniform
  defp border_width_shape({_top, _right, _bottom, _left}), do: :sides

  defp normalize_box_shadow!(attrs_owner, value) when is_map(value) do
    [normalize_box_shadow_item!(attrs_owner, value)]
  end

  defp normalize_box_shadow!(attrs_owner, value) when is_list(value) do
    Enum.map(value, &normalize_box_shadow_item!(attrs_owner, &1))
  end

  defp normalize_box_shadow!(attrs_owner, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :box_shadow to be a shadow map or a list of shadow maps, got: #{inspect(value)}"
  end

  defp put_decorative_attr(acc, :box_shadow, value) do
    existing = Map.get(acc, :box_shadow, [])
    Map.put(acc, :box_shadow, existing ++ value)
  end

  defp put_decorative_attr(acc, key, value), do: Map.put(acc, key, value)

  defp validate_boolean_attr!(_attrs_owner, _key, value) when is_boolean(value), do: :ok

  defp validate_boolean_attr!(attrs_owner, key, value) do
    raise ArgumentError,
          "#{attrs_owner} expects #{inspect(key)} to be a boolean, got: #{inspect(value)}"
  end

  defp validate_number_attr!(_attrs_owner, _key, value) when is_number(value), do: :ok

  defp validate_number_attr!(attrs_owner, key, value) do
    raise ArgumentError,
          "#{attrs_owner} expects #{inspect(key)} to be a number, got: #{inspect(value)}"
  end

  defp validate_layout_scale_attr!(_attrs_owner, value) when is_number(value) and value > 0,
    do: :ok

  defp validate_layout_scale_attr!(attrs_owner, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :layout_scale to be a finite positive number, got: #{inspect(value)}"
  end

  defp validate_layout_rotate_attr!(_attrs_owner, value) when is_number(value), do: :ok

  defp validate_layout_rotate_attr!(attrs_owner, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :layout_rotate to be a finite number of degrees, got: #{inspect(value)}"
  end

  defp validate_color_attr!(owner, key, {:color_gradient, _, _} = gradient) do
    Emerge.UI.Color.validate_gradient!(gradient)
  rescue
    error in ArgumentError ->
      reraise ArgumentError,
              [message: "#{owner} invalid #{inspect(key)}: #{Exception.message(error)}"],
              __STACKTRACE__
  end

  defp validate_color_attr!(attrs_owner, key, value) do
    case valid_color?(value) do
      true ->
        :ok

      false ->
        raise ArgumentError,
              "#{attrs_owner} expects #{inspect(key)} to be a supported color, got: #{inspect(value)}"
    end
  end

  defp validate_font_attr!(_attrs_owner, value) when is_atom(value) or is_binary(value), do: :ok

  defp validate_font_attr!(attrs_owner, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :font to be an atom or binary, got: #{inspect(value)}"
  end

  defp validate_atom_attr!(_attrs_owner, _key, value) when is_atom(value), do: :ok

  defp validate_atom_attr!(attrs_owner, key, value) do
    raise ArgumentError,
          "#{attrs_owner} expects #{inspect(key)} to be an atom, got: #{inspect(value)}"
  end

  defp validate_text_align!(_attrs_owner, value) when value in [:left, :center, :right], do: :ok

  defp validate_text_align!(attrs_owner, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :text_align to be one of :left, :center, or :right, got: #{inspect(value)}"
  end

  defp validate_border_style!(_attrs_owner, value) when value in [:solid, :dashed, :dotted],
    do: :ok

  defp validate_border_style!(attrs_owner, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :border_style to be :solid, :dashed, or :dotted, got: #{inspect(value)}"
  end

  defp validate_background!(attrs_owner, {:image, source, fit}) do
    validate_file_source!(attrs_owner, source)
    validate_background_image_fit!(attrs_owner, fit)
  end

  defp validate_background!(attrs_owner, {:image, source}) do
    validate_file_source!(attrs_owner, source)
  end

  defp validate_background!(attrs_owner, value) do
    validate_color_attr!(attrs_owner, :background, value)
  end

  defp validate_background_image_fit!(_attrs_owner, fit)
       when fit in [:contain, :cover, :repeat, :repeat_x, :repeat_y],
       do: :ok

  defp validate_background_image_fit!(attrs_owner, fit) do
    raise ArgumentError,
          "#{attrs_owner} expects background image fit to be :contain, :cover, :repeat, :repeat_x, or :repeat_y, got: #{inspect(fit)}"
  end

  defp normalize_box_shadow_item!(
         attrs_owner,
         %{
           offset_x: ox,
           offset_y: oy,
           size: size,
           blur: blur,
           color: color,
           inset: inset
         } = value
       )
       when is_number(ox) and is_number(oy) and is_number(size) and is_number(blur) and
              is_boolean(inset) do
    validate_color_attr!(attrs_owner, :box_shadow, color)
    value
  end

  defp normalize_box_shadow_item!(attrs_owner, value) do
    raise ArgumentError,
          "#{attrs_owner} expects each :box_shadow entry to include numeric :offset_x, :offset_y, :size, :blur, a valid :color, and boolean :inset, got: #{inspect(value)}"
  end

  @spec validate_file_source!(String.t(), term()) :: Emerge.UI.file_source()
  def validate_file_source!(_owner, %Emerge.Assets.Ref{path: path} = ref) when is_binary(path),
    do: ref

  def validate_file_source!(_owner, {:path, path} = source) when is_binary(path), do: source
  def validate_file_source!(_owner, name) when is_binary(name) or is_atom(name), do: name

  def validate_file_source!(owner, other) do
    raise ArgumentError,
          "invalid file source for #{owner}: #{inspect(other)} (expected a logical name, ~m reference, or {:path, path})"
  end

  defp validate_length!(_attrs_owner, _key, :fill), do: :ok
  defp validate_length!(_attrs_owner, _key, :content), do: :ok
  defp validate_length!(_attrs_owner, _key, {:px, value}) when is_number(value), do: :ok

  defp validate_length!(_attrs_owner, _key, {:fill, value}) when is_number(value) and value > 0,
    do: :ok

  defp validate_length!(attrs_owner, key, {:fill, value}) when is_number(value) do
    raise ArgumentError,
          "#{attrs_owner} expects #{inspect(key)} fill weight to be a positive number, got: #{inspect(value)}"
  end

  defp validate_length!(attrs_owner, key, {bound, _, _}) when bound in [:min, :max] do
    raise ArgumentError,
          "#{attrs_owner} cannot animate min/max #{inspect(key)} expressions; use pixels, content, fill or weighted fill"
  end

  defp validate_length!(attrs_owner, key, value) do
    raise ArgumentError,
          "#{attrs_owner} expects #{inspect(key)} to be a supported length value, got: #{inspect(value)}"
  end

  defp validate_padding!(_attrs_owner, value) when is_number(value), do: :ok

  defp validate_padding!(_attrs_owner, {top, right, bottom, left})
       when is_number(top) and is_number(right) and is_number(bottom) and is_number(left),
       do: :ok

  defp validate_padding!(_attrs_owner, {vertical, horizontal})
       when is_number(vertical) and is_number(horizontal),
       do: :ok

  defp validate_padding!(_attrs_owner, %{top: top, right: right, bottom: bottom, left: left})
       when is_number(top) and is_number(right) and is_number(bottom) and is_number(left),
       do: :ok

  defp validate_padding!(attrs_owner, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :padding to be a number, {vertical, horizontal}, {top, right, bottom, left}, or padding map, got: #{inspect(value)}"
  end

  defp validate_radius!(_attrs_owner, _key, value) when is_number(value), do: :ok

  defp validate_radius!(_attrs_owner, _key, {a, b, c, d})
       when is_number(a) and is_number(b) and is_number(c) and is_number(d),
       do: :ok

  defp validate_radius!(attrs_owner, key, value) do
    raise ArgumentError,
          "#{attrs_owner} expects #{inspect(key)} to be a number or a 4-value tuple, got: #{inspect(value)}"
  end

  defp validate_border_width!(_attrs_owner, value) when is_number(value), do: :ok

  defp validate_border_width!(_attrs_owner, {top, right, bottom, left})
       when is_number(top) and is_number(right) and is_number(bottom) and is_number(left),
       do: :ok

  defp validate_border_width!(attrs_owner, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :border_width to be a number or a 4-value tuple, got: #{inspect(value)}"
  end

  defp validate_spacing_xy!(_attrs_owner, {x, y}) when is_number(x) and is_number(y), do: :ok

  defp validate_spacing_xy!(attrs_owner, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :spacing_xy to be {x, y} with numeric values, got: #{inspect(value)}"
  end

  defp valid_color?({:color_rgb, {r, g, b}}),
    do: valid_byte?(r) and valid_byte?(g) and valid_byte?(b)

  defp valid_color?({:color_rgba, {r, g, b, a}}),
    do: valid_byte?(r) and valid_byte?(g) and valid_byte?(b) and valid_byte?(a)

  defp valid_color?(color) when is_atom(color), do: true
  defp valid_color?(_other), do: false

  defp valid_byte?(value), do: is_integer(value) and value >= 0 and value <= 255
end
