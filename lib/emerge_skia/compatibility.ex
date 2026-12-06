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
    on_mouse_down: "Event.on_mouse_down/1",
    on_mouse_up: "Event.on_mouse_up/1",
    on_mouse_enter: "Event.on_mouse_enter/1",
    on_mouse_leave: "Event.on_mouse_leave/1",
    on_mouse_move: "Event.on_mouse_move/1",
    mouse_over: "Interactive.mouse_over/1",
    focused: "Interactive.focused/1",
    mouse_down: "Interactive.mouse_down/1",
    animate_change: "Animation.change/3",
    animate: "Animation.animate/4",
    animate_enter: "Animation.animate_enter/4",
    animate_exit: "Animation.animate_exit/4",
    virtual_key: "Event.virtual_key/1",
    font_letter_spacing: "Font.letter_spacing/1",
    font_word_spacing: "Font.word_spacing/1"
  ]
  @omitted Keyword.keys(@attributes)
  @kinds [:slider, :video]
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
      {projected, ctx} = visit(tree, %{seen: MapSet.new(), count: 0, warnings: 0}, 0, false)
      warn(r, ctx.warnings)
      # An initially absent viewport has no draw. A skipped root, on the
      # other hand, should present a blank frame even on the first upload.
      projected || Emerge.UI.none()
    else
      tree
    end
  end

  def project(_renderer, tree), do: tree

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
  defp description(:slider), do: "skipping unsupported Input.slider/2 subtree"
  defp description(:video), do: "skipping unsupported video/2 subtree"
  defp description(key), do: "skipping unsupported #{Keyword.fetch!(@attributes, key)} attribute"

  defp visit(%Element{} = e, ctx, depth, hidden?) do
    if depth > 512 or ctx.count >= 1_000_000,
      do: raise(ArgumentError, "tree exceeds depth or node limit")

    if depth == 0 && Map.has_key?(e.attrs, :animate_exit),
      do: raise(ArgumentError, "animate_exit is not allowed on the viewport root")

    tag = Patch.kind_tag!(e.type)
    ctx = claim(%{ctx | count: ctx.count + 1}, e.key)
    check_shape!(e.type, e.children)
    {attrs, mask} = attributes(e)

    {hidden?, warnings} =
      cond do
        hidden? -> {true, ctx.warnings}
        e.type in @kinds -> {true, ctx.warnings ||| Map.fetch!(@bits, e.type)}
        true -> {false, ctx.warnings ||| mask}
      end

    ctx = %{ctx | warnings: warnings}
    if hidden?, do: validate_hidden!(e, tag, attrs)
    {children, ctx} = edges(e.children, ctx, depth, hidden?, :child)
    {nearby, ctx} = edges(e.nearby, ctx, depth, hidden?, :nearby)
    {if(!hidden?, do: %{e | attrs: attrs, children: children, nearby: nearby}), ctx}
  end

  defp claim(ctx, nil), do: ctx

  defp claim(ctx, key) do
    if MapSet.member?(ctx.seen, key),
      do: raise(ArgumentError, "duplicate explicit key: #{inspect(key)}")

    %{ctx | seen: MapSet.put(ctx.seen, key)}
  end

  defp edges([], ctx, _, _, _), do: {[], ctx}

  defp edges(items, ctx, depth, hidden?, group) do
    {rev, ctx, _, _} =
      Enum.reduce(items, {[], ctx, nil, 0}, fn item, {acc, ctx, mode, n} ->
        if n >= 65_535, do: raise(ArgumentError, "too many children or nearby mounts")
        {slot, e} = edge(group, item)
        keyed = not is_nil(e.key)

        if mode != nil and mode != keyed,
          do: raise(ArgumentError, "mixed keyed and unkeyed #{group} siblings")

        {child, ctx} = visit(e, ctx, depth + 1, hidden?)

        acc =
          cond do
            is_nil(child) -> acc
            group == :child -> [child | acc]
            true -> [{slot, child} | acc]
          end

        {acc, ctx, keyed, n + 1}
      end)

    {Enum.reverse(rev), ctx}
  end

  defp edge(:child, %Element{} = e), do: {:child, e}

  defp edge(:nearby, {slot, %Element{} = e}) do
    Nearby.slot_tag(slot)
    {slot, e}
  end

  defp check_shape!(:slider, [_, _, _]), do: :ok
  defp check_shape!(:slider, _), do: raise(ArgumentError, "slider requires three slots")

  defp check_shape!(k, [_ | _]) when k in [:none, :image, :text, :text_input, :multiline, :video],
    do: raise(ArgumentError, "leaf has children")

  defp check_shape!(:el, [_, _ | _]), do: raise(ArgumentError, "El supports at most one child")
  defp check_shape!(_, children) when is_list(children), do: :ok

  defp attributes(%{attrs: attrs, type: kind}) do
    {kept, mask} =
      Enum.reduce(attrs, {attrs, 0}, fn
        {key, val}, {kept, mask} when key in @omitted ->
          Validation.validate_omitted!(key, val)
          {Map.delete(kept, key), mask ||| Map.fetch!(@bits, key)}

        {:font, f}, {kept, mask} when f not in @bundled ->
          name = if is_atom(f) and not is_nil(f), do: Atom.to_string(f), else: f

          unless is_binary(name) and byte_size(name) in 1..65_535 and String.valid?(name),
            do: raise(ArgumentError, "invalid font family")

          {Map.put(kept, :font, :default), mask ||| @bits.custom_font}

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

          {Patch.kind_tag!(:none), Map.drop(attrs, [:video_target, :image_fit])}

        %{
          type: :slider,
          attrs: %{slider_min: min, slider_max: max, slider_step: step, slider_value: v},
          children: [track, filled, _]
        }
        when is_number(min) and is_number(max) and max > min and is_number(step) and step >= 0 and
               is_number(v) and v >= min and v <= max ->
          if Map.has_key?(track.attrs, :width) or Map.has_key?(filled.attrs, :width),
            do: raise(ArgumentError, "slider owns track width")

          if Map.has_key?(attrs, :on_change),
            do: Validation.validate_omitted!(:on_change, attrs.on_change)

          Validation.validate_attr_conflicts!(attrs, "Input.slider/2")

          {Patch.kind_tag!(:column),
           Map.drop(attrs, [:slider_min, :slider_max, :slider_step, :slider_value, :on_change])}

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
