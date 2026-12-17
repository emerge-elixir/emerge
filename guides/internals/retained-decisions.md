# Retained renderer decisions

These are standing decisions, not a list of ports. The comparison is with Emerge
`main` at `aef5e42f`; the [parity tracker](../../plans/api-parity.md) owns missing
behavior. When a port takes a different route or changes a result, record the
`main` contract, the choice, the reason, and a witness here. For a user-visible
difference, also add or update a [release-note candidate](retained-changelog-candidates.md).
An implementation difference alone is not a release note.

### D1. One producer, one invalidation

`main` feeds tree, event and render actors with layout/scene and registry
outputs. Retained accepts all edits first, invalidates **once against the final
tree**, then computes context ↓, measure ↑, flow ↓, reflow ↑, place ↓, paint
context ↓ and compose ↑. Shapes implement the work they own. One child order
serves layout, draw and hit testing. An unchanged value stops only its readers;
a sibling or a moved occurrence can still need work. This avoids both early
invalidation and a second renderer for the supported subset. On live binary
headless and Wayland the NIF applies each edit to the preceding **accepted**
declaration. The tree actor reads those shared records; it does not reapply
wire or borrow a mutable document from the renderer. A stalled consumer can
exhaust credit, but busy means neither accepted nor queued. [Layout flow](layout-refresh-render-flow.md) · [work queue](../../native/emerge_skia/src/tree/queue.rs).

For retained scroll windows, distinguish changing a local drawing or hit from changing exposure. Compose identifies the changed child edges; a stable selection uses those edges for both projection and recording. A change to inherited geometry or membership still propagates. Equal boxes do not prove equal ink or routes. [Measurements and counterexamples](../../plans/retained-layout-work.md).

### D2. Identify occurrences rather than matching subtrees

`main` requires global keys but its reconciler looks for a child among the
old children of that parent. Retained matches an explicit key **and kind**
anywhere in the preceding accepted declaration, including on promotion to
root. Unkeyed children match by kind at their ordinal under a matched parent.
Accepted absence ends an occurrence; reusing the key later does not revive a
press. Equal-looking siblings may share measured values or glyphs, never an
ID, incoming constraint, hit or callback. This makes moves continuous without
using geometry or hashes as identity. [Identity tests](../../test/emerge/stable_identity_test.exs) ·
[press across promotion](../../test/emerge_skia/viewport_constraints_test.exs).

The [snapshot reconciler](../../lib/emerge/engine/reconcile.ex) still visits the
new declaration. A matched key is not evidence that a row is unchanged. Reuse
its VNode only after forward targets settle and its resolved attrs (including
callbacks), attachment, inherited inputs and ordered children agree. The public
assigned tree still takes non-wire fields such as `frame` from the new declaration.

### D3. Replace one target instead of sending a list of mutations

`main` uses EMRG v9 full trees and separate patch opcodes. Retained uses zero
or one v11 `patch(target, subtree)`. A bare live ID keeps a subtree; a node
can keep its attributes or children independently. No move opcode, unchanged
subtree resend or v9 decoder. Native validates the whole replacement before
changing the tree, so a bad edit cannot partly remove an installed target.
`upload_tree/2` mounts into a vacant renderer; keep its returned state and use
`patch_tree/3` for later declarations, even to replace the root. `nil` clears;
`none()` is a live element; empty patch bytes mean no tree change. This is a
wire and low-level API break, not just compression: `Patch.diff/2` now yields
replacement terms (`Patch.patch/2`, `Patch.full/1`), and `DiffState`/`VNode`
carry occurrence indexes. Regenerate saved binaries with the matching producer.
[Wire format](emrg-format.md) ·
[decoder tests](../../native/emerge_skia/src/tree/tests/topology.rs).

### D4. Reserve before committing

`main` has no public tree-workspace setting. Rather than grow stores during
layout or paint-input preparation, check peak
old/candidate overlap, detached residents, glyphs and scratch before accepting
the edit. Startup-only `Config.Renderer.tree_headroom_percent` defaults to 80,
range 0–1000; fitting updates spend the reserve, not top it up. Input limits
include 64 MiB per wire body, one million nodes, root depth 0 through 512
and 64 levels of length operators. [D42](#d42-budget-font-resources-not-declared-sizes)
removes the initial 64-size ceiling. A refused edit leaves
prior state usable. Zero heap calls were checked for first compute **after**
reservation and fitting edits through prepared draw/hit inputs, not for
provisioning, drawing, BEAM messages or display. [Configuration test](../../test/emerge_skia/config_control_test.exs) ·
[allocation boundary and controls](../../native/emerge_skia/src/tree/tests/allocations.rs).

The live [storage ledger](../../native/emerge_skia/src/tree/storage.rs) caps
declaration charges at 512 MiB, workspace at 1 GiB and inline media at 256 MiB.
These are separate ceilings, not estimates of process memory. A draft's cumulative
reservation must fit half the corresponding account. A fitting transaction
blocked by pinned readers returns busy; one that exceeds its limit is refused
permanently. Neither advances the accepted revision.

### D5. Publish input with the successful submission

`main` rebuilds event state through its actor pipeline. Retained prepares draw,
hits, local coordinates and callback changes together but installs them only
after binary delivery, a successful window handoff, or reuse of still-valid
submitted pixels. If A is visible, B is sealed and C is accepted, B's success
publishes B, not C; B's failure leaves A. A callback-only edit may change the
route without changing any pixel. Element-local click payloads already exist
on current `main`; the decision is about **which frame** they describe.
[Frame and click controls](../../test/emerge_skia/retained_tree_slice_test.exs) ·
[sealed route ordering](../../test/emerge/viewport_submit_routes_test.exs).

Select twice: skip superseded commands **before drawing**, then choose the
newest eligible **completed image** at handoff. If C is still drawing, submit
ready B; if both completed before the claim, submit C. The dispatcher installs
the claimed bundle's mapping and epoch, and retires its predecessor's callbacks
after their last event. Capture pins installed pixels, not the declaration.
[Stall witnesses and measured trade-offs](../../plans/checkpoints/performance/tree-owner-isolation.md).

Exercise that boundary through `EmergeSkia.send_input/2` on binary headless
or real seat input on Wayland. Unlike `main`'s test harness this cannot inject
a resolved element event, set an animation clock or drain the queue. The
old `Native.test_harness_*` bindings and PRIME test-only close helper are not
port targets. Neither are `Native.tree_node_count/1`, `tree_is_empty/1` and
`tree_clear/1`: inspect/layout or patch the same tree instead. Keep detached
codec/layout clients, not a second frame/hit API. The viewport event handler
and PRIME shutdown-result helper are private; positional native startup is an
internal ABI, not the application's `start/1` contract.

### D6. Resolve constraints at the site that offers the space

Instead of special-casing the root in layout, the viewport supplies ordinary
available width and height at a zero offset. Unlike a layout parent it never
reads root alignment for that offset. Keep the attributes: a root El can use
them for its child, and a future parent may use them to place a [demoted
box](../../test/emerge_skia/root_alignment_test.exs).

An El offers each axis to its one child; a Row splits width, a Column splits
height. A parent-assigned share is not evaluated
as available space again. For static `min`/`max`, fold simple expressions on
admission; evaluate irreducible formulas from validated bytes, not a heap AST.
Redistribute actual charges after a cap/floor binds, and use the child's own
post-wrap content where the policy reads it. Otherwise a cap can leave space
beside a sibling that could use it, or cut a second line off. An offer is not
a clip: El doesn't clip; the four linear containers clip paint and hits to the
host, without changing the child's size. Like `main`, an El resolves each
child alignment from the child first, then the immediate El, then start;
this is not an inherited text style. Place uses the child's actual outer box,
including late packed width, not its natural fit. [El alignment and moves](../../test/emerge_skia/el_child_alignment_test.exs) · [Flow and examples](layout-refresh-render-flow.md) ·
[main-axis regression](../../test/emerge_skia/mixed_content_fill_test.exs).

Subtree and display scale compose. Explicit font size resolves where declared;
implicit text is **16 logical pixels at the text site**, not the 16 device
pixels observed on the reference. Use actual bundled Skia metrics, not an
approximate width. Fractional window input uses the installed buffer/logical
extent ratio, not the requested nominal scale. These choices keep geometry,
glyphs and local coordinates together. [Scale regressions](../../test/emerge_skia/layout_scale_test.exs).

Keep the intrinsic question separate from final allocation. For example, while deriving a Column's content width, a fixed-width wrapped paragraph can supply its fitted height; a sibling whose fit needs that **same Column width** supplies intrinsic height to this calculation only. Allocate the placed group from actual fits. Fixed-height prose need not build fragments just to give a number. A document supplies the final bands for its direct paragraphs. [Site rules, one-solve and sparse/fresh controls](../../plans/size.md#implementation-order).

### D7. Share fill widths per wrapped line

**Intentional behavior change, not a fix to `main`.** In a 100px WrappedRow,
gap 4 and two 20px-content cards, `main` offered each fill child 100px; both
plain and 1:3 fills occupied separate lines. We chose the widths measured in
`mdgriffith/elm-ui` 1.1.8: form lines from minimum outer widths first, then
share each line by weight from zero bases, respecting those minima. A non-fill that turns a wrapped height into width uses its independently measured occupied extent in line formation. Reflow uses
the same breaks. Equal fills take **48/48**; 1:3 takes **24/72**, not 34/62;
at 44px they take 20/20; at 43px each takes its own line. Keep Emerge's
leading vertical placement and line gap, not CSS cross-axis stretching.
Existing plain-fill layouts can change.

For a pixel bound on a fill, a cap lowers the automatic content minimum for
breaking; an explicit floor replaces that minimum, even at zero.
Unused width goes to uncapped siblings **on that line**. On `main` at `aef5e42f`,
a 30px cap gave A 30px on line one and B 100px on line two. With the elm-ui
rule the same unpadded cards take **30/66** on one line. A 10px cap on 20px
content fits beside the peer at 34px, not 33px; a 70px floor fits at 94px,
not 93px. Keep Emerge's outer-box units: with 6px left/right padding a 10px
cap is still 10px (as on `main`), not elm-ui's 12px padding minimum.

For `min(content(), fill())`, break at the child's minimum outer width and cap
its share at its **preferred** outer width (including padding, before wrapping).
On `main` at `aef5e42f`, two 20px chips with gap 4 made a 44px-wide card; a
fixed 20px peer fit beside it at 68px but wrapped at 67px. Retained keeps the
peer on that line at 67px: A gets 43px and wraps its chips instead. At 44px
both still fit at 20px each; at 43px the peer wraps. A content edit can change
the cap without changing the minimum, so the parent reads both measurements.

For `max(content(), fill())`, preferred outer width is instead a floor. In a
67px host with gap 4, A's two chips of 20px and 19px need 43px together. A
20px fill peer fits exactly. Grow the 19px chip to 20px: A now needs 44px,
so the peer wraps and both get 67px on their own lines. At `aef5e42f`, `main`
gave both cards 67px before **and** after the edit, with the peer at y=4.

Nested bounds compose around a single fill. For `min(px(50), max(content(), fill()))`
with a 64px host, gap 4 and a 20px-minimum peer, a 40px content floor fits:
A/B take **40/20**. Grow the content to 41px: B wraps to y=16 and A stops at
its 50px cap. `main` at `aef5e42f` drew A at 50px and B at `(0,4)` with width
64px in **both** states. `min(max(content(), px(10)), fill())` still breaks
at the capped automatic minimum, not at 10px: the fill can undercut the bound.

With any number of fill leaves, only a floor **guaranteed by the whole width**
replaces the automatic minimum. Pixels and preferred content guarantee a floor;
fill alone does not. `min` needs a guarantee from both operands, `max` from
at least one. Thus `max(fill(), fill(3))` keeps its automatic minimum, while
`max(px(0), max(fill(), fill(3)))` has an explicit zero. Every fill leaf in a
child's width uses the same line unit; the resulting width counts **once**.
In an 84px host with gap 4, A `max(min(fill(3), px(cap)), fill())` next to B
`fill()` takes **40/40** at cap 30 and **50/30** at cap 50 (20px content each).
`main` at `aef5e42f` put both on separate 84px lines at both caps.

Keep line formation separate from sharing: it reads child measurements, host
inner width and gaps, not lengths, weights or trial shares. Row, each wrapped
line and Column's height group use the same allocator on the authored lengths.
[Submitted frames and clicks](../../test/emerge_skia/wrapped_row_fill_test.exs) ·
[minimum on a moved child](../../native/emerge_skia/src/tree/tests/wrapped_width.rs).

Height is independent of those width shares. Like `main`, a definite host
offers its whole inner height to each fill child; a content host offers the
natural height of one row before packing the stack. Use the children's
post-wrap fits for that basis. Advance each line by its tallest **outer** box,
not just the content inside it. On `aef5e42f`, raising a child's height cap
from 16px to 32px left the next line at y=18, overlapping the taller box.
With 2px top padding and gap 4 it should move from **y=22 to y=38**. This
overlap correction is distinct from the intentional width-sharing change.
[Pixels and local clicks](../../test/emerge_skia/wrapped_row_height_test.exs).

### D8. Submit the same retained drawing to explicit Wayland presenters

Do not import `main`'s scene renderer or upload CPU-drawn glyph masks as a GPU
frame. Shm submits a CPU buffer. GL/Vulkan draw outlines as triangles on a
multisampled GPU target; keep the last successful target for capture on demand.
A configure, acquire or frame callback does not alone install output. For
`:auto`, probe compiled presenters in order: Vulkan, OpenGL, CPU shm. Skip an
unavailable loader or unsupported hardware, not a fatal probe error. Only
`:auto` tries a second GPU API. `main`'s window startup reserves raster
fallback for `:auto`. Here, on proven hardware
unavailability **at startup**, even an explicit GPU request may use CPU shm
for the whole session and warn once. An explicit Vulkan **device** is stricter:
match its primary or render identity and any compositor feedback on the same
presentable hardware GPU, or fail startup. Never substitute another device or
shm for a pinned request. Report requested and selected APIs; a
missing explicitly requested feature, ambiguous device or runtime failure is not that fallback.
This keeps output ownership explicit without calling software rendering a GPU
pass. Draw into independently owned targets; on handoff GL samples the
resolved share-group texture and Vulkan copies the finished image on a
separate transfer/present queue. Capture is not part of ordinary handoff.
The private AMD seat exercised integer scale and a 1.0→1.5 configure; neither
handoff nor a frame callback establishes physical scanout. [Presenter](../../native/emerge_skia/src/session/wayland/mod.rs) ·
[capture](../../native/emerge_skia/src/session/capture.rs).

### D9. Apply supported live controls directly

`main` queues native desired revisions and can supersede or fail device work.
For the retained title, input mask and frame cap, the dispatcher applies a
bounded control message, then acknowledges its session/revision. `config_status/1` can
therefore already say applied on return. That token is not proof of a new
frame. Do not generalize this shortcut to asynchronous device, backlight or
power operations. [Control path](../../native/emerge_skia/src/session/mailbox.rs) ·
[status tests](../../test/emerge_skia/config_control_test.exs).

### D10. Wrap columns at the resolved height

`wrapped_column/2` is **new**, not one of the 13 `main` kinds. Append kind tag
14; use the same declaration order, group selection, allocator and placement
arithmetic as the other linear containers. Vertical membership needs the
post-width child heights and the actual height limit. Natural width fits the
occupied columns, not the widest single child. Cross-axis alignment is relative
to each group; it neither sizes the child nor changes where it breaks.

Share the arithmetic, not the schedule. Both wrap directions resolve an
explicit minimum at the child's scale; otherwise they keep the minimum from
that pass. Both compute the cross extent as the sum of group maxima with a
gap **between** groups. WrappedRow supplies the lines saved by Flow;
WrappedColumn supplies groups chosen at its height limit. The shared fold
never chooses breaks. [Geometry and rounding controls](../../native/emerge_skia/src/tree/tests/layout_rules.rs).

Only use a packed width in an earlier width split if its inputs can be proved
before that split. A 60px Column with a 16→17px header can independently give
its remaining **44→43px** to two 12×20 cards: they need **12→30px** of width,
and a sibling can rewrap at its new width. Contrast a content-width Column
with a width-sharing, wrapping header and two 30×21 cards (no gaps). At 30px
the header is 20px tall: the remaining 40px forces two columns needing 60px.
At 60px the header is 10px tall: the 50px left fits one 30px column. **Neither
width satisfies both constraints.** This is a retained example; `main` has no
WrappedColumn. Reject this cycle when folding the **final** affected group, including closed moves and sibling-only edits. A known single-column width lets a paragraph supply its height before packing. Group by vertical minima and settled non-fills, assign shares per column, then project cross extents. Offer the cards the single-column basis, **not** the resulting packed width. No previous-frame estimate or retry from Place to Flow. [Packing and refusal controls](../../native/emerge_skia/src/tree/tests/size.rs).

A width edit can add or remove the only reader of a Column's height shares
without changing the child's intrinsic clamp. Compare the **authored** reader
before and after the edit, against the final parent. For example, in a 16px
Column, `min(px(80), fill())` takes the offered 16px. After switching to
`min(px(80), max(content(), fill()))`, two packed columns can require 30px;
right alignment then starts at −14px on both a sparse edit and a fresh upload.
[Independent and circular cases](../../native/emerge_skia/src/tree/tests/wrapped_column.rs) ·
[submitted results](../../test/emerge_skia/wrapped_column_test.exs).

### D11. Place alignment groups without changing stacking

Like `main`, anchor the end group at the padded edge and center the whole
middle group between the occupied ends. In a 100px row with padding and gap
4, widths 36/12/20 at start/center/end give origins **4/52/76**, not 4/44/76.
Use resolved outer extents after sharing. Reset the cursors on each line of a
WrappedRow or column of a WrappedColumn; alignment must not change the break.

Unlike `main`, alignment never changes stacking order. In a 30px Row, declare
an end-aligned red 20px card first and a start-aligned blue 20px card second.
At `(15,6)` `aef5e42f` painted **red** using its derived child order. Retained
paints **blue** and routes the click to blue at local `(15,6)`: later eligible
siblings win in the one declaration order, even on overflow. The comparison
with `main` is of pixels, not its seat routing. [Public frames and clicks](../../test/emerge_skia/linear_zones_test.exs) ·
[transposed geometry oracle](../../native/emerge_skia/src/tree/tests/dimensions/zones.rs).

### D12. Distribute even gaps after sizing each linear group

`space_evenly()` is a container policy, not a fourth child alignment. It
activates on a pixel or fill-bearing **main axis**. Auto, content and bounded
content keep their authored gaps and alignment zones, even at the same size:
`px(100)` and `max(px(100), content())` are not interchangeable.

All four kinds use [one `Linear` implementation](../../native/emerge_skia/src/tree/shapes/linear.rs).
Keep authored gaps in intrinsic demand and wrap membership. A content parent
can assign a fill Row or Column its natural **76px**, including padding 4 and
two 4px gaps around three 20px cards. In a wrapped group, two fills with 20px
minima and a 4px gap still need **44px** to fit together. Once they fit, active
even spacing charges **zero** fixed gap to the allocator: they receive 22px each,
not 20px each. Editing the authored gap to 5 makes them wrap at the same 44px.

After width allocation in Flow or height allocation in Place, distribute the
nonnegative remainder across `n − 1` gaps between **resolved outer boxes**.
Use the same forward cursor in declaration order, with no edge gaps; a
singleton leads. Cross alignment, spacing *between* groups, clipping and
stacking do not change. In particular, `main` ignores the flag on WrappedRow:
in a 100px padded row, x=`4/28/52` becomes **`4/40/76`** here, by design.
There is no WrappedColumn on `main`.

El, Text and None retain the flag but have no main axis to distribute. A
flag-only edit there schedules no layout or paint and leaves hit geometry unchanged.
In particular, an El doesn't pass its flag to a nested Row. [Submitted
no-op and kind replacement](../../test/emerge_skia/inactive_even_spacing_test.exs).

A Column's early height share must use the same charge as final placement.
Activating even spacing with a 1px authored gap can change the assigned
height **43→44**, its child's packed
width **30→12**, and a peer's width **34→52** before that peer wraps. This
uses the proven height group, not a previous-frame estimate or a layout retry.
[Row frames](../../test/emerge_skia/row_even_spacing_test.exs) ·
[Column and wrapped frames, kept moves and local clicks](../../test/emerge_skia/linear_even_spacing_test.exs) ·
[breaks, equal-size policy edits, rounding and failed handoff](../../native/emerge_skia/src/tree/tests/linear_even.rs).

### D13. Align single-line ink inside its settled Text box

Resolve local `Font` alignment → inherited alignment → left in Context, after
accepting edits. Alignment is not a strike resource or a glyph-cache key.
Only a Text with **omitted width** and non-left alignment takes the available
width instead of its natural run. This isn't a fill request: horizontal rows
still plan the measured slot. If a WrappedColumn needs an early packed width,
Measure uses the same child width rule as Flow, including when packed content
caps a fill share rather than setting the final width in Place. In a 120px Row,
a centered label can raise that cap from 49.765625px to above 60px: the two
children then take 60px each. Switching center ↔ right doesn't change the share.
[Native reader and publication controls](../../native/emerge_skia/src/tree/tests/text_align.rs).

Like `main`, use the signed space between the scaled insets, the run's visual
width and its left overhang. Keep the baseline, clip ink at the Text frame (not
at the padding), and hit-test the submitted box. In a 100×40 El with padding 4,
white `Hi` starts at x **6 / 44 / 82** for left / center / right; the fully
white bounds stay 8×12 at y=8. Explicit left restores the natural-width box.
The existing [default-size scale rule](retained-changelog-candidates.md#verified-fix-candidates)
still applies. [Public frames and local clicks](../../test/emerge_skia/text_alignment_test.exs).

### D14. Break paragraph lines once and submit their hit regions with the ink

Measure the preferred unwrapped width; in Reflow use the final width and the
vertical extent of each local float. Its width constraint is an **offer**, not
an assigned share: a `max(px(104), fill())` float can overflow a 76px band.
Align each finished line separately, including the last. An explicit paragraph
Font alignment overrides its horizontal box helper, then the inherited Font
applies. Neither rule positions the paragraph in its parent. Independently,
`align_top`, `center_y` and `align_bottom` on a direct inline child place each
continuation in the occupied height of **its own line**. Layout rotation can
enlarge that height; paint-only rotation cannot. Move the glyph baselines,
decoration and click bounds together, without changing line membership.

Each [fragment](../../native/emerge_skia/src/tree/paragraph.rs) names a range
in its Text run and its direct inline owner. Adjacent words of the same El on
one line share a decorated box; each continuation gets its own insets and
border. Place and both painters consume the relative result. A color-only edit
need not rewrap; a different word with equal metrics must not reuse stale
ink. A kept wrapper that becomes a float must relinquish its inline geometry
even at an unchanged origin. Admission reserves old and new fragments, scratch,
strikes, commands, clips and material bytes before committing. A prepared
drawing owns variable paint bytes once per contributing element, not per word.

**Intentional input difference:** use the submitted continuation as a hit region
and the listener's outer origin across all its lines for local coordinates;
the space between continuations is not a link. In matching compositor crops,
a press/release at `(53,41)` reached the paragraph at `(48,36)` on pinned
`main`; retained delivered the wrapped link at `(44,32)`. After widening the
paragraph during a press, release at `(53,13)` delivered that same link at
`(44,4)`. The float, rounded corner and gap controls agreed. [Public edits and
clicks](../../test/emerge_skia/paragraph_flow_test.exs) · [failed submission and
resource controls](../../native/emerge_skia/src/tree/tests/prose.rs) ·
[qualification and scope](../../plans/checkpoints/layout/paragraph.md).

### D15. Resolve shared float bands in document order

A TextColumn measures the widest block and the sum of block heights, authored
vertical gaps and insets. It offers widths before reflow, but does not allot
Column height shares. An explicit left/right child floats; each side stacks
independently. Floats don't advance the block cursor. A non-floating paragraph
can start alongside earlier floats; any other ordinary block clears below them.

[Document reflow](../../native/emerge_skia/src/tree/layers/document.rs) positions
the paragraph **before** running the same [line breaker](../../native/emerge_skia/src/tree/paragraph.rs)
against shared exclusions. Fragment positions remain paragraph-relative; the
float rectangles are document-relative. Search for a float's band with its
measured width and height, then exclude its final outer box. This matters for
a floating paragraph: content can grow after wrapping, but a pixel cap or a
fill-height float does not take all that wrapped height. A clean paragraph with no incoming
exclusions can reuse its relative result below a changed block. Do not solve a
provisional paragraph, sort children by resulting geometry, or use a previous
frame to decide where to break. Document child rectangles, including late packed
widths, are read directly in Place. Prepared drawing and hits still install together.

[D11](#d11-place-alignment-groups-without-changing-stacking) applies even where
a stacked float overlaps a later paragraph. At `(15,90)` on the private Wayland
seat, `main` painted and routed the blue float `(8,5)`; retained painted and
routed the later paragraph `(8,55.16)` (rounded here). For an **uncapped
fill-height block**, both implementations offer `f32::MAX`, not the viewport's
height. Retained clips solid backgrounds to their visible bounds before raster;
it does not make them disappear because the full rectangle is too large for
Skia. [Whole frames, seated observations and scope](../../plans/checkpoints/layout/text-column.md) ·
[public regressions](../../test/emerge_skia/text_column_test.exs).

### D16. Apply image opacity at the compositing boundary

`main` can request `save_layer_alpha(None, …)` for image opacity. `None` means no explicit content bounds, not a demonstrated full-screen allocation. Retained seals the sampled bitmap and fit with the drawing. A single ready source-over bitmap multiplies its paint alpha and draws once. A decorated image or overlapping subtree is not one bitmap: keep original opacities inside one bounded group and apply the group's opacity on restore. A precomposited snapshot qualifies as a bitmap; a list of cached commands does not. No retained paint-layer cache is implied.

The byte alpha is `round(clamp(alpha, 0, 1) * 255)`. Zero skips painting, not input; successful submission still installs hits. Bounds are hints: union paint extents including ink, translated children, shadows and sampling outsets, intersect the device clip and surface, round outward, map back to local space. The nearest media clip may bleed; an outer clip does not become relaxed. In the raster comparison, avoiding the intermediate surface changed 57 AA-edge pixels across eight half-opacity frames by **one level per channel at most**. Forcing isolation reproduced all 228 reference frames. Prefer the direct bitmap draw to reproducing that intermediate rounding.

Resource completion enters [D1](#d1-one-producer-one-invalidation) as a change to an immutable source. Keep the previously bound dimensions and pixels together while loading a replacement. Reject stale occurrence tickets; dimensions have layout readers, while equal-sized new pixels have only paint readers. An accepted edit, a decode and a successful presentation are three different events. [Resource and submission tests](../../native/emerge_skia/src/tree/tests/images.rs) · [layer counters and bounds](../../native/emerge_skia/src/tree/paint/opacity/tests.rs) · [frames and real input](../../plans/checkpoints/layout/raster-images.md).

### D17. Bind JPEG pixels in display orientation

Pinned `main` uses the encoded dimensions for layout and requests that size from an orientation-aware decode. A non-square 16×8 JPEG tagged for a quarter turn produced the failure indicator instead of a portrait. Retained decodes the encoded dimensions first, then applies EXIF orientation once on the asset worker. In full-resolution mode the immutable display-oriented bitmap supplies intrinsic width, height and texels to the tree. This keeps measurement, fit and hit geometry on the same coordinate system across source replacements; the tree does not need an EXIF transform. Reserve both pixel buffers for a transform, release the raw staging pixels before publishing, and charge cached or sealed display pixels until their last owner drops them. An upright JPEG takes the ordinary single-bitmap path. [All eight origins and budget tests](../../native/emerge_skia/src/raster_assets/tests.rs) · [full-frame comparisons](../../plans/checkpoints/layout/jpeg.md).

### D18. Fit decoded memory to the prepared drawing

A thumbnail's decoded dimensions are **not** its intrinsic size. In sized mode retain one immutable compressed record per live source identity. Use its display dimensions for layout and crop math. During preparation collect the largest fitted device-space demand of that source in the command stream; contain uses the drawn rectangle, cover the whole scaled image before cropping. Exclude sampling bleed and cap each axis at the display size. Scale the source crop as origin and extent, not by subtracting rounded rectangle edges. For an EXIF quarter turn, transpose the target into codec coordinates and turn the decoded pixels once.

Use an existing live or cached bitmap only if **both** axes suffice. Otherwise the asset worker decodes at a sufficient codec size and resamples to the exact target. Budget compressed data separately from resident pixels; count staging, old drawings and the new candidate while they coexist. The LRU holds at most one eligible bitmap per name, not a pyramid. With caching disabled an installed or sealed drawing still owns the pixels it uses. Neither a header nor a larger decode installs hits. Reject obsolete work; a successful in-flight decode may satisfy a new preparation that explicitly wants the same immutable record and target.

`main` can decode a smaller visible use and then a larger one in replay order. Retained binds the largest demand once **before** replay, so a small first use can look like `main`'s warmed draw rather than its cold first draw. Do not keep an extra size or perform codec work in replay to recreate that intermediate state. [Resource and crop tests](../../native/emerge_skia/src/raster_assets/tests.rs) · [memory, complete frames and real input](../../plans/checkpoints/layout/sized-rasters.md).

### D20. Share one Skia picture per SVG source on every renderer

We use AnyRender to record each resident SVG as a Skia picture so CPU and GPU renderers can reuse the same vector artwork across sizes and tints without storing a bitmap for each size.

### D21. Declare artwork by source, not cache ID

On pinned `main`, a second Image could draw a loaded PNG by the ID from that renderer's log; a fresh `:await` export with only the ID showed the missing-image indicator. There was no public registration API. Retained declarations name the file or supply encoded bytes instead of depending on what a particular renderer has loaded. The DSL and codec reject `{:id, id}`; [wire variant 0](emrg-format.md#retained-image-sources) stays unused. This does not change element IDs, file authorization, picture reuse or the digest references that keep repeated inline bytes out of edits. [Declaration tests](../../test/emerge/ui_test.exs) · [codec tests](../../test/emerge/attr_codec_test.exs).

### D22. Turn the media shape, not its device bounds

An Image paint pose preserves the layout slot. Apply independent ancestor clips before the pose; apply the leaf's own or borrowed media mask in its local plane. A device bounding box can limit visibility or opacity work, but using it to expand bitmap sampling makes a turning square pulse. Instead divide the one-device-pixel allowance by each transformed unit-axis length. Hits use the inverse pose and the actual local shape, never the bleed. At 45° the tip of a 100px square under an 8px borrowed radius paints and hits, while the exposed corner does neither. [Reference differences](../../plans/images-and-svg.md#rotation-clips-and-installed-input) · [pixel and local-coordinate controls](../../test/emerge_skia/raster_images_test.exs).

When an undecorated bitmap Image borrows a non-scrolling parent's border, use the **outer** frame and radii for sampling. Clipping the extra pixel against the ordinary inner mask leaves a visible seam under a translucent stroke. Only expand axes filled by the image: contain must still show the backdrop through the letterbox. The inner boundary still governs input, and neither the decoded target nor the SVG grows. [Two-background comparison](../../plans/checkpoints/image-border-bands.exs) · [scroll, fit and hit controls](../../native/emerge_skia/src/tree/tests/images/fit_boundaries.rs).

### D23. Use the allocated edge for Image aspect sizing

Only a literal pixel dimension paired with bare content infers aspect before allocation. Folding a bound to pixels must not turn it into that literal. Keep the authored-axis facts from the wire walk alongside the ordinary folded length; no second expression tree. Once a fill is allocated, project its **inner** extent through the source's display ratio, add the opposite insets and apply the receiving content bounds. Neither a second fill nor unknown art supplies an aspect ratio.

The height comes from the **offering site**, not a list of parents that permit Image. A document block has unbounded available height; a float searches at measured demand and excludes the allocated box. A Row uses its unallotted cross basis; a Column assigns the remainder after sibling charges and gaps. A height measured at a known width can supply such a charge even through filling wrappers. A content Column preserves the Image's intrinsic width minimum; Place still projects the actual allocated height. [Allocation and source controls](../../native/emerge_skia/src/tree/tests/images/sizing.rs) · [submitted clip, width and local click](../../test/emerge_skia/static_size_test.exs).

### D24. Decode still WebP on the existing raster worker

The tested VP8L, VP8 and VP8X+alpha images matched missing art on pinned `main`. Accept them as an addition, not as a recovered cache ID or an extension-only promise. Preflight one bounded still and use the decoder in the same Skia as other rasters. A valid header can supply display dimensions but cannot stand in for successful pixel decoding. Apply EXIF once, preserve the source permissions and fitted-pixel budgets, and reject animation rather than silently displaying its first frame. [Independent reference fixtures](../../priv/test_assets/SOURCES.md#reproduce-the-still-fixtures) · [worker and pixel tests](../../test/emerge_skia/still_images_test.exs).

### D25. Separate the local box, the occupied slot and the installed pose

Resolve width, height, content bounds and children on the **authored axes**. Layout rotation reserves the axis-aligned bounds of that border box; center the local frame in the reservation. Non-fills charge the occupied extent. A fill share still sizes its local axis: a splitting Row advances by the width it assigned, but a Column advances below the occupied height. Both size shares before computing even gaps or the center group's spare room. A change to a fill's local content can therefore move a peer or resize its share even at unchanged occupied width or height. [Reference controls and limits](../../plans/static-layout-transforms.md#layout-controls).

Do not resolve a dependency on the last frame or add a second layout loop. Carry declaration-only facts about height readers and width-dependent reflow on the final edges. An independently measured local height can project width before a split; a placement-only site can use the settled box. The [ordinary scheduler](../../native/emerge_skia/src/tree/layers/constrained.rs) measures a turned non-fill at its proved width. Row and WrappedRow read the occupied charge without running Flow or Reflow early. The [original pixel-width Row](../../plans/row-independent-turn.md) is one case, not the admission rule. If the card passes its height to an Image that takes width from a paragraph beside it, the paragraph cannot first supply a post-wrap content cap for that same height. Resolve this turn's mixed cap on intrinsic demand; use the resulting extent for both the Row charge and the placed slot. A paragraph with independent lines still supplies its fitted height. [Reference and regression](../../plans/size.md#s5-row-charges-and-wrappedrow-membership). In a TextColumn an axis-mixing turned Paragraph clears earlier floats as a block.

A paragraph measures preferred inline demand without offering a wrapper's block height to its Text. An axis-mixing `UI.rotate` makes the actual phrase one item on the line: align and advance by its rotated footprint, not by the horizontal advance of its separate words. Keep the original local word positions for painting and inverse hits. `Transform.rotate` leaves ordinary line breaking and line height unchanged. At 180° both tags preserve the line footprint and turn the same [continuations](#d14-break-paragraph-lines-once-and-submit-their-hit-regions-with-the-ink). When the El becomes a float or moves out of prose its Text again receives a block offer. [Geometry, ink and hit controls](../../plans/inline-layout-rotation.md#reference-cases).

For paint, extend [D22](#d22-turn-the-media-shape-not-its-device-bounds) through the subtree. A prepared plane names its parent and the clips that stop in that space. Apply those clips **before** changing spaces, including a rounded continuation before its Text's own pose. The drawing uses the forward steps; its paired hit data uses the inverse at each boundary. An outer shadow uses the composed transform but, as before, is not clipped by an ordinary host or included in the click shape. Never substitute the conservative device bounds for the shape. This needs no transform matrix in EMRG, duplicate child order or new frame clock. Edits to `Transform` preserve sibling layout and need no remeasurement; the installed drawing and hit geometry can still change. [Native regressions](../../native/emerge_skia/src/tree/tests/transforms.rs) · [rejected handoff and callback-only installation](../../test/emerge_skia/stage_isolation_test.exs).

### D26. Stack Nearby by layer, then by declaration order

A menu on each sibling belongs to the same layer. Tooltips attached to those menus paint above both menus, but below a scrim attached to their common ancestor. This differs from concatenating each sibling's entire escape list. Keep `behind_content` local, between the backdrop and ordinary content. Use the same visits for drawing and hit packing, with a front-root blocker below that root's children. Only successful installation makes a new hit order observable.

Keep one ownership order, with the tag on the edge. Derive layers while packing a changed port: finish the entire deepest pending FIFO before choosing the next one. No sort, stored z-index, additional surface or layout pass. [Geometry and scope](nearby-semantics.md) · [layer algorithm and qualification](../../plans/nearby-layers.md) · [delivered overlap and local clicks](../../test/emerge_skia/nearby_layers_test.exs).

Layout follows a different order. A panel never supplies a size to its host, so finish dirty layout in order of **mount-edge count**, reusing the same five phases at each rank. Even a local behind waits for its host's Place. Use the placed local border box directly for slot offers. For an inline El this is the box enclosing the aligned continuations, not a new rectangular listener. [Scheduling, reference comparison and installation tests](../../plans/nearby-layout-scheduling.md).

### D27. Scroll the content and route against the installed port

`main` reconciles app proposals in a scroll event session. Retained needs the same controller contract without a second event registry or layout pass. Keep live progress as a fraction; read the ordinary children's unscrolled boxes after Place to determine range and resolve a new key. Clip ordinary content at the stationary inner edge. A row's Nearby escapes move with the row. While the [attachment edge is visible](#d35-test-each-nearby-attachment-edge-independently), the whole menu can paint and take clicks outside the port. Once the attachment is out, omit that menu from both streams. Port-owned panels stay put. `clip_nearby()` still clips the panels themselves. Ordinary outer shadows keep the enabled-axis boundary, rather than inheriting every box clip.

After composition, [project](../../native/emerge_skia/src/tree/layers/projection.rs) the port into the settled child order once. Cache ordinal runs on the port; both collectors read them without a row search. Conservative ink, hit, anchor and shadow bounds admit potential contributors. Test selected attachments against the actual windows before submitting their escapes to either band; a menu's overlap cannot keep its offscreen anchor alive. An opaque interior can eliminate a draw, never a hit. [Work counts and clip regressions](../../plans/scroll-paint-visibility.md).

Wheel, pan and scrollbar chrome use one installed hit stream with content-ancestor links. Pending absolute receipts let the display accept more input without waiting for layout or installation. The tree discards old attachment/axis receipts and distinguishes actual callback echoes from app jumps. [Range and replacement tests](../../native/emerge_skia/src/tree/tests/scrolling.rs) · [held and rejected frames](../../test/emerge_skia/stage_isolation_test.exs).

### D28. Keep tab order out of pointer hit packing

A clipped row can contain the next Tab stop, but cannot take a click outside the port. Seal focusable attachments in declaration order with unscrolled bounds and links to enclosing ports. Read settled layout; do not reopen hidden rows in the hit collector. Reserve this bank during edit admission and share it on position-only frames. Port range and controller replacement receipts can change without copying the stop order. Reveal from the inner port outward, using pending absolute positions so a second key need not wait for layout.

One installed dispatcher owns the primary gesture. Wayland delivers seat contacts and keys; binary headless feeds the same dispatcher. Keep raw contacts independent of tap/drag/swipe/pan arbitration. Releasing a mouse or touch content pan may post finite momentum, but only one unacknowledged sample; an installation delay is not a queue of input ticks. [Input contract and verification](../../plans/other-scroll-inputs.md).

### D29. Exit is a visual ownership boundary, not a list of supported widgets

Removing an exit owner makes its displayed subtree a **ghost**. Keep drawing it
in its former ordinary or Nearby order until the terminal frame is installed.
No part of a ghost produces hits, tab stops, key bindings, editor endpoints,
scroll targets or callbacks. A moved occurrence belongs to its new public site.
A name reused during the exit is a new attachment.

Implement paint exits once at that boundary. Do **not** make a widget kind,
child count, editor, nested control, or particular demo tree a condition for a
fade or translation. Price the actual overlap before accepting the edit. If a
resource has live state, retain the installed *visual value*, not its input
controller or the newest unshown value. Distinguish restrictions on the
animation operands (for example changing a layout dimension) from restrictions
on what can be displayed.
Test new examples as witnesses to this rule, not as new permissions.

### D30. Estimate frame time once; let the output supply the cadence

A backend or renderer supplies an explicit period when it knows one. Headless uses its configured rate; do not infer a monitor frequency from binary delivery. On a window, the rate limit is a **draw ceiling**, not the display period. A backend can supply a monotonic phase observation and, if the period is unknown, an observed interval. Do not mix clock epochs, learn refresh from idle or capped submissions, or carry phase across output changes.

Use the shared [`FrameIntervalEstimator`](../../native/emerge_skia/src/frame_interval.rs) to select the next useful time at or after the consumer's deadline. The session owns preparation lead, credit, retries and animation opportunity IDs; neither a timing hint nor a prediction advances them. Only an installation acknowledges the displayed scene. A phase update must not postpone an already armed opportunity by an extra refresh. When the rate is unknown, missed callback slots are not evidence of a slower output. Count misses with [separate presentation feedback](../../plans/checkpoints/animation/paced-output.md), not callback, render or install times.

### D31. Sample effective attributes before ordinary layout

A frame sample changes the effective fields of a mounted occurrence, not its authored declaration. Sample active tracks at one time before reading shared layout inputs. The allocating parent fits participating siblings on its axis and installs the resolved pixel lengths as effective fields. Row flow and Column placement do not sample curves. When a content endpoint changes, its independent child measurement refreshes the operand before the owner consumes its effective dimension. For a content-height Column, use ordinary reflow at the settled child widths, including its normal insets and gap. For a content-width Row, use ordinary Measure on the children’s preferred widths, including insets and gap. A fixed-height image contributes the width derived from its bound aspect, not the requested source. Its parent can wrap the sampled Row as an ordinary item without feeding that width back into the measurement. Keep each operand separate from the sampled dimension: a changed child fit invalidates it, but a height tick alone does not. For a wrapped allocation with independent endpoint widths, partition the endpoint by ordinary wrap minima. Refit a stale group at parent Measure, after every passive child has its ordinary measured width but before the Row consumes the owners’ widths. Use the passive slot’s ordinary line minimum for partition and its measured basis for division. Restore each symbolic goal weight on joint release. A wrapper’s outside width includes its padding; a single-line label changing ink at unchanged advance is not a new allocation. A child requiring the cross height may participate when its fixed-height host supplies that offer before Measure. A passive, fixed-height image charges the line its bound width and insets; replacing pixels without changing that width is a repaint, not a new allocation. Do not retain those line breaks as placement inputs: ordinary Flow chooses the lines again at the effective widths. Nesting does not create another group. An ordinary imposed slot still wins.

For mixed finite and looping widths, compute each destination partition with the foreign charges frozen at the same sample. A chip on the finite goal line need not be on the loop goal line. A new line or loop interval can change a target without restarting the owner. Keep only the potentially affected range on the loop track; do not install predicted breaks into Flow or give passive slots a clock.

Use the same context, text metrics, placement, paint and hit semantics as an ordinary edit at those values. In particular, layout scale is not a zoom of first-key ink. A child's need to rewrap or reshape is work to fund, not grounds to skip its parent's policy. Keep sampled metrics bounded by admitted readership and pin them with the scenes or editor advances that use them. A face-wide storage bound is not a request to measure an entire font: retain finite readers’ glyph IDs across sizes and query only the missing metrics at the sampled size. Open-ended editor predictions remain a distinct demand. [Ordinary-publication checks](../../plans/general-animation.md#evidence).

When a captured entrance releases to independent change fields, preserve exact authored scalars. A display transform of 0° does not identify which multiple of 360° supplied it. Select interaction ink over the effective pose without replacing fields owned by a clock. Check every variant against the mounted capture even if a sparse edit omits the entrance; keep pricing its transform until the occurrence is gone. A rejected release starts no successor clock and supplies no new inverse for local hits.

Treat live font size as a sampled metric, not a local scale. Only reopen a live branch for a metric-only sample if it contains readers; when a sparse edit adds the first reader, restore its inheritance path. For compound materials, share variable row offsets with the accepted block and price the sum of channel bounds. A solid first key is not a bound for a lifted gradient. Render and capture the active segment, never mutate declaration bytes or accumulate old payloads by timestamp.

### D32. Preserve explicit line breaks in standalone text

Follow [elm-ui’s `white-space: pre` rule](https://github.com/mdgriffith/elm-ui/blob/1.1.8/src/Internal/Style.elm#L1238-L1241) for standalone `text/1`. Unlike v0.5.1, which accepted a newline but painted one baseline, preserve spaces and start a new line at LF, CR or CRLF. Count CRLF once. A final terminator closes the current line: `"A\n"` occupies one line, `"A\n\n"` two. A narrow offer does not introduce soft breaks. Paragraph flow and input editing keep their own break rules.

Measure the widest line and sum the line heights. Restart spacing and overhang on each line and apply [D13](#d13-align-single-line-ink-inside-its-settled-text-box) independently inside **one** settled box. Clip and hit-test that box, not separate natural-width labels. Remeasure when a retained source moves between paragraph and standalone layout, even if its text did not change.

Keep one glyph command and at most one decoration command. Omitted separators pay for preceding lines’ decoration positions; the last extent travels with the command. No per-line reservation or new admission limit. [Native layout and retained readers](../../native/emerge_skia/src/tree/tests/text_align/preformatted.rs) · [Installed and detached frames](../../test/emerge_skia/preformatted_text_test.exs).

### D33. Keep block backgrounds independent of foreground media

Restore v0.5.1’s separate paints. `Background.image/2` covers the rounded border box behind inset shadows and content. It contributes no intrinsic size, child or listener. A foreground image, SVG or video uses the padded content box and its own fit. `Svg.color/1` affects only the foreground. This applies to every block owner, including Paragraph, TextColumn, both editors, Slider and floated blocks.

Reject a file background on an inline text span, including in an inactive interaction style. v0.5.1 accepted but ignored file backgrounds on text continuations. Do not silently drop the file or invent a tile origin across fragments. Inline color backgrounds are unchanged.

Identify opens, fitted readers and failures by occurrence **and** foreground/background role. Price both roles before admission, but coalesce visible decode targets by source. A background change never replaces foreground dimensions. Freeze both displayed sources on exit, not the live subscriptions. [Block styles and installed frames](../../test/emerge_skia/block_backgrounds_test.exs) · [Inline rejection](../../test/emerge_skia/image_backgrounds_test.exs) · [Fits and pinned frames](../../native/emerge_skia/src/tree/tests/images/backgrounds.rs) · [Exit replay](../../native/emerge_skia/src/tree/tests/motion/exit/backgrounds.rs).

### D34. Reject scrollbars on inline paragraph spans

An inline `el(attrs, text(...))` can occupy several line fragments. Their enclosing rectangle is a placement reference, not a viewport. v0.5.1 accepted scrollbar declarations here, but its paragraph renderer painted fragments without scrollbar chrome. Reject `scrollbar_x()` and `scrollbar_y()` on that span rather than silently ignoring them or creating a scrollport across unrelated words. A bounded paragraph, surrounding block or floated `el` can own a scrollport.

Check the final site on upload and patch, including when a kept `el` loses its float alignment. A refusal must leave the previous revision usable and its installed frame intact. [Cold admission](../../native/emerge_skia/src/tree/tests/scrolling.rs) · [Both axes, installed float and recovery](../../test/emerge_skia/paragraph_flow_test.exs).

### D35. Test each Nearby attachment edge independently

A scrolled row can lose its top edge while still showing its bottom. In that case hide `above`, not `below`. Apply the same rule to the local left and right edges, including after a turn. Require positive visible area of the host and a positive-length segment of the attachment edge common to all exposed windows. An edge flush with a wall still counts from inside; a single tangent point does not. `in_front` retains the area test, `behind_content` stays local, and a zero-size anchor still tests its origin.

Compose records which slots escape. Project caches the hidden subset on the host. A change to an unused edge must not rebuild a recording. Draw and hit submission consult the same mask before visiting a panel or its descendants, so hidden tooltips cannot block clicks. [Installed pixels and local clicks](../../test/emerge_skia/scrolling_test.exs) · [Wrapped inline tooltip](../../test/emerge_skia/nearby_layers_test.exs) · [Fractional scroll, rounded corners and pinned readers](../../native/emerge_skia/src/tree/tests/scrolling/anchors.rs).

### D36. Place inline blocks as single line items

v0.5.1 skipped non-floating paragraph children without a direct text source. Give them a real box instead. Text and `el(attrs, text(...))` still wrap between words. Other non-floats, including a nested `el`, keep their own layout and move intact to the next available line. As with floats, offer intrinsic width constrained by the paragraph, not a shrinking remainder. A box wider than a clear line can overflow. Left and right floats still exclude width across lines.

Use the tallest occupied item for each line, including insets and layout rotation. Test the full line height against float exclusions before aligning its items. Store each inline block in its ordinary paragraph site, not as a fabricated word. This needs no extra fragment reservation. Its aligned border box anchors all six Nearby slots; the panels never affect the line. Paint the block in declaration order among the spans, after float paint. The restrictions in D33 and D34 apply to text continuations, not to blocks with their own box.

[Installed and detached frames, floats and clicks](../../test/emerge_skia/inline_blocks_test.exs) · [Line height and stacked floats](../../native/emerge_skia/src/tree/tests/prose/boundaries.rs) · [Closed moves and pinned readers](../../native/emerge_skia/src/tree/tests/nearby/inline.rs).

### D37. Scroll wrapped editor rows and reveal the caret

Accept either or both scrollbars on `Input.multiline/2`. As in v0.5.1, the field has content dimensions separate from its frame. Use the actual visual row count and maximum wrapped advance against the padded inner box, not the unwrapped string width. X does not disable soft wrapping. The usual controller handles explicit positions, callbacks, wheel, touch and chrome. An axis without overflow has no bar and consumes no input.

Use the same offset for ink, selection, installed pointer picks and IME geometry. Do not follow a stationary caret on each scroll frame. Focus, edits, new selections and geometry changes can bring it back with minimal movement. A fresh app position takes precedence; an automatic reveal supersedes stale input without manufacturing callbacks. Keep the existing private vertical reveal when Y is not enabled. [Installed and detached editors](../../test/emerge_skia/multiline_scroll_test.exs) · [Five readers, both headrooms and stale receipts](../../native/emerge_skia/src/tree/tests/scrolling/multiline.rs).

Keep enabled scrollbars rejected on Image/SVG and `Input.text/2`. The release accepted the tags but gave these leaves no separate scroll range. A single-line editor already follows its caret. To pan an image, give it a larger box inside a smaller scrollable container. A rejected patch must not replace the displayed frame or advance the accepted revision.

### D38. Restrict foreground fit and change handlers to their owners

`image_fit/1` belongs to `image/2`, `svg/2` and `video/2`. A container with a file background still uses the fit in `Background.image/2`. `Event.on_change/1` belongs to `Input.text/2`, `Input.multiline/2` and `Input.slider/2`. A parent does not receive a child's changes by declaring its own handler.

v0.5.1 accepted these attributes on unrelated elements but did not use them there. Keep rejecting those declarations and name the supported owners instead of reporting a wire tag. [Detached renders, live uploads and patches](../../test/emerge_skia/attribute_owners_test.exs) cover both fit modes, all six supported owners and a valid retry against the unchanged revision.

### D39. Apply interaction tints only to SVG elements

Require `svg/2` for `Svg.color/1` in `mouse_over`, `focused` and `mouse_down`, just as for a base tint. Check solid and gradient tints when accepting the tree, even if the state is inactive. v0.5.1 accepted the style on other elements but only applied a tint to a vector foreground declared with `svg/2`. Loading an SVG through `image/2` or `Background.image/2` does not opt into tinting. A parent cannot tint a child by setting its own style.

[Interaction tint tests](../../test/emerge_skia/attribute_owners_test.exs) cover invalid uploads, detached renders, rejected edits and retries, plus live hover, focus and press priority on an SVG. [D48](#d48-require-an-svg-foreground-for-animated-tints) extends this rule to animation tables.

### D40. Compose layout and paint transforms

Allow both kinds of rotation and both kinds of scale on the same element, in either declaration order. Apply layout scale and reserve the layout-rotated footprint first. Add the paint angle and apply the paint scale about the local box center. Ink and inverse hits use the same result. Even if the angles cancel or the paint scale is zero, the slot and the following sibling do not move. Hover, focus and press replace only the paint components they declare, in normal priority order. Do not accumulate successive overrides.

v0.5.1 rejected these pairs in one base list. It accepted interaction overrides but `element_transform` preferred layout rotation over paint rotation, while scale applied at both stages. Use both stages consistently instead. Animation ownership checks remain separate: a tracked rotation or scale still cannot share its channel with the corresponding opposite transform.

Keep the signed layout angle with the style definition because unsigned layout extents cannot reconstruct it. Compile the final pose for each reachable state with the same rule used for the base pose. [Installed pixels and local clicks](../../test/emerge_skia/static_transforms_test.exs) · [Reverse wire order, five readers and both headrooms](../../native/emerge_skia/src/tree/tests/transforms.rs).

### D41. Allow signed layout gaps

Restore `spacing/1` and `spacing_xy/2` as signed lengths, following [elm-ui’s signed margins](https://github.com/mdgriffith/elm-ui/blob/1.1.8/src/Internal/Model.elm#L2743-L2807) and v0.5.1. A 20px child with a −30px gap advances by −10px. Do not clamp the step, sort by position, or reverse the paint order. Later siblings still paint on top and get the first matching click. Overlapping rows cannot use a lookup that requires disjoint rows.

Use the signed gap for intrinsic sums, remaining fill space and wrapping. Floor content demand at zero before adding insets. Active `space_evenly/0` still replaces the main gap after choosing breaks. In prose, keep distinct continuations even at equal Y, and account for floats when a later block or line moves backwards. Keep existing scale and animation bounds by checking magnitude. This does not relax validation of dimensions or insets, or add animation sites.

[Installed and detached layouts](../../test/emerge_skia/signed_spacing_test.exs) · [Overlapping scroll windows with five readers](../../native/emerge_skia/src/tree/tests/scrolling/window_lookup.rs).

### D42. Budget font resources, not declared sizes

Remove the separate 64-size declaration counter from live, detached and departing trees. Different authored sizes need not allocate any font metrics; the same size may need several faces or device scales. Keep finite device-size checks, the 64 MiB font table budget, the tighter styled budget and the 1,024-key style planning limits. A refusal still preserves the accepted tree. No change to memory quotas or wire format.

[Admission checks](../../native/emerge_skia/src/tree/tests/font_publication.rs) found zero resident strikes for 1,025 differently sized empty containers. An oversized interaction plan still failed atomically. [Replacing 64 text labels](../../native/emerge_skia/src/tree/tests/motion/exit/cohorts.rs) needed 128 resident strikes during the fades and at most 72 after cleanup (64 current plus up to eight warm), with five frames retained at both 0% and 80% headroom. Removing `text::Sizes` also removes its 1,024-byte inline array per copy on 64-bit targets. [Public cold renders and patches](../../test/emerge_skia/font_size_admission_test.exs).

### D43. Share one position per decorated multiline row

Keep the independent 65,535-byte value limit and worst-case wrap, navigation and editing guarantees for each `Input.multiline/2`. Store `(width, y)` once per nonempty decorated row, not three points. A command carries the common horizontal origin, scroll and alignment inputs. Only the first and last covered rows can have partial selection or IME edges. Replay uses the same horizontal offset as glyphs and pointer picks. Empty lines still have navigation rows. No new frame or document quota, wire change or shared typing allowance.

For the audit’s scrolling 80×48 form at 80% headroom, cold workspace credits for six fields fell from 650,217,916 B (refused) to 393,071,212 B. Eight fit at 511,990,584 B. These are admission credits, not RSS or guaranteed field counts. [Five readers, both headrooms and four-for-four replacement with fades](../../native/emerge_skia/src/tree/tests/motion/exit/cohorts.rs) · [Eight independent maximum inputs without heap growth through seal](../../native/emerge_skia/src/tree/tests/allocations.rs) · [Installed frames](../../test/emerge_skia/multiline_geometry_test.exs).

### D44. Resolve keyframe spacing in declaration order

`spacing/1` and `spacing_xy/2` write the same gap. In each keyframe list, the last non-nil declaration wins, as in ordinary attribute lists and `Animation.change/3`. `[spacing(10), spacing_xy(5, 8)]` means `{5, 8}`; reversing the list means `{10, 10}`. v0.5.1 silently preferred the split gap in either order. The initial retained reader instead saw two writes to one field and rejected the table. Reject an unordered keyframe map with both non-nil keys explicitly; use a list to express precedence.

Resolve each row before comparing attribute sets. When winners differ in form, expand scalar gaps to `{n, n}` so both axes interpolate on one track, including [signed gaps](#d41-allow-signed-layout-gaps). Keep uniform scalar or split tables unchanged. This normalization applies to regular, entrance and exit declarations; it does not enable new animation sites, allow missing keys or let a regular and a change policy share the field. The wire reader still rejects duplicate fields. [Builder, codec and ownership tests](../../test/emerge/animation_change_test.exs) · [Detached, installed and patched frames under both feature policies](../../test/emerge_skia/signed_spacing_test.exs).

### D45. Sample solid font color and metrics together

A regular typography table can combine `Font.size/1`, letter spacing, word spacing and solid `Font.color/1` on layout containers, text and editors. This restores the release’s size-and-color combination, including inherited text. Editors can also animate solid text color alone. The table keeps one clock and the same strike budget as a size-only table. An eligible hover, focus or pressed color masks only the ink. Releasing it reveals the current phase, not a restarted transition.

Detached rendering uses the first regular row. This does not extend font-size entrances, exits, change policies or gradient tables. [Five retained readers, interaction priority, a text edit and caret positions](../../native/emerge_skia/src/tree/tests/motion/sampled_layout.rs) · [Detached, mounted and patched frames under both feature policies](../../test/emerge_skia/sampled_styles_test.exs).

### D46. Seek only within certified installed hit windows

Keep hit storage bounded to the selected window, not the document. Above 32 packed members, reuse page separators to seek by vertical start only when the installed coordinates prove ordered, non-overlapping rows. Check the last candidate and its predecessor at a shared edge. On 64-bit targets a separate ordering proof permits seeking captured attachments. Always check the full attachment and generation. Short windows, overlap, uncertain rounding or invalidated ordering retain the reverse scan for the affected lookup. No new index or admission allowance.

Lookup must not change [installed routing](#d5-publish-input-with-the-successful-submission). A stationary pointer leaving a scrolled row uses the departing geometry. Drag capture does not suppress ordinary move or up events to the current target. [Callback traces](../../test/emerge_skia/installed_listeners_test.exs) · [Paired timings, pinned readers and storage bounds](../../plans/checkpoints/performance/windowed-hit-matching.md). The measured 15.63 MiB replacement floor does not establish a peak below 20 MiB.

### D47. Keep selected artwork subscribed beneath sampled paint

An animated solid background can hide a selected file without cancelling its open or losing the first frame. Resolve opens, refreshes and replacements against the interaction-selected declaration, not the temporary sample. When an entrance releases, show the current file, not a stale completion. On removal withdraw live subscriptions; an [exit](#d29-exit-is-a-visual-ownership-boundary-not-a-list-of-supported-widgets) retains only artwork visible in the installed frame. Hidden files cannot appear during replay.

This fixes a retained tree-actor crash, not a new animation feature or a relaxation of file-keyframe rules. [Regular and entrance frames](../../test/emerge_skia/animated_background_test.exs) · [Replacement, cancellation and exit replay](../../native/emerge_skia/src/tree/tests/motion/exit/backgrounds.rs).

### D48. Require an SVG foreground for animated tints

Apply [D39](#d39-apply-interaction-tints-only-to-svg-elements) to `animate`, `animate_enter`, `animate_exit` and `change`. In v0.5.1 a non-SVG owner could interpolate a tint but never painted it. Reject solid and gradient `Svg.color/1` on such owners at construction, before `:warn_and_skip` can discard the policy. Put the animation directly on `svg/2`. An `image/2` reading the same file, a file background and a parent containing an SVG do not qualify.

The native reader also checks the SVG flag for simple and compound tint tables. A valid owner does not make an otherwise unsupported animation playable. [Builder, projection, detached output and live rejection with retry](../../test/emerge_skia/attribute_owners_test.exs) · [Installed SVG animations](../../test/emerge_skia/regular_materials_test.exs).

### D49. Animate the painted box of media and controls

Restore the regular bounded paint table on `image/2`, `svg/2`, `video/2`, both editors and `Input.slider/2`. Translation, paint rotation and scale, opacity and solid background and font colors can share one clock. Paint the entire box, including its content and slider parts, without moving the layout slot. The installed inverse maps input to the control’s local coordinates. Text color can reach an inherited label but never tints the media itself. Keep [selected files](#d47-keep-selected-artwork-subscribed-beneath-sampled-paint) independent of the sampled background.

Use the existing transform bounds, color encoding, style selection and frame reservations. An eligible interaction color overrides just its own channel. This does not grant entrance, change or size policies. [Detached and installed media, live video and restored files](../../test/emerge_skia/block_paint_animation_test.exs) · [Five pinned frames, editor states, slider edits and inverse hits at both headrooms](../../native/emerge_skia/src/tree/tests/motion/transforms.rs).

### D50. Keep slider parameters separate from reflow timing

A width or height animation changes travel, not the slider’s range, value or step. The live reflow driver had overwritten the offsets for minimum and step with the cross-axis change timing and keyframe mask. Keep the two range offsets in the slider’s existing leaf storage and value and step in the two slots not used by reflow. Validate all four before publication, including on an attrs-only retry. No change to EMRG, per-element storage or accepted layout dependencies.

With range 10–30, step 4, value 18 and 80 px travel, the thumb starts at x=32, not x=48 as in the broken live frame. Right Arrow selects 22 and Home selects 10. [Live and detached controls](../../test/emerge_skia/slider_input_test.exs) · [Rejected step, reflow and input through five pinned readers](../../native/emerge_skia/src/tree/tests/motion/reflow.rs).

### D51. Apply interaction colors and opacity after sampling

Restore v0.5.1’s per-property priority on supported solid background, font and border colors and opacity: pressed beats focus, focus beats hover, and an active override beats the sampled value. A pressed background does not cancel a hovered opacity. Zero opacity hides paint, not input. This also applies during a captured entrance, on its release frame and over independent change fields. An override is not a second clock; regular and change animations still cannot own the same field.

Advance covered samples without dirtying unchanged ink. Leaving a state reveals the current phase even without another tick. A hidden change retargets from its last installed underlying value, not the override or a discarded frame. Only installation of the release starts the successors. Detached rendering still ignores entrances and uses regular row zero. This does not widen material, exit or shared-allocation admission. [Five retained readers and retargets at both headrooms](../../native/emerge_skia/src/tree/tests/motion/disjoint/priority.rs) · [Installed interaction sequence](../../test/emerge_skia/interaction_styles_test.exs) · [Projection checks](../../test/emerge_skia/unsupported_features_test.exs).

### D52. Capture paint entrances on media and controls

Restore bounded paint entrances on the same boxes as [D49](#d49-animate-the-painted-box-of-media-and-controls), including solid border color and [D51](#d51-apply-interaction-colors-and-opacity-after-sampling) selection. Capture only at mount. Editing the slider value or withdrawing the entrance does not replace that capture. On release, use the latest base or regular row zero. Only installing the release starts the regular clock. Detached rendering validates the entrance but never plays it.

Use the first existing offset slot for a regular handoff, leaving slider value and step intact. A single changed axis still reserves that slot for timing and keeps its capture in the second slot. Neither storage nor EMRG grows. No new dimension, change or material policies. [Six owners, withdrawal and inverse clicks](../../test/emerge_skia/block_paint_animation_test.exs) · [Five pinned editor and custom-slider poses, with delayed presentation](../../native/emerge_skia/src/tree/tests/motion/transforms.rs).

### D53. Resolve animated color names like static paint

Apply the [approved named-color policy](../../plans/partial-coverage.md#28-resolve-palette-only-color-names-t1050-d3) to supported animated gradients, shadows and SVG tints. Preserve established renderer names such as `:cyan`; `:transparent` means clear black and palette-only names such as `:sky` use shade 400. Reject unknown names, rather than v0.5.1’s opaque white fallback. Keep the atom on the wire and let the shared color reader resolve it. `:warn_and_skip` must not discard an otherwise supported table because of a second, incomplete name list.

A stop halfway from `:transparent` to `:sky` has straight RGBA `(0, 94, 128, 128)` before painting. No change to interpolation, row indexing, stop counts or shadow limits. [Pinned samples at both headrooms](../../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Both policies, detached output and atomic retry](../../test/emerge_skia/regular_materials_test.exs).

### D54. Start background exits from displayed ink

For a solid `Background.color/1` exit, use the last installed background in place of the first key. If the box had no background, start from clear black. This deliberately differs from v0.5.1, which could show the first authored color when no value was present. A clear box exiting from a nominal red key toward green must not flash red. Interpolate straight RGBA; keep later keys, easing and duration from the policy in force at removal.

Read the frozen root, including its selected interaction style or interrupted motion, not a newer declaration or a discarded frame. Use the existing exit ink slot and a flag in the policy offset. Check base, state and regular sources at admission. Recheck the installed source at removal because the policy can change before its base is displayed. A file or gradient is not an absent background. [D55](#d55-crossfade-the-displayed-file-into-the-exit-color) extends this rule to file sources. The ghost has no input and remains until terminal installation. [Pinned sources, changed policies, refusal and retry](../../native/emerge_skia/src/tree/tests/motion/exit/backgrounds.rs) · [Both policies, hover, shrink and clear starts](../../test/emerge_skia/live_exit_test.exs).

### D55. Crossfade the displayed file into the exit color

When a solid background exit interrupts a displayed file, blend the frozen picture with the first destination color. v0.5.1 held the file instead of interpolating the pair. Do not put an opaque destination behind the picture at time zero: transparent pixels and uncovered `:contain` margins would change immediately. At eased fraction `t`, use `(1 − t) × image + t × color` for premultiplied RGBA over the whole border box. Use ordinary endpoint paint at both ends and [D54](#d54-start-background-exits-from-displayed-ink) for later solid segments.

Isolate only this background, after the outer shadow and before the inset shadow, children and border. Apply the rounded clip and any whole-element opacity to the result. Keep the installed fit and picture, never a live ticket. [Five retained readers, tiled and fitted PNG/SVG, alpha and stale replies](../../native/emerge_skia/src/tree/tests/motion/exit/backgrounds.rs) · [Installed base and hover sources, border, child and input](../../test/emerge_skia/image_backgrounds_test.exs).

### D56. Preload one exit image behind a solid color

An exit may now name a file and solid colors in either order, including color → file → color. v0.5.1 rejected these mixed keyframes. Use [D55](#d55-crossfade-the-displayed-file-into-the-exit-color) in either direction and [D54](#d54-start-background-exits-from-displayed-ink) for the actual starting paint. All file keys must agree on source and fit, even when separated by colors. A file only in the first key needs no open. Regular and entrance tables do not gain mixed file keys.

A live destination uses the ordinary funded background subscription, separate from foreground artwork. A visible background file must agree with the destination. Keep the destination hidden behind a solid until needed; detached exports validate but do not load exit-only files. This is the exception to [D47](#d47-keep-selected-artwork-subscribed-beneath-sampled-paint): the installed receipt also retains an explicitly requested destination. A replacement preload cannot show the old file. The ghost uses the installed image state, including normal pending, loading or failed artwork, never a later open or refresh. If a changed destination has not reached the installed frame, reject removal atomically instead of substituting a different image.

[Hidden loads, changed destinations, stale completions and pinned samples](../../native/emerge_skia/src/tree/tests/motion/exit/backgrounds.rs) · [Both directions, validation and installed frames](../../test/emerge_skia/image_backgrounds_test.exs).

### D57. Crossfade exit gradients with different stop counts

Apply [D54](#d54-start-background-exits-from-displayed-ink) to gradient backgrounds. A three-stop hover gradient exiting toward a two-stop gradient must not hold its colors and jump at the end. v0.5.1 rejected unequal counts in authored keys and could jump when retargeting the first key to the displayed gradient. For each segment, compare the actual endpoints. Interpolate corresponding straight RGBA stops and angles for equal counts. A solid supplies every stop of its gradient peer and keeps the peer’s angle. For unequal counts, sample both gradients at their own angles in the current box and combine their premultiplied pixels with complementary eased weights.

Blend once before clipping, whole-element opacity and grayscale conversion. Keep ordinary endpoint paint, including the solid dither policy. At removal, bound and fund the private swatch from the frozen source and validated row sizes. A second removal enclosing an already departing child freezes its displayed blend. No new wire encoding or higher quota. Keep the 256-stop animation bound, the long-row stride proof, and the restrictions on file/gradient pairs and other clocks.

[Installed swatches, interrupted motion, nested removal and retained frames](../../native/emerge_skia/src/tree/tests/motion/exit/gradients.rs) · [Public hover and retry under both policies](../../test/emerge_skia/live_exit_test.exs).

### D58. Crossfade a file and a gradient on exit

Extend [D55](#d55-crossfade-the-displayed-file-into-the-exit-color) and [D56](#d56-preload-one-exit-image-behind-a-solid-color) to gradients in either direction. This supersedes the file/gradient restriction in [D57](#d57-crossfade-exit-gradients-with-different-stop-counts). v0.5.1 rejected mixed keys and could hold a displayed image instead of interpolating. A file can now appear between gradients or solid colors. All file keys still share one source and fit; this does not change regular or entrance tables.

Use the installed picture or gradient, not a hidden preload or the nominal first key. Keep the gradient at its own angle across the full border box, not just the fitted image. Weight its premultiplied pixels once against the frozen file, including transparent pixels and uncovered margins. Reuse the image command and the funded gradient swatch. Apply the common rounded mask, leave shadows, border and child paint independent, and never apply foreground SVG tint to the background.

[Both directions, retained readers, tiled PNG and fitted SVG](../../native/emerge_skia/src/tree/tests/motion/exit/gradients.rs) · [Installed frames, interrupted gradient and file identity](../../test/emerge_skia/image_backgrounds_test.exs).

### D59. Start border color exits from displayed ink

Apply [D54](#d54-start-background-exits-from-displayed-ink) and [D57](#d57-crossfade-exit-gradients-with-different-stop-counts) to `Border.color/1`. Start from the installed border color, including an interaction override or interrupted animation. When absent, start at transparent black instead of showing the nominal first color as v0.5.1 could. Preserve the displayed per-edge widths, style, corners and content inset. A color alone cannot create a border. A width without a color already reserves space, so its border can fade in without shifting content.

Border and background can share timing but never a paint sample. Pair matching stops and angles, lift solids or crossfade unequal ramps independently before applying each mask. Keep separate private swatch identities even when their byte bounds are equal. Fund both at removal, recheck the installed sources, and freeze both when an enclosing removal interrupts the exit. No new wire field or quota change.

[Installed colors, paired gradients, nested exits and admission](../../native/emerge_skia/src/tree/tests/motion/exit/gradients.rs) · [Public hover, inset and retry](../../test/emerge_skia/live_exit_test.exs).

### D60. Start font color exits from displayed text ink

`Font.color/1` exits use the last displayed local or inherited color or gradient. Text with neither starts at its ordinary opaque black, **not** the transparent default for absent box paint. v0.5.1 could show the nominal first key when the owner had no local color. If a red parent turns white while its label exits toward blue, the label starts red. Descendants with their own font color keep it.

Use [D57](#d57-crossfade-exit-gradients-with-different-stop-counts) for font gradients, evaluated in each text run’s usual bounds. Font, background and border can share timing but sample independently. Retain the inherited solid or the gradient owner’s immutable declaration, selected span and sampled phase in the installed reader. A newer policy may request font color even when the displayed policy did not. Freeze only the needed ink on removal, not a parent subtree or live clock. Validate the installed source against the 256-stop bound before accepting removal. An enclosing removal freezes an already departing child’s displayed blend.

On x86-64, the funded [pose receipt](../../native/emerge_skia/src/tree/motion/exit.rs) payload grows from 40 to 72 bytes per registered exit or fill handoff per reader. The shared exit-ink mask fits existing padding. `Attrs` (608 bytes), `Track` (984 bytes) and the motion `Pose` (40 bytes) did not grow. No larger quotas or new EMRG version.

[Inherited ink, discarded samples, independent overrides and nested removal](../../native/emerge_skia/src/tree/tests/motion/exit/fonts.rs) · [Mounted hover, detached validation and retry](../../test/emerge_skia/live_exit_test.exs).

### D61. Start SVG tint exits from displayed artwork

`Svg.color/1` exits start from the last displayed tint, including an interaction style or interrupted gradient. Without a tint, v0.5.1 could show the nominal first tint on removal. Instead, crossfade the original colors into the first destination. Transparent tint is a real tint, not the absence of one. Require `svg/2` on both the policy and the installed foreground, even if an `image/2` uses the same file.

Apply the tint once to the composited picture, not to individual paths. Use the eased share as coverage of the source-in operation: interpolate between the original premultiplied pixel and the tint multiplied by the picture’s alpha. This preserves holes and translucent overlaps. Both shares remain protected SVG ink for grayscale output. Use [D57](#d57-crossfade-exit-gradients-with-different-stop-counts) between tints, with gradients spanning the content box. Freeze a sampled solid as a solid, not the two identical stops used for regular playback. Otherwise a transition to three stops would crossfade instead of interpolating each stop. Background and border paint are independent.

Fund a fourth swatch and two private coverage bytes for an untinted start. The installed visual already freezes sampled paint, so the pose need not also copy background and font samples. On x86-64 the pose shrank from 40 to 36 bytes; the aligned installed receipt stayed 72 bytes, `Attrs` 608, declaration block 680 and track 984. No quota or wire change.

[Installed artwork, nested cuts, retained readers and bounds](../../native/emerge_skia/src/tree/tests/motion/exit/tints.rs) · [Mounted hover and independent backgrounds](../../test/emerge_skia/svg_pictures_test.exs) · [Owner checks and malformed stops](../../test/emerge_skia/attribute_owners_test.exs).

### D62. Preserve signed turns and zoom on paint exits

`Transform.rotate/1` and `Transform.scale/1` exits start from the last displayed paint transform, including hover, focus, press and interrupted motion. Use 0° and 1 when absent. v0.5.1 could instead jump to the authored first key. Keep the signed angle, not just its orientation: 360° to 720° makes one full turn, and 360° to 0° reverses it. Apply both transforms around the center of the current box. Only an independently animated layout dimension can change its slot. A departing subtree never takes input.

Read the starting angle and zoom from the frozen visual, not a previous tick or an unshown replacement. Reduce angles only for drawing and hit geometry. Check [D40](#d40-compose-layout-and-paint-transforms) against both the declared and installed owners: a paint exit cannot take its matching layout channel. As with paint entrances, exit scale keys are bounded to magnitude 65,536. Fund a transform plane before accepting removal even when the displayed declaration had none. An enclosing removal freezes the departing child’s sampled transform.

On x86-64 the paint pose grows from 8 to 12 bytes. The exact signed angle and ownership flags fit existing padding in `Attrs` (608 bytes). Declaration blocks (680), motion tracks (984) and installed exit receipts (72) stay the same size. No new EMRG version or quota increase.

[Full turns, selections, pinned frames, nested removal and retry](../../native/emerge_skia/src/tree/tests/motion/exit/transforms.rs) · [Live and detached transformed gradients under both policies](../../test/emerge_skia/live_exit_test.exs).

### D63. Pair outer and inner shadows separately on exit

Start from the displayed stack, including interaction styles and interrupted motion, or no shadows if absent. Pair outer shadows and glows in declaration order. Pair inset shadows independently. Interpolate offset, blur, spread and color for each match, using [D57](#d57-crossfade-exit-gradients-with-different-stop-counts) for gradients. Keep unmatched geometry and ink fixed and fade only that shadow. An outer shadow changing to an inner shadow therefore fades out as the inner one fades in. Shadows do not move siblings, create hits or change the box’s opacity.

v0.5.1 required equal authored counts and zipped the installed and target lists, losing unmatched shadows on interruption. Allow differing counts and gradient stops on exit only. Validate each stack against its existing one-byte count and each exit gradient against the 256-stop limit. Preserve layer order around the box background. Fund both endpoints before accepting removal. Recheck blur, offset and spread bounds at the frozen root’s scale, since an unshown replacement can supply the destination at a different scale. A private sample can contain 510 records when two 255-shadow stacks have no matches. Stream both lists once per paint phase without allocating a pairing table.

Retained-only repair: an enclosing cut could remove a child’s exit track before invalidation read it. Keep the prior branch for that comparison, while painting the child frozen at its installed sample, not the most recently prepared tick. On x86-64 the exit pose grows from 36 to 40 bytes. Installed receipts (72), mounts (408), declaration blocks (680) and tracks (984) are unchanged. No quota or EMRG change.

[Installed stacks, full counts, nested cuts and retry](../../native/emerge_skia/src/tree/tests/motion/exit/shadows.rs) · [Live and detached stacks](../../test/emerge_skia/live_exit_test.exs) · [Compatibility and codec](../../test/emerge/gradient_test.exs).

### D64. Interpolate each displayed corner on exit

Start from the installed top-left, top-right, bottom-right and bottom-left radii, including interaction styles or an interrupted regular animation. Missing rounding means square corners. Replace only the nominal first key. A uniform value sets all four corners. Interpolate each corner independently and apply ordinary rounding and clipping to the sampled box. Backgrounds, borders, shadows and clipped media follow that shape. Changing the radii does not supply border width, alter insets, move siblings or restore input.

v0.5.1 required matching authored variants and could hold the source when its installed variant differed. Allow `Border.rounded/1` and `Border.rounded_each/4` together on exit only. Elixir expands uniform keys in mixed tables, keeping uniform-only tables compact. The native reader also accepts either existing encoding, subject to the common nonterminal stride above 32 rows. Validate all radii as finite, nonnegative sizes and recheck device bounds at removal. Price one material for a previously square box, shared with any exit ink. Read the frozen declaration for the first segment rather than copying four values into each receipt. No new EMRG version, storage fields or quota increase.

[Installed masks, interruptions, pinned frames and retry](../../native/emerge_skia/src/tree/tests/motion/exit/radii.rs) · [Media clips](../../test/emerge_skia/image_backgrounds_test.exs) · [Hover, glow and border](../../test/emerge_skia/live_exit_test.exs) · [Variant and codec checks](../../test/emerge/animation_change_test.exs).

### D65. Add exiting border widths to displayed padding

Start from the displayed top, right, bottom and left widths, including selected styles or interrupted motion. Missing widths start at zero. Pair each edge independently, allowing `Border.width/1` and `Border.width_each/4` in one exit. As for [D64](#d64-interpolate-each-displayed-corner-on-exit), v0.5.1 required matching authored variants and could hold a mismatched installed source. Keep uniform-only tables compact. Other helpers retain their variant restrictions.

Add each width to the displayed padding on that side. Fixed dimensions retain their outer size; content-sized dimensions follow ordinary layout, including sibling placement and input coordinates. The departing box takes no input. Preserve the border pattern. Width reserves space without a color, and [color alone](#d59-start-border-color-exits-from-displayed-ink) still cannot supply width. An explicit width exit can share a clock with color, rounding, paint and eligible size keys. Clip media to the sampled geometry while keeping its background on the outer box.

Keep the padding source independently of the combined inset. Subtracting a width of 10²⁰ from the rounded sum can lose several pixels of padding. Retain the declaration offset for static padding. Freeze a regular padding sample as four values in the funded private block (33 bytes), using the installed phase, not a discarded tick. Check the largest width against installed padding and scale before removal. Reuse the material slot for all outline paint. The offsets and flags fit beside the border style: on x86-64 `Decor` remains 112 bytes, `Attrs` 608, declaration blocks 680, motion tracks 984 and installed receipts 72. The interaction state descriptor shrinks from 72 to 64 bytes. No quota or EMRG change.

[Installed insets, precision, nested removal and retry](../../native/emerge_skia/src/tree/tests/motion/exit/widths.rs) · [Mounted and detached layout](../../test/emerge_skia/live_exit_test.exs) · [Media and background](../../test/emerge_skia/image_backgrounds_test.exs) · [Mixed variants](../../test/emerge/animation_change_test.exs).

### D66. Animate displayed padding independently on exit

Start from the last displayed padding on each side, or zero when absent. Use the installed sample even if a later tick was discarded or a newer declaration supplies the exit destinations. Mix `padding/1`, `padding_xy/2` and `padding_each/4` on exit. Expand mixed keys to top, right, bottom and left before encoding. Uniform-only tables stay compact. This differs from v0.5.1, which required matching variants and could hold a mismatched source instead of interpolating it. Other helpers keep their existing restrictions.

A padding exit alone preserves the displayed border. When both animate, interpolate each independently and add the two once per edge, regardless of key order. Fixed dimensions retain their outer size. Content-sized dimensions and sibling positions follow ordinary layout. A departing bitmap keeps its original clip at removal and uses its own inset as padding grows. The ghost never takes input.

Reuse [D65’s installed padding](#d65-add-exiting-border-widths-to-displayed-padding). For a single animated channel, check the largest operand against the other channel, including selected or sampled borders, and recheck the actual installed peer and scale before removal. For two channels on the same clock, bound the sum on each side at each key rather than adding unrelated maxima. The existing outline metadata covers both cases without growing retained records or changing quotas or EMRG.

[Installed frames, interruptions and bounds](../../native/emerge_skia/src/tree/tests/motion/exit/widths.rs) · [Live layout and retry](../../test/emerge_skia/live_exit_test.exs) · [Bitmap clips](../../test/emerge_skia/image_backgrounds_test.exs) · [Key normalization](../../test/emerge/animation_change_test.exs).

### D67. Interpolate installed signed gaps on exit

Apply [D41](#d41-allow-signed-layout-gaps) and [D44](#d44-resolve-keyframe-spacing-in-declaration-order) to removal. `spacing(n)` means `spacing_xy(n, n)`. Replace the nominal first key with the installed pair, including interrupted motion, or zero when absent. Interpolate the two axes separately. Unlike v0.5.1, which retargeted scalar, X and Y fields separately, changing spelling cannot bypass the displayed source.

Use the same gaps as ordinary layout, not the measured distances between children. Signed gaps can make children overlap or advance backwards without changing paint order. Content-sized boxes move their live siblings and their hit targets. Wrapped layouts use the sampled gaps when choosing breaks; active `space_evenly/0` still distributes the room on each line. Spacing adds no new gaps where the layout consumes none. An enclosing removal freezes the displayed arrangement and the ghost takes no input.

Validate both magnitudes and recheck device range at the installed scale. Keep one slot for both spellings and reject duplicate wire fields. Elixir normalizes a mixed table before the long-row stride check. One byte now identifies the frozen geometry channels: padding, spacing, radius, border width, paint turn and paint scale. Only the last two need a transform plane. No extra retained fields, quotas or EMRG changes.

[Installed frames, nested removal, bounds and retry](../../native/emerge_skia/src/tree/tests/motion/exit/spacing.rs) · [Even distribution and wrapping](../../test/emerge_skia/signed_spacing_test.exs) · [Long tables and patch retry](../../test/emerge_skia/live_exit_test.exs).

### D68. Start typography exits from displayed metrics

On layout containers, text and text editors, animate size, letter spacing and word spacing independently or together, including alongside [font color](#d60-start-font-color-exits-from-displayed-text-ink). Keep sizes nonnegative and both spacings signed. Unlike v0.5.1, a missing local value never leaves the nominal first key as the starting value. Use the displayed local or inherited metric, including interaction styles and interrupted samples. A newer policy supplies the destinations, not the starting appearance.

Freeze the three metrics at the departing root. Explicit descendant values still override each field independently. Inherited declarations are already in device pixels: convert once at the installed root. Without a declaration, spacing is zero and size defaults to 16 **at each text site**. For example, text scaled by ½ and 2 starts at 8 and 32. Halfway to a size of 24 declared on their unscaled parent, the sizes are 16 and 28, not both 20. Carry the remaining default separately from the declared contribution, even when an enclosing removal freezes that sample. Remeasure and wrap normally. Live sibling hits follow layout; frozen editors keep their displayed selection but have no input routes.

Fund sampled strikes during removal only when size animates. A spacing-only exit needs no extra strikes. Check every row, signed pen bounds and the installed scale before accepting the cut. The sparse installed receipt grows from 72 to 88 bytes per registered exit or fill handoff per reader on x86-64. `Inputs` (24 B), `Attrs` (608 B), `Mount` (408 B) and `Track` (984 B) stay the same size. No new quotas or EMRG format.

Retained-only: on display resize, check the private pose’s destination bound as well as its frozen declaration. A previously undisplayed policy could otherwise bypass the range check. [Installed samples, scales, reader budgets and retry](../../native/emerge_skia/src/tree/tests/motion/exit/typography.rs) · [Both feature policies](../../test/emerge_skia/live_exit_test.exs).

### D69. Exit from the displayed local layout scale

Use the installed **local** multiplier, including an interrupted regular sample. If absent, use 1, not the nominal first key as in v0.5.1. Check the source and all keys against the existing inclusive animated range 1/65,536 to 65,536. Do not mix the layout scale track with a paint scale declaration or clock, including one on the installed source. [Static composition](#d40-compose-layout-and-paint-transforms) is unchanged.

Compose each sample with parent and display scale once. Recompute ordinary layout, wrapping and sibling hit positions without restoring input on the departing branch. A 24px child exiting from 1.5 to 2 occupies 42px halfway through a linear exit at display scale 1. Local metrics follow scale. Inherited size and gaps declared above the cut keep their displayed basis unless animated themselves. Preserve the original factor for these fields, even on an enclosing removal: dividing by the sampled factor is inaccurate when nested composition hits its minimum. Undeclared size still defaults to 16 at the text site.

Keep the destination bound dormant until removal. Before accepting a cut, check the full frozen subtree at its maximum reachable scale and reserve sampled text readers, including for a previously unscaled root. Recheck on display changes. Narrowing the two-way paired-axis index keeps `Attrs` at 608 B, `Track` at 984 B and each installed receipt at 88 B on x86-64. No quota or EMRG change. [Installed scales, nested cuts and rejection](../../native/emerge_skia/src/tree/tests/motion/exit/layout_scale.rs) · [Editor selections and strike budgets](../../native/emerge_skia/src/tree/tests/motion/exit/typography.rs) · [Both feature policies](../../test/emerge_skia/live_exit_test.exs).

### D70. Rotate the installed local box on exit

Start `Emerge.UI.rotate/1` exits at the displayed signed layout angle, including interrupted regular samples. Without one, start at 0°, not the nominal first key as v0.5.1 could. Preserve complete revolutions: 450° to 0° passes through 225° halfway, not 45°. Reduce and snap angles only for geometry. Keep the paint angle separate so a selected interaction can stay frozen without changing the layout turn. Reject a competing `Transform.rotate/1` declaration or clock on the policy or installed source.

Require fixed pixel width and height on both declarations. Keep the installed **local** dimensions, not the occupied rectangle: a 20×10 box at 90° still has a 20×10 interior. Apply [layout scale](#d69-exit-from-the-displayed-local-layout-scale) before projecting each sample. Recompute wrapping and sibling placement and hits, without restoring input on the departing subtree. [D71](#d71-resize-the-local-box-before-rotating-it-on-exit) extends this to simultaneous pixel width or height keys. [D72](#d72-remeasure-content-height-before-projecting-an-exit) adds content height at a pixel width. [D73](#d73-repack-content-width-at-the-exiting-height) adds the reverse combination.

Fund the transform plane even when the installed angle is zero. Check the installed diagonal at the maximum reachable scale on removal and display changes. On x86-64, keeping both signed angles takes the paint pose from 12 to 20 B. Packing transform ownership and the inherited metric flags keeps `Attrs` at 608 B, declaration blocks at 680 B, tracks at 984 B and installed receipts at 88 B. No EMRG or quota change. [Installed angles, reflow, pinned frames and rejection](../../native/emerge_skia/src/tree/tests/motion/exit/layout_turn.rs) · [Both feature policies](../../test/emerge_skia/live_exit_test.exs).

### D71. Resize the local box before rotating it on exit

On a layout container with literal pixel width and height, interpolate either or both dimensions alongside layout rotation and optional layout scale. Start each channel at its displayed local value. A size-only exit holds the displayed angle, including an interrupted regular turn. A newer policy supplies destinations, never a replacement starting box. Apply layout scale once, lay out the contents at the sampled local size and use the rotated bounds for wrapping, sibling positions and live hits.

For example, halfway from 20×10 at 0° to 40×10 at 90°, the local box is 30×10 at 45°. Its footprint is approximately 28.3×28.3. Reusing that footprint as the next local box would rotate it twice. **Retained-only repair:** even a fade interrupting a regular resize and turn did this. Keep the frozen local operands when the exit does not animate dimensions.

For this pixel-box case, require literal axes on both the policy and the installed element. Check each animated local dimension against 0–65,536 px, not the projected axes. Bound the scaled diagonal using that envelope for changing sides and actual installed lengths for unchanged sides. Keep ordinary allocation capture for unrotated exits. No new retained fields, quotas or EMRG changes. [Installed samples, wrapping, hits and admission](../../native/emerge_skia/src/tree/tests/motion/exit/layout_turn.rs) · [Regular turn handoff](../../test/emerge_skia/layout_card_test.exs) · [Live and detached](../../test/emerge_skia/live_exit_test.exs).

### D72. Remeasure content height before projecting an exit

Allow layout rotation with a literal pixel width and `height(content())` or omitted height. The width can change on an eligible container. A width-only exit can also keep an installed turn. Preserve the installed height policy, not the height measured at removal or a newer undisplayed declaration. At each sample lay out the contents at the current local width, then project the resulting height and width. A line break can change the occupied bounds abruptly. Do not smooth that change by interpolating the height. A height key still requires a pixel height on both declarations. This does not animate `content()` itself or grant a fill share.

Even an upright start can later need the wrapped height to divide a Row. Prepare that dependency at removal and measure it before sharing the remaining width, including with a leading fill sibling. Use ordinary layout and sibling hit geometry; no previous-frame guess, feedback loop or new retained storage. A natural height is a device-space layout result, not a second authored pixel length to scale. Keep the existing per-operand bounds and the fixed-box diagonal check. [Reflow, installed widths, display changes, enclosing cuts and retry](../../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/content.rs) · [Live and detached under both policies](../../test/emerge_skia/live_exit_test.exs).

### D73. Repack content width at the exiting height

Allow layout rotation with pixel height and `width(content())` or omitted width that does not request fill. A container can animate height and layout scale in the same exit. Preserve the displayed width policy and start from the displayed local height, even if a newer declaration specifies a fixed width. A height-only exit keeps the installed turn. A width key still requires literal pixel width on both declarations.

Measure the width at each local height before projecting the box and distributing sibling space. Three 12×10 cells without gaps need 12 px of width at height 32, 24 at height 22 and 36 at height 12. At −90° that last box occupies 12×36 before scaling. Do not interpolate those widths, freeze the initial packing or use the rotated footprint as a local dimension. Live sibling hits follow ordinary placement; the departing subtree has none.

A Column or TextColumn with omitted width and a direct child requesting fill takes the available width. This slice required explicit `width(content())` there. [D78](#d78-leave-unkeyed-dimensions-to-ordinary-layout-on-exit) removes that restriction. [D74](#d74-rotate-an-exit-sized-entirely-by-content) adds two content axes. Keep fill and symbolic size keys separate. Reuse the two sizing bits for the eligible pixel axes, with no new retained storage, quotas or EMRG change. [Packing, interrupted height, retained frames and retry](../../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/content.rs) · [Mounted and detached](../../test/emerge_skia/live_exit_test.exs) · [Automatic fill and optional projection](../../test/emerge_skia/layout_card_test.exs).

### D74. Rotate an exit sized entirely by content

Allow both width and height to follow content when a layout rotation exit has no size keys. Preserve the installed sizing rules, including omitted dimensions that do not request fill. Do not copy the previously measured box or replace it with newer undisplayed dimensions. Remeasure at each sample using ordinary layout, including any changes to padding, signed gaps, typography and layout scale. Rotate the measured box once. A 30×10 badge with 4 px of padding on all sides measures 38×18 and occupies 18×38 at 90°. Sibling positions and hits follow the occupied bounds; the departing badge cannot receive input.

Check the policy and installed source separately. Keep the pixel requirement on **keyed** dimensions and exclude fill (including D73 automatic fill), min/max expressions and circular dependencies from this content case. An eligibility bit distinguishes two natural axes from an unsupported pair without growing retained storage. No new layout pass, quota or EMRG change. [Badge, scaled typography, inline turns, pinned scenes and retry](../../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/natural.rs) · [Paragraph sibling allocation](../../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/content.rs) · [Both feature policies](../../test/emerge_skia/live_exit_test.exs).

### D75. Fill the independent cross axis before rotating an exit

Allow `height(fill())` with a literal pixel width on an ordinary Row child, and `width(fill())` with a literal pixel height on an ordinary Column child. Keep the fill out of the keys. A container can animate the pixel axis and layout scale alongside rotation. A size-only exit keeps the installed angle and fill. Use the **current inner offer**, after the parent's insets, not the measured or projected rectangle at removal. A 20 px wide child filling a 40 px high Row at 90° occupies 40×20. At 2× local scale it occupies 40×40, not 80×40: the parent already supplied the height in device pixels.

A fixed dimension or the viewport can supply the offer. A matching fill can pass it through an El or a linear cross axis, not through a main-axis split or a Nearby edge. Check the policy, the installed source and the projected parent path on subsequent edits. An unshown change cannot turn a divided share into an independent offer. [D76](#d76-measure-content-against-the-filled-cross-axis-on-exit) adds content paired with fill. [D77](#d77-use-ordinary-layout-for-weighted-cross-axis-fill-on-exit) adds weighted cross-axis fill. Keep main-axis fill outside this case. Prepare the Row's height dependency even when the first angle is upright. The offer and source checks fit in existing padding: on x86-64 `Inputs` remains 24 B, `Mount` 408 B and `Installed` 88 B. No EMRG or quota change.

**Retained-only repair:** an equal parent patch could suppress a concurrent exit tick because the frozen declaration and the exit policy are separate blocks. Preserve the previous sample for invalidation even across that publication. This also applies to fixed boxes. [Ordinary geometry, updated offers, pinned readers and same-tick patches](../../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/cross.rs) · [Row frames](../../test/emerge_skia/live_exit_test.exs) · [Column edits and retry](../../test/emerge_skia/layout_card_test.exs).

### D76. Measure content against the filled cross axis on exit

Allow a rotating exit to combine `width(fill())` and content height in a Column, or content width and `height(fill())` in a Row. D75's independent offer must still hold. Leave both dimensions out of the keyframes. A content axis may be omitted unless omission requests automatic fill. Preserve the installed sizing rules, not a newer undisplayed box. At every sample, wrap or pack at the current inner offer, then rotate the measured box before allocating space to siblings. A paragraph that wraps to 120×36 occupies 36×120 at 90°. A narrower Column or changing typography may change the line count during the exit.

Neither dimension supplies a pixel key. Check this on both declarations, including when a later policy has two pixel axes. Keep main-axis shares, automatic fill, bounded expressions and circular offers separate. Store which axis needs a parent offer independently of the literal pixel mask. `Transforms` uses one more byte of existing padding; on x86-64 `Attrs` remains 608 B, `Block` 680 B and `Track` 984 B. No additional pass, quota or EMRG change. [Paragraph edits and hits](../../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/cross.rs) · [Wrapped columns, installed sizing, display changes and retry](../../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/content.rs) · [Mounted and detached frames](../../test/emerge_skia/live_exit_test.exs).

### D77. Use ordinary layout for weighted cross-axis fill on exit

**Animation supplies effective attributes; ordinary layout supplies geometry.** Use the same rules and implementation as an ordinary edit, not a second animated layout that merely agrees on examples. Reserve any exception for a demonstrated edge case and document why the ordinary path cannot handle it. Installed-frame capture, timing and admission checks are not alternative sizing rules. See the [animation contract](../../plans/general-animation.md).

Accept a positive finite `fill(n)` wherever D75–D76 allow independent cross-axis `fill()`, including when passing that offer through a wrapper. A Row with 40 px of inner height gives `height(fill(0.5))` and `height(fill(2))` the same 40 px. The weight only participates in a main-axis split. Keep the actual installed weight even if a newer declaration requests another one. Do not normalize the declaration, multiply the offer, or reconstruct a local dimension from rotated bounds.

Use the [ordinary height dependency](../../native/emerge_skia/src/tree/shapes.rs) when preparing an initially upright exit for later angles. The ordinary layout passes still resolve the current offer and project the measured box. This slice did not admit animated weights, main-axis shares or bounded expressions for rotation exits. [D78](#d78-leave-unkeyed-dimensions-to-ordinary-layout-on-exit) adds the unkeyed cases. No extra storage, quota or EMRG change. [Weight retention, offers and sibling hits](../../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/cross.rs) · [Packing](../../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/content.rs) · [Both policies](../../test/emerge_skia/live_exit_test.exs) · [Parent patches](../../test/emerge_skia/layout_card_test.exs).

### D78. Leave unkeyed dimensions to ordinary layout on exit

Supersede D73–D77's restrictions on dimensions **absent from the rotation exit keyframes**. Preserve the installed sizing rules, including omitted axes, automatic fill, main-axis shares, fill on both axes and nested min/max expressions. Resolve them in ordinary layout with the current parent and siblings. Keep the installed formula bytes, not offsets into a newer policy. Only a dimension that the exit changes needs literal pixel operands on the policy and the installed element. This does not add symbolic size keyframes.

A definite Row advances by a fill's allocated local width. If `min(content(), fill(2))` receives 34 px and the local height is 8 px, the next child still starts 34 px later at 90°, not 8. A Column spends the assigned height but places the next child below the rotated box. The departing subtree cannot intercept clicks on a peer even where their ink overlaps.

Remove the exit-only offer tracking and duplicate Elixir sizing checks. At removal, prepare ordinary dependencies for angles that mix axes even if the installed angle is upright. Reject a circular dependency before publishing the edit, including on later parent changes. For example, a Column's width cannot depend on packing at a remaining height that itself depends on that width. Giving the Column a pixel width breaks the cycle and allows retry. No previous-frame guesses, extra pass, quota or EMRG change. [Ordinary allocations, local hit coordinates, formulas and cycle retry](../../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/natural.rs) · [Automatic fill and width keys](../../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/content.rs) · [Installed versus current rules](../../native/emerge_skia/src/tree/tests/motion/exit/layout_turn/cross.rs) · [Mounted and detached frames](../../test/emerge_skia/live_exit_test.exs) · [Both feature policies](../../test/emerge_skia/layout_card_test.exs).

### D79. Keep the reflow axis when exporting the first key

When a Row changes to content size on one axis, its sole child can animate between pixels and fill on the other. Detached export used the first pixel key but forgot which axis the child drove, so the parent failed validation. Preserve that fact through the same fixed-cell and parent-offer checks as live admission. Ordinary layout renders the first key, not the fill endpoint. For example, a width loop starting at 12 px in a 40 px Row wraps at 12 px when exporting the Row's content height.

A snapshot is not a running clock. It does not need a parent change to render on its own. Recheck the relationship after sparse edits and retain the previous tree on rejection. No new layout path, EMRG field or quota. This repairs a retained-only regression. [First live frame, detached frame, ordinary references and edits](../../native/emerge_skia/src/tree/tests/motion/reflow.rs) · [RGBA and PNG exports with and without a parent change](../../test/emerge_skia/live_feedback_group_test.exs).

### D80. Use the imposed Slider width for rail layout

A Slider still rejects `width(...)` on the root of `:track` or `:filled_track`. A width supplied by a supported regular animation is a sample, not that declaration. Allow bounded pixel width with height, translation and other supported solid paint on an El, including compatible interaction colors. A Row can animate its pixel width. Keep ordinary owner, style and range checks. This does not give the thumb an imposed width or add symbolic policies.

Measure the sampled width as intrinsic demand. A content-sized Slider can therefore grow. Once the Slider has a size, ordinary Flow gives the track the remaining travel after the thumb and gives the filled track the current fraction of that travel. In a 120 px Slider with a 20 px thumb at 25%, these widths are 100 and 25 px, regardless of either width sample. Height and paint translation still apply and local clicks follow the displayed rail.

The static Row path was treating the imposed width as indefinite because the root omitted its own width. With two fill children this produced two empty cells instead of 50 px each. As in v0.5.1, the imposed width is definite for distribution and placement, including even spacing and sparse weight or gap edits. Do not write it back into intrinsic demand or the declaration. No separate animation layout, EMRG or quota change. [Static and sampled rails, intrinsic demand, five readers and local hits](../../native/emerge_skia/src/tree/tests/slider/rails.rs) · [Both policies and detached output](../../test/emerge_skia/slider_geometry_test.exs).

### D81. Change a fill share and a pixel dimension together

Restore the documented `Animation.change([width(fill()), height(px(60))], 300, :ease_out)` on an El in a qualified Row. A Column supplies the equivalent height share. Use the existing fixed or viewport-root main-axis offer. Resolve plain and weighted fill through the ordinary sibling split, including gaps and pixel goals of changing peers. Interpolate the resulting allocation, never the weight. The other dimension has its own pixel goal. Ordinary layout consumes both samples together.

Mount and detached export show the targets immediately. Keep each field’s installed source, timing and completion independent. A resize updates the share destination without starting a new interval. Retarget from the installed frame, not a discarded candidate. A plain attribute releases just its axis. Adding a policy back needs an unchanged literal source. Hover, focus and press may override ink without changing either clock.

Keep this pair separate from a regular table, entrance or exit on the owner. It does not qualify two fill or content goals. Without the matching allocation site, refuse the group or skip the whole policy under optional projection, retaining the targets. No new EMRG, allocator or quota. This restores release behavior rather than adding an API. [Ordinary frames, sparse edits and retained readers](../../native/emerge_skia/src/tree/tests/motion/sidebar/mixed_share.rs) · [Both policies, exports and interaction](../../test/emerge_skia/live_length_change_test.exs).

### D82. Sample material ink with paint transforms and opacity

Restore regular translation, rotation, scale and opacity in the same keyframes as compatible background, border and font gradients, shadow stacks or SVG tint. Keep tint on an actual SVG foreground. Sample the whole row at one phase, regardless of field order. A paint transform moves the drawn subtree and its local hit coordinates without changing sibling allocation. An opacity override masks only that sample; hover, focus and press do not pause the clock.

Account for the intermediate material bytes, inherited font ink, transform and opacity group together, even if the first key is fully opaque. Keep the existing compiled row index for variable lengths and validate every scalar before publication. This does not change material limits, overlapping material color overrides, file tables or other clocks. No new layout, EMRG or quota. [Ordinary frames, pinned readers and a 65-key table](../../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Both policies, detached output and local clicks](../../test/emerge_skia/regular_materials_test.exs).

### D83. Bind a constant file once for regular paint

When every regular background key names the same file and fit, bind it to the ordinary background site of a painted box. No pulse is needed for the file alone. Let translation, rotation, scale, opacity and solid border or font colors sample normally. A solid interaction background may temporarily hide the file. Releasing it restores the artwork without replacing a foreground image or SVG. The usual transform conflicts and inline restrictions still apply.

An eligible container can also have a size exit. Freeze the installed artwork and paint transform at removal, not a later prepared pose. Resize the departing box through ordinary layout and keep it out of hit testing. This does not allow changing the file, fit or background kind within a regular table. No new image site, EMRG or quota. [Frozen samples, sparse cuts and sibling input](../../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Both policies, detached export and interaction states](../../test/emerge_skia/animated_background_test.exs).

### D84. Keep bitmap tile periods independent of decode size

A 10×6 background at half paint scale repeats every 5×3 device pixels, whether a cold request decodes 5×3 pixels or a warm request reuses all 10×6. The smaller decode previously repeated twice as often. Map the actual bitmap back to the intrinsic tile before applying the ordinary paint transform. Anchor at the border-box origin and leave the non-repeating axis transparent after one tile. Filtering can differ between resolutions; geometry cannot.

This is a retained rendering repair, not an animation policy change. Direct draws and scroll recordings use the same binding rule. Contain and cover still use bitmap-space crops. No extra decode, shader per tile, change to SVG limits or increase in the measured 64-byte x86-64 recording draft. [Cold fits, warm reuse and pinned scenes](../../native/emerge_skia/src/tree/tests/images/backgrounds.rs) · [All three repeat modes and local clicks](../../test/emerge_skia/image_backgrounds_test.exs).

### D85. Index long regular material tables regardless of color encoding

Adding a 33rd key must not restrict the color encodings in a regular gradient, SVG tint or shadow stack. Use the same rules as for shorter tables: allow named, RGB and RGBA colors, lift a solid across its partner’s gradient stops and preserve a solid-only SVG tint. Check the entire table for gradients, including when the first row is solid. Detached output still paints the first key and validates the last.

When nonterminal rows differ in size, fund the existing shared directory of row offsets and sample the two adjacent rows. Fixed-stride tables need no directory. Keep matching gradient counts, the 256-stop limit and the eight-slot mixed shadow bound. Larger uniform solid shadow stacks retain their existing path. This restores regular materials only; scalar, allocation and exit tables have separate checks. [Late segments, retained readers and invalid edits](../../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Both policies and ordinary references](../../test/emerge_skia/regular_materials_test.exs).

### D86. Index long regular solid paint rows

Alternating `:red` and `:blue` must work in regular keyframes even though the names differ in length. Keep named, RGB and RGBA colors on the same scalar clock as compatible fields. Long tables with different nonterminal row sizes use the existing funded directory. Retain the current direct lookup for fixed strides and bounded walks for short scalar tables. The directory is shared by the declaration, including when a separate size change runs alongside paint. No new layout, EMRG or quota.

Compare equivalent scalar declarations in one pass over framed rows and then compare timing. Reordering the fields of a later row previously restarted even a 32-key animation because the comparison treated all bytes after the first variable row as timing. Keep installed phase and hit coordinates across that edit. Validate every color before accepting even a detached export. This does not change captured entrances, exits or symbolic allocation. [Boundary cases and late edits](../../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Allocation-free paired ticks](../../native/emerge_skia/src/tree/tests/motion/disjoint.rs) · [Both policies and hover](../../test/emerge_skia/regular_materials_test.exs).

### D87. Validate every regular shadow slot with one rule

The ninth shadow can use the same named, RGB, RGBA or gradient color as the first, alone or with compatible fields such as border width. Use the existing one-byte stack count (at most 255). Keep the same stack length across regular rows and matching gradient counts per slot. A solid lifts to the gradient in its own slot. Only exits can change stack length.

This supersedes D85’s eight-slot mixed limit. Track one 16-bit stop count per possible slot during admission, not per mount or frame. Charge the largest endpoint and reachable intermediate encoding, including gradients in different slots on different rows. Pure RGB stacks still need no extra alpha byte per slot. No new quota or wire change. [Last-slot validation and five pinned frames](../../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Named, uniform and mixed stacks with both policies](../../test/emerge_skia/regular_materials_test.exs).

### D88. Allow independent interaction ink with standalone materials

A background gradient may animate while hover changes the border, for example. Apply the same disjoint-color test to standalone and compound regular materials. Account for the material’s own color even when it has no scalar fields. Solid background, border and font overrides on other properties and bounded interaction opacity do not pause gradients, shadow stacks or SVG tint. Preserve the current phase when the state changes, including release without a tick.

Keep the existing restriction on overriding a material color in the table itself. This does not add state support to a separate change clock paired with a material. In optional mode, dropping such a change policy keeps the regular table, target value, states and listener. [Five retained readers and conflict checks](../../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Hover, focus, press and click](../../test/emerge_skia/regular_materials_test.exs) · [Projection](../../test/emerge_skia/unsupported_features_test.exs).

### D89. Let solid interaction colors cover sampled gradients

Apply [D51](#d51-apply-interaction-colors-and-opacity-after-sampling) to the same background, border or font channel as a regular gradient, superseding D88’s disjoint-color restriction. As in v0.5.1, the selected solid color replaces the whole brush. It does not tint the stops. Pressed wins over focused, focused over hovered, per property. Other channels and layout keep sampling normally.

A fully covered gradient advances without repainting just for its hidden sample. Clearing the state exposes the current phase even at the same timestamp. If removal interrupts the override, the installed solid, not a later uninstalled gradient, supplies the exit source. This does not admit gradient or file interaction overrides, competing clocks or other owners. [Independent channel masks](../../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Installed exit source](../../native/emerge_skia/src/tree/tests/motion/exit/gradients.rs) · [Both policies and all three states](../../test/emerge_skia/regular_materials_test.exs).

### D90. Sample literal pixel sizes with regular El materials

An El can change width or height on the same regular clock as background, border or font gradients and shadow stacks. Validate the literal pixel operands and their maximum device demand exactly as for scalar rows. Sample size before ordinary layout: the paragraph wraps at the current width, fill peers receive the remaining room, and paint and input use those same frames. Detached output uses the first row.

Treat the sampled axes as size animation for scroll anchoring, removal and change-clock admission. A table containing a width or height is not an independent paint clock, even when its first key matches the authored size. This does not admit symbolic size keys, other size owners, entrances or a second animation policy. [Five ordinary comparisons, retained readers and invalid edits](../../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Both policies, detached output and sibling clicks](../../test/emerge_skia/regular_materials_test.exs).

### D91. Keep sampled font metrics with regular materials

A regular font gradient can run alone or with font size and signed letter and word spacing wherever ordinary typography is supported, including editors. Compatible material rows on layout containers can also carry these metrics. State colors cover the brush, not the metrics: descendants still wrap and editor carets follow the current strike. Detached rendering uses the first row and checks the rest. Do not extend the detached font-only entrance exception to mixed materials.

The material declaration must retain sampled font-size demand **in addition to** its brush and opacity costs. Decoding the new combinations without that demand left inherited text and caret positions at their initial size. Use the same sampled-strike planning, signed spacing checks, scale bounds and ordinary text layout as scalar typography. No separate animation measurement or new strike quota. On x86-64 the extra flag grows `MotionEffect` from 3 to 4 bytes, using existing padding in `Attrs` (608 bytes); `Block` and `Track` stay at 680 and 984 bytes. [Inherited reflow and caret picks](../../native/emerge_skia/src/tree/tests/motion/sampled_layout.rs) · [Shadow, size and opacity](../../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Editor rendering and replacement under both policies](../../test/emerge_skia/sampled_styles_test.exs).

### D92. Combine regular typography and solid box paint

Restore a single regular clock for font size, signed letter and word spacing, solid colors, paint translation, rotation, scale and opacity on layout containers and text editors. Preserve each owner’s existing paint transform limits. Sample metrics before ordinary layout; paint transforms then move the resulting ink and hit targets, not the space assigned to siblings. A selected color or opacity masks just that property. Detached rendering uses row zero.

Reserve both sampled strikes and the opacity group even if the first row is fully opaque. Keep the table separate from paint-only successors, paired changes and the detached font-only entrance exception. This does not admit a second clock or add file, dimension or layout-transform keys to scalar font-size rows. [Ordinary reflow, independent masks, installed picks and invalid edits](../../native/emerge_skia/src/tree/tests/motion/sampled_layout.rs) · [Both policies and editor pixels](../../test/emerge_skia/sampled_styles_test.exs).

### D93. Allow single regular materials on painted boxes

A background or border gradient, font gradient or shadow stack can animate alone on a layout container, image, SVG, video, text editor or Slider. No dummy second field is needed. Use the ordinary box, border widths, artwork and inherited text sites. A font gradient can color a label but does not tint media; `Svg.color/1` still requires an SVG foreground. Bare Text retains font ink, not box decoration. This restores regular single-field combinations, not more layout keys or lifecycle policies.

Preserve the Slider’s numeric step even when a solid first key grows into a gradient. Admission alone in a prototype overwrote its step offset with the intermediate material charge, including zero on detached export. Store that charge in the free entrance slot, as for grouped changes. Only a paired El size change needs that slot for timing and keeps the charge in slot two instead. No extra storage or quota. [All layout owners, five readers, Slider rounding and sparse edits](../../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Both policies, media and controls](../../test/emerge_skia/block_paint_animation_test.exs).

### D94. Sample material paint with control transforms

Regular gradients and shadows can share the control’s paint clock with each other, solid colors, translation, rotation, scale and opacity. Extend this combination to video, both editors and Slider. Apply bounded paint transforms after ordinary layout; keep Slider travel and step independent of the brush. Pressed, focused and hovered colors replace only their own channels. Editors can also sample font metrics in these rows, using the same strike and reflow rules as [D91](#d91-keep-sampled-font-metrics-with-regular-materials).

Preserve existing container and image combinations. No extra size, padding, spacing, border geometry, entrance or change policies on controls. Mixed font metrics require a typography owner, and tint still requires an SVG foreground. [Five retained readers, transformed listeners, state masks and Slider edits](../../native/emerge_skia/src/tree/tests/motion/transforms.rs) · [Both policies and image clicks](../../test/emerge_skia/block_paint_animation_test.exs) · [Editor reflow](../../test/emerge_skia/sampled_styles_test.exs).

### D95. Keep interaction ink during padding changes

Restore solid background, font and border color and bounded opacity overrides during a padding change on an unbordered El, Row or Column, including a scroll port. The override does not own the insets or their clock. A border color alone still adds no border. Use ordinary layout at the sampled insets, including the scroll clip and local input coordinates. Retarget all four sides from the installed presentation, not a discarded frame. Detached rendering uses the target.

This does not allow an interaction transform, a border width, a layout transform or another animation on the padding owner. [State changes, rejected edits and five retained frames](../../native/emerge_skia/src/tree/tests/motion/sidebar/insets.rs) · [Both policies and clicks inside the changed box](../../test/emerge_skia/interaction_styles_test.exs).

### D96. Keep interaction ink during linear cross-axis changes

A fill-height Column changing pixel width and a fill-width Row changing pixel height accept the same solid background, font and border colors and opacity as an ordinary pixel change on El. Use the existing pixel change clock and ordinary sibling allocation. Hover, focus and press do not restart the clock or change the sibling’s share. A retarget starts from the installed size, not the most recent prepared frame.

This does not extend the policy to animated fill weights, measured targets, interaction transforms, scroll ports or a second animation on the same owner. [Sibling geometry and local hits](../../native/emerge_skia/src/tree/tests/motion/sidebar/insets.rs) · [Detached and live state changes](../../test/emerge_skia/interaction_styles_test.exs).

### D97. Change paint transforms and opacity on painted boxes

Restore standalone changes of X/Y translation, rotation, scale and opacity on layout containers, media, editors and Slider. Use the same exact targets, independent installed clocks and per-property interaction overrides as on El. First mount and detached export show the targets immediately. Ordinary layout still places the untransformed box and its siblings. Paint and local picks use the sampled pose. This does not add size changes, scroll ports, layout rotation or another lifecycle or regular policy on these owners.

Read the exact signed turn from the authored pose. Keep unrounded alpha and zoom offsets in slots zero and three, leaving the Slider value and step in one and two. El changes use slot one for an entrance and slot two for paired material growth (including grouped changes, updating D93). No new storage or wire fields. [Five retained frames, slider rounding and editor input](../../native/emerge_skia/src/tree/tests/motion/transforms.rs) · [Paired material funding](../../native/emerge_skia/src/tree/tests/motion/disjoint.rs) · [Public owners and clicks](../../test/emerge_skia/block_paint_animation_test.exs).

### D98. Keep interaction ink on paired material and change clocks

A regular El animation of one background, border or font gradient or one shadow stack can keep its independent literal pixel or scalar paint changes under solid hover, focus and press colors and opacity. This supersedes D88’s restriction on selected states for these pairs. Mask the selected channels, not the clocks. Clearing the state exposes the current gradient immediately; retarget a changed field from its last installed underlying sample even while it is covered.

Use the existing two-clock qualification, not the stricter captured entrance rule. Keep conflicting fields, shared allocation, exits and compound material rows outside this pairing. A scroll port that cannot take a size change still keeps its target, regular ink and states under optional projection. [Installed retarget and release at the same timestamp](../../native/emerge_skia/src/tree/tests/motion/disjoint/priority.rs) · [Both policies](../../test/emerge_skia/regular_materials_test.exs) · [Negative control](../../test/emerge_skia/unsupported_features_test.exs).

### D99. Pair compound paint with independent changes

Extend D98 to regular El keyframes combining gradients, shadows, solid colors, paint transforms and opacity. The regular table may not read layout operands or own a changed field, even when interaction ink hides it. Keep literal pixel and scalar changes on their own installed clocks. A regular size, font metric, inset, gap or border geometry is not independent paint. Do not extend entrance handoffs or symbolic allocation.

Preserve both the inherited font brush and the potential opacity group when pairing. A fully opaque first key still needs to fund later opacity. On x86-64 `PaintDemand` is now 2 bytes; `MotionEffect` remains 4 bytes, `Attrs` 608, `Block` 680 and `Track` 984. [Independent deadlines, state changes and funding](../../native/emerge_skia/src/tree/tests/motion/disjoint/priority.rs) · [Local clicks and both policies](../../test/emerge_skia/regular_materials_test.exs) · [Metric exclusion](../../test/emerge_skia/unsupported_features_test.exs).

### D100. Pair independent scalar paint clocks on painted boxes

Extend D97’s paint changes on layout containers, media, editors and Slider to coexist with a regular table of solid colors, paint transforms and opacity on other fields. Use the existing regular phase and installed change receipts. A Slider value patch updates the thumb, not either paint clock. Detached output shows the first regular key and authored change targets. Interaction styles still mask only the selected paint channels.

Do not infer permission for dimensions, typography, scroll ports, extra lifecycle policies or overlapping fields. D99’s paired material growth still uses a slot reserved for the Slider step; retain that pairing on El only. [Control picks and numeric parameters](../../native/emerge_skia/src/tree/tests/motion/transforms.rs) · [Both policies](../../test/emerge_skia/block_paint_animation_test.exs) · [Scroll port exclusion](../../test/emerge_skia/unsupported_features_test.exs).

### D101. Pair gradients and shadows with paint changes on painted boxes

Extend D100 to regular gradients, shadows and SVG tint, alone or with other paint fields. A tint still requires an SVG foreground. Sample the regular table on its own clock and change other paint properties from installed values. Keep the existing restrictions on dimensions, typography, scroll ports, interaction styles and overlapping ownership.

This supersedes D93, D97 and D100’s storage restrictions. Group each shape’s wire references in one payload: text and counts, image source, video target and hint, or all four Slider parameters. Regular material growth always uses animation slot two, never the Slider step. On x86-64 the payload occupies the same 20 bytes as the previous separate fields; `Attrs` remains 608 bytes, `Block` 680 and `Track` 984. [Sparse Slider edits, retained input and state priority](../../native/emerge_skia/src/tree/tests/motion/transforms.rs) · [Both policies and detached output](../../test/emerge_skia/block_paint_animation_test.exs).

### D102. Keep a constant file background beside an independent change

A regular paint table with the same file and fit in every row can accompany disjoint paint changes or eligible El pixel changes. Bind the file at the ordinary background site, independently of any foreground. Interaction colors may hide it temporarily. Sample any other regular fields at their original phase, including when a patch starts a change. Detached rendering combines the first regular key and the authored change target.

When the repeated file is the only regular field, fold it into ordinary paint as in D83. Retain the change policy and its installed timing, not a second idle clock. Continue to reject different sources, fits or background kinds. [Five retained frames, local hits and malformed edits](../../native/emerge_skia/src/tree/tests/motion/materials.rs) · [Both policies and hover release](../../test/emerge_skia/animated_background_test.exs).

### D103. Keep typography running during independent paint changes

A regular table of font size and signed letter or word spacing, with compatible paint, can run alongside changes to other paint properties on layout containers and editors. Sample the metrics before ordinary layout. Use the resulting text, caret and sibling geometry for painting and input. Interaction colors may cover the brush, not the reflow. This extends D91 and D92 without authorizing changed dimensions, an entrance or competing fields.

Keep material growth, inherited font brush, opacity group and sampled font size as independent flags. A third boolean in the paired material variant grew `Attrs`, `Block` and `Track` by eight bytes each on x86-64. The flags preserve their 608, 680 and 984 byte sizes respectively, with a 2-byte `PaintDemand` and 4-byte `MotionEffect`. [Installed translation, five retained frames and editor picks](../../native/emerge_skia/src/tree/tests/motion/sampled_layout.rs) · [Both policies](../../test/emerge_skia/sampled_styles_test.exs) · [Width qualification, extended by D104](../../test/emerge_skia/unsupported_features_test.exs).

### D104. Reflow regular typography during El pixel changes

Extend D103 to literal pixel width and height changes on El, including grouped changes. An independently sampled font size, letter spacing or word spacing can affect wrapping and natural height but cannot determine the authored pixel goal. Feed both samples to ordinary layout together. Use that layout for siblings and input, including fractional text boundaries. Keep solid interaction masks independent of the clocks.

A running typography animation may acquire a pixel change policy at its unchanged literal source. Reject simultaneous attachment and retargeting. Once attached, retarget from installed geometry even if a newer frame was prepared. Do not extend this proof to content, symbolic allocation or competing dimension clocks. [Dropped frame, sparse attachment and state priority](../../native/emerge_skia/src/tree/tests/motion/disjoint/priority.rs) · [Sibling input](../../test/emerge_skia/sampled_styles_test.exs) · [Both policies and content rejection](../../test/emerge_skia/unsupported_features_test.exs).
