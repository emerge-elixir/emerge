# Nearby semantics

Nearby is authored as an attribute but retained as an ownership edge. [EMRG v11](emrg-format.md) stores an ordinary child list followed by ordered `(slot, id)` mounts. A slot is not an ID: two panels can use the same slot, and a globally keyed panel of the same kind can move between hosts, slots and ordinary children. Removing it from an accepted declaration ends that attachment.

## Slot geometry

The anchor is the host's **local border box**, not its padded content box or its transformed device bounds. Use the panel's own alignment. Mounts don't contribute to the host's intrinsic size, shares, line breaks, floats or ordinary arity.

| Slot | Width offer | Height offer | Origin |
| --- | --- | --- | --- |
| `behind_content`, `in_front` | Host width | Host height | Align on both axes |
| `above`, `below` | Host width | Natural | Align on X; panel bottom at host top, or panel top at host bottom |
| `on_left`, `on_right` | Natural | Host height | Align on Y; panel right at host left, or panel left at host right |

An offer is not a compulsory size. A fixed panel can overflow. For a host at `(10,20)` sized `80×40`, a centered `20×10` panel in `below` starts at `(40,60)`, regardless of host padding.

A non-floating paragraph child other than Text or El → Text is an [inline block](retained-decisions.md#d36-place-inline-blocks-as-single-line-items). Its placed border box anchors all six slots. It moves to the next available line as a unit, without charging the line for its mounts. A left or right float keeps its own box and excludes width across lines.

In `paragraph(attrs, [el([Nearby.below(menu)], text(phrase))])`, the `el` is one anchor even when the phrase wraps. A fill-width menu uses the left, bottom and width of the box enclosing **all aligned continuations**. The wrapper's own background and click regions still follow the individual lines; uncovered gaps aren't wrapper hits. Bare `text/1` has no attribute list. A raw mount on the inline Text instead of its El owner is not supported.

The [scheduler](../../plans/nearby-layout-scheduling.md) finishes Place for the host's rank before starting layout for its mounts. An Image sized from its allocated height and a content-width `wrapped_column` therefore offer their placed width. A side panel whose local height determines its turned width reads the host's actual height, including shared document flow. A mount does not reopen host layout or require a second paragraph solve.

## Paint and hits

`behind_content` stays local, after the host backdrop and before its glyphs, image or ordinary children. The other five slots escape. Menus on sibling hosts share a layer; the later host wins on overlap. A tooltip of either menu is above both menus, and a scrim mounted on their common ancestor is above the tooltip. On one host, later authored escapes win regardless of slot. Plain wrappers do not establish layers.

Escapes retain the host transform and viewport, not ordinary ancestor clips. `clip_nearby/0` explicitly keeps that host's inner clip, including rounded corners, in its own coordinate space. It clips escaped images and outer shadows too. Translucent contributions sharing an opacity ancestor within a layer composite as a group. Zero opacity alone does not remove an input target.

Draw and hit packing follow the same [band order](../../native/emerge_skia/src/tree/paint/bands.rs). A listenerless escape root blocks older targets within its clipped shape; an eligible child listener is above it. Reverse hit testing returns coordinates in the installed listener's local space. A rejected declaration or failed frame handoff doesn't replace installed pixels or hits. This establishes click behavior, not focus order or editor state.

**Scrollports:** a panel mounted on a scrolling row moves with the row. A panel mounted on the scrollport itself stays in place as the content scrolls. Neither increases the scroll range. Test each **attachment**, not its menu. The host must have positive area in the exposed window. `above`, `below`, `on_left` and `on_right` additionally require a nonzero visible segment of the corresponding local border edge. A flush edge counts; touching only at a corner does not. `in_front` uses the box alone. A zero-size attachment uses its origin as a point. Once the attachment is out, submit neither that panel nor its descendants, including shadows and listenerless blockers. Other slots on the same host are independent. An admitted submenu can be entirely outside the original port; a new scrollport inside the panel tests its own rows. `clip_nearby()` on the port clips both moving and stationary panels to its inner edge. An ordinary outer shadow (not an escape) is clipped on the enabled scroll axes. See the [knob and navigation bar regression](../../test/emerge_skia/scrolling_test.exs) and [scroll clipping comparison and qualification](../../plans/scroll-paint-visibility.md).

[Layer decision](retained-decisions.md#d26-stack-nearby-by-layer-then-by-declaration-order) · [native geometry, scopes and admission tests](../../native/emerge_skia/src/tree/tests/nearby.rs) · [headless regression](../../test/emerge_skia/nearby_layers_test.exs).
