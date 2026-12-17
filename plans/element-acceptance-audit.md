# Element and attribute acceptance: v0.5.1 → retained

**Baseline:** `v0.5.1` (`644e921bdae10db8a151b7d4e04aa086908b51b4`). **Compared with:** `3a5732be700471aebe88a9d2af686cf81fa6d819` on `refactor/retained-layers`, including the Aerie fixes. Audit only; no renderer or application changes.

**Follow-up:** P0 (the P1 crash in §1) is fixed. The counts and ledger below describe the audited revisions, not a rerun of the full matrix.

## What to fix first

1. **A file background plus a solid background animation can crash the tree actor.** This is worse than a refusal: upload returns, but no first frame arrives. It reproduces on four ordinary containers, without input, edits or a complex layout.
2. **Ordinary static UI is affected.** Examples: `text("one\ntwo")` outside paragraph flow, `spacing(-1)`, a file background on an input, and a sixth short multiline input in the test form. These do not need an animation.
3. **Motion is the broadest loss.** Most notably, the release's own `Animation.change([width(fill()), height(px(60))], 300, :ease_out)` pattern now fails. A fade that works on an `el` can fail on the image, editor or video inside it. A size change that works at mount can fail when attached in a patch.
4. **Cold rendering is not a sufficient test.** 299 edits failed even though their final tree passed a fresh live upload. Conversely, three parent-driven reflow cases worked live but failed detached rendering.

These are **acceptance** differences, not a recommendation to permit every historical input. Some release attributes may have been inert or their values truncated. A received frame does not establish that the old painter, hit tester or animation did the right thing. Keep the validation and resource decisions below separate from ordinary compatibility work.

## Evidence and scope

I compared the two checkouts using their **own** Elixir code, native library, encoder and asset directory. Linux, raster, binary headless, 80×48, default funding, strict admission (no `:warn_and_skip`). For each cold case, I attempted public construction first. When that succeeded, I started a fresh renderer, called `EmergeSkia.upload_tree/2`, awaited a frame on success and independently called `EmergeSkia.TreeRenderer.render_to_pixels/3` on that declaration. No cross-version wire replay. An old upload return alone is particularly weak evidence: the old actor could log a decode error and still emit a frame.

Of 13,016 cold probes, **12,802** passed both release paths and qualified for the main comparison. The other 214 were 175 baseline refusals, 18 malformed/overflowing strings with old decode failures, four duplicate background-key cases and 17 timing probes treated separately. The table counts **probe rows, not distinct bugs or a percentage of application compatibility**. It intentionally over-samples difficult combinations and includes overlapping controls.

| Probe family | Compared | Rejected both | Rejected live only | Rejected detached only | Live panic | Passed both |
|---|---:|---:|---:|---:|---:|---:|
| Static attributes and individual state styles | 1,812 | 124 | 0 | 0 | 0 | 1,688 |
| Single animated field × owner × helper | 1,296 | 1,073 | 1 | 0 | 0 | 222 |
| Two fields in one table or policy | 1,572 | 1,271 | 2 | 0 | 0 | 299 |
| Multiple helpers, styles and base decorations | 2,967 | 2,231 | 33 | 0 | 2 | 701 |
| Symbolic endpoints, parents, peers and reflow | 3,230 | 1,176 | 1,324 | 3 | 0 | 727 |
| Material, row-count and numeric boundaries | 781 | 409 | 11 | 0 | 20 | 341 |
| Prose, sources, values and miscellaneous sites | 443 | 246 | 0 | 0 | 0 | 197 |
| Omitted/bounded axes, Slider slots and compound targets | 661 | 435 | 54 | 0 | 0 | 172 |
| Font cardinality, forms and valid string boundaries | 40 | 6 | 10 | 0 | 0 | 24 |
| **Total** | **12,802** | **6,971** | **1,435** | **3** | **22** | **4,371** |

**8,409 distinct cases were explicitly refused on at least one path**: seven at Elixir construction (V1 and V5), 6,964 by both native calls, 1,435 by upload alone and three by detached rendering alone. The 22 live panics are additional. Filtering on old success on **both** routes is conservative; see V7 for timing differences outside this count.

I also ran **715 paired live sequences** against the preceding accepted state using `patch_tree/3`, with different red/blue frame markers before and after the edit, plus independent cold controls. All 715 delivered both markers on v0.5.1. On retained, 69 failed at initial upload (42 layout-transform and 21 fill entrances on a text-bearing El, six `height(px(4))` changes on an accordion Column), 319 at patch (299 final trees worked cold, 20 also failed cold), and 327 delivered both markers. Two of those 327 failed cold because workspace growth and cold sizing differ. Most sequences use the last pixel of an outer 80×48 El. The 12 `local` sequences instead place the marker on the edited child and check the first pixel, leaving ancestors unchanged. Repeating the 588 main destination controls with the outer marker wrapper did not change any classification. Marker delivery distinguishes revisions; it does not prove that a later animation completed.

Coverage is by **admission rule and representative combinations**, not exhaustive enumeration of all trees, values, clocks and histories. I checked the released public attribute list, `AttrSchema`, builder validation, reconciliation and codec against retained native checks. Tested every attribute-bearing builder in the release: `el`, `row`, `column`, `wrapped_row`, `paragraph`, `text_column`, `image`, `svg`, `video`, `Input.text`, `Input.multiline`, `Input.slider`. Also tested `text/1`, `none/0`, all six Nearby positions, Slider slots and the three interaction styles. `text/1` and `none/0` have no public attribute list; SVG is a separate public site on the Image kind. `wrapped_column`, `on_drag`, new scroll configuration and inline bytes are not lost v0.5.1 sites. This is not a GPU, display, event-delivery, visual-parity or performance certification.

**Reproduction protocol.** Use separate checkouts at the hashes above, build each with its own NIF (`MIX_ENV=test EMERGE_SKIA_BUILD=true mix compile`), and run each case in a fresh process mailbox. With `use Emerge.UI`, put the owner inside `column([width(px(80)), height(px(48))], [owner])` unless the case names a different host. Start `EmergeSkia.start/1` with `%Emerge.Config{output: %Emerge.Config.Headless{target: self(), size: {80, 48}}, renderer: [api: :raster], assets: [otp_app: :emerge]}`. Require `{:emerge_skia_frame, %VideoInterop.Frame{}}` after upload (750 ms cold, 1,250 ms per edit marker); always stop the renderer. Independently require a binary from `EmergeSkia.TreeRenderer.render_to_pixels(tree, [width: 80, height: 48, otp_app: :emerge], 1000)`. Check stderr as well as the return value. The comparison used public trees, not a crafted native stream. The release-side decoders to compare are `native/emerge_skia/src/tree/attrs.rs::{decode_animation_spec,decode_exit_animation_spec,decode_length,decode_color,decode_image_source,decode_font_weight,decode_font_style}`.

The [case ledger](#case-ledger) lists every cold loss and patch refusal in the main comparison, including the route that failed. Expanding its 333 cold and 29 patch patterns reproduced the sorted raw case IDs and outcomes exactly (8,431 and 319 respectively). The following sections explain which rules account for them.

## 1. Accepted, then no drawing — investigate before widening admission

```elixir
# Inside a module using Emerge.UI; substitute animate_enter for animate too.
el([
  width(px(20)), height(px(24)),
  Background.image("test_assets/single_axis_wide.png"),
  Animation.animate([[Background.color(:red)], [Background.color(:blue)]], 300, :linear)
], none())
```

- **P1.** Base file background + regular or entering **solid background** keyframes on `el`, `row`, `column`, `wrapped_row`. Both the ordinary file and a tiled missing file reproduced it. An El adding width to the same color keyframes also failed. All 22 affected cases rendered detached. In a separate serial rerun, all eight kind × helper combinations panicked; all eight file-only controls delivered. All 16 delivered on the release. A regular gradient or translation on the same file-backed El did not reproduce the panic.
- `native/emerge_skia/src/tree/images.rs:220`, `bind_ready_pictures`: `index out of bounds: the len is 0 but the index is 0` at `raw[0]`. The queue still has a key, but its effective attributes yield an empty image-source slice. The adjacent `next_image` reader also indexes `raw[0]`; that is a review target, not a second observed crash site. Check membership and source lifetime across row zero, completion, queued loads, replacement and exit. **Do not just ignore an empty slice**: the authored picture must be recoverable when an entrance releases.

## 2. Static elements, input and interaction

| ID | Accepted on the release, now refused | Boundary / control |
|---|---|---|
| S1 | Plain `text/1` containing LF, CR or CRLF at root, under an ordinary El/Row/TextColumn, in a floated El, or under two nested Els inside a Paragraph. Also fails on a text-only edit. | `multiline text is not in the first slice`. Direct Paragraph text and one non-floating El → Text continuation passed. A tab or U+2028 was not the same gate. Do not infer this restriction for `Input.multiline/2`. |
| S2 | File backgrounds on Paragraph, TextColumn, Image, SVG, Video, either editor or Slider. Same loss in hover, focus and mouse-down, including dormant states and tiling. | `unsupported background declaration or site`. Plain block El, Row, Column and WrappedRow passed. A foreground image does not make an image background legal. Solid and gradient backgrounds are distinct. |
| S3 | File background or enabled scrollbar on an inline El in paragraph flow, including a possible background in a style. | `file backgrounds require a block box` / `scrollbars require a block container, not a paragraph continuation`. A floated block El passed. |
| S4 | Nearby panel on an inline non-El (including Row, Column, wrapped row, nested paragraph, text column, image, input, Slider) or on an unsupported nested span. | Inline placement requires an El with exactly one ordinary Text child without its own mounts. An ordinary block, floated owner and simple inline El → Text passed. All six directions failed for an inline Row, SVG, Video, multiline editor, El → `none()` or El → El → Text. El → Text passed all six. |
| S5 | `scrollbar_x()` or `scrollbar_y()` on image/SVG and either editor, including both together. | `scrollbars require a block container`. A scroll-position proposal alone did not reproduce this. Video and Slider passed both enabled axes. |
| S6 | `image_fit(:contain/:cover)` away from Image/SVG/Video; `Event.on_change/1` away from the two editors and Slider. | Attribute 54 / 56, or shape-specific unsupported attribute. v0.5.1 accepted the declarations; meaningful fit or callback behavior on unrelated shapes is **not** established. |
| S7 | `Svg.color/1` in any of `mouse_over`, `focused`, `mouse_down` on anything but SVG, solid or gradient. | `unsupported interaction style attribute 63`. Direct base tint on non-SVG was already disallowed by the public builder. Tint inside animation tables is a separate route. |
| S8 | Base layout `rotate/1` with interaction `Transform.rotate/1`, or layout `scale/1` with interaction `Transform.scale/1`, even when inactive. | `conflicting layout and paint transforms`. All 12 owners reproduced with focus. Putting both aliases in the **same** base list or keyframe was already invalid. |

For example, `el([], text("a\nb"))` fails while `paragraph([], [el([], text("a\nb"))])` passes. Conversely `el([scrollbar_y()], text("a"))` passes as a block but fails as a paragraph continuation. An owner-by-attribute matrix alone would miss this inversion.

The 840 base probes lost 34 cases (8 backgrounds, 9 fits, 9 change listeners, 8 scrollbar cases). The 972 style probes lost 90 (24 backgrounds, 66 tints). No comparable standalone loss was found for ordinary keys, focus, clicks/presses, mouse, swipe, keyboard, soft keys with ordinary values, scroll notifications, alignment, snapping, clipping, decoration, or Nearby on block owners.

**Checks:** `lib/emerge/ui/internal/validation.ex`, `lib/emerge/engine/attr_schema.ex`; native paths below are relative to `native/emerge_skia/src/tree/`: `wire.rs::decode_funded`, `Reader::background`, `wire/states.rs::States::variants`, `shapes/{image,video,payload}.rs`, `wire/batch/layout_sites.rs::{inline_text,check_text_site,check_layout_sites}`.

## 3. Values, media sources and explicit bounds

| ID | Differential finding | Decision needed |
|---|---|---|
| V1 | `{:id, "foo"}` no longer passes `image/2`, `svg/2` or file backgrounds, including state and animation backgrounds. | The old `decode_image_source` had an explicit `Id` variant. Current Elixir rejects this before native upload. Decide whether an application-level migration is needed. Old admission did not establish successful asset resolution. |
| V2 | Absolute string as logical name, relative `{:path, ...}`, empty name, `./`, `..`, empty path component, backslash, NUL or >4,096 bytes. Same five routes as V1. | Current logical names are relative, `{:path, path}` is absolute, components must be normal. Keep path safety; distinguish invalid source from a valid but inaccessible/missing file. |
| V3 | Negative pixel width/height (also inside `min`/`max`), padding or one inset, spacing or one split gap, radius, border width, font size or shadow blur. Includes selected styles and keyframe readers using nonnegative numbers. | `expected finite non-negative size`. Negative spacing is particularly relevant to overlap layouts. Signed letter/word spacing, translations, shadow spread and paint scale are **not** blanket failures. |
| V4 | Empty font family, arbitrary weight/style atoms such as `:heavy`/`:oblique` via public tuples, unknown color atoms such as `:bogus`, empty video atom `:""`. | Missing nonempty family still falls back. Normal font helpers and static `:transparent` passed. `wire.rs` restricts style to normal/italic and weight to normal/regular, thin, extra_light, light, medium, semi_bold, bold, extra_bold and black; the old decoders wrapped strings. The current color reader enumerates established and palette names rather than accepting arbitrary atoms. Raw atom acceptance was broader than documented helper values. |
| V5 | `virtual_key` hold/repeat milliseconds above `0xFFFFFFFF`, e.g. 4,294,967,297. | Now checked in `lib/emerge/ui/event.ex`. The old codec used 32 bits; this was not a reliable 64-bit duration. Do not restore wrapping. |
| V6 | More than 64 nested length operators. 64 nested `min(v, px(1))` passed; 65 and 68 failed. Device-unrepresentable lengths/scales also fail, e.g. `width(px(1.0e39))`, layout or paint scale `1.0e40`. | Distinguish finite authored values from a non-finite device result. Includes inherited/animated scale envelopes, fonts and accumulated spacing. Not a reason to admit unbounded recursion or infinity. |
| V7 | Extremely short or huge durations (0.0000001 and 1.0e24 ms) now fail even detached. `change` declarations also mounted on the release. | Separate timing controls: v0.5.1 live regular/enter/exit logged `InvalidTiming` and failed delivery, so **not** live regressions for those helpers. Old detached success does not prove a usable clock. 0.001 and 250 ms controls passed. |

**Excluded string boundary:** The release delivered frames for malformed UTF-8 and 65,536-byte values despite logging invalid UTF-8 or 65,536 trailing bytes; its detached decoder failed. The 65,535-byte ASCII controls passed on both versions for Text, single-line input, multiline input and virtual-key text. Those failures do not support relaxing the string limits.

**Checks:** `lib/emerge/engine/{attr_validation,attr_codec}.ex`, `lib/emerge/ui/{background,event,internal/validation}.ex`, `../raster_assets/files.rs`, `wire.rs::{Reader,change_timing}`, `wire/length.rs`, `wire/regular.rs::check_duration`, `scale.rs::Inputs::child`, `text/catalog.rs`.

## 4. Motion by owner and field

Each of the 12 sites was tested with 27 field/representation choices for each helper, under a fixed Column. The base box was **20×24 px**; `change` supplied its own target rather than duplicating the changed field. Each table used two compatible rows, 300 ms, linear, once. **All 1,296 passed on v0.5.1.** Current live refusals: regular 206/324, enter 278/324, exit 276/324, change 314/324. Only the El font-size entrance among these refusals passed detached.

The table lists **survivors** so the complement identifies every lost singleton without hundreds of repeated cells. This is the fixed-box fixture, not a global whitelist. `paint` = solid background, solid font color, move X/Y, paint rotation, paint scale and alpha. `type` = font size, letter and word spacing.

| Owner | `animate` accepted | `animate_enter` accepted | `animate_exit` accepted | `change` accepted |
|---|---|---|---|---|
| El | All tested except SVG tint (solid/gradient) | paint, pixel W/H, layout scale/rotation | X/Y, alpha, pixel W/H | pixel W/H, padding, X/Y, paint rotation/scale, alpha |
| Row | paint, type, layout scale/rotation, padding, both spacings, pixel W | paint | X/Y, alpha, pixel W/H | padding |
| Column | same as Row but pixel H instead of W | paint | X/Y, alpha, pixel W/H | padding |
| WrappedRow | same as Row without W | paint | X/Y, alpha, pixel W/H | none |
| Paragraph, TextColumn | paint, type, layout scale/rotation | paint | X/Y, alpha, pixel W/H | none |
| Image, Video | layout scale/rotation | none | X/Y, alpha | none |
| SVG | layout scale/rotation, SVG tint (solid/gradient) | none | X/Y, alpha | none |
| Single-line and multiline input | type, layout scale/rotation | none | X/Y, alpha | none |
| Slider | layout scale/rotation, pixel W/H | none | X/Y, alpha | none |

These 27 representations cover all 22 keys in the release's `lib/emerge/engine/attr_schema.ex`: background has solid, gradient and file forms; border color, font color and SVG tint each have solid and gradient forms. The case ledger also covers pairs, interactions and simultaneous policies that the singleton table cannot predict.

**Old exclusions:** The public release already rejected animated `min`/`max` endpoints, mismatched key sets, changing image source/fit between keys, incompatible gradient stop or shadow counts, opposite transform aliases in a row and viewport-root exit. The `bounded` losses below are about a **static** min expression under **pixel** keys.

**M1 — regular.** Examples include alpha or translation on leaves, cross-axis pixels on linear containers, box changes on prose and border/background material on non-El owners. A single gradient, border ink, radius, border width, shadow or file table is not ordinary container paint. A compound material table can pass where a singleton fails. Layout rotation needs fixed axes: omitting the pixels removed rotation even where scale still passed. Some main-axis pixel tables lose eligibility with owner scroll, state or layout transforms.

**M2 — entrance.** No general entrance on media, controls or editors. Block-only paint excludes border color, gradients, shadows, padding, gaps and typography metrics. A pixel entrance ordinarily needs an El with the animated axes declared as pixels, no scroll port or layout angle. Omitted values and static bounded expressions are not literal axes. Layout scale/turn entrances need independent fixed-pixel El leaves, not a text-bearing El, Nearby host, styled/scrolling owner, or a simultaneous exit or second clock. See §6 for symbolic exceptions.

**M3 — exit.** Only translation, alpha and qualified sizes survive. Even paint rotation/scale, colors and border fades fail. Size-changing exits ordinarily require a block, literal bounded axes on the declaration, no layout turn, and bounded installed geometry. A missing, min/max or fill axis can fail live even though detached output ignores departure. The content-height Column exception is below. An invalid exit table can break **mount** without any removal. A valid table can still fail **removal** (§7).

**M4 — change.** No general changes for spacing, colors, file backgrounds, borders, shadows, typography, tint or layout transforms. The native scalar set is W, H, X, Y, paint rotation, paint scale, alpha. At most seven; a group containing dimensions needs literal pixels on an El. A single padding policy is separate: bounded, unbordered El/Row/Column, no competing clock, layout transform or interaction override. A scroll port can use that padding path but fails ordinary size/paint changes. I reran the release documentation example in the summary verbatim on an El under a fixed Row. Both retained paths report `unsupported change policy: group size requires a literal pixel dimension`. A single content-width label worked. A literal cross-axis change works for fill-height Column or fill-width Row, not a general two-pixel linear box. Other exceptions depend on the surrounding tree.

**M5 — value envelopes.** 65,536 vs 65,537 matters for entrance/exit size and translation, entrance paint scale, change translation/paint scale and changing padding. A large base translation can invalidate a different exit field. Animated layout scale must stay in `[1/65536, 65536]`. Changed alpha requires `[0,1]`; static alpha is not governed by that rule. Ordinary changed pixels have a separate `2^64` source envelope. Tested `1.9e19` failed as a width change. These are not universal limits on static pixels or regular El movement.

**Checks:** `wire.rs::decode_funded`, `wire/regular.rs::{rows,validate_exit,Spec::supports_enter,Spec::entrance_axes}`, `mod.rs::Attrs::bounded_pixel_axes`, `rotation.rs::Subtree::with_layout`, `wire/batch/layout_sites.rs::check_exit_site`.

## 5. Combinations that fail despite simpler controls

| ID | Lost combinations and controls |
|---|---|
| C1 — one clock | Regular font size + anything other than letter/word spacing fails, including `Font.size` + `Font.color`. `spacing` and `spacing_xy` together are treated as duplicate animation fields. Both forms alone passed on El. |
| C2 — materials | Gradient/shadow/tint + translation, alpha, rotation, scale, font spacing or size dimensions can fail even on El. `unsupported color 3` can mean **gradient in an unsupported combination**, not a bad stop. Compound tracks recognize compatible ink, shadow, padding, spacing, radius and border fields, not arbitrary fields; non-SVG tint still fails. Tested gradient + border and shadow + padding passed on more owners than a singleton. |
| C3 — file tables | Even identical source/fit keys ordinarily need an El and only background, X/Y and/or alpha. Adding paint rotation, an interaction style or size exit can reject it. A **base** file with animated solid ink is P1, not this case. |
| C4 — row encoding | Above 32 frames the variable-row paths narrow. Alternating named `:red`/`:blue` scalar backgrounds and pixel/fill rows passed at 32 and failed at 33 and 40. Equal-size numeric controls passed. Single long gradient/shadow tables with named or mixed RGB/RGBA colors can fail; uniform RGB gradient controls passed. Long solid SVG tint failed (`animated SVG tint requires a gradient`). In separate 2/32/33-row comparisons, changing from solid RGB to a two-stop RGB gradient or back, alternating RGB and RGBA gradients, and mixing RGB and RGBA stops all worked through 32 but failed at 33 on background, border, font, SVG and shadow. Even a uniform RGB **gradient shadow** failed at 33. Do not assume a blanket 32-frame cap. |
| C5 — material bounds | Named `:transparent` as animated gradient stop, shadow color or SVG tint fails despite static transparency. 257-stop animated gradients failed (`animated SVG gradient exceeds 256 stops` also occurs **outside SVG**). Eight named shadows passed at two rows but failed at 33; nine named shadows failed at both. Nine uniform RGB shadows **passed** at both lengths alone but **failed** with an additional border-width field (`too many mixed shadow slots`); eight with the border passed. |
| C6 — selected styles | Eligibility considers **all** potential overrides, not only the active one. A mouse-over radius, border width, shadow, file, gradient, metric, alignment, decoration or transform commonly invalidates an otherwise valid regular/enter/change policy. Solid background, font, border and alpha channels have narrower exceptions. E.g. entering background + hover background fails; entering background + hover font color passes. Regular alpha + hover alpha fails; regular X + hover alpha passes on El. A padding change + even a solid hover fails. Exit alone accepted the tested ordinary El hover styles. |
| C7 — entrance → regular | A legal regular table need not be a legal successor. Entrance alpha followed by regular padding, border, shadow, gradient, font-size or layout-transform animation fails; bounded paint and qualified literal size successors passed. A captured entrance also constrains later patches that omit it. |
| C8 — entrance + change | Non-El container entrance + change is refused. On El the changed fields must qualify for the captured handoff. Enter X + change alpha fails; matching X → X passed in the fixed leaf. Layout transformation, padding and competing styles/exits add restrictions. |
| C9 — regular + change | Even **disjoint** clocks can fail: regular padding + change X, regular size + change opacity, compound material + change, scroll tracking or layout scale with paired policies. Independent paint + literal change can pass. A single fill change with a regular table is much narrower (alpha, qualified pool). Adding an exit or interaction state can invalidate the pair. Same-field regular + change was already rejected. |
| C10 — exit + other clocks | Regular layout turn + size exit fails live, though translation/alpha exit can work. A size-changing exit also blocks some file, entrance and disjoint combinations. Individually valid exit, entrance and state overrides do not imply the three can coexist. |

**Checks:** `wire.rs` (disjoint, successor, owner and style checks), `wire/states.rs::{classify_ink,paint_channels}`, `wire/regular.rs`, `wire/regular/{compound,material}.rs`, `rotation.rs::accepts_enter_successor`. `lib/emerge_skia/feature_projection.ex` is the optional skip path, **not** the strict native oracle.

## 6. Layout dependencies: where the same table stops working

`p` = pixel, `f` = plain fill, `u` = weighted fill, `c` = content. Unless noted these are **live** rules. Detached rendering often accepts row zero without proving that the rest can run.

| ID | Lost combinations / closest positive controls |
|---|---|
| G1 — regular symbolic | On a plain El in the matching fixed Row/Column, every ordered pair from `{p,f,u,c}` passed both once and looping in the simple fixture. At viewport root and Nearby only `p→p` passed. On the opposite linear axis only `p→p` and looping `p→f` passed. WrappedRow accepted additional width `p→f`, once `p→u`, not general height or content transitions. Owner auto axis, scroll, layout transform, overrides, moving hosts, text or turned peers can independently invalidate the lane. |
| G2 — fill change | Ordinary Row for W, Column for H; independently offered fixed main axis or viewport-root plain fill. A nested fill host, content host, Nearby, wrong axis, plain text sibling, rotated peer, or competing active peer can invalidate it. Fixed, plain/weighted fill and some capped passive peers passed. Adding a regular alpha clock introduces an eight-participant bound and further peer restrictions. |
| G3 — content W change | Ordinary label route: unpadded El with a single unpadded single-line Text, at root or in Row. Wrappers, images, empty content, Column parent, border/padding and negative inherited letter spacing can fail. The content-width Row alternative requires bounded fixed height, plain layout, independent measured children and ordinarily a Row/WrappedRow host. Not a general intrinsic-width animation. |
| G4 — content H change | Accordion route: fill-width content-height El or Column in an ordinary independently sized Column. El is unpadded and expects `none()` or a fill-width single-text Paragraph, not bare text, a nested button, image or multi-run paragraph. Column accepts more independently fitted children and bounded insets, not arbitrary fill-dependent children. Fixed-height parent Column, unsupported deeper host, scroll, transforms, states, wide scale/metrics or negative spacing can fail. Different from lifecycle disclosure. |
| G5 — symbolic lifecycle | The tested El entrance exception was two keys, once, width `p→f` in a stationary pixel Row, independent leaf, ≤8 participants. Weighted fill, height, reverse direction, non-leaf, Nearby, ninth participant or an unqualified host failed. Ordinary symbolic exits failed. The Aerie exception is **exactly** height-only `p→c` enter / `c→p` exit, once, plain fill-width content-height Column; scrolling is allowed. Other shapes, regular animation or competing geometry do not inherit this exception. |
| G6 — multi-axis and mixed fields | Arbitrary two-axis symbolic tables and size + opacity are not generally admitted. Paired pixel → fill dimensions need a qualified leaf and independent linear offer, or a qualified viewport linear parent. Root El, text-bearing El, overlay, inset, port and extra/incorrectly sized peers failed. Two content goals are a special once-only linear-parent case. Symbolic + numeric cross keys are a narrow projected loop. Mixed fill/alpha handoff needs matching keys, axis, owner and sibling; a lone regular width + alpha `p→f` failed. |
| G7 — moving parents | Row-width / Column-height symbolic drivers need viewport or a definite cross offer, ordinary independent El leaves, not arbitrary container contents. Weighted parents need a matching fixed outer lane and passive fill. Natural parents need a qualified once-only trajectory and compatible direct children; spacing, padding, mounts, child role, direction and repeat matter. A moving main pool with a moving regular child cannot generally absorb two passive peers. |
| G8 — joint peers | Perturbing one sibling can invalidate the whole pool. A width entrance or fill→pixel mover beside one finite `p→f` mover passed; adding a second such peer failed. One looping `p→f` beside finite movers passed at 33 total and failed at 34. A `p→c` Row over looping children passed at 32 and failed at 33. More than one loop, weighted loops, reversals, repeats, adjacent keys, projected transforms and upward dependencies each have narrower permitted arrangements. **Not a universal child cap**: 34 uniform finite movers passed. |
| G9 — reflow | Independent width/height driver with opposite-axis change: alternating bounded pixel and plain fill keys; a sole fixed-cell WrappedRow, Paragraph, TextColumn or qualified Slider in a Row with a definite driver offer, or Column for a width driver. One owner (child or host), not both. Ordinary prose text instead of fixed cells, default Slider slots, extra peer, nonpixel host, wrong parent, weighted/content driver, insets, scroll or style can fail. A three-key alternating run did pass in qualified cases. |
| G10 — detached-only reflow | A fixed-axis Row owns the opposite `change(content)`; its sole WrappedRow with one pixel El loops `p→f` on W or H, or its sole Column does so on W. All three live uploads delivered, but detached refused: `a reflow change needs an independent pixel Row` or `content width Row requires independent measured children`. Check the detached driver removal before validating the parent. |
| G11 — Slider slots | Explicit track/filled-track width was **already** forbidden. New losses include widthless El rails with regular W+H, W+X or W plus a hover override, and a widthless Row rail with regular W. Simple widthless El W, W+alpha and qualified `p→f` controls passed. A thumb is not an imposed rail: it can take a literal width but does not thereby qualify for symbolic width animation. |

**Checks:** `wire/regular.rs` (`Spec::validate_pool`, `box_keys`, `mixed_fill`, `reflow_keys`, `fill_entrance`, `content_height`), `wire/batch/layout_sites.rs`, `rotation.rs::Subtree::with_layout`, `scale.rs::Inputs::child`, `wire/batch/domains.rs`. Several native errors give the first failed interpretation (`expected pixel length`, `fill-width change ...`) even for a different intended feature; inspect parent and sibling declarations before diagnosing a bad keyframe.

## 7. History-dependent refusal

For example, keep the same keyed owner under a fixed Row and wait for the source frame before patching:

```elixir
owner = fn width_attr ->
  row([width(px(80)), height(px(48))], [
    el([key(:a), width_attr, height(px(10))], text("T"))
  ])
end
changed = fn n -> Animation.change([width(px(n))], 333, :linear) end
source = owner.(width(px(12)))
attached = owner.(changed.(12))
target = owner.(changed.(15))
```

Both `source` and `target` mount on their own. Retained refuses `source → target`; the tested `source → attached` and existing-policy `attached → target` transitions pass individually. This distinguishes attachment from retargeting without assuming anything about the intermediate pixels.

These counts cover **only the 299 patches whose old sequence and current cold destination passed**. The first failing check is counted once. A separately built destination is not proof that the transition is legal.

| ID | Count | Reproduction / native rule |
|---|---:|---|
| H1 | 158 | Attach a size policy while changing the pixel target, e.g. plain width 12 → `change(width(px(15)))`. Also auto/fill/content sources, some sampled predecessors and groups. `attach pixel-width change at the unchanged plain width before retargeting` can be a height/group failure too. Compare the two controls above. |
| H2 | 77 | Switch width to height, scalar size to group, group masks or target kinds on the same occurrence. `switching size-change axes or target kinds is unsupported`. Some same-axis pixel/fill and paired continuations pass. |
| H3 | 3 | Introduce an accordion content-height change after mount, even on an already content-height Column. `content height policy must be present from mount`. |
| H4 | 24 | Captured entrance followed by incompatible regular/change or interaction declarations. E.g. enter translation → focused border width on the retained child. Removing the enter attribute is not a remount. |
| H5 | 18 | Captured layout scale/turn loses independent pixel El qualification: changed axes, exit, hover, scroll or incompatible successor. Valid sequential transform replacements also passed; not a prohibition on all replacements. |
| H6 | 11 | Captured fill entrance no longer has the required independent leaf or compatible animation on update. |
| H7 | 5 | Four captured pixel entrances lost independent axes; one disclosure replaced by a styled content Column lost its captured content qualification. |
| H8 | 1 | Remove an El with a height change to `px(70_000)` and a width exit. Upload worked; removal failed `departing size requires bounded literal axes`. Switching to translation exit passed. So did making 70,000 the plain height and changing X instead. The cut examines **all held axes**, not just the exit field. |
| H9 | 2 | Installed ghosts can exhaust distinct declared font sizes or live storage while their replacements mount; see §8. |

The 20 other patch refusals reproduce cold: changed text, negative padding, unqualified entrance/exit, incompatible regular typography, inherited metric, sibling/parent offer, content target, and font cardinality. A patch can fail because an *unchanged* descendant or peer no longer qualifies. Plain keyed kind changes, moves, ordinary↔Nearby moves and removal with a bounded exit passed the controls. Do not equate public keyed replacement with an invalid raw ID changing native kind.

The 69 sequences that failed **before** patch were `edit/{scale,turn,enterfill}` to each of the 21 tested destinations (plain, width, height, group, pair, trio, opacity, padding, fill, content, hover, hoverbg, loop, fixed, rot, zoom, shared, sizepaint, scroll, auto, exit), plus `accordion/height` to each of height, content, disclose, plaincontent, pad and hover. Only `accordion/height/height` failed at both ends. This is separate from the `H/R` list.

**Checks:** `wire/batch.rs` (old vs next size policy), `rotation.rs` (captured geometry), `wire/batch/layout_sites.rs` (resident ancestors), `wire/publisher/departing.rs::Departure::prepare`, `motion/exit.rs::Pose::for_cut`. The latter also checks actual installed size against the pixel envelope. That additional error is source evidence, not a separately counted reproduction.

## 8. Aggregate limits, not per-element bans

- **Q1 — 64 distinct declared font sizes.** A Column with 64 different sizes passed; 65 and 66 failed both paths, including sizes only in inactive focus styles or on Els with `none()`. 66 equal sizes passed. Replace 64 keyed Els by 64 different keyed sizes: succeeds without exits, fails with alpha exits (`too many distinct declared font sizes`). `text.rs::Sizes`, `decoration.rs::declared_font_sizes`, `wire/publisher{,/departing}.rs`.
- **Q2 — default workspace.** Scrolling 80×48 Column, keyed fill-width × 24 px fields, `Event.on_change(:msg)`, value `"a"`. Five multiline fields passed, six through eight and 12/16/24/32 failed live. Single-line forms passed at 200, 300, 400, 425 and 450, failed at 475, 500 and 600. Old live and both detached paths passed. Labels passed at 1,000 and 5,000. These are sampled thresholds for this fixture, not maximum form sizes.
- **Q3 — overlap and headroom.** Replacing four multiline fields by four new keys worked without exit and failed with alpha exits. Conversely, growing five to six in place worked where cold six failed, with or without the exit policy. Default workspace credit is 512 MiB with 80% growth headroom; retained capacity, growth dimensions, frozen data and reader overlap matter. `live transaction exceeds storage limit` is not RSS and not transient pinned-reader `busy`. See `wire/publisher.rs::Capacity`, `storage.rs`, `paint/recording/admission.rs`. Preserve the already-fixed 200-field single-line case, independent input limits and installed read-only ghosts.
- **Q4 — structural limits (source review, not counted as old successes).** A 64 MiB message limit, expanded attribute and full-declaration bounds after patch, one million records/nodes, depth 512 including visual overlap checks, and separate proof, occurrence, document and workspace budgets can reject otherwise ordinary combinations. Current nested El controls passed at depth 512 and failed at 513. The separate release depth run terminated with signal 11 before producing a comparison; **no confirmed depth regression claimed**. Do not remove these limits on inference. The old 16-bit string and child-count encodings also cannot establish valid unbounded historical input.

## 9. Prioritized follow-up plan

- [x] **P0:** File opens, warm-picture lookup and refresh now follow the selected declaration rather than sampled paint. A solid keyframe hides the file without losing it. On removal, cancel live subscriptions and freeze only the displayed artwork. The [serial frame tests](../test/emerge_skia/animated_background_test.exs) cover both helpers on all four owners plus width-and-color El, with a real PNG and a missing tiled file. They compare live endpoints, restored backgrounds and detached output. [Fixed-clock tests](../native/emerge_skia/src/tree/tests/motion/exit/backgrounds.rs) cover replacement, refresh, stale tickets, warm SVGs, queued and in-flight cancellation, and exit replay before and after release. No admission changes.
- [x] **S1:** Standalone `text/1` preserves spaces and explicit LF, CR and CRLF, without soft wrapping. This deliberately improves on the release’s single baseline, not just its acceptance. See [D32](../guides/internals/retained-decisions.md#d32-preserve-explicit-line-breaks-in-standalone-text), [label frames and clicks](../test/emerge_skia/preformatted_text_test.exs), [native layout and sealed readers](../native/emerge_skia/src/tree/tests/text_align/preformatted.rs) and [paragraph moves](../native/emerge_skia/src/tree/tests/prose.rs). The historical counts above are unchanged.
- [x] **S2 and S3 (file backgrounds):** Restore independent file backgrounds on every block owner. Reject them on inline paragraph spans, including dormant styles; the release ignored them on text continuations. Inline color backgrounds are unchanged. [D33](../guides/internals/retained-decisions.md#d33-keep-block-backgrounds-independent-of-foreground-media) records the tests, separate subscriptions, sizing and exit rules.
- [x] **S3 (scrollbars):** Keep enabled scrollbars on inline `el` spans rejected. v0.5.1 did not draw scrollbars on those fragments. [D34](../guides/internals/retained-decisions.md#d34-reject-scrollbars-on-inline-paragraph-spans) · [Installed float, rejected edits on both axes and valid retry](../test/emerge_skia/paragraph_flow_test.exs).
- [x] **Nearby visibility:** [D35](../guides/internals/retained-decisions.md#d35-test-each-nearby-attachment-edge-independently) gates each directional panel on its own host edge, including the [tooltip on a wrapped inline phrase](../test/emerge_skia/nearby_layers_test.exs). This does not add new kinds of paragraph children.
- [x] **S4:** [Inline blocks](../guides/internals/retained-decisions.md#d36-place-inline-blocks-as-single-line-items) now participate in line layout as indivisible items and support all six Nearby positions. Keep words, text continuations and floats distinct. [Public owner matrix and clicks](../test/emerge_skia/inline_blocks_test.exs) · [Pinned readers and closed moves](../native/emerge_skia/src/tree/tests/nearby/inline.rs).
- [x] **S5:** [D37](../guides/internals/retained-decisions.md#d37-scroll-wrapped-editor-rows-and-reveal-the-caret) enables explicit scrollbars on multiline editors, preserving soft wrapping and automatic reveal. Image/SVG and single-line inputs reject scrollbar declarations with specific diagnostics. [Installed and detached controls](../test/emerge_skia/multiline_scroll_test.exs).
- [x] **S6:** [D38](../guides/internals/retained-decisions.md#d38-restrict-foreground-fit-and-change-handlers-to-their-owners) keeps rejecting misplaced `image_fit/1` and `Event.on_change/1` and names the supported elements. [Detached, upload and patch controls](../test/emerge_skia/attribute_owners_test.exs).
- [x] **S7:** [D39](../guides/internals/retained-decisions.md#d39-apply-interaction-tints-only-to-svg-elements) keeps interaction tints exclusive to `svg/2` and names the required owner. [Solid and gradient rejection, retries and installed state priority](../test/emerge_skia/attribute_owners_test.exs).
- [x] **S8:** [D40](../guides/internals/retained-decisions.md#d40-compose-layout-and-paint-transforms) composes base and interaction paint transforms after layout, including same-list pairs that v0.5.1 refused. Animation ownership stays separate. [Installed frames and clicks](../test/emerge_skia/static_transforms_test.exs).
- [x] **P1 (V3 spacing):** [D41](../guides/internals/retained-decisions.md#d41-allow-signed-layout-gaps) restores signed layout gaps, including backwards advances, without changing size or inset validation. [Installed and detached layouts](../test/emerge_skia/signed_spacing_test.exs) · [Scrolling and pinned readers](../native/emerge_skia/src/tree/tests/scrolling/window_lookup.rs).
- [x] **P1 (Q1):** [D42](../guides/internals/retained-decisions.md#d42-budget-font-resources-not-declared-sizes) removes the 64-size declaration ceiling while preserving font resource limits. [Exit overlap and cleanup](../native/emerge_skia/src/tree/tests/motion/exit/cohorts.rs) · [Public controls](../test/emerge_skia/font_size_admission_test.exs).
- [x] **P1 (Q2–Q3, short forms):** [D43](../guides/internals/retained-decisions.md#d43-share-one-position-per-decorated-multiline-row) reduces multiline decoration storage. [Six and eight cold fields and four-for-four fading replacement](../native/emerge_skia/src/tree/tests/motion/exit/cohorts.rs) fit without a quota bump or shared editing limit. [Accounting](input-parity.md#step-4-multiline-geometry). Keep the Aerie, scrolling padding, disclosure and editable-table controls green.
- [ ] **Q2 larger forms:** After D43, a cold live rerun of the §8 multiline fixture installed 5/6/7/8 fields at both headrooms and 12 at 0%. The 12-field probe at 80% and 16/24/32 at both still exceeded the workspace budget. Further reductions must preserve independent maximum predictions, including those outside the viewport.
- [x] **P1 (C1 spacing):** [D44](../guides/internals/retained-decisions.md#d44-resolve-keyframe-spacing-in-declaration-order) resolves ordered keyframe spacing aliases before encoding and rejects ambiguous maps. [Animation controls](../test/emerge_skia/signed_spacing_test.exs).
- [x] **P1 (C1 typography):** [D45](../guides/internals/retained-decisions.md#d45-sample-solid-font-color-and-metrics-together) restores regular solid font color alongside font size and text spacing on typography owners. [Sampled frames and caret positions](../native/emerge_skia/src/tree/tests/motion/sampled_layout.rs) · [Both feature policies](../test/emerge_skia/sampled_styles_test.exs). Other combinations remain open.
- [x] **P1 (M1–M4 tint ownership):** [D48](../guides/internals/retained-decisions.md#d48-require-an-svg-foreground-for-animated-tints) rejects `Svg.color/1` on non-SVG owners across all four helpers rather than accepting a tint v0.5.1 ignored. [Builder and renderer checks](../test/emerge_skia/attribute_owners_test.exs). Playback eligibility on `svg/2` is a separate question.
- [x] **P1 (M1 regular paint):** [D49](../guides/internals/retained-decisions.md#d49-animate-the-painted-box-of-media-and-controls) restores bounded regular paint on media, editors and sliders. [Installed frames](../test/emerge_skia/block_paint_animation_test.exs) · [Pinned local picks and all three editor states](../native/emerge_skia/src/tree/tests/motion/transforms.rs). For entrance handoffs, keep the captured policy offset separate from all four slider parameter offsets.
- [x] **P1 (G9 slider value):** [D50](../guides/internals/retained-decisions.md#d50-keep-slider-parameters-separate-from-reflow-timing) fixes incorrect slider travel and stepping on an already admitted reflow lane. [Installed frame and keyboard controls](../test/emerge_skia/slider_input_test.exs). This was a visual and input regression, not a counted refusal.
- [x] **P1 (M1–M2, M4 interaction priority):** [D51](../guides/internals/retained-decisions.md#d51-apply-interaction-colors-and-opacity-after-sampling) restores hover, focus and press over solid background, border and font colors and opacity. [Captured entrances, installed handoffs and masked retargets](../native/emerge_skia/src/tree/tests/motion/disjoint/priority.rs). Material tables remain separate.
- [x] **P1 (M2, C7 paint entrances):** [D52](../guides/internals/retained-decisions.md#d52-capture-paint-entrances-on-media-and-controls) restores bounded paint entrances and regular paint successors on six media and control owners. [Public frames](../test/emerge_skia/block_paint_animation_test.exs) · [Slider value edit, delayed handoff and inverse picks](../native/emerge_skia/src/tree/tests/motion/transforms.rs).
- [x] **P1 (C5, V4 named colors):** [D53](../guides/internals/retained-decisions.md#d53-resolve-animated-color-names-like-static-paint) restores `:transparent` in supported material tables and keeps palette-only names under optional projection. Unknown names reject instead of painting white. [Frames and rejected patch retry](../test/emerge_skia/regular_materials_test.exs). Long tables and material bounds remain separate.
- [x] **P1 (M3 solid background exits):** [D54](../guides/internals/retained-decisions.md#d54-start-background-exits-from-displayed-ink) restores solid background exits from the displayed color. An absent background now starts clear, not at the authored first key. [Installed and detached frames](../test/emerge_skia/live_exit_test.exs) · [Interrupted clocks and material refusal](../native/emerge_skia/src/tree/tests/motion/exit/backgrounds.rs). Other exit fields and material transitions remain separate.
- [x] **P1 (M3 file to color):** [D55](../guides/internals/retained-decisions.md#d55-crossfade-the-displayed-file-into-the-exit-color) blends the displayed file into a solid exit color, including transparent pixels and fit margins. [Pinned frames](../native/emerge_skia/src/tree/tests/motion/exit/backgrounds.rs) · [Installed and detached output](../test/emerge_skia/image_backgrounds_test.exs).
- [x] **P1 (M3 color to file):** [D56](../guides/internals/retained-decisions.md#d56-preload-one-exit-image-behind-a-solid-color) permits exit-only mixes of solid colors and a single file/fit in both directions. This intentionally extends v0.5.1. [Cold loads and rejected replacement retry](../native/emerge_skia/src/tree/tests/motion/exit/backgrounds.rs) · [Public exit tables](../test/emerge_skia/image_backgrounds_test.exs).
- [x] **P1 (M3 gradient backgrounds):** [D57](../guides/internals/retained-decisions.md#d57-crossfade-exit-gradients-with-different-stop-counts) interpolates equal stop counts and solid peers, and deliberately extends v0.5.1 by crossfading unlike gradients on exit. [Fixed-clock comparisons and nested cuts](../native/emerge_skia/src/tree/tests/motion/exit/gradients.rs) · [Installed hover, detached validation and retry](../test/emerge_skia/live_exit_test.exs).
- [x] **P1 (M3 file and gradient):** [D58](../guides/internals/retained-decisions.md#d58-crossfade-a-file-and-a-gradient-on-exit) extends exit crossfades to a file and a gradient in either direction, preserving the single source and fit. [Frozen pixels](../native/emerge_skia/src/tree/tests/motion/exit/gradients.rs) · [Installed and detached output](../test/emerge_skia/image_backgrounds_test.exs).
- [x] **P1 (M3 border color):** [D59](../guides/internals/retained-decisions.md#d59-start-border-color-exits-from-displayed-ink) starts from installed border ink or transparent, without adding width. Border and background gradients interpolate or crossfade independently on one clock. [Retained frames](../native/emerge_skia/src/tree/tests/motion/exit/gradients.rs) · [Mounted and detached checks](../test/emerge_skia/live_exit_test.exs).
- [x] **P1 (M3 typography):** [D68](../guides/internals/retained-decisions.md#d68-start-typography-exits-from-displayed-metrics) restores independent size, signed letter spacing and signed word spacing exits alongside font color. Start from installed local or inherited metrics and preserve overrides, wrapping, editor visuals and sibling input. [Installed samples and admission](../native/emerge_skia/src/tree/tests/motion/exit/typography.rs) · [Both policies and retry](../test/emerge_skia/live_exit_test.exs).
- [x] **P1 (M3 layout scale):** [D69](../guides/internals/retained-decisions.md#d69-exit-from-the-displayed-local-layout-scale) restores layout scale exits from the displayed factor or 1. Preserve ordinary reflow and inherited metrics, check bounds through the frozen subtree and reject competing paint scale. [Installed samples and admission](../native/emerge_skia/src/tree/tests/motion/exit/layout_scale.rs) · [Both policies and retry](../test/emerge_skia/live_exit_test.exs).
- [x] **P1 (M3 fixed-pixel layout rotation):** [D70](../guides/internals/retained-decisions.md#d70-rotate-the-installed-local-box-on-exit) restores signed layout rotation exits from the displayed angle or zero, including simultaneous layout scale. Preserve local axes and reflow siblings at the projected bounds. [Installed samples and retry](../native/emerge_skia/src/tree/tests/motion/exit/layout_turn.rs) · [Both policies](../test/emerge_skia/live_exit_test.exs).
- [x] **P1 (M3, C10 rotating pixel sizes):** [D71](../guides/internals/retained-decisions.md#d71-resize-the-local-box-before-rotating-it-on-exit) restores simultaneous pixel-size and layout rotation exits, including size exits interrupting a regular turn. Use displayed local lengths, not the rotated footprint, even when a fade interrupts a resize. [Reflow, hits and admission](../native/emerge_skia/src/tree/tests/motion/exit/layout_turn.rs) · [Regular policy retention](../test/emerge_skia/layout_card_test.exs).
- [x] **P1 (M3 rotating content height):** [D72](../guides/internals/retained-decisions.md#d72-remeasure-content-height-before-projecting-an-exit) allows omitted or content height with a literal pixel width. Rewrap at each sampled width before rotating and distributing remaining space. [Installed samples and reflow](../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/content.rs) · [Both policies](../test/emerge_skia/live_exit_test.exs).
- [x] **P1 (M3 rotating content width):** [D73](../guides/internals/retained-decisions.md#d73-repack-content-width-at-the-exiting-height) allows natural width with pixel height. Repack at each sampled height and layout scale before rotation and sibling allocation. Keep automatic fill and symbolic keys separate. [Installed frames and hits](../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/content.rs) · [Live and detached](../test/emerge_skia/live_exit_test.exs) · [Automatic fill](../test/emerge_skia/layout_card_test.exs).
- [x] **P1 (M3 rotating two content axes):** [D74](../guides/internals/retained-decisions.md#d74-rotate-an-exit-sized-entirely-by-content) remeasures both axes at each sample before rotation. Insets, gaps, typography and scale can change together. Keep fill, symbolic keys and circular dependencies separate. [Installed geometry, hits and retry](../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/natural.rs) · [Both policies](../test/emerge_skia/live_exit_test.exs).
- [x] **P1 (M3 rotating cross fill):** [D75](../guides/internals/retained-decisions.md#d75-fill-the-independent-cross-axis-before-rotating-an-exit) pairs a pixel axis with independently offered Row height or Column width. Follow the current inner offer without rescaling it. Preserve exit ticks across concurrent patches, including on fixed boxes. [Installed and projected paths](../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/cross.rs) · [Row](../test/emerge_skia/live_exit_test.exs) · [Column](../test/emerge_skia/layout_card_test.exs).
- [x] **P1 (M3 rotating cross fill with content):** [D76](../guides/internals/retained-decisions.md#d76-measure-content-against-the-filled-cross-axis-on-exit) rewraps a paragraph at the supplied Column width or repacks a wrapped column at the supplied Row height before turning. Neither dimension can be keyed. [Parent edits and hits](../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/cross.rs) · [Packing and retry](../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/content.rs) · [Both policies](../test/emerge_skia/live_exit_test.exs).
- [x] **P1 (M3 rotating weighted cross fill):** [D77](../guides/internals/retained-decisions.md#d77-use-ordinary-layout-for-weighted-cross-axis-fill-on-exit) preserves the installed weight and uses ordinary layout to resolve the same independent cross-axis offer as plain fill. [Native parity and refusal checks](../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/cross.rs) · [Mounted and detached](../test/emerge_skia/live_exit_test.exs) · [Inherited offers](../test/emerge_skia/layout_card_test.exs).
- [x] **P1 (M3 ordinary rotation sizing):** [D78](../guides/internals/retained-decisions.md#d78-leave-unkeyed-dimensions-to-ordinary-layout-on-exit) supersedes the earlier unkeyed-axis restrictions. Keep installed sizing rules and use ordinary layout for main-axis shares, automatic fill and bounds. Check circular dependencies at removal and on later edits. [Installed geometry, hits and retry](../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/natural.rs) · [Both policies](../test/emerge_skia/live_exit_test.exs).
- [x] **P1 (M3 spacing):** [D67](../guides/internals/retained-decisions.md#d67-interpolate-installed-signed-gaps-on-exit) samples signed X/Y gaps from the installed pair across mixed scalar and split keys. Preserve wrapping, even placement, overlap order and sibling input. [Installed samples](../native/emerge_skia/src/tree/tests/motion/exit/spacing.rs) · [Both policies](../test/emerge_skia/signed_spacing_test.exs) · [Patch retry](../test/emerge_skia/live_exit_test.exs).
- [x] **P1 (M3 padding):** [D66](../guides/internals/retained-decisions.md#d66-animate-displayed-padding-independently-on-exit) interpolates displayed padding per side across mixed keys. Add border widths independently, including simultaneous width exits. [Installed samples and admission](../native/emerge_skia/src/tree/tests/motion/exit/widths.rs) · [Both policies](../test/emerge_skia/live_exit_test.exs) · [Bitmap clipping](../test/emerge_skia/image_backgrounds_test.exs).
- [x] **P1 (M3 border widths):** [D65](../guides/internals/retained-decisions.md#d65-add-exiting-border-widths-to-displayed-padding) interpolates installed widths per side across mixed keys. Preserve displayed padding and ordinary fixed/content sizing, even without border color. [Installed samples and retry](../native/emerge_skia/src/tree/tests/motion/exit/widths.rs) · [Both policies](../test/emerge_skia/live_exit_test.exs) · [Media](../test/emerge_skia/image_backgrounds_test.exs).
- [x] **P1 (M3 corner radii):** [D64](../guides/internals/retained-decisions.md#d64-interpolate-each-displayed-corner-on-exit) starts at the installed corners or zero and interpolates each independently, including mixed uniform and per-corner keys. Keep ordinary clipping and layout. [Installed samples and retry](../native/emerge_skia/src/tree/tests/motion/exit/radii.rs) · [File and media masks](../test/emerge_skia/image_backgrounds_test.exs) · [Both policies](../test/emerge_skia/live_exit_test.exs).
- [x] **P1 (M3 shadows and glows):** [D63](../guides/internals/retained-decisions.md#d63-pair-outer-and-inner-shadows-separately-on-exit) pairs installed outer and inner shadows independently, fades unmatched shadows and applies exit gradient rules. An enclosing removal freezes the installed child instead of accessing its retired clock. [Pinned samples, full stacks and retry](../native/emerge_skia/src/tree/tests/motion/exit/shadows.rs) · [Live and detached](../test/emerge_skia/live_exit_test.exs).
- [x] **P1 (M3 paint transforms):** [D62](../guides/internals/retained-decisions.md#d62-preserve-signed-turns-and-zoom-on-paint-exits) restores paint rotation and scale on exit. Start at the installed signed angle and zoom, defaulting to 0° and 1. Keep layout transform ownership separate. [Full turns, interruptions and nested cuts](../native/emerge_skia/src/tree/tests/motion/exit/transforms.rs) · [Mounted and detached](../test/emerge_skia/live_exit_test.exs).
- [x] **P1 (M3 SVG tint):** [D61](../guides/internals/retained-decisions.md#d61-start-svg-tint-exits-from-displayed-artwork) starts from the installed tint or crossfades the original composited artwork into the destination tint. Preserve transparent regions and independent background paint. [Frozen and interrupted tints](../native/emerge_skia/src/tree/tests/motion/exit/tints.rs) · [Mounted and detached SVGs](../test/emerge_skia/svg_pictures_test.exs).
- [x] **P1 (M3 font color):** [D60](../guides/internals/retained-decisions.md#d60-start-font-color-exits-from-displayed-text-ink) starts from displayed text ink including inherited gradients or default black. Preserve explicit descendant colors and sample font, border and background independently. [Installed readers and nested exits](../native/emerge_skia/src/tree/tests/motion/exit/fonts.rs) · [Live and detached](../test/emerge_skia/live_exit_test.exs).
- [x] **P1 (G10 detached reflow):** [D79](../guides/internals/retained-decisions.md#d79-keep-the-reflow-axis-when-exporting-the-first-key) fixes all three detached-only refusals. Keep the child's axis for parent validation and lay out its first pixel key without a clock. [Live, detached and ordinary references](../native/emerge_skia/src/tree/tests/motion/reflow.rs) · [RGBA and PNG](../test/emerge_skia/live_feedback_group_test.exs).
- [x] **P1 (G11 custom Slider rails):** [D80](../guides/internals/retained-decisions.md#d80-use-the-imposed-slider-width-for-rail-layout) distinguishes sampled and declared width on both rails. Restore regular El width with height, movement or interaction ink and Row width. Split the imposed travel normally, including without animation. [Ordinary frames and sparse edits](../native/emerge_skia/src/tree/tests/slider/rails.rs) · [Both policies and local clicks](../test/emerge_skia/slider_geometry_test.exs).
- [x] **P1 (M4, G2 mixed fill/pixel change):** [D81](../guides/internals/retained-decisions.md#d81-change-a-fill-share-and-a-pixel-dimension-together) restores the documented pair in an ordinary Row and the symmetric Column case. Resolve the share with its peers and retain independent installed clocks. [Sparse edits and interruptions](../native/emerge_skia/src/tree/tests/motion/sidebar/mixed_share.rs) · [Both policies, detached output and all three states](../test/emerge_skia/live_length_change_test.exs).
- [x] **P1 (C2 material and paint transforms):** [D82](../guides/internals/retained-decisions.md#d82-sample-material-ink-with-paint-transforms-and-opacity) restores gradients, shadows and SVG tint with regular translation, rotation, scale and opacity. [Five readers and interaction priority](../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Both policies and detached output](../test/emerge_skia/regular_materials_test.exs). Size, typography and file combinations remain separate.
- [x] **P1 (C3 file tables):** [D83](../guides/internals/retained-decisions.md#d83-bind-a-constant-file-once-for-regular-paint) binds the same file and fit once across regular paint keys. Keep solid interaction overrides and independent container size exits. [Installed file, transform and exit](../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Both policies and detached output](../test/emerge_skia/animated_background_test.exs).
- [x] **C3 follow-up (retained rendering):** [D84](../guides/internals/retained-decisions.md#d84-keep-bitmap-tile-periods-independent-of-decode-size) repairs a static tile-period error exposed by the animated file comparisons. [Cold and warm fits](../native/emerge_skia/src/tree/tests/images/backgrounds.rs) · [Single-axis transparency and clicks](../test/emerge_skia/image_backgrounds_test.exs).
- [x] **P1 (C4 regular materials):** [D85](../guides/internals/retained-decisions.md#d85-index-long-regular-material-tables-regardless-of-color-encoding) restores long standalone gradients, SVG tint and mixed shadow rows with the existing material index. [Late samples and invalid edits](../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Both policies and detached output](../test/emerge_skia/regular_materials_test.exs). Scalar and allocation tables remain separate.
- [x] **P1 (C4 regular scalar paint):** [D86](../guides/internals/retained-decisions.md#d86-index-long-regular-solid-paint-rows) restores unequal regular solid color rows, including alternating `:red`/`:blue`, and preserves phase when later fields reorder. [32, 33, 40 and 65 keys](../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Both policies and rejected edits](../test/emerge_skia/regular_materials_test.exs). Captured and symbolic tables are separate.
- [x] **P1 (C5 regular shadow stacks):** [D87](../guides/internals/retained-decisions.md#d87-validate-every-regular-shadow-slot-with-one-rule) restores mixed and compound shadow stacks through the existing one-byte count. Keep the 256-stop gradient bound. [Nine and 255 slots, sparse failures](../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Both policies and detached output](../test/emerge_skia/regular_materials_test.exs).
- [x] **P1 (C6 independent material styles):** [D88](../guides/internals/retained-decisions.md#d88-allow-independent-interaction-ink-with-standalone-materials) restores solid interaction ink on independent channels and opacity alongside a standalone gradient, shadow or tint. [Ordinary comparisons](../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Both policies and all three states](../test/emerge_skia/regular_materials_test.exs).
- [x] **P1 (C6 solid overrides of regular gradients):** [D89](../guides/internals/retained-decisions.md#d89-let-solid-interaction-colors-cover-sampled-gradients) applies state priority to the same color channel as a sampled gradient. [Hidden ticks and release](../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Installed exit ink](../native/emerge_skia/src/tree/tests/motion/exit/gradients.rs) · [Both policies](../test/emerge_skia/regular_materials_test.exs).
- [x] **P1 (C2 regular El materials and pixel dimensions):** [D90](../guides/internals/retained-decisions.md#d90-sample-literal-pixel-sizes-with-regular-el-materials) samples literal sizes alongside gradients and shadows before ordinary layout. [Text reflow, peer allocation and sparse rejection](../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Both policies and input](../test/emerge_skia/regular_materials_test.exs).
- [x] **P1 (C2 regular material typography):** [D91](../guides/internals/retained-decisions.md#d91-keep-sampled-font-metrics-with-regular-materials) restores regular gradient font ink with size and signed gaps and keeps sampled strike demand alongside compatible materials. [Inherited editor picks and all states](../native/emerge_skia/src/tree/tests/motion/sampled_layout.rs) · [Live and detached references](../test/emerge_skia/sampled_styles_test.exs).
- [x] **P1 (C1 typography with solid paint):** [D92](../guides/internals/retained-decisions.md#d92-combine-regular-typography-and-solid-box-paint) restores scalar paint and typography on the same regular clock for layout containers and editors. [Five ordinary references and all three states](../native/emerge_skia/src/tree/tests/motion/sampled_layout.rs) · [Both policies and local clicks](../test/emerge_skia/sampled_styles_test.exs).
- [x] **P1 (M1 single regular materials):** [D93](../guides/internals/retained-decisions.md#d93-allow-single-regular-materials-on-painted-boxes) restores single background, border and font gradients and shadow stacks on painted boxes. [Layout owners, states and Slider step](../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Media, controls and both policies](../test/emerge_skia/block_paint_animation_test.exs).
- [x] **P1 (M1/C2 control material paint):** [D94](../guides/internals/retained-decisions.md#d94-sample-material-paint-with-control-transforms) combines regular gradients and shadows with control transforms and opacity, including typography on editors. [Slider edits and installed listeners](../native/emerge_skia/src/tree/tests/motion/transforms.rs) · [Both policies and media](../test/emerge_skia/block_paint_animation_test.exs) · [Editor text](../test/emerge_skia/sampled_styles_test.exs).
- [x] **P1 (C6 padding change with interaction ink):** [D95](../guides/internals/retained-decisions.md#d95-keep-interaction-ink-during-padding-changes) restores solid interaction colors and opacity on eligible padding changes. [Installed retargets and scroll ports](../native/emerge_skia/src/tree/tests/motion/sidebar/insets.rs) · [Both policies and all three states](../test/emerge_skia/interaction_styles_test.exs).
- [x] **P1 (C6 linear cross-axis change with interaction ink):** [D96](../guides/internals/retained-decisions.md#d96-keep-interaction-ink-during-linear-cross-axis-changes) restores solid colors and opacity during a fill-height Column’s pixel width change or a fill-width Row’s pixel height change. [Sibling allocation and installed retargeting](../native/emerge_skia/src/tree/tests/motion/sidebar/insets.rs) · [Both policies](../test/emerge_skia/interaction_styles_test.exs).
- [x] **P1 (M4 standalone paint changes):** [D97](../guides/internals/retained-decisions.md#d97-change-paint-transforms-and-opacity-on-painted-boxes) restores translation, rotation, scale and opacity changes on painted boxes, without admitting size changes or extra clocks. [Slider step and editor picks](../native/emerge_skia/src/tree/tests/motion/transforms.rs) · [Both policies](../test/emerge_skia/block_paint_animation_test.exs).
- [x] **P1 (C6/C9 paired material states):** [D98](../guides/internals/retained-decisions.md#d98-keep-interaction-ink-on-paired-material-and-change-clocks) restores solid interaction ink and opacity when a regular El gradient or shadow stack runs alongside independent pixel or paint changes. [Installed retargets](../native/emerge_skia/src/tree/tests/motion/disjoint/priority.rs) · [Both policies](../test/emerge_skia/regular_materials_test.exs).
- [x] **P1 (C9 paired compound paint):** [D99](../guides/internals/retained-decisions.md#d99-pair-compound-paint-with-independent-changes) restores regular El gradients, shadows and scalar paint alongside disjoint pixel and paint changes. [Funding and state priority](../native/emerge_skia/src/tree/tests/motion/disjoint/priority.rs) · [Both policies](../test/emerge_skia/regular_materials_test.exs).
- [x] **P1 (C9 paired scalar paint on boxes):** [D100](../guides/internals/retained-decisions.md#d100-pair-independent-scalar-paint-clocks-on-painted-boxes) restores disjoint regular solid paint and paint changes on layout containers, media and controls. [Slider edits and local picks](../native/emerge_skia/src/tree/tests/motion/transforms.rs) · [Both policies](../test/emerge_skia/block_paint_animation_test.exs).
- [x] **P1 (C9 paired materials on boxes):** [D101](../guides/internals/retained-decisions.md#d101-pair-gradients-and-shadows-with-paint-changes-on-painted-boxes) restores gradients, shadows and SVG tint with disjoint paint changes on layout containers, media and controls. [Independent Slider parameters](../native/emerge_skia/src/tree/tests/motion/transforms.rs) · [Both policies](../test/emerge_skia/block_paint_animation_test.exs).
- [x] **P1 (C3/C9 paired file backgrounds):** [D102](../guides/internals/retained-decisions.md#d102-keep-a-constant-file-background-beside-an-independent-change) restores constant file keys alongside independent paint and eligible El pixel changes. [Installed timing](../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Both policies](../test/emerge_skia/animated_background_test.exs).
- [x] **P1 (C1/C9 typography and paint changes):** [D103](../guides/internals/retained-decisions.md#d103-keep-typography-running-during-independent-paint-changes) restores regular font metrics with disjoint paint changes on containers and editors. [Installed text and editor picks](../native/emerge_skia/src/tree/tests/motion/sampled_layout.rs) · [Both policies](../test/emerge_skia/sampled_styles_test.exs).
- [x] **P1 (C1/C9 typography and pixel changes):** [D104](../guides/internals/retained-decisions.md#d104-reflow-regular-typography-during-el-pixel-changes) restores regular font metrics with independent El pixel changes. [Installed retargets](../native/emerge_skia/src/tree/tests/motion/disjoint/priority.rs) · [Ordinary sibling input](../test/emerge_skia/sampled_styles_test.exs).
- [ ] **P1:** Restore remaining independent paint, typography, material and change combinations before tackling interdependent layout. Include all three interaction states. Keep validation consistent between strict live, detached and optional projection without silently dropping a requested policy.
- [ ] **P2:** Qualify lifecycle handoffs and edits from installed geometry, then extend symbolic allocation and feedback by dependency family. Exercise cold, attrs-only patch, reorder, parent-only change, dropped draw, removal and rapid remount. Preserve original clocks, ordinary layout and render-only exits with no input throughout the subtree.
- [ ] **Decision:** Preserve path safety, finite ranges, bounded admission and real ownership conflicts. Decide whether to document, migrate or restore each old tolerated value. No historical wire reader, second evaluator or demo-specific whitelist.

## Case ledger

Each line represents a Cartesian product **within that line only**. For example `B static/{sx,sy}/{field,img,multi,svg}` means eight independently run cases. No wildcard extrapolation. These are case IDs, not literal API names. A missing line may mean a passing control, an old refusal or a combination not sampled. The tables above explain the gates; this appendix preserves exactly which tested cases lost acceptance.

- **B** rejected both live and detached; **L** rejected live only; **D** rejected detached only; **P** live actor panic after acceptance, detached passed. **H** patch rejected but cold destination passed; **R** patch and cold destination both rejected. Sequences stopped at initial rejection are not counted again as patch losses.
- Default children: El → `none()`, empty Row/Column/`wrap` (WrappedRow), `para` (Paragraph) and `tc` (TextColumn) with `text("a b")`. `field` = single-line input and `multi` = multiline input with value `"a"`; `slider` = 0.5; `img`/`svg` = `test_assets/single_axis_wide.png` / `test_assets/single_axis_square.svg`; `video` target `:feed`. Static `sx/sy` = scrollbar; `fit` = image fit. `w/h` = pixel width/height; `pad/gap/xy` = padding/spacing/split spacing; `rad/border/bc/bs` = radius/width/color/style; `fs/fc/ls/ws` = font size/color/letter/word spacing; `font/style/weight/align/u/strike` = family/italic/weight/text alignment/underline/strike. `x/y/rot/zoom/alpha` = paint transforms; `scale/turn` = layout transforms. `bg` = solid background unless explicitly the file base; `file` = image background, `grad/bgrad/fgrad/sgrad` = background/border/font/SVG gradient, `svg` in a field position = solid tint.
- `motion/helper/field/owner`, `pair/helper/a/b` (El), `pairs2/owner/helper/a/b` (additional file, tint and gradient pairs), `combine/helper1/helper2/field1/field2`, `interact/helper/field/hover-field`, `auto/owner/helper/field` (no explicit base dimensions). For row index `i=1,2`: dimensions `10i`, inset/gap/radius/border/shadow size/paint transforms/type gaps `i`, split `(i,2)`, font `12+i`, layout turn `10i`, alpha `0.35i`, red→blue, gradients with green second stop at `15i` degrees. `change` takes the last target, not a keyframe table.
- `mix/owner/base/regular-field`: base `enter` alpha, `change` X, `override` focused background, or layout transform. `decor/helper/field/base`: `bg` file, `angle` layout turn, `near` Nearby, `scroll` enabled. `sites` adds `tile`, `changebg` (focused color + hovered file), both axes or opposing transform aliases. `inline/owner/attribute/placement`: direct, wrapped in El or floated, `over` = hovered file, `near` = panel below.
- `source`: `hover` here uses a focused style; `absolute` bare absolute, `relative` relative path tuple, `dot/dots/pair/back/nul/long` = dot, parent, doubled slash, backslash, NUL, 4,097 bytes. `text` uses the line breaks in S1; `double` two Els and `float` aligned left. `values` negative unless `font` empty, `unknown/fg` unknown colors, `whuge/zmhuge/scale` extreme values. `raw` tests base or hover; `pad` here is a negative border, `negative` negative font size, `other` unknown color, `bad` tint. `other/soft,repeat` are the two oversized timers. `panel` is the §2 inline Paragraph test across six positions, `nested` = El → El → Text, `none` = El → `none()`. `negative` uses −1 in one field on a fixed El, with two identical rows for keyframes (`font` size, `blur` shadow blur, `offset` Y).
- `length/helper/goal/axis/owner`: 8 px→goal (reverse for exit), goal authored, fixed Row/Column; height uses fill width. `sym/helper/axis/site/from/to`: 10 px declared El, `p=12 px`, `u=fill(3)`, all ordered endpoints. `linear` matching main axis; `opposite` cross axis; `peer` adds fill; `overlay` Nearby. `bounded` uses declared `min(px(15),fill())` with pixel keys in the indicated host or variant (`literal` fixed Row, `host` Nearby, `slider` thumb).
- `pool/axis/policy/context`: `fill` change, `enter/run/loop` pixel→fill, `natural` pixel→content, `reverse/restart` fill→pixel once/three times, `weighted` pixel→weighted, `pair` pixel→fill + alpha. `owner*` perturbs the moving cell. Other contexts perturb the host or peer: `active` finite mover, `moving` host alpha, `movingpeer` literal W, `looppair` two loops, `many` 33 additional finite movers, `cap` capped fill, `two/eight/nine/...` total including passive fills. `nestedfill` nested fill lane; `wrapped2` wrap plus peer.
- `natural/axis/owner/child/context`: content change on El or same-axis linear `lane`. `multi` here = two-run paragraph, `button` clickable El, `float` left-aligned El, `weighted` fill child. `negative/wide` inherited negative letter spacing/scale 65,537; `ink/hover` background/font override; `bounded` fixed parent; `active` regular X. `driver/owner/table/repeat/site`: width `fill/start/content/weighted/weights` = p→f/f→p/p→c/p→u/f→u; `pair/natural/mixed` pixel box→fill box/content box/fill width with pixel height. `leaf` has `none()`; `two/three` add fill-width pixel-height peers; `styled` padding; `nested` Column; `moving` loop child and finite peer.
- `peers/policy/count` counts the first cell and all its finite pixel→fill peers. `alpha` adds a regular alpha to a fill change, `weights` weighted loop, `from/repeat` reverse once/three times, `mixed` fill/alpha entrance and reverse, `scale` fill/scale entrance, `up` natural Row with all looping children. `reflow/card/driver-axis/site`: opposite content change on card (`own`), `parent`, `both` or `none`; `three` alternating keys, `notfixed` fill host, `cross/wrap` substitute parent. Wrap and Column contain one pixel El; prose uses text; Slider uses defaults.
- `slider/slot/owner/table`: `pixel` W, `size` W+H, `mixed` W+alpha, `over` W+X, `hover` W + hover color, `fill/loop` p→f, `enterfill` same entrance; other helpers use literal W. `target/owner/case`: `support` mixed fill W and pixel H change, `enter/regular/exit` scrollable natural disclosure variants, `mix` entering alpha + regular padding, `blend` font size + color, `fade` all three alpha tables, `w/change` W/H change with opposite fill, `pad` changing insets on port, `control` alpha + hover color, `scroll` enter X on port, `decor` border + shadow with exit X.
- `group` change targets: `paint` five paint scalars, `both` W+H, `funded` all seven, `all` plus background, `box` padding+W, `padding` padding+X, `ordered` padding+border, `alias` both gaps, `raw` font size+color. `envelope/field/helper/variant`: `negative` = −2, small/large = 65,536/65,537, `mm` = 1.9e19, `static` base Y 65,538; other variants add the named field or decoration. `range/field/value/helper`: `n` padding, `offset` X, `angle` paint rotation.
- `ink/owner/variant` and `rows/count/variant`: C2–C5. `small/long` two/33 RGB gradient rows, `named/mixed/scalar` 33 named gradient/mixed-format gradient/alternating solid rows in `ink`; `large` 257 stops, `shadow/tint` named transparent, `style/ls` font gradient + alpha/letter spacing, `file` image + paint rotation, `shape` shadow + border + padding, `bg` border + background gradients. In `rows`, `mixed` shadow gradient, `nine` nine shadows, `solid/svg` RGB/named solid SVG, `color` alternating names, `double` both spacings. `underlay` tests P1 with cover/repeat bases, `widthbg` W + solid background, `compound` gradient + border width. `sizes`, `forms`, `resources` are Q1–Q2.
- `ink2/field/count/variant`: two-stop RGB gradient at 45°; `first/last` replaces just that row with solid RGB, `clear` starts at named transparent, `alt` alternates RGB/RGBA gradients, `rgbmix` uses one of each stop, `uniform` repeats the unmodified gradient. SVG tint on SVG; the other fields on El. `slot/variant/shadows/rows`: `named` red, `rgb` uniform RGB, `compound` RGB + border width 1. Both families use regular animation.

<details>
<summary>Cold cases: 8,406 live-path refusals, 3 detached-only refusals, 22 live panics</summary>

```text
B auto/column/regular/{turn,w}
B auto/el/regular/turn
B auto/el/{change,exit}/{bg,scale,turn}
B auto/row/regular/{h,turn}
B auto/slider/regular/{alpha,bg,turn,x}
B auto/{column,el,para,row,tc,wrap}/enter/{h,scale,turn,w}
B auto/{column,para,row,tc,wrap}/change/{alpha,bg,h,scale,turn,w,x}
B auto/{column,para,row,tc,wrap}/exit/{bg,scale,turn}
B auto/{field,img,multi,slider,svg,video}/exit/{bg,h,scale,turn,w}
B auto/{field,img,multi,slider,svg,video}/{change,enter}/{alpha,bg,h,scale,turn,w,x}
B auto/{field,img,multi,svg,video}/regular/{alpha,bg,h,turn,w,x}
B auto/{para,tc,wrap}/regular/{h,turn,w}
L auto/{column,el,para,row,tc,wrap}/exit/{h,w}
B bounded/{fill,host,hover,key,literal,narrow,none,plain,row,slider}/{height,width}/enter
L bounded/{fill,host,hover,key,literal,narrow,none,plain,row,slider}/{height,width}/exit
B combine/change/exit/scale/{alpha,bc,bg,border,fc,fs,gap,grad,h,pad,rot,scale,shadow,turn,w,x}
B combine/change/exit/turn/{alpha,bc,bg,border,fc,fs,gap,grad,h,pad,scale,shadow,turn,w,x,zoom}
B combine/change/exit/{alpha,h,w,x}/{bc,bg,border,fc,fs,gap,grad,pad,rot,scale,shadow,turn,zoom}
B combine/change/exit/{bc,bg,border,fc,fs,gap,grad,pad,shadow}/{alpha,bc,bg,border,fc,fs,gap,grad,h,pad,rot,scale,shadow,turn,w,x,zoom}
B combine/enter/change/alpha/{bc,bg,border,fc,fs,gap,grad,h,pad,rot,scale,shadow,turn,w,x,zoom}
B combine/enter/change/fs/{bc,bg,border,fc,fs,gap,grad,scale,shadow,turn}
B combine/enter/change/rot/{alpha,bc,bg,border,fc,fs,gap,grad,h,pad,scale,shadow,w,x,zoom}
B combine/enter/change/x/{alpha,bc,bg,border,fc,fs,gap,grad,h,pad,rot,scale,shadow,turn,w,zoom}
B combine/enter/change/zoom/{alpha,bc,bg,border,fc,fs,gap,grad,h,pad,rot,shadow,turn,w,x}
B combine/enter/change/{bc,bg,border,fc,gap,grad,pad,shadow}/{alpha,bc,bg,border,fc,fs,gap,grad,h,pad,rot,scale,shadow,turn,w,x,zoom}
B combine/enter/exit/{alpha,bg,fc,fs,h,w,x}/{bc,bg,border,fc,fs,gap,grad,pad,rot,scale,shadow,turn,zoom}
B combine/enter/regular/rot/{bc,border,fs,gap,grad,pad,scale,shadow}
B combine/enter/regular/zoom/{bc,border,fs,gap,grad,pad,shadow,turn}
B combine/enter/regular/{alpha,bg,fc,h,w,x}/{bc,border,fs,gap,grad,pad,scale,shadow,turn}
B combine/enter/{change,exit,regular}/scale/{alpha,bc,bg,border,fc,fs,gap,grad,h,pad,rot,scale,shadow,turn,w,x}
B combine/enter/{change,exit,regular}/turn/{alpha,bc,bg,border,fc,fs,gap,grad,h,pad,scale,shadow,turn,w,x,zoom}
B combine/enter/{exit,regular}/{bc,border,gap,grad,pad,shadow}/{alpha,bc,bg,border,fc,fs,gap,grad,h,pad,rot,scale,shadow,turn,w,x,zoom}
B combine/regular/change/bc/{bg,border,fc,fs,gap,grad,pad,scale,shadow,turn}
B combine/regular/change/border/{alpha,bc,bg,fc,fs,gap,grad,h,pad,rot,scale,shadow,turn,w,x,zoom}
B combine/regular/change/fc/{bc,bg,border,fs,gap,grad,pad,scale,shadow,turn}
B combine/regular/change/fs/{alpha,bc,bg,border,fc,gap,grad,h,pad,rot,scale,shadow,turn,w,x,zoom}
B combine/regular/change/gap/{alpha,bc,bg,border,fc,fs,grad,h,pad,rot,scale,shadow,turn,w,x,zoom}
B combine/regular/change/pad/{alpha,bc,bg,border,fc,fs,gap,grad,h,rot,scale,shadow,turn,w,x,zoom}
B combine/regular/change/rot/{bc,bg,border,fc,fs,gap,grad,pad,scale,shadow}
B combine/regular/change/scale/{alpha,bc,bg,border,fc,fs,gap,grad,h,pad,rot,shadow,turn,w,x}
B combine/regular/change/shadow/{bc,bg,border,fc,fs,gap,grad,pad,scale,turn}
B combine/regular/change/turn/{alpha,bc,bg,border,fc,fs,gap,grad,h,pad,scale,shadow,w,x,zoom}
B combine/regular/change/zoom/{bc,bg,border,fc,fs,gap,grad,pad,shadow,turn}
B combine/regular/change/{alpha,x}/{bc,bg,border,fc,fs,gap,grad,pad,scale,shadow,turn}
B combine/regular/change/{bg,grad}/{bc,border,fc,fs,gap,pad,scale,shadow,turn}
B combine/regular/exit/scale/{bc,bg,border,fc,fs,gap,grad,pad,rot,scale,shadow,turn}
B combine/regular/exit/turn/{bc,bg,border,fc,fs,gap,grad,pad,scale,shadow,turn,zoom}
B combine/regular/exit/{alpha,bc,bg,border,fc,fs,gap,grad,h,pad,shadow,w,x}/{bc,bg,border,fc,fs,gap,grad,pad,rot,scale,shadow,turn,zoom}
B combine/{change,enter,regular}/exit/rot/{bc,bg,border,fc,fs,gap,grad,pad,rot,scale,shadow,zoom}
B combine/{change,enter,regular}/exit/zoom/{bc,bg,border,fc,fs,gap,grad,pad,rot,shadow,turn,zoom}
B combine/{enter,regular}/change/h/{alpha,bc,bg,border,fc,fs,gap,grad,pad,rot,scale,shadow,turn,w,x,zoom}
B combine/{enter,regular}/change/w/{alpha,bc,bg,border,fc,fs,gap,grad,h,pad,rot,scale,shadow,turn,x,zoom}
L combine/enter/change/fs/{alpha,h,pad,rot,w,x,zoom}
L combine/enter/exit/fs/{alpha,h,w,x}
L combine/enter/regular/fs/{alpha,bc,bg,border,fc,fs,gap,grad,h,pad,rot,scale,shadow,turn,w,x,zoom}
L combine/regular/exit/turn/{h,w}
B decor/change/pad/{angle,border,scale}
B decor/change/{alpha,w,x}/{angle,scroll}
B decor/enter/w/{angle,scroll}
B decor/enter/{scale,turn}/{angle,scale,scroll}
L decor/enter/{scale,turn}/near
L decor/exit/w/angle
P decor/{enter,regular}/bg/bg
B driver/column/{content,fill,mixed,start,weighted,weights}/{3,loop,once}/{content,leaf,mount,moving,nested,root,scroll,styled,three,two}
B driver/el/mixed/loop/{scroll,styled}
B driver/el/natural/once/{content,leaf,mount,moving,nested,root,scroll,styled,three,two}
B driver/row/mixed/{3,loop,once}/{content,leaf,mount,moving,nested,root,scroll,styled,three,two}
B driver/row/{content,fill,start,weighted,weights}/{3,loop,once}/scroll
B driver/{column,el,row}/pair/{3,loop,once}/{scroll,styled}
B driver/{column,row}/natural/once/{scroll,styled}
B driver/{column,row}/natural/{3,loop}/{content,leaf,mount,moving,nested,root,scroll,styled,three,two}
L driver/el/fill/loop/{moving,root,scroll}
L driver/el/fill/{3,once}/{moving,nested,root,scroll}
L driver/el/mixed/loop/{content,leaf,mount,moving,nested,root,three,two}
L driver/el/mixed/{3,once}/{content,leaf,mount,moving,nested,root,scroll,styled,three,two}
L driver/el/natural/{3,loop}/{content,leaf,mount,moving,nested,root,scroll,styled,three,two}
L driver/el/pair/{3,loop,once}/{content,mount,moving,root,three,two}
L driver/el/{content,start,weighted,weights}/{3,loop,once}/{moving,nested,root,scroll}
L driver/row/{content,fill,start,weighted,weights}/{3,loop,once}/{content,leaf,mount,moving,nested,root,styled,three,two}
L driver/{column,row}/natural/once/{content,leaf,mount,moving,nested,root,three,two}
L driver/{column,row}/pair/{3,loop,once}/{content,leaf,mount,moving,nested,root,three,two}
B envelope/w/change/{mm,negative,turn}
B envelope/w/enter/{large,mm,negative,turn}
B envelope/w/exit/{negative,zoom}
B envelope/w/regular/negative
B envelope/x/exit/zoom
B envelope/zoom/exit/{alpha,large,mm,negative,pad,small,static,turn,with_h,zoom}
B envelope/{x,zoom}/change/{large,mm,turn}
B envelope/{x,zoom}/enter/{large,mm}
L envelope/w/exit/{large,mm,static,turn}
L envelope/x/exit/{large,mm,static}
L forms/field/475
L forms/multi/{6,7}
B group/el/{alias,all,box,ordered,padding,raw}
B group/{column,row}/{alias,all,both,box,funded,ordered,padding,paint,raw}
B ink/el/{angle,file,large,ls,mixed,named,scalar,shadow,style,tint,transparent,x}
B ink/{column,img,para,row,svg,tc,wrap}/{angle,file,large,long,ls,mixed,named,scalar,shadow,small,style,tint,transparent,x}
B ink/{field,multi,slider,video}/{angle,bg,file,large,long,ls,mixed,named,pad,scalar,shadow,shape,small,style,tint,transparent,x}
B ink2/shadow/33/{alt,clear,first,last,rgbmix,uniform}
B ink2/{bc,bg,fc,shadow,svg}/{2,32}/clear
B ink2/{bc,bg,fc,svg}/33/{alt,clear,first,last,rgbmix}
B inline/el/near/wrapped
B inline/el/{file,over,scroll}/{direct,wrapped}
B inline/{column,field,img,para,row,slider,tc,wrap}/near/{direct,wrapped}
B inline/{field,img}/{file,over,scroll}/{direct,floated,wrapped}
B inline/{para,slider,tc}/{file,over}/{direct,floated,wrapped}
B interact/change/pad/{align,alpha,bc,bg,bgrad,border,bs,fc,fgrad,file,font,fs,grad,ls,rad,rot,shadow,strike,style,u,weight,ws,x,y,zoom}
B interact/enter/bg/{align,bg,bgrad,border,bs,fgrad,file,font,fs,grad,ls,rad,rot,shadow,strike,style,u,weight,ws,x,y,zoom}
B interact/enter/{scale,turn}/{align,alpha,bc,bg,bgrad,border,bs,fc,fgrad,file,font,fs,grad,ls,rad,rot,shadow,strike,style,u,weight,ws,x,y,zoom}
B interact/regular/bc/{align,alpha,bc,bgrad,border,bs,fgrad,file,font,fs,grad,ls,rad,rot,shadow,strike,style,u,weight,ws,x,y,zoom}
B interact/regular/{alpha,border,fs,gap,h,pad,scale,turn,w}/{align,alpha,bgrad,border,bs,fgrad,file,font,fs,grad,ls,rad,rot,shadow,strike,style,u,weight,ws,x,y,zoom}
B interact/regular/{bg,fc,rot,x,zoom}/{align,bgrad,border,bs,fgrad,file,font,fs,grad,ls,rad,rot,shadow,strike,style,u,weight,ws,x,y,zoom}
B interact/regular/{grad,shadow}/{align,alpha,bc,bg,bgrad,border,bs,fc,fgrad,file,font,fs,grad,ls,rad,rot,shadow,strike,style,u,weight,ws,x,y,zoom}
B interact/{change,enter}/alpha/{align,alpha,bgrad,border,bs,fgrad,file,font,fs,grad,ls,rad,rot,shadow,strike,style,u,weight,ws,x,y,zoom}
B interact/{change,enter}/{w,x}/{align,bgrad,border,bs,fgrad,file,font,fs,grad,ls,rad,rot,shadow,strike,style,u,weight,ws,x,y,zoom}
B length/change/c/height/{column,el,field,img,multi,para,row,slider,svg,tc,video,wrap}
B length/change/c/width/{column,el,field,img,multi,para,slider,svg,tc,video,wrap}
B length/enter/c/height/{field,img,multi,para,row,slider,svg,tc,video,wrap}
B length/enter/c/width/{column,field,img,multi,para,row,slider,svg,tc,video,wrap}
B length/regular/{c,f,u}/height/{field,img,multi,para,row,slider,svg,tc,video,wrap}
B length/regular/{c,f,u}/width/{column,field,img,multi,para,slider,svg,tc,video,wrap}
B length/{change,enter}/{f,u}/{height,width}/{column,field,img,multi,para,row,slider,svg,tc,video,wrap}
L length/enter/f/height/el
L length/enter/{c,u}/{height,width}/el
L length/exit/c/height/{el,field,img,multi,para,row,slider,svg,tc,video,wrap}
L length/exit/c/width/{column,el,field,img,multi,para,row,slider,svg,tc,video,wrap}
L length/exit/{f,u}/{height,width}/{column,el,field,img,multi,para,row,slider,svg,tc,video,wrap}
L length/regular/{c,f,u}/height/column
L length/regular/{c,f,u}/width/row
B lengthdepth/{65,68}
B mix/el/change/{border,file,scale,turn,w}
B mix/el/enter/{border,file,grad,scale,shadow,turn}
B mix/el/override/{file,grad,shadow}
B mix/{column,row,wrap}/change/{alpha,border,file,grad,rot,scale,shadow,turn,w,zoom}
B mix/{column,row,wrap}/enter/{border,file,grad,scale,shadow,turn,w}
B mix/{column,row,wrap}/{override,scale,turn}/{border,file,grad,shadow,w}
B mix/{field,slider}/override/{alpha,border,file,grad,rot,shadow,w,zoom}
B mix/{field,slider}/scale/{alpha,border,file,grad,rot,shadow,w}
B mix/{field,slider}/turn/{alpha,border,file,grad,shadow,w,zoom}
B mix/{field,slider}/{change,enter}/{alpha,border,file,grad,rot,scale,shadow,turn,w,zoom}
B motion/change/pad/{field,img,multi,para,slider,svg,tc,video,wrap}
B motion/change/{alpha,h,rot,w,x,y,zoom}/{column,field,img,multi,para,row,slider,svg,tc,video,wrap}
B motion/change/{bc,bg,bgrad,border,fc,fgrad,file,fs,gap,grad,ls,rad,scale,sgrad,shadow,svg,turn,ws,xy}/{column,el,field,img,multi,para,row,slider,svg,tc,video,wrap}
B motion/enter/{bc,bgrad,border,fgrad,file,gap,grad,ls,pad,rad,sgrad,shadow,svg,ws,xy}/{column,el,field,img,multi,para,row,slider,svg,tc,video,wrap}
B motion/enter/{fs,h,scale,turn,w}/{column,field,img,multi,para,row,slider,svg,tc,video,wrap}
B motion/exit/{bc,bg,bgrad,border,fc,fgrad,file,fs,gap,grad,ls,pad,rad,rot,scale,sgrad,shadow,svg,turn,ws,xy,zoom}/{column,el,field,img,multi,para,row,slider,svg,tc,video,wrap}
B motion/exit/{h,w}/{field,img,multi,slider,svg,video}
B motion/regular/h/{field,img,multi,para,row,svg,tc,video,wrap}
B motion/regular/w/{column,field,img,multi,para,svg,tc,video,wrap}
B motion/regular/{bc,bgrad,border,fgrad,file,grad,rad,shadow}/{column,field,img,multi,para,row,slider,svg,tc,video,wrap}
B motion/regular/{fs,ls,ws}/{img,slider,svg,video}
B motion/regular/{gap,pad,xy}/{field,img,multi,para,slider,svg,tc,video}
B motion/regular/{sgrad,svg}/{column,el,field,img,multi,para,row,slider,tc,video,wrap}
B motion/{enter,regular}/{alpha,bg,fc,rot,x,y,zoom}/{field,img,multi,slider,svg,video}
L motion/enter/fs/el
B natural/height/el/{button,float,image,multi,pixel,text,weighted}/{active,border,bounded,hover,ink,mount,negative,nested,normal,pad,root,scroll,wide}
B natural/height/el/{empty,para}/{active,border,bounded,hover,ink,negative,nested,pad,root,scroll,wide}
B natural/height/lane/{button,empty,float,image,para,pixel,text}/{active,border,bounded,hover,ink,negative,nested,root,scroll,wide}
B natural/height/lane/{multi,weighted}/{active,border,bounded,hover,ink,mount,negative,nested,normal,pad,root,scroll,wide}
B natural/width/el/text/{active,border,hover,negative,pad,scroll,wide}
B natural/width/el/{button,empty,float,image,multi,para,pixel,weighted}/{active,border,bounded,hover,ink,mount,negative,nested,normal,pad,root,scroll,wide}
B natural/width/lane/{button,empty,float,pixel,text}/{active,border,hover,ink,negative,root,scroll,wide}
B natural/width/lane/{image,multi,para,weighted}/{active,border,bounded,hover,ink,mount,negative,nested,normal,pad,root,scroll,wide}
B negative/change/{alpha,blur,border,font,gap,ls,pad,rad,turn}
B negative/enter/{blur,border,font,gap,ls,pad,rad}
B negative/exit/{blur,border,font,gap,ls,pad,rad,turn,zoom}
B negative/mouse_over/{blur,border,font,rad}
B negative/{regular,static}/{blur,border,font,gap,pad,rad}
B other/{emptyvideo,repeat,soft}
B pair/change/alpha/{bc,bg,border,fc,fs,gap,grad,ls,pad,rad,scale,shadow,turn,ws,xy}
B pair/enter/alpha/{bc,border,fs,gap,grad,ls,pad,rad,scale,shadow,turn,ws,xy}
B pair/enter/bg/{border,fs,gap,ls,pad,rad,scale,shadow,turn,ws,xy}
B pair/enter/fc/{fs,gap,grad,ls,pad,rad,scale,shadow,turn,ws,xy}
B pair/exit/alpha/{bc,bg,border,fc,fs,gap,grad,ls,pad,rad,rot,scale,shadow,turn,ws,xy,zoom}
B pair/exit/h/{ls,pad,rad,rot,scale,shadow,turn,ws,xy,zoom}
B pair/exit/rot/{scale,shadow,w,ws,x,xy,y,zoom}
B pair/exit/w/{ws,xy,zoom}
B pair/exit/x/{xy,zoom}
B pair/exit/y/zoom
B pair/regular/alpha/{fs,grad,shadow}
B pair/regular/gap/xy
B pair/regular/grad/{h,ls,rot,scale,turn,w,ws,x,y,zoom}
B pair/regular/shadow/{turn,w,ws,x,y,zoom}
B pair/regular/{bc,bg,border,fc}/fs
B pair/regular/{h,ls,rot,scale}/shadow
B pair/{change,enter,exit}/bc/{bg,border,fc,fs,gap,grad,h,ls,pad,rad,rot,scale,shadow,turn,w,ws,x,xy,y,zoom}
B pair/{change,enter,exit}/border/{fc,fs,gap,grad,h,ls,pad,rad,rot,scale,shadow,turn,w,ws,x,xy,y,zoom}
B pair/{change,enter,exit}/gap/{grad,h,ls,pad,rad,rot,scale,shadow,turn,w,ws,x,xy,y,zoom}
B pair/{change,enter,exit}/grad/{h,ls,pad,rad,rot,scale,shadow,turn,w,ws,x,xy,y,zoom}
B pair/{change,enter,exit}/ls/{pad,rad,rot,scale,shadow,turn,w,ws,x,xy,y,zoom}
B pair/{change,enter,exit}/pad/{rad,rot,scale,shadow,turn,w,ws,x,xy,y,zoom}
B pair/{change,enter,exit}/rad/{rot,scale,shadow,turn,w,ws,x,xy,y,zoom}
B pair/{change,enter,exit}/scale/{shadow,turn,w,ws,x,xy,y}
B pair/{change,enter,exit}/shadow/{turn,w,ws,x,xy,y,zoom}
B pair/{change,enter,exit}/turn/{w,ws,x,xy,y,zoom}
B pair/{change,enter,exit}/ws/{x,xy,y,zoom}
B pair/{change,enter,exit}/xy/{y,zoom}
B pair/{change,enter}/h/{ls,pad,rad,scale,shadow,turn,ws,xy}
B pair/{change,enter}/rot/{scale,shadow,ws,xy}
B pair/{change,enter}/w/{ws,xy}
B pair/{change,enter}/x/xy
B pair/{change,exit}/bg/{border,fc,fs,gap,h,ls,pad,rad,rot,scale,shadow,turn,w,ws,x,xy,y,zoom}
B pair/{change,exit}/fc/{fs,gap,grad,h,ls,pad,rad,rot,scale,shadow,turn,w,ws,x,xy,y,zoom}
B pair/{change,exit}/fs/{gap,grad,h,ls,pad,rad,rot,scale,shadow,turn,w,ws,x,xy,y,zoom}
B pair/{enter,regular}/fs/{gap,grad,h,pad,rad,rot,scale,shadow,turn,w,x,xy,y,zoom}
L pair/enter/fs/{ls,ws}
B pairs2/el/regular/alpha/{bgrad,fgrad,sgrad,svg}
B pairs2/el/regular/file/{fs,gap,h,ls,pad,rad,rot,scale,sgrad,shadow,svg,turn,w,ws,xy,zoom}
B pairs2/el/regular/{bc,border,fc}/{file,sgrad,svg}
B pairs2/el/regular/{bg,fs,gap,grad,h,ls,pad,rad,rot,scale}/{sgrad,svg}
B pairs2/el/regular/{bgrad,fgrad}/{file,fs,h,ls,rot,scale,sgrad,svg,turn,w,ws,x,y,zoom}
B pairs2/el/{change,enter,exit,regular}/sgrad/{shadow,turn,w,ws,x,xy,y,zoom}
B pairs2/el/{change,enter,exit,regular}/shadow/svg
B pairs2/el/{change,enter,exit,regular}/svg/{turn,w,ws,x,xy,y,zoom}
B pairs2/el/{change,enter,exit}/alpha/{bgrad,fgrad,file,sgrad,svg}
B pairs2/el/{change,enter,exit}/bg/{bgrad,fgrad,sgrad,svg}
B pairs2/el/{change,enter,exit}/bgrad/{border,fc,fgrad,file,fs,gap,grad,h,ls,pad,rad,rot,scale,sgrad,shadow,svg,turn,w,ws,x,xy,y,zoom}
B pairs2/el/{change,enter,exit}/fc/{file,sgrad,svg}
B pairs2/el/{change,enter,exit}/fgrad/{file,fs,gap,grad,h,ls,pad,rad,rot,scale,sgrad,shadow,svg,turn,w,ws,x,xy,y,zoom}
B pairs2/el/{change,enter,exit}/file/{fs,gap,h,ls,pad,rad,rot,scale,sgrad,shadow,svg,turn,w,ws,x,xy,y,zoom}
B pairs2/el/{change,enter,exit}/{bc,border}/{fgrad,file,sgrad,svg}
B pairs2/el/{change,enter,exit}/{fs,gap,grad,h,ls,pad,rad,rot,scale}/{sgrad,svg}
B pairs2/svg/regular/{alpha,file,fs,h,ls,rot,scale}/{sgrad,svg}
B pairs2/svg/regular/{sgrad,svg}/{turn,w,ws,x,y,zoom}
B pairs2/svg/{change,enter,exit}/sgrad/{shadow,turn,w,ws,x,xy,y,zoom}
B pairs2/svg/{change,enter,exit}/shadow/svg
B pairs2/svg/{change,enter,exit}/svg/{turn,w,ws,x,xy,y,zoom}
B pairs2/svg/{change,enter,exit}/{alpha,bc,bg,bgrad,border,fc,fgrad,file,fs,gap,grad,h,ls,pad,rad,rot,scale}/{sgrad,svg}
B panel/{multi,nested,none,row,svg,video}/{above,behind_content,below,in_front,on_left,on_right}
B peers/change/{10,2,3,32,33,34,7,8,9}
L peers/loop/34
L peers/mixed/{1,10,3,32,33,34,7,8,9}
L peers/up/{33,34}
L peers/{alpha,repeat,weights}/{10,2,3,32,33,34,7,8,9}
L peers/{enter,from,scale}/{10,3,32,33,34,7,8,9}
B pool/{height,width}/fill/{active,cross,looppair,looppeer,many,moving,movingpeer,natural,nestedfill,overlay,ownerport,ownerrot,ownerscale,text,turned,wrapped,wrapped2}
B pool/{height,width}/pair/{active,border,cap,cross,eight,looppair,looppeer,many,moving,movingpeer,natural,nested,nestedfill,nine,overlay,ownerauto,ownerborder,ownerhover,ownerimage,ownermount,ownerpad,ownerport,ownerrot,ownerscale,ownertext,padding,rootfill,rotation,scale,scroll,solo,text,thirtyfour,thirtythree,turned,two,weighted,wrapped,wrapped2}
B pool/{height,width}/run/ownerhover
B pool/{height,width}/{enter,loop,natural,restart,reverse,weighted}/{ownerhover,ownerrot}
L pool/height/enter/{active,border,cap,cross,eight,looppair,looppeer,many,moving,movingpeer,natural,nested,nestedfill,nine,overlay,ownerauto,ownerborder,ownerimage,ownermount,ownerpad,ownerport,ownerscale,ownertext,padding,rootfill,rotation,scale,scroll,solo,text,thirtyfour,thirtythree,turned,two,weighted,wrapped,wrapped2}
L pool/height/loop/{looppair,looppeer,many,moving,movingpeer,natural,overlay,ownerauto,ownerport,ownerscale,text,turned,wrapped,wrapped2}
L pool/height/run/{cross,moving,movingpeer,natural,overlay,ownerauto,ownerport,ownerrot,ownerscale,text,turned,wrapped,wrapped2}
L pool/height/weighted/{cross,looppair,looppeer,moving,movingpeer,natural,overlay,ownerauto,ownerport,ownerscale,text,turned,wrapped,wrapped2}
L pool/width/enter/{cross,looppair,looppeer,many,moving,movingpeer,natural,nestedfill,nine,overlay,ownerauto,ownerimage,ownermount,ownerport,ownerscale,ownertext,rootfill,rotation,scale,scroll,text,thirtyfour,thirtythree,turned,wrapped,wrapped2}
L pool/width/loop/{looppair,looppeer,many,moving,movingpeer,natural,overlay,ownerauto,ownerport,ownerscale,text,turned}
L pool/width/run/{cross,moving,natural,overlay,ownerauto,ownerport,ownerrot,ownerscale,text,turned}
L pool/width/weighted/{cross,looppair,looppeer,moving,movingpeer,natural,overlay,ownerauto,ownerport,ownerscale,text,turned}
L pool/{height,width}/natural/{active,cross,looppair,looppeer,many,moving,movingpeer,natural,overlay,ownerimage,ownerport,ownerscale,text,turned,wrapped,wrapped2}
L pool/{height,width}/restart/{active,cross,looppair,looppeer,many,moving,movingpeer,natural,overlay,ownerauto,ownerport,ownerscale,text,turned,wrapped,wrapped2}
L pool/{height,width}/reverse/{cross,looppair,looppeer,many,moving,movingpeer,natural,overlay,ownerauto,ownerport,ownerscale,text,turned,wrapped,wrapped2}
B range/alpha/{65536,65537}/change
B range/angle/{1,1.0e-6,65536,65537}/exit
B range/height/65537/enter
B range/n/{1,1.0e-6,65536}/{enter,exit}
B range/offset/65537/{change,enter}
B range/scale/{1,65536}/{change,exit}
B range/scale/{1.0e-6,65537}/{change,enter,exit,regular}
B range/turn/{1,1.0e-6,65536,65537}/{change,exit}
B range/zoom/{1,1.0e-6,65536}/exit
B range/{n,zoom}/65537/{change,enter,exit}
L range/{height,offset}/65537/exit
B raw/bad/mouse_over
B raw/{font,fontstyle,fontweight,negative,other,pad,rad,shadow}/{mouse_over,static}
B reflow/column/height/{both,cross,natural,notfixed,own,pad,parent,peer,scroll,styled,three,weighted,wrap}
B reflow/column/width/{both,natural,pad,scroll,styled,weighted}
B reflow/el/{height,width}/{both,cross,natural,notfixed,own,pad,parent,peer,scroll,styled,three,weighted,wrap}
B reflow/row/height/{both,cross,natural,none,notfixed,own,pad,parent,peer,scroll,styled,three,weighted,wrap}
B reflow/row/width/{both,cross,natural,notfixed,own,pad,parent,peer,scroll,styled,three,weighted,wrap}
B reflow/wrap/{height,width}/{both,natural,pad,scroll,styled,weighted}
B reflow/{para,slider,tc}/{height,width}/{both,natural,pad,parent,scroll,styled,weighted}
D reflow/column/width/parent
D reflow/wrap/{height,width}/parent
L reflow/column/width/{cross,none,notfixed,peer,wrap}
L reflow/el/{height,width}/none
L reflow/row/width/none
L reflow/wrap/{height,width}/{cross,none,notfixed,peer,wrap}
L reflow/{para,slider,tc}/{height,width}/{cross,none,notfixed,own,peer,three,wrap}
L resources/field/{500,600}
L resources/multi/{12,16,24,32,8}
B rows/{2,32}/{double,nine,transparent}
B rows/{33,40}/{color,double,grad,mixed,nine,sgrad,shadows,solid,svg,transparent}
L rows/{33,40}/fill
B sites/scrollboth/{field,img,multi,svg}
B sites/{changebg,tile}/{field,img,multi,para,slider,svg,tc,video}
B sites/{over_rot,over_scale}/{column,el,field,img,multi,para,row,slider,svg,tc,video,wrap}
B sizes/{base,empty,styled}/{65,66}
B slider/thumb/el/enter
B slider/thumb/row/{change,enter,enterfill,height,hover,mixed,over,size}
B slider/{filled_track,track}/el/{enter,hover,over,size}
B slider/{filled_track,track}/row/{enter,enterfill,fill,height,hover,loop,mixed,over,pixel,size}
L slider/thumb/el/{enterfill,exit,fill,loop}
L slider/thumb/row/{exit,fill,loop}
L slider/{filled_track,track}/el/{enterfill,exit}
L slider/{filled_track,track}/row/exit
B slot/named/8/33
B slot/{compound,named}/9/{2,33}
B source/{absolute,back,dot,dots,empty,id,long,nul,pair,relative}/{bg,hover,img,motion,svg}
B static/file/{field,img,multi,para,slider,svg,tc,video}
B static/fit/{column,el,field,multi,para,row,slider,tc,wrap}
B static/on_change/{column,el,img,para,row,svg,tc,video,wrap}
B static/{sx,sy}/{field,img,multi,svg}
B style/{focused,mouse_down,mouse_over}/file/{field,img,multi,para,slider,svg,tc,video}
B style/{focused,mouse_down,mouse_over}/{sgrad,svg}/{column,el,field,img,multi,para,row,slider,tc,video,wrap}
L sym/enter/height/{linear,opposite,overlay,peer,root,wrap}/p/{c,f,u}
L sym/enter/width/{linear,peer}/p/{c,u}
L sym/enter/width/{opposite,overlay,root,wrap}/p/{c,f,u}
L sym/enter/{height,width}/{linear,opposite,overlay,peer,root,wrap}/{c,f,u}/{c,f,p,u}
L sym/exit/{height,width}/{linear,opposite,overlay,peer,wrap}/p/{c,f,u}
L sym/exit/{height,width}/{linear,opposite,overlay,peer,wrap}/{c,f,u}/{c,f,p,u}
L sym/loop/height/opposite/p/{c,u}
L sym/loop/height/{overlay,root,wrap}/p/{c,f,u}
L sym/loop/width/{opposite,wrap}/p/{c,u}
L sym/loop/width/{overlay,root}/p/{c,f,u}
L sym/regular/height/{opposite,overlay,root,wrap}/p/{c,f,u}
L sym/regular/width/wrap/p/c
L sym/regular/width/{opposite,overlay,root}/p/{c,f,u}
L sym/{loop,regular}/{height,width}/{opposite,overlay,root,wrap}/{c,f,u}/{c,f,p,u}
B target/column/{blend,change,mix,regular,support}
B target/el/{blend,mix,support}
B target/row/{blend,enter,mix,regular,support,w}
B target/{field,multi}/{blend,change,control,decor,enter,exit,fade,mix,pad,regular,scroll,support,w}
B target/{img,svg}/{blend,change,control,enter,exit,fade,mix,pad,regular,scroll,support,w}
B target/{para,tc,wrap}/{blend,change,enter,mix,pad,regular,support,w}
B target/{slider,video}/{blend,change,control,decor,enter,fade,mix,pad,regular,scroll,support,w}
L target/el/{enter,exit,regular}
L target/{para,row,slider,tc,video,wrap}/exit
B text/{cr,crlf,lf}/{bare,double,el,float,row,tc}
B underlay/el/enter/{compound,file,grad}/{cover,repeat}
B underlay/{column,row,wrap}/enter/{compound,file,grad,widthbg}/{cover,repeat}
B underlay/{column,row,wrap}/regular/{file,grad,widthbg}/{cover,repeat}
P underlay/el/{enter,regular}/{bg,widthbg}/{cover,repeat}
P underlay/{column,row,wrap}/{enter,regular}/bg/{cover,repeat}
B values/{blur,border,fg,font,gap,minneg,negh,negw,pad,pad2,rad,scale,size,unknown,whuge,xy,zmhuge}
```

</details>

### Edit ledger

`edit/before/after` uses a keyed El → Text in a fixed Row, ordinary width 12→15, height 10. `steady` keeps 12; `leaf` uses `none()` instead of Text. Width/height/fill/content refer to changes; `static*` has no change. `group` W+H, `pair` W+alpha, `trio` W+alpha+X, `opacity` alpha change, `shared` regular X + alpha change, `sizepaint` regular X + W change. `fixed` regular X, `loop` regular W loop, `enter/enterw/enterbg/enterfill/scale/turn` captured X/W/background/fill/layout-scale/layout-turn. `hover/hoverbg` hover border/background; `exit` alpha departure. `rot/zoom` regular paint transforms; `auto` omitted W; `scroll` vertical scrollbar; `padding` padding change. `accordion` uses a keyed fill-width Column; `disclose` uses content lifecycle, `plaincontent` unanimated content.

`dynamic/.../true` uses alpha exits for the Q1/Q3 replacements (`typeface`/`replace`) and a width exit in H8 (`updated`). `local` is the isolated child edit: `late/switch/group/capture` H1/H2/H2/H4, `auto` omitted base entrance width, `exit` exit zoom, `grow` regular font size + color, `size` 65th declared font size. `sparse` changes a sibling, parent offer, inherited spacing (`scale`), text (`prose`) or adds an exit-zoom owner, with an independent revision marker.

```text
H accordion/disclose/{content,hover}
H accordion/{plain,plaincontent}/content
R accordion/{content,disclose,plain,plaincontent}/height
H dynamic/{replace,typeface,updated}/true
H edit/content/{fill,group,height,pair,sizepaint,trio,width}
H edit/enter/{content,fill,group,height,hover,opacity,padding,pair,shared,sizepaint,trio,width}
H edit/enterbg/{content,fill,group,height,hover,hoverbg,opacity,padding,pair,shared,sizepaint,trio,width}
H edit/enterw/{auto,content,fill,group,height,hover,opacity,padding,pair,scroll,shared,sizepaint,trio,width}
H edit/group/{content,fill,height,pair,sizepaint,trio,width}
H edit/pair/{content,fill,group,height,sizepaint,trio,width}
H edit/{auto,height,plain,staticcontent,staticfill}/{content,fill,group,pair,sizepaint,trio,width}
H edit/{fill,sizepaint,width}/{content,group,height,pair,trio}
H edit/{fixed,loop,opacity,padding,shared}/{content,fill,group,height,pair,sizepaint,trio,width}
H leaf/enterbg/{fill,group,height,hover,hoverbg,opacity,padding,pair,shared,sizepaint,trio,width}
H leaf/enterfill/{auto,fill,fixed,group,height,hover,hoverbg,loop,opacity,padding,pair,rot,scroll,shared,sizepaint,trio,zoom}
H leaf/enterw/{auto,fill,group,height,hover,opacity,padding,pair,scroll,shared,sizepaint,trio}
H leaf/{scale,turn}/{auto,exit,fill,group,height,hover,hoverbg,loop,opacity,padding,pair,scroll,shared,sizepaint,trio,width}
R leaf/{enterbg,enterfill,enterw,scale,turn}/content
H local/{capture,group,late,switch}
R local/{auto,exit,grow,negative,size,text}
R sparse/{new_exit,parent,prose,scale,sibling}
H steady/content/{fill,group,height,pair,sizepaint,width}
H steady/fixed/{content,fill,group,height,pair,width}
H steady/group/{content,fill,height,pair,sizepaint,width}
H steady/loop/{content,fill,group,height,pair,sizepaint,width}
H steady/pair/{content,fill,group,height,sizepaint,width}
H steady/plain/{content,fill}
H steady/{auto,height,staticcontent,staticfill}/{content,fill,group,pair,sizepaint,width}
H steady/{fill,width}/{content,group,height,pair}
```
