defmodule Emerge.UI.Transform do
  require Emerge.Docs.Examples

  alias Emerge.Docs.Examples

  Examples.external_resources(~w(
      ui-transform-translate
      ui-transform-rotate-scale
      ui-transform-alpha
      ui-transform-slot-vs-visual
    ))

  @moduledoc """
  Transform and opacity helpers.

  `Emerge.UI.Transform` changes how an element is painted without changing how a
  row, column, or generic container measures and places that element.

  Use:

  - `move_x/1` and `move_y/1` to offset the painted element in logical pixels
  - `rotate/1` to turn an element around its center
  - `scale/1` to grow or shrink an element around its center
  - `alpha/1` to reduce opacity for the rendered element subtree

  ## Layout vs Paint

  Transforms do not reserve extra layout space. The element keeps its normal
  layout slot, then the transform is applied when rendering.

  You can use both kinds of transform on one element. For example:

  ```elixir
  el(
    [
      width(px(60)), height(px(20)), Background.color(:blue),
      rotate(90), Transform.rotate(-90),
      Interactive.mouse_down([Transform.scale(0.9)])
    ],
    none()
  )
  ```

  Layout reserves 20×60. The two rotations cancel visually, so the box is
  painted upright at 60×20 around the same center. Pressing it shrinks the
  painted box without moving its siblings. Likewise, `Emerge.UI.scale/1`
  scales layout first and `Transform.scale/1` then scales the painted result.

  An interaction style replaces the corresponding paint value, not the
  layout value. Animation tracks still cannot combine layout and paint
  versions of the same transform on one element.

  ## Interaction

  Pointer hit testing follows the transformed shape that the user sees on screen,
  not the pre-transform slot. Hover, press, and move handlers stay attached to
  the painted result.

  ## Opacity

  `alpha/1` affects the rendered element subtree. Background, border, text,
  images, and children all inherit that opacity while layout stays unchanged.

  ## Examples

  Translation moves the painted element while the row still keeps its original
  slot:

  #{Examples.code_block!("ui-transform-translate")}

  #{Examples.image_tag!("ui-transform-translate", "Rendered translated transform example")}

  Rotation and scale both happen around the element center:

  #{Examples.code_block!("ui-transform-rotate-scale")}

  #{Examples.image_tag!("ui-transform-rotate-scale", "Rendered rotate and scale transform example")}

  Opacity is useful for de-emphasized branches without changing layout:

  #{Examples.code_block!("ui-transform-alpha")}

  #{Examples.image_tag!("ui-transform-alpha", "Rendered alpha transform example")}

  The faint outline below marks the original slot. The transformed card is what
  the user sees and what pointer hit testing follows:

  #{Examples.code_block!("ui-transform-slot-vs-visual")}

  #{Examples.image_tag!("ui-transform-slot-vs-visual", "Rendered layout slot versus transformed visual example")}
  """

  @type numeric_attr ::
          {:move_x, number()}
          | {:move_y, number()}
          | {:rotate, number()}
          | {:scale, number()}
          | {:alpha, number()}

  @type t :: numeric_attr()

  @doc """
  Move the subtree and its hit targets on the X axis.

  Positive values move right. Negative values move left. The layout slot does
  not move.

  ## Example

  ```elixir
  el(
    [
      width(px(120)),
      height(px(64)),
      Transform.move_x(18),
      Background.color(color(:sky, 600)),
      Border.rounded(12),
      Font.color(color(:white))
    ],
    text("Shifted")
  )
  ```
  """
  @spec move_x(number()) :: {:move_x, number()}
  def move_x(value) when is_number(value), do: {:move_x, value}

  @doc """
  Move the subtree and its hit targets on the Y axis.

  Positive values move down. Negative values move up. The layout slot does not
  move.

  ## Example

  A subtle downward nudge is useful for pressed or resting floating-card states.

  ```elixir
  el(
    [
      width(px(120)),
      height(px(64)),
      Transform.move_y(6),
      Background.color(color(:emerald, 600)),
      Border.rounded(12),
      Font.color(color(:white))
    ],
    text("Lowered")
  )
  ```
  """
  @spec move_y(number()) :: {:move_y, number()}
  def move_y(value) when is_number(value), do: {:move_y, value}

  @doc """
  Rotate the subtree and its hit targets in degrees around the element's center.

  The parent reserves the same layout slot before and after rotation.
  An exit starts at the displayed angle (0 if absent) and preserves full
  turns. For example, 360 to 720 degrees makes one complete turn.

  ## Example

  ```elixir
  image([width(px(140)), Transform.rotate(-8)], "images/photo.jpg")
  ```
  """
  @spec rotate(number()) :: {:rotate, number()}
  def rotate(value) when is_number(value), do: {:rotate, value}

  @doc """
  Scale the subtree and its hit targets uniformly around the element's center.

  `1.0` keeps the original size, values above `1.0` enlarge, and values between
  `0.0` and `1.0` shrink. An exit starts at the displayed scale, or `1.0`
  if no scale was set.

  ## Example

  ```elixir
  svg([height(px(24)), Transform.scale(1.5)], "icons/check.svg")
  ```
  """
  @spec scale(number()) :: {:scale, number()}
  def scale(value) when is_number(value), do: {:scale, value}

  @doc """
  Set opacity for the rendered element subtree.

  Use values between `0.0` and `1.0`, where `0.0` is fully transparent and
  `1.0` is fully opaque. Opacity does not move or disable a click target.

  ## Example

  This dims the whole card, including its text and border.

  ```elixir
  el(
    [
      padding(12),
      Transform.alpha(0.45),
      Background.color(color(:white)),
      Border.rounded(12),
      Border.width(1),
      Border.color(color(:slate, 200))
    ],
    text("Archived")
  )
  ```
  """
  @spec alpha(number()) :: {:alpha, number()}
  def alpha(value) when is_number(value), do: {:alpha, value}
end
