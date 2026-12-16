# Showcase Interaction workspace admission

## Implemented result

The [separate reservation plan][plan] reduced the same upload from
**534.44 to 443.65 MiB** at default 80% headroom. It now has 68.35 MiB
spare under the original 512 MiB limit. These are admission credits, not
process memory or GPU residency.

| Revision   | Change                              | MiB at 80% |
| ---------- | ----------------------------------- | ---------: |
| `6a1a2cdb` | Original, refused                   |     534.44 |
| `58365a48` | Paragraph hits and drawing          |     490.27 |
| `dc8edb94` | Also share multiline row geometry   |     443.65 |

The final base costs 194.30 MiB and recordings 249.35 MiB. At 0% the
same upload now costs 244.20 MiB. All 3,112 words still have layout room;
these spans need no listener or wrapper decoration slots. The editor
limit, navigation tables and simultaneous maximum edits are unchanged.

Run the [reader probe][probe] with the captured `ROWS_WIRE` below and
`workspace_4k_readers --ignored --nocapture`. The new 0% and 80% scenes
matched on all pixels and all 129,600 grid queries (4,909 hits), including
local coordinates. Both packed 1,100 commands, 6,216 IDs and 24 hit items.
Three headless raster Layout → Interaction → Layout click cycles also
passed with the [tab probe][tabs] at 800 × 600. See the [4K rerun][frames]
for changed-frame delivery, not click latency or physical presentation.

## Original investigation

**Investigation at `6a1a2cdb`, not a renderer change.** The unmodified
Interaction tab needs 534.44 MiB of workspace credits at 80% headroom.
A first-frame experiment reduced this to **505.87 MiB** by omitting only
paragraph hit and hit-mask reservations for spans without listeners. It
kept the 512 MiB limit, all drawing capacity and the editor limits. The
experiment does not establish safety across updates.

## What the 292 MiB buys

This is the [4K run][frames] without its moving marker. The renderer
admits the tree before drawing. These are **credits**, not measured RSS,
VRAM, current glyph counts or frame times. At zero spare headroom:

| Workspace component                             |    MiB |
| ----------------------------------------------- | -----: |
| General base: glyph capacity                    |  22.36 |
| General base: paragraph words                   |  24.31 |
| General base: other                             |  40.28 |
| Editor banks, selection points and other extras |  32.38 |
| Recording: command pages                        |  47.65 |
| Recording: glyph ID and position pages          |  42.67 |
| Recording: drawing headers and order nodes      |  23.65 |
| Recording: hits, shared clips and versions      |  44.73 |
| Recording: compiler, materials and other        |  14.02 |
| Total                                           | 292.05 |

The 3,436 elements include 14 scroll ports and 305 paragraphs. This mixed
page does not qualify for the [bounded row window][window]. The [writer]
therefore funds full flat buffers and [retained recordings][recording].
The latter include seven generations of command and glyph pages (five
readers plus two), with additional capacity for fragmented sequences.
These are not seven copies of the framebuffer.

The first sealed scene reported 1,100 commands, 6,216 glyph IDs and 24 hit
items. At 0%, it issued 728 of 68,943 command leaves, 438 of 55,356 glyph
ID leaves and 438 of 84,028 point leaves. The remaining leaf payload in
those three banks alone was 61.23 MiB. This is not a safe amount to cut:
future edits, scrolling and pinned readers can use different pages.

## Controlled changes to the same full upload

| Diagnostic input                                | 0% MiB | 80% MiB |
| ----------------------------------------------- | -----: | ------: |
| Unmodified                                      | 292.05 |  534.44 |
| All five editor values empty                    | 292.05 |  534.44 |
| Two multiline fields changed to single-line     | 211.11 |  380.41 |
| All five editors replaced by empty elements     | 207.19 |  372.84 |
| Paragraphs changed to rows, editors unchanged   | 223.86 |  411.67 |

Each control starts from the original, not the previous row. All keep
3,436 elements. These are diagnostic substitutions, not equivalent UIs or
additive savings. The row control also changes wrapping and input demand.

**Editors.** The two multiline values contain only 136 and 109 bytes. Each
can grow to 65,535 bytes without a new upload. The writer reserves 131,070
glyphs for them, plus 131,070 positions for row decorations. The page has
146,547 glyph slots and 277,617 point slots before headroom. There are also
six sets of [editor navigation data][pens] per field. Single-line editors
already stream long values past 256 inline glyphs. Extending that approach
to multiline would require preserving wrapping, picking, selection, IME
and the exact geometry of older installed frames. Emptying the values
does not change any of these guarantees.

**Paragraphs.** The [word count][words] is 3,112. The general formula
reserves five draw commands, two candidate hits and two hit masks per word
in addition to the non-prose terms. This covers wrapping and both an `El`
and its `Text` listening on every continuation. But [inline packing][ink]
returns before adding any hit or hit mask when neither has actions. Here
all 49 direct text sources and 1,187 wrapped sources were passive, as were
their wrappers. Parent listeners are separate and must still work.

## First-frame experiment and next step

In a disposable Rust test, pass zero instead of the full word count to
[hit demand][hit] and omit `2 * words` from the hit-mask capacity in
`Capacity::provision`. Keep the actual word count for layout, drawing,
draw masks and the base word charge. Reduce real reserves, not just the
quota check. Verify the passive assumption on the installed tree.

With default 80% headroom, the test admitted **530,447,088 bytes**, down
from 560,403,624. That leaves only 6.13 MiB spare. Against the original
0% run, all 3840 × 2160 raster pixels matched. On an 8-pixel grid, all
129,600 listener queries agreed on absence or target ID and local position;
4,909 matched a listener. This checks one native mount, not the live
transition into the tab, asset completion or subsequent input.

**Recommended first fix:** count eligible inline hit contributions during
staging, separately from layout words. Use the same bound for the flat
buffers, local compiler, frozen hits, masks and admission. Preserve full
pricing whenever eligibility is uncertain. Handle wrapper-only changes,
closed subtree moves, listeners becoming active, behind content, exit
retention and old readers. Test two listeners on every wrapped line,
adding and removing actions without changing text, sparse edits, scroll,
failed handoff and allocation gates before changing production behavior.
Do not set the count from first-frame visibility or from the tab name.

## Measurement notes

Used the same local demo build as [Showcase 4K][frames], scale 1. Captured
`Emerge.Engine.Serialization.encode_tree(assigned)` after the unmodified
Interaction upload in `SHOWCASE_MODE=mount` at 0%. EMRG v11, 121,664 bytes:

    753f5f82e62ef8ef5c878d948102e67c8271f9b7b9296c484bee5838c7363a34

Used the [writer] `profile_base_workspace_wire` diagnostic with
`ROWS_BASE_PRICE=1` and `ROWS_WIRE` pointing at the captured upload.
For the breakdown, used temporary probes of `DrawRoom::credits` and
`recording::charge`, `apply_at` with height 2160, then install, refresh,
seal and `profile_recording_banks`. A 1 GiB **test-only** allowance let
refused controls finish for inspection. The first-frame comparison used
the default limit for both trees. No demo or production source changes.

[plan]: ../../retained-workspace-demand.md
[probe]: ../../../native/emerge_skia/src/tree/tests/prose/reservations.rs
[tabs]: ../../../bench/showcase_tabs.exs
[frames]: showcase-4k.md
[writer]: ../../../native/emerge_skia/src/tree/wire/publisher.rs
[words]: ../../../native/emerge_skia/src/tree/wire/batch/layout_sites.rs
[window]: ../../../native/emerge_skia/src/tree/paint/draw_demand.rs
[recording]:
  ../../../native/emerge_skia/src/tree/paint/recording/admission.rs
[pens]: ../../../native/emerge_skia/src/tree/paint/editor_line.rs
[hit]: ../../../native/emerge_skia/src/tree/paint/hit_demand.rs
[ink]: ../../../native/emerge_skia/src/tree/paint/inline.rs
