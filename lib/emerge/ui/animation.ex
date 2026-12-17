defmodule Emerge.UI.Animation do
  @moduledoc """
  Animation helpers for declarative runtime transitions.

  ## Basics

  Animation keyframes are written with ordinary Emerge attrs. When written
  inline, keyframes are attr lists such as
  `[Transform.move_x(-40), Transform.alpha(0.0)]`. Maps are also accepted when
  building specs programmatically.

  Each animation spec needs:

  - at least 2 non-empty keyframes
  - a positive duration in milliseconds
  - a curve: `:linear`, `:ease_in`, `:ease_out`, or `:ease_in_out`
  - an optional repeat: `:once`, `:loop`, or a positive integer

  A positive integer runs that many times and then clamps to the last keyframe.
  Enter animations don't hold their last keyframe; see "Animate Enter".

  These examples assume `use Emerge.UI`.

  ## Keyframes

  Every keyframe must use the same attribute set throughout the animation.
  Width and height accept pixels, content, fill and weighted fill; other attrs must stay compatible.

  `spacing/1` and `spacing_xy/2` describe one gap. In a keyframe list, the last
  non-nil declaration wins, just as in an ordinary attribute list. A map has
  no declaration order, so use only one of the two keys. You can animate from
  `spacing(-4)` to `spacing_xy(8, 12)`; the first gap means `{-4, -4}`.

  Examples:

  - widths/heights can animate between pixels, content, fill and weighted fill
  - `min/2` and `max/2` remain static layout expressions and cannot be animation endpoints
  - `padding(8)` can animate to `padding(16)`. Only `animate_exit/4` can also
    mix uniform and per-side padding in the same animation
  - solid backgrounds can animate to other solid backgrounds
  - background, border, font and SVG tint gradients with matching stop counts
    interpolate colors and angles. `animate_exit/4` also supports different
    stop counts by crossfading the gradients
  - regular animations can mix named, RGB and RGBA colors in solid paint,
    gradients, SVG tints and shadows even with more than 32 keyframes
  - `animate/4` can change font size, letter and word spacing, and a solid or
    gradient font color together. Inherited text rewraps and editor carets
    follow the sampled metrics. An interaction color replaces only the ink
  - layout containers and editors can also animate font size and spacing
    together with solid box colors, paint transforms and opacity
  - compatible gradients and shadows can share a regular spec with padding,
    border widths, rounded corners, spacing, paint transforms and opacity.
    On layout containers and editors, they can also share the spec with font metrics.
    An SVG tint can move, turn, scale and fade with its artwork
  - `el/2` can animate pixel width and height together with gradients and
    shadows. Text wraps and siblings move as the box resizes
  - hover, focus and press can change opacity or solid colors during regular
    paint animations. A solid color temporarily replaces a background, border
    or font gradient. Clearing the state reveals the current animation frame
  - a regular animation can move, turn, scale or fade a box with a file
    background. Keep the same source and fit across keyframes. Only exits
    can mix that file with solid colors and gradients
  - keep the same number of shadows and glows (up to 255 per stack) in each
    keyframe except with `animate_exit/4`, which fades unmatched shadows in or out

  ## Animate

  `animate/4` runs during normal retained updates. Use it for looping motion
  and other ongoing transitions. Images, SVGs, videos, text inputs, multiline
  inputs and sliders can animate translation, rotation, scale, opacity,
  shadows and solid or gradient background, border and font colors together.
  Paint transforms move the visible control and its hit targets without
  reallocating its layout slot. Font color affects text, not the pixels of a
  media source.

  On supported tracks, `Emerge.UI.Interactive` styles temporarily override
  animated solid colors and opacity, including during `animate_enter/4`.
  Removing a style reveals the current value without restarting the animation.

      el(
        [
          Animation.animate(
            [
              [Transform.move_x(-60), Transform.alpha(0.4)],
              [Transform.move_x(60), Transform.alpha(1.0)],
              [Transform.move_x(-60), Transform.alpha(0.4)]
            ],
            3000,
            :linear,
            :loop
          ),
          Background.color(color(:teal, 400)),
          Border.rounded(12),
          padding(10)
        ],
        text("Looping")
      )

  ## Animate Enter

  `animate_enter/4` starts when an element first mounts. It does not start if
  it is added later to an already retained node.

  The enter spec is captured at mount time, so changing it later does not
  affect the currently running enter animation. Layout containers, images,
  SVGs, videos, text inputs, multiline inputs and sliders can enter with paint
  translation, rotation, scale, opacity and solid background, border or font
  colors. The painted box, including its children and hit targets, moves
  without changing the space allocated to siblings.

  When an enter animation finishes, the element renders with its plain attrs
  again. To end on a different value, set it as a plain attr too.

  If both `animate_enter/4` and `animate/4` are present, the regular animation
  waits for the enter animation to finish and then starts from zero progress.
  All fields of the regular animation start together when the entrance release
  frame is installed. A sibling with a longer animation keeps its own deadline
  and does not delay this handoff.

      el(
        [
          Animation.animate_enter(
            [
              [Transform.move_y(20), Transform.alpha(0.0)],
              [Transform.move_y(0), Transform.alpha(1.0)]
            ],
            180,
            :ease_out
          )
        ],
        text("Entering")
      )

  ## Animate Exit

  `animate_exit/4` starts when an element is removed from the tree. Emerge
  keeps rendering the element until the exit animation finishes.

  `animate_exit/4` must use `:once` and is not allowed on the viewport root.
  A departing subtree is a visual ghost: its last displayed controls, labels,
  and Nearby content can fade or move together, but none take input. The
  ghost keeps its place in layout or overlay order until its last exit frame
  is displayed. A container with a bounded pixel width or height can shrink
  on exit; siblings follow its sampled extent without restoring its input. A
  retained child moved elsewhere remains live at its new site.

  `Emerge.UI.scale/1` exits from the last displayed local scale, or 1 if
  absent. The starting scale and all keys must be between 1/65,536 and
  65,536 inclusive. Layout updates at each sample: text can rewrap and
  siblings move. Font sizes declared inside the exiting subtree scale with
  it; sizes inherited from above do not. Don't combine this animation with
  `Transform.scale/1` on the same element.

  `Emerge.UI.rotate/1` exits from the displayed layout angle, or 0° if
  absent. A turn from 360° to 720° makes one full revolution. On a container,
  you can animate pixel dimensions (0–65,536 px) and `Emerge.UI.scale/1`
  in the same exit keyframes, but not `Transform.rotate/1`.

  Both dimensions can follow the contents. Leave width and height out of
  the keyframes. Changes to padding, spacing, font metrics and layout scale
  resize the box before it turns. For example, a 30×10 badge with `padding(4)`
  measures 38×18 and occupies 18×38 at 90°.

  To let the height follow the contents, omit the height or use
  `height(content())` and leave height out of the keyframes. A paragraph
  that narrows while turning rewraps at each new width. At 90°, the space
  it takes across a row is the height of those lines, including any insets.
  To animate height explicitly, declare it in pixels.

  With a pixel height, you can leave width out of the keyframes
  and use `width(content())`. For example, a wrapped column that gets
  shorter may need more columns, making it wider before rotation. Omitting
  the width keeps the usual automatic sizing. For example, a column with
  a direct child requesting fill width can take the available width.

  Dimensions left out of the keyframes keep their displayed sizing rules,
  including `fill()`, `fill(n)` and `min/2` or `max/2` bounds. The parent
  shares space as usual at each sample. In a fixed-width row, a child with
  `width(min(content(), fill(2)))` that receives 34 px of width and has a
  height of 8 px still uses its 34 px share at 90°, even though the turned
  box is only 8 px wide. In a column the next child starts below the turned
  box. Avoid circular sizing: if the parent's width depends on the very
  share that the rotation would change, give the parent a fixed width.

  A row can supply `height(fill())` and a column can supply `width(fill())`.
  The child follows the parent's current inner size, even if it changes
  during the exit. A 20 px wide child filling
  a 40 px high row occupies 40×20 at 90°. Scaling the child to 2× then gives
  40×40 because the filled height already comes from the parent.
  `height(fill(2))` still receives 40 px, not 80 px. As in ordinary
  layout, weights divide space only along the parent's main axis.

  To turn a paragraph with `width(fill())` and `height(content())` in a
  column, leave both dimensions out of the keyframes. The paragraph rewraps
  at the current column width before turning. If it measures 120×36, it
  occupies 36×120 at 90°. Likewise, a wrapped column filling a row's height
  repacks at that height before turning.

  Halfway through a linear exit from 20×10 at 0° to 40×10
  at 90°, children lay out inside a 30×10 box. At 45° it occupies about
  28.3×28.3 pixels in the parent. A row sibling can move right and then
  left even as the local width keeps growing. If the exit changes size
  without specifying an angle, it keeps the last displayed angle.

  `Transform.rotate/1` and `Transform.scale/1` exit from the last displayed
  angle and scale, or from 0 degrees and 1 if absent. Rotation preserves
  direction and full turns: 360 to 720 degrees makes one complete turn.
  Both transform the subtree around the center of its current box without
  changing its layout slot. Don't combine a paint rotation exit with layout
  rotation, or a paint scale exit with layout scale.

  `Background.color/1` and `Border.color/1` can exit separately or together.
  Each starts from its last displayed paint, including a hover color or an
  interrupted animation, or from transparent if absent. Include each field
  in the first key, but only the later keys supply destinations.

  A border color exit alone keeps the displayed border widths, style and
  corners. Set a width on the element to make the border visible. Changing
  its color alone never creates a border or changes the space available to
  children.

  Spacing exits start from the last displayed horizontal and vertical gaps,
  or zero when absent. Mix `spacing/1` and `spacing_xy/2` to animate each
  axis independently. Negative gaps can overlap children without changing
  their paint order. Wrapped layouts use the sampled gaps to choose breaks.
  Where `space_evenly/0` is active, it still distributes the remaining room
  on the main axis after those breaks are chosen.

  Padding exits start from the last displayed padding, or zero if absent.
  You can mix `padding/1`, `padding_xy/2` and `padding_each/4`. Each side
  changes independently. For example, exiting from `padding_xy(12, 4)` to
  `padding(0)` leaves 6 pixels on each horizontal side and 2 on each
  vertical side halfway through a linear exit. Border widths stay the same
  unless you include them in the keyframes too.

  Border width exits start from the displayed widths, or zero when absent.
  Mix `Border.width/1` and `Border.width_each/4` to animate the top, right,
  bottom and left edges independently. Each width adds to the current
  padding on that side. Fixed boxes keep their outer size and give children
  the remaining space. Content-sized boxes can grow or shrink, moving their
  siblings.
  Width reserves space even without a border color. To change both width
  and color, include both in every keyframe.

  Corner exits start from the displayed radii, or square corners if absent.
  You can mix `Border.rounded/1` and `Border.rounded_each/4` on exit. Each
  corner changes independently, in top-left, top-right, bottom-right and
  bottom-left order. Backgrounds, borders, shadows and rounded image clips
  follow the corners without changing the box's layout.

  Shadow exits start with the displayed shadows, or none. Emerge pairs
  outer shadows (including glows) in declaration order, then pairs inner
  shadows the same way. Each pair changes offset, blur, size and color
  together. Extra shadows fade in or out without fading the box. For
  example, changing a single outer shadow to an inner shadow fades the
  outer one out while the inner one appears.

  On layout containers, text and text inputs, `Font.size/1`,
  `Font.letter_spacing/1` and `Font.word_spacing/1` can exit separately,
  together or alongside `Font.color/1`. Each starts from its displayed
  value, even when inherited. With no declaration, size starts at 16 and
  spacing at zero. Both spacings can be negative. Text rewraps as the
  metrics change. Descendants keep any values they set themselves.

  `Font.color/1` exits start from the displayed text color or gradient, even
  when inherited. With no color anywhere in the parent chain, text starts
  black. Descendants with their own font color keep it. Font, background and
  border colors can share one exit animation.

  On `svg/2`, `Svg.color/1` starts from the displayed tint. If the SVG is
  untinted, its original colors crossfade into the second key's tint. Only
  the visible artwork is tinted, not its background or border.

  When exiting between gradients with matching stop counts, the colors and
  angle change together. With different counts, the two gradients crossfade
  instead. A solid color blends with every stop of a gradient, keeping its
  angle. Use 2 to 256 stops per gradient.

  A file background can crossfade to a solid color or a gradient in either
  direction. The gradient spans the whole box, including transparent pixels
  and gaps around a `:contain` image. The child and border stay visible.
  Use the same file and fit throughout.

      Animation.animate_exit(
        [[Background.color(gradient([:blue, :cyan]))], [Background.uncropped("images/logo.svg")]],
        250,
        :linear
      )

  A destination file loads while the element is mounted. Removal freezes
  the image state from the last displayed frame, so a late load cannot
  replace it during the exit.

      el(
        [
          Animation.animate_exit(
            [
              [Transform.alpha(1.0)],
              [Transform.alpha(0.0)]
            ],
            120,
            :linear
          )
        ],
        text("Leaving")
      )

  ## Animatable Attrs

  Animation keyframes support these public attr families:

  - layout: `width/1`, `height/1`, `padding/1`, `padding_each/4`, `spacing/1`, `spacing_xy/2`
  - background: `Background.*`
  - border: `Border.rounded/1`, `Border.rounded_each/4`, `Border.width/1`,
    `Border.width_each/4`, `Border.color/1`, `Border.shadow/1`, `Border.glow/2`
  - font and svg color: `Font.size/1`, `Font.color/1`, `Font.letter_spacing/1`,
    `Font.word_spacing/1`, `Svg.color/1` (only on `svg/2`, not `image/2` or a background)
  - layout-aware transforms: `Emerge.UI.scale/1`, `Emerge.UI.rotate/1`
  - paint-only transforms: `Transform.move_x/1`, `Transform.move_y/1`,
    `Transform.rotate/1`, `Transform.scale/1`, `Transform.alpha/1`

  Other attrs, such as events, alignment, and font family/style/weight helpers,
  are not animatable.

  ## Layout

  Animation overlays are applied before measurement and layout each frame.

  That means animated layout attrs such as `width/1`, `height/1`, `padding/1`,
  `spacing/1`, `scale/1`, and `rotate/1` participate in relayout. The first
  keyframe also establishes the initial layout state before any animation time
  has elapsed.

  For example, a fixed-size Column in a Row can animate from `scale(1)` to
  `scale(2)`: its follower moves as the Column grows, and clicks on its children
  still report child-local coordinates. Descendants use ordinary layout at the sampled scale: paragraphs rewrap
  at their new width, and editor picks follow their installed glyph positions. A paint-only transform, by contrast,
  leaves the follower in place.

  Dimension transitions interpolate native resolved allocation, not fill weights.
  Related finite geometry owners keep their own clocks; an early finisher holds
  its allocation until their group can release together. Loops are not finite
  waiters. Text, images, scroll clipping and hit regions follow the real layout.

  A nested Row or Column can animate between two fill weights alongside a
  passive fill sibling in a fixed lane of the same orientation. The renderer
  resolves each weight before interpolating. In 600px, `fill(1)` to `fill(3)`
  beside `fill()` gives 300px to 450px, with 375px at linear halfway.

  A Slider can animate its pixel width or height. Its two rails may animate
  width from pixels to fill without declaring a static width. The Slider still
  imposes the full travel and the current value’s fraction of that travel.

  A WrappedRow, Column, Paragraph or TextColumn of fixed pixel cells, alone
  in a fixed-width Row, can alternate pixel and fill width keys while changing
  height between pixels and `content()`. A Slider with fixed-height rails and
  a fixed-size thumb can do the same. Put the change on the moving child,
  or give the child `height(content())` and put the change on the Row.
  Except for Column, you can also swap width and height in this pattern.

  As cells wrap, the height target follows the natural height at the current
  width without restarting either clock. After the change finishes, height
  follows content immediately. An explicit retarget starts from the last
  displayed size when the replacement frame is installed. A failed or
  discarded frame spends none of the new duration.

  A two-key animation can take both pixel dimensions of an El to `fill()`
  together in a fixed Row or Column, alone or with a passive fill sibling.
  The linear parent can itself animate from pixels to viewport fill, or
  once to content. Use an unpadded, untransformed pair without a gap.
  Moving the El preserves elapsed time and resolves both dimensions against
  the new parent, not the last displayed parent.

  In a two-cell lane, a finite pixel-to-fill cell can run beside a looping
  pixel-to-fill cell while the lane animates its pixel extent. A rotated or
  scaled finite cell needs a fixed pixel cross size. A rotated loop can
  animate that cross size in pixels in the same two rows. Sibling charges
  use the projected box; input stays local to the installed drawing.

  A fixed Row or Column can also contain one finite pixel-to-fill cell and
  two looping pixel-to-fill cells. The loops can have different periods and
  fill weights. They split their targets after paying the finite cell once.
  When it finishes, that cell takes the space left by the two current loop
  samples. Neither loop restarts at the other’s boundary.

  In a wrapped Row with an independent pixel or fill width, once-only width
  tracks on empty cells can go from pixels to plain or weighted fill. They divide
  the destination line after paying gaps, passive widths, minima and caps. A sole
  pixel-to-fill track may loop beside passive siblings or finite width tracks.
  When fitting the loop, freeze the finite widths; when fitting the finite
  tracks, freeze the loop width. Those destinations need not wrap on the same
  line. Ordinary layout places the actual sampled widths. A fixed-height image with content width
  contributes its current width, including padding. Requesting a replacement
  doesn't change its share until a different width is bound. A single-line
  `text/1` or a content-width box around it contributes its measured outer width. Editing the label
  or its inherited font can move a sibling to another line without restarting
  either animation. An equal-width edit changes the ink, not the fill targets.

  A child takes the space its parent allocates **now**, not the space that
  was available when its animation started. In supported nested `px → content()`
  runs, a direct looping size leaf contributes its first pixel key to the
  parent’s content target. Later samples or wraps do not retarget the parent.
  For example, a Row going from 200px to content around a `40px → fill()`
  loop finishes at 40px. With the Row halfway (120px) and the child a quarter
  through its own interval, the child spans 60px. Replacing the declaration
  can change that target. An ordinary, unanimated content parent still
  measures its children normally.

  If native frame preparation fails, the last published layout and hit regions
  remain available. Repeated animation-only retries back off to a maximum 250ms
  delay; external updates and explicit retries are not throttled.
  """

  @type curve :: :linear | :ease_in | :ease_out | :ease_in_out
  @type repeat :: :once | :loop | pos_integer()
  @type keyframe :: Emerge.UI.attrs() | %{optional(atom()) => term()}
  @type keyframes :: [keyframe()]
  @type spec_map :: %{
          required(:keyframes) => keyframes(),
          required(:duration) => number(),
          required(:curve) => curve(),
          optional(:repeat) => repeat()
        }

  @type animate_attr :: {:animate, spec_map()}
  @type animate_enter_attr :: {:animate_enter, spec_map()}
  @type animate_exit_attr :: {:animate_exit, spec_map()}
  @type change_attr :: {:animate_change, {Emerge.UI.attrs(), number(), curve()}}
  @type t :: animate_attr() | animate_enter_attr() | animate_exit_attr() | change_attr()

  @doc """
  Animate retained attributes when their desired values change.

  Takes a list of non-nil animatable attributes sharing the duration and curve.
  An empty list is a no-op. Repeated attributes use the last value; separate calls
  can assign different timings to different properties.

  First mount is immediate. Identical resolved targets and timing-only updates do not restart.
  Interruption starts from the current native presentation. A later plain attribute
  removes only its change policy.

  Layout containers, images, SVGs, videos, text inputs and sliders can change
  paint translation, rotation, scale and opacity together. These transforms
  move the drawing and its click targets without moving siblings. For example:

      row([Animation.change([Transform.move_x(x), Transform.alpha(a)], 200, :linear)], items)

  On the same box, regular keyframes can animate solid colors, gradients,
  shadows, paint transforms and opacity, or the tint of an SVG. The two
  animations must control different fields. The regular keyframes can also
  repeat the same background file and fit. On layout containers and text
  inputs, they can animate font size, letter spacing and word spacing while
  `change/3` controls paint alone. Text reflows at the sampled size even
  when an interaction overrides its color.

  Keep these combinations separate from scroll ports, layout transforms,
  entrances and exits. Hover, focus and press can still set solid colors
  and opacity.

  A Column with `height(fill())` can change its pixel width, and a Row with
  `width(fill())` can change its pixel height. Hover, focus and press can
  set solid colors and opacity without interrupting either change. For a
  collapsible sidebar, put the width change on the outer Column and the
  padding change on the inner scroll port:

      column([Animation.change([width(px(w))], 180, :ease_in_out), height(fill())], [
        column([
          width(fill()), height(fill()), scrollbar_y(),
          Animation.change([padding_xy(inset, 2)], 180, :ease_in_out)
        ], items)
      ])

  Padding can change on an unbordered El, Row or Column, including a scroll
  port. Keep it as the only animation on that element, without layout
  transforms. Hover, focus and press can still set solid colors and opacity.
  Use the same padding form at both ends, with each inset between 0 and
  65,536. All sides share one timing policy.

  A child El can change its fill weight in a fixed-width Row or a viewport-root
  Row with `width(fill())`. The same applies to height in a Column. For example,
  changing `width(fill(1))` to `width(fill(3))` beside a `width(fill())` sibling
  moves the edge from one half to three quarters of the available space. A window
  resize updates the destination without restarting the transition. After it
  finishes, the split follows the window immediately.

  That El can change its pixel size on the other axis at the same time.
  For example, in a Row:

      Animation.change([width(fill()), height(px(60))], 300, :ease_out)

  Use separate calls for different timings. A new width allocation does not
  restart the height change. In a Column, pair a fill height with a pixel width.
  Keep these two changes separate from regular, entrance and exit animations
  on the same El.

  On an El, regular paint and typography can run alongside changes to other
  fields: pixel width and height, paint translation, rotation, scale, or opacity.
  Retargeting one field starts from its last installed value without restarting
  the others. Neither policy can own the same field. For example:

      el([
        Animation.change([width(px(target))], 400, :ease_out),
        Animation.change([height(px(target_height))], 600, :linear),
        Animation.animate([[Transform.move_x(0)], [Transform.move_x(16)]], 800, :linear, :loop)
      ], text("Moving"))

  On such a card, `Interactive.mouse_over/1`, `Interactive.focused/1` and
  `Interactive.mouse_down/1` may override solid background, border or font
  colors, or opacity between 0 and 1. The regular animation can combine
  gradients, shadows, solid colors, paint transforms and opacity with font
  size, letter spacing and word spacing. Text wraps at the current width
  and font size. Keep the changed dimensions in pixels and out of the
  regular keyframes. A solid color can cover a gradient temporarily.
  Clearing it reveals the gradient at its current phase. Selection follows
  installed hit geometry; entering or leaving the card does not restart
  its slide or resize.

  Content width and height also transition when text, children or intrinsic font/image
  measurements change, even if the declared length stays `content()`. Animation's own
  layout samples do not restart the transition.

  For a fill-width Column of paragraphs, declare the height policy on the Column
  at mount. Its target includes the wrapped paragraphs, padding and spacing;
  the next sibling follows the installed height. This form needs an ordinary
  independently sized parent Column (which may receive a width share in a fixed-size Row).
  Bounded stationary Rows, Columns and wrappers can supply heights at their settled
  widths; their heights must not depend on the reveal. Each paragraph must be fill-width
  with one text child. The Column can also contain naturally tall images with
  a fill or literal pixel width. Replacing an image retargets the Column when
  the bound dimensions change its fitted height, not when the file is requested.
  For example:

      column([width(fill())], [
        column([width(fill()), spacing(4), Animation.change([height(content())], 300, :linear)], [
          paragraph([width(fill())], [text(title)]),
          paragraph([width(fill())], [text(details)])
        ]),
        text("Following row")
      ])

  In a Row or wrapped Row, a fixed-height Row can animate the combined width
  of single-line text, padded intrinsic boxes and images. An image may use either
  its own pixel height or the fixed Row’s inner height. Declare the policy at mount.
  A changed label or bound image aspect moves the following sibling; in a
  wrapped Row it can move that sibling onto the next line.

      row([width(fill())], [
        row([height(px(30)), spacing(4), Animation.change([width(content())], 300, :linear)], [
          text(title), text(details)
        ]),
        text("Following item")
      ])

      # Updating the text animates the retained element's resolved width.
      el([Animation.change([width(content())], 1000, :linear)], text(label))
  """
  @spec change(Emerge.UI.attrs(), number(), curve()) :: change_attr()
  def change(attrs, duration, curve) do
    Emerge.Engine.AttrValidation.normalize_change!(attrs, duration, curve)
    {:animate_change, {attrs, duration, curve}}
  end

  @doc "Animate animatable attrs across keyframes during normal updates."
  @spec animate(keyframes(), number(), curve()) :: animate_attr()
  @spec animate(keyframes(), number(), curve(), repeat()) :: animate_attr()
  def animate(keyframes, duration, curve, repeat \\ :once) do
    {:animate, %{keyframes: keyframes, duration: duration, curve: curve, repeat: repeat}}
  end

  @doc """
  Animate animatable attrs when the element first mounts.

  Unlike `animate/4`, this does not start if it is added later to an existing retained node,
  and it does not hold its last keyframe.
  If both `animate_enter/4` and `animate/4` are present, `animate/4` starts after the
  entrance release frame is installed. In a fixed two-cell Row or Column,
  a fill cell can enter from a pixel size to fill with opacity, then animate
  from fill to pixels with opacity while its sibling animates from pixels to
  fill. Use two keyframes and `:once` for each animation. A cell with a plain
  pixel size can instead receive a `change/3` edit to its size and opacity
  during that entrance. Both changes start at the installed entrance endpoint,
  each with its own duration and curve. Without a pending change or regular
  successor, opacity returns to its plain value when the entrance ends,
  even while the cell keeps its share for a slower sibling.

  To disclose a group of rows, mount a keyed `column/2` with `width(fill())`
  and `height(content())`. Its entrance follows the current content height,
  including spacing and nested groups. The reverse exit starts at the last
  displayed height even if the group is removed before it finishes opening.

      column([
        key(:details), width(fill()), height(content()), scrollbar_y(),
        Animation.animate_enter([[height(px(0))], [height(content())]], 180, :ease_out),
        Animation.animate_exit([[height(content())], [height(px(0))]], 150, :ease_in)
      ], rows)

  A fixed-pixel El can enter with layout `scale/1` or `rotate/1`. A later
  edit can replace that declaration with a regular `Transform.scale/1` or
  `Transform.rotate/1` animation, or vice versa. The release uses the new
  first keyframe exactly. For example, when a layout scale gives way to
  paint scale, siblings jump back to their unscaled positions. Do not mix
  layout and paint versions of the same transform in one declaration.
  In a fixed two-cell Row or Column, the entrance may also combine layout
  scale with a pixel-to-fill transition beside a slower pixel-to-fill sibling.
  The cell keeps its joint share, not its layout scale, during paint animation.

  On an El, a literal pixel width or height
  entrance can hand off to a change on that axis alongside regular translation,
  opacity, or solid background, border or font color. If the entrance animates both axes,
  either or both can have change policies. Each changed target starts from its
  axis’s final entrance size and follows its own duration and curve. An unchanged
  target releases directly to its authored size.

  If a pixel-size entrance also animates opacity, each captured field (width,
  height, opacity) can have its own change policy. For example, the box can
  finish resizing in 200 ms while opacity eases in over 600 ms. The clocks
  start when the release is installed; an unshown release starts none of them.
  Paint translation, `Transform.rotate/1`, `Transform.scale/1`, and opacity can
  likewise hand off with or without a size change. Rotation retains its authored
  angle: a target of 720 degrees is not the same change as a target of 360.
  Regular paint may run alongside changes only on different fields. On an
  eligible box without an exit, hover, focus and press may override solid
  background, border or font colors and bounded opacity even while animated.
  Selecting or clearing a style does not restart the entrance or its successors.
  """
  @spec animate_enter(keyframes(), number(), curve()) :: animate_enter_attr()
  @spec animate_enter(keyframes(), number(), curve(), repeat()) :: animate_enter_attr()
  def animate_enter(keyframes, duration, curve, repeat \\ :once) do
    {:animate_enter, %{keyframes: keyframes, duration: duration, curve: curve, repeat: repeat}}
  end

  @doc """
  Animate animatable attrs once when the element is removed from the tree.

  The element keeps rendering until the exit animation completes.
  `animate_exit/4` is not allowed on the viewport root.
  """
  @spec animate_exit(keyframes(), number(), curve()) :: animate_exit_attr()
  @spec animate_exit(keyframes(), number(), curve(), :once) :: animate_exit_attr()
  def animate_exit(keyframes, duration, curve, repeat \\ :once) do
    {:animate_exit, %{keyframes: keyframes, duration: duration, curve: curve, repeat: repeat}}
  end
end
