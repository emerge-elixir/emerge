defmodule Emerge.UI.Internal.Validation do
  @moduledoc false

  alias Emerge.Engine.AttrSchema
  alias Emerge.Engine.AttrValidation
  alias Emerge.Engine.Element
  alias Emerge.Engine.Tree.Attrs, as: TreeAttrs
  alias Emerge.UI.Event

  @state_style_key_set AttrSchema.state_style_key_set()

  @public_attr_keys MapSet.new([
                      :key,
                      :focus_on_mount,
                      :clip_nearby,
                      :width,
                      :height,
                      :layout_scale,
                      :layout_rotate,
                      :padding,
                      :spacing,
                      :spacing_xy,
                      :space_evenly,
                      :scrollbar_y,
                      :scrollbar_x,
                      :scroll_position_x,
                      :scroll_position_y,
                      :scroll_config,
                      :align_x,
                      :align_y,
                      :background,
                      :border_radius,
                      :border_width,
                      :border_color,
                      :font_size,
                      :font_color,
                      :font,
                      :font_weight,
                      :font_style,
                      :snap_layout,
                      :snap_text_metrics,
                      :text_align,
                      :move_x,
                      :move_y,
                      :rotate,
                      :scale,
                      :alpha,
                      :animate_change,
                      :animate,
                      :animate_enter,
                      :animate_exit,
                      :on_click,
                      :on_press,
                      :on_swipe_up,
                      :on_swipe_down,
                      :on_swipe_left,
                      :on_swipe_right,
                      :on_mouse_down,
                      :on_mouse_up,
                      :on_mouse_enter,
                      :on_mouse_leave,
                      :on_mouse_move,
                      :on_drag,
                      :mouse_over,
                      :focused,
                      :mouse_down,
                      :font_underline,
                      :font_strike,
                      :font_letter_spacing,
                      :font_word_spacing,
                      :border_style,
                      :box_shadow,
                      :image_fit,
                      :on_change,
                      :on_scroll,
                      :on_focus,
                      :on_blur,
                      :on_key_down,
                      :on_key_up,
                      :on_key_press,
                      :virtual_key,
                      :above,
                      :below,
                      :on_left,
                      :on_right,
                      :in_front,
                      :behind
                    ])

  @reserved_attr_keys MapSet.new(
                        TreeAttrs.runtime_attrs() ++
                          [
                            :id,
                            :content,
                            :image_src,
                            :image_size,
                            :video_target,
                            :svg_expected,
                            :slider_min,
                            :slider_max,
                            :slider_step,
                            :slider_value
                          ]
                      )

  @override_warning_store_key :emerge_ui_override_warnings

  @type attrs_owner :: String.t()
  @type attrs_options :: keyword()
  @type attrs_map :: map()
  @type attrs_list :: Emerge.UI.attrs()
  @type state_style_key :: :mouse_over | :focused | :mouse_down
  @type image_source :: Emerge.UI.image_source()

  @spec parse_attrs(attrs_list(), attrs_owner()) :: attrs_map()
  @spec parse_attrs(attrs_list(), attrs_owner(), attrs_options()) :: attrs_map()
  def parse_attrs(attrs, attrs_owner, opts \\ []) do
    {attrs, _nearby} = parse_attrs_with_nearby(attrs, attrs_owner, opts)
    attrs
  end

  @spec parse_attrs_with_nearby(attrs_list(), attrs_owner()) ::
          {attrs_map(), [{atom(), Element.t()}]}
  @spec parse_attrs_with_nearby(attrs_list(), attrs_owner(), attrs_options()) ::
          {attrs_map(), [{atom(), Element.t()}]}
  def parse_attrs_with_nearby(attrs, attrs_owner, opts \\ []) do
    warn_overrides = Keyword.get(opts, :warn_overrides, true)
    extra_public_attr_keys = MapSet.new(Keyword.get(opts, :extra_public_attr_keys, []))

    {attrs, nearby} =
      Enum.reduce(attrs, {%{}, []}, fn attr, {acc, nearby} ->
        case validate_attr_entry!(attrs_owner, attr, extra_public_attr_keys) do
          :skip ->
            {acc, nearby}

          {key, value} ->
            case key do
              :animate_change ->
                acc =
                  Enum.reduce(value, acc, fn {field, target, policy}, acc ->
                    acc = put_attr(clear_change_policy(acc, field), field, target, warn_overrides)
                    policies = Map.put(Map.get(acc, :animate_change, %{}), field, policy)
                    Map.put(acc, :animate_change, policies)
                  end)

                {acc, nearby}

              :scroll_config when map_size(value) == 0 ->
                {acc, nearby}

              :scroll_config ->
                {Map.update(acc, key, value, &Map.merge(&1, value)), nearby}

              :box_shadow ->
                {put_attr(clear_change_policy(acc, key), key, value, false), nearby}

              key when key in [:above, :below, :on_left, :on_right, :in_front, :behind] ->
                {acc, nearby ++ [{key, value}]}

              _ ->
                {put_attr(clear_change_policy(acc, key), key, value, warn_overrides), nearby}
            end
        end
      end)

    {validate_attr_conflicts!(attrs, attrs_owner), nearby}
  end

  @spec parse_state_style_attrs(attrs_list(), state_style_key()) :: attrs_map()
  def parse_state_style_attrs(attrs, style_key) do
    attrs = validate_attrs_list!("#{style_key}/1", attrs)
    AttrValidation.normalize_state_style!(style_key, attrs)
  end

  @spec validate_attrs_list!(attrs_owner(), term()) :: attrs_list()
  def validate_attrs_list!(_function_name, attrs) when is_list(attrs), do: attrs

  def validate_attrs_list!(function_name, other) do
    raise ArgumentError,
          "#{function_name} expects the first argument to be a list of attributes, got: #{inspect(other)}"
  end

  @spec validate_child_element!(attrs_owner(), term()) :: Element.t()
  def validate_child_element!(_function_name, %Element{} = child), do: child

  def validate_child_element!(function_name, children) when is_list(children) do
    raise ArgumentError,
          "#{function_name} expects the second argument to be a single child element, got a list: #{inspect(children)}. " <>
            "Use row/2, column/2, wrapped_row/2, wrapped_column/2, paragraph/2, or text_column/2 for multiple children."
  end

  def validate_child_element!(function_name, other) do
    raise ArgumentError,
          "#{function_name} expects the second argument to be a single child element, got: #{inspect(other)}"
  end

  @spec validate_children_list!(attrs_owner(), term()) :: [Element.t()]
  def validate_children_list!(function_name, children) when is_list(children) do
    Enum.each(children, fn child ->
      case child do
        %Element{} ->
          :ok

        other ->
          raise ArgumentError,
                "#{function_name} expects every child to be an Emerge element, got: #{inspect(other)}"
      end
    end)

    children
  end

  def validate_children_list!(function_name, other) do
    container_name = function_name |> String.split("/") |> hd()

    raise ArgumentError,
          "#{function_name} expects the second argument to be a list of child elements, got: #{inspect(other)}. " <>
            "Use #{container_name}(attrs, [child]) for a single child."
  end

  @spec validate_binary_string!(attrs_owner(), term()) :: binary()
  def validate_binary_string!(_function_name, value) when is_binary(value), do: value

  def validate_binary_string!(function_name, other) do
    raise ArgumentError,
          "#{function_name} expects the second argument to be a binary string, got: #{inspect(other)}"
  end

  @spec validate_video_target!(attrs_owner(), term()) :: atom()
  def validate_video_target!(_function_name, target) when is_atom(target), do: target

  def validate_video_target!(function_name, other) do
    raise ArgumentError,
          "#{function_name} expects the second argument to be an atom target, got: #{inspect(other)}"
  end

  @spec validate_image_source!(attrs_owner(), image_source()) :: image_source()
  def validate_image_source!("svg/2", {:bytes, bytes}) when byte_size(bytes) > 4_194_304,
    do: raise(ArgumentError, "svg/2 accepts at most 4 MiB of SVG XML")

  def validate_image_source!(_attrs_owner, {:bytes, bytes}), do: Emerge.UI.binary(bytes)

  def validate_image_source!(attrs_owner, source),
    do: AttrValidation.validate_file_source!(attrs_owner, source)

  defp clear_change_policy(acc, key) do
    case Map.get(acc, :animate_change) do
      nil ->
        acc

      policies ->
        keys = if key in [:spacing, :spacing_xy], do: [:spacing, :spacing_xy], else: [key]
        policies = Map.drop(policies, keys)

        if map_size(policies) == 0,
          do: Map.delete(acc, :animate_change),
          else: Map.put(acc, :animate_change, policies)
    end
  end

  defp put_attr(acc, :box_shadow, value, _warn_overrides) do
    existing = Map.get(acc, :box_shadow, [])
    Map.put(acc, :box_shadow, existing ++ List.wrap(value))
  end

  defp put_attr(acc, key, value, _warn_overrides)
       when key in [:on_key_down, :on_key_up, :on_key_press] do
    existing = Map.get(acc, key, [])
    Map.put(acc, key, existing ++ List.wrap(value))
  end

  defp put_attr(acc, key, value, warn_overrides) do
    acc = AttrValidation.drop_spacing_alias(acc, key)

    if warn_overrides do
      maybe_warn_override(acc, key, value)
    end

    Map.put(acc, key, value)
  end

  defp maybe_warn_override(acc, key, value) do
    case Map.fetch(acc, key) do
      {:ok, prev_value} when prev_value != value ->
        signature = {:attrs, key, prev_value, value}
        warned = Process.get(@override_warning_store_key, MapSet.new())

        if !MapSet.member?(warned, signature) do
          Process.put(@override_warning_store_key, MapSet.put(warned, signature))

          IO.warn(
            "Emerge.UI attribute #{inspect(key)} is set multiple times with different values " <>
              "(#{inspect(prev_value)} -> #{inspect(value)}); last value wins"
          )
        end

      _ ->
        :ok
    end
  end

  defp validate_attr_entry!(_attrs_owner, nil, _extra_public_attr_keys), do: :skip

  defp validate_attr_entry!(attrs_owner, {key, value}, extra_public_attr_keys)
       when is_atom(key) do
    cond do
      key == :id ->
        raise ArgumentError, "id is not supported; use key instead"

      MapSet.member?(@reserved_attr_keys, key) ->
        raise ArgumentError,
              "#{attrs_owner} does not allow internal attribute #{inspect(key)} in public attrs"

      MapSet.member?(@state_style_key_set, key) ->
        skip_nil_or(value, fn -> {key, AttrValidation.normalize_state_style!(key, value)} end)

      key == :animate_change ->
        case value do
          {attrs, duration, curve} ->
            {:animate_change, AttrValidation.normalize_change!(attrs, duration, curve)}

          _ ->
            raise ArgumentError, "change expects an attribute list, duration and curve"
        end

      key in [:animate, :animate_enter, :animate_exit] ->
        skip_nil_or(value, fn -> {key, AttrValidation.normalize_animation!(key, value)} end)

      key in [:on_key_down, :on_key_up, :on_key_press] ->
        skip_nil_or(value, fn -> {key, Event.normalize_key_listener_bindings!(key, value)} end)

      key == :virtual_key ->
        skip_nil_or(value, fn -> {key, Event.normalize_virtual_key!(value)} end)

      key == :svg_color and MapSet.member?(extra_public_attr_keys, key) ->
        skip_nil_or(value, fn ->
          validate_public_attr_value!(attrs_owner, key, value)
          {key, value}
        end)

      MapSet.member?(extra_public_attr_keys, key) ->
        skip_nil_or(value, fn -> {key, value} end)

      MapSet.member?(@public_attr_keys, key) ->
        skip_nil_or(value, fn ->
          validate_public_attr_value!(attrs_owner, key, value)
          {key, value}
        end)

      true ->
        raise ArgumentError,
              "#{attrs_owner} does not support attribute #{inspect(key)}"
    end
  end

  defp validate_attr_entry!(attrs_owner, other, _extra_public_attr_keys) do
    raise ArgumentError,
          "#{attrs_owner} expects attributes to be {key, value} tuples, got: #{inspect(other)}"
  end

  defp skip_nil_or(nil, _fun), do: :skip
  defp skip_nil_or(_value, fun), do: fun.()

  defp validate_public_attr_value!(_owner, :scroll_config, value),
    do: Emerge.UI.Scroll.Options.validate!(value)

  defp validate_public_attr_value!(_attrs_owner, :key, _value), do: :ok

  defp validate_public_attr_value!(attrs_owner, :width, value),
    do: validate_length!(attrs_owner, :width, value)

  defp validate_public_attr_value!(attrs_owner, :height, value),
    do: validate_length!(attrs_owner, :height, value)

  defp validate_public_attr_value!(_attrs_owner, :layout_scale, value)
       when is_number(value) and value > 0 do
    :ok
  end

  defp validate_public_attr_value!(attrs_owner, :layout_scale, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :layout_scale to be a finite positive number, got: #{inspect(value)}"
  end

  defp validate_public_attr_value!(_attrs_owner, :layout_rotate, value) when is_number(value) do
    :ok
  end

  defp validate_public_attr_value!(attrs_owner, :layout_rotate, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :layout_rotate to be a finite number of degrees, got: #{inspect(value)}"
  end

  defp validate_public_attr_value!(attrs_owner, :padding, value),
    do: validate_padding!(attrs_owner, value)

  defp validate_public_attr_value!(attrs_owner, :spacing, value),
    do: validate_number_attr!(attrs_owner, :spacing, value)

  defp validate_public_attr_value!(_attrs_owner, :spacing_xy, {x, y})
       when is_number(x) and is_number(y),
       do: :ok

  defp validate_public_attr_value!(attrs_owner, :spacing_xy, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :spacing_xy to be {x, y} with numeric values, got: #{inspect(value)}"
  end

  defp validate_public_attr_value!(_attrs_owner, key, value)
       when key in [
              :space_evenly,
              :scrollbar_y,
              :scrollbar_x,
              :snap_layout,
              :snap_text_metrics,
              :focus_on_mount,
              :clip_nearby
            ] and
              is_boolean(value),
       do: :ok

  defp validate_public_attr_value!(attrs_owner, key, value)
       when key in [
              :space_evenly,
              :scrollbar_y,
              :scrollbar_x,
              :snap_layout,
              :snap_text_metrics,
              :focus_on_mount,
              :clip_nearby
            ] do
    raise ArgumentError,
          "#{attrs_owner} expects #{inspect(key)} to be a boolean, got: #{inspect(value)}"
  end

  defp validate_public_attr_value!(_owner, key, value)
       when key in [:scroll_position_x, :scroll_position_y] do
    Emerge.UI.Scroll.validate_position!(value)
    :ok
  end

  defp validate_public_attr_value!(_attrs_owner, :align_x, value)
       when value in [:left, :center, :right],
       do: :ok

  defp validate_public_attr_value!(attrs_owner, :align_x, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :align_x to be one of :left, :center, or :right, got: #{inspect(value)}"
  end

  defp validate_public_attr_value!(_attrs_owner, :align_y, value)
       when value in [:top, :center, :bottom],
       do: :ok

  defp validate_public_attr_value!(attrs_owner, :align_y, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :align_y to be one of :top, :center, or :bottom, got: #{inspect(value)}"
  end

  defp validate_public_attr_value!(attrs_owner, :background, value),
    do: AttrValidation.normalize_decorative_value!(attrs_owner, :background, value)

  defp validate_public_attr_value!(attrs_owner, :border_radius, value),
    do: validate_radius!(attrs_owner, :border_radius, value)

  defp validate_public_attr_value!(attrs_owner, :border_width, value),
    do: validate_radius!(attrs_owner, :border_width, value)

  defp validate_public_attr_value!(attrs_owner, key, value)
       when key in [:border_color, :font_color],
       do: AttrValidation.normalize_decorative_value!(attrs_owner, key, value)

  defp validate_public_attr_value!(attrs_owner, :svg_color, value),
    do: AttrValidation.normalize_decorative_value!(attrs_owner, :svg_color, value)

  defp validate_public_attr_value!(attrs_owner, key, value)
       when key in [
              :font_size,
              :move_x,
              :move_y,
              :rotate,
              :scale,
              :alpha,
              :font_letter_spacing,
              :font_word_spacing
            ],
       do: AttrValidation.normalize_decorative_value!(attrs_owner, key, value)

  defp validate_public_attr_value!(_attrs_owner, :font, value)
       when is_atom(value) or is_binary(value),
       do: :ok

  defp validate_public_attr_value!(attrs_owner, :font, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :font to be an atom or binary, got: #{inspect(value)}"
  end

  defp validate_public_attr_value!(_attrs_owner, key, value)
       when key in [:font_weight, :font_style] and is_atom(value),
       do: :ok

  defp validate_public_attr_value!(attrs_owner, key, value)
       when key in [:font_weight, :font_style] do
    raise ArgumentError,
          "#{attrs_owner} expects #{inspect(key)} to be an atom, got: #{inspect(value)}"
  end

  defp validate_public_attr_value!(_attrs_owner, :text_align, value)
       when value in [:left, :center, :right],
       do: :ok

  defp validate_public_attr_value!(attrs_owner, :text_align, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :text_align to be one of :left, :center, or :right, got: #{inspect(value)}"
  end

  defp validate_public_attr_value!(attrs_owner, key, value)
       when key in [
              :on_click,
              :on_press,
              :on_swipe_up,
              :on_swipe_down,
              :on_swipe_left,
              :on_swipe_right,
              :on_mouse_down,
              :on_mouse_up,
              :on_mouse_enter,
              :on_mouse_leave,
              :on_mouse_move,
              :on_drag,
              :on_change,
              :on_scroll,
              :on_focus,
              :on_blur
            ],
       do: validate_event_payload!(attrs_owner, key, value)

  defp validate_public_attr_value!(_attrs_owner, key, value)
       when key in [:font_underline, :font_strike] and is_boolean(value),
       do: :ok

  defp validate_public_attr_value!(attrs_owner, key, value)
       when key in [:font_underline, :font_strike] do
    AttrValidation.normalize_decorative_value!(attrs_owner, key, value)
  end

  defp validate_public_attr_value!(_attrs_owner, :border_style, value)
       when value in [:solid, :dashed, :dotted],
       do: :ok

  defp validate_public_attr_value!(attrs_owner, :border_style, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :border_style to be :solid, :dashed, or :dotted, got: #{inspect(value)}"
  end

  defp validate_public_attr_value!(attrs_owner, :box_shadow, value),
    do: AttrValidation.normalize_decorative_value!(attrs_owner, :box_shadow, value)

  defp validate_public_attr_value!(_attrs_owner, :image_fit, value)
       when value in [:contain, :cover],
       do: :ok

  defp validate_public_attr_value!(attrs_owner, :image_fit, value) do
    raise ArgumentError,
          "#{attrs_owner} expects :image_fit to be :contain or :cover, got: #{inspect(value)}"
  end

  defp validate_public_attr_value!(_attrs_owner, key, %Element{} = _value)
       when key in [:above, :below, :on_left, :on_right, :in_front, :behind],
       do: :ok

  defp validate_public_attr_value!(attrs_owner, key, value)
       when key in [:above, :below, :on_left, :on_right, :in_front, :behind] do
    raise ArgumentError,
          "#{attrs_owner} expects #{inspect(key)} to be an Emerge element, got: #{inspect(value)}"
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

  defp validate_length!(attrs_owner, key, {:min, left, right}) do
    validate_length!(attrs_owner, key, left)
    validate_length!(attrs_owner, key, right)
  end

  defp validate_length!(attrs_owner, key, {:max, left, right}) do
    validate_length!(attrs_owner, key, left)
    validate_length!(attrs_owner, key, right)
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

  defp validate_number_attr!(_attrs_owner, _key, value) when is_number(value), do: :ok

  defp validate_number_attr!(attrs_owner, key, value) do
    raise ArgumentError,
          "#{attrs_owner} expects #{inspect(key)} to be a number, got: #{inspect(value)}"
  end

  defp validate_event_payload!(_attrs_owner, _key, {pid, _message}) when is_pid(pid), do: :ok

  defp validate_event_payload!(attrs_owner, key, value) do
    raise ArgumentError,
          "#{attrs_owner} expects #{inspect(key)} to be a {pid, message} tuple, got: #{inspect(value)}"
  end

  @doc false
  def validate_projection_attr!(:animate_change, value),
    do: AttrValidation.normalize_change_policies!(value)

  def validate_projection_attr!(:virtual_key, value) do
    Event.normalize_virtual_key!(value)
  end

  def validate_projection_attr!(key, value) do
    if is_nil(value), do: raise(ArgumentError, "invalid nil #{key} declaration")
    validate_attr_entry!("retained declaration", {key, value}, MapSet.new())
  end

  @doc false
  def validate_attr_conflicts!(attrs, attrs_owner) do
    AttrValidation.validate_change_attrs!(attrs)

    if Map.has_key?(attrs, :virtual_key) and
         (Map.has_key?(attrs, :on_click) or Map.has_key?(attrs, :on_press)) do
      raise ArgumentError,
            "#{attrs_owner} does not allow :virtual_key together with :on_click or :on_press"
    end

    if Map.has_key?(attrs, :on_drag) and
         attrs_owner in ["Input.text/2", "Input.multiline/2", "Input.slider/2"] do
      raise ArgumentError,
            "#{attrs_owner} owns its native drag behavior; attach :on_drag to a custom element"
    end

    if Map.has_key?(attrs, :on_drag) and
         Enum.any?(
           [
             :on_click,
             :on_press,
             :on_swipe_up,
             :on_swipe_down,
             :on_swipe_left,
             :on_swipe_right,
             :virtual_key
           ],
           &Map.has_key?(attrs, &1)
         ) do
      raise ArgumentError,
            "#{attrs_owner} does not allow :on_drag together with click/press, swipe or virtual-key handlers"
    end

    if is_map_key(attrs, :animate) or is_map_key(attrs, :animate_enter) or
         is_map_key(attrs, :animate_exit) or is_map_key(attrs, :animate_change) do
      if attrs_owner != "svg/2" and animated_key?(attrs, :svg_color) do
        raise ArgumentError, "Svg.color/1 requires svg/2 in animations, got: #{attrs_owner}"
      end

      check_transform_tracks!(attrs, attrs_owner, :layout_scale, :scale)
      check_transform_tracks!(attrs, attrs_owner, :layout_rotate, :rotate)
    end

    attrs
  end

  defp check_transform_tracks!(attrs, owner, layout, paint) do
    layout_track = animated_key?(attrs, layout)
    paint_track = animated_key?(attrs, paint)

    if (layout_track and (paint_track or Map.has_key?(attrs, paint))) or
         (paint_track and Map.has_key?(attrs, layout)) do
      raise ArgumentError,
            "#{owner} does not allow layout #{paint}/1 together with Transform.#{paint}/1 when either is animated"
    end
  end

  defp animated_key?(attrs, key) do
    Map.has_key?(Map.get(attrs, :animate_change, %{}), key) or
      Enum.any?([:animate, :animate_enter, :animate_exit], fn animation_key ->
        # All rows own the same fields. Projection can receive an unbuilt list.
        case Map.get(attrs, animation_key) do
          %{keyframes: [first | _]} when is_list(first) ->
            Enum.any?(first, &match?({^key, value} when not is_nil(value), &1))

          %{keyframes: [%{^key => value} | _]} ->
            not is_nil(value)

          _ ->
            false
        end
      end)
  end
end
