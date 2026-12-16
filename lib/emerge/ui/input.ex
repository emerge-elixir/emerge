defmodule Emerge.UI.Input do
  @moduledoc """
  Input element helpers.

  `Emerge.UI.Input` provides interactive element constructors:

  - `text/2` for editable single-line text input
  - `multiline/2` for auto-growing multiline text input
  - `slider/2` for controlled numeric range input
  - `button/2` for button-like interaction around any single child element

  These helpers provide input behavior, not default visuals. Style them with the
  same attrs you would use on other elements, such as `Emerge.UI.Background`,
  `Emerge.UI.Border`, `Emerge.UI.Font`, and `Emerge.UI.Interactive`.

  ## Text Input

  `text/2` builds a single-line text input element. `multiline/2` builds a
  multiline text input that defaults to a one-line minimum height and grows with
  its content when height is omitted.

  Both helpers support native double-click word selection, including Unicode
  word boundaries. Shift-click extends the current selection; ordinary dragging
  selects a character range. Further rapid clicks keep selecting the word (there
  is no separate triple-click line-selection behavior).

  Both helpers are controlled inputs: the second argument supplies the initial
  value and subsequent application-authored changes. Native editing updates the
  live session immediately. Returning an `on_change` value acknowledges that edit
  without moving the cursor or overwriting newer edits; a different application
  value is applied as a replacement.

  On Wayland, input-method composition is visible before commit but does not
  emit `on_change` or replace the application value. Copy, cut and paste use
  the seat clipboard when available; middle-button paste uses the renderer’s
  primary selection. No raw text subscription is required.

  For both text-input helpers, a matching `Emerge.UI.Event.on_key_down/2`
  handler suppresses the default keydown behavior for that input. For example,
  `on_key_down(:a, ...)` suppresses inserting `"a"`, and
  `on_key_down(:enter, ...)` can suppress the default newline insertion in
  `multiline/2`.

  Pair it with `Emerge.UI.Event.on_change/1` when you want to receive updated
  values, and with `Emerge.UI.Event.on_focus/1` or `Emerge.UI.Event.on_blur/1`
  when you care about focus changes.

  Text inputs and sliders own their native selection/drag behavior and reject
  `Emerge.UI.Event.on_drag/1`. Use that helper on custom elements built with
  `Emerge.UI.el/2` instead; native inputs continue to report values through
  `Emerge.UI.Event.on_change/1`.

  ## Buttons

  `button/2` wraps exactly one child element and gives it button-like
  interaction behavior.

  The child can be any element tree, not just `Emerge.UI.text/1`. If you need a
  more complex button body, wrap multiple visual parts in `Emerge.UI.row/2`,
  `Emerge.UI.column/2`, or `Emerge.UI.el/2` and pass that as the one child.

  `button/2` does not apply default styling. A typical button composes
  `Emerge.UI.Event.on_press/1` with visual attrs such as padding, background,
  border radius, and interaction styles.

  ## Examples

  This render function builds a common form layout: a search field above a save
  button.

  ```elixir
  def render(state) do
    column([spacing(16)], [
      Input.text(
        [
          key(:search),
          width(px(240)),
          padding(12),
          Background.color(color(:white)),
          Border.rounded(8),
          Event.on_change(:search_changed)
        ],
        state.query
      ),
      Input.button(
        [
          padding(12),
          Background.color(color(:sky, 500)),
          Border.rounded(8),
          Font.color(color(:white)),
          Event.on_press(:save)
        ],
        text("Save")
      )
    ])
  end
  ```
  """

  alias Emerge.UI.Input.Slider
  alias Emerge.UI.Internal.Builder
  alias Emerge.UI.Internal.Validation

  @typedoc "Input element returned by this module."
  @type t :: Emerge.UI.element()

  @doc """
  Build a single-line text input.

  `value` is the current content shown in the field. The element has no
  children.

  Use `Emerge.UI.Event.on_change/1` to receive updated values and treat the
  second argument as the source of truth for the currently rendered content.

  A matching `Emerge.UI.Event.on_key_down/2` suppresses the default single-line
  edit behavior for that keydown.

  ## Example

  This field keeps its rendered value in `state.query` and emits messages for
  change, focus, and blur.

  ```elixir
  def render(state) do
    Input.text(
      [
        key(:search),
        width(px(240)),
        padding(12),
        Background.color(color(:white)),
        Border.rounded(8),
        Event.on_change(:search_changed),
        Event.on_focus(:search_focused),
        Event.on_blur(:search_blurred)
      ],
      state.query
    )
  end
  ```
  """
  @spec text(Emerge.UI.attrs(), String.t()) :: t()
  def text(attrs, value) do
    {attrs, nearby} = Builder.prepare_attrs!("Input.text/2", attrs)
    value = Validation.validate_binary_string!("Input.text/2", value)

    attrs
    |> Map.put(:content, value)
    |> Builder.build_element(nearby, :text_input, [])
  end

  @doc """
  Build a multiline text input.

  `value` is the current content shown in the field. The element has no
  children.

  `Input.multiline/2` defaults to a minimum height of one text line. When no
  explicit `height(...)` attr is present, it grows vertically to fit its
  wrapped content. `height(content())` also requests content sizing. Use a
  fixed height such as `height(px(80))` to wrap without growing the box.

  Like `Input.text/2`, pair it with `Emerge.UI.Event.on_change/1` and treat the
  second argument as the source of truth for the currently rendered content.

  Up/Down move to the nearest caret position on the adjacent wrapped line.
  Home/End move to the boundaries of the current line. Hold Shift to extend
  the selection. A fixed-height field reveals the caret within its own box;
  this does not change an enclosing scrollport's position.

  Add `scrollbar_y()` to a bounded field to let users read other rows without
  moving the caret. Scrolling stays where the user leaves it until a new edit,
  caret movement or focus change needs to bring the caret back into view.
  `scrollbar_x()` preserves soft wrapping and only scrolls actual horizontal
  overflow. `Emerge.UI.Event.on_scroll/1` reports user scrolling, not automatic
  caret movement.

  By default, both `Enter` and `Shift+Enter` insert a newline.

  A matching `Emerge.UI.Event.on_key_down/2` suppresses the default multiline
  edit behavior for that keydown, including the normal `Enter` newline.

  ## Example

  This notes field auto-grows as its wrapped content expands.

  ```elixir
  def render(state) do
    Input.multiline(
      [
        key(:notes),
        width(fill()),
        padding(12),
        Background.color(color(:white)),
        Border.rounded(8),
        Event.on_change(:notes_changed)
      ],
      state.notes
    )
  end
  ```
  """
  @spec multiline(Emerge.UI.attrs(), String.t()) :: t()
  def multiline(attrs, value) do
    {attrs, nearby} = Builder.prepare_attrs!("Input.multiline/2", attrs)
    value = Validation.validate_binary_string!("Input.multiline/2", value)

    attrs
    |> Map.put(:content, value)
    |> Builder.build_element(nearby, :multiline, [])
  end

  @doc """
  Build a controlled numeric slider.

  `value` supplies the application’s current value. Press or touch the track to
  set the value, then drag to adjust it, even outside the slider. The thumb and
  fill update without a handler. Add `Emerge.UI.Event.on_change/1` to receive
  the new numeric value when it changes.

  A focused slider accepts arrow keys (one step), Page Up/Down (ten steps),
  and Home/End (range endpoints, subject to snapping). For a continuous slider,
  one keyboard step is one percent of its range. A matching focused key binding
  takes precedence.

  Configure the range and visual slots with `Slider.config/1`. Track, filled
  track, and thumb slots are regular Emerge elements. The slider owns track
  widths, so the root `:track` and `:filled_track` elements must not set
  `width(...)`. Even when a track animates its preferred width, its children
  lay out within the travel assigned by the slider.

  ## Example

  ```elixir
  Input.slider(
    [
      width(fill()),
      Slider.config(min: 0, max: 100, step: 5),
      Event.on_change(:volume_changed)
    ],
    state.volume
  )
  ```
  """
  @spec slider(Emerge.UI.attrs(), number()) :: t()
  def slider(attrs, value) do
    {attrs, nearby} =
      Builder.prepare_attrs!("Input.slider/2", attrs, extra_public_attr_keys: [:slider_config])

    {config, attrs} = Map.pop(attrs, :slider_config, %{})
    config = Slider.normalize_config!("Input.slider/2", config, value)

    attrs =
      attrs
      |> Map.put_new(:width, :fill)
      |> Map.put_new(:height, {:px, 32})
      |> Map.put(:slider_min, config.min)
      |> Map.put(:slider_max, config.max)
      |> Map.put(:slider_step, config.step)
      |> Map.put(:slider_value, config.value)

    Builder.build_element(attrs, nearby, :slider, [
      config.track,
      config.filled_track,
      config.thumb
    ])
  end

  @doc """
  Build a button-like element with exactly one child.

  `button/2` is unstyled. Compose it with attrs such as
  `Emerge.UI.Event.on_press/1`, `Emerge.UI.Background.color/1`,
  `Emerge.UI.Border.rounded/1`, and `Emerge.UI.Interactive.mouse_down/1` to get
  the behavior and appearance you want.

  The child can be any element tree. If you need multiple visual pieces inside
  the button, wrap them in a layout element and pass that layout as the one
  child.

  ## Examples

  This is a simple styled action button with pressed feedback.

  ```elixir
  Input.button(
    [
      padding(12),
      Background.color(color(:sky, 500)),
      Border.rounded(8),
      Font.color(color(:white)),
      Event.on_press(:save),
      Interactive.mouse_down([Transform.move_y(1)])
    ],
    text("Save")
  )
  ```

  ```elixir
  # Wrap multiple visual parts in a layout element and pass that layout
  # as the button's single child.
  Input.button(
    [
      padding(10),
      Background.color(color(:slate, 100)),
      Border.rounded(8),
      Event.on_press(:open_menu)
    ],
    row([spacing(8)], [
      text("v"),
      text("Actions")
    ])
  )
  ```
  """
  @spec button(Emerge.UI.attrs(), Emerge.UI.child()) :: t()
  def button(attrs, child) do
    {attrs, nearby, child} = Builder.prepare_single_child!("Input.button/2", attrs, child)
    Builder.build_element(attrs, nearby, :el, [child])
  end
end
