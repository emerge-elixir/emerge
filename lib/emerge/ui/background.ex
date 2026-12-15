defmodule Emerge.UI.Background do
  require Emerge.Docs.Examples

  alias Emerge.Docs.Examples
  alias Emerge.Engine.AttrValidation

  Examples.external_resources(~w(ui-background-overview))

  @moduledoc """
  Background styling attributes.

  Backgrounds are decorative. They paint behind an element's content but do not
  affect layout, sizing, or child measurement.

  Use:

  - `color/1` for solid fills or linear gradients from `Emerge.UI.Color.gradient/2`
  - `image/1` and `image/2` for background images

  ## Inline paragraph wrappers

  `color/1` also paints inline `el(attrs, text(...))` wrappers in paragraphs,
  including solid, translucent and gradient fills. Each wrapped line segment
  gets its own background, clipped to its border radius, behind text and inset
  shadows but over outer shadows/glow. Opaque black hides the interior shadow;
  a transparent fill reveals it.

  Backgrounds are not inherited. A wrapper without an explicit color background
  emits no background draw, whether or not it has a shadow. Inline background
  images are not supported.

  ## Background Images

  `Background.image/2` decorates an existing element frame. It does not create
  an image element and it does not derive size from the source image. Use
  `Emerge.UI.image/2` when the image itself is the content element.

  A block can have both a file background and foreground media. The background
  covers the whole frame, including padding. Its fit is independent of the
  foreground's `image_fit/1`, and `Emerge.UI.Svg.color/1` tints only the
  foreground SVG. File backgrounds on inline paragraph spans are rejected.

  Background image fit modes are:

  - `:cover` - fill the frame and crop if needed
  - `:contain` - fit entirely inside the frame without cropping
  - `:repeat` - tile on both axes
  - `:repeat_x` - tile on the X axis only
  - `:repeat_y` - tile on the Y axis only

  `Emerge.UI.image_fit/1` applies to foreground images, SVGs and video and accepts
  `:contain` and `:cover`. Background images additionally support the repeat
  modes above.

  Backgrounds follow the element shape, so rounded corners from
  `Emerge.UI.Border.rounded/1` and `Emerge.UI.Border.rounded_each/4` also clip
  background painting.

  For color helpers, see `Emerge.UI.Color`. `Background.image/2` accepts file
  sources, not encoded bytes.

  ## Examples

  This column shows the three main background styles side by side: a solid
  panel, a decorative gradient block, and an image-backed hero surface.

  #{Examples.code_block!("ui-background-overview")}

  Rendered result:

  #{Examples.image_tag!("ui-background-overview", "Rendered background styling overview")}
  """

  @type color_value :: Emerge.UI.Color.color() | Emerge.UI.Color.t()
  @type fit :: :contain | :cover | :repeat | :repeat_x | :repeat_y
  @type image_background :: {:image, Emerge.UI.file_source(), fit()}
  @type image_options :: keyword()
  @type t :: {:background, color_value() | image_background()}

  @doc """
  Set a solid or gradient background color.

  Accepts plain named colors like `:black` and normalized color tuples from
  `Emerge.UI.Color`, including `Emerge.UI.Color.gradient/2`.

      Background.color(gradient([color(:sky, 400), color(:violet, 500)], 30))

  ## Example

  This creates a small status pill with a solid green fill and white text.

  ```elixir
  el(
    [
      padding(12),
      Background.color(color(:emerald, 600)),
      Border.rounded(8),
      Font.color(color(:white))
    ],
    text("Saved")
  )
  ```
  """
  @spec color(color_value()) :: t()
  def color(c), do: {:background, c}

  @doc """
  Set a background image on the element frame.

  Accepts a file source (`Emerge.UI.file_source()`). The default fit is
  `:cover`.

  Unlike `Emerge.UI.image/2`, this is decorative and does not create a content
  image element. Background images also support tiling via `:repeat`,
  `:repeat_x`, and `:repeat_y`.

  ## Example

  This shows the difference between the default `:cover` behavior and an
  uncropped `:contain` background image.

  ```elixir
  column([spacing(12)], [
    el(
      [
        width(px(320)),
        height(px(180)),
        Background.image("images/hero.jpg"),
        Border.rounded(16)
      ],
      none()
    ),
    el(
      [
        width(px(320)),
        height(px(120)),
        Background.image("images/logo.png", fit: :contain),
        Border.rounded(16)
      ],
      none()
    )
  ])
  ```
  """
  @spec image(Emerge.UI.file_source()) :: t()
  @spec image(Emerge.UI.file_source(), image_options()) :: t()
  def image(source, opts \\ []) do
    fit =
      case Keyword.get(opts, :fit, :cover) do
        :contain -> :contain
        :cover -> :cover
        :repeat -> :repeat
        :repeat_x -> :repeat_x
        :repeat_y -> :repeat_y
        _ -> :cover
      end

    file_image(source, fit)
  end

  @doc """
  Set a background image that fits without cropping.

  Sugar for `image(source, fit: :contain)`.

  ## Example

  This is useful for logos or illustrations that should remain fully visible
  inside the frame.

  ```elixir
  el(
    [
      width(px(220)),
      height(px(120)),
      Background.uncropped("images/logo.png"),
      Border.rounded(12)
    ],
    none()
  )
  ```
  """
  @spec uncropped(Emerge.UI.file_source()) :: t()
  def uncropped(source), do: file_image(source, :contain)

  @doc """
  Tile a background image on both axes.

  Sugar for `image(source, fit: :repeat)`.

  ## Example

  This repeats a small pattern image in both directions to create a textured
  surface.

  ```elixir
  el(
    [
      width(px(240)),
      height(px(120)),
      Background.tiled("images/pattern.svg"),
      Border.rounded(12)
    ],
    none()
  )
  ```
  """
  @spec tiled(Emerge.UI.file_source()) :: t()
  def tiled(source), do: file_image(source, :repeat)

  @doc """
  Tile a background image on the X axis.

  Sugar for `image(source, fit: :repeat_x)`.

  ## Example

  This repeats a decorative pattern across the width while keeping the height
  bounded by the host element.

  ```elixir
  el(
    [
      width(px(240)),
      height(px(80)),
      Background.tiled_x("images/pattern.svg"),
      Border.rounded(12)
    ],
    none()
  )
  ```
  """
  @spec tiled_x(Emerge.UI.file_source()) :: t()
  def tiled_x(source), do: file_image(source, :repeat_x)

  @doc """
  Tile a background image on the Y axis.

  Sugar for `image(source, fit: :repeat_y)`.

  ## Example

  This repeats a decorative pattern down the height while keeping the width
  bounded by the host element.

  ```elixir
  el(
    [
      width(px(120)),
      height(px(200)),
      Background.tiled_y("images/pattern.svg"),
      Border.rounded(12)
    ],
    none()
  )
  ```
  """
  @spec tiled_y(Emerge.UI.file_source()) :: t()
  def tiled_y(source), do: file_image(source, :repeat_y)

  defp file_image(source, fit) do
    {:background, {:image, AttrValidation.validate_file_source!("background image", source), fit}}
  end
end
