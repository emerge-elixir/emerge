defmodule Emerge.UI.Svg do
  @moduledoc "SVG-specific styling attributes"

  @type t :: {:svg_color, Emerge.UI.Color.color() | Emerge.UI.Color.t()}

  @doc """
  Apply a solid or gradient template tint to visible SVG pixels.

  Use this only on `Emerge.UI.svg/2`, including in animations and hover, focus
  or pressed styles. Neither `Emerge.UI.image/2` nor a background can be tinted
  this way, even when the file is an SVG. Tint the SVG itself, not its parent.

  Original RGB is replaced; source alpha is multiplied by tint alpha. Gradients
  span the SVG element's content box, not the cached source raster or each tile.

  `Emerge.UI.Animation.animate_exit/4` starts from the displayed tint. If the
  SVG has no tint, its original colors crossfade into the destination tint.
  A transparent tint hides the artwork instead of restoring its original colors.
  """
  @spec color(Emerge.UI.Color.color() | Emerge.UI.Color.t()) :: t()
  def color(c), do: {:svg_color, c}
end
