# EMRG Binary Format Specification

`Emerge.Engine.Patch` and `Emerge.Engine.Serialization` use the same internal format. Elixir and the NIF ship together. The version byte detects a mismatch; it does not negotiate compatibility.

## Overview

EMRG v11 encodes **`patch(target, subtree)`**. The body contains its root ID and
zero or more shallow definitions. A fully declared first mount targets the
vacant viewport (`0`). An empty binary means no tree change, not clear.

## Header

```text
"EMRG"            # 4 bytes ASCII magic
version           # u8: 11; all multibyte fields below are big-endian
target            # u64 occurrence being replaced, 0 only when vacant
body_root         # u64; 0 = empty, no records; a bare live ID can be promoted
record_count      # u32; counts occurrence records, not references or live nodes
attr_count        # u32, at most record_count
attr_table...     # attr_count × (type_tag:u8, length:u32, native_bytes[length])
```

## Node Record

Each node is encoded as:

```text
id                # 8 bytes unsigned, big-endian
type_tag          # 1 byte unsigned
fields            # u8; bit 0: replace attrs, bit 1: replace edges; others zero
if fields & 1:
  attr_index:u32  # zero-based; entry kind must equal type_tag
if fields & 2:
  child_count     # u16
  children...     # ordered ordinary child IDs, u64 each
  nearby_count    # u16
  nearby...       # ordered mounted Nearby refs: slot_tag + u64 id
```

The v11 writer numbers distinct (kind, native declaration) pairs in first-use order among the **emitted** records. Every table entry must be used. An explicit reference to entry zero replaces attributes; a clear attribute field bit keeps them. No index carries across messages. Equal attributes do not merge occurrence IDs, edges, routes, or inherited layout inputs. The wire size and the expanded declaration limits both apply.

Nearby slot tags use the following fixed mapping:

1. `behind_content`
2. `above`
3. `on_right`
4. `below`
5. `on_left`
6. `in_front`

With a field bit clear, that field is `:same`: no length, count or payload is
sent for it. Fresh occurrences must set both bits. A reachable ID without a
record keeps its entire live subtree from the last **accepted** declaration.
Only that reference or a kept edge list closes a branch; kept attributes do
not. IDs must be positive, uniquely owned and inside the target if already
live. Definitions can precede or follow their parents. Extra definitions,
cycles, double owners, outside or detached captures are invalid. Both ingress
paths accept all six Nearby tags at [supported anchor sites](nearby-semantics.md#slot-geometry).
The tag belongs to the edge, not the ID. Distinct mounts may have the same tag.

## Attribute Block

The attr block still contains typed attribute records, but it now contains only
ordinary attrs.

- runtime attrs are stripped before encoding
- nearby attrs are stripped before encoding
- nearby structure is carried by node-level mount refs instead

Scroll config (attribute 89) is an authored override, not a resolved port. A
big-endian u16 presence mask is followed by present fields in low-bit order:
curve (0 Android, 1 iOS) and bounce (boolean), each u8; hold and fade (u16
milliseconds, at most 60,000); then thumb and track, each with visibility
(u8: always/active/never = 0/1/2; 3 = hit-only, track only), RGBA (four
bytes), width and gap (nonnegative f64 logical pixels; +0 means automatic
width). Bits 12–15 are reserved. Empty config is omitted by the producer.

## Type Tags

```text
row         -> 1
wrapped_row -> 2
column      -> 3
el          -> 4
text        -> 5
none        -> 6
paragraph   -> 7
text_column -> 8
image       -> 9
text_input  -> 10
video       -> 11
multiline   -> 12
slider      -> 13
wrapped_column -> 14
```

Paragraph and TextColumn use the
existing tags `7` and `8` and ordinary declared child order. No line fragments,
float offsets, glyph ranges or continuation hit boxes cross the wire.

### Retained slider layout

Kind `13` requires exactly three ordinary child IDs in track, filled-track and thumb order, independent of Nearby mounts. Tags `80`–`83` each carry one finite big-endian `f64`: minimum, maximum, value and step. All four must appear exactly once; maximum must exceed minimum and step must be nonnegative (zero is continuous). Rail roots cannot declare a width. Clamp and snap relative to minimum for layout; keep the original bytes for roundtrip. Optional tag `56` carries a boolean `on_change` presence byte, as on text editors. Slider changes deliver a number; neither native predictions nor acknowledgements add a new wire field.

A regular width key inside tag `65` is not a top-level rail width. Retain the
omission when decoding bounded pixel tables, including the detached first key.
The sample contributes to intrinsic demand. Slider layout imposes full travel
and the filled fraction as definite rail widths for child layout.

### Retained video leaf

Kind `11` has no ordinary children. Tag `62` is its required nonempty, `u16be` length-prefixed UTF-8 target name. Tag `54` selects contain (`0`, default) or cover (`1`). Optional tag `55` supplies an authored content-size hint (two nonnegative finite `f64be` values). A submitted frame only supplies pixels and their aspect ratio; it does not change this hint or the wire revision. Detached export has no feed. Live binary input is a session capability (`binary_video`), not an EMRG version or animation flag.

### Static transforms on retained sites

Tags `31`/`32` translate, `33` rotates in degrees and `34` scales uniformly. These transforms preserve sibling layout; the subtree and its click geometry move together. Tag `35` changes opacity, not hit geometry. Tags `78`/`79` are layout scale and rotation. Tag `79` turns a block or float's border box. On inline Text or its El wrapper, `79` turns the phrase and reserves its rotated footprint on the line. Tag `33` turns the same local ink and click geometry but leaves the line's advance and height alone. Static layout and paint transforms compose in either tag order. Only `79` and `78` affect layout. Add `33` to the signed layout angle and apply `34` about the same center. An interaction style replaces only the corresponding paint component. Animated transforms retain exclusive ownership of the corresponding layout/paint pair. Tags `28`/`29` validate a boolean and retain the original bytes without changing geometry or font metrics. No matrix, pivot, continuation or display state crosses the wire.

### Retained image sources

Kind `9` serves both `image/2` and `svg/2`. Tag `54` selects contain (`0`) or cover (`1`); `64` indicates SVG is required; `63` is its optional solid/gradient template color. A tint, including in an interaction style or animation table, requires kind `9` with tag `64` set to true. A vector source alone does not qualify. A source in tag `53` consists of one variant byte followed by:

| Variant | Payload | Meaning |
| --- | --- | --- |
| `0` | — | Retired. Writers never emit it; readers reject it rather than interpreting it as a path or digest. |
| `1` | `u16be` length, UTF-8 logical name | Under the renderer's application `priv/`, including `~m` |
| `2` | `u16be` length, UTF-8 absolute path | Requires runtime authorization |
| `3` | SHA-256 (32 bytes), `u32be` length, encoded file bytes | Defines and uses encoded raster data or self-contained SVG XML |
| `4` | SHA-256 (32 bytes) | Uses a definition from this batch (including a later record) or the preceding accepted declaration |

Block El, Row, Column, WrappedRow, WrappedColumn, Paragraph, TextColumn, Image (including SVG), Video, TextInput, Multiline and Slider accept tag `12`, variant `2`: one **file** source (variant `1` or `2` above), then a fit byte (contain `0`, cover `1`, repeat `2`, repeat-x `3`, repeat-y `4`). It declares a decorative background, not a leaf, inline definition or additional child. Its source and fit are independent of tags `53` and `54`. A non-floating inline paragraph owner cannot declare a file background, even in an inactive state. Supported raster profiles include PNG, JPEG, Windows BI_RGB BMP (1/4/8/24 bpp), static GIF frame zero and still WebP. The worker selects the decoder, not a wire format tag.

A full export includes one definition per distinct inline payload. An incremental edit may reuse it without resending bytes. Clear or removal of the last declaration ends that ownership, even if a sealed frame or idle cache still holds the picture. New digests are checked before admission; malformed or over-budget updates do not replace the accepted declaration. The 64 MiB EMRG limit includes framing and inline definitions. Decoded pixels, intrinsic dimensions, picture commands and resource tickets are never on the wire. [Fitted raster decode](../../plans/checkpoints/layout/sized-rasters.md) still depends on renderer configuration and prepared geometry.

## Attribute Tags

The attr block continues to use the typed attr encoding from
`Emerge.Engine.AttrCodec`, but nearby tags are no longer present in v6.

The retained readers accept tags `41`–`45` (mouse down, up, enter, leave, move respectively) as single boolean bytes (`0` or `1`). These are presence flags only: local coordinates come from the installed hit geometry, and callback addresses stay in the application route registry.

Notable tag coverage includes:

```text
width, height, layout_scale, layout_rotate, padding, spacing, spacing_xy
align_x, align_y, text_align
scrollbar_x, scrollbar_y, scroll_x, scroll_y
background, border_radius, border_width, border_style, border_color, box_shadow
font, font_size, font_color, font_weight, font_style
font_underline, font_strike, font_letter_spacing, font_word_spacing
content
move_x, move_y, rotate, scale, alpha
animate, animate_enter, animate_exit, animate_change
image_src, image_fit, image_size
video_target
on_click, on_press, on_mouse_down, on_mouse_up, on_mouse_enter,
on_mouse_leave, on_mouse_move, on_change, on_focus, on_blur
mouse_over, focused, mouse_down
snap_layout, snap_text_metrics, space_evenly
```

Tag `30` (`text_align`) takes one byte: `0` left, `1` center, `2` right.
The declaration inherits when absent; explicit `0` overrides an inherited
center or right. Only authored values are serialized, not the inherited
alignment, offered width or glyph origin. Tags `5` and `6` normally position
boxes. A paragraph also reads its own `5` as a fallback for line alignment;
explicit left/right on a child of Paragraph or TextColumn selects a float.
TextColumn shares exclusions across its direct paragraphs. Omission is not an
explicit left float. Unknown or missing alignment bytes are refused.

Tag `37` (`space_evenly`) carries one byte: `0` for false, `1` for true.
All supported kinds retain the declared bytes, including explicit false.
Only Row, Column, WrappedRow and WrappedColumn use the flag; it has no
layout effect on El, Text, None, Paragraph or TextColumn. Calculated gaps are
never serialized. A missing or non-boolean payload is refused before replacing
the accepted tree.

Tags `46` (hover), `59` (focus) and `60` (pressed) each contain a big-endian `u32` byte length and a complete attribute block (`u16` count, then tagged values). Each state may appear once. An empty block is valid and does not create a hit site. Nested tags use the same payloads and site restrictions as static ink: background (12), border/shadow (13–15, 51–52), font (16–20, 30, 47–48), SVG tint on SVG images (63) and paint transforms/opacity (31–35). Layout, events, Nearby, another state, duplicate nested tags and trailing bytes are not valid. Conflicting layout and paint transforms reject the declaration, including inactive overrides.

Both retained ingresses validate every reachable combination before accepting a declaration. Apply only present properties, in base → hover → focus → pressed order. Selected attachments and effective values are runtime state, never encoded in the document.

Tags `68`–`70` carry focused key down, up and completed-press bindings. Each is a big-endian `u32` payload length, then a `u16` entry count. In declaration order each entry has two `u16`-length UTF-8 strings (route, canonical key name), a modifier byte (shift/ctrl/alt/meta = bits 0–3), and a match byte (0 exact, 1 all required). Invalid framing, key names, mask bits or match modes reject the whole transaction. PIDs and callback messages remain on the BEAM.

Tag `75` is a virtual key: `u32be` payload length, tap kind (0 text, 1 key, 2 text-and-key), hold kind (0 none, 1 repeat, 2 event), `u32be` hold and repeat milliseconds (repeat must be positive). Text precedes the key when both are present. Text and canonical key names are `u16be`-length UTF-8; a key ends with its modifier byte. Invalid tags, duplicate descriptors, trailing bytes and click/press/drag conflicts reject the transaction. Only the installed BEAM route carries the hold callback.

Layout scale is tag `78` followed by a finite, positive big-endian `f64`.
The wire contains the authored factor, never the product with an ancestor or
the display. An attrs-only replacement can rescale a closed subtree without
resending child IDs. Paint transform scale (`34`) is a different attribute.

## Background and Gradient Payloads

Attribute blocks start with a `u16` big-endian attribute count. Each attribute
starts with a one-byte tag; background uses tag `12` followed by:

| Variant | Payload |
| --- | --- |
| `0` | color (solid or gradient) |
| `1` | retired; rejected |
| `2` | image source and fit (unchanged) |
| `3` | retired background-only gradient; rejected |

Solid colors use variant `0` followed by three RGB bytes, variant `1` followed by
four RGBA bytes, or variant `2` followed by a `u16` BE UTF-8 name length and name.
Color variant `3` contains a `u32` BE stop count, ordered solid-color payloads,
and a finite `f64` BE angle in degrees. Gradients contain at least two solid
colors, never nested gradients. All color slots use this encoding: backgrounds,
fonts, borders, shadows and SVG tint. Background gradients therefore begin with
background variant `0`, then color variant `3`. Stops are evenly spaced.
Variant `2` uses the same lookup in ordinary paint and supported keyframes:
`transparent` is clear black, established renderer names keep their values,
other palette names use shade 400, and unknown names are invalid.

Gradient values decode in Elixir as `{:color_gradient, colors, angle}`. Attribute
blocks (including keyframe blocks) must be consumed completely. Bad counts,
truncation, retired variants, and non-finite gradient angles are rejected.

## Animation Policies

Regular, enter and exit specs use tags `65`, `66` and `67`. Animated width/height
endpoints accept pixels, content, fill and weighted fill in any pairing. `min` and
`max` remain supported as static layout lengths, but are rejected in animation
keyframes and change policies. Other animated properties retain their existing
shape-compatibility checks.

### Effective attributes and ownership

Live admission checks the complete declaration and placement, not a feature
mask. `:warn_and_skip` projects unsupported animation policies before matching;
it does not change the wire grammar. Raw messages always face native validation.
See [the animation plan](../../plans/general-animation.md) for admission examples
and the historical rollout. No extension or family bits are exchanged.

- **Regular (`65`).** Layout scale and turn use ordinary context, measurement,
  flow and paint at the sampled attributes. Turn requires definite pixel axes.
  Typography tables can combine solid or gradient font ink (`17`) with font
  size (`16`) and signed letter/word spacing (`49`/`50`). Layout containers
  and editors can sample metrics with solid paint, compatible gradients,
  shadows, paint transforms and opacity. Retain sampled strike demand
  independently of brush and opacity costs. Compound
  tables can combine box fields, paint transforms and opacity (`31`–`35`)
  with compatible solid/gradient inks, SVG foreground tint and shadow slots.
  On El, gradients and shadows can also share rows with literal pixel width
  and height (`1`/`2`, length tag `2`), sampled before ordinary layout.
  Preserve both material and opacity costs when they share one clock. Validate
  every row and charge reachable intermediate data and the
  compiled row index; the index is not on the wire. Painted boxes can animate
  a single background, border or font gradient or shadow stack, or combine
  them with other paint fields. Video and controls retain their bounded
  paint transforms. Keep intermediate material charges independent of Slider
  operands (`80`–`83`).
  A standalone gradient, shadow stack, SVG tint or long scalar paint table
  can use the same variable-row
  index as a compound table. Regular color payloads need not have the same
  byte length even beyond 32 rows. Shadow stacks (`52`) retain the same
  one-byte count across regular rows. Check gradient counts per shadow slot,
  including in compound tables. Standalone and compound materials allow
  interaction opacity and solid color overrides, including a solid that masks
  the same channel’s sampled gradient. Detached output uses key zero.
  A file background repeated with identical source and fit across regular rows
  binds once to the box. Tags `15` and `17` (solid) and `31`–`35` may share
  those rows, including alongside disjoint paint or eligible El pixel changes.
  A file-only table needs no pulse; keep the change timing when folding it.
  This does not make the file a foreground or an entrance key.
- **Entrance (`66`).** Only a new live attachment captures an entrance; later
  edits cannot replay it. Bounded paint entrances can run on layout containers,
  images, SVGs, videos, text editors and sliders. On an eligible El, a change
  may take over captured literal dimensions, translation,
  rotation, scale or alpha. Each successor starts at its installed source with
  its own timing. Only installation of the release frame starts pending runs.
  A withdrawn field returns to its authored value. Detached output ignores the clock.
- **Exit (`67`).** Once-only translation, paint rotation (`33`), paint scale
  (`34`) and alpha can apply to a non-root subtree. Start from the installed
  signed angle and zoom, defaulting to 0° and 1. Preserve whole turns. Exit
  scale keys have magnitude at most 65,536. A paint transform cannot animate
  over its matching layout transform (`79` or `78`). Check the declared and
  installed owners. Removal freezes installed visual records, including ordinary and
  Nearby edges, without input. Only installation of the terminal exit frame
  permits reclamation. Painted boxes can mix solid, gradient and file
  background (`12`) keys and independently animate solid or gradient border
  color (`15`) in the same rows. Font color (`17`) can run alone or alongside
  them. Validate every key but start each channel from its installed paint.
  Missing border and background colors start transparent. Font color starts
  from the installed local or inherited ink, defaulting to opaque black.
  Explicit descendant font colors still override it. On layout containers,
  text and text editors, include size (`16`, nonnegative f64), letter spacing
  (`49`) and word spacing (`50`, both finite signed f64s) separately or
  together. Start from the installed local or inherited metrics. Default
  size is 16 at the text site, not the departing ancestor; spacing defaults
  to zero. Preserve per-field descendant overrides while remeasuring text.
  Layout scale (`78`, positive f64) starts at the installed local factor or
  1. Require the source and every key in `[1/65536, 65536]` and exclude
  competing paint scale (`34`). Compose the sample with parent and display
  scale for ordinary layout. Size and gaps inherited from above retain their
  original basis unless animated. Check the entire frozen branch and fund
  sampled text readers at removal, not when declaring the exit.
  Layout rotation (`79`, finite signed f64 degrees) exits keep the installed
  sizing rule on each unkeyed axis. Use ordinary layout for omission,
  automatic fill, pixels, content, fill (plain or weighted) and min/max
  expressions. Evaluate formulas against the installed declaration bytes
  and current layout inputs. The parent allocates shares; only main-axis
  distribution uses the weight. Check ordinary dependencies for intermediate
  turns before publishing a removal or parent edit. Reject cycles, not
  particular length spellings. Each keyed dimension must be literal pixels
  on both the policy and the installed element.
  Reject competing paint rotation (`33`). Start at the installed layout
  angle or zero, preserving whole turns. On containers, `1` and/or `2`
  may animate in the same rows. For a rotating size exit, check each
  changing local axis (source and keys) against 0–65,536 px. Interpolate
  from the frozen local pixel lengths, not the projected rectangle. If
  `79` is absent, keep the installed angle. Apply sampled `78` once before
  projection. For pixel boxes, bound both occupied axes by the scaled
  diagonal at removal and on display changes. Measure content axes at each
  sample before projecting the box and assigning sibling shares. Rewrap
  at the current local width or repack at the current local height. Do not
  convert measured content into a pixel key.
  Border color does not supply width or alter the installed geometry.
  A separate corner radius field (`13`) on painted boxes interpolates the
  four installed radii (zero if absent) to each destination. Allow both existing variants:
  one radius applies to all four corners, or supply TL, TR, BR, BL. Elixir
  expands uniform values in mixed exit tables so the field has constant
  width. Border width (`14`) and padding (`3`) follow the same rule in
  top, right, bottom, left order. Padding accepts uniform (`0`) or four
  values (`1` or `2`). Start each channel from its installed values or zero.
  When both animate, interpolate them independently before adding each
  width to the padding on its side. A channel omitted from the table keeps
  its displayed values. Insets affect layout even without a border color.
  Signed gaps (`4` for both axes or `36` for X and Y) form one exit field.
  Reject both tags in one wire row. Start from the installed pair or zero,
  interpolate separately and use ordinary wrapping and even distribution.
  Elixir normalizes mixed tables to `36`. Regular wire tables still require
  a consistent variant. SVG tint (`63`) requires
  kind `9` with `64` true on both the policy and the installed foreground.
  Without an installed tint, crossfade the original composited artwork into
  the first destination tint. Its coverage is private, not a wire color tag.
  Tint gradients span the content box, independently of background paint.
  Painted boxes can include shadow stacks (`52`, u8 count) of different
  lengths. Start from the installed stack or none. Pair outer and inner
  shadows separately in declaration order. Interpolate each pair’s offset,
  blur, spread and ink. Fade unmatched shadows at their own geometry. The
  private swatch holds per-shadow coverage and up to 510 records when every
  shadow changes phase. It does not change the wire count or color tags.
  All background files share one source and fit. Preload a live file
  destination through the background site. Neither detached output nor a
  nominal first key opens an exit-only file. Blend image pixels with the
  full-box solid or gradient using complementary premultiplied weights.
  Gradient exits allow 2–256 stops.
  Pair equal counts and interpolate angles, or repeat a solid across its peer’s
  stops. Unequal counts crossfade the two rendered gradients instead. The
  paired swatch exists only in private paint storage, never on the wire.
  Above 32 rows, nonterminal rows with text metrics, gaps, padding, radii,
  edge widths or any of these inks require a common stride.
  Width and height exits require a non-root layout container and
  independently bounded literal pixel operands. A detached tree validates but
  never plays an exit; it can still display regular key zero.
- **Change (`84`).** A supported paint table can coexist with disjoint literal
  dimension and scalar changes. Compare authored alpha before byte rounding.
  Each changed field retains its own timing and installed value. Check against
  the original entrance capture even if tag `66` was withdrawn. Padding
  (`3`) changes on an unbordered El, Row or Column keep their single timing
  policy under solid interaction colors and opacity. The same overrides
  can accompany a literal pixel width change on a fill-height Column or
  height change on a fill-width Row. Standalone changes to paint translation,
  turn, zoom and opacity (`31`–`35`) are valid on painted boxes without
  a scroll port or layout rotation. Retain the exact authored turn and
  unrounded zoom and opacity targets independently of Slider parameters.
  These changes may also accompany a regular paint table on different
  fields, including gradients, shadows and SVG tint on an SVG foreground,
  without layout transforms, scroll tracking, entrance or exit. Store Slider
  operands (`80`–`83`) together, separately from material growth.
  On layout containers and editors, a paint-only change can also accompany
  regular font metrics (`16`, `49`, `50`). On El those metrics may accompany
  literal pixel changes too. Sample both before ordinary layout. Keep the
  sampled strike demand independent of inherited brushes and opacity groups.
- **Interaction (`46`, `59`, `60`).** On supported scalar tracks, apply solid
  background, font and border colors and opacity over the current sample, in
  hover, focus, pressed order. These overrides do not own clocks. They mask
  only the selected fields, including during entrance and release. A regular
  paint table paired with a disjoint paint change or eligible El pixel
  change accepts the same solid overrides. Neither
  clock pauses. Price inherited font brushes and opacity independently,
  including where the first key is fully opaque.

### Measured dimensions and shared space

A content-width Row with fixed height can read independent Text, Image and
measured subtree widths at the settled cross-height. A fill-width content-height
Column in an independent Column can read fitted heights after width allocation,
including paragraphs and images. Measure with inherited metrics, insets and gaps.
Nearby edges do not charge the natural extent. A replacement image request keeps
the bound picture; a changed fitted extent invalidates the target, but changing
only the pixels does not restart the clock.

For a two-dimension change (`84`) on an El, one target may be a plain or
weighted fill if the other is a literal pixel length. Validate the main-axis
share in its ordinary Row (width) or Column (height) change pool. Use the same
joint split as for a single fill change; the other field has its own timing
and installed receipt. Detached output lays out the authored targets directly.
This combination does not admit a separate regular, entrance or exit table.

When a Row owns a cross-axis change (`84`) and its sole child alternates
pixels and fill (`65`), detached decoding keeps the child's axis for parent
validation. Lay out the first pixel key normally without starting either clock.
A standalone snapshot does not require the parent change.

For supported linear and wrapped pools, fit pixel endpoints from the inner offer,
passive charges, minima, caps and gaps. Partition wrapped goals with ordinary wrap
rules and divide only within a goal line. A sole looping pixel-to-fill owner can
run beside finite owners: freeze finite charges when fitting its goal and freeze
the loop charge when fitting finite goals. Reoffering a line does not reset the
loop period. Restore the authored symbolic lengths at joint completion. Ordinary
flow still places children at each sampled width; no forecasts are serialized.

The retained reader uses the existing scroll tags. Axis enables are `7` (Y) and `8` (X). Legacy pixel offsets `38`/`39` retain their encoding; an explicit position on the same axis takes precedence in either field order:

- `85`: `scroll_position_x`
- `86`: `scroll_position_y`
- `87`: `on_scroll` event presence (boolean)

Position payloads are `0:u8 + fraction:f64be` (finite, in `[0, 1]`) or
`1:u8 + declaration:u64be + target_node_id:u64be`. Zero target ID denotes an
unresolved key. Semantic Elixir key terms never cross the wire. Declaration
identity is independent of target-node resolution. The retained tree consumes a changed proposal after placement, once per attachment and axis, against ordinary descendants. Neither a change of resolved ID alone nor a change of range repeats the jump. Position and event fields do not enable an axis. Fractions from input, epochs, echo history, hover and thumb geometry are runtime facts, not new wire fields.

Tag `84` encodes `animate_change`, separate from the ordinary target attributes:

```text
payload_len       # u32 BE byte length of the following payload
policy_count      # u16 BE
policies...       # field: u16 BE UTF-8 byte length + bytes
                  # duration_ms: f64 BE, finite and positive
                  # curve: u16 BE UTF-8 byte length + bytes
```

Curves are `linear`, `ease_in`, `ease_out`, or `ease_in_out`. Fields use their
ordinary attribute names. `spacing` (tag 4, one finite signed f64) and
`spacing_xy` (tag 36, two finite signed f64s) refer to the same native field.
Targets remain in the surrounding attribute block; no source geometry, clocks,
groups, or history are serialized. Duplicate/conflicting policies, missing targets,
regular-animation ownership conflicts, and trailing payload data are rejected.
An absent policy removes it. First mount does not start an implicit change run.
The framing alone does not establish a supported layout site or composition.

## Limits and export

Live and detached messages use only the table format above, including the
29-byte header for a clear. An empty binary is still a no-op. The message
and the fully expanded declaration must each fit 64 MiB. On every replacement,
including sparse edits, admission allows for a distinct definition per occurrence:
29 header bytes, 18 bytes per full record, 5 bytes per definition, raw attributes,
8 bytes per edge, one additional slot byte per Nearby edge, and each inline
payload and its length once. This bounds a full export before accepting the edit,
without a dictionary scan, a second encoding or a fallback format.

Detached round trips emit a fully explicit declaration. Neither the Elixir
branch/site stamp nor a callback address crosses the wire. Regenerate fixtures
when the format changes; do not persist EMRG as application data.
