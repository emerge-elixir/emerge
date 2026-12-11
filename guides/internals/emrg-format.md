# EMRG Binary Format Specification

`Emerge.Engine.Patch` and `Emerge.Engine.Serialization` use the same format.

## Overview

EMRG v11 (and its inline-attribute predecessor v10) encodes **`patch(target, subtree)`**. The body contains its root ID and
zero or more shallow definitions. A fully declared first mount targets the
vacant viewport (`0`). An empty binary means no tree change, not clear.

## Header

```text
"EMRG"            # 4 bytes ASCII magic
version           # u8: 10 or 11; all multibyte fields below are big-endian
target            # u64 occurrence being replaced, 0 only when vacant
body_root         # u64; 0 = empty, no records; a bare live ID can be promoted
record_count      # u32; counts occurrence records, not references or live nodes
if version == 11:
  attr_count      # u32, at most record_count
  attr_table...   # attr_count × (type_tag:u8, length:u32, native_bytes[length])
```

## Node Record

Each node is encoded as:

```text
id                # 8 bytes unsigned, big-endian
type_tag          # 1 byte unsigned
fields            # u8; bit 0: replace attrs, bit 1: replace edges; others zero
if fields & 1:
  if version == 11: attr_index:u32  # zero-based; entry kind must equal type_tag
  if version == 10: attrs_len:u32, attrs_bin[attrs_len]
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

Tag 14 is an addition to v10. The header, the first thirteen tags, child
references and attribute encoding are unchanged. Older retained readers
reject the new kind, not the whole format. Paragraph and TextColumn use the
existing tags `7` and `8` and ordinary declared child order. No line fragments,
float offsets, glyph ranges or continuation hit boxes cross the wire.

### Retained slider layout

Kind `13` requires exactly three ordinary child IDs in track, filled-track and thumb order, independent of Nearby mounts. Tags `80`–`83` each carry one finite big-endian `f64`: minimum, maximum, value and step. All four must appear exactly once; maximum must exceed minimum and step must be nonnegative (zero is continuous). Rail roots cannot declare a width. Clamp and snap relative to minimum for layout; keep the original bytes for roundtrip. Optional tag `56` carries a boolean `on_change` presence byte, as on text editors. Slider changes deliver a number; neither native predictions nor acknowledgements add a new wire field.

### Retained video leaf

Kind `11` has no ordinary children. Tag `62` is its required nonempty, `u16be` length-prefixed UTF-8 target name. Tag `54` selects contain (`0`, default) or cover (`1`). Optional tag `55` supplies an authored content-size hint (two nonnegative finite `f64be` values). A submitted frame only supplies pixels and their aspect ratio; it does not change this hint or the wire revision. Detached export has no feed. Live binary input is a session capability (`binary_video`), not an EMRG version or animation flag.

### Static transforms on retained sites

Tags `31`/`32` translate, `33` rotates in degrees and `34` scales uniformly. These transforms preserve sibling layout; the subtree and its click geometry move together. Tag `35` changes opacity, not hit geometry. Tags `78`/`79` are layout scale and rotation. Tag `79` turns a block or float's border box. On inline Text or its El wrapper, `79` turns the phrase and reserves its rotated footprint on the line. Tag `33` turns the same local ink and click geometry but leaves the line's advance and height alone. An occurrence cannot declare both kinds of rotation (`79` and `33`) or both kinds of scale (`78` and `34`). Tags `28`/`29` validate a boolean and retain the original bytes without changing geometry or font metrics. No matrix, pivot, continuation or display state crosses the wire.

### Retained image sources

Kind `9` serves both `image/2` and `svg/2`. Tag `54` selects contain (`0`) or cover (`1`); `64` indicates SVG is required; `63` is its optional solid/gradient template color. A source in tag `53` consists of one variant byte followed by:

| Variant | Payload | Meaning |
| --- | --- | --- |
| `0` | — | Retired. Writers never emit it; readers reject it rather than interpreting it as a path or digest. |
| `1` | `u16be` length, UTF-8 logical name | Under the renderer's application `priv/`, including `~m` |
| `2` | `u16be` length, UTF-8 absolute path | Requires runtime authorization |
| `3` | SHA-256 (32 bytes), `u32be` length, encoded file bytes | Defines and uses encoded raster data or self-contained SVG XML |
| `4` | SHA-256 (32 bytes) | Uses a definition from this batch (including a later record) or the preceding accepted declaration |

Block El, Row, Column, WrappedRow and WrappedColumn also accept tag `12`, variant `2`: one **file** source (variant `1` or `2` above), then a fit byte (contain `0`, cover `1`, repeat `2`, repeat-x `3`, repeat-y `4`). It declares a decorative background, not a leaf, inline definition or additional child. Supported raster profiles include PNG, JPEG, Windows BI_RGB BMP (1/4/8/24 bpp), static GIF frame zero and still WebP. The worker selects the decoder, not a wire format tag.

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

Gradient values decode in Elixir as `{:color_gradient, colors, angle}`. Attribute
blocks (including keyframe blocks) must be consumed completely. Bad counts,
truncation, retired variants, and non-finite gradient angles are rejected.

## Animation Policies

Regular, enter and exit specs use tags `65`, `66` and `67`. Animated width/height
endpoints accept pixels, content, fill and weighted fill in any pairing. `min` and
`max` remain supported as static layout lengths, but are rejected in animation
keyframes and change policies. Other animated properties retain their existing
shape-compatibility checks.

The historical extension bit 62 admits a regular scale-and-rotate pair on a fixed pixel-size El
in the ordinary children of a WrappedRow. It can contain one Column of up to
eight El labels with explicit font sizes and one Text each. Scale keys must
be in `[0.25, 4]`; no other clock, interaction style, art, scrollport or Nearby
is admitted in the card. The first scale sets the local layout and font metrics;
subsequent samples transform that local box, its ink and inverse picks together.
The wrapped line reserves its current axis-aligned bounds. No new wire tag.

New native readers also report an optional `animation_families: {1, flags}` in
native renderer-info capabilities. Bit 0 supports standalone regular layout
scale, layout turn, or both on fixed pixel-size block boxes. Projected scale
requires an ordinary block parent, keys in `[0.25, 4]`, and local layout inputs;
there is no label schema or child-count limit. Siblings use sampled occupied
bounds; drawing and picking use the same local box. Inherited device-space text
metrics, intrinsic media, tiled backgrounds, fitted paragraphs, device-space editor/port geometry,
Nearby, and competing child clocks are not proved by this projection. Detached
fixed boxes lay out key zero normally. Bit 1 supersedes the bit-0 projection:
standalone layout transform keys on ordinary element owners use
ordinary context, measure, flow and paint at the sampled attributes. Descendant
text, editors, attachments and media do not require a separate classifier.
Layout turn still requires definite pixel axes. Bit 2 allows a regular paint table on an El alongside one independent literal pixel width or height change. The two tables retain their own clocks and installed receipts. This covers scalar paint transforms/opacity, solid colors and an already supported single paint material; it does not admit image keyframes, interaction variants, multi-field change groups or additional fill participants. Bit 3 adds a disjoint tag-84 field group to the same eligible paint table. Each changed width/height must be literal pixels; changed paint X/Y, turn, zoom and alpha must be authored and distinct from the regular fields. Each field retains its own timing and installed scalar. There is no new wire field, interaction/lifecycle composition or symbolic-axis proof. Bit 4 permits solid background/font color overrides (tags 46/59/60) on a bit-2 or bit-3 literal/scalar pairing. No regular row may own an ink channel selected by any variant, including an inactive one. This does not widen material, fill or lifecycle admission.

Bit 5 admits a width-only pixel axis in tag 66 (optional bounded translation, alpha and solid ink as before), followed by compatible paint rows in tag 65 and a literal width change in tag 84 on an El. On the release frame the successor row is at zero and the pending width at its source. Only installation of that exact release starts the two clocks. Removing the paint table from this captured pair leaves its width handoff intact, including on a text-bearing El. Standalone width-change entrance sites are unchanged.

Bit 6 admits the matching literal-height handoff, including a height entrance
with only a height change on an independent El leaf. It does not allow cross-axis
or grouped change successors. Both axes use the regular cursor, entrance offset,
one pending size run and the installed receipt. This does not extend fill, exit,
interaction, or material composition.

Bit 7 admits both literal axes in tag 66 followed by a width and/or height
change in tag 84, optionally with eligible regular paint in tag 65. At release,
each changed target starts at its own captured final pixel value; an unchanged
or withdrawn target uses its authored value. The installed release starts the
remaining runs together, not at a shared rate. A width/height-only group has
no authored change targets for paint turn, zoom or alpha, so those offset slots
can hold the entrance offset and axes.

Bit 8 admits a literal width and alpha in tag 66 followed by a width and/or
alpha change in tag 84. Eligible tag 65 paint must be disjoint from all
changed fields. Compare authored alpha as a wire scalar, not as the rounded
paint byte. The installed release starts each pending field at its own source
and with its own timing. Internally a group binds only the raw targets it
reads: turn in slot 1, alpha in 2, zoom in 3. On the width/alpha path slots 1
and 3 instead hold the entrance offset and its captured fields. No passive
mount storage, exit option or material operand was added.

Bit 9 extends bit 8 to a height or two-axis pixel entrance with alpha. Tag 84
may own any subset of the captured dimensions and opacity, each with its own
timing. A height/alpha capture cannot supply width. Neither the wire rows nor
the stored offsets change: all size/alpha subsets leave the turn and zoom
slots free, and admission charges for each pending field. A NIF with bit 8 but
not bit 9 keeps its width/alpha support; on height/box plus opacity, the skip
policy keeps a supported regular/change pair rather than the entrance.

Bit 10 admits tag 84's single height change on a fill-width, content-height
Column in an ordinary independently sized Column. Ordinary children are empty
nodes or fill-width, naturally sized paragraphs with one text child, as in the
El accordion. Insets and gaps are bounded. The natural target comes from the
ordinary Column reflow at the offered width; the installed logical height is
the source. A Nearby edge neither supplies nor consumes natural height. No new
wire representation or per-mount slot. Without bit 10, skip removes the Column
policy but retains ordinary layout, listeners and eligible El accordions.

Family bit 11 extends bit 10 to width-driven Image children: bare content
height and fill or bounded literal pixel width. Ordinary image measurement
uses the currently bound source; a replacement request does not unbind it.
A changed fitted height invalidates the Column target. An equal-dimension
pixel replacement repaints without changing the height clock. Without bit 11,
paragraph-only Columns retain bit 10 support; an image Column loses just its
change policy under skip. The older El accordion site is unchanged.

Family bit 12 admits tag 84's single content-width change on a fixed-pixel-height
Row in an ordinary Row. Its ordinary children are unpadded single-line Text
with independent natural widths. Ordinary Measure supplies the width at the
inherited metrics, including bounded owner padding and gaps. No width from a
sample or Nearby edge enters that measurement. Older renderers under skip
retain the Row, children and listeners without its change policy; El label
support remains independent. No new tags or declarations.

Family bits 13–16 are independent additions:

- 13 allows fixed-pixel-height, content-width Image children alongside Text in a bit-12 Row, and permits that Row under a WrappedRow. Ordinary Measure reads the bound image aspect; ordinary wrapping uses the sampled width.
- 14 admits bounded passive pixel slots and ordinary gaps in the finite-plus-loop shared pool. Only the finite owners have deadlines; subtract fixed charges and all gaps from the current inner offer.
- 15 allows tag 66 to supply captured paint X/Y to tag 84, including translation without a size entrance. A discarded release cannot start either the changed fields or optional disjoint regular paint.
- 16 allows bounded alpha in interaction variants alongside eligible disjoint scalar clocks. Check ownership across all variants, not just the installed selection.

Family bit 17 admits finite two-row tag-65 literal-pixel to plain-fill width curves in a stationary fixed-width WrappedRow. Independent empty El peers supply pixel charges or zero fill minima. Partition the *goal* with the ordinary wrap rule and divide only within each goal line. Actual breaks and passive shares still come from ordinary Flow at each sampled width. Returning to symbolic fill at joint completion avoids spurious breaks from summing rounded pixel shares. No tag or clock is added. A library without bit 17 omits just the unsupported curves under skip.

Family bit 18 extends bit 17 to passive fixed-pixel-height, content-width Image peers. Their current bound sources supply independent width charges, including ordinary placeholder and padding. No Image policy, allocation receipt or wire operand is added. A library with bit 17 alone still admits the empty-cell pool, not the image pool.

Family bit 19 admits a direct passive, unpadded single-line Text with natural axes in the bit-17 pool. Use ordinary measured widths, not character counts or raster bounds. A font or display change can reoffer the line without a text edit. No new tag, clock, reservation on the label, or implied support for a container around it. Bit 18 alone still admits the Image case, not the Text case.

Family bit 20 extends intrinsic operands to stationary layout subtrees: independent measured width (including a padded label on a wrap line), width at a known cross-height in a fixed-height content Row, and fitted height after ordinary width allocation in a content-height Column. An independently fixed Row may supply the containing Column's share. The negative edge facts fold over ordinary children during admission, including resident ancestors on sparse edits; they carry no geometry or timing.

Family bit 21 admits a wrap host with an independently offered fill width, finite weighted destinations, passive measured fill minima and static cap redistribution, and a sole looping pixel-to-fill owner. A bounded group of empty forward owners with one loop, no horizontal gap and zero goal minima has exactly one destination line: use the linear finite/loop forecast even if the sampled pixel row wraps. The loop retains its authored period on reoffer; on crossing periods only the current interval matters. At finite joint release restore each terminal key, not unit fill. No EMRG record or new NIF export.

Family bit 22 extends El entrances and their successors to paint turn and bounded paint zoom (tags 33/34, not layout transforms). Tag 84 may take over only captured scalar fields; tag 65 keeps its own timing. On eligible scalar compositions tags 46/59/60 can select disjoint solid border, background and font colors or bounded alpha. Check every declared variant against the original mount capture, not just against the current tag 66 or the installed selection. No new record, export or changed detached clock behavior.

Family bit 23 admits one looping pixel-to-fill width beside finite pixel-to-fill widths across changing WrappedRow lines. Partition separately for the loop goal (frozen finite charges) and the finite goals (frozen loop charge). Use ordinary measured slots, minima, caps and gaps in each partition; ordinary layout places the sampled widths. Earlier libraries retain their own live admission rules. No wire change.

Family bit 24 extends tag 66 paint entrances to layout containers, and bounded literal dimension exits (tag 67) to non-root layout containers. Installation still controls clock origins and terminal retirement. This does not grant arbitrary symbolic size exits or cross-field handoffs.

Family bit 25 admits a live regular table of font size and/or letter and word spacing (tags 16, 49, 50) on eligible text, editor and layout container owners. Sampled strike demand is priced for affected readers before publication; key zero remains the detached regular output.

Family bit 26 admits compound tag 65 rows with compatible gradient/solid background, border, font or SVG inks and shadow lists alongside box fields. Use the existing counted rows, field tags and payloads. Validate all rows, compatible stops/slots and field forms; charge the compiled row index and reachable intermediate bytes. No index appears on the wire. Interaction ink must be disjoint across all variants. Earlier libraries retain their own live admission rules.

Extension bits 50–51 keep their opacity-only meanings. A missing field or unknown family version
grants nothing beyond the historical extension mask. EMRG v10/v11 are unchanged.

Only a new live attachment captures tag `66`; later declarations cannot replay
it. Detached layout/render ignores the clock. Extension bit 60 admits bounded
paint X/Y translation and/or alpha on a Row as well as an El, with the same
nonempty field set in every keyframe. At the bit-60 boundary the Row could not combine these lifecycle
fields with a regular or change policy; family bit 24 extends the paint path.

Tag `67` declares a once-only exit on a non-root subtree. Bit 63 admits paint
translation and/or alpha without filtering the owner, descendants or child count.
Removal captures the installed visual records, including ordinary and Nearby
edges. They keep their layout or overlay positions but contribute no input.
Only installation of the terminal exit frame permits reclamation. Size-changing
live exits require independently bounded pixel operands, not symbolic lengths.
Without family bit 24, only El admits this kind of exit. Detached export validates but does not apply the exit; a
dormant exit does not suppress a supported regular first frame.

Older live readers admitted a plain El card under an El, Row or Column. Bit 60
also admitted Rows with up to eight direct Text/Empty leaves. Bit 61 retained
the eight-child limit but allowed up to sixteen elements including the Row,
with ordinary El, Row, Paragraph (direct Text only), Text and Empty descendants
and decorative states. It excluded state-dependent font faces/sizes, images,
scrollports, layout scale, Nearby and descendant animations. These limits are
for compatibility projection only. Neither bit 61 nor bit 63 adds a wire tag.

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
ordinary attribute names. Spacing and spacing_xy refer to the same native field.
Targets remain in the surrounding attribute block; no source geometry, clocks,
groups, or history are serialized. Duplicate/conflicting policies, missing targets,
regular-animation ownership conflicts, and trailing payload data are rejected.
An absent policy removes it. First mount does not start an implicit change run.
The retained renderer accepts a narrower subset than this framing: a single
pixel width, measured label width, or wrapped accordion height at a qualified
layout site. The measured height is not a new field or wire version.

## Compatibility Note

Live and detached readers accept v10 and v11. The Elixir writer probes the loaded
NIF and emits v10 for an older artifact without v11 support. Re-encode persisted declarations; changing
only a version byte is insufficient. There is no opcode translator or upload
fallback. Neither the Elixir branch/site stamp nor a callback address crosses
this wire. The detached round-trip encoder writes a fully explicit declaration in the last edit’s format
(v10 if the full table would exceed the wire limit);
raw-attribute round trips alone do not qualify geometry, paint or input.
The legacy window hosts are not qualified v10 consumers.
