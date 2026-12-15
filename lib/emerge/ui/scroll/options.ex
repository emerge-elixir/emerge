defmodule Emerge.UI.Scroll.Options do
  @moduledoc false
  import Bitwise
  alias Emerge.Engine.AttrValidation
  @parts [:thumb, :track]
  @styles [:visibility, :color, :width, :gap]
  @fields [:deceleration, :rubber_band, :hide_after, :fade] ++
            for(p <- @parts, k <- @styles, do: {p, k})
  @modes [:always, :while_scrolling, :never, :hit_only]
  @rgba %{
    black: 0x000000FF,
    white: 0xFFFFFFFF,
    red: 0xFF0000FF,
    blue: 0x0000FFFF,
    green: 0x00FF00FF,
    cyan: 0x00FFFFFF,
    magenta: 0xFF00FFFF,
    yellow: 0xFFFF00FF,
    orange: 0xFFA500FF,
    purple: 0x800080FF,
    pink: 0xFFC0CBFF,
    gray: 0x808080FF,
    grey: 0x808080FF,
    navy: 0x000080FF,
    teal: 0x008080FF,
    transparent: 0
  }
  @named Map.keys(@rgba)

  def normalize(opts) do
    opts
    |> keywords!()
    |> Enum.flat_map(fn
      {p, v} when p in @parts ->
        fields = if is_atom(v), do: [visibility: v], else: keywords!(v)
        Enum.map(fields, fn {k, value} -> {{p, k}, value} end)

      field ->
        [field]
    end)
    |> Map.new(&validated/1)
  end

  def validate!(map) when is_map(map), do: Enum.each(map, &validated/1)
  def validate!(v), do: invalid!(v)

  defp keywords!(v) do
    if Keyword.keyword?(v) && length(v) == length(Enum.uniq_by(v, &elem(&1, 0))),
      do: v,
      else: invalid!(v)
  end

  defp invalid!(v), do: raise(ArgumentError, "invalid Scroll.config option: #{inspect(v)}")
  defp validated({:deceleration, v} = pair) when v in [:android, :ios], do: pair
  defp validated({:rubber_band, v} = pair) when is_boolean(v), do: pair

  defp validated({k, v} = pair)
       when k in [:hide_after, :fade] and is_integer(v) and v in 0..60_000, do: pair

  defp validated({{p, :visibility}, v} = pair)
       when p in @parts and v in [:always, :while_scrolling, :never], do: pair

  defp validated({{:track, :visibility}, :hit_only} = pair), do: pair
  defp validated({{p, :width}, :auto} = pair) when p in @parts, do: pair

  defp validated({{p, k}, v} = pair)
       when p in @parts and is_number(v) and v <= 3.402_823_4e38 and
              (v == 0 or v >= 1.401_298_464_324_817e-45) and
              ((k == :width and v > 0) or (k == :gap and v >= 0)),
       do: pair

  defp validated({{p, :color}, v} = pair)
       when p in @parts and (v in @named or elem(v, 0) in [:color_rgb, :color_rgba]) do
    AttrValidation.normalize_decorative_value!("Scroll.config", :font_color, v)
    pair
  end

  defp validated(other), do: invalid!(other)

  def encode(map) do
    validate!(map)

    {mask, bytes} =
      Enum.reduce(Enum.with_index(@fields), {0, []}, fn {key, i}, {mask, acc} ->
        case Map.fetch(map, key) do
          {:ok, v} -> {mask ||| 1 <<< i, [acc, pack(key, v)]}
          :error -> {mask, acc}
        end
      end)

    [<<mask::16>>, bytes]
  end

  defp pack(:deceleration, v), do: <<if(v == :ios, do: 1, else: 0)>>
  defp pack(:rubber_band, v), do: <<if(v, do: 1, else: 0)>>
  defp pack(k, v) when k in [:hide_after, :fade], do: <<v::16>>
  defp pack({_, :visibility}, v), do: <<Enum.find_index(@modes, &(&1 == v))>>
  defp pack({_, :color}, {:color_rgb, {r, g, b}}), do: <<r, g, b, 255>>
  defp pack({_, :color}, {:color_rgba, {r, g, b, a}}), do: <<r, g, b, a>>
  defp pack({_, :color}, name), do: <<Map.fetch!(@rgba, name)::32>>
  defp pack({_, :width}, :auto), do: <<0::float-64>>
  defp pack(_, v), do: <<v::float-64>>

  def decode(<<mask::16, rest::binary>>) when mask < 4096 do
    Enum.reduce(Enum.with_index(@fields), {%{}, rest}, fn {key, i}, {map, rest} ->
      if (mask &&& 1 <<< i) == 0 do
        {map, rest}
      else
        {value, tail} = unpack(key, rest)
        validated({key, value})
        {Map.put(map, key, value), tail}
      end
    end)
  end

  defp unpack(:deceleration, <<v, rest::binary>>) when v < 2,
    do: {if(v == 1, do: :ios, else: :android), rest}

  defp unpack(:rubber_band, <<v, rest::binary>>) when v < 2, do: {v == 1, rest}
  defp unpack(k, <<v::16, rest::binary>>) when k in [:hide_after, :fade], do: {v, rest}

  defp unpack({_, :visibility}, <<v, rest::binary>>) when v < 4,
    do: {Enum.fetch!(@modes, v), rest}

  defp unpack({_, :color}, <<r, g, b, a, rest::binary>>), do: {{:color_rgba, {r, g, b, a}}, rest}
  defp unpack({_, :width}, <<0::64, rest::binary>>), do: {:auto, rest}
  defp unpack(_, <<v::float-64, rest::binary>>), do: {v, rest}
end
