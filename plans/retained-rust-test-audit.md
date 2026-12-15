# Retained renderer: deleted Rust test audit

**Priorities 1 and 2 complete.** The [follow-ups](#follow-ups-since-the-audit) cover all 16 priority-one and 18 priority-two gaps. [GPU elapsed timing](gpu-timers.md) covers T0132, the last of the 35 gaps. The first [five high-risk passes](high-risk-partials.md) added witnesses for 47 previously partial cases; the [risk list](#partial-coverage-with-high-regression-risk) is not an all-clear for the remaining partial cases.

This is a test inventory, not a proposal to bring back the old renderer. [Retained decisions](../guides/internals/retained-decisions.md) define the replacement contracts. [API parity](api-parity.md) tracks feature work. The guide compares `aef5e42f`; this audit uses the next `main` commit, `18078280c270906390fa91f5fdf8f328a730ba52`, against retained `3cfc54b1987f939c7790b32d1812bafc39329827`.

## Follow-ups since the audit

The inventory and totals below remain the baseline at `3cfc54b`. Track replacements here so later tests are not mistaken for evidence available at that revision.

| Old IDs | New retained coverage |
| --- | --- |
| T1054 (gap), T0247–T0248 and T0321 (partial) | [Pending image display](images-and-svg.md#pending-image-display): full transparent [PNG](../test/emerge_skia/raster_images_test.exs) and [SVG](../test/emerge_skia/svg_pictures_test.exs) snapshots. [Scheduled and queued opens](../native/emerge_skia/src/tree/tests/images/indicators.rs) test 100 ms minus 1 ns, the deadline, static centered dots, failure colors, fixed/fill geometry and hits, cancellation, retained replacements and exits. [Gated worker](../native/emerge_skia/src/session/images/tests.rs) checks that a ready reply wins at the deadline. The nine detached comparisons below now all match `main` byte-for-byte. |
| T1059–T1060 (gaps) | [Rounded file background](../test/emerge_skia/image_backgrounds_test.exs) leaves the backdrop and child visible. [Sealed grayscale coverage](../native/emerge_skia/src/tree/tests/grayscale.rs) checks the full loading and failure rectangles against the same rounded clip, including all four corners. |
| T0418 (gap) | [Exit policy at removal](exit-policy-at-removal.md): [fixed-clock width tests](../native/emerge_skia/src/tree/tests/motion/exit/policy.rs) distinguish the latest accepted policy from the installed picture, with a discarded or undrawn edit, delayed start and retried terminal handoff. The [nested editor](../native/emerge_skia/src/tree/tests/motion/exit/list_row.rs#L157) loses pointer, focus and editor routes even while its ink is visible. |
| T0565, T0573, T0584 (gaps) | [Motion across moves](motion-across-moves.md): The [fixed-clock cases](../native/emerge_skia/src/tree/tests/motion/exit/moves.rs) compare retries with ordinary placement, pixels and inverse hits, including a decorated paragraph exit and a scrolled editor with new image and scale. |
| T0953–T0955 (gaps) | [Assets resize](assets-wrap-resize.md): The [two-section fixture](../native/emerge_skia/src/tree/tests/assets_panel.rs) checks cold and warm geometry, inset arithmetic, SVG pixels and scrolled last-card hits through resize and undo. |
| T1117–T1118, T1135, T1150–T1151 (gaps) | [Slider overflow](slider-overflow.md): [Glow and SVG probes](../native/emerge_skia/src/tree/tests/slider/overflow.rs) check replay and scroll. A [public drag](../test/emerge_skia/slider_input_test.exs#L54) verifies both track edges at the installed position. |
| T1127 (gap) | [Todo placeholder](todo-placeholder.md): The [headless editor tests](../test/emerge_skia/todo_placeholder_test.exs) compare cold and live ink in both ordinary and front slots, click a real dark glyph pixel, edit, clear, scroll away and back, then type again. |
| T0871–T0872, T0900, T1015, T1164 (gaps) | [Paragraph boundaries](paragraph-boundaries.md): [Native geometry and pixel controls](../native/emerge_skia/src/tree/tests/prose/boundaries.rs) cover U+200B, leading spaces, strike and default ink. |
| T0064, T0089, T0122 (gaps) | [Input boundaries](input-boundaries.md): [Public and rejected-handoff probes](../test/emerge_skia/input_boundaries_test.exs) check actual click, scroll, focus and edit messages. |
| T0192–T0193, T0289–T0292, T1074 (gaps) | [Fractional clips and borders](fractional-clips-and-borders.md): [Native controls](../native/emerge_skia/src/tree/tests/boundaries.rs) cover rectangular and rounded clip equality, translucent edge coverage and the uncolored inset. The [public comparison](checkpoints/fractional-clips.exs) confirms the repeated rounded clip now preserves every pixel. |
| T0271 (gap) | [Image fit boundaries](image-fit-boundaries.md): [Native controls](../native/emerge_skia/src/tree/tests/images/fit_boundaries.rs) distinguish invalid encoded dimensions, empty destination geometry and refused edits. |
| T0135, T0165 (gaps) | [Raster renderer info](raster-renderer-info.md): [headless diagnostics](../test/emerge_skia/diagnostics_test.exs) with stats on and off and [Wayland shm](../test/emerge_skia/wayland_input_protocol_test.exs) with Vulkan compiled but no OpenGL report no selected device and CPU-only raster presentation. |
| T0327, T0328, T0366, T0367, T0423, T0425 (partial) | [Installed interruptions](high-risk-partials.md): [Nearby release](../native/emerge_skia/src/tree/tests/motion/enter.rs), [fixed-time reversals](../native/emerge_skia/src/tree/tests/motion/disjoint/detours.rs) and [stalled claims](../test/emerge_skia/stage_isolation_test.exs) separate displayed pixels, callback and edit authority from accepted targets. |
| T0409, T0410, T0413, T0414 (partial) | [Sibling clocks and moving goals](high-risk-partials.md): Both axes reprice a finite fill at a peer reset and container edit. Late inherited font and image dimensions change the ordinary split and image height at release without changing pinned drawings. |
| T0050, T0115, T0116, T0117, T0118, T0119, T0120, T0331, T1030, T1031, T1183, T1184, T1185 (partial) | [Stationary input and late echoes](high-risk-partials.md): Installed front and overflow moves, blocked-edge pan and swipe arbitration, stable Slider predictions, and every unit-advance multiline prefix with scalar hit inversion. |
| T0230, T0231, T0233, T0235, T0236, T0238, T1043, T1044 (partial) | [Warm panel invalidation](high-risk-partials.md): Actual pixel reuse and retry, rounded clip and visible vs distant asset refresh, and fresh video below moving Nearby with static surroundings and pinned replay. |
| T0138, T0139, T0140, T0141, T0144, T0149, T0150, T0153, T0154, T0155, T0156, T0158, T0159, T0161, T0162, T0171 (partial) | [Shutdown and feature combinations](high-risk-partials.md): Capture timeout and stop, bounded backpressure, joined asset cleanup, shared waiters, hardware-free Wayland/DRM API selection and real headless raster output. |
| T0132 (gap) | [GPU elapsed timing](gpu-timers.md): the [native reporting deadline](../native/emerge_skia/src/session/stats/gpu/tests.rs) yields no log window until pending GPU work completes or is cancelled. It returns the original frame count once and assigns later work to the new window. [Device probe](checkpoints/gpu-timers.exs) compares light and layered drawings, reuse and idle. |
| T0322, T0858, T0859, T0864, T0868 (partial) | [Media dimensions](partial-coverage.md): [Native controls](../native/emerge_skia/src/tree/tests/images/media_dimensions.rs) check same-path SVG remeasurement and rejected handoff, invalid and unknown sizes, bounded and fill axes versus video hints, and changing overflow, ink and local picks on Row, Column and El. |
| T0341, T0342 (partial) | [Idle background completion](partial-coverage.md): [Gated worker](../native/emerge_skia/src/session/images/tests.rs) delivers a runtime PNG or failure before and after the indicator deadline, preserving prior scenes and picks. [Live headless](../test/emerge_skia/image_backgrounds_test.exs) receives cold-equivalent pixels with one upload and no subsequent frames. |
| T0344, T0556 (partial) | [SVG replacement and removal](partial-coverage.md): [Material controls](../native/emerge_skia/src/tree/tests/motion/materials.rs) reject a late reply after 72 simulated hours, keep the other loop live, then drain. An El owning both SVG background and fill-width clock changes artwork at 500 ms without restarting. Bare Image fill-width keyframes remain unsupported. |
| T0351, T0359, T0360 (partial) | [Concurrent transient clocks](partial-coverage.md): [Nine simultaneous owners](../native/emerge_skia/src/tree/tests/motion/exit/cohorts.rs) wait for one installation, ignore duplicate receipts and retire reused names separately. Two workspace refusals preserve a survivor’s original entrance through retry. |
| T0364, T0365 (partial) | [Sparse transient work](partial-coverage.md): [One versus 1,000 static tiles](../native/emerge_skia/src/tree/tests/motion/enter.rs) add no sampled owners or layer jobs across entrance and successor; ten idle refreshes pack neither side. Changed ordinary output can still traverse visible edges. |
| T0403, T0404 (partial) | [Bounded length admission](partial-coverage.md): [Both axes and native ingresses](../native/emerge_skia/src/tree/tests/motion/sidebar.rs) and [both live policies](../test/emerge_skia/bounded_fill_test.exs) preserve legal static caps and floors, reject implicit sources and every keyframe order and leave the accepted revision usable. |
| T0371, T0372, T0373, T0374 (partial) | [Animation field ownership](partial-coverage.md): [Alias validation](../test/emerge/animation_change_test.exs) checks both directions and later rows. [Layout and paint transforms](../native/emerge_skia/src/tree/tests/motion/transforms.rs) reserve different space after refusal; [opacity plus fill](../native/emerge_skia/src/tree/tests/motion/disjoint.rs) works in both orders. |
| T0683, T0684, T0685, T0686, T0687, T0688, T0689, T0690 (partial) | [Inner clip geometry](partial-coverage.md): [Linear host overdraw](../native/emerge_skia/src/tree/tests/boundaries.rs) checks default masks, border versus padding, four different radii, consumed corners and offset through full pixels and inverse picks. |
| T0837, T0838, T0842 (partial) | [Nearby on transformed roots](partial-coverage.md): [Scaled departure](../native/emerge_skia/src/tree/tests/motion/exit/list_row.rs) stays 245×100 without routes through a sibling scale edit. [Quarter turns](../native/emerge_skia/src/tree/tests/transforms.rs) check panel edges, pixels and local picks in both directions. |
| T0891, T0892, T0893, T0896, T0897, T1089 (partial) | [Empty prose and span ink](partial-coverage.md): [Paragraph controls](../native/emerge_skia/src/tree/tests/prose/boundaries.rs) separate intrinsic height from fragment membership, remove the last span and verify black and locally recolored glyphs through undo. Seven detached scenes matched main. |
| T0904, T0906, T0907 (partial) | [Inline box boundaries](partial-coverage.md): [Border and float tests](../native/emerge_skia/src/tree/tests/prose/inline_boxes.rs) distinguish empty and oversized spans, exact closing-space fit, local vs shared exclusions and clipped vs visible border picks. |
| T0874, T0875, T0877, T0878, T0880 (partial) | [Aligned lines and float expiry](partial-coverage.md): [Measured-advance checks](../native/emerge_skia/src/tree/tests/prose/alignment.rs) cover empty and oversized lines, mixed spans around a separator threshold, two-sided expiry, mid-line float insertion and the final centered box in a shared exclusion. |
| T1084, T1085, T1086, T1088, T1090 (partial) | [Paragraph ink and order](partial-coverage.md): [Aligned paint checks](../native/emerge_skia/src/tree/tests/prose/ink.rs) verify each rule and glyph against paragraph-relative color, isolate two weights and overlap earlier float and paragraph paint with later glyphs. |
| T1092, T1093 (partial) | [Inline shadow overflow](partial-coverage.md): [Scroll scope checks](../native/emerge_skia/src/tree/tests/scrolling/scopes.rs) verify shadow-only visibility against exhaustive selection, underlying picks, offset changes and all four enabled-axis combinations. |
| T1091, T1094, T1095, T1096 (partial) | [Continuation decoration](partial-coverage.md): [Inline vs ordinary decoration](../native/emerge_skia/src/tree/tests/prose/decoration.rs) checks the style, corners and paint matrix, absence of inherited fill, per-line gradient bounds and a border covering shifted glyphs above both shadows. |
| T0935, T0936, T0937, T0938 (partial) | [Unequal spacing](partial-coverage.md): [Axis-specific gaps](../native/emerge_skia/src/tree/tests/layout_rules.rs) check fixed and fill-width tiles, line breaks at exact fit, content sizes, gap misses and local picks on Row, Column, WrappedRow and TextColumn. |
| T0976, T0988, T0989, T0990, T0991, T0992, T0993 (partial) | [Port ranges and withdrawal](partial-coverage.md): [Scroll tests](../native/emerge_skia/src/tree/tests/scrolling/ranges.rs) cover legacy pixel proposals through fitting and growth, independent bar and pick withdrawal, direct child extent and a content-capped entries lane before a footer. |
| T0931, T0932 (partial) | [Adjacent departures](partial-coverage.md): [Column slots](../native/emerge_skia/src/tree/tests/motion/exit/cohorts.rs) keep three neighboring departures in place without parent or child routes until each terminal receipt, then release in middle/upper/lower order. |
| T0053, T0055, T0987 (partial) | [Front-panel winner matrix](partial-coverage.md): [Installed movement and click probes](../native/emerge_skia/src/tree/tests/motion/transforms/public_hover.rs) cover the exact 0/500/1000 ms positions and all competing winners across lost handoffs. T0054/56 retain a distinct cursor assertion. |
| T0926, T0927 (partial) | [Hover sizing](partial-coverage.md): [Live label and content border](../test/emerge_skia/text_alignment_test.exs) grow to the offer or by twice the rim. Clicks in the new area, pointer retreat, recovery and ordinary pixels agree. |
| T0828 (partial) | [Inherited numeric weights](partial-coverage.md): [A moved label](../native/emerge_skia/src/tree/tests/font_publication.rs) selects distinct 200 and 400 registrations through inheritance, local override and removal. Compare cold regular-only controls, width, full pixels and inverse picks. |
| T0983, T0984, T0985 (partial) | [Effective device units](partial-coverage.md): [Scaled controls](../native/emerge_skia/src/tree/tests/scale/units.rs) compare nested lengths, scroll proposals, styled border, shadow and font fields and finite/loop keyframes to ordinary device-pixel declarations including inverse picks. |
| T1009, T1010, T1011 (partial) | [Runtime state across patches](partial-coverage.md): [Live thumb, wheel and click probes](../test/emerge_skia/scrolling_test.exs) verify retained and disabled axes. [Stationary hover](../test/emerge_skia/interaction_styles_test.exs) clears and returns without false boundary notifications. |
| T1021, T1022 (partial) | [Label content patches](partial-coverage.md): [Nested text changes](../native/emerge_skia/src/tree/tests/text_align.rs) recenter the overflowing slide label, displace the Row peer on actual growth and preserve its slot for equal advances. |
| T1018, T1019, T1026, T1027, T1028, T1029 (partial) | [Controlled editor publication](partial-coverage.md): [Prepared versus installed values](../native/emerge_skia/src/tree/tests/publication/proposals.rs) preserve old ink and endpoints until replacement, distinguish omitted attributes from an empty default and protect predictions through [late echoes after blur](../test/emerge_skia/single_line_edit_test.exs). |
| T0002, T0009, T0010, T0011, T0012, T0013, T0014 (partial) | [Visible Borders fixture](partial-coverage.md): [The showcase probe](../native/emerge_skia/src/tree/tests/motion/borders.rs) follows the moved cards, isolates each shadow at its own loop reset and rejects frozen, offscreen, changing or blank controls. |
| T1051 (partial) | [Native color bytes](partial-coverage.md): [Swatches](../native/emerge_skia/src/tree/tests/colors.rs) distinguish straight authored RGBA from premultiplied pixels. T1050 remains partial: the [matched public probe](checkpoints/named-colors.exs) found different behavior for unknown names and `:transparent`. |
| T1050 (partial) | [Named color policy](partial-coverage.md): [Native swatches and atomic refusal](../native/emerge_skia/src/tree/tests/colors.rs) and [palette values](../test/emerge_skia/gradient_test.exs) cover all historical names and shade 400 for palette-only names. Unknown names reject by decision, not white fallback. |
| T1075, T1076, T1077, T1078, T1083 (partial) | [Clipped block gradients](partial-coverage.md): [Block masks](../test/emerge_skia/gradient_test.exs) keep all interior stop colors and positions across uniform, asymmetric and square corners, negative and large angles. |
| T1066, T1067, T1068, T1069, T1070, T1079, T1080, T1081, T1082 (partial) | [Ordinary stroke and shadow pixels](partial-coverage.md): [Pill clamp, asymmetric edge matrix, pattern and shadow checks](../native/emerge_skia/src/tree/tests/boundaries.rs) distinguish actual layer order and enabled edge coverage on standalone blocks. |
| T1056 (partial) | [Fitted bitmap boundary](partial-coverage.md): [Direct fractional JPEG cover](../test/emerge_skia/raster_images_test.exs) passes the original inner-band limit. Nested cover and contain remain partial: [the matched probe](checkpoints/image-border-bands.exs) shows background leakage. |
| T1057, T1058 (partial) | [Borrowed bitmap borders (§32)](partial-coverage.md): Cover and both touching contain edges match the original two-background limits; letterboxing, scroll clipping, vector insets, fit size and local clicks remain independent. |
| T0288 (partial) | [Fractional inner edge (§33)](partial-coverage.md): A 24×16 green PNG in a 51×35 inset hides the dark and bright backdrops inside a 1.5 px stroke, at both 1× and 1.5× rendering scale. |
| T0266, T0267, T0268, T0269, T0270, T0272 (partial) | [Centered fits and adjacent texels (§34)](partial-coverage.md): Check the source, destination and uncut footprint independently for wide, tall and square slots; hostile colors stay out of both axes of a fractional cover crop. |
| T0249, T0250, T0251, T0257, T1119, T1120, T1121 (partial) | [Following sibling scopes (§35)](partial-coverage.md): Oversized clip, movement, alpha and a clipped translucent quarter-turn leave every blue sibling pixel and inverse coordinate unchanged, including on undo. |
| T0262, T0263, T0264, T0265, T1113, T1114, T1115, T1116 (partial) | [Transparent shadow centers and stacking (§36)](partial-coverage.md): Check actual premultiplied order, gradient alpha, opaque centers through clear bodies, four halo edges, group opacity and non-nearest rounded clipping. |
| T1146, T1147, T1148, T1149 (partial) | [Ordinary shadow reach (§37)](partial-coverage.md): A translated cast matches its standalone pixels beyond one and two ordinary clips. Four-pixel shadows occupy actual left, top, right and bottom padding on transparent and opaque parents. |
| T1071, T1179, T1180, T1181, T1182 (partial) | [Scroll chrome and panel edges (§38)](partial-coverage.md): Both default track and thumb widths, hover expansion, minimum length, clamped signed keys and true zero travel; verify top and right edges during a 132 px panel scroll. |
| T1072, T1073 (partial) | [Wrapped glow grids (§39)](partial-coverage.md): Toggle each outer shadow independently against opaque padding, retain the dotted inset, scroll the trailing glow and check both hit exclusion and full-frame restoration. |
| T1158, T1159, T1160, T1174 (partial) | [Border and local behind masks (§40)](partial-coverage.md): Square and rounded scroll frames retain their outer stroke. Check a single antialiased background and the complete asymmetric behind mask against ordinary pixels and picks. |
| T1171, T1172 (partial) | [Scroll and Nearby labels (§41)](partial-coverage.md): Verify both scrolled glyph strips in Column and beside a shared TextColumn float. Host-only font edits restyle an in-front label exactly like explicit declarations. |
| T1132, T1133, T1134 (partial) | [Turned roots and rails (§42)](partial-coverage.md): Check front panel, header, scrolling nested fill, slider rails and endpoints against independently mapped pixels and local coordinates in the same frame. |
| T1041 (partial) | [Six-slider camera (§43)](partial-coverage.md): Keep exposed video live under two Nearby panels; check clean drawing reuse, pinned replay and pass locality when one slider changes, not GPU cache counters. |
| T0276, T0277, T0278 (partial) | [Four-color SVG (§44)](partial-coverage.md): Check all pixels of cropped, repeated and template-covered artwork against literal colors. Neither raster tint nor tinted tiling is implied. |
| T0293, T0294, T0295, T0296, T0297 (partial) | [Asymmetric rings (§45)](partial-coverage.md): Check all four single-edge strokes, translucent corners, asymmetric arc coverage, both shadow paths and inner and outer limits for all patterns. |
| T0301, T0302 (partial) | [Gradient alpha and admission (§46)](partial-coverage.md): Check the white and black Gray8 policy planes at every stop and reject malformed updates before paint while preserving installed pixels and picks. |
| T0303, T0811 (partial) | [Warm inline materials (§47)](partial-coverage.md): Compare cold fragments and pixels on edits and loop samples, verify clean pixel reuse and isolate width-driven reflow from paint-only changes. |
| T0764, T0765, T0810 (partial) | [Inherited and edited text ink (§48)](partial-coverage.md): Compare ordinary, front-mounted and wrapped text under inherited color samples, plus reversible middle-stop edits and failed replacements without layout visits. |
| T0762, T0763, T0766, T0776 (partial) | [Warm shadow work (§49)](partial-coverage.md): Verify literal clock samples and scroll picks, plus isolated and concurrent text shadow additions without layout when storage fits. First-time storage growth can still run layout. |
| T0734, T0735, T0736, T0737, T0738, T0740 (partial) | [Border-box offers (§50)](partial-coverage.md): Check all four scaled inset charges, measured intrinsic text boxes and the sibling boundary beside an overflowing fixed child through label edits and clean repeats. |
| T0648, T0649, T0650 (partial) | [Native color ingress (§51)](partial-coverage.md): Exercise mixed stops, inactive styles, every field prefix and invalid nested colors across five paint slots with atomic live and detached refusal. |
| T0625, T0626, T0627, T0628, T0630, T0647 (partial) | [Selected decorative patches (§52)](partial-coverage.md): Compare live sparse changes to ordinary paint for typography, inset and outer shadow, asymmetric rim, focused opacity, pressed translation and SVG tint. |
| T0454, T0621 (partial) | [Length policy bytes (§53)](partial-coverage.md): Refuse malformed durations and repeat counts on both ingresses without disturbing the current phase; exercise two identical bounded keys as well as mixed keys and change. |
| T0656 (partial) | [All kind tags (§54)](partial-coverage.md): Verify the fourteen current element tags and atomic refusal of every remaining byte at both native boundaries. |
| T0126, T0127, T0128, T0129, T0612, T0661, T0662, T0663, T0664 (partial) | [Directional wheels and chrome (§55)](partial-coverage.md): Native pixel versus fraction proposals, live hover switches and withdrawal, clamped no-op edges, child priority and independent directional fallback with installed inverse clicks. |
| T0037, T0038, T0039, T0040, T0041, T0060, T0061, T0062, T0063 (partial) | [Pressed ink and release (§56)](partial-coverage.md): Ordered down, up, click and press; clear on leave, outside release and blur; a new mount or active pan cannot inherit a click. Independent style and press controls. |
| T0065, T0066, T0072, T0073, T0074 (partial) | [Locked gestures (§57)](partial-coverage.md): Quarter-turn and unturned local progress before momentum; up before horizontal swipe despite vertical drift, short reversal suppression and clean next tap. |
| T0017, T0018, T0019, T0020 (partial) | [Warm hit paths (§58)](partial-coverage.md): Deep root, sibling, leaf and escaped-panel edits recompose only their hit paths. Check cold and pinned winners and distinguish transparent from clipped sites. |
| T0035, T0049, T0051, T0052 (partial) | [Turned root and wrapped hover (§59)](partial-coverage.md): Actual down coordinates on a rotated clipped root; moves and hover styling through passive descendants and wrappers over a competing listener. |
| T0026, T0027, T0028, T0029, T0030, T0031, T0048, T0054, T0056 (partial) | [Real default cursor and hover (§60)](partial-coverage.md): A private Wayland peer identifies the selected default image through passive descendants, blocked and uncovered moves, and animated front growth. Pair with §19 and event-only boundary checks. |
| T0254, T0255 (partial) | [Bitmap and overlap opacity (§61)](partial-coverage.md): A white cover texel draws once at half opacity; either ordering of an overlapping pair uses one bounded layer and matches independent isolation. |
| T0261 (partial) | [Synthetic overhang (§62)](partial-coverage.md): Measure exact 700 italic and actual synthetic 600 italic separately against Skia advance and bounds; require the visual width, overhanging ink and click edge. |
| T0083, T0084, T0090, T0092 (partial) | [Shared key and Tab routing (§65)](partial-coverage.md): Exact Space down, up and completion ordering, cancellation on focus transfer and both no-focus Tab directions through wrap with all modifier sets. |
| T0123, T0124, T0125 (partial) | [Window blur (§66)](partial-coverage.md): Distinguish window focus from element focus, clear held keyboard and pointer actions exactly once, and verify ink and fresh activation after refocus. |
| T0093, T0094, T0095, T0096, T0103 (partial) | [Editor command and capture edges (§67)](partial-coverage.md): Ctrl/Meta cut and paste, modified commits, primary-selection bounds, Unicode deletion directions and loss of a live selection drag on field remount. |
| T0108 (partial) | [Clipped soft key (§68)](partial-coverage.md): With the original off-port key still inside the output, check missing, revealed and hidden-again presses, feedback, focus and exactly one edit. |
| T0107, T0109, T0110 (partial) | [Visual pointer coordinates (§69)](partial-coverage.md): Use the actual Wayland cursor and installed stationary boundaries under nested scroll, translation and rotation, with new hits and old-only misses. |
| T0106, T0111, T0112, T0113, T0114, T0121 (partial) | [Nested rotated thumb (§70)](partial-coverage.md): Private Wayland reports default cursor, hover expansion and withdrawal, thumb/track grip, click precedence, out-of-port drag and release on a turned inner bar. |
| T0104 (partial) | [Window resize and cursor (§71)](partial-coverage.md): A private compositor resizes twice: verify resize payload, actual committed size, installed local actions at old and new points and the default cursor. Existing stages cover fractional mapping. |
| T0091 (partial) | [Shift+Enter fallback (§73)](partial-coverage.md): Plain and shifted Enter activate a focused button, except that a matching Shift+Enter shortcut wins. Check all modifiers, down/up/completion, subset and replaced bindings, and multiline newlines. |
| T0782, T0783, T0784, T0796 (partial) | [Warm text width (§74)](partial-coverage.md): Check content Row and El demand versus literal fixed-box bypass, placement through two right/bottom offsets, exact picks, cold pixels and unchanged repeats. |
| T0778, T0779, T0780, T0798 (partial) | [Fitting text and order edits (§75)](partial-coverage.md): Separate ink-only, route-only and placement work, then reverse two labels without remeasuring either. Compare attachments, submitted raster reuse, local picks, fresh pixels and undo. |
| T0781 (partial) | [Runtime Slider placement (§76)](partial-coverage.md): Exercise the prediction inbox at 25/75/25 with stable rail, moved thumb and fill, zero Measure and cold and pinned controls. |
| T0757, T0758, T0799, T0802 (partial) | [Measured sibling and prose reads (§77)](partial-coverage.md): Count cold and changed visits against actual layout stats, check shifted Body picks and direct and TextColumn word baselines under width/font edits. Clean repeats have root reuse and no visits. |
| T0800, T0801, T0803 (partial) | [Wrapped labels and sealed carets (§78)](partial-coverage.md): Measure only the WrappedRow on narrowing and compare fresh and pinned multiline caret grids across font and width edits. Check actual clean-pass reuse. |
| T0768 (partial) | [Filtering a warmed Todo port (§79)](partial-coverage.md): Drop four rows to one and none, then restore. Check gap withdrawal, range, control position, cold frames, picks and raster at overflowing and fitting heights. |
| T0759, T0760, T0777, T0797 (partial) | [Sampled width work (§80)](partial-coverage.md): Check finite and looping width samples against literal pixels and hit edges, actual work counts, literal fixed shortcuts, unmeasured moving text and terminal receipts. |
| T0673, T0674 (partial) | [Single-line native edits (§81)](partial-coverage.md): Predict a new caret and glyph on fixed and fill fields, without placement, sibling work or changed click geometry. Distinguish changed-run measurement from the removed paint-only tag. |
| T0671, T0672, T0676 (partial) | [Pending Unicode and marked ranges (§82)](partial-coverage.md): Clamp old-frame selections to the native prediction, reject malformed IME offsets without replacing a mark, then verify blur, a shorter commit, equal echo and pinned readers. |
| T0792, T0793, T0794, T0795 (partial) | [Stationary Nearby blockers (§83)](partial-coverage.md): Cover all five escaping slots and local behind separately. Check passive insertion/removal, active subtree withdrawal, stationary boundaries, underlying clicks and warm host composition. |
| T0173, T0174, T0175 (partial) | [First installed hover sample (§84)](partial-coverage.md): Observe the first stationary enter and selected style on the same installed serial during live width and translation growth. Check all earlier painted edges and later highlighted ink without waiting for actor quiet. |
| T0741, T0743, T0746, T0747, T0748, T0749, T0752 (partial) | [Warm text and keyed branches (§85)](partial-coverage.md): Pin the actual strike and count shaped runs across clean layouts, paint-only and event-only patches, and keyed label swaps. Check warm passes, pixels, local hits and cold frames. |
| T0742 (partial) | [Deep measurement boundary (§86)](partial-coverage.md): Resize a root over 64 clean edges, with no descendant visits or shaping. A changed leaf reaches only its immediate fixed parent in Measure. |
| T0744, T0750, T0751, T0753 (partial) | [Changed text readers (§87)](partial-coverage.md): Separate content, inherited and explicit font size from display scale. Trace the exact measured path and newly shaped runs; check peer placement, picks, clean repeats and cold pixels. |
| T0745 (partial) | [Natural Image measurements (§88)](partial-coverage.md): Bind generated 10×20 and 30×40 PNGs to the same name. Distinguish changed dimensions from changed pixels and pending refresh in Measure, frames and picks. |
| T0732 (partial) | [Last size cancellation (§89)](partial-coverage.md): Cancel the only resolved El width at mid-run with image completion on either side of cleanup. Compare bound dimensions, ordinary pixels, picks, prior scene and eventual idle. |
| T0315, T0316 (partial) | [Vector removal and idle eviction (§90)](partial-coverage.md): Remount before first rasterization, displace the sole idle slot and replay pinned pictures. Prove a miss after pin release and compare both fits at four sizes against fresh vector output. |
| T0320 (partial) | [Live SVG alias renewal (§91)](partial-coverage.md): Recover a missing file and replace a still-resident SVG name via the worker. Check earlier failed and ready scenes, changed follower geometry, ink and picks without an upload. |
| T0323 (partial) | [Application readiness versus configure (§92)](partial-coverage.md): Separate revision-zero Wayland resize buffers from binary headless delivery. Reject a first malformed upload, then accept an intentionally empty tree and observe revision, pixels and capture. |
| T0330 (partial) | [Hover at pending scale (§93)](partial-coverage.md): Refresh an installed thumb hover together with a display rebase. Verify the remeasured label, scaled port, automatic thumb width, logical click and cold output versus a same-scale control. |
| T0332 (partial) | [Blocked wheel completion (§94)](partial-coverage.md): Consume outward bursts at both limits without visual or logical changes. Verify ordered raw delivery, click route and immediate reverse progress with a changed raster. |
| T0133 (partial) | [Live Vulkan report (§95)](partial-coverage.md): Verify Wayland API, hardware, driver, feedback identity, GPU capture and qualified formats. Confirm real direct input and capture on a shared consumer. §96 separately enforces a pinned Vulkan device without fallback. |
| T0163, T0164 (partial) | [Standalone headless Vulkan (§§97–98)](partial-coverage.md): Refuse unavailable PRIME producers before the relay, distinguish binary rejection and exact-node errors, and exercise two exports with sync, allocation, release and timer checks in a presenter-free build. |
| T0131, T0157, T0166 (partial) | [DRM dispatch versus power and raster availability (§99)](partial-coverage.md): Test all five power API choices, compile-time refusal versus actual KMS discovery, and the reported CPU/upload choices in GL-free and GPU builds. No physical output claim. |
| T0142 (partial) | [Headless presenter unwind (§100)](partial-coverage.md): Panic the actual output owner with both successors full and a capture pinned. Check reader cancellation and health before stop, then completed cleanup and persistent session failure. |
| T0134, T0136 (partial) | [DRM idle reads and capture ownership (§101)](partial-coverage.md): Verify CPU pixels survive padded scanout replacement, upload returns CPU pixels and real GL/Vulkan rendering does not read back until capture. No physical scanout claim. |
| T0324 (partial) | [Unchanged generation replay (§102)](partial-coverage.md): Replay two same-sized output generations, distinguishing real new deliveries and installation serials from captures while preserving the accepted base and click route. |
| T0185 (partial) | [Repeated and hidden video feeds (§103)](partial-coverage.md): Verify installed acceptance receipts and exact pixels across ordinary copies, two switching Nearby overlays and removal. |
| T0194, T0195, T0199, T0200 (partial) | [Nested ink splits under shared alpha (§104)](partial-coverage.md): Insert, update beside and remove a middle subtree. Check every winner, one shared fade, untouched neighbour work, cold frames and clean pixel reuse. |
| T0232, T0237 (partial) | [Dynamic-only and split-opacity reuse (§105)](partial-coverage.md): Count actual pixel reuse for identical and changed animation samples and for moving opacity across overlapping draws, including failed submission and retry. |
| T0198, T0234 (partial) | [Bitmap-only edge invalidation (§106)](partial-coverage.md): Toggle the borrowed host mask with unchanged image geometry; refresh a bitmap visible solely through its bleed. Compare cold pixels, reuse and hit boundaries. |
| T0308 (partial) | [Shared artwork and last-reader release (§107)](partial-coverage.md): Observe real bitmap charges, weak vector aliases and replay across independent sealed drawings and a clone after dropping the loader and tree. |
| T0197, T0201 (partial) | [Wide italics and fractional GPU placement (§108)](partial-coverage.md): Compare recorded text with unscrolled controls on raster and real GL/Vulkan targets across large offsets, scale and rotation. Verify warm reuse, preserved extent and non-rounded GPU coverage. |
| T0219, T0222, T0223, T0224, T0225 (partial) | [Recorded transformed cards and root alpha (§109)](partial-coverage.md): Exercise clipped glyphs, fractional translation, rotation, scale and repeated group fades against exhaustive pixels and picks. Verify no new child recordings on outer fades. |
| T0220, T0226, T0227 (partial) | [Independent child visibility and recording (§110)](partial-coverage.md): Distinguish a clipped-away parent box from actual clipping of its descendants. Verify a direct parent repaint preserves the nested recording and local picks. |
| T0709, T0710, T0715 (partial) | [Late metrics and layout turns (§111)](partial-coverage.md): Reprice both content axes and a fill follower from independent visual glyph metrics across interleaved rotations, size edits and late registered faces. Check fresh and pinned output. |
| T0708, T0712 (partial) | [End-follow and live scroll isolation (§112)](partial-coverage.md): Compare dropped dimension samples and retry across zero range. Preserve old end readers while new input overrides unchanged declarations under both edit paths. |
| T0711 (partial) | [Selected text demand at a fixed sample (§113)](partial-coverage.md): Drop a 64px hover drawing over a 32px inherited sample, clear and reselect at the same instant, then expose the advancing font underneath. |
| T0703, T0707, T0717 (partial) | [Capped lane under changing offers (§114)](partial-coverage.md): Refit a paused instant across scale, model, missing fields and viewport changes. Refuse an unknown occurrence, a bounded key and an actual submission before retrying against literal controls. |
| T0586, T0591, T0592, T0594 (partial) | [Natural, clipped and imposed label widths (§115)](partial-coverage.md): Compare cold and edited labels across scales. Keep intrinsic width distinct from a fixed clip and a sampled slot, and check follower picks on both sides. |
| T0465 (partial) | [Idle natural observers (§116)](partial-coverage.md): Confirm no active motion, layout, new drawing or glyph work after both endpoints. Observe actual headless quiescence and wakeup on text change. |
| T0461 (partial) | [Failed natural retarget versus lost output (§117)](partial-coverage.md): Distinguish the surviving original trajectory after refused measurement from fresh transitions after an accepted measured edit. Compare reversal, retry and installed detours. |
| T0593 (partial) | [Empty publication and old size readers (§118)](partial-coverage.md): Cut a changing text subtree with a pending edit, retain a pinned midpoint and remount the same names. Check fresh routes, independent clocks and weak release on reuse. |
| T0585, T0587, T0589 (partial) | [Scaled first source across reparenting (§119)](partial-coverage.md): Preserve the last accepted label and first displayed size through coalescing, a malformed edit and a Row move. Equal declarations leave the original deadline and then run no passes. |
| T0590 (partial) | [Timing and selected ink versus metrics (§120)](partial-coverage.md): Toggle fitting alpha and underline and change timing at one sample without layout or a new clock. A selected font-size edit moves the follower and reshapes once. |
| T0557, T0558 (partial) | [Input eligibility through motion and blockers (§121)](partial-coverage.md): Move an animated hit boundary, switch routes without changing pixels and reject a handoff. Test focus selection and passive front mount changes against sealed readers. |
| T0384, T0444 (partial) | [Warm paired shares and opacity retries (§122)](partial-coverage.md): Measure warm preparation through seal separately from raster replay. Reject and retry midpoint, verify synchronized geometry and alpha, pinned readers and no paint-only layout. |
| T0536, T0537, T0541, T0542 (partial) | [Same-instant restarts and delayed terminals (§123)](partial-coverage.md): Compare weight reversal and regular restarts on one occurrence. Delay an old claim across acceptance or sealing of a new goal and verify independent source, origin and retirement. |
| T0533, T0534 (partial) | [Terminal scroll and metric selection (§124)](partial-coverage.md): Introduce live scroll from a zero range and hover metrics at the exact deadline. Retry the lost terminal with newer scroll input and replay pinned preterminal picks. |
| T0400, T0401 (partial) | [Last mover and arrival at release (§125)](partial-coverage.md): Withdraw a slower change while its peer holds, or add a new moving sibling at the old deadline. Check both axes, inverse hits and exact idle boundaries. |
| T0531, T0532 (partial) | [Peer changes during a repriced hold (§126)](partial-coverage.md): Refuse layout and discard the next candidate during cancellation or same-charge peer arrival. Preserve the surviving hold deadline separately from the fresh occurrence. |
| T0522, T0526, T0527 (partial) | [Resized terminal failures and recovery (§127)](partial-coverage.md): Fail preflight and actual delivery on viewport, parent and combined changes. Retry without an edit, verify literal charges and both installed hit regions, then idle. |
| T0411, T0530 (partial) | [Continuous offers through a lost release (§128)](partial-coverage.md): Sample every step of four curves at three rates against independently calculated offers. Fail preflight and discard the child release, retry and follow the parent to its own end. |
| T0375, T0390, T0391, T0394 (partial) | [Last microsecond and idle sibling release (§131)](partial-coverage.md): Check passive residual and unchanged goal solves at three rates and scales. Drop a terminal drawing, retry against cold geometry and repeat equal declarations. Check the remaining interval after an explicit resize. |
| T0407 (partial) | [Two terminal parent allocations (§132)](partial-coverage.md): Reject simultaneous release, keep both installed splits, then retry with both movers or either one withdrawn. Require matching cold frames and terminal receipts before idle. |
| T0393 (partial) | [Paired change reversal after a lost terminal (§133)](partial-coverage.md): Leave the held scene pinned through a dropped receipt and recovery. Confirm idle, reverse both policies from the displayed goals and check the independent return clocks. |
| T0484, T0485, T0487, T0488 (partial) | [Release at parent turns and cycle resets (§134)](partial-coverage.md): Check finite release against pixel and mixed viewport parents at turns, resets, large jumps and late recovery. Keep old pixels and picks on refusal and prove only the parent clock survives. |
| T0490 (partial) | [Late release in a later pixel interval (§135)](partial-coverage.md): Skip a child deadline across the second parent turn. Check the current pixel offer and both ordinary shares on release and the next reset after an initial viewport key. |
| T0496 (partial) | [Independent panel refusal and retry (§136)](partial-coverage.md): Refuse moving and terminal frames in separate streams. Compare recovered pixels, local picks and all four extents against an uninterrupted cross-axis control, then withdraw just the loops. |
| T0498 (partial) | [Nested foreign sample at failed release (§137)](partial-coverage.md): Recover a finite split alongside a clipped, independently looping child of a natural parent. Compare with uninterrupted output through the next foreign wrap under current parent-offer rules. |
| T0500 (partial) | [Shared changing offer for 64 finite siblings (§138)](partial-coverage.md): Compare one and 64 finite consumers plus a passive peer. Check each charge, overflow clipping, one endpoint solve per changed offer, bounded pass traces and independent panel geometry. |
| T0501, T0506, T0507 (partial) | [Independent sibling and natural-parent curves (§139)](partial-coverage.md): Compute both prior sibling charges before the next goals. Check four curves through dense and sparse deadlines, separately checking the parent-owned natural offer without upward feedback. |
| T0502, T0509 (partial) | [Coupled recovery with matching receipt history (§140)](partial-coverage.md): Compare refused preflight with a skipped opportunity and rejected output with an unobserved measured scene. Verify retry and later samples in sibling and natural-parent loops. |
| T0510 (partial) | [Wrap before finite completion (§141)](partial-coverage.md): Preserve the finite sibling charge at an exact or missed foreign wrap. Check remaining easing, the original deadline, loop withdrawal and the separate parent-owned natural trajectory. |
| T0416 (partial) | [Scaled weighted descendants during a fade (§142)](partial-coverage.md): Cut a displayed 125/75 split after losing a later sample. Match a literal fade at three scales on each axis, suppress both descendants’ hits and restore the whole lane after cleanup. |
| T0417, T0420 (partial) | [Weighted source and direct exits (§143)](partial-coverage.md): Shrink from the displayed 375px rather than an undisplayed 40px revision. Compare direct pixel and opacity exits, no live size receipts or endpoint solves, and last branch release after terminal retry. |
| T0576 (partial) | [Moved exit origin and failed cleanup (§144)](partial-coverage.md): Reprice a running fill in a smaller lane, then shrink the installed 52px. Refuse layout at removal and at the terminal; compare both retries, prior readers and complete cleanup on both axes. |
| T0581 (partial) | [Compound moved ghost and same-name remount (§145)](partial-coverage.md): Wrapped and floating documents lose image, text and Nearby routes while retaining their installed pixels. Reject late SVG work, lose and retry the terminal, then fail cleanup layout before a fresh same-name run. |
| T0563, T0575 (partial) | [Reversing a lane move (§§146–147)](partial-coverage.md): Failed computation and measured but undisplayed moves preserve the original pair on reversal. A displayed move changes the returning allocations. Check the same attachment, intermediate pixels, local hits, original deadline, resize and replacement. |
| T0561, T0569 (partial) | [Displayed moves at repeat boundaries (§148)](partial-coverage.md): Move into a different paired offer, preserving the attachment and elapsed phase through an exact or missed wrap. Verify both lane allocations, local picks, dropped release, finite idle and continued looping. |
| T0570, T0577 (partial) | [Moving numeric and turned owners across scales (§149)](partial-coverage.md): Reparent through 0.5× and 2× while retaining the clock. Check occupied extents, followers, full rasters and inverse picks, with no symbolic endpoint solves. |
| T0564, T0580 (partial) | [Animated root promotion (§150)](partial-coverage.md): Promote a running container from a definite cross offer and a numeric owner from Nearby. Refuse an orphan host, retry without losing the root phase and verify the original attachment, pixels and inverse picks. |
| T0562 (partial) | [Running owners across roles and units (§151)](partial-coverage.md): One numeric width/height clock moves to parallel, perpendicular, wrapped, paragraph and Nearby roles across three scale pairs and three curves. Check unchanged attachment and literal controls through release. |
| T0574 (partial) | [Replacing an allocating parent (§152)](partial-coverage.md): A live kind edit fails, but a new perpendicular parent retains its animated child. Verify cross and paired fill offers through two wraps and numeric completion against cold controls. |
| T0571 (partial) | [Move and retarget in one patch (§153)](partial-coverage.md): Interrupt a running fill change using its last installed 170px in the other lane. Check both peer allocations and delayed delivery. Introducing a new policy over regular motion instead fails atomically. |
| T0568 (partial) | [Moving an already repriced hold (§154)](partial-coverage.md): Move an early finisher with a visible remaining hold. Check the original 2s deadline, both lanes, the lost release, retry and idle replay on both axes. |
| T0582 (partial) | [Arrival and withdrawal at a moved hold (§155)](partial-coverage.md): Fail and retry a new peer before or at the migrated deadline. Check both lanes through independent completion or withdrawal, including empty pixels and absent hits. |
| T0579 (partial) | [Wrapping and moving twice without display (§156)](partial-coverage.md): Vary root wrapping and patch record order around a temporary lane. Retry at an interior phase, exact repeat and skipped repeat, checking the same attachment and ordinary frames through release. |
| T0567 (partial) | [Transferring two feedback clocks (§157)](partial-coverage.md): Move the finite and looping siblings to a different parent with a third fixed charge. Check independent old-interval calculations, both orders and original deadlines against an equivalent direct offer. |
| T0336, T0337, T0338 (partial) | [Clocked release failure and ghost cleanup (§158)](partial-coverage.md): Drive one or eight failed layouts with the session clock and installed scenes. Retry without an edit, release the half-visible front ghost only after delivery and verify cleanup, retargeting and idle. |
| T0555 (partial) | [Late font on a refused deadline (§159)](partial-coverage.md): Retry after publishing Lobster alone and alongside a new padded root, viewport and scale. Compare fresh unanimated pixels and inverse picks, identical bounds with new glyphs and pinned old output. |
| T0421, T0422, T0424, T0426, T0428, T0431 (partial) | [Unmeasured fill retargets (§160)](partial-coverage.md): Distinguish refused and coalesced reversals, cancellation, retry and deadline reoffer. Verify the running interval, installed source and first-display timing, not acceptance-time progress. |
| T0429 (partial) | [Identical regular remount versus replacement (§161)](partial-coverage.md): Remount the exact same keyframes and verify the new attachment and independent first display through release. Compare unchanged, refused and displayed controls. See T0427 below for uninstalled replacement reversals. |
| T0427, T0549 (partial) | [Undisplayed regular reversals (§162)](partial-coverage.md): Restore the displayed phase before a new table appears, including after entrance, across repeated unshown edits, refits and independent changes. Displayed replacements, withdrawal and remount still restart. |
| T0434, T0525 (partial) | [Refused edited fills in motion and at release (§163)](partial-coverage.md): Keep installed pixels and local picks across failed computation and lost output. Retry the accepted ink or weighted edit without resubmitting; only the new run awaits a first display. |
| T0430, T0548 (partial) | [First delivery of a retried handoff (§164)](partial-coverage.md): Resubmit the same pending targets at the release. A refused layout and dropped release leave the entrance reader intact. Immediate and delayed deliveries start both changes and the regular successor together. |
| T0550, T0551, T0552 (partial) | [Cold and withdrawn regular handoffs (§165)](partial-coverage.md): Check second-segment sampling and bounded pass work over 499 and 1000 missed repeats. Withdrawing a pending pixel successor frees its declaration after collection and rejects stale release authority; entrance receipts expire while earlier pixels replay. |
| T0471, T0472, T0473, T0478, T0483 (partial) | [Dependent parent intervals and lost drawing (§166)](partial-coverage.md): Reject real delivery in a later pixel segment with and without a prior sample, in a mixed interval and at release inside a looping pixel wrapper. Verify parent, child and residual charges on retry without recreating mutable forecast witnesses. |
| T0514, T0515 (partial) | [Joint inputs at mixed release (§169)](partial-coverage.md): Fail preflight with changed padding, viewport and scale or a toggled adjacent scroll port. Retry with current allocations and port membership, preserving the earlier drawing and original loop deadline. |
| T0508 (partial) | [Coupled cancellation (§170)](partial-coverage.md): Withdraw the last moving finite peer to a fixed charge. The other finite owner still eases over the original remaining hold interval, then follows the residual through the loop reset. |
| T0376, T0377, T0378 (partial) | [Local arrival and Nearby clocks (§171)](partial-coverage.md): Join and cancel finite movers beside independent ordinary and escaping clocks. Reassign a slot, remount its host, and check both geometry and actual ticking membership through the different deadlines. |
| T0458, T0459 (partial) | [Measured retry and dual natural admission (§172)](partial-coverage.md): Verify one measured run survives lost delivery through release under first-install timing. Explicitly refuse two content targets at mount and during a two-literal transition at three scales without disturbing it. |
| T0544, T0545 (partial) | [Unfunded handoff before and after delivery (§173)](partial-coverage.md): Test actual refusal at a completed entrance, after sealing and between acknowledgement and retirement. Preserve the same ready group and release point through exhaustion; verify independent deadlines. |
| T0399, T0588 (partial) | [Equal width and structural source compatibility (§174)](partial-coverage.md): Only a plain pixel source can arm a new pixel change during the move. Refuse equal visible running and capped shares in either record order without moving either cell or cancelling a second running owner. |
| T0406, T0523, T0528, T0529 (partial) | [Equal endpoints, distinct residuals (§175)](partial-coverage.md): Refuse and retry weighted regular and change releases across paint, budget, weight and topology edits. Equal red widths must preserve different blue residual charges and local routes through retirement. |
| T0553 (partial) | [Four length owners and endpoints (§176)](partial-coverage.md): Enumerate 408 lane configurations, including a changing literal control. For every admitted pair compare quarter samples, residual allocation, pinned replay and all main-axis local picks with cold literal controls, excluding ghost routes. |
| T0559, T0560 (partial) | [Foreign reset and forecast owner matrix (§177)](partial-coverage.md): Check all four owner sites, both axes and three scales against parent resets and peer forecasts. Fail each admitted boundary and verify the resulting local routes, clear tail and surviving clock on retry. |
| T0489, T0535 (partial) | [Natural and dependent releases (§178)](partial-coverage.md): Lose the terminal drawing at equal natural and literal parent extents with different child splits. Separately check a dependent release with coincident or staggered clocks, then recover against cold native geometry, pixels and picks. |
| T0137 (partial) | [Coalesced screenshot requests (§§179–180)](partial-coverage.md): Serve overlapping pixel and PNG readers without public busy errors. Eight matching requests shared one installed read while the earlier pin retained its own pixels. Check independent timeouts, excess demand, shutdown, and private Wayland raster, OpenGL and Vulkan. |
| T0148 (partial) | [Automatic Wayland selection (§§181–182)](partial-coverage.md): Omitted and automatic API requests select Vulkan, OpenGL or CPU raster in that order. Four matched builds, unavailable-driver controls, actual installed pixels and explicit dispatch checked; fatal validation errors do not fall through. |
| T0168 (partial) | [macOS host admission (§183)](partial-coverage.md): Public GL and explicit raster presentation requests raise before connecting or consuming a host request. A Unix socket peer verified the actual client handshake and uninterrupted automatic, Metal and raster tags, not Darwin rendering. |
| T0160 (partial) | [Headless GPU drawing and DMA-BUF export (§§184–186)](partial-coverage.md): Binary and PRIME output on standalone GL and Vulkan, strict requests, hardware auto priority, installed captures and four live producer/consumer pairs. |
| T0761 (partial) | [Right-aligned text under a live loop (§188)](partial-coverage.md): Placement moves the label and its local pick without measurement, new glyph queries or strike replacement. Both public contracts exclude direct alignment keys. |
| T0700 (partial) | [Isolated endpoint charges (§189)](partial-coverage.md): Read-only allocation ignores a 999→800 loop before layout and across reset. An alternate 50px cap leaves 550px under D6; the live scene and clock are untouched. |
| T0335 (partial) | [Viewport-owned change release (§§190–191)](partial-coverage.md): Weighted root Row and Column changes keep their clock on resize, release to 600/200 at exactly 1s and drain. Real edits use installed geometry even alongside a resize. |
| T0392 (partial) | [Base ink during the joint hold (§194)](partial-coverage.md): Release opacity to 0.25 while keeping the 300px entrance allocation beside a growing finite sibling. Check retry, pinned ink and hits, quiet release, and idle reallocation on both axes. |
| T0370 (partial) | [Sequential transform ownership (§§195,197–198)](partial-coverage.md): `tree/tests/motion/transforms.rs` checks scale and rotation, both directions, nonidentity first keys, retries and shared fill. No opposite writes during the active entrance; release uses the authored jump, not the extra historical sibling delay. |
| T0543 (partial) | [Checked motion generations (§199)](partial-coverage.md): `tree/tests/motion/sidebar/replacements.rs::exhausted_motion_generations_cannot_prepare_or_replace_a_live_run` verifies the last two real motion receipts, repeated failure before publication, pinned pixels, local hits and original deadline. |
| T0493, T0505 (partial) | [Joint symbolic axes (§201)](partial-coverage.md): `tree/tests/motion/box_keys.rs` checks both dimensions before and after the parent or child releases, including upward content, sibling order, missed reset and ordinary ink and picks. |
| T0492 (partial) | [Weighted foreign release (§202)](partial-coverage.md): `motion/viewport/boundaries.rs` checks both outer charges and the completed inner split across a missed reset, scale and sibling order. |
| T0503 (partial) | [Two foreign loop clocks (§203)](partial-coverage.md): `motion/feedback/several.rs` checks the joint finite release, exact residual, independent resets and one bounded solve through 2,001.1s. |
| T0516 (partial) | [Imposed rail widths (§204)](partial-coverage.md): `tests/slider.rs` and public three-slot Slider controls verify actual rail extents, inverse hits and finite retirement while the parent and sibling loop. |
| T0512, T0518 (partial) | [Projected mixed inputs (§205)](partial-coverage.md): `motion/feedback.rs` checks independent finite interpolation and actual projected charges on both axes with a moving parent, scale and rotation, and a numeric cross field on the loop. |
| T0511, T0517 (partial) | [Content under a width loop (§206)](partial-coverage.md): `motion/reflow.rs` verifies one installed height run through changing line counts, a stable Column target, reset and detached first poses. |
| T0513 (partial) | [Failed reflow receipts (§207)](partial-coverage.md): `motion/reflow.rs` rejects a malformed dependency, refuses layout and drops a measured drawing before checking the original height receipt, installed hits and retry deadline. |

These 575 cases move to **Witness**: 1004 witnessed, 3 partial, 0 gaps, 58 changed, 122 retired (including the separate dispositions below).

**T0547 moves from Partial to Changed.** [The installed entrance handoff (§193)](partial-coverage.md) starts all fields of `animate` at the owner’s own installed release. [Fixed-clock checks](../native/emerge_skia/src/tree/tests/motion/enter.rs) distinguish a common start from both legacy split clocks and waiting for the slower sibling.

**T0432 moves from Partial to Changed.** **T0433 moves from Partial to Changed.** [The shared entrance change regression (§196)](partial-coverage.md) checks both axes, ordinary pixels and picks, independent policies and a failed layout plus discarded release. Unlike [the historical split (§192)](partial-coverage.md), neither change starts until the owner’s release is installed. A retry at 1.25s starts both there; the peer still finishes at 2s. See `tree/tests/motion/enter.rs::a_fill_entrance_starts_size_and_alpha_changes_at_the_same_installation` and `live_length_change_test.exs`.


**T0578 moves from Partial to Changed.** [The simultaneous-axis move (§201)](partial-coverage.md) refits both offers at elapsed phase rather than freezing both installed dimensions at the first opportunity after moving. Same final size and deadline.

**T0519 moves from Partial to Changed.** [The four-key regression (§208)](partial-coverage.md) restores both driver axes and both change owners. [Fixed-clock checks](../native/emerge_skia/src/tree/tests/motion/reflow.rs) distinguish a failed 2.25s attempt from the installed 2.4s retry. The 800ms change finishes at 3.2s, not 3.05s. The regular driver keeps its own phase; withdrawing it at 3.1s does not cancel the change.

**Deferred drawing optimizations (still Partial):** T0252, T0253 and T0256 have [pixel, hit and replay measurements (§§63–64)](partial-coverage.md). The zero-layer performance requirements are parked for future multi-layer rendering work. Keep the overlapping-glyph correctness control regardless of strategy.

**T0412 moves from Partial to Changed.** [Continuous parent growth (§§129–130)](partial-coverage.md): the completed sibling follows its current joint share, not a second easing interval. [Both axes and sampling schedules](../native/emerge_skia/src/tree/tests/motion/adjacent.rs) check monotonic growth, exact sizes, pixels and local picks. Real resize edits still preserve the remaining interval.

**T0486 moves from Partial to Changed.** **T0491 moves from Partial to Changed.** [Parent loop resets (§§167–168)](partial-coverage.md): a finite child uses its own phase and the current pixel or mixed parent offer, not the last sampled offer. [The regression](../native/emerge_skia/src/tree/tests/motion/viewport/boundaries.rs) checks the split and inverse picks across both axes and skipped samples.

**T0279 moves from Partial to Retired.** **T0280 moves from Partial to Retired.** **T0281 moves from Partial to Retired.** [Template reachability (§187)](partial-coverage.md): the old tests constructed private primitive combinations excluded by both public DSLs and the old scene builder. Repeated backgrounds receive no tint; PNG passed as SVG fails rather than entering the raster tint profiler. Matched rejection, wrong-source pixels and atomic admission are tested.

## Findings at the audited revision

Of **1,187 removed tests**, **1,068** have an observable part. For **589** of those I found only partial coverage or no targeted check. Several tests defend the same behavior; these numbers count old test functions, **not** unique requirements, failing tests or percentages of parity.

| What the old test checks | Witness | Partial | Gap | Changed | Retired | Total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Behavior: externally visible result or contract | 320 | 286 | 23 | 30 | 0 | 659 |
| Mixed: useful result plus private mechanism | 109 | 268 | 12 | 20 | 0 | 409 |
| Internal: old mechanism only | 0 | 0 | 0 | 0 | 119 | 119 |
| **All** | **429** | **554** | **35** | **50** | **119** | **1,187** |

- **Witness** means a retained test exercises the key outcome, not necessarily every old fixture or every backend. **Partial** means the cited tests cover a component or a neighboring case; the note identifies what to add. **Gap** means no automated check found for the distinguishing assertion, even if a related test is linked.
- **Changed** means the old oracle is not the retained contract. Test the replacement, including refusals. It does **not** mean every new case is covered. **Retired** means no old assertion to port. Private costs such as cache hits may still motivate a different retained performance gate.
- The numbered inventory below groups tests by **old source file and assertion**, not by similar names. Each `T` number names exactly one removed test; `L` is the line of `#[test]` on `main`. Search by number or complete function name. Linked `D` numbers give the relevant decision, not a claim that the guide specifies every detail. Where no decision governs a case (for example DRM power), none is invented. Witness links go to **retained** Rust or ExUnit test declarations; line numbers are as of the retained revision. A single link may represent a parameterized family. Stage, build, hardware and OS conditions still apply.

## Regression queue

### Cases without a targeted check

All 35 tests marked **Gap** at the audited revision are represented here. Rows marked **Covered since audit** are complete. Start with a small deterministic regression, not a copy of the old harness. Where the accepted feature set is narrower, separately assert the refusal and the unchanged last good frame.

| Priority and old IDs | Test to add | How to tell it failed |
| --- | --- | --- |
| 1 · [T0418](exit-policy-at-removal.md) | Remove after changing a 1 s exit to 2 s, and again after clearing the policy, while the newest paint is held back. [D5] [D29] | **Covered since audit:** the installed card shrinks over the new duration or disappears immediately. No ghost pointer, focus or editor route. |
| 1 · [T0565, T0573, T0584](motion-across-moves.md) | Move a running float or decorated inline across its deadline. Separately combine reparenting with a file completion, editor prediction, scroll, viewport and scale. Fail one handoff, retry, then cut. [D2] [D5] [D14] [D15] [D29] [D31] | **Covered since audit:** Lost handoffs do not restart clocks or change pinned readers. Direct Paragraph width policy refuses atomically; the supported El wrapper reflows its decorated lines. |
| 1 · [T0953–T0955](assets-wrap-resize.md) | Rebuild the demo Assets fixture with weather and SVG cards. Compare fresh narrow, wide, wide→narrow and undo. [D6] [D7] | **Covered since audit:** Both sections rewrap and undo like cold mounts, including the 748 px panel control. |
| 1 · [T1117–T1118, T1135, T1150–T1151](slider-overflow.md) | Focus a Slider inside nested padding and a scrollport. Move it while its SVG thumb resolves. Compare first draw, replay and scroll. [D20] [D25] [D27] | **Covered since audit:** Thumb and focus glows escape the ordinary slot, not the port. The ready SVG covers both tracks through a drag. |
| 1 · [T1127](todo-placeholder.md) | Put the Todo placeholder behind an empty editor. Focus, enter text, clear and scroll away/back. [D26] [D28] | **Covered since audit:** The hint returns with identical ink; the transparent editor wins clicks and keeps focus. |
| 1 · T1054, T1059–T1060 | Gate the file worker. Compare fast success, stalled pending, failure and replacement for an Image and a rounded file background. [D16] [D21] | **Covered since audit:** check before/at 100 ms, cancel on completion/removal and inspect transparent corners. Never wait for a real slow disk to choose the phase. |
| 2 · [T0064, T0089, T0122](input-boundaries.md) | Cross drag slop with no eligible scroller then return; mount two autofocus candidates together; press Backspace at scalar zero without selection. [D5] [D28] | **Covered since audit:** Mouse return survives without a pan target. The first new editor wins a tie, and Backspace at zero leaves the caret and text untouched. |
| 2 · [T0871–T0872, T0900, T1015, T1164](paragraph-boundaries.md) | Split runs at leading spaces, use U+200B around spaces and alone, and toggle inherited strike on a wrapped paragraph. Leave a control label unstyled. [D13] [D14] | **Covered since audit:** Anchors preserve the indent and blank line. Split and joined phrases wrap alike. All three continuations gain and lose a rule; default text has black interior pixels. |
| 2 · [T0192–T0193, T0289–T0292, T1074](fractional-clips-and-borders.md) | Compare one fractional clip with the same clip twice, rectangular and rounded. Draw translucent asymmetric borders, bottom-only and width-without-color. [D25] | **Covered since audit:** Repeated clips preserve coverage without merging different radii, planes or image padding. Border alpha and child insets pass. |
| 2 · [T0271](image-fit-boundaries.md) | Try zero source or destination extent, negative values and nonfinite coordinates at the lowest supported boundary. [D23] | **Covered since audit:** Invalid sources fail before fitting. Empty slots draw nothing. Rejected geometry preserves the accepted pixels, picks and neighbor. |
| 2 · [T0135, T0165](raster-renderer-info.md) | Check renderer info on non-Vulkan sessions and raster presentation capabilities in a Vulkan-only Wayland build. [D8] | **Covered since audit:** Both session reports agree after a frame. Wayland rejects explicit GPU upload before connecting. |
| Covered since audit · T0132 | Close a reporting interval with a pending GPU sample, then drain it. | Do not log a spurious zero or count a sample twice. Host submission/import timing cannot prove this. |

### Partial coverage with high regression risk

1. **Installed state across interruptions** (T0325–T0338, T0366–T0367, T0421–T0453, T0514–T0560). Drive A→B→A with and without a displayed B, then B→C while the B handoff is stalled. Read the actual old capture, callbacks, edit authority and clock start before and after each release. A valid older sealed B need not be cancelled merely because C was accepted. Use [stage isolation](../test/emerge_skia/stage_isolation_test.exs), not mutable preparation guards. [D5] [D31]
2. **Sibling clocks and moving goals** (T0375–T0417, T0455–T0519, T0561–T0596). Sample just before, at and after another owner's hold, withdrawal, loop reset or viewport change; try a sparse schedule that skips the boundary. Check resolved sibling pixels, passive residual, easing and the first ordinary terminal frame. Repeat with a newly bound image and font. Use [pool comparisons](checkpoints/animation/pool-reference.md) and [ordinary layout controls](general-animation.md). [D6] [D30] [D31]
3. **Stationary input and late echoes** (T0026–T0056, T0060–T0129, T0173–T0175, T0988–T0993, T1018–T1031, T1183–T1185). Probe a still pointer during transformed overlay growth, nested pan at an edge, listener withdrawal with identical pixels and a delayed editor/Slider echo. For multiline text, check every edited prefix, not only final glyphs. Main's unit-width `a abc de` at width 4 breaks as `a `, `abc `, `de` with starts 0, 2, 6. Check Unicode scalar stops against hit positions. [D5] [D26] [D27] [D28]
4. **Warm invalidation without false equivalence** (T0194–T0246, T0700–T0811, T1040–T1049). Pair cold pixels and points with retained observations of actual work. Change one variable at a time: clip only, asset generation only, listener only, scroll only, then media only. Reopen an offscreen branch. A clean static sibling should not be remeasured; video must still change. Use [retained work gates](retained-layout-work.md) and the [camera checkpoint](checkpoints/video/camera_slider.exs). [D1] [D4] [D5]
5. **Shutdown and feature combinations** (T0131–T0172, T0321–T0344). Exercise busy channels, capture timeout, multiple waiters, failed setup, pending assets and stop. Assert ownership and completion rather than thread names. Test feature selection separately from real devices, and require an authorized seat for physical DRM. [API boundaries](api-parity.md) · [D8] [D9]

### Differences not to turn back into old expectations

- **Allocation and clipping:** static caps/floors redistribute actual remaining space. In a 600-pixel lane, a 50 cap and an uncapped peer produce 50/550, not 50/300. Animated min/max expressions are not static bounds. An El offer is not an implicit linear-container clip. [D6] [D7] [D25]
- **Order:** physical x order, float-first processing and pointer hit order are not alternative declaration orders. Assert overlap colors and callbacks together; Tab has its own declaration-order traversal. [D11] [D14] [D15] [D26] [D28]
- **Transactions and motion:** one replacement is atomic. An accepted absence ends an occurrence. Preserve independent parent/child clocks; do not reinstate ancestor reservations of a descendant's future size, a second layout evaluator or a cache of private receipt identities. [D2] [D3] [D5] [D29] [D31]
- **Assets and presentation:** use authorized sources, not logged cache IDs or size-specific SVG bitmaps. Distinguish a missing feature from D8's narrow hardware-startup rule, and do not generalize it to other outputs. No physical scanout claim follows from a successful capture. [D8] [D18] [D20] [D21]

### Small cross-version checks

Separate Linux test VMs with matching native libraries ran nine 120×60 detached RGBA scenes three times per revision. Compared the bytes, not just image hashes. These are one-off controls, **not** new permanent tests:

| Probe via `EmergeSkia.TreeRenderer.render_to_pixels/3`, `asset_mode: :snapshot`, `otp_app: :emerge` | Observation |
| --- | --- |
| T1054 · fixed full-size Image, missing logical `missing-queuetest.png` | `main`: 0 nontransparent pixels. Retained: 48, first occupied x = 50. Only this scene differed. `main`'s `assets.rs` sets a 100 ms delay; retained [pending draw](../native/emerge_skia/src/tree/paint/image.rs) emits three dots. This does **not** establish live delivery timing. |
| T1074 · empty full-size El with width-2 border, then explicit red | Both: 0 nontransparent pixels without color, 704 with red. |
| T1164 · `Default` at 24 on white | Both: 211 opaque black pixels. |
| T0871–T0872 · `X` alone, then U+200B-space-U+200B-U+200B-space-U+200B followed by `X` and U+200B, then an anchor-only paragraph above a red marker | Both: first ink moved from x = 0 to 9 at y = 4; marker began at y = 19. Use relative advances for other fonts, not the legacy mock's absolute 16. |
| T0900 · `Hello`, ` World`, ` End` versus `Hello World End` in one run | Identical on both builds at this width. Still need boundary widths. |

## How the inventory was checked

Count literal Rust `#[test]` declarations in tracked `.rs` files, including integration, ignored and feature-gated source. For each, take the following function identifier, path and attribute line. Identifiers were unique within each revision. Subtract by identifier across paths, not by deleted files or diff minus-lines. Thus a rename is reviewed, but an unchanged name with a modified body is outside the deleted-name inventory. There were **1,885** on `main`, **1,511** here, **698** names in common and **813** new names. The removal at `2ac28f1` accounts for 1,141 of the 1,187; the other 46 are T0015 and T0131–T0175. This is a comparison of endpoints, not all transient branch tests, doctests or generated cases.

```sh
git grep -h -F '#[test]' 1807828 -- '*.rs' | wc -l
git grep -h -F '#[test]' 3cfc54b -- '*.rs' | wc -l
# Example: inspect original assertions, not a same-named current module.
git show 1807828:native/emerge_skia/src/tree/layout/tests/row_column.rs | less
cd native/emerge_skia
cargo test --lib --offline --no-default-features --features wayland-all,drm-all -- --list
```

**Source presence is not coverage.** The combined Linux library listed 894 tests, including all 304 distinct Rust witnesses cited here, but only 99 of the 698 common names. The rest include other crates, targets and unlinked legacy code; this is **not** another 599 confirmed deletions. For example `events/runtime.rs` and `runtime/tree_actor/tests/backpressure.rs` still contain tests, but their old runtime is not the [retained library](../native/emerge_skia/src/lib.rs). In particular `loading_indicator_deadline_is_one_shot_and_frozen_per_preparation` in `assets/tests.rs` did not appear in that list. Do not count it against T1054. The 292 ExUnit links point to source declarations, not expanded case counts. Listing tests is not running them; no blanket claim about gated tests passing is implied.

## Inventory by source

| Area | IDs | Witness | Partial | Gap | Changed | Retired |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| [Harness and grayscale](#harness-and-grayscale) | T0001–T0015 | 1 | 7 | 0 | 0 | 7 |
| [Listeners and gestures](#listeners-and-gestures) | T0016–T0130 | 41 | 68 | 3 | 1 | 2 |
| [Session and presenter contracts](#session-and-presenter-contracts) | T0131–T0175 | 8 | 32 | 3 | 1 | 1 |
| [Renderer and image resources](#renderer-and-image-resources) | T0176–T0320 | 34 | 66 | 7 | 3 | 35 |
| [Live tree updates](#live-tree-updates) | T0321–T0344 | 6 | 16 | 0 | 1 | 1 |
| [Animation and lifecycle](#animation-and-lifecycle) | T0345–T0596 | 58 | 155 | 4 | 12 | 23 |
| [Declarations and invalidation](#declarations-and-invalidation) | T0597–T0699 | 48 | 29 | 0 | 11 | 15 |
| [Projection and retained work](#projection-and-retained-work) | T0700–T0827 | 40 | 64 | 0 | 10 | 14 |
| [Layout and reflow](#layout-and-reflow) | T0828–T0993 | 110 | 40 | 6 | 6 | 4 |
| [Patch and ownership](#patch-and-ownership) | T0994–T1039 | 25 | 13 | 1 | 0 | 7 |
| [Painting and interaction geometry](#painting-and-interaction-geometry) | T1040–T1187 | 58 | 64 | 11 | 5 | 10 |

Within a source, each bold finding applies to the indented tests beneath it. The links after the decision numbers are witness files and lines, not additional removed tests. To find the old file, prefix the heading with `native/emerge_skia/`.

### Harness and grayscale

#### `tests/benchmark_fixtures.rs`

- **Retired · Internal** — [D3]\
  v9 benchmark corpus decodes; regenerate fixtures, not a v9 reader.
  - T0001 L6 `benchmark_fixtures_decode`

#### `tests/borders_cache_benchmark.rs`

- **Partial · Mixed** — [D31] · [live_animation_hover_test.exs:53][we621] · [materials.rs:37][w631]\
  Benchmark must see every moving region and unchanged nonblank detail. Add independent region probes over a cycle; do not port its recipe counters.
  - T0002 L9 `viewport_tracks_animated_geometry_and_keeps_a_static_recipe_visible`
  - T0009 L193 `visible_animation_with_static_painted_detail_passes`
  - T0010 L198 `frozen_or_offscreen_animation_fails_coverage`
  - T0011 L204 `one_frozen_card_is_not_hidden_by_the_other_regions`
  - T0012 L212 `changing_static_content_fails_coverage`
  - T0013 L220 `blank_static_background_does_not_count_as_a_recipe`
  - T0014 L230 `selected_fixture_has_real_animated_pixels_and_static_detail`
- **Retired · Internal** — [D1]\
  Benchmark warmup, churn, hit and zero-budget accounting for the removed payload cache.
  - T0003 L69 `default_budget_waits_for_a_complete_steady_cycle_not_two_warmup_frames`
  - T0004 L103 `warmup_bound_scales_with_small_payload_budgets`
  - T0005 L121 `intermittent_churn_cannot_hide_at_the_animation_cycle_boundary`
  - T0006 L138 `bypasses_without_real_hits_are_not_steady_cache_coverage`
  - T0007 L147 `zero_budget_fails_instead_of_dividing_by_zero_or_waiting_forever`
  - T0008 L153 `steady_checks_preserve_strict_limits_and_reject_failure_counters`

#### `src/backend/headless/output.rs`

- **Witness · Behavior** — [D16] · [output.rs:297][w63] · [headless_grayscale_test.exs:127][we548]\
  Protected texels neither receive nor send error. The stronger replacement also checks a two-pixel hop.
  - T0015 L524 `atkinson_does_not_cross_protected_pixels`

### Listeners and gestures

#### `src/events/registry_builder.rs`

- **Retired · Internal** — [D1]\
  Registry mount storage, sharing and walk counts are not the retained cost model.
  - T0016 L9160 `native_listener_mount_index_is_sparse_shared_and_released`
- **Partial · Mixed** — [D1] · [D5] · [recordings.rs:670][w894] · [visibility.rs:195][w898]\
  Warm and cold targets must agree after editing a parent above an unchanged subtree. Do not prescribe visits to the old registry.
  - T0017 L9503 `cached_deep_child_registry_rebuild_skips_descendant_walk`
- **Partial · Mixed** — [D1] · [D26] · [publication.rs:4][w805] · [nearby_layers_test.exs:289][we723]\
  Change a descendant listener under a warm unchanged ancestor, including an escaped panel. Check final winners, not fallback counts.
  - T0018 L9589 `cached_registry_rebuild_dirty_child_ignores_stale_affects_flag`
  - T0019 L9692 `cached_registry_rebuild_handles_escape_nearby_mounts_without_global_fallback`
- **Partial · Mixed** — [D5] · [D16] · [tests.rs:293][w367] · [regular_transforms_test.exs:33][we791]\
  Distinguish culled/clipped listeners from alpha zero, which must remain clickable.
  - T0020 L10130 `listeners_for_element_returns_empty_for_invisible_nodes`
- **Witness · Mixed** — [D5] · [interaction_styles_test.exs:49][we581]\
  Passive decoration must not acquire interaction by being painted.
  - T0021 L10139 `listeners_for_element_returns_empty_when_interaction_missing`
- **Witness · Mixed** — [D5] · [mouse_listeners_test.exs:23][we685] · [wayland_input_protocol_test.exs:598][we1066]\
  Observe actual pointer callbacks rather than constructed listener slots.
  - T0022 L10148 `listeners_for_element_builds_primary_pointer_listeners`
- **Witness · Behavior** — [D5] · [D25] · [slider_input_test.exs:24][we862] · [slider_input_test.exs:125][we865] · [slider_input_test.exs:163][we866]\
  Check installed travel, immediate press/drag and focused custom-before-built-in keys.
  - T0023 L10220 `listeners_for_element_slider_press_sets_value_and_starts_drag`
  - T0024 L10285 `listeners_for_element_focused_slider_keys_update_value`
  - T0025 L10347 `listeners_for_element_slider_user_key_binding_precedes_builtin_key`
  - T0034 L10689 `slider_pointer_value_uses_layout_rotated_render_frame_geometry`
- **Partial · Mixed** — [D5] · [interaction_styles_test.exs:10][we580] · [interaction_styles_test.exs:49][we581] · [mouse_listeners_test.exs:47][we686] · [mouse_listeners_test.exs:145][we689]\
  Styles and boundary callbacks have witnesses. Add event-only leave plus cursor restoration inside a passive child.
  - T0026 L10388 `listeners_for_element_builds_inside_listener_when_hover_inactive`
  - T0027 L10432 `listeners_for_element_builds_leave_listener_when_hover_active`
  - T0028 L10470 `listeners_for_element_event_only_hover_tracks_active_for_leave`
  - T0029 L10512 `listeners_for_element_hover_style_without_mouse_move_still_activates_inside`
  - T0030 L10551 `listeners_for_element_active_hover_keeps_inside_listener_for_default_cursor`
  - T0031 L10570 `listeners_for_element_event_only_leave_emits_event_and_clears_hover_active`
- **Witness · Behavior** — [D5] · [D25] · [raster_images_test.exs:139][we771] · [scrolling_test.exs:144][we837]\
  Turn and clip actual geometry before accepting a point, not just its bounding box.
  - T0032 L10617 `pointer_matchers_respect_clipped_rounded_interaction`
  - T0033 L10638 `registry_hit_testing_uses_layout_rotate_inverse_geometry`
- **Partial · Behavior** — [D25] · [D26] · [nearby.rs:213][w774]\
  Repeat the escaped-hit probe with the turned host at the viewport root.
  - T0035 L10767 `registry_hit_testing_keeps_root_rotated_nearby_reachable`
- **Retired · Internal** — [D1]\
  Internal matcher discriminant equality.
  - T0036 L10819 `matcher_kind_uses_variant_identity_only`
- **Partial · Mixed** — [D5] · [interaction_styles_test.exs:10][we580] · [interaction_styles_test.exs:243][we588] · [mouse_listeners_test.exs:23][we685] · [wayland_input_protocol_test.exs:571][we1065]\
  Check a co-located style, down, click and press through outside release; assert user callback order and no stuck pressed ink.
  - T0037 L10844 `listeners_for_element_mouse_down_style_inactive_adds_press_activate`
  - T0038 L10887 `listeners_for_element_merges_mouse_down_event_and_style_into_single_press_listener`
  - T0039 L10938 `listeners_for_element_merges_press_slot_actions_in_builder_order`
  - T0040 L11007 `listeners_for_element_mouse_down_style_active_adds_release_and_leave_clear`
  - T0041 L11070 `registry_for_elements_keeps_mouse_up_targeted_and_mouse_down_clear_anywhere`
- **Witness · Behavior** — [D26] · [nearby_layers_test.exs:57][we719] · [nearby_layers_test.exs:289][we723] · [scrolling_test.exs:232][we839]\
  Panels block through-clicks only inside the exposed front surface; children take precedence, ancestor layers win.
  - T0042 L11118 `registry_for_elements_front_nearby_blocker_suppresses_underlying_mouse_down`
  - T0043 L11189 `registry_for_elements_front_nearby_real_listener_precedes_blocker`
  - T0044 L11249 `registry_for_elements_clip_nearby_clips_escape_overlay_interaction`
  - T0045 L11295 `registry_for_elements_earlier_child_escape_beats_later_normal_sibling`
  - T0046 L11369 `registry_for_elements_ancestor_in_front_beats_descendant_below`
- **Changed · Behavior** — [D26] · [D28] · [scroll_inputs_test.exs:78][we821] · [navigation.rs:3][w883]\
  Do not restore paint-order Tab traversal. Pin declaration order against opposite escape stacking in one fixture.
  - T0047 L11447 `registry_for_elements_focus_order_follows_paint_order_with_escape_overlay`
- **Partial · Behavior** — [D5] · [D26] · [mouse_listeners_test.exs:100][we688] · [interaction_styles_test.exs:264][we589]\
  Add mouse-move and hover counters through nested front wrappers and an otherwise empty blocker; click alone is insufficient.
  - T0048 L11549 `registry_for_elements_front_nearby_blocker_suppresses_underlying_mouse_move`
  - T0049 L11609 `registry_for_elements_front_nearby_real_move_listener_precedes_root_blocker`
  - T0051 L11738 `registry_for_elements_in_front_descendant_blocker_does_not_beat_overlay_hover_listener`
  - T0052 L11797 `registry_for_elements_nested_overlay_wrapper_does_not_beat_target_hover_listener`
- **Partial · Behavior** — [D5] · [D26] · [D31] · [live_animation_hover_test.exs:53][we621] · [live_animation_hover_test.exs:87][we624] · [stage_isolation_test.exs:1988][we914]\
  Probe the moving/growing front edge just outside its first width at exact installed samples, including rejection. No separate registry rebuild path.
  - T0050 L11665 `registry_for_elements_in_front_overlay_matches_right_of_initial_position`
  - T0053 L11870 `sampled_hit_case_layout_registry_matches_expected_winners`
  - T0054 L11876 `animated_in_front_overlay_matches_points_right_of_initial_position_after_growth`
  - T0055 L11914 `sampled_hit_case_render_rebuild_registry_matches_expected_winners`
  - T0056 L11920 `render_event_rebuild_matches_points_right_of_initial_position_after_growth`
- **Witness · Mixed** — [D28] · [scroll_inputs_test.exs:254][we826] · [scrolling_test.exs:95][we835]\
  Press candidates can become drag/pan/swipe with no click subscription. Do not prescribe tracker counts.
  - T0057 L11958 `listeners_for_element_on_click_starts_click_and_drag_trackers`
  - T0058 L12017 `listeners_for_scrollable_element_start_drag_tracker_without_click_handlers`
  - T0059 L12063 `runtime_listeners_for_overlay_orders_runtime_followups_before_release_followup`
  - T0067 L12581 `listeners_for_element_on_swipe_starts_drag_tracker_without_click_press_tracker`
  - T0075 L13130 `listeners_for_element_on_press_starts_pointer_press_and_drag_trackers`
- **Partial · Mixed** — [D5] · [D28] · [mouse_listeners_test.exs:23][we685] · [scrolling_test.exs:95][we835] · [stage_isolation_test.exs:1714][we905]\
  Verify mouse-up exactly once alongside click/press or after drag suppression and listener withdrawal mid-press.
  - T0060 L12125 `compose_combined_registry_click_release_followup_redispatches_base_release`
  - T0061 L12183 `compose_combined_registry_drops_click_followup_when_source_listener_missing`
  - T0062 L12228 `compose_combined_registry_on_press_release_includes_base_mouse_down_clear`
  - T0063 L12290 `compose_combined_registry_drag_active_release_precedes_and_suppresses_click_followup`
- **Gap · Behavior** — [D28]\
  Beyond threshold with no eligible pan, main cleared only the drag candidate. Test return and release on the original click target versus a real pan and compare mouse with touch.
  - T0064 L12349 `compose_combined_registry_drag_candidate_threshold_without_scroll_match_clears_drag_only`
- **Partial · Behavior** — [D25] · [D28] · [scrolling_test.exs:95][we835] · [scroll_inputs_test.exs:468][we832]\
  Also assert the turned single-axis local pan delta before momentum.
  - T0065 L12401 `compose_combined_registry_drag_candidate_threshold_promotes_drag_when_scroll_matches`
  - T0066 L12467 `compose_combined_registry_drag_scroll_uses_rotated_local_axis`
- **Witness · Behavior** — [D28] · [scroll_inputs_test.exs:254][we826] · [scroll_inputs_test.exs:288][we827] · [scroll_inputs_test.exs:333][we828]\
  Diagonal intent waits; the eligible swipe or orthogonal parent pan wins exclusively.
  - T0068 L12637 `compose_combined_registry_drag_candidate_threshold_starts_swipe_when_enabled`
  - T0069 L12696 `compose_combined_registry_drag_candidate_threshold_waits_for_clear_axis_intent`
  - T0070 L12760 `compose_combined_registry_drag_candidate_threshold_prefers_horizontal_swipe_over_vertical_parent_scroll`
  - T0071 L12849 `compose_combined_registry_drag_candidate_threshold_prefers_vertical_parent_scroll_over_horizontal_swipe`
- **Partial · Behavior** — [D28] · [scroll_inputs_test.exs:254][we826]\
  Check release with large off-axis drift, below-distance reversal, mouse-up ordering and the locked direction/payload.
  - T0072 L12941 `compose_combined_registry_swipe_release_emits_direction_and_base_mouse_up`
  - T0073 L13009 `compose_combined_registry_swipe_release_uses_locked_axis_even_with_large_off_axis_delta`
  - T0074 L13072 `compose_combined_registry_swipe_release_ignores_short_locked_axis_displacement`
- **Witness · Behavior** — [D28] · [focused_keys_test.exs:57][we520] · [scroll_inputs_test.exs:78][we821]\
  Enter and focused bindings must affect only the current stop.
  - T0076 L13204 `listeners_for_element_on_press_focused_adds_key_enter_listener`
  - T0077 L13237 `listeners_for_element_on_press_not_focused_omits_key_enter_listener`
  - T0080 L13396 `listeners_for_element_focused_key_bindings_emit_key_events`
  - T0082 L13533 `listeners_for_element_unfocused_key_bindings_are_omitted`
- **Witness · Mixed** — [D28] · [virtual_keys_test.exs:52][we1049] · [wayland_input_protocol_test.exs:392][we1056]\
  A virtual key sends synthetic input without taking editor focus.
  - T0078 L13253 `listeners_for_element_virtual_key_starts_tracker_and_never_focuses`
  - T0079 L13298 `runtime_listeners_for_overlay_virtual_key_release_dispatches_synthetic_input`
- **Witness · Behavior** — [D28] · [multiline_edit_test.exs:39][we691] · [focused_keys_test.exs:126][we521]\
  An intercepted Enter must not insert a second newline via commit.
  - T0081 L13481 `listeners_for_focused_text_input_enter_key_down_arms_text_commit_suppression`
- **Partial · Mixed** — [D28] · [focused_keys_test.exs:171][we522] · [focused_keys_test.exs:232][we524]\
  Arm down, up and press on one key; assert up before press without testing physical slots.
  - T0083 L13553 `listeners_for_element_key_down_and_key_press_share_one_slot`
  - T0084 L13616 `key_press_release_followup_redispatches_key_up_before_key_press`
- **Witness · Behavior** — [D2] · [D28] · [scroll_inputs_test.exs:78][we821] · [single_line_edit_test.exs:64][we845]\
  Pointer and Tab transfer focus; toggling autofocus on a survivor is not a mount, replacing it is.
  - T0085 L13702 `listeners_for_focusable_pointer_press_emits_focus_to`
  - T0086 L13735 `registry_for_elements_adds_concrete_tab_focus_transitions`
  - T0087 L13801 `rebuild_payload_focus_on_mount_ignores_existing_node_when_attr_is_added_later`
  - T0088 L13852 `rebuild_payload_focus_on_mount_prefers_newly_mounted_target`
- **Gap · Behavior** — [D28]\
  Install two new autofocus candidates in one revision: first wins on main. Contrast a later competing mount, an attribute-only change and a discarded frame.
  - T0089 L13923 `rebuild_payload_focus_on_mount_keeps_first_candidate_in_same_revision`
- **Partial · Behavior** — [D28] · [scroll_inputs_test.exs:78][we821] · [focused_keys_test.exs:57][we520]\
  Complete the no-focus forward/reverse wrap and Ctrl/Alt/Meta/Shift Enter and Tab matrix.
  - T0090 L13994 `registry_for_elements_without_focus_adds_global_tab_fallbacks`
  - T0091 L14042 `key_enter_press_matcher_blocks_ctrl_alt_meta_and_allows_shift`
  - T0092 L14074 `tab_matchers_enforce_expected_modifier_behavior`
- **Partial · Mixed** — [D28] · [single_line_selection_test.exs:92][we851] · [single_line_selection_test.exs:39][we848] · [focused_keys_test.exs:126][we521]\
  Check Meta as well as Ctrl, modified commits, middle button outside and unrelated delete keys; not matcher variants.
  - T0093 L14107 `key_x_and_v_matchers_require_ctrl_or_meta`
  - T0094 L14154 `middle_press_inside_matcher_requires_middle_press_inside_rect`
  - T0095 L14189 `text_commit_matcher_blocks_ctrl_or_meta_and_accepts_plain_commit`
  - T0096 L14207 `key_backspace_and_delete_matchers_match_expected_keys_only`
- **Witness · Mixed** — [D28] · [single_line_edit_test.exs:33][we844] · [single_line_edit_test.exs:64][we845] · [stage_isolation_test.exs:647][we867]\
  Only the focused field edits; no change listener is required.
  - T0097 L14236 `listeners_for_focused_text_input_add_text_edit_slots`
  - T0098 L14594 `listeners_for_focused_text_input_without_on_change_emits_no_change_event`
  - T0099 L14663 `listeners_for_unfocused_text_input_omit_text_edit_slots`
- **Witness · Mixed** — [D25] · [D28] · [single_line_selection_test.exs:92][we851] · [single_line_selection_test.exs:114][we852]\
  Picks, primary paste, outside selection tracking and release use the installed field.
  - T0100 L14695 `listeners_for_text_input_left_press_sets_cursor_and_starts_text_drag`
  - T0101 L14755 `listeners_for_text_input_with_interaction_add_middle_paste_primary_listener`
  - T0102 L14809 `runtime_listeners_for_overlay_text_drag_adds_move_and_clear_followups`
- **Partial · Mixed** — [D2] · [D28] · [single_line_selection_test.exs:145][we853] · [stage_isolation_test.exs:739][we871]\
  Withdraw the field while a mouse selection is live; do not transfer the drag to a replacement.
  - T0103 L14876 `runtime_listeners_for_overlay_drops_text_drag_followups_when_source_listener_missing`
- **Partial · Mixed** — [D1] · [stage_isolation_test.exs:2136][we919] · [stage_isolation_test.exs:2173][we920]\
  Check a real resize notification and resulting viewport mapping; no tree message shape.
  - T0104 L14902 `window_listeners_emit_resize_tree_message`
- **Witness · Behavior** — [D27] · [D28] · [scroll_inputs_test.exs:13][we819]\
  Forward only a consumable navigation key to an installed port; respect direction and edges.
  - T0105 L14933 `listeners_for_element_adds_key_scroll_listeners_from_scroll_position`
- **Partial · Behavior** — [D5] · [D27] · [scrollbars.rs:147][w352] · [scrollbars.rs:369][w353] · [scrolling_test.exs:113][we836] · [scrolling_test.exs:394][we843]\
  Add hover/press on a transformed thumb inside an already scrolled parent with a competing press handler. Check drag outside and release.
  - T0106 L14998 `listeners_for_element_scrollbar_hover_uses_move_and_active_leave_only`
  - T0111 L15273 `registry_for_elements_scrolled_child_scrollbar_hover_uses_screen_space_thumb_rect`
  - T0112 L15349 `registry_for_elements_transformed_scrollbar_hover_uses_visual_thumb_rect`
  - T0113 L15399 `listeners_for_element_scrollbar_press_slots_start_drag_runtime`
  - T0114 L15476 `scrollbar_thumb_press_precedes_generic_left_press_listener`
  - T0121 L15928 `runtime_listeners_for_overlay_scrollbar_drag_emit_move_and_clear_followups`
- **Partial · Behavior** — [D5] · [D25] · [mouse_listeners_test.exs:47][we686] · [wayland_input_protocol_test.exs:411][we1057]\
  Add stationary hover after scrolling and turning a child, including a point inside only the old bounds.
  - T0107 L15073 `registry_for_elements_nested_scrolled_child_hover_uses_screen_space_position`
  - T0109 L15194 `registry_for_elements_translated_hover_uses_visual_position`
  - T0110 L15234 `registry_for_elements_rotated_hover_uses_visual_rotation`
- **Partial · Behavior** — [D27] · [D28] · [virtual_keys_test.exs:99][we1050] · [navigation.rs:3][w883]\
  Press an offscreen virtual key before/after reveal; keyboard focusability is not a pointer hit.
  - T0108 L15142 `registry_for_elements_culls_offscreen_virtual_key_subtree`
- **Partial · Behavior** — [D27] · [D28] · [scroll_inputs_test.exs:288][we827] · [scroll_inputs_test.exs:333][we828] · [scroll_inputs_test.exs:468][we832] · [scrolling_test.exs:95][we835]\
  Test blocked-edge biaxial activation, diagonal deltas during capture, single-axis lock and competing swipe at the same edge.
  - T0115 L15516 `compose_combined_registry_drag_active_scroll_move_emits_scroll_and_updates_pointer`
  - T0116 L15583 `compose_combined_registry_drag_active_biaxial_scroll_move_emits_both_axes`
  - T0117 L15666 `compose_combined_registry_drag_candidate_threshold_promotes_biaxial_scroll`
  - T0118 L15737 `compose_combined_registry_drag_candidate_threshold_promotes_biaxial_at_blocked_edge`
  - T0119 L15808 `compose_combined_registry_drag_candidate_threshold_keeps_swipe_edge_behavior`
  - T0120 L15867 `compose_combined_registry_drag_active_scroll_move_ignores_off_axis_delta_after_lock`
- **Gap · Behavior** — [D28]\
  Backspace at scalar zero with no selection must emit no change or caret movement.
  - T0122 L15977 `backspace_listener_emits_no_actions_when_cursor_at_start_without_selection`
- **Partial · Mixed** — [D28] · [focused_keys_test.exs:292][we526] · [single_line_selection_test.exs:145][we853]\
  Window blur clears focus/gestures once; assert no spurious blur on an unfocused window.
  - T0123 L16000 `window_focus_and_blur_matchers_match_focus_events`
  - T0124 L16006 `registry_for_elements_with_focused_node_adds_window_blur_focus_clear_listener`
  - T0125 L16037 `registry_for_elements_without_focused_node_omits_window_blur_focus_clear_listener`
- **Partial · Mixed** — [D27] · [scrolling_test.exs:30][we833] · [scrolling_test.exs:144][we837]\
  Exercise inner-first wheel consumption and exact residual transfer to a parent at each end, not the slots constructed.
  - T0126 L16055 `listeners_for_element_scrollable_adds_cursor_scroll_listener`
  - T0127 L16136 `listeners_for_element_omits_blocked_scroll_directions`
  - T0128 L16163 `registry_for_elements_nested_child_scroll_listener_precedes_parent`
  - T0129 L16203 `listener_compute_scroll_builds_tree_message_from_directional_input`
- **Witness · Behavior** — [D27] · [scrolling_test.exs:30][we833]\
  Both wheel components reach the installed port.
  - T0130 L16233 `runtime_scroll_splitter_redispatches_both_components`

### Session and presenter contracts

#### `src/lib.rs`

- **Partial · Behavior** — [drm_power_config_test.exs:111][we492] · [drm_renderer_admission_test.exs:6][we494]\
  Configuration is not proof of working DRM power. Check explicit API admission separately from device support.
  - T0131 L4723 `drm_power_admission_requires_an_explicit_supported_renderer`
- **Gap · Mixed**\
  A timed stats window with pending GPU samples must not log false zeroes. Revisit when GPU timers exist; host-only stats are not equivalent.
  - T0132 L4742 `renderer_stats_log_waits_for_pending_gpu_samples_instead_of_logging_empty_window`
- **Partial · Behavior** — [D8] · [wayland_vulkan_sync_test.exs:8][we1072]\
  Check selected Vulkan, actual capture and qualified input formats together on one successful session, not unconditional PRIME.
  - T0133 L4950 `wayland_vulkan_renderer_info_reports_gpu_capture_and_prime_video`
- **Partial · Mixed** — [D5] · [D8] · [drm_raster_hardware_test.exs:6][we493] · [stage_isolation_test.exs:1767][we907] · [stage_isolation_test.exs:2102][we917]\
  Check read-on-demand versus idle copies and concurrent capture cancellation, timeout and stop. No generation-store requirement.
  - T0134 L4995 `drm_cpu_raster_uses_on_demand_capture_but_gpu_upload_retains_snapshots`
  - T0136 L5038 `latest_frame_store_has_no_idle_capture_demand`
  - T0137 L5054 `latest_frame_store_coalesces_capture_generations`
  - T0138 L5081 `latest_frame_store_timeout_does_not_cancel_capture_generation`
  - T0139 L5101 `latest_frame_store_stop_wakes_capture_waiter`
- **Gap · Behavior** — [D8]\
  Assert a non-Vulkan session reports no Vulkan device, independently of stats collection.
  - T0135 L5020 `non_vulkan_renderer_info_reports_no_vulkan_device`
- **Partial · Mixed** — [D5] · [viewport_lifecycle_test.exs:67][we362] · [viewport_lifecycle_test.exs:135][we367] · [stage_isolation_test.exs:1843][we910]\
  Exercise full channels plus stop, worker panic and a cleared running flag before cleanup; require joined completion or explicit failure.
  - T0140 L5129 `shutdown_signals_other_peers_before_waiting_for_a_full_actor_channel`
  - T0141 L5206 `shutdown_renderer_runtime_stops_and_joins_threads`
  - T0142 L5300 `shutdown_renderer_runtime_reports_thread_panics`
  - T0144 L5352 `renderer_resource_stop_blocks_until_threads_join_even_after_running_flag_cleared`
- **Retired · Internal** — [D5]\
  Primary/fallback cleanup-dispatcher topology is retired.
  - T0143 L5336 `cleanup_dispatcher_uses_persistent_fallback_when_primary_is_closed`
- **Witness · Behavior** — [video_interop_session_test.exs:309][we1039]\
  Straight RGBA becomes premultiplied exactly once.
  - T0145 L5496 `straight_rgba_video_pixels_are_premultiplied_once`
- **Witness · Behavior** — [options_test.exs:60][we728] · [options_test.exs:185][we732]\
  Nested presentation options normalize or fail before startup.
  - T0146 L5508 `parse_rendering_api_config_accepts_nested_raster_present`
  - T0147 L5522 `parse_rendering_api_config_rejects_unknown_present_mode`
- **Partial · Behavior** — [D8] · [options_test.exs:60][we728] · [options_test.exs:205][we734]\
  Test actual dispatch in GL-only, Vulkan-only and raster builds, including explicit unsupported GL.
  - T0148 L5535 `rendering_api_matrix_allows_wayland_auto_and_gl`
  - T0149 L5559 `vulkan_only_wayland_build_rejects_opengl_without_fallback`
  - T0150 L5577 `rendering_api_matrix_allows_wayland_raster`
- **Witness · Behavior** — [D8] · [emerge_skia_test.exs:471][we1133] · [mod.rs:53][w306]\
  Distinguish absent backend, unavailable Vulkan and a compiled Vulkan request before connecting.
  - T0151 L5597 `rendering_api_matrix_reports_unavailable_wayland_vulkan_build`
  - T0152 L5616 `rendering_api_matrix_accepts_compiled_wayland_vulkan`
  - T0172 L5944 `parse_backend_name_rejects_wayland_when_not_compiled`
- **Partial · Behavior** — [mod.rs:464][w269] · [drm_renderer_admission_test.exs:6][we494] · [options_test.exs:135][we730]\
  Add CPU-only, GL-free and Vulkan-only dispatch rows for DRM; assert unsupported combinations fail before opening KMS.
  - T0153 L5633 `rendering_api_matrix_allows_drm_raster_without_gpu_presentation`
  - T0154 L5667 `rendering_api_matrix_rejects_metal_on_drm`
  - T0155 L5686 `rendering_api_matrix_reports_unavailable_drm_vulkan_build`
  - T0156 L5705 `rendering_api_matrix_accepts_compiled_drm_vulkan`
  - T0157 L5721 `compiled_runner_dispatch_accepts_wired_drm_vulkan`
  - T0158 L5731 `vulkan_only_drm_build_rejects_opengl_without_fallback`
  - T0166 L5863 `gpu_free_drm_reports_cpu_raster_presentation`
  - T0171 L5932 `parse_backend_name_rejects_drm_when_not_compiled`
- **Partial · Behavior** — [emerge_skia_test.exs:511][we1136] · [emerge_skia_test.exs:658][we1139]\
  Require both auto selection and explicit raster delivery. A binary frame alone cannot prove which path ran.
  - T0159 L5748 `rendering_api_matrix_allows_headless_auto_and_raster`
- **Partial · Behavior** — [options_test.exs:205][we734] · [emerge_skia_test.exs:496][we1135] · [emerge_skia_test.exs:838][we1143] · [emerge_skia_test.exs:962][we1145]\
  Split binary from PRIME. Check explicit headless API selection in negative and positive builds; GL and Vulkan exports are not interchangeable.
  - T0160 L5768 `rendering_api_matrix_allows_headless_gl_on_linux`
  - T0161 L5784 `rendering_api_matrix_rejects_headless_gl_without_feature`
  - T0162 L5799 `rendering_api_matrix_rejects_headless_metal`
  - T0163 L5817 `rendering_api_matrix_reports_unavailable_headless_vulkan_build`
  - T0164 L5835 `rendering_api_matrix_allows_headless_vulkan_build`
- **Gap · Behavior** — [D8]\
  A Vulkan-only Wayland build must not advertise GL raster upload.
  - T0165 L5853 `vulkan_only_wayland_reports_only_cpu_raster_presentation`
- **Changed · Behavior** — [D8]\
  Explicit missing features still fail. D8 permits a warned whole-session fallback only for proven startup hardware unavailability; test that distinction.
  - T0167 L5876 `only_auto_rendering_api_uses_raster_startup_fallback`
- **Partial · Behavior** — [options_test.exs:205][we734] · [emerge_skia_test.exs:1056][we1147]\
  Verify macOS rejects incompatible presentation requests in the actual host, not just option normalization.
  - T0168 L5884 `rendering_api_matrix_rejects_gl_and_raster_present_on_macos`
- **Witness · Behavior** — [emerge_skia_test.exs:455][we1131]\
  Both legacy and unknown backend names are rejected.
  - T0169 L5915 `parse_backend_name_rejects_removed_legacy_backend`
  - T0170 L5923 `parse_backend_name_rejects_unsupported_backend`
- **Partial · Mixed** — [D5] · [D30] · [D31] · [live_animation_hover_test.exs:53][we621] · [live_animation_hover_test.exs:71][we622] · [live_animation_hover_test.exs:87][we624] · [live_animation_hover_test.exs:124][we626]\
  Existing loop tests exercise static-pointer activation. Pin the first eligible installed sample, not the old harness pulse or quiet wait.
  - T0173 L5955 `spawned_event_actor_harness_activates_hover_on_first_target_sample`
  - T0174 L5982 `live_actor_harness_static_cursor_activates_on_first_target_sample`
  - T0175 L6030 `live_actor_harness_render_driven_pulses_activate_hover_without_tree_quiet_waits`

### Renderer and image resources

#### `src/paint_layer_payload_cache.rs`

- **Retired · Internal** — [D1]\
  Paint payload keys, reservations, per-frame quotas, replacement and staleness sweeps belong to the deleted cache.
  - T0176 L411 `payload_key_excludes_placement`
  - T0177 L419 `payload_key_includes_size_scale_resource_and_content`
  - T0178 L449 `byte_budget_and_entry_budget_are_shared_across_layer_payloads`
  - T0179 L483 `payload_budget_limits_new_stores_per_frame`
  - T0180 L504 `store_reservation_rejects_when_it_would_evict_payload_used_this_frame`
  - T0181 L536 `storing_a_run_replacement_evicts_only_older_versions_of_that_run`
  - T0182 L568 `stale_payloads_evict_after_configured_unseen_window`
  - T0183 L584 `mark_seen_extends_stale_window`
  - T0184 L601 `stale_sweep_uses_earliest_seen_entry`

#### `src/render_scene.rs`

- **Partial · Mixed** — [D5] · [video_interop_session_test.exs:261][we1037] · [video_interop_session_test.exs:422][we1043]\
  Exercise interleaved layers with repeated and hidden feeds, verifying emitted active targets rather than scene summaries.
  - T0185 L1611 `summary_and_video_targets_follow_ordered_layer_content`
- **Witness · Mixed** — [D1] · [gradient_test.exs:21][we537] · [gradient_test.exs:69][we540]\
  All stops and angles affect output; do not require a particular hash.
  - T0186 L1674 `gradient_hash_includes_middle_stops_order_count_and_angle`

#### `src/renderer.rs`

- **Witness · Behavior** — [D18] · [tests.rs:515][w253] · [tests.rs:571][w254] · [content.rs:152][w910]\
  Fitted decoding, cover demand and independent byte/entry caps apply to the retained worker.
  - T0187 L8696 `asset_raster_lru_enforces_entry_and_byte_limits`
  - T0188 L8755 `cover_decode_target_accounts_for_the_full_cropped_image`
  - T0189 L8781 `sized_jpeg_decode_caches_exact_draw_size`
- **Retired · Internal** — [D8]\
  Deferred renderer flush/GL call graph.
  - T0190 L8912 `deferred_render_frame_flush_does_not_route_through_gl_submission`
- **Witness · Behavior** — [D5] · [publication.rs:623][w819] · [stage_isolation_test.exs:1251][we886]\
  Sealed text retains its measured face despite later registration.
  - T0191 L8975 `deferred_native_text_paint_uses_its_measured_font_snapshot_after_loading`
- **Gap · Behavior** — [D25]\
  Repeat an identical fractional rect and rounded clip; compare single and nested coverage on AA edges.
  - T0192 L9034 `rectangular_clip_is_idempotent_at_fractional_edges`
  - T0193 L9079 `rounded_clip_is_idempotent_at_fractional_edges`
- **Partial · Mixed** — [D1] · [D11] · [scopes.rs:80][w794] · [scopes.rs:19][w895]\
  Add parent ink both before and after a child, mutate only one run, then compare the composite with cold pixels.
  - T0194 L9129 `cache_tracking_preserves_interleaved_own_run_and_child_layer_order`
  - T0195 L9263 `changing_one_own_run_reuses_static_sibling_runs_and_child_layers`
- **Retired · Internal**\
  Top-eight timing report of removed run profiler.
  - T0196 L9380 `profiled_paint_run_details_keep_only_the_slowest_eight`
- **Partial · Mixed** — [D13] · [D16] · [D25] · [tests.rs:147][w334] · [raster_images_test.exs:230][we773] · [text_alignment_test.exs:40][we965]\
  Check italic overhang, fractional text phase, split alpha groups and a clip-only change against direct output. Old cache key identity is not a contract.
  - T0197 L9415 `isolated_wide_italic_text_cache_preserves_direct_visual_extent`
  - T0198 L9491 `warm_run_cache_keys_payload_affecting_enclosing_clip_options`
  - T0199 L9644 `cached_ordered_content_preserves_one_shared_alpha_group`
  - T0200 L9762 `warm_run_cache_does_not_alias_after_child_layer_splits_a_shared_alpha_run`
  - T0201 L9869 `text_payload_uses_subpixel_phase_for_fractional_gpu_composition`
- **Retired · Internal** — [D1]\
  Flush hooks, candidate discovery, payload stability/probation, quotas and cache-manager statistics are obsolete.
  - T0202 L9980 `before_flush_hook_runs_once_for_direct_and_cache_tracked_frames`
  - T0203 L10023 `render_state_set_scene_refreshes_payload_cache_candidate_flag`
  - T0204 L10038 `payload_cache_candidate_scan_finds_cacheable_child_below_direct_parent`
  - T0205 L10068 `renderer_cache_default_allows_64_small_payloads_per_frame`
  - T0206 L10126 `renderer_cache_manager_uses_configured_limits`
  - T0207 L10178 `gpu_run_replacement_waits_for_stability_and_replaces_the_old_payload`
  - T0208 L10244 `changing_gpu_run_replacements_never_reach_payload_store_admission`
  - T0209 L10289 `stable_gpu_run_replacements_are_staggered_across_frames`
  - T0210 L10375 `failed_first_family_reservation_does_not_start_replacement_probation`
  - T0211 L10421 `failed_replacement_reservation_does_not_starve_a_later_family`
  - T0212 L10507 `renderer_cache_manager_requires_consecutive_visible_frames_for_admission`
  - T0213 L10545 `non_candidate_cpu_raster_frames_do_not_report_cache_stats`
  - T0214 L10590 `renderer_cache_lifecycle_tracks_budget_stats_and_generation_clear`
  - T0215 L10676 `moving_paint_layer_payload_key_separates_content_from_integer_placement`
  - T0216 L10725 `paint_layer_source_clip_requires_material_pixel_savings`
  - T0217 L10771 `tiny_low_value_payload_bypass_is_gpu_only`
  - T0218 L10801 `renderer_cache_lifecycle_is_empty_when_no_moving_paint_layer_boundaries_are_marked`
- **Partial · Mixed** — [D16] · [D25] · [tests.rs:147][w334] · [transforms.rs:109][w959] · [raster_images_test.exs:139][we771]\
  Nested visible children must survive a clipped or changing parent. Test fractional movement, turn/scale and group alpha against a fresh frame, not cache admission.
  - T0219 L10822 `moving_paint_layer_node_renders_children_as_direct_fallback`
  - T0220 L10893 `cache_tracking_renders_child_layer_when_direct_parent_bounds_are_clipped`
  - T0222 L11183 `moving_paint_layer_traversal_rejects_fractional_cpu_translation_without_changing_pixels`
  - T0223 L11215 `moving_paint_layer_traversal_rejects_cpu_rotate_and_scale_without_changing_pixels`
  - T0224 L11268 `moving_paint_layer_traversal_allows_root_alpha_as_composition_state`
  - T0225 L11298 `moving_paint_layer_payload_cache_reuses_payload_across_root_alpha_changes`
  - T0226 L11371 `nested_moving_paint_layer_stays_independent_when_parent_cannot_cache`
  - T0227 L11473 `child_paint_layer_survives_parent_payload_invalidation`
- **Witness · Mixed** — [D1] · [D25] · [recordings.rs:51][w887] · [visibility.rs:78][w897] · [visibility.rs:195][w898]\
  Unchanged and integer-translated content must look the same on first draw, replay and after reuse. No warmup or store counters.
  - T0221 L11152 `moving_paint_layer_traversal_records_eligible_direct_miss_stats`
  - T0228 L11549 `moving_paint_layer_payload_cache_stores_on_first_visibility_and_hits_later_frames`
  - T0229 L11601 `moving_paint_layer_payload_cache_respects_min_visible_before_store`
- **Partial · Mixed** — [D1] · [D5] · [stage_isolation_test.exs:1479][we896] · [stage_isolation_test.exs:1744][we906] · [video_interop_session_test.exs:216][we1036] · [grayscale.rs:74][w464]\
  Old fingerprint gone. Check skip versus redraw after failure, offscreen mutation, clip shape/bleed, alpha boundary, asset generation and feed-only change separately.
  - T0230 L11664 `visible_frame_fingerprint_skips_after_first_rendered_sample`
  - T0231 L11708 `visible_frame_fingerprint_does_not_skip_after_failed_render`
  - T0232 L11721 `visible_frame_fingerprint_tracks_dynamic_only_scenes`
  - T0233 L11751 `dynamic_candidate_fingerprint_tracks_direct_asset_generation`
  - T0234 L11791 `dynamic_candidate_fingerprint_tracks_relaxed_clip_image_bleed`
  - T0235 L11841 `dynamic_candidate_fingerprint_never_skips_direct_live_video`
  - T0236 L11863 `dynamic_candidate_fingerprint_tracks_direct_rounded_clip_shape`
  - T0237 L11905 `dynamic_candidate_fingerprint_tracks_direct_alpha_group_boundaries`
  - T0238 L11956 `visible_frame_fingerprint_ignores_offscreen_dynamic_layer_changes`
- **Witness · Mixed** — [D1] · [D27] · [recordings.rs:51][w887] · [recordings.rs:119][w888] · [visibility.rs:78][w897] · [visibility.rs:195][w898]\
  Compare exposed pixels to exhaustive drawing after scroll, nested or partial clipping, full occlusion, return and edits. No lifetime demand on an invisible cache entry.
  - T0239 L11994 `moving_paint_layer_payload_cache_reuses_payload_after_integer_scroll_translation`
  - T0241 L12090 `moving_paint_layer_payload_cache_reuses_payload_after_nested_scroll_translation`
  - T0242 L12151 `moving_paint_layer_payload_cache_reuses_payload_inside_partial_clip_after_scroll`
  - T0243 L12220 `moving_paint_layer_payload_candidate_outside_clip_is_not_drawn_or_admitted`
  - T0244 L12262 `moving_paint_layer_payload_cache_keeps_rendered_payload_while_clipped`
  - T0245 L12364 `moving_paint_layer_payload_cache_clear_forces_miss_after_generation_local_hit`
- **Retired · Internal** — [D1]\
  Layer generation changing with an unchanged run need not hit a particular cache.
  - T0240 L12051 `moving_paint_layer_payload_cache_reuses_exact_run_across_layer_generation_change`
- **Witness · Mixed** — [D1] · [D16] · [grayscale.rs:74][w464] · [emerge_skia_test.exs:546][we1137] · [emerge_skia_test.exs:611][we1138]\
  Rebinding an image must replace visible old colors even with unchanged geometry. Do not require a cache miss.
  - T0246 L12430 `moving_paint_layer_payload_cache_asset_generation_change_forces_miss`
- **Partial · Behavior** — [D16] · [raster_images_test.exs:521][we784] · [svg_pictures_test.exs:203][we958]\
  Assert small static centered loading ink with no surface versus soft opaque red failure pixels, not just different output.
  - T0247 L12548 `image_loading_indicator_is_small_centered_static_and_has_no_surface`
  - T0248 L12580 `image_failed_placeholder_uses_soft_error_surface`
- **Partial · Behavior** — [D16] · [D25] · [grayscale.rs:136][w466] · [transforms.rs:109][w959]\
  Add a following untransformed sibling after nested clip, transform and alpha scopes; check all its pixels.
  - T0249 L12648 `test_render_clip_scope_restores_before_following_sibling`
  - T0250 L12690 `test_render_transform_scope_restores_before_following_sibling`
  - T0251 L12725 `test_render_alpha_scope_restores_before_following_sibling`
  - T0257 L12933 `test_nested_render_scopes_restore_before_following_sibling`
- **Partial · Mixed** — [D16] · [tests.rs:73][w332] · [tests.rs:108][w333] · [tests.rs:147][w334]\
  Direct bitmap and bounded overlapping group covered. Add clipped primitive/text cases; the old mandatory image layer is explicitly superseded.
  - T0252 L12762 `test_single_primitive_alpha_profile_avoids_layer`
  - T0253 L12791 `test_text_alpha_profile_avoids_layer`
  - T0254 L12822 `test_group_alpha_profile_keeps_layer_for_overlap`
  - T0255 L12859 `test_image_alpha_profile_keeps_layer_fallback`
  - T0256 L12894 `test_clipped_single_primitive_alpha_preserves_clip_without_layer`
- **Retired · Internal** — [D13]\
  Particular Skia font flags; compare metrics and submitted ink instead.
  - T0258 L12984 `test_make_font_with_style_uses_stable_text_settings`
- **Witness · Mixed** — [D5] · [publication.rs:623][w819] · [publication.rs:795][w822] · [first_frame_fonts_test.exs:39][we514] · [first_frame_fonts_test.exs:71][we515]\
  Pinned glyphs survive replacement and release independently of another renderer. Do not require old font map locks.
  - T0259 L12995 `frozen_font_maps_share_until_load_survive_reset_and_release_without_asset_locks`
  - T0260 L13029 `renderer_asset_contexts_isolate_registered_fonts_and_shutdown`
- **Partial · Behavior** — [D13] · [first_frame_fonts_test.exs:110][we517] · [text_alignment_test.exs:40][we965]\
  Pin synthetic overhang versus advance for a face lacking the requested style; clarify synthesis policy first.
  - T0261 L13075 `test_measure_text_visual_metrics_account_for_synthetic_overhang`
- **Partial · Behavior** — [D16] · [D25] · [materials.rs:37][w631] · [materials.rs:911][w644] · [image_backgrounds_test.exs:114][we557]\
  Need independent interior alpha and order probes for stacked gradient shadows and transparent square/rounded centers, not just parity with static paint.
  - T0262 L13138 `full_box_shadows_match_profiled_drawing_with_gradient_alpha_and_corners`
  - T0263 L13185 `full_box_shadow_stacks_composite_once_and_preserve_draw_order`
  - T0264 L13219 `test_outer_shadow_on_transparent_rect_fills_center`
  - T0265 L13248 `test_outer_shadow_on_transparent_rounded_rect_fills_center`
- **Partial · Behavior** — [D23] · [svg_pictures_test.exs:118][we955] · [raster_images_test.exs:265][we774]\
  Add exact tall, wide and square contain/cover alignment probes with distinct edge texels.
  - T0266 L13277 `test_compute_image_fit_rects_contain_wide_frame`
  - T0267 L13293 `test_compute_image_fit_rects_cover_wide_frame`
  - T0268 L13308 `test_compute_image_fit_rects_contain_tall_frame`
  - T0269 L13320 `test_compute_image_fit_rects_cover_tall_frame`
  - T0270 L13333 `test_compute_image_fit_rects_cover_square_frame`
- **Gap · Behavior** — [D23]\
  Reject or omit nonfinite, zero and negative fit dimensions without disturbing adjacent pixels.
  - T0271 L13346 `test_compute_image_fit_rects_rejects_invalid_dimensions`
- **Partial · Behavior** — [D18] · [raster_images_test.exs:265][we774]\
  Verify hostile texels just outside a scaled crop never leak, including fractional offsets.
  - T0272 L13362 `test_cover_fit_avoids_edge_bleed_from_outside_crop`
- **Witness · Behavior** — [D16] · [image_backgrounds_test.exs:204][we560]\
  Tiling repeats only on requested axes without seams.
  - T0273 L13429 `test_repeat_fit_tiles_both_axes`
  - T0274 L13468 `test_repeat_x_fit_tiles_horizontally_only`
  - T0275 L13503 `test_repeat_y_fit_tiles_vertically_only`
- **Partial · Behavior** — [D20] · [svg_pictures_test.exs:118][we955] · [svg_pictures_test.exs:213][we959] · [emerge_skia_test.exs:409][we1127]\
  Add multicolor template tint under repetition, not just cover or untinted tiles.
  - T0276 L13538 `test_svg_cover_fit_draws_vector_asset`
  - T0277 L13571 `test_svg_repeat_fit_tiles_both_axes`
  - T0278 L13610 `test_svg_cover_fit_template_tint_flattens_visible_pixels`
  - T0279 L13647 `test_svg_repeat_fit_template_tint_flattens_tiled_pixels`
- **Partial · Mixed** — [D16] · [tests.rs:73][w332] · [svg_pictures_test.exs:213][we959]\
  Verify whether raster template tint is still expressible; if so test partial source alpha. SVG tint is not proof.
  - T0280 L13684 `test_raster_template_tint_preserves_source_alpha_without_layer`
  - T0281 L13731 `test_template_tint_profile_reports_direct_tint_without_layer`
- **Witness · Mixed** — [D20] · [svg_pictures.rs:156][w941] · [image_backgrounds_test.exs:204][we560] · [svg_pictures_test.exs:352][we964]\
  Repeated cover and tile draws preserve pixels. Keep the shared vector picture, not a size-specific raster variant.
  - T0282 L13765 `test_svg_cover_fit_reuses_cached_rendered_variant`
  - T0285 L13910 `test_svg_repeat_fit_reuses_cached_tile_variant`
- **Retired · Internal** — [D20]\
  Size-specific SVG bitmap variants and their shared pixel LRU were deliberately replaced by pictures.
  - T0283 L13813 `test_svg_cover_fit_wide_strip_caches_visible_viewport_variant`
  - T0284 L13864 `test_svg_different_sizes_cache_separate_variants`
  - T0287 L14020 `test_svg_large_variant_uses_shared_cache_budget`
- **Changed · Mixed** — [D20] · [D21] · [tests.rs:164][w247] · [emerge_skia_test.exs:546][we1137]\
  Replace source content, not a preloaded asset ID. Require new ink and immutable old scenes.
  - T0286 L13960 `test_svg_replacing_asset_id_invalidates_rendered_variants`
- **Partial · Behavior** — [D16] · [D22] · [raster_images_test.exs:413][we780] · [raster_images_test.exs:265][we774]\
  Quantify the inner border hairline over contrasting backdrops at fractional scale; old tolerance was eight channel levels.
  - T0288 L14066 `test_fractional_scale_cover_border_has_no_dark_inner_hairline`
- **Gap · Mixed** — [D25]\
  Replace four private edge-mask tests with corner and midpoint pixel probes, especially top-right ownership and bottom-only coverage.
  - T0289 L14212 `test_border_edge_clips_do_not_overlap_at_corners`
  - T0290 L14254 `test_border_edge_clips_cover_all_edge_midpoints`
  - T0291 L14292 `test_border_edge_clips_asymmetric_top_right_corner_prefers_top`
  - T0292 L14327 `test_border_edge_clips_bottom_only_covers_near_corners`
- **Partial · Behavior** — [D25] · [materials.rs:529][w639] · [raster_images_test.exs:230][we773]\
  Pin independent asymmetric edges, translucent corners with no double alpha, and inside-only bounds for every border style.
  - T0293 L14368 `asymmetric_corners_reach_border_and_shadow_raster_paths`
  - T0294 L14429 `test_solid_border_edges_asymmetric_keeps_top_right_corner_covered`
  - T0295 L14468 `test_solid_single_edge_border_draws_only_requested_edge`
  - T0296 L14494 `test_translucent_square_solid_border_does_not_overdraw_corners`
  - T0297 L14526 `test_all_border_styles_stay_inside_border_box`
- **Witness · Behavior** — [D16] · [D20] · [headless_grayscale_test.exs:127][we548] · [headless_grayscale_test.exs:156][we549] · [grayscale.rs:26][w462]\
  Covered versus protected AA pixels include group alpha, glyph counters and vector holes.
  - T0298 L14573 `grayscale_policy_dithers_opaque_background_under_group_alpha`
  - T0299 L14639 `grayscale_policy_protects_vector_coverage_without_protecting_its_bounds`
  - T0300 L14709 `grayscale_policy_protects_glyph_coverage_without_protecting_text_bounds`
- **Partial · Behavior** — [D16] · [gradient_test.exs:21][we537] · [grayscale.rs:26][w462]\
  Pin alpha at every recolored stop and malformed native stop sequences before paint, not just valid endpoints.
  - T0301 L14780 `gradient_policy_recolors_every_stop_preserving_alpha`
  - T0302 L14825 `invalid_native_gradients_do_not_reach_skia`
- **Partial · Mixed** — [D14] · [gradient_test.exs:224][we544]\
  Compare continuation shadow and border mutations with fresh pixels under a warmed parent.
  - T0303 L14861 `inline_decorations_cache_hits_match_direct_after_shadow_and_border_changes`
- **Witness · Behavior** — [D1] · [gradient_test.exs:69][we540]\
  Middle-stop-only edit repaints despite equal endpoints.
  - T0304 L15008 `gradient_middle_stop_changes_cached_layer_pixels`

#### `src/renderer/scene_images/tests.rs`

- **Witness · Behavior** — [D5] · [D16] · [images.rs:431][w479] · [grayscale.rs:74][w464] · [raster_images_test.exs:534][we785]\
  Sealed sources survive eviction/replacement; same names cannot alias between renderers.
  - T0305 L59 `replacements_before_first_paint_and_after_warming_never_rebind_old_scenes`
  - T0306 L88 `cached_only_bindings_survive_source_eviction_replacement_and_pixel_cache_reset`
  - T0307 L113 `renderer_local_generation_collisions_do_not_alias_pixels_or_pollute_live_metadata`
- **Partial · Mixed** — [D4] · [D18] · [publication.rs:119][w808] · [publication.rs:146][w809] · [content.rs:152][w910]\
  Check duplicate source ownership and final release after overlapping sealed scenes, not just fitted target coalescing.
  - T0308 L145 `source_pins_are_sparse_shared_and_released_with_the_last_scene`
- **Changed · Mixed** — [D16] · [D21] · [svg_pictures_test.exs:203][we958] · [svg_pictures_test.exs:352][we964]\
  Missing art must not borrow a newer binding; manual nested scenes and graph scans are retired. Add a held empty snapshot versus later live load.
  - T0309 L189 `frozen_absence_and_nested_manual_scenes_never_borrow_an_outer_binding`
  - T0310 L213 `newest_cached_version_is_selected_and_empty_asset_universe_skips_graph_walk`
- **Witness · Mixed** — [D5] · [D16] · [grayscale.rs:74][w464] · [headless_grayscale_test.exs:227][we551]\
  Policy and capture remain bound to the installed drawing, not the newest asset kind.
  - T0311 L248 `grayscale_policy_uses_the_captured_kind_and_capture_does_no_render_work`

#### `src/renderer_gradient_tests.rs`

- **Witness · Mixed** — [D16] · [D20] · [gradient_test.exs:286][we545] · [svg_pictures_test.exs:270][we961] · [grayscale.rs:26][w462] · [grayscale.rs:74][w464]\
  Template alpha, gradient holes and text/border protection survive; no old variant/layer profiling contract.
  - T0312 L3 `svg_gradient_tint_multiplies_source_alpha_and_reuses_untinted_variants`
  - T0313 L70 `gradient_svg_profiles_a_bounded_layer_and_preserves_grayscale_holes`
  - T0314 L129 `gradient_text_and_border_brushes_remain_in_their_grayscale_roles`

#### `src/renderer_svg_cache_tests.rs`

- **Partial · Mixed** — [D20] · [tests.rs:164][w247] · [svg_pictures.rs:156][w941] · [svg_pictures_test.exs:352][we964]\
  Remove before first draw, evict idle work, then revisit the same vector at multiple sizes. Compare ink, not parse counts or independent raster cache entries.
  - T0315 L69 `parsed_svg_survives_scene_removal_before_first_rasterization`
  - T0316 L135 `svg_tree_and_pixels_are_independently_evictable`
- **Retired · Internal** — [D20]\
  Old parse/raster eviction order, shared bitmap budget and discovery count. Retained idle-picture limits do not invalidate live handles.
  - T0317 L176 `raster_and_svg_pixels_share_one_lru_and_byte_budget`
  - T0319 L235 `disabled_and_small_parsed_budgets_do_not_disable_font_reuse`
- **Witness · Mixed** — [D20] · [tests.rs:164][w247] · [svg_pictures.rs:17][w938]\
  Same content shares vector work subject to local authorization; do not require a particular font database construction count.
  - T0318 L206 `same_content_aliases_share_parsing_and_documents_share_font_discovery`
- **Partial · Mixed** — [D20] · [svg_pictures_test.exs:352][we964] · [emerge_skia_test.exs:546][we1137]\
  Add failed-to-ready alias refresh and stale missing-scene replay; do not compare cache revision IDs.
  - T0320 L255 `svg_render_revisions_survive_scene_changes_and_invalidate_missing_variants`

### Live tree updates

#### `src/runtime/tree_update.rs`

- **Partial · Behavior** — [D16] · [D23] · [raster_images_test.exs:40][we768] · [emerge_skia_test.exs:187][we1121] · [images.rs:168][w519]\
  Check loading-to-ready without transient placeholder churn at both fixed and fill slots, including the following sibling.
  - T0321 L1322 `loading_indicator_refresh_preserves_fill_and_fixed_slots_and_shows_ready_immediately`
  - T0322 L1463 `asset_state_change_remeasures_single_axis_image_and_sibling`
- **Partial · Behavior** — [D3] · [D5] · [first_frame_fonts_test.exs:13][we513] · [frame_rate_test.exs:96][we534]\
  Verify resize plus invalid initial upload produces no application-ready frame before the first valid tree.
  - T0323 L1851 `resize_and_invalid_upload_do_not_mark_an_application_frame_ready`
- **Partial · Mixed** — [D5] · [hotplug.rs:76][w266] · [stage_isolation_test.exs:1767][we907]\
  Distinguish explicit unchanged redraw/recovery from capture; no synthetic upload or layout edit.
  - T0324 L1891 `frame_requests_replay_unchanged_content_without_inventing_an_upload`
- **Witness · Behavior** — [D2] · [D5] · [D31] · [stage_isolation_test.exs:846][we876] · [stage_isolation_test.exs:1714][we905]\
  A prediction cannot start an entrance or donate its origin across remount.
  - T0325 L2058 `predictive_samples_cannot_anchor_or_finish_an_unpresented_enter`
  - T0326 L2117 `replaced_mount_does_not_inherit_its_predecessors_presentation_anchor`
- **Partial · Behavior** — [D5] · [D26] · [D31] · [enter_translation_test.exs:25][we512] · [frame_rate_test.exs:47][we533]\
  Add first transformed and final authored samples specifically on inserted Nearby, then assert silence.
  - T0327 L2174 `inserted_nearby_enter_patch_renders_first_frame_at_start_transform`
  - T0328 L2206 `completed_enter_animation_refreshes_final_base_attrs_before_stopping`
- **Retired · Internal** — [D1]\
  Full fallback from incomplete legacy recompute hints.
  - T0329 L2304 `incomplete_recompute_patch_hints_fall_back_to_full_attr_prepare`
- **Partial · Mixed** — [D1] · [D6] · [stage_isolation_test.exs:2136][we919] · [scale.rs:14][w838]\
  Verify refresh-only work racing scale change uses new strikes and geometry.
  - T0330 L2352 `refresh_only_message_with_pending_scale_change_forces_recompute`
- **Partial · Mixed** — [D5] · [slider_input_test.exs:53][we863] · [stage_isolation_test.exs:1375][we891]\
  Distinguish a no-op correction and a late slider echo without forcing paint or moving the knob.
  - T0331 L2397 `delayed_slider_marker_and_no_op_correction_are_registry_only`
- **Partial · Mixed** — [D27] · [stage_isolation_test.exs:2052][we916]\
  At a blocked edge check controller acknowledgement without visual movement, not a registry reply.
  - T0332 L2450 `blocked_scroll_request_publishes_cached_registry_response`
- **Changed · Mixed** — [D3] · [D4] · [frame_rate_test.exs:96][we534] · [stage_isolation_test.exs:1863][we911]\
  An accepted prefix survives a later refused edit. Never publish part of one replacement; exercise both policy modes.
  - T0333 L2476 `successful_patch_prefix_is_published_after_either_error_policy`
- **Witness · Behavior** — [D1] · [first_frame_fonts_test.exs:71][we515] · [first_frame_fonts_test.exs:148][we518]\
  Late font registration wakes idle layout and changes measured width.
  - T0334 L2546 `successful_font_load_notifies_and_remeasures_an_idle_tree`
- **Partial · Behavior** — [D6] · [D31] · [viewport_constraints_test.exs:176][we1048] · [timing.rs:214][w295]\
  Resize on the exact completion frame; check final native fill shares, convergence and idle.
  - T0335 L2616 `viewport_resize_at_change_completion_publishes_native_geometry_and_drains`
- **Partial · Mixed** — [D5] · [D29] · [D30] · [timing.rs:214][w295] · [stage_isolation_test.exs:883][we877] · [stage_isolation_test.exs:793][we874]\
  Inject repeated computation failure at joint release and ghost retirement. Check bounded retries, preserved sources and eventual cleanup, not only failed handoff.
  - T0336 L2740 `group_release_failure_does_not_publish_or_consume_sources_and_empty_retry_recovers`
  - T0337 L2744 `expired_ghost_survives_actor_query_failure_under_both_error_policies`
  - T0338 L2748 `persistent_animation_failures_bound_pulse_work_and_recover_without_losing_cleanup`

#### `src/runtime/tree_update/asset_tests.rs`

- **Witness · Behavior** — [D1] · [D16] · [publication.rs:261][w812] · [wayland_asset_loading_test.exs:10][we1054] · [emerge_skia_test.exs:611][we1138]\
  Idle file completion and same-size replacement repaint the host without an application edit.
  - T0339 L86 `idle_background_completion_refreshes_retained_paint_without_layout_changes`
  - T0340 L91 `idle_svg_background_completion_refreshes_retained_paint_without_layout_changes`
  - T0343 L367 `successive_same_sized_background_sources_draw_on_completion_without_animation`
- **Partial · Behavior** — [D16] · [raster_images_test.exs:521][we784] · [svg_pictures_test.exs:177][we957] · [wayland_asset_loading_test.exs:10][we1054]\
  Add failed and authorized absolute background completion through a live idle backend with unchanged ancestors.
  - T0341 L183 `idle_background_failure_replaces_blank_or_loading_paint_in_cached_ancestors`
  - T0342 L254 `idle_runtime_path_completion_queues_static_scene_and_backend_wake`

#### `src/runtime/tree_update/long_running_tests.rs`

- **Partial · Behavior** — [D29] · [D30] · [D31] · [live_animation_hover_test.exs:71][we622] · [video_interop_session_test.exs:346][we1040]\
  Compare phase after simulated days and remove the looping SVG; no wake or resurrection on late receipt.
  - T0344 L182 `looping_svg_is_periodic_after_days_and_cannot_reappear_after_removal`

### Animation and lifecycle

#### `src/tree/animation.rs`

- **Witness · Behavior** — [D25] · [D31] · [motion.rs:293][w501] · [pixels.rs:478][w665] · [transforms.rs:161][w731]\
  Loop, clamp and combine local scale and rotation at the sampled time.
  - T0345 L2110 `sample_animation_spec_loops_with_time`
  - T0346 L2144 `sample_animation_spec_clamps_once_to_last_keyframe`
  - T0347 L2178 `sample_animation_spec_interpolates_layout_scale_and_rotate`
  - T0348 L2218 `scale_animation_spec_preserves_layout_transform_fields`
- **Witness · Behavior** — [D2] · [D5] · [D31] · [enter.rs:51][w559] · [enter.rs:97][w560] · [enter.rs:372][w567] · [stage_isolation_test.exs:846][we876]\
  Mount captures the policy once; its first installed pose anchors it. Adding it later is inert; terminal release chooses latest base or regular zero.
  - T0349 L2252 `sync_with_tree_starts_enter_animation_for_newly_mounted_nodes`
  - T0350 L2275 `transient_enter_animation_anchors_to_first_presented_frame_once`
  - T0352 L2356 `sync_with_tree_does_not_start_enter_when_attr_is_added_later`
  - T0353 L2374 `enter_animation_captures_spec_at_mount_time`
  - T0354 L2400 `completed_enter_hands_off_to_base_attrs_when_no_animate_is_present`
  - T0355 L2430 `completed_enter_starts_regular_animation_from_zero_progress`
- **Partial · Mixed** — [D5] · [D29] · [exit.rs:344][w576] · [list_row.rs:431][w600] · [stage_isolation_test.exs:846][we876]\
  Check concurrent unanchored enter and exit across a rejected first frame; each anchors exactly once.
  - T0351 L2306 `presentation_anchoring_visits_every_pending_enter_and_exit`
- **Witness · Mixed** — [D5] · [D29] · [exit.rs:166][w573] · [exit.rs:245][w574] · [list_row.rs:32][w593] · [stage_isolation_test.exs:793][we874]\
  A departure remains drawable and noninteractive until its own terminal installation, then vacates its slot.
  - T0356 L2458 `sync_with_tree_starts_exit_runtime_for_ghost_roots`
  - T0357 L2475 `transient_exit_animation_anchors_to_first_presented_frame_once`
  - T0358 L2502 `rejected_publication_cannot_prune_an_expired_ghost_and_cleanup_drains`
  - T0361 L2649 `prune_completed_exit_ghosts_removes_finished_ghost_subtree`
- **Partial · Behavior** — [D2] · [D31] · [motion.rs:423][w503] · [enter.rs:97][w560] · [enter.rs:189][w562]\
  Check refusal plus retry of multiple entrances and recycled exit IDs against the old deadlines.
  - T0359 L2561 `failed_admission_retry_preserves_already_admitted_enter_clock_and_spec`
  - T0360 L2600 `remounted_enter_and_exit_ids_never_keep_the_old_mount_clock`
- **Witness · Behavior** — [D31] · [materials.rs:256][w634] · [materials.rs:613][w640] · [materials.rs:828][w643] · [materials.rs:911][w644]\
  Interpolate all stops/slots with solid lifting; reject incompatible rows atomically.
  - T0362 L2671 `gradient_interpolation_keeps_all_stops_and_rejects_native_count_mismatch`
  - T0363 L2777 `universal_color_animation_lifts_solids_and_interpolates_every_shadow`
- **Partial · Mixed** — [D1] · [D31] · [disjoint.rs:564][w533] · [sampled_layout.rs:830][w693]\
  Verify idle and transient work is independent of inert descendants; no legacy sync scan counters.
  - T0364 L2844 `transient_pulses_visit_owners_not_the_static_model`
  - T0365 L2882 `empty_runtime_does_not_rescan_an_unchanged_model`

#### `src/tree/animation/admission.rs`

- **Partial · Mixed** — [D5] · [D31] · [motion.rs:523][w505] · [sidebar.rs:76][w694]\
  A staged replacement or cancellation cannot overwrite displayed samples. Add exact A→B→A reversal with no display between.
  - T0366 L191 `an_unpublished_replacement_can_restore_the_original_without_history`
  - T0367 L208 `cancellation_and_in_place_updates_leave_committed_values_untouched`

#### `src/tree/animation/fields.rs`

- **Retired · Internal** — [D31]\
  Held layout masks, field partitions and phase representation of the old runtime. Preserve positioning, not enum bits.
  - T0368 L166 `explicit_alignment_is_part_of_the_held_native_layout_mask`
  - T0369 L182 `phase_masks_are_disjoint_and_only_geometry_is_held_or_releasing`
- **Partial · Mixed** — [D25] · [D31] · [box_handoff.rs:456][w550] · [sidebar.rs:1651][w716] · [unsupported_features_test.exs:419][we986] · [unsupported_features_test.exs:752][we995]\
  Check alias collisions, layout versus paint transform ownership and overlaps first appearing in a later row; include reversed field order.
  - T0370 L200 `conflicting_transforms_block_without_aliasing_distinct_writes`
  - T0371 L226 `spacing_aliases_have_one_write_set_but_paint_and_layout_transforms_are_distinct`
  - T0372 L239 `duplicate_alias_policies_and_cross_transform_policies_are_rejected`
  - T0373 L282 `regular_change_overlap_uses_canonical_writes_and_checks_every_keyframe`
  - T0374 L306 `disjoint_regular_and_change_fields_remain_legal`

#### `src/tree/animation/groups/tests.rs`

- **Partial · Mixed** — [D31] · [adjacent.rs:442][w526] · [several.rs:4][w610] · [paint_peer.rs:3][w656] · [withdraw.rs:5][w757]\
  Check same-parent holds, cancellation and foreign loop independence. Add arriving sibling and Nearby reassignment at a barrier.
  - T0375 L41 `early_finisher_is_retained_only_until_its_parent_barrier`
  - T0376 L76 `arrivals_extend_only_their_parent_and_cancellation_releases_holds`
  - T0377 L102 `ownership_boundaries_follow_parent_mount_and_nearby_slot`
  - T0378 L152 `paint_fields_and_unbounded_clocks_do_not_form_finite_layout_barriers`
- **Retired · Internal** — [D31]\
  Cache tickets, copy-on-write parent ledgers and replay invalidation were private group machinery.
  - T0379 L190 `group_tickets_reuse_warm_versions_but_reject_membership_phase_and_clock_changes`
  - T0380 L249 `a_ticket_cannot_be_replayed_after_release_or_parent_recreation`
  - T0381 L266 `warm_membership_does_not_copy_groups_and_phase_edits_copy_only_the_changed_parent`
- **Retired · Internal** — [D31]\
  Held layout masks, field partitions and phase representation of the old runtime. Preserve positioning, not enum bits.
  - T0382 L302 `all_selected_owner_kinds_have_the_same_disjoint_geometry_phases`

#### `src/tree/animation/lengths/tests.rs`

- **Witness · Behavior** — [D6] · [D31] · [sidebar.rs:421][w701] · [sidebar.rs:480][w702] · [sidebar.rs:734][w705] · [sidebar.rs:1177][w711] · [live_length_change_test.exs:430][we653]\
  Interpolate fitted charges per owner, not weight. Check sibling residuals and no snap at the shared deadline.
  - T0383 L101 `live_fill_keeps_box_and_charge_continuous_and_releases_at_completion`
  - T0385 L154 `weighted_interpolation_uses_resolved_endpoints_from_the_start`
  - T0388 L237 `finite_sibling_targets_do_not_follow_each_others_samples`
  - T0398 L622 `weighted_member_reaches_and_holds_joint_target_without_a_completion_switch`
  - T0402 L807 `weighted_footprints_follow_easing_on_both_axes`
- **Partial · Mixed** — [D31] · [sidebar.rs:555][w703] · [allocations.rs:2972][w386]\
  Synchronous axes share a sample; warm work should stay bounded, not use a prescribed number of queries.
  - T0384 L125 `synchronous_fields_share_endpoints_and_warm_queries`
- **Witness · Behavior** — [D5] · [D31] · [sidebar.rs:76][w694] · [sidebar.rs:266][w698] · [handoff.rs:20][w721] · [handoff.rs:21][w725]\
  Interrupt only from installation; equal goals do not restart, withdrawal releases, pending handoff takes latest goal.
  - T0386 L191 `change_admission_consumes_presentation_and_interruption_keeps_full_samples`
  - T0387 L216 `identical_change_targets_do_not_restart_and_removing_policy_completes_damage`
  - T0389 L267 `enter_handoff_admits_only_the_latest_pending_target`
- **Partial · Behavior** — [D31] · [adjacent.rs:288][w524] · [adjacent.rs:364][w525] · [fade.rs:53][w551] · [sidebar.rs:480][w702] · [live_length_change_test.exs:162][we641] · [live_length_change_test.exs:202][we642]\
  Check mixed-axis joint release, early enter paint completion versus held geometry and cancellation before the slower deadline.
  - T0390 L310 `finite_sibling_runtime_holds_and_atomically_releases_both_axes_at_all_schedules`
  - T0391 L376 `grouped_weighted_finisher_keeps_full_reservation_for_static_peers`
  - T0392 L415 `completed_enter_retains_geometry_but_not_paint_until_sibling_finishes`
  - T0393 L441 `completed_change_keeps_its_source_only_until_joint_release`
  - T0394 L481 `held_geometry_retargets_from_current_footprint_over_remaining_group_time`
- **Witness · Behavior** — [D30] · [D31] · [adjacent.rs:135][w521] · [adjacent.rs:177][w522] · [repeats.rs:107][w671] · [fill.rs:127][w673] · [shares.rs:74][w767]\
  Adjacent keys start at joint goal; a missed cycle resets only its owner and does not replay opportunities.
  - T0395 L509 `adjacent_segments_use_previous_joint_endpoint_and_reanchor_siblings`
  - T0396 L538 `finite_repeat_resets_source_at_cycle_boundary_without_releasing_the_group`
  - T0397 L574 `looping_foreign_trajectories_are_characterized_per_sampling_schedule`
- **Partial · Mixed** — [D4] · [D5] · [D31] · [opacity_handoff.rs:73][w555] · [sidebar.rs:76][w694] · [stage_isolation_test.exs:883][we877]\
  Fail one of two simultaneous releases. Neither may publish partial geometry or start a successor. Do not inject a corrupt private record or require a single query.
  - T0399 L643 `corrupt_structural_source_does_not_partially_replace_other_tracks_or_samples`
  - T0407 L1058 `simultaneous_parent_groups_use_one_release_query_and_commit_after_layout`
- **Partial · Behavior** — [D31] · [adjacent.rs:442][w526] · [withdraw.rs:5][w757]\
  Cancel the last mover or install a new member exactly at the old barrier; verify hold release and remaining easing.
  - T0400 L728 `cancelling_last_mover_releases_completed_change_sources_in_the_same_sync`
  - T0401 L766 `change_arrival_at_old_barrier_joins_before_completion_and_retargets_the_hold`
- **Partial · Behavior** — [D31] · [sidebar.rs:118][w695] · [unsupported_features_test.exs:752][we995]\
  Static bounds remain legal; enumerate implicit bounded sources and animated min/max on each owner and axis in both policies.
  - T0403 L860 `bounded_static_sources_cannot_enter_implicit_change_runs`
  - T0404 L905 `min_max_keyframes_are_rejected_for_each_owner_and_axis`
- **Retired · Internal** — [D4]\
  Zero allocation of the legacy length workspace is not the retained reservation metric.
  - T0405 L958 `direct_pixels_keep_the_zero_workspace_path`
- **Partial · Mixed** — [D5] · [D31] · [distribution.rs:152][w748] · [opacity_handoff.rs:73][w555]\
  Compare equal visible boxes with distinct residual charges on a failed terminal frame. No private proof packet.
  - T0406 L970 `release_checks_charge_not_just_visible_size_and_preserves_sources_on_failure`
- **Witness · Behavior** — [D5] · [D31] · [enter.rs:431][w568] · [fill_enter.rs:3][w717] · [frame_rate_test.exs:47][we533]\
  Terminal entrance hands back to explicit base and publishes a final idle frame.
  - T0408 L1197 `enter_terminal_release_precedes_explicit_base_handoff_and_requests_final_frame`
- **Partial · Behavior** — [D13] · [D16] · [D31] · [images.rs:88][w518] · [publication.rs:623][w819] · [first_frame_fonts_test.exs:148][we518] · [stage_isolation_test.exs:1251][we886]\
  Cross the exact release with late inherited font metrics or image dimensions. Old readers stay immutable; new layout uses the new operand.
  - T0409 L1241 `release_uses_the_supplied_measurer_and_inherited_font_context`
  - T0413 L1403 `font_load_at_completion_replays_old_typefaces_and_publishes_new_metrics`
  - T0414 L1435 `image_dimensions_at_completion_use_old_facts_and_reflow_the_other_axis`
- **Partial · Behavior** — [D6] · [D31] · [adjacent.rs:244][w523] · [adjacent.rs:364][w525] · [fill_enter.rs:84][w718] · [viewport.rs:436][w745]\
  Test continuous parent size changes including an edit at completion; hold the original interval on both axes.
  - T0410 L1308 `declared_container_completion_edits_work_on_both_axes`
  - T0411 L1332 `continuously_resized_pixel_parent_preserves_the_original_curve_anchor`
  - T0412 L1373 `continuously_changing_held_targets_preserve_the_remaining_interval`
- **Changed · Behavior** — [D31] · [nested_demand.rs:31][w650] · [sampled_layout.rs:427][w685] · [upward.rs:132][w752] · [unsupported_features_test.exs:145][we979]\
  No cross-level release barrier. Check parent offers and independent phases; reject unsupported cyclic pools.
  - T0415 L1484 `dependent_content_fill_scopes_share_native_targets_and_release_together`
- **Partial · Mixed** — [D29] · [D31] · [exit.rs:505][w579] · [exit.rs:701][w583] · [exit.rs:798][w584] · [exit.rs:873][w585] · [identity.rs:236][w591]\
  Check scaled descendants under a mixed-size cut and final resource release. Freeze installed appearance, not private dimension histories.
  - T0416 L1525 `exit_ghosts_remap_sampled_descendant_scopes_and_preserve_captured_pixel_units`
  - T0417 L1606 `exit_dimension_animation_starts_from_the_published_mixed_footprint`
  - T0420 L1702 `direct_pixel_and_paint_exits_do_not_retain_dimension_sources`
- **Gap · Behavior** — [D29]\
  Change the exit duration from 1 to 2 seconds or clear it, then cut before the edit displays. Main chose the incoming policy. [Tested since audit](#follow-ups-since-the-audit) separately from the installed visual source.
  - T0418 L1652 `removal_uses_incoming_exit_policy_not_deferred_visual_policy`
- **Witness · Behavior** — [D4] · [D29] · [exit.rs:102][w571] · [exit.rs:120][w572] · [unsupported_features_test.exs:975][we1003]\
  Capturing a pose must not legalize an invalid exit declaration.
  - T0419 L1684 `exit_capture_does_not_hide_an_unsupported_declared_endpoint`

#### `src/tree/animation/lengths/tests/admission.rs`

- **Partial · Behavior** — [D5] · [D31] · [sidebar.rs:76][w694] · [sidebar.rs:189][w696] · [handoff.rs:60][w726]\
  Compare failed B then A/C, retried B, coalesced ABA and displayed ABA on identical timestamps; check phase and source not generation IDs.
  - T0421 L66 `failed_change_b_then_a_restores_committed_generation_clock_and_source`
  - T0422 L84 `retrying_failed_b_keeps_its_clock_and_source_instead_of_restarting`
  - T0423 L98 `failed_b_then_c_uses_the_first_published_source_and_discards_b`
  - T0424 L114 `coalesced_a_b_a_does_not_allocate_an_unnecessary_generation`
  - T0425 L125 `published_b_then_a_is_a_new_interruption_not_a_restore`
- **Partial · Mixed** — [D2] · [D5] · [D31] · [motion.rs:523][w505] · [disjoint.rs:154][w528] · [fill.rs:233][w675] · [handoff.rs:140][w723] · [handoff.rs:119][w728]\
  Cancellation/remount cannot steal a live clock. Add restoration of the completed hold or regular run after an unpublished detour.
  - T0426 L140 `a_cancelled_unpublished_first_run_leaves_no_idle_history`
  - T0427 L157 `failed_regular_replacement_can_restore_the_original_run`
  - T0428 L206 `cancellation_does_not_retire_committed_owner_until_successful_frame`
  - T0429 L232 `a_regular_remount_with_an_identical_spec_does_not_restore_the_old_clock`
  - T0430 L255 `retry_of_same_target_keeps_a_staged_enter_handoff_on_its_existing_generation`
  - T0431 L320 `restoring_a_completed_committed_owner_restores_its_hold_not_an_idle_declaration`
- **Partial · Behavior** — [D5] · [D31] · [box_handoff.rs:76][w543] · [opacity_handoff.rs:73][w555] · [enter.rs:372][w567] · [stage_isolation_test.exs:883][we877]\
  Cross a pending width handoff with an independent paint successor; retry a rejected moving and releasing frame in both modes.
  - T0432 L390 `held_enter_hands_off_paint_while_width_remains_pending_on_the_same_shared_spec`
  - T0433 L423 `rejected_field_handoff_preserves_committed_pending_masks_and_retry_clock`

#### `src/tree/animation/lengths/tests/application.rs`

- **Partial · Behavior** — [D5] · [D31] · [box_handoff.rs:76][w543] · [opacity_handoff.rs:73][w555] · [enter.rs:372][w567] · [stage_isolation_test.exs:883][we877]\
  Cross a pending width handoff with an independent paint successor; retry a rejected moving and releasing frame in both modes.
  - T0434 L18 `rejected_moving_and_releasing_frames_preserve_pose_sources_and_committed_tracks_in_all_modes`
- **Retired · Internal** — [D5]\
  Legacy preparation identity, stale-input guards, runtime clones and query/refresh authorization. Retained permits a sealed B to install after C is accepted; do not invalidate B on every later mutation.
  - T0435 L52 `changed_frame_inputs_reject_before_application_including_nonrelease_frames`
  - T0436 L92 `preparations_cannot_cross_tree_runtime_or_workspace_identity`
  - T0437 L114 `a_new_preparation_invalidates_an_old_one_without_mutating_presentation`
  - T0439 L155 `a_changed_committed_track_anchor_rejects_before_application`
  - T0443 L271 `a_live_foreign_runtime_cannot_apply_another_owners_preparation`
  - T0445 L320 `a_changed_release_ticket_rejects_before_samples_are_removed`
  - T0446 L344 `unpublished_preparations_are_invalidated_by_runtime_and_scroll_access`
  - T0449 L441 `publication_rejects_an_unqueried_constraint_before_installing_samples`
  - T0451 L486 `same_generation_candidate_mutations_invalidate_prepared_owner_authority`
- **Witness · Mixed** — [D5] · [motion.rs:103][w498] · [sidebar.rs:76][w694] · [stage_isolation_test.exs:1175][we883] · [stage_isolation_test.exs:1744][we906]\
  Only a delivered pose can become the next source; a patch or successful preparation is not a receipt.
  - T0438 L132 `nonrelease_sources_and_tracks_commit_only_after_native_output_and_identical_sync_is_valid`
  - T0440 L178 `native_patch_preserves_published_effective_attrs_and_first_write_until_commit`
  - T0441 L202 `admission_without_an_applied_frame_cannot_acknowledge_sources_or_commit_owners`
- **Retired · Internal** — [D1]\
  Mutable legacy driver entry-point synchronization.
  - T0442 L217 `mutable_public_entrypoints_advance_and_commit_without_external_sync`
- **Partial · Mixed** — [D4] · [D5] · [allocations.rs:2711][w383] · [disjoint.rs:866][w537] · [transforms.rs:442][w737]\
  Check paint-only dropped work and warm heap traffic, not the absence of a particular geometry object.
  - T0444 L286 `paint_only_preparation_has_the_same_authority_without_allocating_geometry_workspace`
- **Witness · Mixed** — [D5] · [D13] · [publication.rs:623][w819] · [first_frame_fonts_test.exs:39][we514] · [first_frame_fonts_test.exs:71][we515] · [stage_isolation_test.exs:1251][we886]\
  A prepared run cannot silently use a different renderer's face. Pin its measured font rather than checking mutable preparation identity.
  - T0447 L376 `font_preparations_cannot_cross_renderer_asset_contexts`
- **Witness · Behavior** — [D5] · [stage_isolation_test.exs:647][we867] · [stage_isolation_test.exs:1375][we891]\
  Text and slider prediction/echo remain tied to installed routes and bounds.
  - T0448 L403 `event_owned_text_and_slider_values_keep_published_attrs_until_native_commit`
- **Witness · Mixed** — [D5] · [D31] · [pixels.rs:42][w658] · [pixels.rs:189][w660] · [regular_pixel_sizes_test.exs:25][we789]\
  Geometry needs ordinary layout even on a clock-only refresh. Check intermediate and terminal widths (235 then 300 in main's fixture).
  - T0450 L461 `refresh_requests_cannot_commit_geometry_without_native_layout`
- **Witness · Behavior** — [D2] · [D5] · [sidebar.rs:189][w696] · [handoff.rs:96][w727] · [stage_isolation_test.exs:1714][we905]\
  A remounted or never-shown owner cannot borrow an old cached source.
  - T0452 L505 `a_cached_frame_on_an_unpublished_remount_is_not_an_implicit_change_source`
- **Changed · Mixed** — [D3] · [D31] · [enter.rs:189][w562] · [unsupported_features_test.exs:685][we993]\
  Preserve a prior accepted operation; an invalid single edit has no partially admitted prefix.
  - T0453 L533 `invalid_direct_ownership_keeps_successfully_admitted_prefix_clocks_on_retry`
- **Partial · Behavior** — [D31] · [pixels.rs:247][w661] · [attr_codec_test.exs:452][we56] · [attr_codec_test.exs:465][we57]\
  Add malformed native finite/loop durations, repeat boundaries and nonfinite timing through both ingress paths.
  - T0454 L568 `invalid_finite_and_loop_timing_is_rejected_before_native_application`

#### `src/tree/animation/lengths/tests/content.rs`

- **Witness · Behavior** — [D31] · [labels.rs:70][w613] · [labels.rs:111][w614] · [labels.rs:216][w616] · [labels.rs:385][w620] · [row.rs:106][w622]\
  Descendant-only changes retarget at root or in a row; equal goals, timing edits and withdrawal must not create spurious runs.
  - T0455 L49 `unchanged_content_declaration_animates_descendant_text_growth_and_shrink`
  - T0456 L87 `content_interruption_uses_the_published_pose_and_incoming_timing`
  - T0457 L127 `equal_content_targets_and_timing_only_edits_do_not_restart`
  - T0460 L271 `removing_content_policy_cancels_motion_and_releases_the_idle_workspace`
  - T0462 L320 `content_ancestors_detect_child_replacement_without_an_owner_attribute_patch`
  - T0468 L550 `root_content_policy_animates_the_same_text_update`
- **Partial · Behavior** — [D5] · [D31] · [labels.rs:308][w618] · [distribution.rs:201][w749] · [stage_isolation_test.exs:1084][we882]\
  Retry a failed natural retarget and reverse before install; prove the original clock survives.
  - T0458 L171 `content_query_and_output_failures_preserve_publication_and_retry_clocks`
  - T0461 L290 `content_reversal_after_failed_retarget_restores_committed_identity`
- **Partial · Behavior** — [D31] · [accordion.rs:98][w506] · [labels.rs:191][w615] · [sidebar.rs:555][w703]\
  Natural width and height in combination at multiple scales need a supported-site test or an explicit refusal case.
  - T0459 L209 `content_both_axes_use_joint_native_destinations_at_all_scales`
- **Witness · Behavior** — [D16] · [D23] · [D31] · [images.rs:88][w518] · [row.rs:260][w624] · [first_frame_fonts_test.exs:148][we518]\
  Font/image completion supplies live metrics without rewriting the model; measure only bound art.
  - T0463 L351 `content_changes_follow_supplied_metric_epochs_without_a_model_edit`
  - T0464 L397 `content_changes_use_frozen_image_facts_without_hydration`
- **Partial · Mixed** — [D1] · [D31] · [sampled_layout.rs:830][w693] · [frame_rate_test.exs:47][we533]\
  Assert idle natural observers alone cause no layout, timing samples or periodic publication.
  - T0465 L458 `idle_content_watchers_do_not_force_layout_or_queries`
- **Changed · Behavior** — [D31] · [sampled_layout.rs:427][w685] · [natural.rs:38][w751] · [unsupported_features_test.exs:145][we979]\
  Ordinary current offers, not shared ancestor destination clocks. Child ticks are not edits; reject unqualified child-dependent endpoints.
  - T0466 L485 `nested_content_policies_share_destinations_without_sample_feedback`
  - T0467 L515 `content_policy_first_mount_does_not_turn_child_animation_ticks_into_changes`

#### `src/tree/animation/lengths/tests/continuation.rs`

- **Witness · Behavior** — [D6] · [D30] · [D31] · [viewport.rs:79][w741] · [upward.rs:132][w752] · [foreign.rs:262][w630] · [repeats.rs:107][w671]\
  Later segments preserve remaining progress and current scaled offers even after skipped cycles.
  - T0469 L29 `later_pixel_segments_preserve_dependent_curve_anchors_through_joint_completion`
  - T0470 L52 `later_pixel_segments_follow_all_curves_rates_and_scales`
  - T0474 L226 `later_pixel_segments_preserve_parent_scoped_charges_with_local_scale`
  - T0475 L270 `pixel_segment_continuations_reset_across_skipped_cycles_without_replaying_them`
- **Partial · Mixed** — [D5] · [D31] · [timing.rs:214][w295] · [feedback.rs:302][w606] · [stage_isolation_test.exs:979][we879]\
  Across each named boundary, reject a real draw, then retry with the old pose still authoritative. Corrupt forecast/witness injection is obsolete.
  - T0471 L111 `pixel_continuation_witness_and_output_failures_preserve_publication_and_retry_clocks`
  - T0472 L143 `pixel_continuation_cannot_launder_corrupted_dependent_terminal_footprints`
  - T0473 L179 `pixel_equivalence_checks_foreign_policy_in_native_layout_before_and_after_the_frame`
  - T0478 L434 `mixed_ancestor_witnesses_validate_foreign_goals_and_keep_failed_output_retry_safe`
  - T0483 L697 `pixel_wrapper_release_proofs_keep_intrinsic_corruption_checks_and_retry_clocks`
  - T0485 L837 `pixel_boundary_release_keeps_native_corruption_checks_and_failed_output_retry_clocks`
  - T0488 L1033 `mixed_boundary_proofs_preserve_corruption_checks_and_failed_attempts`
  - T0496 L1462 `independence_witness_failures_preserve_sources_and_retry_clocks`
  - T0502 L1861 `coupled_release_failures_and_corrupt_forecasts_do_not_publish_or_restart`
  - T0509 L2293 `ongoing_feedback_retries_preserve_published_sources_and_the_original_clock`
  - T0513 L2563 `historical_clock_receipts_reject_corruption_and_retry_the_original_admission`
- **Changed · Behavior** — [D31] · [nested_demand.rs:31][w650] · [sampled_layout.rs:427][w685] · [upward.rs:132][w752] · [upward.rs:173][w753] · [live_upward_test.exs:8][we662]\
  Do not reproduce upward reservations or shared-clock proof. Test independent nested easing, fill wrappers and definite cutoffs using current offers.
  - T0476 L313 `mixed_parent_clocks_preserve_dependent_anchors_and_native_release`
  - T0477 L367 `mixed_ancestor_footprints_follow_curves_and_all_frame_rates_at_each_scale`
  - T0479 L503 `finite_fill_parents_share_full_intrinsic_destinations_with_children`
  - T0480 L539 `intrinsic_group_links_cross_static_fill_wrappers_but_not_fixed_axis_boundaries`
  - T0481 L584 `shared_clock_evidence_checks_each_consumers_dependency_direction`
  - T0482 L660 `looping_pixel_wrappers_drive_both_ancestor_and_descendant_group_members`
- **Partial · Behavior** — [D30] · [D31] · [adjacent.rs:177][w522] · [repeats.rs:6][w670] · [fill.rs:127][w673] · [shares.rs:74][w767]\
  Sample immediately before, at and after another owner's segment/repeat reset when a finite sibling finishes. No replay or rewind.
  - T0484 L777 `finite_release_replays_pixel_clock_segment_and_cycle_boundaries_without_rewinding_them`
  - T0486 L894 `pixel_cycle_release_exception_does_not_preserve_a_moving_anchor_across_a_reset`
  - T0487 L948 `finite_release_follows_mixed_parent_segment_and_repeat_boundaries`
  - T0491 L1203 `mixed_boundary_release_does_not_preserve_nonrelease_anchors_across_resets`
- **Partial · Behavior** — [D6] · [D31] · [feedback.rs:359][w608] · [fill.rs:277][w676] · [distribution.rs:152][w748]\
  Check full sibling charges on coincident boundaries, including equal-size offers and a foreign two-axis change; not only final width.
  - T0489 L1111 `content_boundary_release_matches_native_full_footprints_not_pixel_lowering`
  - T0490 L1161 `retained_pixel_intervals_use_full_boundary_witnesses_at_finite_release`
  - T0492 L1232 `weighted_foreign_boundary_releases_preserve_parent_pool_charges`
  - T0493 L1300 `mixed_boundary_resolves_both_foreign_axes_before_joint_release`
- **Witness · Behavior** — [D31] · [feedback.rs:133][w604] · [feedback.rs:359][w608] · [viewport.rs:339][w744] · [shares.rs:184][w769]\
  Independent panels must not stall each other; same-pool peers must affect only their shared forecast.
  - T0494 L1380 `unrelated_mixed_panels_do_not_restart_or_block_a_finite_child`
  - T0495 L1410 `same_pool_mixed_changes_are_not_mistaken_for_independence`
  - T0497 L1512 `independent_boundary_panels_follow_curves_at_each_scale_and_query_order`
- **Partial · Mixed** — [D5] · [D31] · [feedback.rs:359][w608] · [shares.rs:290][w770] · [stage_isolation_test.exs:979][we879]\
  Reject a release during a foreign loop's continuation, retain the previous pose, then retry. No injected historical query required.
  - T0498 L1587 `release_checks_the_actual_continued_foreign_sample_before_publication`
- **Retired · Internal** — [D31]\
  Terminal query accounting, input cohorts and continuation witnesses are old solver internals.
  - T0499 L1631 `retired_query_work_includes_terminal_queries_without_retaining_a_workspace`
- **Partial · Mixed** — [D1] · [D31] · [disjoint.rs:564][w533] · [sampled_layout.rs:830][w693] · [viewport.rs:339][w744]\
  Bound work as independent consumers multiply; verify no change to remote geometry rather than a particular number of shared queries.
  - T0500 L1668 `independent_consumers_share_only_matching_native_input_cohorts`
- **Partial · Behavior** — [D30] · [D31] · [feedback.rs:39][w602] · [feedback.rs:68][w603] · [feedback.rs:359][w608] · [several.rs:4][w610] · [shares.rs:290][w770] · [live_length_change_test.exs:261][we645]\
  Frozen foreign loop charges and missed boundaries have coverage. Add cancellation during a hold, simultaneous axes and dense versus sparse schedule comparison.
  - T0501 L1747 `coupled_mixed_deadlines_use_frozen_loop_presentations_and_native_release`
  - T0503 L1975 `multiple_coupled_loop_boundaries_use_one_joint_release_and_stable_clocks`
  - T0505 L2092 `coupled_release_certifies_both_axes_together`
  - T0506 L2130 `ongoing_mixed_feedback_preserves_the_finite_curve_and_frozen_driver`
  - T0507 L2161 `continuous_feedback_follows_native_targets_on_original_curves_across_schedules`
  - T0508 L2252 `coupled_hold_keeps_its_admitted_interval_when_the_other_finite_owner_is_cancelled`
  - T0510 L2373 `ongoing_feedback_resets_only_the_anchor_at_foreign_interval_boundaries`
- **Changed · Behavior** — [D31] · [upward.rs:132][w752] · [upward.rs:173][w753] · [live_upward_test.exs:69][we663]\
  Parent and child consume current effective offers, not an upward terminal forecast.
  - T0504 L2027 `upward_enter_and_change_owners_release_against_native_loop_forecasts`
- **Partial · Behavior** — [D6] · [D25] · [D31] · [pixels.rs:189][w660] · [pixels.rs:478][w665] · [sampled_layout.rs:427][w685] · [slider.rs:166][w937]\
  Cross wrap-dependent height and width with turn, scale, imposed slots, interrupted repeats and release. Separate unsupported feedback from independent fields.
  - T0511 L2457 `self_axis_wrapping_feedback_preserves_the_height_curve_and_width_clock`
  - T0512 L2517 `numeric_and_resolved_inputs_compose_under_native_rotation_and_scale`
  - T0516 L2726 `composed_feedback_respects_native_parent_imposed_sizes`
  - T0517 L2761 `self_axis_independence_does_not_reanchor_the_loop`
  - T0518 L2791 `a_rotated_mixed_driver_can_also_have_a_numeric_axis`
  - T0519 L2823 `noncanonical_self_and_cross_axis_repeats_interruptions_and_failures_preserve_admission_clocks`
- **Partial · Mixed** — [D5] · [D31] · [viewport.rs:436][w745] · [wrapped.rs:265][w762] · [stage_isolation_test.exs:979][we879]\
  Combine a viewport edit, member replacement and loop boundary before one claim; require the installed source, not historical receipt bytes.
  - T0514 L2626 `model_viewport_and_mixed_boundary_release_replay_original_joint_inputs`
  - T0515 L2679 `seed_membership_changes_at_coupled_release_use_native_receipts`

#### `src/tree/animation/lengths/tests/driver.rs`

- **Witness · Behavior** — [D6] · [D31] · [sidebar.rs:1502][w714] · [viewport.rs:436][w745] · [live_length_change_test.exs:370][we651]\
  A changed viewport at the deadline supplies the native release constraint; no old-box snap.
  - T0520 L38 `driver_full_active_dirty_replay_observes_the_same_real_release`
  - T0521 L106 `driver_deadline_viewport_resize_releases_at_the_new_native_pose`
- **Partial · Mixed** — [D4] · [D5] · [D31] · [timing.rs:214][w295] · [accordion.rs:190][w508] · [images.rs:208][w520] · [opacity_handoff.rs:73][w555] · [stage_isolation_test.exs:883][we877]\
  Inject refusal before and at release after model/offer changes. Verify no premature retirement, exactly one recovery and intact charge; drop private preimage corruption checks.
  - T0522 L157 `viewport_release_rejects_corruption_and_failed_witness_retries_in_the_new_viewport`
  - T0523 L247 `driver_corrupt_charge_cannot_hide_behind_equal_visible_size_or_paint_patch`
  - T0525 L322 `driver_injects_source_and_target_failures_without_publishing_the_candidate_owner`
  - T0526 L377 `injected_release_failure_retains_the_same_publication_and_recovers_once`
  - T0527 L401 `declared_container_completion_edits_retry_without_restoring_the_old_model`
  - T0528 L453 `model_preimages_cannot_hide_corrupted_terminal_reservations`
  - T0529 L491 `model_release_requires_preimages_and_unchanged_published_topology`
  - T0530 L525 `continuous_pixel_contexts_validate_cached_targets_and_retry_failed_witnesses`
  - T0531 L622 `cancelling_a_sibling_preserves_in_flight_hold_work_through_query_failure`
  - T0535 L749 `dependent_scopes_validate_joint_release_before_publishing_or_retiring`
- **Witness · Behavior** — [D5] · [motion.rs:103][w498] · [stage_isolation_test.exs:1479][we896]\
  Preparation alone cannot publish.
  - T0524 L291 `driver_distinguishes_successful_preparation_from_publication`
- **Partial · Behavior** — [D31] · [adjacent.rs:288][w524] · [adjacent.rs:442][w526]\
  Add a same-goal arrival while held; it must not stretch the surviving trajectory.
  - T0532 L662 `arriving_sibling_does_not_extend_an_unchanged_hold_trajectory`
- **Partial · Behavior** — [D5] · [D27] · [D31] · [pixels.rs:386][w664] · [stage_isolation_test.exs:1251][we886] · [stage_isolation_test.exs:2052][we916]\
  Combine focus/style metric changes or a newly scrollable range with a terminal receipt; no rewind of newer input.
  - T0533 L691 `interaction_metrics_at_completion_replay_old_seeds_without_rewinding_live_input`
  - T0534 L730 `initially_empty_scroll_ranges_still_capture_later_runtime_scroll_input`

#### `src/tree/animation/lengths/tests/receipts.rs`

- **Partial · Behavior** — [D2] · [D5] · [D31] · [motion.rs:523][w505] · [sidebar.rs:189][w696] · [fill_enter.rs:168][w719]\
  Reject obsolete acknowledgements after same-timestamp replacement, including a distinct terminal goal on the same occurrence.
  - T0536 L39 `same_time_change_replacements_get_new_generations_and_keep_the_presented_source`
  - T0537 L76 `separately_presented_regular_restarts_at_the_same_time_do_not_alias`
  - T0541 L180 `a_delayed_receipt_cannot_retire_a_new_same_node_change_or_its_source`
  - T0542 L214 `a_changed_track_terminal_or_generation_cannot_be_committed_by_an_old_receipt`
- **Retired · Internal** — [D5]\
  Mutable preparation cloning, exact anchor equality and replay rules are replaced by immutable scene ownership.
  - T0538 L103 `ready_receipt_rejects_each_changed_frame_input_without_retiring_tracks`
  - T0539 L127 `ready_receipt_rejects_an_advanced_clock_but_allows_identical_sync`
  - T0540 L144 `a_ready_receipt_cannot_commit_in_a_cloned_runtime_or_geometry_workspace`
  - T0546 L351 `presentation_anchoring_preserves_run_generation_but_invalidates_a_prepared_clock`
- **Partial · Mixed** — [D4] · [D31] · [box_handoff.rs:168][w545] · [fade.rs:111][w552] · [opacity_handoff.rs:165][w557]\
  Test exhaustion without ID reuse or partial release. Capacity is exercised; generation wrap is a separate boundary.
  - T0543 L240 `generation_exhaustion_is_typed_and_does_not_wrap_or_prepare_a_frame`
  - T0544 L287 `exhausted_handoff_capacity_preserves_the_entire_ready_group`
  - T0545 L323 `generation_exhaustion_preserves_a_completed_enter_during_model_sync`

#### `src/tree/animation/lengths/tests/regular.rs`

- **Partial · Behavior** — [D5] · [D30] · [D31] · [disjoint.rs:154][w528] · [disjoint.rs:1208][w541] · [enter.rs:372][w567] · [enter.rs:509][w569] · [sidebar.rs:1011][w709]\
  Test skipped multisegment regular handoff, reversal and cancellation during an early geometry hold. Distinguish paint start from geometry release.
  - T0547 L24 `regular_paint_hands_off_while_geometry_waits_then_uses_its_own_admitted_clock`
  - T0548 L58 `rejected_regular_handoff_retries_the_same_spec_source_and_clock`
  - T0549 L83 `reversing_an_unpublished_regular_replacement_restores_all_selected_run_clocks`
  - T0550 L118 `skipped_regular_handoffs_are_bounded_and_completed_sources_are_released`
  - T0551 L162 `cancelling_pending_regular_geometry_drops_the_old_spec_without_waiting_for_release`
  - T0552 L185 `regular_field_handoff_supports_cold_multisegment_sampling_without_replaying_boundaries`

#### `src/tree/animation/lengths/tests/rendered.rs`

- **Partial · Behavior** — [D5] · [D31] · [live_length_change_test.exs:24][we635] · [live_length_change_test.exs:41][we638] · [live_length_change_test.exs:287][we647] · [live_length_change_test.exs:659][we661]\
  Positive length cases exist; no blanket evidence for every supported pair × owner × retained replay.
  - T0553 L103 `all_supported_length_pairs_and_owners_paint_real_geometry_and_replay_retained_scenes`
- **Witness · Behavior** — [D5] · [D27] · [D31] · [pixels.rs:189][w660] · [pixels.rs:386][w664] · [unsupported_features_test.exs:931][we1001]\
  Port resize updates clipping and clamped progress in the sampled drawing.
  - T0554 L255 `animated_scroll_viewports_clip_pixels_and_hits_and_clamp_offsets_in_real_layout`
- **Partial · Behavior** — [D5] · [D16] · [D31] · [images.rs:88][w518] · [publication.rs:623][w819] · [stage_isolation_test.exs:1251][we886]\
  Combine a same-size pixel swap or font replacement with the exact animation deadline; compare old and new captures and clocks.
  - T0555 L399 `font_only_and_combined_deadline_inputs_preserve_old_rasters_and_match_fresh_native_output`
  - T0556 L519 `equal_size_image_replacement_changes_rasters_without_restarting_dimension_clocks`
- **Partial · Mixed** — [D1] · [D5] · [allocations.rs:2576][w381] · [stage_isolation_test.exs:1350][we890] · [stage_isolation_test.exs:1988][we914]\
  Listener change on a motion tick must invalidate eligibility even when drawing is unchanged. No registry-cache contract.
  - T0557 L579 `geometry_pulses_reuse_registry_eligibility_but_external_handler_edits_invalidate_it`
  - T0558 L629 `registry_eligibility_cache_invalidates_runtime_and_nearby_topology_changes`
- **Partial · Behavior** — [D5] · [D31] · [live_length_change_test.exs:261][we645] · [live_length_change_test.exs:487][we655] · [stage_isolation_test.exs:954][we878]\
  Assert pixels and inverse hits at mixed resets for each admitted owner, including a rejected boundary.
  - T0559 L672 `mixed_parent_reset_releases_all_owners_with_matching_pixels_and_hits`
  - T0560 L839 `coupled_peer_release_matches_pixels_and_hits_for_every_owner`

#### `src/tree/animation/lengths/tests/transport.rs`

- **Partial · Behavior** — [D2] · [D25] · [D31] · [pixels.rs:103][w659] · [nearby_layers_test.exs:255][we722] · [viewport_constraints_test.exs:125][we1047]\
  Keyed moves are covered statically. Move a running or held owner between parent kinds, roles, root and scales; verify first installed source, units, deadline and post-move interruption.
  - T0561 L69 `same_mount_reparent_preserves_published_box_and_native_release`
  - T0562 L97 `native_transport_maps_roles_and_units_without_lowering_own_channels`
  - T0563 L202 `transport_failure_second_move_and_unpublished_reversal_keep_first_source`
  - T0564 L249 `promotion_to_root_transports_the_same_mounted_owner`
  - T0568 L435 `moving_a_held_owner_keeps_its_admitted_deadline`
  - T0569 L473 `transport_at_segment_repeat_boundaries_preserves_mount_and_run_clock`
  - T0570 L508 `rotated_transport_preserves_native_source_channels`
  - T0571 L531 `change_handoff_during_move_uses_first_published_native_source`
  - T0574 L760 `replacing_parent_kind_captures_child_provenance_before_overwrite`
  - T0577 L865 `numeric_moves_enter_native_transport_without_changing_the_normal_pixel_fast_path`
  - T0578 L891 `both_axes_transport_through_one_joint_native_source_and_release`
  - T0579 L934 `multi_edit_orphan_root_wrappers_preserve_first_sources_across_clock_boundaries`
  - T0580 L1060 `actual_root_ignores_stale_nearby_parent_roles_without_interrupting_its_curve`
- **Gap · Behavior** — [D2] · [D14] · [D15] · [D29] · [D31]\
  Move an animating float or decorated inline across a deadline and then cut it. Assert reflow, line-local ink, inverse and ghost cleanup or atomic rejection.
  - T0565 L269 `declared_float_handoff_and_due_move_are_native_and_transactional`
  - T0584 L1374 `rebased_inline_decorations_survive_dimension_transport_alignment_and_ghost_cleanup`
- **Retired · Internal** — [D31]\
  Relabelling forged structural and clock receipts.
  - T0566 L320 `corrupt_structural_source_and_clock_receipts_cannot_be_relabelled`
- **Partial · Mixed** — [D2] · [D31] · [adjacent.rs:442][w526] · [feedback.rs:133][w604] · [wrapped.rs:224][w761]\
  Reparent a held peer into another allocation, undo without display and change membership at release. No group-ticket identity assertion.
  - T0567 L390 `transported_coupled_forecasts_keep_new_scope_and_leaf_clock_evidence`
  - T0575 L785 `unpublished_held_detour_restores_committed_group_membership`
  - T0582 L1258 `arrivals_and_cancellations_at_migrated_hold_barriers_keep_native_joint_release`
- **Witness · Behavior** — [D2] · [D31] · [enter.rs:97][w560] · [sidebar.rs:189][w696]\
  Remount cannot inherit an old receipt or clock.
  - T0572 L561 `root_replacement_and_remount_do_not_inherit_old_clocks_or_sources`
- **Gap · Behavior** — [D2] · [D5] · [D31]\
  Move an active owner while assets, predicted input, scroll, viewport and scale all change; establish accepted combinations and verify installed units.
  - T0573 L605 `transport_replays_joint_asset_runtime_scroll_viewport_and_scale_inputs`
- **Partial · Behavior** — [D2] · [D29] · [exit.rs:415][w577] · [identity.rs:206][w590] · [list_row.rs:431][w600]\
  Exercise a failed terminal install after a moved owner departs and its name is reused; no duplicate ink or input.
  - T0576 L829 `ghost_after_transport_uses_new_native_baseline_and_retries_cleanup`
  - T0581 L1094 `complex_ghost_transport_and_remount_survive_interrupted_terminal_cleanup`
- **Changed · Behavior** — [D2] · [D3] · [sidebar.rs:189][w696] · [stage_isolation_test.exs:1714][we905]\
  Accepted absence ends identity; a closed move within one replacement differs from clear then reattach.
  - T0583 L1330 `clearing_an_orphan_root_before_reattachment_keeps_its_published_source`

#### `src/tree/animation/source/tests.rs`

- **Partial · Mixed** — [D2] · [D5] · [D31] · [sidebar.rs:76][w694] · [sidebar.rs:320][w699] · [stage_isolation_test.exs:1175][we883]\
  Keep first installed sources through coalescing, equivalent repatch and a move; add failed-prefix reversal without history checks.
  - T0585 L54 `first_write_survives_coalescing_and_failed_prefix_then_releases_on_frame`
  - T0587 L148 `same_declaration_does_not_replace_scaled_presentation_or_create_history`
  - T0589 L235 `reparent_captures_old_scope_before_parent_links_change`
- **Partial · Behavior** — [D6] · [D31] · [labels.rs:70][w613] · [labels.rs:191][w615] · [row.rs:106][w622] · [ordinary_endpoints.rs:93][w652]\
  Verify explicit text resizes, intrinsic versus clipped width and following positions across scales; no manual-width shortcut required.
  - T0586 L112 `manual_text_width_facts_match_fresh_layout_at_each_scale`
  - T0591 L294 `content_column_in_row_uses_layout_instead_of_leaving_sibling_positions_stale`
  - T0592 L325 `fixed_column_overflow_and_intrinsic_width_remain_distinct`
  - T0594 L381 `dimension_owned_text_does_not_take_the_manual_resize_shortcut`
- **Partial · Mixed** — [D31] · [distribution.rs:152][w748] · [ordinary_endpoints.rs:236][w654] · [sidebar.rs:118][w695]\
  Equal dimensions may have different charges; painting or policy edits must not fabricate a new geometric source.
  - T0588 L179 `captured_mixed_footprints_do_not_become_compatible_pixel_sources`
  - T0590 L268 `model_effects_exclude_animation_policy_and_paint_only_edits`
- **Partial · Behavior** — [D2] · [D4] · [D31] · [identity.rs:11][w587] · [sidebar.rs:189][w696]\
  Add empty-tree release while a source is pinned and prove final reclamation.
  - T0593 L353 `remount_and_empty_tree_frames_release_pending_sources`

#### `src/tree/animation/timing.rs`

- **Witness · Behavior** — [D30] · [D31] · [motion.rs:293][w501] · [foreign.rs:207][w629] · [fill.rs:277][w676] · [sidebar.rs:1011][w709]\
  Check cycle and terminal phases and remaining eased intervals rather than restarting a full curve.
  - T0595 L152 `boundaries_include_cycle_and_terminal_phase`
  - T0596 L178 `remaining_curves_preserve_the_original_interval`

### Declarations and invalidation

#### `src/tree/attrs.rs`

- **Witness · Behavior** — [D3] · [D6] · [D25] · [tests.rs:531][w373] · [attr_codec_test.exs:73][we35] · [attr_codec_test.exs:91][we37] · [emrg_roundtrip_test.exs:36][we1156] · [emrg_roundtrip_test.exs:528][we1164] · [tree_test.exs:146][we1233]\
  Core dimensions, transforms, uniform padding, radius and alignment survive retained decoding and drive geometry.
  - T0597 L1339 `test_decode_empty_attrs`
  - T0598 L1346 `test_decode_length_fill`
  - T0599 L1354 `test_decode_length_px`
  - T0600 L1363 `test_decode_length_min_max`
  - T0601 L1388 `test_decode_layout_scale`
  - T0602 L1397 `test_decode_layout_rotate`
  - T0603 L1406 `test_decode_padding_uniform`
  - T0604 L1415 `test_decode_border_radius_corners`
  - T0605 L1435 `test_decode_align`
- **Witness · Behavior** — [D3] · [D12] · [attr_codec_test.exs:9][we32] · [attr_codec_test.exs:101][we38] · [attr_codec_test.exs:426][we54] · [gradient_test.exs:21][we537] · [linear_even_spacing_test.exs:53][we604]\
  Verify RGB/RGBA, content, boolean, paired spacing and the even flag on new wire.
  - T0606 L1444 `test_decode_color_rgb`
  - T0607 L1459 `test_decode_color_rgba`
  - T0608 L1475 `test_decode_content`
  - T0609 L1483 `test_decode_bool`
  - T0610 L1491 `test_decode_spacing_xy`
  - T0611 L1502 `test_decode_space_evenly`
- **Partial · Behavior** — [D3] · [D27] · [scrolling_test.exs:30][we833] · [scrolling_test.exs:173][we838]\
  Confirm native ingress for both controller axes including an out-of-range value; do not treat legacy pixel offsets as the new controller.
  - T0612 L1510 `test_decode_scroll_offsets`
- **Witness · Behavior** — [D3] · [D28] · [attr_codec_test.exs:115][we40] · [attr_codec_test.exs:129][we42] · [attr_codec_test.exs:147][we43] · [attr_codec_test.exs:167][we44] · [attr_codec_test.exs:174][we45] · [attr_codec_test.exs:595][we71] · [scroll_inputs_test.exs:78][we821] · [scroll_inputs_test.exs:254][we826] · [single_line_edit_test.exs:33][we844] · [mouse_listeners_test.exs:23][we685]\
  Event presence and focus-on-mount are declarations; dispatch is tested separately from payload encoding.
  - T0613 L1522 `test_decode_on_click`
  - T0614 L1530 `test_decode_mouse_events`
  - T0633 L1944 `test_decode_on_change`
  - T0634 L1951 `test_decode_focus_events`
  - T0635 L1959 `test_decode_focus_on_mount`
  - T0638 L2010 `test_decode_on_press`
  - T0639 L2017 `test_decode_swipe_events`
- **Witness · Behavior** — [D3] · [D13] · [D25] · [attr_codec_test.exs:66][we34] · [font_spacing_test.exs:76][we527] · [transforms.rs:37][w730] · [materials.rs:465][w638]\
  Signed typography, move, turn, scale and opacity drive real retained results.
  - T0615 L1541 `test_decode_font_decoration_and_spacing`
  - T0616 L1556 `test_decode_move_x`
  - T0617 L1565 `test_decode_move_y`
  - T0618 L1574 `test_decode_rotate`
  - T0619 L1583 `test_decode_scale`
  - T0620 L1592 `test_decode_alpha`
- **Partial · Behavior** — [D3] · [D31] · [attr_codec_test.exs:91][we37] · [sidebar.rs:118][w695]\
  Keep static min/max; add hand-built animated-bound rows across change/regular/enter/exit and assert atomic refusal.
  - T0621 L1601 `min_max_lengths_decode_statically_but_not_in_animation_payloads`
- **Witness · Behavior** — [D3] · [D31] · [attr_codec_test.exs:303][we50] · [attr_codec_test.exs:335][we51] · [attr_codec_test.exs:400][we53] · [enter.rs:51][w559] · [exit.rs:245][w574] · [transforms.rs:161][w731]\
  Regular, entrance and exit declarations reach distinct lifecycle behavior.
  - T0622 L1657 `test_decode_animate`
  - T0623 L1688 `test_decode_animate_enter`
  - T0624 L1721 `test_decode_animate_exit`
- **Partial · Behavior** — [D3] · [D31] · [attr_codec_test.exs:234][we48] · [attr_codec_test.exs:265][we49] · [attr_codec_test.exs:480][we58] · [interaction_styles_test.exs:88][we582] · [interaction_styles_test.exs:175][we585]\
  Exercise each state nested decoration in native sparse replacement as well as DSL roundtrip, including shadow stack and spacing.
  - T0625 L1754 `test_decode_mouse_over_attrs`
  - T0626 L1768 `test_decode_mouse_over_box_shadows`
  - T0627 L1799 `test_decode_mouse_over_font_decoration_and_spacing`
  - T0628 L1819 `test_decode_mouse_over_border_and_font_attrs`
  - T0630 L1879 `test_decode_focused_and_mouse_down_styles`
  - T0647 L2192 `test_decode_mouse_over_svg_color`
- **Witness · Behavior** — [D3] · [D4] · [attribute_table.rs:380][w397] · [attr_codec_test.exs:570][we67] · [attr_codec_test.exs:582][we69]\
  Reject prohibited state fields even in dormant variants.
  - T0629 L1864 `test_decode_mouse_over_rejects_non_decorative_tag`
  - T0631 L1921 `test_decode_focused_rejects_non_decorative_tag`
- **Witness · Behavior** — [D3] · [attr_codec_test.exs:500][we60] · [attr_codec_test.exs:511][we61] · [attr_codec_test.exs:518][we62] · [attr_codec_test.exs:525][we63] · [attr_codec_test.exs:557][we66] · [emrg_roundtrip_test.exs:528][we1164]\
  Per-edge and uniform widths, styles and ordered shadows survive encoding; pixel quality is separate.
  - T0632 L1935 `test_decode_border_width_uniform`
  - T0640 L2027 `test_decode_border_width_sides`
  - T0641 L2047 `test_decode_border_style_variants`
  - T0642 L2065 `test_decode_box_shadows`
  - T0643 L2088 `test_decode_box_shadows_multiple`
  - T0644 L2116 `test_decode_box_shadow_inset`
- **Witness · Behavior** — [D3] · [D28] · [attribute_table.rs:409][w398] · [attr_codec_test.exs:217][we47] · [virtual_keys_test.exs:158][we1053]\
  Text/key virtual descriptors and hold validation.
  - T0636 L1966 `test_decode_virtual_key_text_and_key_with_hold_event`
  - T0637 L1995 `test_decode_virtual_key_rejects_unknown_hold_tag`
- **Changed · Behavior** — [D3] · [D21] · [attr_codec_test.exs:624][we75] · [attr_codec_test.exs:633][we76] · [svg_pictures_test.exs:177][we957]\
  No preloaded IDs; verify logical, authorized absolute and owned byte sources instead of legacy variants.
  - T0645 L2131 `test_decode_image_source_variants`
- **Witness · Behavior** — [D3] · [D20] · [attr_codec_test.exs:588][we70] · [emerge_skia_test.exs:380][we1125] · [emerge_skia_test.exs:400][we1126]\
  SVG tint and expected-kind enforcement.
  - T0646 L2175 `test_decode_svg_color_and_expected`
- **Partial · Behavior** — [D3] · [D31] · [gradient_test.exs:50][we539] · [gradient_test.exs:183][we543] · [materials.rs:256][w634] · [materials.rs:768][w642]\
  Test all malformed lengths/tags, nested gradients and every truncated prefix directly at native ingress, including inactive styles.
  - T0648 L2218 `decode_multicolor_gradient_model_and_nested_styles`
  - T0649 L2259 `gradient_decoder_rejects_malformed_payloads`
  - T0650 L2280 `shared_color_payload_decodes_in_every_color_slot_and_rejects_nested_gradients`

#### `src/tree/deserialize.rs`

- **Changed · Mixed** — [D3] · [tests.rs:531][w373] · [emrg_roundtrip_test.exs:36][we1156]\
  The v9 header is retired. Still require empty/live replacements, bad magic/version rejection and unchanged state on both ingresses.
  - T0651 L231 `test_decode_empty_tree`
  - T0652 L238 `test_invalid_magic`
  - T0653 L245 `test_unsupported_version`
  - T0654 L256 `test_decode_single_node`
  - T0655 L287 `test_decode_with_attrs`

#### `src/tree/element.rs`

- **Partial · Behavior** — [D3] · [emrg_roundtrip_test.exs:36][we1156] · [emrg_roundtrip_test.exs:326][we1159] · [emrg_roundtrip_test.exs:363][we1160] · [emrg_roundtrip_test.exs:434][we1162] · [emrg_roundtrip_test.exs:601][we1166]\
  Pin all kind tags and unknown tags against current wire, including WrappedColumn.
  - T0656 L4181 `test_element_kind_from_tag`
- **Retired · Internal** — [D1]\
  Topology stamps, damage classes, registry rebuild paths and generation counters are not contracts. Test final ordering and stale-reader invalidation on the retained passes instead.
  - T0657 L4198 `topology_versions_bump_for_child_order_changes_but_not_noop_writes`
  - T0658 L4242 `topology_versions_bump_for_nearby_slot_changes_but_not_noop_writes`
  - T0659 L4297 `transform_animation_refresh_dirty_preserves_content_paint_generation`
  - T0660 L4332 `refresh_damage_tracks_render_registry_and_descendant_paths`
- **Partial · Mixed** — [D27] · [scrollbars.rs:147][w352] · [scrollbars.rs:369][w353] · [scrolling_test.exs:113][we836]\
  Verify both axis transitions, clamping and disabled-axis hover withdrawal, not tri-state storage.
  - T0661 L4385 `test_scrollbar_hover_axis_is_tri_state`
  - T0662 L4425 `test_apply_scroll_axis_helpers`
  - T0663 L4458 `test_apply_scroll_axis_helpers_clamp_to_bounds`
  - T0664 L4491 `test_set_scrollbar_hover_axis_noop_when_axis_disabled`
- **Witness · Mixed** — [D5] · [D28] · [interaction_styles_test.exs:10][we580] · [interaction_styles_test.exs:49][we581] · [mouse_listeners_test.exs:23][we685] · [mouse_listeners_test.exs:177][we690]\
  Installed focus, event-only hover, down and leave effects, not active-bit mutators.
  - T0665 L4514 `test_set_mouse_over_active_requires_mouse_over_attrs`
  - T0666 L4535 `test_set_mouse_over_active_toggles_state`
  - T0667 L4571 `test_set_mouse_over_active_tracks_event_only_hover`
  - T0668 L4605 `test_set_mouse_down_active_requires_mouse_down_attrs`
  - T0669 L4626 `test_set_mouse_down_active_toggles_state`
  - T0670 L4659 `test_set_focused_active_toggles_state`
- **Partial · Behavior** — [D5] · [D28] · [editor.rs:451][w316] · [single_line_selection_test.exs:39][we848] · [text_composition_test.exs:66][we976]\
  Combine shortened Unicode content with focus loss, preedit and stale ranges before a display handoff.
  - T0671 L4685 `text_edit_positions_normalize_against_native_content_not_previous_frame`
  - T0672 L4722 `test_set_text_input_content_updates_and_clamps_runtime`
  - T0676 L4839 `test_set_text_input_runtime_normalizes_focus_selection_and_preedit`
- **Partial · Mixed** — [D1] · [D28] · [multiline_geometry_test.exs:134][we701] · [allocations.rs:2265][w376]\
  Check fixed and fill single-line edits repaint without moving peers or remeasuring unrelated readers.
  - T0673 L4769 `test_set_fixed_text_input_content_is_paint_only`
  - T0674 L4791 `test_set_fill_width_text_input_content_is_paint_only`
- **Retired · Internal** — [D1]\
  Origin flags on no-op writes and internal setter calls against the wrong node type.
  - T0675 L4812 `test_set_text_input_content_marks_event_origin_without_content_change`
  - T0677 L4908 `test_set_text_input_runtime_ignores_non_text_input_nodes`
- **Changed · Mixed** — [D11] · [D14] · [D15] · [nearby_layers_test.exs:289][we723] · [scopes.rs:80][w794]\
  Do not restore float-first traversal as stacking. Check overlapping paragraph float and inline paint/click in declaration order.
  - T0678 L4935 `test_for_each_retained_child_paragraph_orders_float_before_inline`
  - T0679 L4978 `test_for_each_retained_child_non_paragraph_preserves_order_as_scope`
- **Changed · Mixed** — [D2] · [D3] · [frame_rate_test.exs:96][we534] · [scroll_inputs_test.exs:78][we821] · [stage_isolation_test.exs:1714][we905]\
  No replace-by-upload or reset helper. Verify fresh attachment after clear, and stale base rejection.
  - T0680 L5010 `test_replace_with_uploaded_advances_revision_and_restamps_nodes`
  - T0681 L5045 `test_clear_advances_revision_without_resetting_to_zero`
  - T0682 L5056 `test_was_mounted_after_uses_node_mount_revision`

#### `src/tree/geometry.rs`

- **Partial · Mixed** — [D25] · [transforms.rs:109][w959] · [raster_images_test.exs:139][we771] · [raster_images_test.exs:413][we780]\
  Pin exact inner-border clipping versus padding with asymmetric, consumed and absent radii, offset and no explicit clip. Use edge pixels plus local hits, not a private shape.
  - T0683 L267 `shape_offset_moves_rect_but_preserves_radii`
  - T0684 L298 `host_clip_shape_ignores_padding`
  - T0685 L327 `host_clip_shape_uses_inner_border_rect`
  - T0686 L361 `host_clip_shape_exists_without_explicit_clip_attrs`
  - T0687 L387 `host_clip_shape_with_uniform_radius_uses_inner_radii`
  - T0688 L422 `host_clip_shape_with_corner_radii_uses_inner_corner_radii`
  - T0689 L462 `host_clip_shape_falls_back_to_rect_when_radius_consumed`
  - T0690 L492 `host_clip_shape_without_border_keeps_radius`

#### `src/tree/invalidation.rs`

- **Retired · Internal** — [D1]\
  Topology stamps, damage classes, registry rebuild paths and generation counters are not contracts. Test final ordering and stale-reader invalidation on the retained passes instead.
  - T0691 L391 `classify_visual_attrs_as_paint`
  - T0692 L410 `classify_layout_attrs_as_measure`
  - T0693 L424 `classify_slider_value_and_range_attrs_as_resolve`
  - T0694 L459 `classify_event_attrs_as_registry`
  - T0695 L473 `paint_invalidation_uses_refresh_only_when_geometry_exists`
  - T0696 L488 `paint_invalidation_recomputes_without_geometry`
  - T0697 L503 `registry_request_reuses_cached_rebuild_without_invalidation`
  - T0698 L518 `registry_request_refreshes_without_cached_rebuild_when_geometry_exists`
  - T0699 L533 `registry_request_recomputes_without_cached_rebuild_or_geometry`

### Projection and retained work

#### `src/tree/layout/projection/tests.rs`

- **Partial · Mixed** — [D5] · [D6] · [D31] · [dimensions.rs:359][w419] · [labels.rs:191][w615] · [sidebar.rs:76][w694] · [viewport.rs:436][w745]\
  Keep endpoint evaluation free of borrowed frame state; vary viewport, scale and model, fail, retry and restore absent attrs. No private projection cache or second evaluator.
  - T0700 L106 `isolated_batched_endpoints_retain_charge_and_never_play_declared_animations`
  - T0703 L240 `scale_viewport_and_model_changes_do_not_alias_cached_queries`
  - T0707 L382 `failed_requests_do_not_poison_the_previous_or_next_projection`
  - T0717 L821 `declaration_preimages_restore_absent_attrs_and_do_not_leak_across_queries`
- **Retired · Internal** — [D31]\
  Projection copy, query permutations, caches, request rollback and preimage/seed replay assume a second evaluator. Use independent plain layouts only in tests.
  - T0701 L147 `repeated_requests_are_cached_and_permuted_queries_match_fresh_evaluation`
  - T0702 L187 `simultaneous_projection_and_foreign_full_samples_share_one_evaluation`
  - T0705 L324 `model_copy_omits_live_frames_encoded_attrs_and_retained_caches`
  - T0718 L860 `replay_requires_actual_old_metric_facts_and_complete_seed_membership`
- **Witness · Behavior** — [D6] · [scale.rs:14][w838] · [scale.rs:42][w839] · [layout_scale_test.exs:24][we599]\
  Removing inherited scale must restore the new site's metrics without a stale child scale.
  - T0704 L289 `removing_ancestor_layout_scale_restores_descendants`
- **Witness · Mixed** — [D16] · [D23] · [images.rs:88][w518] · [images.rs:168][w519] · [size.rs:308][w925]\
  Only bound dimensions affect demand. Source completion is a new invalidation, not I/O inside a layout query.
  - T0706 L350 `image_queries_use_only_frozen_metrics_and_metric_updates_invalidate_ancestors`
  - T0716 L788 `normal_layout_keeps_loading_and_read_only_image_lookup_stages`
- **Partial · Mixed** — [D5] · [D27] · [scrolling.rs:266][w853] · [scrolling.rs:327][w854] · [stage_isolation_test.exs:2052][we916]\
  Test end-follow, scroll proposal and hover during a dropped dimension sample; distinguish live input from an immutable old reader.
  - T0708 L429 `scroll_end_follow_is_reseeded_per_query_without_mutating_live_state`
  - T0711 L573 `sparse_context_scroll_and_hover_inputs_do_not_leak_between_queries`
  - T0712 L621 `frozen_scroll_overrides_declared_scroll_consistently_for_full_and_sparse_preparation`
- **Partial · Mixed** — [D13] · [D25] · [font_publication.rs:46][w452] · [font_publication.rs:119][w454] · [transforms.rs:36][w957] · [first_frame_fonts_test.exs:71][we515]\
  Check late font plus rotation with specialized advances against fresh measurement; never reuse an old frame as demand.
  - T0709 L474 `rotation_and_font_projection_order_cannot_reuse_old_render_frames_as_intrinsics`
  - T0710 L530 `metric_epochs_invalidate_text_leaf_caches_without_copying_the_model`
  - T0715 L743 `query_measurer_preserves_specialized_text_measurement`
- **Witness · Mixed** — [D2] · [D26] · [admission.rs:107][w778] · [nearby_layers_test.exs:255][we722]\
  Closed moves and mount replacement must preserve only live anchor ownership.
  - T0713 L666 `compact_snapshot_preserves_nearby_parents_and_remounts_invalidate_cached_results`
- **Witness · Mixed** — [D1] · [D31] · [disjoint.rs:564][w533] · [sampled_layout.rs:830][w693]\
  Warm updates must leave untouched text readers alone. Do not require a cloned model or query cache.
  - T0714 L701 `warm_queries_reuse_untouched_text_measurements_and_do_not_recopy_the_model`
- **Witness · Behavior** — [D6] · [slider.rs:26][w933] · [slider.rs:166][w937]\
  Imposed slider widths must not become later intrinsics.
  - T0719 L880 `slider_imposed_widths_do_not_become_intrinsics_in_later_native_queries`

#### `src/tree/layout/tests/animation_endpoints.rs`

- **Witness · Behavior** — [D6] · [D31] · [sidebar.rs:421][w701] · [sidebar.rs:734][w705]\
  Pixel substitution in an unconstrained shared group follows its resolved allocation.
  - T0720 L72 `unbounded_fill_endpoint_pixel_substitution_preserves_allocation`
- **Changed · Behavior** — [D6] · [D31] · [bounded.rs:318][w405] · [sidebar.rs:1065][w710] · [bounded_fill_test.exs:59][we409] · [animation_change_test.exs:191][we27]\
  Main can leave space unallocated: capped 50 beside 300 in 600. Retained gives the peer 550. Keep bounded expressions static; test redistribution, not old charge injection.
  - T0721 L89 `bounded_fill_endpoint_pixels_lose_sibling_allocation`
  - T0722 L105 `equal_visible_endpoints_can_have_different_allocation_weights`
  - T0723 L115 `pixel_only_bounded_endpoint_handoff_jumps_the_sibling`
  - T0724 L127 `recursively_bounded_fill_also_cannot_be_lowered_to_only_pixels`

#### `src/tree/layout/tests/animation_groups.rs`

- **Witness · Behavior** — [D31] · [sidebar.rs:480][w702] · [sidebar.rs:1177][w711] · [live_length_change_test.exs:430][we653] · [live_length_change_test.exs:557][we657]\
  Finite peers hold a shared end allocation including passive reservations; no weight-sampling jump.
  - T0725 L63 `sibling_group_holds_early_finisher_and_releases_jointly_without_allocation_jump`
  - T0726 L107 `sibling_group_must_keep_reservations_for_unanimated_siblings`
  - T0729 L205 `legacy_weight_sampling_cannot_switch_early_to_a_joint_final_box_without_a_jump`
- **Witness · Behavior** — [D6] · [D31] · [nested_demand.rs:31][w650] · [sidebar.rs:920][w708] · [upward.rs:132][w752]\
  Recompute ordinary demand through static ancestors; do not form an ancestor barrier.
  - T0727 L167 `content_parent_endpoint_needs_current_descendant_output_not_only_group_members`
  - T0730 L232 `separate_child_groups_exchange_context_through_unanimated_ancestors`
- **Witness · Behavior** — [D6] · [D31] · [sidebar.rs:1502][w714]\
  Resized parent supplies 400, not the original 200, at release.
  - T0728 L187 `nested_fill_endpoint_needs_current_parent_constraint_not_its_original_box`

#### `src/tree/layout/tests/animation_transaction.rs`

- **Witness · Behavior** — [D5] · [D13] · [publication.rs:623][w819] · [first_frame_fonts_test.exs:39][we514] · [first_frame_fonts_test.exs:71][we515]\
  Pinned old strike and new registration stay distinct across renderers even under the same name.
  - T0731 L4 `prepared_font_environment_survives_load_until_next_frame_and_remeasures_then`
  - T0733 L114 `equal_font_generations_in_distinct_renderers_do_not_reuse_native_metrics`
- **Partial · Behavior** — [D16] · [D31] · [images.rs:88][w518] · [images.rs:208][w520]\
  Cancel the final size track during a pending image update and verify cleanup uses fresh dimensions.
  - T0732 L54 `cancelling_last_resolved_run_does_not_freeze_stale_image_context_for_cleanup`

#### `src/tree/layout/tests/border_box.rs`

- **Partial · Behavior** — [D6] · [el_child.rs:34][w449] · [pixels.rs:314][w663] · [layout_scale_test.exs:75][we601] · [static_transforms_test.exs:47][we930]\
  Pin independent per-side border plus padding arithmetic for intrinsic Row/El, especially a fixed child with an overflowing descendant.
  - T0734 L4 `test_border_box_el_insets_child`
  - T0735 L45 `test_border_box_el_with_padding_and_border`
  - T0736 L87 `test_border_box_per_side_border_width`
  - T0737 L133 `test_border_box_intrinsic_sizing`
  - T0738 L172 `test_border_box_row_intrinsic_with_border`
  - T0740 L278 `content_sized_el_reserves_fixed_child_border_box_not_descendant_content`
- **Witness · Behavior** — [D6] · [materials.rs:37][w631] · [paragraph_border_test.exs:56][we755]\
  Shadows affect ink, not allocation.
  - T0739 L222 `test_border_box_shadows_do_not_affect_layout`

#### `src/tree/layout/tests/cache.rs`

- **Partial · Mixed** — [D1] · [D6] · [tests.rs:165][w365] · [images.rs:46][w470] · [row.rs:34][w823] · [row.rs:129][w825] · [scale.rs:14][w838] · [text_align.rs:105][w945] · [topology.rs:78][w953] · [tree_test.exs:258][we1235]\
  Reuse clean branches, invalidate actual text/font/scale/image readers and preserve keyed moves. Add a warm deep branch matrix with explicit retained visit counts; not legacy cache counters.
  - T0741 L16 `test_leaf_text_measurement_cache_reuses_repeated_layout`
  - T0742 L61 `clean_deep_child_subtree_measure_cache_skips_descendant_layout`
  - T0743 L127 `test_paint_only_attr_change_reuses_leaf_measurement_cache`
  - T0744 L148 `test_text_content_and_font_size_changes_miss_leaf_measurement_cache`
  - T0745 L185 `test_image_size_change_misses_leaf_measurement_cache`
  - T0746 L251 `test_leaf_measurement_cache_survives_keyed_reorder`
  - T0747 L294 `test_subtree_measurement_cache_skips_clean_descendants`
  - T0748 L328 `test_paint_only_patch_keeps_subtree_measurement_cache_hot`
  - T0749 L358 `test_event_only_patch_keeps_subtree_measurement_cache_hot`
  - T0750 L388 `test_text_patch_dirties_changed_path_only`
  - T0751 L427 `test_parent_font_change_invalidates_inherited_text_measurement`
  - T0752 L472 `test_subtree_cache_survives_keyed_reorder_without_remeasuring_leaves`
  - T0753 L502 `test_scale_change_misses_subtree_measurement_cache`
- **Witness · Mixed** — [D1] · [tree_test.exs:169][we1234] · [tree_test.exs:258][we1235]\
  Detached counters are opt-in and distinguish cold work from retained root reuse.
  - T0754 L526 `test_resolve_cache_stores_for_simple_subtree`
  - T0755 L546 `test_layout_cache_stats_report_warm_cache_hits`
  - T0756 L579 `test_layout_cache_stats_are_disabled_by_default`
- **Partial · Mixed** — [D1] · [tree_test.exs:258][we1235]\
  Verify shifted sibling, paragraph and motion work via retained pass observations. Detached stats do not run live clocks or count skipped descendants.
  - T0757 L602 `test_layout_cache_stats_report_shifted_sibling_reuse`
  - T0758 L640 `test_layout_cache_stats_report_cold_paragraph_resolve_store`
  - T0759 L665 `test_layout_cache_stats_report_layout_affecting_animation_cache_misses`
- **Partial · Mixed** — [D1] · [D31] · [motion.rs:125][w499] · [disjoint.rs:564][w533] · [pixels.rs:314][w663] · [sampled_layout.rs:830][w693]\
  Assert the changing path remeasures only when needed and stops at fixed ancestors, with independent glyph work unchanged.
  - T0760 L709 `test_measure_affecting_animation_preserves_unrelated_sibling_cache_reuse`
  - T0761 L779 `test_resolve_affecting_animation_does_not_remeasure_text`
  - T0777 L1596 `test_layout_affecting_animation_refresh_still_runs_layout`
  - T0797 L2478 `test_measure_affecting_animation_inside_fixed_size_el_reuses_parent_measure_cache`
- **Partial · Mixed** — [D1] · [D31] · [materials.rs:37][w631] · [materials.rs:212][w633] · [materials.rs:424][w637] · [materials.rs:613][w640] · [prose.rs:30][w799]\
  Check inherited paragraph/Nearby colors and shadow-only patches under scroll; compare fresh ink and zero unrelated measure visits.
  - T0762 L855 `test_paint_only_shadow_animation_refresh_skips_layout_after_warm_frame`
  - T0763 L931 `test_scroll_with_paint_only_animation_refresh_skips_layout`
  - T0764 L1014 `test_paint_only_inherited_text_animation_refresh_matches_uncached_render`
  - T0765 L1019 `test_paint_only_nearby_inherited_text_animation_refresh_matches_uncached_render`
  - T0766 L1024 `test_paint_only_shadow_patch_refresh_skips_layout`
  - T0776 L1485 `test_paint_only_patch_and_paint_only_animation_refresh_skip_layout`
  - T0810 L4621 `gradient_patch_invalidates_paint_without_remeasuring_text`
- **Retired · Internal** — [D1]\
  Exporting internal cache entries, chunked rebuild selection and moving-layer eligibility/bypass rules no longer exist.
  - T0767 L1089 `test_render_snapshot_omits_layout_cache_entries`
  - T0769 L1167 `test_registry_chunked_rebuild_matches_full_after_registry_patch`
  - T0770 L1220 `test_decorative_paint_refresh_reuses_cached_registry`
  - T0771 L1250 `test_transform_paint_refresh_rebuilds_registry`
  - T0772 L1279 `test_dirty_integer_move_transform_bypasses_moving_paint_layer`
  - T0773 L1334 `test_child_paint_change_bypasses_dirty_parent_moving_paint_layer`
  - T0774 L1397 `test_dirty_root_alpha_change_bypasses_moving_paint_layer`
  - T0775 L1448 `test_layout_reflow_does_not_emit_old_moving_paint_layer_without_scroll_damage`
- **Partial · Behavior** — [D1] · [D6] · [column_width.rs:85][w413] · [framed.rs:48][w863] · [list_row_lifecycle_test.exs:57][we614]\
  Filter a warmed fill list down to a short or empty set; compare heights and scroll range to cold, including undo.
  - T0768 L1117 `test_todo_filter_like_fill_list_shrinks_after_cached_layout`
- **Partial · Mixed** — [D1] · [allocations.rs:2478][w379] · [row.rs:34][w823] · [row_height.rs:25][w834] · [text_align.rs:105][w945] · [weighted.rs:50][w986]\
  Check alignment, slider and reorder re-placement separate from glyph/demand work; callback-only edits must preserve measured geometry.
  - T0778 L1650 `test_paint_only_patch_keeps_resolve_cache_hot`
  - T0779 L1687 `test_event_only_patch_keeps_resolve_cache_hot`
  - T0780 L1714 `test_align_patch_dirties_resolve_not_measure`
  - T0781 L1743 `test_slider_value_change_is_resolve_only_and_keeps_measure_cache_hot`
  - T0798 L2547 `test_keyed_reorder_dirties_container_resolve_only`
- **Partial · Behavior** — [D1] · [D6] · [tests.rs:165][w365] · [row.rs:106][w622] · [row.rs:129][w825]\
  Verify changed width reaches a content ancestor but stops at one and two fixed boxes; ink inside still changes.
  - T0782 L1816 `test_row_text_patch_dirties_measure_and_resolve`
  - T0783 L1846 `test_text_patch_inside_fixed_size_el_stops_parent_measure_dirty_but_keeps_traversal`
  - T0784 L1886 `test_text_patch_inside_nested_fixed_el_keeps_outer_resolve_cache_hot`
  - T0796 L2450 `test_text_patch_inside_content_sized_el_still_dirties_parent_measurement`
- **Witness · Mixed** — [D1] · [D2] · [D26] · [nearby.rs:44][w771] · [nearby.rs:123][w772] · [admission.rs:107][w778] · [schedule.rs:16][w787] · [schedule.rs:68][w788] · [nearby_layers_test.exs:255][we722]\
  Mounts use final host/slot without charging the host. Reinsertion after absence cannot demand revival of old attachment/cache identity.
  - T0785 L1952 `test_nearby_slot_change_reuses_host_measure_cache`
  - T0786 L1999 `test_nearby_slot_change_cached_resolve_matches_uncached_layout`
  - T0787 L2049 `test_insert_nearby_subtree_keeps_host_measurement_clean`
  - T0788 L2117 `test_set_children_inside_nearby_stops_layout_dirty_at_nearby_boundary`
  - T0789 L2180 `test_reinserted_nearby_subtree_reuses_detached_layout_cache`
  - T0790 L2232 `test_reinserted_nearby_subtree_changed_slot_misses_detached_layout_cache`
  - T0791 L2278 `test_reinserted_nearby_subtree_changed_host_misses_detached_layout_cache`
- **Partial · Mixed** — [D5] · [D26] · [ordering.rs:115][w785] · [recordings.rs:670][w894] · [nearby_layers_test.exs:57][we719]\
  Add a stationary underlying target while inserting/removing a listener-free front blocker versus a behind; assert hits and no invented leave.
  - T0792 L2344 `test_nearby_registry_subtree_removal_keeps_registry_invalidation`
  - T0793 L2365 `test_listener_free_overlay_nearby_insert_invalidates_registry_for_blockers`
  - T0794 L2404 `test_listener_free_overlay_nearby_remove_invalidates_registry_for_blockers`
  - T0795 L2431 `test_listener_free_behind_content_nearby_remove_keeps_registry_clean`
- **Partial · Mixed** — [D1] · [D14] · [column_width.rs:85][w413] · [document.rs:121][w440] · [text_align.rs:232][w950] · [multiline_geometry_test.exs:56][we698]\
  Assert warm no-op and changed width/font for every named container; compare fragment positions and carets, not old resolve entries.
  - T0799 L2582 `test_paragraph_inline_text_stores_resolve_cache`
  - T0800 L2599 `test_multiline_resolve_cache_hits_after_warm_layout`
  - T0801 L2632 `test_multiline_width_and_font_change_misses_and_matches_uncached_layout`
  - T0802 L2676 `test_text_column_resolve_cache_hits_with_paragraph_child`
  - T0803 L2711 `test_wrapped_row_resolve_cache_hits_and_width_change_misses`
- **Witness · Behavior** — [D14] · [paragraph_alignment_test.exs:97][we751] · [paragraph_border_test.exs:109][we758] · [static_transforms_test.exs:237][we937]\
  Alignment, inherited edits and parent motion move fragments and decoration with the line.
  - T0804 L2766 `paragraph_alignment_patches_and_inherited_changes_match_fresh_layout`
  - T0805 L2851 `test_paragraph_resolve_cache_shifts_fragments_after_parent_alignment_change`
- **Witness · Behavior** — [D1] · [D6] · [dimensions.rs:359][w419] · [sites.rs:141][w427] · [unary.rs:111][w431] · [zones.rs:63][w437] · [row_even.rs:218][w833]\
  Sparse relocation of clean descendants must match a fresh solve.
  - T0806 L2898 `test_cached_and_uncached_frames_match_for_simple_tree`
  - T0807 L2934 `test_resolve_cache_restores_shifted_subtree_before_parent_realignment`
  - T0808 L2987 `test_resolve_cache_translates_clean_sibling_after_previous_sibling_layout_change`
- **Witness · Behavior** — [D16] · [D23] · [images.rs:46][w470] · [images.rs:183][w473] · [raster_images_test.exs:40][we768]\
  Single-axis image replacement updates final aspect and following geometry.
  - T0809 L4547 `test_single_axis_image_patches_and_clean_cache_match_fresh_layout`
- **Partial · Behavior** — [D14] · [D31] · [materials.rs:529][w639] · [prose.rs:30][w799] · [paragraph_border_test.exs:109][we758]\
  Animate inline insets versus shadow/color; compare cold continuations and isolate width-driven reflow.
  - T0811 L4710 `inline_decoration_animation_matches_fresh_frames_and_only_width_reflows`

#### `src/tree/layout/tests/dimension_samples.rs`

- **Changed · Mixed** — [D6] · [D31] · [bounded.rs:318][w405] · [sidebar.rs:1065][w710] · [distribution.rs:152][w748] · [animation_change_test.exs:191][we27]\
  Keep distinct child offers at equal box size and rebase installed sources once. Old 40→50 visible versus 40→300 charge uses bounded keys outside the contract; static caps redistribute.
  - T0812 L91 `footprint_replay_preserves_bounded_allocation_for_every_subset`
  - T0813 L146 `mixed_box_and_charge_samples_have_continuous_peer_allocation`
  - T0814 L173 `same_box_different_charge_invalidates_retained_layout`
  - T0815 L190 `interruption_captures_the_whole_sample_and_scale_is_applied_once`
- **Witness · Behavior** — [D31] · [distribution.rs:34][w747] · [distribution.rs:152][w748] · [distribution.rs:241][w750]\
  At halfway a 320 parent gives 90/90, not 160/160. Rerunning either or both children must not blend again.
  - T0816 L274 `content_to_definite_container_blends_child_distribution_without_a_start_jump`
  - T0826 L753 `replaying_children_inside_a_mixed_pool_does_not_interpolate_them_twice`
- **Changed · Behavior** — [D6] · [D31] · [ordinary_endpoints.rs:93][w652] · [animation_change_test.exs:191][we27]\
  Omitted-width parent follows actual sampled demand. Refuse bounded keys instead of reproducing the implicit-fill blend.
  - T0817 L342 `bounded_child_fill_demand_does_not_snap_its_implicit_parent`
- **Retired · Internal** — [D31]\
  Invalid injected dimension samples and foreign scope handles have no public entrance. Retain validation at declaration admission.
  - T0818 L375 `invalid_samples_and_foreign_pool_scopes_are_rejected_without_mutation`
- **Witness · Behavior** — [D23] · [sizing.rs:147][w484] · [raster_images_test.exs:288][we775]\
  Literal and folded 40px can give different opposite edges. Keep syntax for aspect inference.
  - T0819 L421 `equal_image_boxes_retain_syntax_dependent_aspect_policy`
- **Witness · Behavior** — [D25] · [D31] · [ordinary_endpoints.rs:236][w654]\
  Rotation, padding, scale and even alignment must preserve ordinary visible placement under an independent paint sample.
  - T0820 L471 `allocation_replay_keeps_visible_alignment_with_rotation_insets_and_layout_scale`
- **Witness · Behavior** — [D26] · [D31] · [ordinary_endpoints.rs:292][w655]\
  End-aligned overflowing child and front attachment follow the actual sampled owner.
  - T0821 L541 `owned_final_boxes_preserve_descendant_and_nearby_alignment_at_both_limits`
- **Witness · Behavior** — [D7] · [D14] · [D15] · [D31] · [ordinary_endpoints.rs:157][w653]\
  Use ordinary wrap and float decisions on both sides of the break, not a copied private plan.
  - T0822 L595 `wrapped_lines_and_float_slots_replay_their_own_planner_facts`
- **Witness · Behavior** — [D6] · [D31] · [slider.rs:166][w937] · [slider_geometry_test.exs:46][we857]\
  Imposed Slider travel wins after resize (460, not stale 560).
  - T0823 L631 `parent_imposed_dimensions_take_precedence_over_a_retained_sample`
- **Changed · Behavior** — [D6] · [D27] · [bounded.rs:318][w405]\
  Clipped pixels and inverse hits still agree with scroll geometry. Use retained cap/floor ranges: 50/550 and 700/0, not 50/300 and 700/300.
  - T0824 L677 `endpoint_replay_preserves_clipped_pixels_hits_and_scroll_geometry`
- **Retired · Internal** — [D4] · [D31]\
  Sparse private pointer identity on repeated sample installation. Measure funded active work separately.
  - T0825 L717 `dimension_sample_storage_is_sparse_and_identical_installation_is_a_noop`
- **Witness · Behavior** — [D12] · [D31] · [ordinary_endpoints.rs:8][w651]\
  Sampled definite parent has no terminal spacing jump. Do not animate an unsupported bound to switch policy.
  - T0827 L811 `enabling_even_spacing_has_no_terminal_placement_jump`

### Layout and reflow

#### `src/tree/layout/tests/font.rs`

- **Partial · Behavior** — [D13] · [scale.rs:316][w848] · [first_frame_fonts_test.exs:110][we517]\
  Check an inherited 200 versus 400 face with no local override at a moved site.
  - T0828 L4 `font_info_with_inheritance_supports_regular_and_extra_light_weights`

#### `src/tree/layout/tests/layout_transform.rs`

- **Witness · Behavior** — [D6] · [D25] · [scale.rs:14][w838] · [scale.rs:316][w848] · [transforms.rs:36][w957] · [transforms.rs:76][w958] · [layout_scale_test.exs:24][we599] · [layout_scale_test.exs:75][we601]\
  Compose site and display scales and compare patched scale/turn to fresh geometry and ink. Implicit font is 16 logical at its site.
  - T0829 L125 `local_layout_scale_matches_global_scale_for_basic_attrs`
  - T0830 L171 `root_layout_scale_patch_matches_fresh_scaled_layout_and_render_scene`
  - T0831 L201 `root_layout_rotate_patch_matches_fresh_rotated_layout_and_render_scene`
  - T0832 L237 `nested_layout_scales_multiply_down_the_subtree`
- **Witness · Behavior** — [D25] · [D31] · [motion.rs:207][w500] · [pixels.rs:478][w665] · [sampled_layout.rs:212][w681] · [layout_card_test.exs:35][we590] · [layout_card_test.exs:61][we591]\
  Apply layout scale and rotation before descendant measurement and allocate the sampled occupied box in the same frame.
  - T0833 L268 `root_layout_scale_animation_scales_descendant_attrs`
  - T0834 L319 `layout_scale_animation_scales_same_frame_pixel_keyframes`
  - T0835 L384 `layout_rotate_animation_reserves_sampled_aabb`
  - T0836 L447 `layout_transform_animation_resizes_parent_row_after_cached_initial_layout`
- **Partial · Behavior** — [D6] · [D26] · [D29] · [exit.rs:505][w579] · [list_row.rs:317][w598]\
  Verify a departing Nearby keeps the displayed size when a root scale edit also triggers a subtree scale pass.
  - T0837 L534 `root_layout_scale_nearby_exit_ghost_keeps_captured_size`
  - T0838 L579 `root_layout_scale_nearby_exit_ghost_keeps_size_when_subtree_scale_pass_runs`
- **Witness · Behavior** — [D25] · [transforms.rs:36][w957] · [transforms.rs:76][w958] · [static_transforms_test.exs:16][we929] · [static_transforms_test.exs:47][we930]\
  Quarter and arbitrary turns reserve occupied bounds around a centered local frame and swap root offers when needed.
  - T0839 L631 `non_root_quarter_rotate_reserves_aabb_and_keeps_render_frame_centered`
  - T0840 L765 `arbitrary_rotate_uses_aabb_reservation`
  - T0841 L789 `root_quarter_rotate_swaps_logical_constraints_and_fits_physical_viewport`
- **Partial · Behavior** — [D25] · [D26] · [schedule.rs:243][w791] · [nearby_layers_test.exs:57][we719]\
  Assert all panel edges inside a quarter-turned root with asymmetric logical dimensions, including inverse picks.
  - T0842 L816 `root_quarter_rotate_places_nearby_inside_logical_render_frame`

#### `src/tree/layout/tests/measurement.rs`

- **Witness · Behavior** — [D6] · [D13] · [font_spacing.rs:17][w457] · [font_spacing.rs:141][w460] · [font_spacing_test.exs:137][we530]\
  Text metric and spacing readers use actual scaled run advances.
  - T0843 L5 `test_layout_text`
  - T0844 L33 `test_layout_text_letter_and_word_spacing`
- **Witness · Behavior** — [D6] · [D14] · [text_align.rs:232][w950] · [multiline_geometry_test.exs:37][we696] · [multiline_geometry_test.exs:56][we698] · [multiline_geometry_test.exs:134][we701]\
  Empty/automatic multiline height, edits, wrap and fixed-height clipping move only the appropriate sibling.
  - T0845 L64 `test_layout_multiline_defaults_to_one_line_minimum_height`
  - T0846 L91 `test_layout_multiline_wraps_and_auto_grows_height`
  - T0847 L120 `multiline_word_wrap_grows_padded_fill_input_and_repositions_sibling_on_each_edit`
  - T0848 L180 `test_layout_multiline_respects_explicit_height_override`
- **Witness · Behavior** — [D6] · [D27] · [column.rs:72][w407] · [row.rs:93][w824] · [row_height.rs:230][w837] · [scrolling.rs:45][w849] · [tree_test.exs:78][we1231]\
  Content boxes derive demand from ordinary children, spacing and insets; scroll extent is distinct.
  - T0849 L209 `test_content_size_basic_element`
  - T0850 L239 `test_content_size_row_with_children`
  - T0851 L296 `test_content_size_column_with_children`
  - T0852 L350 `test_content_size_scrollable_column`
  - T0853 L409 `test_content_size_el_with_child`
- **Witness · Behavior** — [D23] · [raster_images_test.exs:375][we778] · [emerge_skia_test.exs:187][we1121]\
  Intrinsic and literal single-axis projection include insets while preserving inner aspect and sibling placement.
  - T0854 L456 `test_content_size_image_intrinsic_includes_padding_and_border`
  - T0855 L489 `test_image_single_pixel_axis_preserves_intrinsic_aspect_ratio`
  - T0856 L549 `test_image_single_pixel_axis_sizes_parent_and_positions_sibling`
  - T0857 L595 `test_image_single_pixel_axis_applies_ratio_inside_padding_and_border`
- **Partial · Behavior** — [D16] · [D23] · [images.rs:168][w519] · [raster_images_test.exs:521][we784] · [video_interop_session_test.exs:282][we1038]\
  Add a pending/invalid/zero versus known intrinsic matrix including video hints; never infer layout from producer frames.
  - T0858 L644 `test_image_aspect_ratio_inference_rejects_unknown_or_invalid_dimensions`
  - T0859 L670 `test_media_sizing_modes`
  - T0864 L1111 `test_image_fill_axis_does_not_infer_placeholder_or_video_ratios`
- **Witness · Behavior** — [D6] · [D7] · [D23] · [sizing.rs:47][w481] · [sizing.rs:92][w482] · [sizing.rs:122][w483] · [sizing.rs:147][w484] · [sizing.rs:198][w485] · [static_size_test.exs:140][we925] · [emerge_skia_test.exs:216][we1122]\
  Project allocated inner extent after bounded and weighted division. Update nested growth, alignment and line membership before peers are placed.
  - T0860 L801 `test_image_fill_axis_resolves_content_ratio_after_allocation`
  - T0861 L867 `test_image_fill_axis_grows_content_parents_and_positions_siblings`
  - T0862 L965 `test_image_fill_axis_honors_content_bounds_and_insets`
  - T0863 L1023 `test_image_fill_axis_uses_weighted_row_allocation_and_column_remaining_height`
  - T0865 L1156 `test_fill_height_nested_content_width_reflows_before_row_fill_allocation`
  - T0866 L1216 `test_fill_height_content_width_growth_repairs_horizontal_alignment`
  - T0867 L1254 `test_fill_height_wraps_using_resolved_image_widths`
- **Partial · Behavior** — [D23] · [D27] · [static_size_test.exs:166][we926]\
  Add a height-driven image wider than a fixed parent and assert horizontal range, clip and pick after shrink.
  - T0868 L1301 `test_fill_height_respects_fixed_parent_width_and_reports_scroll_overflow`
- **Witness · Behavior** — [D23] · [D26] · [schedule.rs:103][w789] · [emerge_skia_test.exs:271][we1123]\
  Responsive image and centered front tint track one placed host.
  - T0869 L1343 `test_centered_responsive_image_matches_in_front_after_host_resizing`
- **Witness · Behavior** — [D6] · [sites.rs:141][w427] · [el_child.rs:34][w449] · [el_child_alignment_test.exs:13][we501]\
  Final alignment reads outer size after constraints and both inset axes.
  - T0870 L1460 `test_el_final_content_size_preserves_insets_bounds_and_child_alignment`

#### `src/tree/layout/tests/paragraph_flow.rs`

- **Gap · Behavior** — [D14] · [prose.rs:161][w804]\
  A zero-width anchor must preserve two surrounding spaces and a blank line's height. A long zero-advance run is tested, not these two outcomes.
  - T0871 L41 `paragraph_zero_width_anchors_preserve_spaces_without_glyph_advances`
  - T0872 L76 `paragraph_zero_width_anchor_keeps_blank_line_height`
- **Witness · Behavior** — [D14] · [paragraph_alignment_test.exs:67][we750] · [paragraph_alignment_test.exs:97][we751] · [paragraph_alignment_test.exs:164][we752]\
  Local font, local helper and inheritance select alignment within each padded line.
  - T0873 L95 `paragraph_alignment_positions_each_wrapped_line`
  - T0876 L203 `paragraph_alignment_uses_content_insets_and_line_spacing`
  - T0879 L317 `paragraph_alignment_precedence_is_local_font_then_local_align_then_inherited_font`
- **Partial · Behavior** — [D14] · [D15] · [document.rs:44][w438] · [document.rs:161][w441] · [paragraph_alignment_test.exs:97][we751] · [text_column_test.exs:52][we971]\
  Add empty, oversized and space-terminated lines before/after float expiry, including a float inserted mid-line and shifted shared bands.
  - T0874 L119 `paragraph_alignment_handles_empty_single_and_oversized_lines`
  - T0875 L150 `paragraph_alignment_preserves_inline_spacing_and_ignores_trailing_spaces`
  - T0877 L227 `paragraph_alignment_tracks_float_bounds_before_and_after_expiry`
  - T0878 L285 `paragraph_alignment_finalizes_a_line_before_a_new_float`
  - T0880 L377 `paragraph_alignment_shared_floats_use_the_final_paragraph_box_position`
- **Witness · Behavior** — [D14] · [font_spacing.rs:106][w459] · [prose.rs:30][w799] · [prose.rs:91][w801] · [paragraph_alignment_test.exs:67][we750] · [paragraph_border_test.exs:109][we758] · [static_size_test.exs:84][we923]\
  Preferred inline demand, inherited metrics, wrapping, padding and line gaps move fragments and following content together.
  - T0881 L412 `test_line_spacing_row_pushes_following_heading`
  - T0882 L470 `test_paragraph_single_text_no_wrap`
  - T0883 L493 `test_paragraph_wraps_words`
  - T0886 L646 `test_paragraph_multiple_text_children`
  - T0887 L675 `test_paragraph_line_spacing`
  - T0888 L707 `test_paragraph_expands_height`
  - T0889 L729 `test_paragraph_with_padding`
  - T0890 L758 `test_paragraph_el_wrapped_text`
  - T0894 L875 `test_paragraph_inherits_font_context`
  - T0895 L908 `test_paragraph_intrinsic_width_is_sum_of_children`
  - T0898 L980 `test_paragraph_inside_el_shifts_fragments`
  - T0899 L1036 `test_paragraph_wraps_to_parent_constraint`
- **Witness · Behavior** — [D14] · [D15] · [document.rs:44][w438] · [document.rs:161][w441] · [paragraph_flow_test.exs:124][we763] · [text_column_test.exs:52][we971]\
  Local and shared exclusions release at their edges; non-paragraph blocks clear floats.
  - T0884 L531 `test_paragraph_align_left_float_wraps_then_releases_width`
  - T0885 L582 `test_text_column_non_paragraph_child_clears_below_active_floats`
  - T0901 L1135 `test_paragraph_left_and_right_floats_constrain_first_line_bounds`
- **Partial · Behavior** — [D14] · [document.rs:241][w442] · [inline.rs:96][w782]\
  Verify no-child and empty Text measures plus non-text between two spans. Pin supported inline shape or intentional rejection instead of assuming silent skip.
  - T0891 L806 `test_paragraph_skips_non_text_children`
  - T0892 L835 `test_paragraph_empty_text_skipped`
  - T0893 L859 `test_paragraph_no_children`
- **Partial · Behavior** — [D13] · [D14] · [prose.rs:30][w799] · [gradient_test.exs:224][we544]\
  Add independent pixel probes for default black and per-span override after an equal-advance edit.
  - T0896 L932 `test_paragraph_fragment_colors_from_children`
  - T0897 L960 `test_paragraph_fragment_defaults_to_black`
- **Gap · Behavior** — [D14]\
  A leading space at a new Text boundary must separate runs without creating the wrong next line. Check both sides of the wrap threshold.
  - T0900 L1098 `test_paragraph_preserves_leading_space_between_nodes`
- **Witness · Behavior** — [D14] · [paragraph_border_test.exs:27][we753] · [paragraph_border_test.exs:56][we755] · [paragraph_border_test.exs:109][we758] · [paragraph_flow_test.exs:155][we764]\
  Border insets affect breaks, continuations share same-line decoration without seams and shadows do not grow the line.
  - T0902 L1201 `inline_border_insets_wrap_and_align_the_outer_line_box`
  - T0903 L1249 `inline_boxes_clone_insets_without_per_word_seams`
  - T0905 L1321 `inline_shadow_geometry_is_layout_neutral_and_retained_even_before_paint`
- **Partial · Behavior** — [D14] · [D15] · [document.rs:161][w441] · [inline.rs:96][w782] · [paragraph_border_test.exs:109][we758]\
  Add empty and oversized wrappers, trailing-space closing border charged once, and identical outer boxes under equivalent local/shared exclusions.
  - T0904 L1294 `inline_empty_and_oversized_boxes_terminate_and_keep_minimum_insets`
  - T0906 L1358 `inline_borders_use_identical_local_and_shared_float_exclusions`
  - T0907 L1410 `inline_trailing_space_counts_closing_border_once_and_keeps_completed_height`

#### `src/tree/layout/tests/resolve_core.rs`

- **Witness · Behavior** — [D6] · [dimensions.rs:298][w418] · [unary.rs:111][w431] · [bounded_content_test.exs:60][we407] · [tree_test.exs:56][we1230]\
  Resolve El content, fixed extent and active/inactive min/max against the offered site.
  - T0908 L4 `test_layout_single_el`
  - T0909 L30 `test_layout_el_shrink_to_content`
  - T0910 L69 `test_layout_minimum_constraint`
  - T0911 L102 `test_layout_minimum_constraint_enforced`
  - T0912 L134 `test_layout_maximum_constraint`
- **Retired · Internal** — [D6]\
  AvailableSpace constructors, conversions, max and definiteness predicates were a private constraint representation.
  - T0913 L166 `test_available_space_resolve`
  - T0914 L181 `test_available_space_is_definite`
  - T0915 L188 `test_constraint_max_methods`
  - T0916 L202 `test_available_space_from_f32`
- **Witness · Behavior** — [D6] · [sites.rs:141][w427] · [el_alignment.rs:8][w446] · [el_child.rs:34][w449] · [el_child_alignment_test.exs:13][we501] · [static_transforms_test.exs:47][we930]\
  Child axis overrides immediate parent alignment; center and end use asymmetric padded/bordered space.
  - T0917 L208 `test_el_center_x_aligns_child`
  - T0918 L247 `test_el_center_y_aligns_child`
  - T0919 L286 `test_el_center_both_axes`
  - T0920 L325 `test_el_align_right`
  - T0921 L362 `test_el_align_bottom`
  - T0922 L399 `test_child_alignment_overrides_parent`
  - T0923 L443 `test_el_with_padding_and_center`
  - T0928 L634 `test_el_alignment_uses_asymmetric_padding_and_border_content_box`
- **Witness · Behavior** — [D6] · [D14] · [viewport.rs:144][w982] · [el_child_fill_test.exs:195][we511]\
  Width-dependent wrapping changes enclosing fitted height.
  - T0924 L486 `test_el_expands_height_for_wrapped_paragraph`
- **Witness · Behavior** — [D13] · [text_align.rs:30][w943] · [text_alignment_test.exs:40][we965] · [text_alignment_test.exs:101][we967]\
  Non-left auto Text takes its actual offer, not an extra Row share.
  - T0925 L529 `test_text_align_center_without_explicit_width_fills_constraint`
- **Partial · Behavior** — [D13] · [D31] · [interaction_styles_test.exs:88][we582] · [interaction_styles_test.exs:220][we587]\
  Toggle hover to center an auto Text and change an intrinsic border. Check movement, pointer retreat and recovery.
  - T0926 L559 `test_mouse_over_text_align_center_without_explicit_width_fills_constraint`
  - T0927 L591 `test_mouse_over_border_width_affects_content_sizing`

#### `src/tree/layout/tests/row_column.rs`

- **Changed · Behavior** — [D7] · [D11] · [zones.rs:371][w1021] · [linear_zones_test.exs:197][we613]\
  Preserve declaration order on overlap, not physical x-order or derived line order. Check both color and callback.
  - T0929 L13 `test_row_paint_children_follow_layout_order_not_source_order`
  - T0930 L51 `test_wrapped_row_paint_children_follow_line_then_x_order`
- **Partial · Behavior** — [D29] · [list_row.rs:32][w593] · [list_row.rs:478][w601] · [list_row_lifecycle_test.exs:57][we614] · [live_exit_test.exs:166][we633]\
  Add two adjacent Column exits with different deadlines and verify each former slot releases independently.
  - T0931 L87 `test_exit_ghost_stays_in_active_layout_until_pruned`
  - T0932 L147 `test_multiple_exit_ghosts_keep_individual_column_slots`
- **Witness · Behavior** — [D6] · [column.rs:72][w407] · [column_width.rs:59][w412] · [row.rs:93][w824]\
  A content parent uses natural fill bases, not a share of the viewport.
  - T0933 L879 `test_layout_row_weighted_fill_with_content_parent`
  - T0934 L932 `test_layout_column_weighted_fill_with_content_parent`
- **Partial · Behavior** — [D6] · [D7] · [D15] · [layout_rules.rs:95][w490] · [linear_even.rs:15][w491] · [text_column_test.exs:76][we972] · [tree_test.exs:408][we1238]\
  Use unequal x/y gaps and assert Row, Column, wrapped line and TextColumn advances explicitly.
  - T0935 L985 `test_layout_row_spacing_xy_uses_horizontal`
  - T0936 L1024 `test_layout_column_spacing_xy_uses_vertical`
  - T0937 L1063 `test_layout_text_column_stacks_like_column`
  - T0938 L1104 `test_layout_wrapped_row_spacing_xy_uses_vertical_between_lines`
- **Witness · Behavior** — [D12] · [dimensions.rs:466][w420] · [dimensions.rs:470][w421] · [row_even.rs:199][w832] · [linear_even_spacing_test.exs:53][we604] · [row_even_spacing_test.exs:43][we814]\
  Even distribution is active only on a definite or fill-bearing main axis. Retain authored gaps for intrinsic demand.
  - T0939 L1144 `test_layout_row_space_evenly_distribution`
  - T0940 L1189 `test_layout_column_space_evenly_distribution`
  - T0941 L1234 `test_layout_row_space_evenly_ignored_for_content_parent`
- **Witness · Behavior** — [D6] · [bounded.rs:100][w401] · [dimensions.rs:359][w419] · [row.rs:34][w823] · [column_height_fill_test.exs:35][we454] · [tree_test.exs:78][we1231]\
  Charge fixed outer widths, insets and caps before splitting the remainder.
  - T0942 L1273 `test_layout_row`
  - T0943 L1311 `test_row_padding_stays_symmetric_with_explicit_width_padded_children`
  - T0944 L1378 `test_layout_column_fill`
  - T0945 L1428 `test_layout_row_with_max_width_child`
  - T0952 L2003 `test_row_weighted_fill_subtracts_decorated_fixed_outer_width`
- **Witness · Behavior** — [D6] · [D7] · [column_width.rs:85][w413] · [wrapped.rs:94][w432] · [wrapped_height.rs:93][w435] · [wrapped_width.rs:18][w1002] · [tree_test.exs:317][we1236] · [tree_test.exs:361][we1237] · [tree_test.exs:408][we1238]\
  Pack by outer minima then advance by post-wrap heights. Do not copy main's per-fill full-line offer.
  - T0946 L1478 `test_wrapped_row_height_with_wrapping`
  - T0947 L1545 `test_wrapped_row_two_items_per_line`
  - T0948 L1612 `test_column_with_wrapped_row_pushes_siblings`
  - T0949 L1690 `test_wrapped_row_inside_fill_chain_wraps_cards`
  - T0950 L1772 `test_wrapped_row_with_decorated_fixed_cards_wraps_by_occupied_width`
  - T0951 L1831 `test_wrapped_row_expands_height_when_child_column_contains_wrapped_paragraph`
- **Gap · Behavior** — [D6] · [D7]\
  Restore a multi-section fill chain. Wide→narrow must match cold narrow; weather and SVG last cards both move down. Main's 748 panel gave a 716 page, 682 shell and 662 weather row.
  - T0953 L2064 `test_exact_demo_assets_tree_wraps_cards_at_fresh_narrow_width`
  - T0954 L2126 `test_exact_demo_assets_tree_wraps_after_wide_to_narrow_relayout`
  - T0955 L2211 `test_demo_assets_fill_chain_keeps_wrapped_rows_within_content_panel`
- **Witness · Behavior** — [D6] · [D11] · [scrolling.rs:140][w851] · [zones.rs:95][w1013] · [linear_zones_test.exs:86][we609]\
  Bottom group follows final content height after growth, with the inter-zone gap.
  - T0956 L2471 `test_content_height_column_repositions_bottom_aligned_child_after_expansion`
  - T0957 L2536 `test_content_height_column_applies_spacing_between_top_and_bottom_zones`
- **Witness · Behavior** — [D6] · [row_height.rs:25][w834] · [row_height.rs:67][w835] · [weighted.rs:131][w988] · [column_height_fill_test.exs:78][we455]\
  Reflow paragraphs before dividing remaining Column height; a constrained Row is not a natural-height Row.
  - T0958 L2604 `test_row_expands_height_when_child_paragraph_wraps`
  - T0959 L2658 `test_column_reallocates_fill_height_after_paragraph_wraps`
  - T0960 L2703 `test_column_reallocates_weighted_fills_after_paragraph_wraps`
  - T0961 L2768 `test_row_with_fill_height_does_not_expand_for_wrapped_paragraph_child`
- **Witness · Behavior** — [D6] · [weighted.rs:50][w986] · [weighted.rs:96][w987] · [weighted_fill_test.exs:40][we1074] · [weighted_fill_test.exs:72][we1075]\
  Weighted shares use remaining inner space and normal fill participates with unit weight.
  - T0962 L2828 `test_row_weighted_fill_distribution`
  - T0963 L2899 `test_row_weighted_fill_with_fixed`
  - T0964 L2959 `test_column_weighted_fill_distribution`
  - T0965 L3030 `test_fill_and_weighted_fill_mixed`
- **Witness · Behavior** — [D7] · [D11] · [zones.rs:63][w437] · [zones.rs:30][w1011] · [zones.rs:66][w1012] · [zones.rs:212][w1017] · [zones.rs:276][w1018] · [linear_zones_test.exs:121][we610] · [linear_zones_test.exs:179][we612]\
  Reset alignment zones per group; retain cross alignment and anchor at the actual padded ends.
  - T0966 L3083 `test_row_self_alignment_zones`
  - T0967 L3158 `test_wrapped_row_center_alignment_on_wrapped_line`
  - T0968 L3211 `test_wrapped_row_right_alignment_on_wrapped_line`
  - T0969 L3264 `test_wrapped_row_mixed_alignment_zones_per_line`
  - T0970 L3345 `test_column_self_alignment_zones`
  - T0971 L3420 `test_row_with_mixed_alignments_and_vertical`
- **Changed · Behavior** — [D6] · [bounded.rs:100][w401] · [dimensions.rs:298][w418] · [dimensions.rs:525][w422] · [bounded_fill_test.exs:59][we409] · [bounded_fill_test.exs:153][we411]\
  Preserve caps, floors and recursive fill leaves. Redistribute unused space and deficit across peers rather than independently clamping main's shares.
  - T0972 L3481 `test_row_weighted_fill_with_max_length_floors_individual_child`
  - T0973 L3533 `test_column_weighted_fill_with_min_length_caps_individual_child`
  - T0974 L3585 `test_row_min_length_resolves_multiple_fill_leaves_recursively`
  - T0975 L3634 `test_row_max_length_resolves_multiple_fill_leaves_recursively`
- **Partial · Behavior** — [D6] · [D27] · [bounded_content_test.exs:97][we408] · [bounded.rs:318][w405]\
  Pin a content-capped scroll lane with fixed footer at heights above and below overflow; assert range, footer and clicks.
  - T0976 L3683 `test_column_min_content_fill_caps_scroll_region_before_footer`

#### `src/tree/layout/tests/scale.rs`

- **Witness · Behavior** — [D6] · [scale.rs:14][w838] · [scale.rs:297][w847] · [bounded_fill_test.exs:213][we413] · [font_spacing_test.exs:137][we530]\
  Lengths, bounds and spacing read the declaring scale. Do not copy the default-font device-pixel exception.
  - T0977 L7 `test_layout_with_scale`
  - T0978 L49 `test_layout_with_scale_scales_font_spacing`
  - T0979 L80 `test_layout_scale_min_max_lengths`
- **Witness · Behavior** — [D1] · [D31] · [interaction_styles_test.exs:10][we580] · [interaction_styles_test.exs:88][we582]\
  Interaction decoration applies in effective layout; conflict precedence is observable in the merged ink.
  - T0980 L118 `test_mouse_over_styles_are_applied_in_layout_pass`
  - T0981 L227 `test_refresh_with_frame_attrs_applies_mouse_over_styles`
  - T0982 L277 `test_interaction_style_merge_order_prefers_mouse_down_on_conflict`
- **Partial · Mixed** — [D6] · [D31] · [materials.rs:465][w638] · [pixels.rs:478][w665] · [layout_card_test.exs:134][we593]\
  Check per-field device units for borders, shadows, transforms and style rows; scroll fractions are not pixels to scale.
  - T0983 L432 `test_scale_attrs_scales_border_shadow_motion_and_scroll_fields`
  - T0984 L514 `test_scale_attrs_scales_mouse_over_numeric_fields`
  - T0985 L683 `test_scale_attrs_scales_animation_keyframe_numeric_fields`
- **Witness · Behavior** — [D31] · [exit.rs:648][w582] · [still_font_sizes_test.exs:6][we940] · [still_lengths_test.exs:163][we951]\
  Detached output samples regular row zero without starting lifecycle policy.
  - T0986 L720 `test_layout_uses_first_animation_keyframe_for_static_frames`
- **Partial · Behavior** — [D5] · [D26] · [D31] · [transforms.rs:475][w738] · [live_animation_hover_test.exs:53][we621]\
  Add the original moving panel's exact sampled edges and competing click winners, not just eventual hover.
  - T0987 L770 `test_animated_nearby_hit_case_layout_geometry_matches_probe_story`

#### `src/tree/layout/tests/scroll.rs`

- **Partial · Behavior** — [D27] · [scrolling.rs:327][w854] · [scrolling.rs:367][w855] · [scrolling_test.exs:30][we833]\
  Test legacy offsets across shrink to zero and growth from zero. Distinguish retained fractional progress, pixel keys and active resize clamping.
  - T0988 L4 `test_layout_preserves_scroll_offsets`
  - T0989 L48 `test_layout_scroll_offset_clamps_when_max_shrinks`
  - T0990 L98 `test_layout_scroll_offset_stays_start_when_max_grows_from_zero`
- **Partial · Behavior** — [D27] · [scrolling.rs:45][w849] · [scrolling.rs:266][w853] · [scrolling.rs:440][w856]\
  Disable one axis of a nonzero two-axis port; check the other offset, chrome and payload. Include El whose sole child frame is smaller than its descendant overflow.
  - T0991 L148 `test_layout_clears_scroll_when_scrollbar_disabled`
  - T0992 L176 `test_scrollable_el_uses_child_frame_height_for_content`
  - T0993 L248 `test_layout_clears_only_disabled_scroll_axis`

### Patch and ownership

#### `src/tree/patch.rs`

- **Witness · Mixed** — [D2] · [D3] · [tests.rs:559][w374] · [identity.rs:38][w468] · [topology.rs:194][w955] · [stable_identity_test.exs:125][we247] · [stable_identity_test.exs:306][we256] · [stable_identity_test.exs:326][we257] · [nearby_layers_test.exs:255][we722]\
  Keep surviving occurrences across attr, edge and slot edits. Insertion/removal ends stale access, including descendants. No exact arena index/revision promises.
  - T0994 L2019 `test_set_attrs_preserves_node_ix_and_mount_revision`
  - T0995 L2046 `test_set_children_reorder_preserves_existing_child_ixs`
  - T0996 L2098 `test_set_nearby_mounts_reorder_preserves_existing_mount_ixs`
  - T0997 L2178 `test_set_nearby_mounts_slot_change_preserves_node_ix`
  - T0998 L2228 `test_topology_links_stay_consistent_across_representative_mutation_batch`
  - T0999 L2334 `test_insert_subtree_preserves_existing_ixs_and_stamps_new_nodes`
  - T1001 L2430 `test_insert_nearby_subtree_preserves_existing_ixs_and_stamps_new_nodes`
  - T1002 L2526 `test_remove_prunes_old_id_mapping_before_slot_reuse`
  - T1003 L2564 `test_remove_recursively_prunes_descendant_id_mappings`
  - T1004 L2604 `test_remove_then_insert_batch_preserves_sibling_ixs_and_stamps_new_nodes`
  - T1024 L3508 `test_insert_subtree_stamps_inserted_nodes_with_batch_revision`
  - T1025 L3539 `test_set_attrs_preserves_existing_mount_revision`
  - T1032 L3766 `test_set_children_preserves_existing_mount_revisions`
  - T1033 L3810 `test_remove_then_reinsert_stamps_new_mount_revision`
- **Witness · Mixed** — [D26] · [D31] · [enter.rs:131][w561] · [schedule.rs:16][w787]\
  A newly animated panel must receive its real slot before first paint, independent of old dirty category.
  - T1000 L2390 `test_insert_nearby_subtree_with_animation_requires_resolve_instead_of_refresh_layout`
- **Witness · Mixed** — [D2] · [D29] · [exit.rs:166][w573] · [exit.rs:245][w574] · [exit.rs:344][w576] · [exit.rs:597][w581]\
  Park ordinary and Nearby ghosts without disturbing survivors, starting at displayed alpha.
  - T1005 L2666 `test_animated_remove_keeps_live_ixs_stable_while_adding_ghost`
  - T1006 L2718 `test_animated_remove_retargets_exit_spec_to_current_visual_alpha`
  - T1007 L2752 `test_animated_nearby_remove_keeps_live_ixs_stable_while_adding_ghost`
  - T1008 L2842 `test_multiple_animated_nearby_removes_keep_all_ghost_mounts`
- **Partial · Mixed** — [D27] · [scrolling.rs:266][w853] · [scrolling.rs:327][w854] · [inherited_scroll_test.exs:123][we574]\
  Keep scroll and hover through unrelated attrs and retained-axis changes. Check axis removal separately.
  - T1009 L2922 `test_preserve_runtime_attrs_on_patch`
  - T1010 L2955 `test_preserve_runtime_attrs_on_patch_when_axis_present`
- **Partial · Behavior** — [D5] · [interaction_styles_test.exs:243][we588] · [mouse_listeners_test.exs:177][we690]\
  Withdraw hover styling under a still pointer; verify its ink clears without fabricating a boundary callback.
  - T1011 L2988 `test_patch_clears_mouse_over_active_when_mouse_over_removed`
- **Retired · Internal** — [D1] · [D3]\
  Opcode batch revision and dirty categories are retired. Check accepted revision and actual consumers rather than copying invalidation enums.
  - T1012 L3014 `test_apply_patches_advances_revision_once_per_batch`
  - T1013 L3034 `test_apply_patches_classifies_event_attr_as_registry`
  - T1014 L3054 `test_apply_patches_classifies_visual_attr_as_paint`
  - T1016 L3175 `test_apply_patches_classifies_content_attr_as_measure`
  - T1017 L3195 `test_apply_patches_classifies_fixed_box_content_attr_as_paint`
  - T1020 L3283 `test_apply_patches_classifies_plain_column_text_label_content_as_paint`
  - T1023 L3485 `test_apply_patches_classifies_child_changes_as_structure`
- **Gap · Behavior** — [D13] · [D14]\
  Toggle inherited strike on a warm decorated paragraph without changing text. Verify every continuation gains/loses only its rule.
  - T1015 L3074 `test_apply_patches_invalidates_paragraph_when_inherited_strike_toggles`
- **Partial · Mixed** — [D5] · [D28] · [editor.rs:451][w316] · [publication.rs:566][w818] · [multiline_geometry_test.exs:56][we698] · [multiline_geometry_test.exs:95][we700] · [single_line_edit_test.exs:33][we844] · [stage_isolation_test.exs:647][we867]\
  Add same-value and absent-content patches to focused and unfocused editors during native edits. Assert no stale rewind, premature wrap, or duplicate change.
  - T1018 L3225 `test_single_line_app_proposal_defers_paint_until_accepted`
  - T1019 L3254 `test_multiline_app_proposal_defers_layout_until_accepted`
  - T1026 L3561 `test_app_content_proposal_does_not_overwrite_native_content`
  - T1027 L3592 `test_set_attrs_preserves_text_input_content_origin_when_content_absent`
  - T1028 L3621 `test_set_attrs_buffers_focused_text_input_patch_content`
  - T1029 L3662 `test_unfocused_app_content_is_also_a_versioned_proposal`
- **Partial · Behavior** — [D6] · [D13] · [row.rs:106][w622] · [row.rs:129][w825] · [text_alignment_test.exs:73][we966]\
  Check width-changing label recentering in a fixed Column and peer displacement in a Row; include equal-advance control.
  - T1021 L3360 `test_apply_patches_relayouts_centered_column_text_label`
  - T1022 L3419 `test_apply_patches_keeps_row_text_label_content_as_measure`
- **Partial · Mixed** — [D5] · [allocations.rs:2505][w380] · [slider_input_test.exs:53][we863] · [stage_isolation_test.exs:1375][we891]\
  Assert matching and delayed slider echoes cause no visual step and no duplicate callback, not a particular damage enum.
  - T1030 L3698 `test_runtime_owned_slider_patch_matching_current_value_is_noop`
  - T1031 L3732 `test_runtime_owned_slider_delayed_patch_marker_is_not_paint_damage`
- **Witness · Behavior** — [D29] · [identity.rs:82][w588] · [identity.rs:260][w592] · [list_row.rs:118][w594] · [list_row.rs:151][w595] · [list_row_lifecycle_test.exs:144][we616] · [live_exit_test.exs:166][we633]\
  Preserve subtree ink and remove all interaction including nested controls, not merely the root press.
  - T1034 L3854 `test_remove_with_animate_exit_creates_sanitized_child_ghost`
  - T1035 L3915 `test_remove_with_animate_exit_preserves_ghost_subtree_topology`
  - T1036 L3951 `test_remove_with_animate_exit_keeps_rendering_but_drops_press_listener`
- **Witness · Behavior** — [D26] · [D29] · [exit.rs:166][w573] · [exit.rs:344][w576] · [identity.rs:146][w589]\
  Ghost keeps its anchor before a newly inserted ordinary or Nearby peer, even across slots.
  - T1037 L3990 `test_insert_subtree_preserves_ghost_anchor_against_live_order`
  - T1038 L4042 `test_insert_nearby_subtree_keeps_ghost_before_new_live_nearby`
  - T1039 L4085 `test_insert_nearby_subtree_keeps_ghost_before_new_live_nearby_across_slots`

### Painting and interaction geometry

#### `src/tree/render/tests/cache.rs`

- **Retired · Internal** — [D1]\
  Layer counts, structural boundaries and payload generations for camera, motion, scroll and slider. No legacy compositor layer graph.
  - T1040 L36 `camera_like_semantic_topology_is_exact_and_generation_local`
  - T1042 L170 `root_and_nearby_boundaries_do_not_depend_on_dirty_state`
  - T1045 L305 `declared_scroll_and_animation_boundaries_are_structural`
  - T1046 L415 `paint_animation_does_not_create_a_compositor_layer`
  - T1047 L476 `scroll_content_normalizes_offset_out_of_payload_generation`
  - T1048 L533 `nested_slider_generation_is_local_and_scroll_offset_independent`
  - T1049 L609 `clean_nearby_fragment_reuses_the_mounted_subtree_without_descending`
- **Partial · Mixed** — [D1] · [D5] · [video_interop_session_test.exs:216][we1036] · [video_interop_session_test.exs:261][we1037] · [video_interop_session_test.exs:346][we1040]\
  Keep video fresh under moving/clipped Nearby without layout or pixel snapshot fallback. Add a deterministic layered camera scene and compare static regions; old run-hit counts are not required.
  - T1041 L86 `warm_camera_like_scene_reuses_every_static_run_while_video_stays_direct`
  - T1043 L190 `video_under_cacheable_nearby_becomes_local_direct_media`
  - T1044 L242 `animated_video_stays_direct_below_its_cacheable_animation_boundary`

#### `src/tree/render/tests/color.rs`

- **Partial · Behavior** — [D3] · [attr_codec_test.exs:426][we54] · [color_test.exs:25][we90] · [color_test.exs:29][we91] · [emrg_roundtrip_test.exs:569][we1165]\
  Verify exact native RGBA order and named/unknown defaults, not only DSL tuples.
  - T1050 L3 `test_named_colors`
  - T1051 L30 `test_color_to_u32`

#### `src/tree/render/tests/multiline.rs`

- **Witness · Behavior** — [D5] · [D14] · [text_align.rs:232][w950] · [text_align.rs:271][w951] · [multiline_geometry_test.exs:56][we698] · [multiline_geometry_test.exs:75][we699]\
  Wrapped ink, selected range, caret and picks track edits through warm replay.
  - T1052 L14 `multiline_word_wrap_paint_selection_caret_and_interaction_agree`
  - T1053 L90 `multiline_word_wrap_raster_and_warm_cache_follow_native_edits`

#### `src/tree/render/tests/paint.rs`

- **Gap · Behavior** — [D16] · [D21] · [raster_images_test.exs:521][we784]\
  Main delayed pending ink 100 ms. The audited renderer painted dots in the first detached snapshot. [Fixed and tested since audit](#follow-ups-since-the-audit).
  - T1054 L218 `test_render_image_source_pending_delays_loading_indicator`
- **Witness · Behavior** — [D16] · [publication.rs:261][w812] · [raster_images_test.exs:40][we768]\
  Ready file wakes a previously pending scene without another edit.
  - T1055 L258 `test_cached_pending_image_subtree_refreshes_when_asset_becomes_ready`
- **Partial · Behavior** — [D18] · [D22] · [raster_images_test.exs:265][we774] · [raster_images_test.exs:413][we780]\
  Compare two high-contrast backgrounds at the inner edge of direct and nested cover, and right edge of touching contain.
  - T1056 L318 `test_render_image_cover_border_has_no_inner_gap_from_background`
  - T1057 L425 `test_render_nested_image_cover_has_no_inner_gap_from_parent_background`
  - T1058 L588 `test_render_nested_image_contain_has_no_right_gap_when_touching_horizontal_edges`
- **Gap · Behavior** — [D16]\
  Compare rounded background self-clip in pending and failed states independently from the ready artwork. Include a transparent corner.
  - T1059 L728 `test_render_background_image_pending_uses_self_clip`
  - T1060 L777 `test_render_background_image_failed_uses_self_clip`
- **Witness · Mixed** — [D20] · [D21] · [emerge_skia_test.exs:380][we1125] · [emerge_skia_test.exs:400][we1126]\
  Apply tint to vector ink; reject a raster at an SVG-only site via an authorized source, not a cache ID.
  - T1061 L820 `test_render_svg_source_with_color_emits_tinted_image_command`
  - T1062 L869 `test_render_svg_source_rejects_raster_asset_ids`
- **Witness · Mixed** — [D27] · [scrollbars.rs:147][w352] · [scrollbars.rs:369][w353] · [scrolling_test.exs:113][we836]\
  Both thumb axes use installed travel; hover expands visible chrome.
  - T1063 L907 `test_render_scrollbar_y_thumb`
  - T1064 L981 `test_render_scrollbar_x_thumb`
  - T1065 L1058 `test_render_scrollbar_hover_uses_wider_thumb`
- **Partial · Mixed** — [D16] · [D25] · [image_backgrounds_test.exs:114][we557] · [paragraph_border_test.exs:78][we757] · [emrg_roundtrip_test.exs:528][we1164]\
  Verify ordinary dashed and side-specific borders in pixels and shadow order, not command tags; inline coverage alone is insufficient.
  - T1066 L1092 `test_render_border_uniform_emits_border_cmd`
  - T1067 L1121 `test_render_border_edges_emits_border_edges_cmd`
  - T1068 L1157 `test_render_border_dashed_passes_style`
  - T1069 L1186 `test_render_shadow_emits_before_background`
  - T1070 L1220 `test_render_inset_shadow_emits_after_background`
- **Partial · Behavior** — [D25] · [D27] · [recordings.rs:355][w890] · [scrolling_test.exs:332][we841] · [scrolling_test.exs:369][we842]\
  Restore nested grid at first/last row with top/right rounding and horizontal glow inside padding and trailing space.
  - T1071 L1254 `test_demo_interaction_scroll_panel_keeps_top_and_right_rounded_edges`
  - T1072 L1322 `test_glow_cards_in_scroll_y_panel_bleed_horizontally_at_outer_grid_edges`
  - T1073 L1440 `test_demo_like_nested_glow_cards_bleed_into_scroll_panel_padding_and_trailing_space`
- **Gap · Mixed** — [D25]\
  Check border width with no color: reserve insets but do not paint an accidental default stroke. A command count is unnecessary.
  - T1074 L1767 `test_render_no_border_without_color`
- **Partial · Mixed** — [D25] · [gradient_test.exs:21][we537] · [grayscale.rs:26][w462] · [paragraph_flow_test.exs:155][we764]\
  Assert corner/center colors on a block gradient with large angle, distinct radii and an interior stop; omit command-count expectations.
  - T1075 L1786 `test_render_gradient_with_rounded_corners_uses_self_clip`
  - T1076 L1841 `test_render_gradient_without_radius_has_no_self_clip`
  - T1077 L1875 `test_render_gradient_with_per_corner_radius_uses_self_clip`
  - T1078 L1931 `test_render_gradient_with_per_corner_radius_clips_corner_pixels`
  - T1083 L2176 `multicolor_gradient_paints_middle_stop_and_keeps_clip_and_large_angle`
- **Partial · Behavior** — [D25] · [paragraph_border_test.exs:78][we757] · [emrg_roundtrip_test.exs:528][we1164]\
  Pin pill radius clamp, isolated bottom edge, asymmetric widths and style-specific raster corners on a non-inline block.
  - T1079 L1971 `test_render_uniform_pill_border_matches_clamped_rounded_clip`
  - T1080 L2063 `test_render_border_edges_asymmetric_widths`
  - T1081 L2101 `test_render_border_edges_bottom_only`
  - T1082 L2138 `test_render_border_edges_with_style`

#### `src/tree/render/tests/paragraph.rs`

- **Partial · Mixed** — [D13] · [D14] · [prose.rs:30][w799] · [paragraph_alignment_test.exs:67][we750] · [paragraph_border_test.exs:27][we753] · [paragraph_border_test.exs:109][we758]\
  Compare aligned continuation background, underline, strike and glyph positions next to a float, not text command totals.
  - T1084 L8 `aligned_paragraph_text_and_decorations_share_positions_and_owner_paint`
  - T1085 L94 `test_render_paragraph_emits_text_commands`
  - T1086 L174 `test_render_paragraph_renders_float_child_and_fragments`
  - T1088 L350 `test_render_paragraph_underline_and_strike`
  - T1090 L433 `test_render_paragraph_with_background`
- **Changed · Mixed** — [D11] · [D14] · [D26] · [inline.rs:5][w780] · [text_column_test.exs:139][we974]\
  Declaration order, not mandatory float-first event order. Add overlapping local float and inline listeners.
  - T1087 L252 `test_render_paragraph_rebuild_keeps_float_before_inline_event_children`
- **Partial · Behavior** — [D14] · [document.rs:241][w442] · [inline.rs:96][w782]\
  Check an empty paragraph paints no stray glyphs after removing all spans.
  - T1089 L407 `test_render_paragraph_no_fragments`
- **Partial · Mixed** — [D14] · [D16] · [paragraph_border_test.exs:33][we754] · [paragraph_border_test.exs:66][we756] · [paragraph_border_test.exs:109][we758] · [paragraph_border_test.exs:187][we759] · [paragraph_flow_test.exs:155][we764]\
  Add per-continuation gradient origins, rounded clips and missing-background controls with stacked outer/fill/inset/text/border pixels.
  - T1091 L526 `inline_decoration_matrix_reuses_complete_shared_box_paint`
  - T1094 L740 `inline_wrappers_without_a_background_emit_no_background_draws`
  - T1095 L783 `inline_color_backgrounds_clone_per_line_with_corner_clips_and_gradient_bounds`
  - T1096 L844 `inline_background_paints_between_outer_and_inset_shadows_before_text_and_border`
- **Partial · Behavior** — [D14] · [D27] · [content.rs:366][w913] · [paragraph_border_test.exs:56][we755] · [scrolling_test.exs:332][we841]\
  Place an offscreen decorated continuation with only its shadow reaching the window; test all four scroll-axis masks.
  - T1092 L636 `inline_shadow_culling_includes_overflow_beyond_the_paragraph_frame`
  - T1093 L673 `inline_shadow_overflow_obeys_each_scroll_axis`

#### `src/tree/render/tests/pipeline.rs`

- **Retired · Internal** — [D1] · [D5]\
  Comparing two retired registry builders is not a retained oracle. Compare sealed pixels and routed points to independent observations.
  - T1097 L12 `combined_refresh_matches_separate_render_and_registry_for_interactive_tree`
  - T1099 L150 `combined_refresh_matches_separate_registry_for_local_and_escape_nearby`
- **Witness · Behavior** — [D25] · [transforms.rs:323][w734] · [transforms.rs:109][w959]\
  Move across a fixed parent clip without moving the clip.
  - T1098 L91 `compositor_animation_moves_content_behind_a_fixed_parent_clip`
- **Witness · Mixed** — [D1] · [D27] · [visibility.rs:78][w897] · [visibility.rs:195][w898] · [scopes.rs:94][w896] · [transforms.rs:323][w734] · [recordings.rs:51][w887]\
  Cull only absent contributors. Retain transformed and shadow reach, and expose the new content after a scroll; exact traversal differs.
  - T1100 L415 `test_scroll_viewport_culling_skips_offscreen_child_roots_before_render_visit`
  - T1101 L439 `test_cached_scroll_container_repaints_direct_content_when_scroll_offset_changes`
  - T1102 L525 `test_render_skips_child_fully_outside_inherited_clip`
  - T1103 L566 `test_render_keeps_shadow_overflow_that_reaches_inherited_clip`
  - T1104 L619 `test_render_keeps_transformed_child_that_reaches_inherited_clip`
- **Changed · Behavior** — [D6] · [D25] · [el_child_alignment_test.exs:67][we502] · [el_child_fill_test.exs:172][we510] · [transforms.rs:109][w959]\
  El allows overflow; linear containers still clip. Test signed overflow inside an enclosing rounded linear clip, not a blanket host clip.
  - T1105 L661 `test_render_nested_wrapper_children_use_host_clips`
  - T1106 L836 `test_render_transformed_children_stay_inside_parent_host_clip`
  - T1107 L985 `test_render_rounded_parent_clips_child_background_corners`
- **Witness · Behavior** — [D26] · [nearby.rs:44][w771] · [nearby_layers_test.exs:57][we719]\
  All six mounts use the final host frame and slot axis.
  - T1108 L1071 `test_nearby_position_calculations`
- **Witness · Mixed** — [D16] · [D25] · [transforms.rs:37][w730] · [static_transforms_test.exs:16][we929] · [static_transforms_test.exs:180][we934]\
  Translation, rotation, scaling and group alpha must be visible and hit-consistent, not necessarily separate commands or layers.
  - T1109 L1161 `test_render_emits_translate_for_move`
  - T1110 L1198 `test_render_emits_rotate_for_rotation`
  - T1111 L1234 `test_render_emits_scale_for_scale`
  - T1112 L1270 `test_render_emits_alpha_layer`
- **Partial · Behavior** — [D16] · [D25] · [tests.rs:147][w334] · [paragraph_border_test.exs:245][we760] · [static_transforms_test.exs:201][we935]\
  Verify half-alpha shadow, non-nearest rounded ancestor body clip, transparent center and zero-offset glow on every side.
  - T1113 L1297 `test_alpha_shadow_keeps_shadow_visible_and_alpha_reduced_inside_parent_clip`
  - T1114 L1388 `nested_alpha_shadow_body_keeps_non_nearest_rounded_ancestor_clip`
  - T1115 L1459 `test_outer_shadow_on_transparent_rounded_element_reveals_center`
  - T1116 L1523 `test_zero_offset_outer_glow_paints_all_sides`
- **Gap · Mixed** — [D25] · [D27]\
  Place a glowing thumb on a focused Slider inside a moving scrollport. Compare top/right overflow cold, warm and after scroll; the thumb must not be clipped to its rail.
  - T1117 L1579 `test_slider_thumb_outer_glow_bleeds_past_slider_frame`
  - T1118 L1683 `test_cached_slider_thumb_glow_bleeds_past_slider_frame`
  - T1150 L4223 `test_scroll_moving_focused_slider_glow_escapes_non_scroll_ancestor_clip`
  - T1151 L4367 `test_cached_focused_slider_glow_escapes_non_scroll_ancestor_clip`
- **Partial · Behavior** — [D16] · [D25] · [grayscale.rs:136][w466] · [transforms.rs:109][w959]\
  Add an unrelated following sibling after clip/alpha/transform and assert unchanged pixels and inverse.
  - T1119 L1834 `test_tree_clip_scope_does_not_clip_following_sibling_pixels`
  - T1120 L1872 `test_tree_alpha_scope_does_not_affect_following_sibling_pixels`
  - T1121 L1915 `test_tree_transform_scope_does_not_affect_following_sibling_pixels`
- **Witness · Behavior** — [D25] · [pixels.rs:710][w668] · [static_transforms_test.exs:16][we929]\
  Parent frame, descendants and local points translate together.
  - T1122 L1957 `test_render_translated_full_width_row_moves_host_frame_and_children_together`
- **Retired · Internal** — [D25]\
  No explicit command for an identity transform is a representation detail.
  - T1123 L2033 `test_render_skips_transform_when_default`
- **Witness · Behavior** — [D26] · [nearby.rs:213][w774] · [inline.rs:35][w781] · [ordering.rs:89][w784] · [scopes.rs:80][w794] · [nearby_layers_test.exs:57][we719]\
  Behind stays local between backdrop and content. Escape order follows declarations and obeys explicit guards.
  - T1124 L2056 `test_render_nearby_behind_and_in_front_order`
  - T1125 L2152 `test_render_behind_between_background_and_children`
  - T1126 L2256 `test_render_behind_inside_host_clip`
  - T1128 L2491 `test_render_nearby_above_below_order_after_parent`
  - T1129 L2588 `test_render_front_nearby_escapes_ancestor_host_clip`
  - T1130 L2672 `test_render_same_host_escape_nearby_uses_definition_order_across_slots`
  - T1131 L2755 `test_render_clip_nearby_clips_escape_overlay`
- **Gap · Mixed** — [D26] · [D28]\
  Todo placeholder behind an empty editor: compare cold/warm, focus, edit and undo. Require visible placeholder pixels, not just equality of two renderings. Also check input.
  - T1127 L2346 `test_todo_create_placeholder_behind_text_input_survives_cached_layer_composition`
- **Partial · Behavior** — [D25] · [D26] · [transforms.rs:76][w958] · [slider_geometry_test.exs:111][we860] · [slider_input_test.exs:163][we866]\
  Quarter-turn the root with a front panel, nested fill and Slider near both endpoints. Verify ink and inverse on the same frame.
  - T1132 L2808 `test_render_rotated_root_paints_in_front_nearby_from_logical_render_frame`
  - T1133 L2857 `test_render_rotated_root_keeps_nested_fill_column_content_visible`
  - T1134 L3050 `test_render_rotated_slider_paints_track_and_thumb_near_range_edges`
- **Gap · Mixed** — [D20] · [D27]\
  Scroll a Slider with an SVG thumb over differently colored tracks. Assert thumb wins on overlap after reuse and drag, including pending→ready. Do not prescribe the owning layer.
  - T1135 L3083 `test_svg_slider_thumb_paints_above_scroll_moving_track_layers`
- **Witness · Behavior** — [D11] · [D26] · [ordering.rs:25][w783] · [ordering.rs:89][w784] · [nearby_layers_test.exs:289][we723]\
  Panel beats ordinary peer, siblings follow declaration order, nested submenu follows both siblings and ancestor front wins. Transform does not define a layer.
  - T1136 L3281 `test_render_earlier_child_escape_paints_after_later_normal_sibling`
  - T1137 L3362 `test_render_ancestor_in_front_beats_descendant_below`
  - T1138 L3456 `test_render_later_sibling_escape_beats_earlier_sibling_escape`
  - T1139 L3550 `test_render_transforms_do_not_change_escape_z_order`
  - T1140 L3621 `test_render_nested_escape_submenu_paints_after_parent_menu`
- **Witness · Behavior** — [D26] · [nearby.rs:44][w771] · [admission.rs:107][w778] · [nearby_layers_test.exs:57][we719] · [stage_isolation_test.exs:1988][we914]\
  Front fill and explicit overflow align on the border box. Side panels take the appropriate final edge and can escape ordinary clipping.
  - T1141 L3705 `test_render_in_front_fill_uses_parent_border_box_slot`
  - T1142 L3772 `test_render_in_front_explicit_size_can_overflow_slot_with_alignment`
  - T1143 L3824 `test_render_above_fill_width_uses_parent_slot`
  - T1144 L3876 `test_render_on_right_fill_height_uses_parent_slot`
  - T1145 L3928 `test_render_in_front_ignores_host_clip`
- **Partial · Behavior** — [D25] · [D27] · [scopes.rs:11][w793] · [static_transforms_test.exs:201][we935]\
  Preserve shadow reach through multiple ordinary ancestors and padding. Add independent top/right padding probes with nontransparent parent.
  - T1146 L3982 `test_outer_shadow_escapes_non_scrollable_ancestor_clip`
  - T1147 L4042 `test_outer_shadow_escapes_nested_non_scrollable_ancestor_clips`
  - T1148 L4099 `test_outer_shadow_bleeds_into_parent_padding`
  - T1149 L4164 `test_outer_shadow_bleeds_into_parent_top_and_right_padding`
- **Witness · Behavior** — [D25] · [D27] · [scopes.rs:94][w896] · [scrolling_test.exs:332][we841] · [scrolling_test.exs:369][we842]\
  Enabled axes constrain outer shadow; a free axis may bleed, while two-axis ports retain the rounded guard.
  - T1152 L4493 `test_outer_shadow_clips_only_on_vertical_scroll_axis`
  - T1153 L4588 `test_outer_shadow_clips_only_on_horizontal_scroll_axis`
  - T1154 L4683 `test_outer_shadow_reuses_full_rounded_clip_when_both_scroll_axes_enabled`
- **Witness · Mixed** — [D25] · [D27] · [recordings.rs:119][w888] · [recordings.rs:355][w890] · [scopes.rs:19][w895] · [scrolling_test.exs:369][we842]\
  Nested content and shadow use one net displacement and current stationary port geometry. No translation opcode count.
  - T1155 L4775 `test_scrollable_shadowed_child_uses_one_composition_translation`
  - T1156 L4883 `test_nested_scroll_host_clip_uses_canonical_geometry_with_local_translation`
  - T1157 L4992 `test_render_scroll_host_clip_uses_current_frame_geometry`
- **Partial · Mixed** — [D25] · [paragraph_border_test.exs:78][we757] · [raster_images_test.exs:230][we773]\
  Assert complete border outside the content clip including square corners. Push/pop count is not an output property.
  - T1158 L5062 `test_border_renders_after_host_clip_pops`
  - T1159 L5140 `test_render_uses_only_background_self_clip_when_nothing_else_is_clipped`
  - T1160 L5168 `test_host_clip_pushes_once_for_square_border`
- **Witness · Behavior** — [D25] · [D26] · [nearby.rs:213][w774]\
  A transformed descendant cannot bypass an explicit Nearby clip.
  - T1161 L5208 `test_render_clip_nearby_clips_escape_overlay_under_transformed_descendant`

#### `src/tree/render/tests/text.rs`

- **Witness · Mixed** — [D13] · [font_spacing.rs:17][w457] · [font_spacing.rs:141][w460] · [row.rs:162][w826] · [text_alignment_test.exs:73][we966] · [text_alignment_test.exs:138][we968]\
  Use visual overhang, signed gaps, scaled insets and clipped ink/rule positions. Do not prescribe per-glyph commands.
  - T1162 L9 `test_render_text_with_underline_and_strike_emits_decoration_rects`
  - T1163 L59 `test_render_left_aligned_text_offsets_left_overhang`
  - T1165 L153 `test_render_text_with_spacing_emits_per_glyph_commands`
  - T1166 L195 `test_render_text_insets_by_padding_and_border`
  - T1167 L234 `test_render_text_leaf_uses_host_clip`
- **Gap · Behavior** — [D13]\
  Sample undecorated default text over white and require black interior ink without a supplied color.
  - T1164 L119 `test_render_text_defaults_to_black`
- **Witness · Behavior** — [D5] · [D28] · [multiline_geometry_test.exs:75][we699] · [text_composition_test.exs:24][we975] · [text_composition_test.exs:66][we976] · [wayland_input_protocol_test.exs:659][we1068]\
  Selection, preedit underline and IME caret correspond to installed wrapped lines, not just emitted rectangles.
  - T1168 L265 `test_render_text_input_preedit_underlines_segment_and_reports_composition_caret`
  - T1169 L353 `test_render_text_input_selection_emits_highlight_rect`
  - T1170 L386 `test_render_multiline_text_input_places_caret_on_wrapped_second_line`
- **Partial · Mixed** — [D15] · [D27] · [content.rs:366][w913] · [text_column_test.exs:52][we971]\
  Check actual TextColumn glyphs before/after scrolling through a shared float band, not command existence.
  - T1171 L417 `test_render_scrollable_text_column_emits_text_commands`
- **Partial · Behavior** — [D13] · [D26] · [schedule.rs:317][w792] · [interaction_styles_test.exs:88][we582]\
  Place a label solely in Nearby and change inherited family, spacing and size while host geometry is unchanged.
  - T1172 L535 `test_nearby_text_inherits_parent_font_context`

#### `src/tree/scene.rs`

- **Changed · Behavior** — [D6] · [D25] · [el_child_alignment_test.exs:67][we502] · [el_child_fill_test.exs:172][we510] · [transforms.rs:109][w959]\
  El allows overflow; linear containers still clip. Test signed overflow inside an enclosing rounded linear clip, not a blanket host clip.
  - T1173 L287 `child_context_always_applies_host_clip_for_children`
- **Partial · Behavior** — [D25] · [D26] · [inline.rs:35][w781] · [scopes.rs:80][w794]\
  Check a behind under asymmetric clipped borders; local stacking does not establish exact corner coverage.
  - T1174 L328 `child_context_always_applies_host_clip_for_behind_content`
- **Witness · Mixed** — [D25] · [D27] · [recordings.rs:119][w888] · [recordings.rs:355][w890] · [scrolling_test.exs:144][we837]\
  Ancestor and nested scroll offsets compose; screen-space clips and hits use current frames.
  - T1175 L373 `resolve_node_state_keeps_scrolled_inherited_clip_in_screen_space`
  - T1176 L419 `resolve_node_state_uses_current_frame_geometry`
  - T1177 L446 `child_context_accumulates_ancestor_and_local_scroll_for_grandchildren`
- **Witness · Mixed** — [D26] · [nearby_layers_test.exs:57][we719] · [mouse_listeners_test.exs:100][we688]\
  Block at the panel root, not every descendant. Children win before the barrier.
  - T1178 L512 `overlay_child_context_marks_only_overlay_root_as_front_nearby_root`

#### `src/tree/scrollbar.rs`

- **Partial · Behavior** — [D27] · [scrollbars.rs:147][w352] · [scrollbars.rs:369][w353] · [scrolling_test.exs:113][we836]\
  Pin default 5→7 thickness on both axes, 24 minimum capped by track length, endpoint clamping and zero-travel behavior.
  - T1179 L161 `test_vertical_metrics_default_and_hover_thickness`
  - T1180 L186 `test_horizontal_metrics_default_and_hover_thickness`
  - T1181 L211 `test_min_thumb_length_applies`
  - T1182 L223 `test_scroll_offset_is_clamped_for_thumb_position`

#### `src/tree/text_layout/tests.rs`

- **Partial · Behavior** — [D14] · [D28] · [multiline.rs:295][w327] · [text_align.rs:232][w950] · [multiline_geometry_test.exs:75][we699] · [font_spacing_test.exs:76][we527]\
  Add every prefix of ASCII, LF, combining and multibyte strings at fractional wrap widths; assert measured row stops and cursor↔hit inversion for each prefix.
  - T1183 L58 `word_wrap_remeasures_the_moved_word_prefix`
  - T1184 L88 `word_wrap_stays_consistent_on_each_edit_with_spacing_and_newlines`
  - T1185 L113 `word_wrap_cursor_and_hit_positions_use_the_remeasured_lines`

#### `src/tree/transform.rs`

- **Witness · Behavior** — [D25] · [transforms.rs:36][w957] · [inline.rs:300][w979] · [raster_images_test.exs:139][we771] · [static_transforms_test.exs:16][we929]\
  Forward and inverse coordinates roundtrip; rotation and scale pivot about the centered frame, not the AABB origin.
  - T1186 L233 `affine_inverse_round_trips_points`
  - T1187 L250 `interaction_transform_keeps_center_fixed_under_rotation_and_scale`

[D1]: ../guides/internals/retained-decisions.md#d1-one-producer-one-invalidation
[D2]: ../guides/internals/retained-decisions.md#d2-identify-occurrences-rather-than-matching-subtrees
[D3]: ../guides/internals/retained-decisions.md#d3-replace-one-target-instead-of-sending-a-list-of-mutations
[D4]: ../guides/internals/retained-decisions.md#d4-reserve-before-committing
[D5]: ../guides/internals/retained-decisions.md#d5-publish-input-with-the-successful-submission
[D6]: ../guides/internals/retained-decisions.md#d6-resolve-constraints-at-the-site-that-offers-the-space
[D7]: ../guides/internals/retained-decisions.md#d7-share-fill-widths-per-wrapped-line
[D8]: ../guides/internals/retained-decisions.md#d8-submit-the-same-retained-drawing-to-explicit-wayland-presenters
[D9]: ../guides/internals/retained-decisions.md#d9-apply-supported-live-controls-directly
[D10]: ../guides/internals/retained-decisions.md#d10-wrap-columns-at-the-resolved-height
[D11]: ../guides/internals/retained-decisions.md#d11-place-alignment-groups-without-changing-stacking
[D12]: ../guides/internals/retained-decisions.md#d12-distribute-even-gaps-after-sizing-each-linear-group
[D13]: ../guides/internals/retained-decisions.md#d13-align-single-line-ink-inside-its-settled-text-box
[D14]: ../guides/internals/retained-decisions.md#d14-break-paragraph-lines-once-and-submit-their-hit-regions-with-the-ink
[D15]: ../guides/internals/retained-decisions.md#d15-resolve-shared-float-bands-in-document-order
[D16]: ../guides/internals/retained-decisions.md#d16-apply-image-opacity-at-the-compositing-boundary
[D17]: ../guides/internals/retained-decisions.md#d17-bind-jpeg-pixels-in-display-orientation
[D18]: ../guides/internals/retained-decisions.md#d18-fit-decoded-memory-to-the-prepared-drawing
[D20]: ../guides/internals/retained-decisions.md#d20-share-one-skia-picture-per-svg-source-on-every-renderer
[D21]: ../guides/internals/retained-decisions.md#d21-declare-artwork-by-source-not-cache-id
[D22]: ../guides/internals/retained-decisions.md#d22-turn-the-media-shape-not-its-device-bounds
[D23]: ../guides/internals/retained-decisions.md#d23-use-the-allocated-edge-for-image-aspect-sizing
[D24]: ../guides/internals/retained-decisions.md#d24-decode-still-webp-on-the-existing-raster-worker
[D25]: ../guides/internals/retained-decisions.md#d25-separate-the-local-box-the-occupied-slot-and-the-installed-pose
[D26]: ../guides/internals/retained-decisions.md#d26-stack-nearby-by-layer-then-by-declaration-order
[D27]: ../guides/internals/retained-decisions.md#d27-scroll-the-content-and-route-against-the-installed-port
[D28]: ../guides/internals/retained-decisions.md#d28-keep-tab-order-out-of-pointer-hit-packing
[D29]: ../guides/internals/retained-decisions.md#d29-exit-is-a-visual-ownership-boundary-not-a-list-of-supported-widgets
[D30]: ../guides/internals/retained-decisions.md#d30-estimate-frame-time-once-let-the-output-supply-the-cadence
[D31]: ../guides/internals/retained-decisions.md#d31-sample-effective-attributes-before-ordinary-layout

[w63]: ../native/emerge_skia/src/backend/headless/output.rs#L297 "atkinson_skips_protected_destinations_but_keeps_two_pixel_hops"
[w247]: ../native/emerge_skia/src/raster_assets/tests.rs#L164 "logical_svg_aliases_share_a_live_snapshot_only_within_the_same_root"
[w253]: ../native/emerge_skia/src/raster_assets/tests.rs#L515 "fitted_jpeg_retains_only_fitted_bytes_and_grows_from_the_same_compressed_source"
[w254]: ../native/emerge_skia/src/raster_assets/tests.rs#L571 "fitted_cache_evicts_the_least_recent_draw_and_honors_both_limits"
[w266]: ../native/emerge_skia/src/session/drm/hotplug.rs#L76 "repeated_cable_cycles_have_one_suspend_and_one_new_handoff_each"
[w269]: ../native/emerge_skia/src/session/drm/mod.rs#L464 "explicit_api_never_becomes_a_different_renderer"
[w295]: ../native/emerge_skia/src/session/timing.rs#L214 "a_failed_opportunity_retries_without_progress_and_recovers_ordinary_pacing"
[w306]: ../native/emerge_skia/src/session/wayland/mod.rs#L53 "explicit_vulkan_is_selected_or_rejected_before_connecting"
[w316]: ../native/emerge_skia/src/tree/editor.rs#L451 "genuine_replacement_clamps_both_predicted_ends_but_an_echo_keeps_them"
[w327]: ../native/emerge_skia/src/tree/multiline.rs#L295 "row_prefix_stops_and_signed_midpoints_match_the_reference"
[w332]: ../native/emerge_skia/src/tree/paint/opacity/tests.rs#L73 "sampled_png_and_precomposited_snapshot_take_one_draw_without_an_opacity_layer"
[w333]: ../native/emerge_skia/src/tree/paint/opacity/tests.rs#L108 "rounded_bitmap_clip_precedes_direct_alpha_without_an_intermediate_surface"
[w334]: ../native/emerge_skia/src/tree/paint/opacity/tests.rs#L147 "overlapping_draws_take_one_content_sized_layer_and_blend_once"
[w352]: ../native/emerge_skia/src/tree/paint/scrollbars.rs#L147 "track_thumb_and_inverse_share_the_frame_origin_and_travel"
[w353]: ../native/emerge_skia/src/tree/paint/scrollbars.rs#L369 "installed_scale_sets_thickness_not_travel_and_effective_alpha_controls_hits"
[w365]: ../native/emerge_skia/src/tree/tests.rs#L165 "padded_text_updates_glyphs_even_when_measure_stops"
[w367]: ../native/emerge_skia/src/tree/tests.rs#L293 "reorder_and_viewport_clip_use_paint_order_for_hits"
[w373]: ../native/emerge_skia/src/tree/tests.rs#L531 "wire_upload_decodes_attributes_and_children_and_accepts_an_empty_replacement"
[w374]: ../native/emerge_skia/src/tree/tests.rs#L559 "invalid_edits_are_atomic_and_stale_keys_cannot_touch_a_new_mount"
[w376]: ../native/emerge_skia/src/tree/tests/allocations.rs#L2265 "fitting_editor_selection_and_five_installed_lines_use_no_heap"
[w379]: ../native/emerge_skia/src/tree/tests/allocations.rs#L2478 "five_slider_layouts_keep_independent_thumb_hits_without_heap_traffic"
[w380]: ../native/emerge_skia/src/tree/tests/allocations.rs#L2505 "five_predicted_slider_values_share_the_stop_not_the_installed_thumb"
[w381]: ../native/emerge_skia/src/tree/tests/allocations.rs#L2576 "five_mouse_readers_keep_their_own_hover_ancestry_and_release_geometry"
[w383]: ../native/emerge_skia/src/tree/tests/allocations.rs#L2711 "a_warm_composed_transform_pulse_through_seal_needs_no_heap"
[w386]: ../native/emerge_skia/src/tree/tests/allocations.rs#L2972 "pinned_finite_pairs_sample_in_flow_without_warm_heap_traffic"
[w397]: ../native/emerge_skia/src/tree/tests/attribute_table.rs#L380 "dormant_state_blocks_are_validated_atomically_on_both_ingresses"
[w398]: ../native/emerge_skia/src/tree/tests/attribute_table.rs#L409 "invalid_virtual_key_descriptors_refuse_the_whole_patch_on_both_ingresses"
[w401]: ../native/emerge_skia/src/tree/tests/bounded.rs#L100 "proportional_fill_redistributes_across_multiple_bounds_in_either_order"
[w405]: ../native/emerge_skia/src/tree/tests/bounded.rs#L318 "replaying_bounded_endpoints_preserves_the_ports_pixels_picks_and_scroll_region"
[w407]: ../native/emerge_skia/src/tree/tests/column.rs#L72 "a_content_host_uses_each_fill_basis_and_an_allocated_column_subdivides_even_that_offer"
[w412]: ../native/emerge_skia/src/tree/tests/column_width.rs#L59 "an_auto_column_observes_fill_presence_not_peer_weights"
[w413]: ../native/emerge_skia/src/tree/tests/column_width.rs#L85 "independent_width_reflows_wrapped_lines_and_places_the_following_child"
[w418]: ../native/emerge_skia/src/tree/tests/dimensions.rs#L298 "every_ordered_pair_and_leaf_on_both_axes"
[w419]: ../native/emerge_skia/src/tree/tests/dimensions.rs#L359 "seeded_dimension_edits_match_math_and_fresh_trees"
[w420]: ../native/emerge_skia/src/tree/tests/dimensions.rs#L466 "seeded_even_row_shares_and_positions_match_math_and_fresh_trees"
[w421]: ../native/emerge_skia/src/tree/tests/dimensions.rs#L470 "seeded_even_column_shares_and_positions_match_math_and_fresh_trees"
[w422]: ../native/emerge_skia/src/tree/tests/dimensions.rs#L525 "an_expression_can_change_its_active_fill_weight_twice"
[w427]: ../native/emerge_skia/src/tree/tests/dimensions/sites.rs#L141 "seeded_el_child_alignment_reads_each_resolved_extent_after_resize"
[w431]: ../native/emerge_skia/src/tree/tests/dimensions/unary.rs#L111 "seeded_el_edits_match_two_axis_math_and_fresh_trees"
[w432]: ../native/emerge_skia/src/tree/tests/dimensions/wrapped.rs#L94 "seeded_wrapped_widths_match_line_math_and_fresh_trees"
[w435]: ../native/emerge_skia/src/tree/tests/dimensions/wrapped_height.rs#L93 "seeded_wrapped_heights_match_cross_offers_and_fresh_trees"
[w437]: ../native/emerge_skia/src/tree/tests/dimensions/zones.rs#L63 "seeded_linear_zones_match_positions_and_fresh_trees"
[w438]: ../native/emerge_skia/src/tree/tests/document.rs#L44 "both_paragraphs_read_the_margin_but_neither_is_charged_its_height"
[w440]: ../native/emerge_skia/src/tree/tests/document.rs#L121 "closed_paragraph_enters_and_leaves_document_flow_at_equal_width"
[w441]: ../native/emerge_skia/src/tree/tests/document.rs#L161 "document_and_paragraph_floats_search_with_measurement_before_excluding_the_final_box"
[w442]: ../native/emerge_skia/src/tree/tests/document.rs#L241 "insets_alone_do_not_expand_an_empty_explicit_paragraph_height"
[w446]: ../native/emerge_skia/src/tree/tests/el_alignment.rs#L8 "each_axis_uses_only_the_immediate_explicit_override"
[w449]: ../native/emerge_skia/src/tree/tests/el_child.rs#L34 "two_axis_policy_and_padding_edits_read_only_the_changed_inputs"
[w452]: ../native/emerge_skia/src/tree/tests/font_publication.rs#L46 "five_font_readers_keep_their_own_glyphs_wrap_and_editor_stops"
[w454]: ../native/emerge_skia/src/tree/tests/font_publication.rs#L119 "new_unicode_in_a_retained_strike_matches_fresh_layout_with_the_old_reader_pinned"
[w457]: ../native/emerge_skia/src/tree/tests/font_spacing.rs#L17 "scalar_gaps_inherit_independently_at_the_declaring_scale_and_share_only_equal_runs"
[w459]: ../native/emerge_skia/src/tree/tests/font_spacing.rs#L106 "mixed_paragraph_fragments_keep_reference_word_metrics_and_wraps_inside_a_text_column"
[w460]: ../native/emerge_skia/src/tree/tests/font_spacing.rs#L141 "a_whitespace_run_has_no_terminal_gap_and_its_rule_uses_the_measured_width"
[w462]: ../native/emerge_skia/src/tree/tests/grayscale.rs#L26 "gradient_glyph_and_border_coverage_protect_even_partial_pixels"
[w464]: ../native/emerge_skia/src/tree/tests/grayscale.rs#L74 "pinned_bitmap_and_tinted_vector_replacement_keep_separate_coverage"
[w466]: ../native/emerge_skia/src/tree/tests/grayscale.rs#L136 "group_opacity_is_inherited_but_not_leaked_to_an_opaque_sibling"
[w468]: ../native/emerge_skia/src/tree/tests/identity.rs#L38 "kept_branch_moves_and_promotes_with_its_settled_glyphs_and_final_depths"
[w470]: ../native/emerge_skia/src/tree/tests/images.rs#L46 "equal_size_pixel_swap_and_static_opacity_have_no_layout_readers"
[w473]: ../native/emerge_skia/src/tree/tests/images.rs#L183 "early_image_width_uses_the_final_row_offer_never_a_previous_fit"
[w479]: ../native/emerge_skia/src/tree/tests/images.rs#L431 "failed_or_successful_submit_uses_sealed_image_and_hits_even_after_eviction"
[w481]: ../native/emerge_skia/src/tree/tests/images/sizing.rs#L47 "a_column_share_uses_the_final_charges_before_width_flow_or_only_at_placement"
[w482]: ../native/emerge_skia/src/tree/tests/images/sizing.rs#L92 "inherited_height_reaches_nested_wrappers_before_their_peers_split_width"
[w483]: ../native/emerge_skia/src/tree/tests/images/sizing.rs#L122 "wrapped_row_breaks_use_resolved_image_widths_before_offering_a_line"
[w484]: ../native/emerge_skia/src/tree/tests/images/sizing.rs#L147 "transposed_bounds_project_display_pixels_inside_the_allocated_insets"
[w485]: ../native/emerge_skia/src/tree/tests/images/sizing.rs#L198 "sparse_kept_move_uses_the_final_column_weights_or_its_unallotted_height"
[w490]: ../native/emerge_skia/src/tree/tests/layout_rules.rs#L95 "packed_cross_extent_charges_only_between_group_maxima_in_device_order"
[w491]: ../native/emerge_skia/src/tree/tests/linear_even.rs#L15 "wrapping_charges_the_authored_break_gap_but_not_the_even_share_gap"
[w498]: ../native/emerge_skia/src/tree/tests/motion.rs#L103 "an_unsampled_frame_cannot_acknowledge_either_endpoint"
[w499]: ../native/emerge_skia/src/tree/tests/motion.rs#L125 "first_pose_anchors_only_at_progress_and_width_not_background_reads_measure"
[w500]: ../native/emerge_skia/src/tree/tests/motion.rs#L207 "rotating_child_matches_direct_edit_in_pixels_peer_slot_and_local_hits"
[w501]: ../native/emerge_skia/src/tree/tests/motion.rs#L293 "regular_turn_frames_follow_segment_curves_cycles_and_terminal_phase"
[w503]: ../native/emerge_skia/src/tree/tests/motion.rs#L423 "five_rotation_scenes_keep_their_own_hit_geometry_through_blocked_completion_and_remount"
[w505]: ../native/emerge_skia/src/tree/tests/motion.rs#L523 "a_regular_replacement_waits_for_its_own_displayed_zero_not_a_retired_ready_pose"
[w506]: ../native/emerge_skia/src/tree/tests/motion/accordion.rs#L98 "a_wrapping_paragraph_charges_sampled_height_and_reverses_from_displayed_geometry"
[w508]: ../native/emerge_skia/src/tree/tests/motion/accordion.rs#L190 "refused_accordion_body_and_ancestor_edits_preserve_the_displayed_run"
[w518]: ../native/emerge_skia/src/tree/tests/motion/accordion/column/images.rs#L88 "a_completed_aspect_change_retargets_from_installed_height_and_equal_dimensions_only_repaint"
[w519]: ../native/emerge_skia/src/tree/tests/motion/accordion/column/images.rs#L168 "pending_art_and_a_new_width_use_ordinary_image_reflow"
[w520]: ../native/emerge_skia/src/tree/tests/motion/accordion/column/images.rs#L208 "refused_image_edits_preserve_bound_art_and_the_installed_transition"
[w521]: ../native/emerge_skia/src/tree/tests/motion/adjacent.rs#L135 "adjacent_keys_continue_from_the_joint_goal_and_reanchor_the_other_charge"
[w522]: ../native/emerge_skia/src/tree/tests/motion/adjacent.rs#L177 "a_late_segment_sample_keeps_the_previous_goal_but_not_a_replayed_sibling_anchor"
[w523]: ../native/emerge_skia/src/tree/tests/motion/adjacent.rs#L244 "a_sparse_reoffer_preserves_the_remaining_adjacent_intervals"
[w524]: ../native/emerge_skia/src/tree/tests/motion/adjacent.rs#L288 "replacing_the_turn_does_not_restart_or_short_cut_an_admitted_sibling_hold"
[w525]: ../native/emerge_skia/src/tree/tests/motion/adjacent.rs#L364 "a_fixed_pair_reoffer_changes_goals_not_the_already_sampled_charges"
[w526]: ../native/emerge_skia/src/tree/tests/motion/adjacent.rs#L442 "replacing_a_joint_peer_anchors_a_new_hold_only_when_the_peer_is_displayed"
[w528]: ../native/emerge_skia/src/tree/tests/motion/disjoint.rs#L154 "replacing_or_withdrawing_one_clock_does_not_restart_the_other"
[w533]: ../native/emerge_skia/src/tree/tests/motion/disjoint.rs#L564 "a_paired_tick_uses_no_heap_or_visits_in_an_independent_branch"
[w537]: ../native/emerge_skia/src/tree/tests/motion/disjoint.rs#L866 "a_stationary_pointer_selects_ink_only_from_installed_paired_poses"
[w541]: ../native/emerge_skia/src/tree/tests/motion/disjoint.rs#L1208 "withdrawing_either_unshown_successor_on_a_text_card_invalidates_the_old_release"
[w543]: ../native/emerge_skia/src/tree/tests/motion/disjoint/box_handoff.rs#L76 "a_discarded_box_release_starts_neither_axis_or_paint"
[w545]: ../native/emerge_skia/src/tree/tests/motion/disjoint/box_handoff.rs#L168 "a_second_deferred_axis_must_fit_before_the_first_one_can_be_retargeted"
[w550]: ../native/emerge_skia/src/tree/tests/motion/disjoint/box_handoff.rs#L456 "sparse_style_edits_check_the_mounted_entrance_not_the_new_declaration"
[w551]: ../native/emerge_skia/src/tree/tests/motion/disjoint/box_handoff/fade.rs#L53 "height_or_both_axes_and_opacity_follow_independent_clocks_only_after_release_install"
[w552]: ../native/emerge_skia/src/tree/tests/motion/disjoint/box_handoff/fade.rs#L111 "an_unfunded_third_operand_cannot_replace_the_pending_pair"
[w555]: ../native/emerge_skia/src/tree/tests/motion/disjoint/opacity_handoff.rs#L73 "a_discarded_width_and_opacity_release_cannot_start_either_run"
[w557]: ../native/emerge_skia/src/tree/tests/motion/disjoint/opacity_handoff.rs#L165 "a_second_opacity_receipt_must_fit_before_an_entrance_retarget_is_accepted"
[w559]: ../native/emerge_skia/src/tree/tests/motion/enter.rs#L51 "mount_spec_survives_repatch_and_withdrawal_then_releases_to_the_latest_base"
[w560]: ../native/emerge_skia/src/tree/tests/motion/enter.rs#L97 "adding_enter_to_a_survivor_does_not_play_it_but_remounting_the_same_id_does"
[w561]: ../native/emerge_skia/src/tree/tests/motion/enter.rs#L131 "a_nearby_sidepane_starts_offscreen_and_returns_to_base_on_completion"
[w562]: ../native/emerge_skia/src/tree/tests/motion/enter.rs#L189 "unqualified_enter_specs_leave_the_run_and_the_detached_tree_alone"
[w567]: ../native/emerge_skia/src/tree/tests/motion/enter.rs#L372 "a_completed_entrance_installs_regular_frame_zero_before_starting_its_clock"
[w568]: ../native/emerge_skia/src/tree/tests/motion/enter.rs#L431 "a_pixel_entrance_reflows_both_axes_then_releases_to_latest_authored_geometry"
[w569]: ../native/emerge_skia/src/tree/tests/motion/enter.rs#L509 "a_pixel_successor_uses_its_own_displayed_zero_after_a_geometry_entrance"
[w571]: ../native/emerge_skia/src/tree/tests/motion/exit.rs#L102 "exit_is_checked_on_the_final_root_not_the_sparse_patch_target"
[w572]: ../native/emerge_skia/src/tree/tests/motion/exit.rs#L120 "both_ingresses_refuse_malformed_exit_without_disturbing_the_accepted_tree"
[w573]: ../native/emerge_skia/src/tree/tests/motion/exit.rs#L166 "a_cut_publication_parks_the_visual_in_its_slot_across_queued_reuse"
[w574]: ../native/emerge_skia/src/tree/tests/motion/exit.rs#L245 "interrupted_exit_fades_from_installed_alpha_and_releases_only_after_terminal_install"
[w576]: ../native/emerge_skia/src/tree/tests/motion/exit.rs#L344 "multiple_departing_panels_keep_their_order_before_same_or_different_slot_replacements"
[w577]: ../native/emerge_skia/src/tree/tests/motion/exit.rs#L415 "live_cut_keeps_the_card_but_a_claimed_text_moves_only_once"
[w579]: ../native/emerge_skia/src/tree/tests/motion/exit.rs#L505 "a_scale_change_rebases_installed_translation_not_an_unshown_edit"
[w581]: ../native/emerge_skia/src/tree/tests/motion/exit.rs#L597 "a_cut_replaces_a_paint_change_with_an_exit_from_its_installed_sample"
[w582]: ../native/emerge_skia/src/tree/tests/motion/exit.rs#L648 "one_shot_symbolic_regular_uses_only_row_zero_and_a_symbolic_enter_uses_neither_endpoint"
[w583]: ../native/emerge_skia/src/tree/tests/motion/exit.rs#L701 "a_two_axis_exit_reflows_from_the_installed_changing_card_not_the_discarded_endpoint"
[w584]: ../native/emerge_skia/src/tree/tests/motion/exit.rs#L798 "pixel_exit_reads_the_last_parent_offer_and_rebases_it_at_the_cut"
[w585]: ../native/emerge_skia/src/tree/tests/motion/exit.rs#L873 "a_paint_cut_holds_only_the_displayed_pixel_axes_of_the_interrupted_policy"
[w587]: ../native/emerge_skia/src/tree/tests/motion/exit/identity.rs#L11 "a_retired_branch_releases_its_wire_names_without_rekeying_its_storage"
[w588]: ../native/emerge_skia/src/tree/tests/motion/exit/identity.rs#L82 "a_private_occurrence_still_paints_in_its_slot_but_cannot_receive_input"
[w589]: ../native/emerge_skia/src/tree/tests/motion/exit/identity.rs#L146 "a_live_replacement_and_its_private_predecessor_can_paint_the_same_frame"
[w590]: ../native/emerge_skia/src/tree/tests/motion/exit/identity.rs#L206 "removing_an_exit_owner_does_not_privatize_a_child_claimed_by_the_patch"
[w591]: ../native/emerge_skia/src/tree/tests/motion/exit/identity.rs#L236 "privatizing_a_running_visual_preserves_its_sample_without_running_its_old_clock"
[w592]: ../native/emerge_skia/src/tree/tests/motion/exit/identity.rs#L260 "a_private_port_keeps_ink_but_not_its_wheel_target_or_recorded_listeners"
[w593]: ../native/emerge_skia/src/tree/tests/motion/exit/list_row.rs#L32 "a_departing_flat_row_keeps_its_labels_and_releases_the_next_rows_slot_on_display"
[w594]: ../native/emerge_skia/src/tree/tests/motion/exit/list_row.rs#L118 "a_sparse_editor_replacement_leaves_its_displayed_value_but_no_input_endpoint"
[w595]: ../native/emerge_skia/src/tree/tests/motion/exit/list_row.rs#L151 "a_cut_uses_the_installed_button_style_and_label_not_a_newer_unshown_frame"
[w598]: ../native/emerge_skia/src/tree/tests/motion/exit/list_row.rs#L317 "a_nearby_column_freezes_ordinary_and_nearby_ink_from_the_same_install"
[w600]: ../native/emerge_skia/src/tree/tests/motion/exit/list_row.rs#L431 "a_parent_cut_keeps_an_already_departing_child_at_its_installed_alpha"
[w601]: ../native/emerge_skia/src/tree/tests/motion/exit/list_row.rs#L478 "a_shrinking_row_moves_its_follower_without_restoring_child_routes"
[w602]: ../native/emerge_skia/src/tree/tests/motion/feedback.rs#L39 "a_foreign_fill_loop_forecasts_both_old_charges_once_per_opportunity"
[w603]: ../native/emerge_skia/src/tree/tests/motion/feedback.rs#L68 "missed_fill_wraps_do_not_replay_forecasts_or_delay_ordinary_release"
[w604]: ../native/emerge_skia/src/tree/tests/motion/feedback.rs#L133 "a_sparse_edit_reanchors_only_changed_intervals"
[w606]: ../native/emerge_skia/src/tree/tests/motion/feedback.rs#L302 "a_ready_replacement_and_a_ready_release_do_not_start_the_next_clock_or_goal"
[w608]: ../native/emerge_skia/src/tree/tests/motion/feedback.rs#L359 "mixed_deadlines_release_the_finite_leaf_against_the_frozen_loop_charge"
[w610]: ../native/emerge_skia/src/tree/tests/motion/feedback/several.rs#L4 "a_foreign_loop_borrows_a_whole_finite_group_without_resetting_early_finishers"
[w613]: ../native/emerge_skia/src/tree/tests/motion/labels.rs#L70 "text_only_growth_and_shrink_follow_natural_targets_in_the_row_and_at_root"
[w614]: ../native/emerge_skia/src/tree/tests/motion/labels.rs#L111 "a_label_retargets_from_installed_ink_with_the_incoming_timing"
[w615]: ../native/emerge_skia/src/tree/tests/motion/labels.rs#L191 "a_label_rebases_its_presented_logical_width_on_display_scale_changes"
[w616]: ../native/emerge_skia/src/tree/tests/motion/labels.rs#L216 "content_clock_survives_equal_destinations_and_stops_on_policy_withdrawal"
[w618]: ../native/emerge_skia/src/tree/tests/motion/labels.rs#L308 "a_refused_layout_cannot_retarget_an_installed_text_run"
[w620]: ../native/emerge_skia/src/tree/tests/motion/labels.rs#L385 "two_labels_follow_child_replacement_on_independent_clocks_in_one_row"
[w622]: ../native/emerge_skia/src/tree/tests/motion/labels/row.rs#L106 "a_sparse_text_edit_moves_the_horizontal_follower_from_installed_width"
[w624]: ../native/emerge_skia/src/tree/tests/motion/labels/row.rs#L260 "a_bound_image_retargets_width_and_ordinary_wrap_redistributes_each_line"
[w629]: ../native/emerge_skia/src/tree/tests/motion/literal_peer/foreign.rs#L207 "a_foreign_wrap_keeps_only_the_remaining_easing"
[w630]: ../native/emerge_skia/src/tree/tests/motion/literal_peer/foreign.rs#L262 "a_late_opportunity_skips_four_pixel_intervals_in_the_padded_pool"
[w631]: ../native/emerge_skia/src/tree/tests/motion/materials.rs#L37 "a_shadow_loop_matches_ordinary_edits_without_layout_or_moving_the_hit"
[w633]: ../native/emerge_skia/src/tree/tests/motion/materials.rs#L212 "scrolling_a_shadow_loop_keeps_the_scroll_and_shadow_on_the_same_frame"
[w634]: ../native/emerge_skia/src/tree/tests/motion/materials.rs#L256 "malformed_material_rows_cannot_replace_the_accepted_scene_or_clock"
[w637]: ../native/emerge_skia/src/tree/tests/motion/materials.rs#L424 "regular_solid_background_and_inherited_text_ink_match_ordinary_edits"
[w638]: ../native/emerge_skia/src/tree/tests/motion/materials.rs#L465 "signed_text_gaps_reflow_and_repaint_at_the_owning_scale"
[w639]: ../native/emerge_skia/src/tree/tests/motion/materials.rs#L529 "border_samples_keep_each_corner_side_and_child_inset_on_the_same_frame"
[w640]: ../native/emerge_skia/src/tree/tests/motion/materials.rs#L613 "background_border_and_inherited_font_gradients_match_each_plain_three_stop_frame"
[w642]: ../native/emerge_skia/src/tree/tests/motion/materials.rs#L768 "mixed_stop_encodings_keep_all_channels_angles_and_pinned_materials"
[w643]: ../native/emerge_skia/src/tree/tests/motion/materials.rs#L828 "a_solid_lifts_to_every_gradient_stop_without_losing_the_gradient_angle"
[w644]: ../native/emerge_skia/src/tree/tests/motion/materials.rs#L911 "each_shadow_lifts_its_own_stops_and_keeps_its_inset_until_the_endpoint"
[w650]: ../native/emerge_skia/src/tree/tests/motion/nested_demand.rs#L31 "unanimated_ancestors_exchange_sampled_child_demand_and_residual_offer"
[w651]: ../native/emerge_skia/src/tree/tests/motion/ordinary_endpoints.rs#L8 "a_definite_parent_keeps_even_siblings_at_the_sampled_edges_through_release"
[w652]: ../native/emerge_skia/src/tree/tests/motion/ordinary_endpoints.rs#L93 "implicit_column_reads_the_childs_actual_demand_not_its_pixel_or_fill_spelling_alone"
[w653]: ../native/emerge_skia/src/tree/tests/motion/ordinary_endpoints.rs#L157 "a_moving_float_or_wrapped_leaf_uses_the_same_breaks_as_a_plain_pixel_edit"
[w654]: ../native/emerge_skia/src/tree/tests/motion/ordinary_endpoints.rs#L236 "a_paint_sample_preserves_transformed_sibling_charges_in_an_inset_pool"
[w655]: ../native/emerge_skia/src/tree/tests/motion/ordinary_endpoints.rs#L292 "end_aligned_content_and_front_attachment_follow_the_sampled_box"
[w656]: ../native/emerge_skia/src/tree/tests/motion/paint_peer.rs#L3 "a_paint_only_peer_uses_ordinary_residual_space_beyond_a_finite_deadline"
[w658]: ../native/emerge_skia/src/tree/tests/motion/pixels.rs#L42 "pixel_dimensions_charge_the_row_or_column_like_an_ordinary_edit"
[w659]: ../native/emerge_skia/src/tree/tests/motion/pixels.rs#L103 "pixel_fields_interleave_with_transform_fields_and_keep_the_clock_on_reorder"
[w660]: ../native/emerge_skia/src/tree/tests/motion/pixels.rs#L189 "a_growing_child_reflows_a_wrapped_row_and_an_overflowing_axis_keeps_its_installed_range"
[w661]: ../native/emerge_skia/src/tree/tests/motion/pixels.rs#L247 "malformed_or_unfunded_pixel_rows_never_replace_the_accepted_run"
[w663]: ../native/emerge_skia/src/tree/tests/motion/pixels.rs#L314 "row_padding_and_gaps_reflow_like_plain_edits_including_border_insets"
[w664]: ../native/emerge_skia/src/tree/tests/motion/pixels.rs#L386 "a_directly_animated_port_preserves_pixel_offset_until_the_edge_clamps_it"
[w665]: ../native/emerge_skia/src/tree/tests/motion/pixels.rs#L478 "layout_scale_reads_same_frame_pixel_width_and_turn_before_sibling_allocation"
[w668]: ../native/emerge_skia/src/tree/tests/motion/pixels.rs#L710 "fixed_container_transforms_preserve_ordinary_boxes_ink_and_inverse_picks"
[w670]: ../native/emerge_skia/src/tree/tests/motion/repeats.rs#L6 "a_finite_repeat_resets_one_pixel_charge_while_the_other_child_continues"
[w671]: ../native/emerge_skia/src/tree/tests/motion/repeats.rs#L107 "finite_sibling_cycles_can_miss_different_wraps_without_restarting_each_other"
[w673]: ../native/emerge_skia/src/tree/tests/motion/repeats/fill.rs#L127 "repeating_fill_peers_share_coincident_starts_but_freeze_distinct_intervals_before_solving"
[w675]: ../native/emerge_skia/src/tree/tests/motion/repeats/fill.rs#L233 "replacing_a_pixel_run_with_a_fill_repeat_waits_for_its_own_installed_zero"
[w676]: ../native/emerge_skia/src/tree/tests/motion/repeats/fill.rs#L277 "a_fill_restart_preserves_a_passive_cap_and_the_remaining_cubic_intervals"
[w681]: ../native/emerge_skia/src/tree/tests/motion/sampled_layout.rs#L212 "a_scrolled_box_and_its_front_attachment_match_ordinary_scale_edits"
[w685]: ../native/emerge_skia/src/tree/tests/motion/sampled_layout.rs#L427 "nested_curve_samples_are_independent_effective_lengths"
[w693]: ../native/emerge_skia/src/tree/tests/motion/sampled_layout.rs#L830 "a_sparse_first_reader_inherits_the_current_sample_without_ticking_an_empty_branch"
[w694]: ../native/emerge_skia/src/tree/tests/motion/sidebar.rs#L76 "pixel_change_interrupts_from_displayed_width_not_a_dropped_candidate"
[w695]: ../native/emerge_skia/src/tree/tests/motion/sidebar.rs#L118 "unsupported_change_or_unqualified_source_never_replaces_the_accepted_width"
[w696]: ../native/emerge_skia/src/tree/tests/motion/sidebar.rs#L189 "five_width_scenes_are_independent_and_a_remount_cannot_consume_an_old_receipt"
[w698]: ../native/emerge_skia/src/tree/tests/motion/sidebar.rs#L266 "width_change_preserves_fractional_peer_allocation_and_withdrawal_is_immediate"
[w699]: ../native/emerge_skia/src/tree/tests/motion/sidebar.rs#L320 "a_shared_width_policy_keeps_separate_presentations_across_workspace_growth"
[w701]: ../native/emerge_skia/src/tree/tests/motion/sidebar.rs#L421 "pixel_and_weighted_fill_use_the_joint_row_allocation_not_a_tween_of_weights"
[w702]: ../native/emerge_skia/src/tree/tests/motion/sidebar.rs#L480 "two_fill_goals_hold_the_earlier_allocation_without_sharing_a_clock"
[w703]: ../native/emerge_skia/src/tree/tests/motion/sidebar.rs#L555 "changing_two_pixel_axes_keeps_field_clocks_and_installed_sources_independent"
[w705]: ../native/emerge_skia/src/tree/tests/motion/sidebar.rs#L734 "regular_pixel_and_weighted_row_keys_interpolate_allocations_not_weights"
[w708]: ../native/emerge_skia/src/tree/tests/motion/sidebar.rs#L920 "natural_length_keys_read_changed_child_demand_not_the_last_allocated_sample"
[w709]: ../native/emerge_skia/src/tree/tests/motion/sidebar.rs#L1011 "mixed_length_table_jumps_to_each_segment_and_clamps_the_last_cycle"
[w710]: ../native/emerge_skia/src/tree/tests/motion/sidebar.rs#L1065 "static_piecewise_peers_bound_the_endpoint_and_resplit_each_sample"
[w711]: ../native/emerge_skia/src/tree/tests/motion/sidebar.rs#L1177 "finite_regular_siblings_hold_the_joint_goal_while_passive_fill_keeps_its_reservation"
[w714]: ../native/emerge_skia/src/tree/tests/motion/sidebar.rs#L1502 "a_nested_terminal_fill_uses_the_new_400px_constraint_not_its_old_200px_box"
[w716]: ../native/emerge_skia/src/tree/tests/motion/sidebar.rs#L1651 "detached_disjoint_policy_validates_both_orders_without_a_change_clock"
[w717]: ../native/emerge_skia/src/tree/tests/motion/sidebar/fill_enter.rs#L3 "a_fill_entrance_shares_the_row_until_releasing_to_the_latest_plain_width"
[w718]: ../native/emerge_skia/src/tree/tests/motion/sidebar/fill_enter.rs#L84 "a_sparse_row_reoffer_keeps_the_entrance_charge_then_follows_the_remaining_curve"
[w719]: ../native/emerge_skia/src/tree/tests/motion/sidebar/fill_enter.rs#L168 "a_rebound_plain_width_cannot_use_an_old_fill_boundary_receipt"
[w721]: ../native/emerge_skia/src/tree/tests/motion/sidebar/fill_enter/handoff.rs#L20 "a_fill_endpoint_hands_its_installed_allocation_to_only_the_latest_width"
[w723]: ../native/emerge_skia/src/tree/tests/motion/sidebar/fill_enter/handoff.rs#L140 "withdrawing_a_fill_successor_retires_its_ready_width_and_clock"
[w725]: ../native/emerge_skia/src/tree/tests/motion/sidebar/handoff.rs#L21 "a_pixel_enter_hands_only_the_latest_width_to_its_installed_release"
[w726]: ../native/emerge_skia/src/tree/tests/motion/sidebar/handoff.rs#L60 "a_first_width_change_distinguishes_a_discarded_plain_release_from_a_displayed_one"
[w727]: ../native/emerge_skia/src/tree/tests/motion/sidebar/handoff.rs#L96 "a_changed_unobserved_plain_width_is_not_a_proven_first_change_source"
[w728]: ../native/emerge_skia/src/tree/tests/motion/sidebar/handoff.rs#L119 "withdrawing_a_pending_change_retires_its_unshown_release"
[w730]: ../native/emerge_skia/src/tree/tests/motion/transforms.rs#L37 "one_sample_composes_all_fields_like_one_direct_edit_even_when_rows_are_reordered"
[w731]: ../native/emerge_skia/src/tree/tests/motion/transforms.rs#L161 "loop_move_and_finite_alpha_follow_reference_phase_without_affecting_the_next_sibling"
[w734]: ../native/emerge_skia/src/tree/tests/motion/transforms.rs#L323 "a_child_starting_outside_the_scroll_clip_moves_into_its_pixels_and_hit_window"
[w737]: ../native/emerge_skia/src/tree/tests/motion/transforms.rs#L442 "a_rounded_alpha_plateau_does_not_dirty_layout_or_acknowledge_the_end_early"
[w738]: ../native/emerge_skia/src/tree/tests/motion/transforms.rs#L475 "a_stationary_point_beyond_the_host_stays_highlighted_until_the_target_wraps"
[w741]: ../native/emerge_skia/src/tree/tests/motion/viewport.rs#L79 "a_later_pixel_root_segment_preserves_the_child_curve_at_each_rate_and_scale"
[w744]: ../native/emerge_skia/src/tree/tests/motion/viewport.rs#L339 "independent_cross_axis_loops_do_not_restart_a_finite_child"
[w745]: ../native/emerge_skia/src/tree/tests/motion/viewport.rs#L436 "a_viewport_resize_at_the_deadline_releases_to_the_new_ordinary_split"
[w747]: ../native/emerge_skia/src/tree/tests/motion/viewport/distribution.rs#L34 "a_content_endpoint_blends_the_allowance_for_each_passive_fill_not_just_the_root_extent"
[w748]: ../native/emerge_skia/src/tree/tests/motion/viewport/distribution.rs#L152 "equal_parent_boxes_can_offer_different_shares_to_their_children"
[w749]: ../native/emerge_skia/src/tree/tests/motion/viewport/distribution.rs#L201 "the_installed_content_source_need_not_be_the_last_ready_measurement"
[w750]: ../native/emerge_skia/src/tree/tests/motion/viewport/distribution.rs#L241 "replaying_either_or_both_fill_cells_keeps_their_once_blended_offer"
[w751]: ../native/emerge_skia/src/tree/tests/motion/viewport/natural.rs#L38 "a_content_parent_uses_the_childs_first_pixel_key_not_its_loop_phase"
[w752]: ../native/emerge_skia/src/tree/tests/motion/viewport/upward.rs#L132 "the_parent_offer_is_authoritative_at_every_sampling_rate_and_after_missed_wraps"
[w753]: ../native/emerge_skia/src/tree/tests/motion/viewport/upward.rs#L173 "parent_and_child_ease_their_own_allocations"
[w757]: ../native/emerge_skia/src/tree/tests/motion/withdraw.rs#L5 "withdrawing_a_held_weight_releases_470_to_the_passive_peer"
[w761]: ../native/emerge_skia/src/tree/tests/motion/wrapped.rs#L224 "a_sparse_charge_can_split_the_goal_line_without_restarting_either_run"
[w762]: ../native/emerge_skia/src/tree/tests/motion/wrapped.rs#L265 "a_wrap_reoffer_preserves_the_remaining_easing_through_a_display_rebase"
[w767]: ../native/emerge_skia/src/tree/tests/motion/wrapped/shares.rs#L74 "a_loop_reoffers_its_remaining_easing_and_skips_whole_wraps"
[w769]: ../native/emerge_skia/src/tree/tests/motion/wrapped/shares.rs#L184 "mixed_forecasts_split_and_rejoin_only_on_the_destination_line"
[w770]: ../native/emerge_skia/src/tree/tests/motion/wrapped/shares.rs#L290 "frozen_foreign_charges_change_both_goal_breaks_without_an_edit"
[w771]: ../native/emerge_skia/src/tree/tests/nearby.rs#L44 "six_anchor_sites_offer_only_their_active_axes_and_never_charge_the_host"
[w772]: ../native/emerge_skia/src/tree/tests/nearby.rs#L123 "roles_reorders_and_cancelled_edits_are_compared_at_settle"
[w774]: ../native/emerge_skia/src/tree/tests/nearby.rs#L213 "rotated_escape_leaves_an_ordinary_clip_but_not_an_opted_in_clip"
[w778]: ../native/emerge_skia/src/tree/tests/nearby/admission.rs#L107 "settled_anchors_follow_attrs_only_edits_and_closed_branch_moves"
[w780]: ../native/emerge_skia/src/tree/tests/nearby/inline.rs#L5 "floats_and_spans_submit_their_menus_in_declaration_order_once"
[w781]: ../native/emerge_skia/src/tree/tests/nearby/inline.rs#L35 "continuation_backdrops_then_local_behind_then_ink_and_nested_escape"
[w782]: ../native/emerge_skia/src/tree/tests/nearby/inline.rs#L96 "an_empty_phrase_does_not_lose_or_reuse_its_anchor"
[w783]: ../native/emerge_skia/src/tree/tests/nearby/ordering.rs#L25 "native_bands_match_an_independent_address_sort_including_escapes_out_of_behinds"
[w784]: ../native/emerge_skia/src/tree/tests/nearby/ordering.rs#L89 "same_host_definition_order_wins_not_the_slot_number"
[w785]: ../native/emerge_skia/src/tree/tests/nearby/ordering.rs#L115 "interleaving_behinds_with_escapes_changes_the_wire_but_neither_output"
[w787]: ../native/emerge_skia/src/tree/tests/nearby/schedule.rs#L16 "every_host_layer_finishes_place_before_any_layout_of_its_mounts"
[w788]: ../native/emerge_skia/src/tree/tests/nearby/schedule.rs#L68 "a_closed_subtree_can_change_rank_without_changing_any_ownership_depth"
[w789]: ../native/emerge_skia/src/tree/tests/nearby/schedule.rs#L103 "mounts_follow_packed_and_aspect_width_including_on_unnamed_host_edits"
[w791]: ../native/emerge_skia/src/tree/tests/nearby/schedule.rs#L243 "turned_side_uses_the_height_charged_by_flow_or_allocated_in_place"
[w792]: ../native/emerge_skia/src/tree/tests/nearby/schedule.rs#L317 "document_height_and_multiline_span_supply_distinct_final_anchors"
[w793]: ../native/emerge_skia/src/tree/tests/nearby/scopes.rs#L11 "an_offscreen_anchor_exports_past_ordinary_clips_but_images_and_outer_shadows_obey_its_guard"
[w794]: ../native/emerge_skia/src/tree/tests/nearby/scopes.rs#L80 "behind_is_above_the_leaf_background_but_below_actual_glyphs_and_image_samples"
[w799]: ../native/emerge_skia/src/tree/tests/prose.rs#L30 "inline_paint_does_not_rewrap_and_equal_metrics_do_not_hide_new_words"
[w801]: ../native/emerge_skia/src/tree/tests/prose.rs#L91 "display_scale_changes_rebuild_installed_lines_and_preserve_listener_local_coordinates"
[w804]: ../native/emerge_skia/src/tree/tests/prose.rs#L161 "long_word_ranges_and_reparented_spans_survive_without_changing_child_order"
[w805]: ../native/emerge_skia/src/tree/tests/publication.rs#L4 "two_unconsumed_revisions_share_untouched_orders_and_layout_uses_the_final_one"
[w808]: ../native/emerge_skia/src/tree/tests/publication.rs#L119 "temporary_media_overlap_releases_credit_only_after_the_old_publication_retires"
[w809]: ../native/emerge_skia/src/tree/tests/publication.rs#L146 "workspace_credit_follows_the_last_sealed_reader_not_just_the_old_tree"
[w812]: ../native/emerge_skia/src/tree/tests/publication.rs#L261 "a_file_backdrop_rebinds_on_its_host_without_reviving_a_superseded_ticket"
[w818]: ../native/emerge_skia/src/tree/tests/publication.rs#L566 "a_surviving_editor_moves_with_its_unacknowledged_text_but_a_remount_has_no_receipts"
[w819]: ../native/emerge_skia/src/tree/tests/publication.rs#L623 "geometry_painter_replays_registered_outlines_from_the_sealed_frame"
[w822]: ../native/emerge_skia/src/tree/tests/publication.rs#L795 "exhaustive_glyph_banks_keep_their_grant_and_pixels_until_the_last_reader"
[w823]: ../native/emerge_skia/src/tree/tests/row.rs#L34 "row_offers_offsets_and_paint_invalidate_only_their_readers"
[w824]: ../native/emerge_skia/src/tree/tests/row.rs#L93 "content_row_does_not_share_viewport_width_and_nested_auto_column_reads_its_own_offer"
[w825]: ../native/emerge_skia/src/tree/tests/row.rs#L129 "equal_glyph_advances_repaint_without_redistributing_row_offers_or_hits"
[w826]: ../native/emerge_skia/src/tree/tests/row.rs#L162 "narrowing_a_row_clips_the_existing_glyph_run_without_measuring_it_again"
[w832]: ../native/emerge_skia/src/tree/tests/row_even.rs#L199 "fixed_gaps_still_contribute_to_the_natural_width_before_any_slot_is_assigned"
[w833]: ../native/emerge_skia/src/tree/tests/row_even.rs#L218 "an_unchanged_middle_child_moves_when_a_sibling_packs_a_second_column"
[w834]: ../native/emerge_skia/src/tree/tests/row_height.rs#L25 "policy_only_edits_reach_the_row_height_offer_not_intrinsic_measure_or_width_sharing"
[w835]: ../native/emerge_skia/src/tree/tests/row_height.rs#L67 "a_closed_move_switches_between_pre_and_post_wrap_at_identical_width_and_scale"
[w837]: ../native/emerge_skia/src/tree/tests/row_height.rs#L230 "nested_columns_report_demand_up_and_subdivide_only_the_placed_height_down"
[w838]: ../native/emerge_skia/src/tree/tests/scale.rs#L14 "root_and_nested_thresholds_match_main_and_a_net_zero_batch_runs_no_layout"
[w839]: ../native/emerge_skia/src/tree/tests/scale.rs#L42 "closed_moved_branch_and_promotion_take_the_accepted_not_last_drawn_font_inputs"
[w847]: ../native/emerge_skia/src/tree/tests/scale.rs#L297 "fractional_threshold_scales_a_length_before_narrowing_and_uses_the_actual_line_height"
[w848]: ../native/emerge_skia/src/tree/tests/scale.rs#L316 "a_surviving_styled_font_uses_its_declaring_scale_after_move_and_display_rebase"
[w849]: ../native/emerge_skia/src/tree/tests/scrolling.rs#L45 "ordinary_extents_include_padding_not_mounts_and_input_never_reopens_layout"
[w851]: ../native/emerge_skia/src/tree/tests/scrolling.rs#L140 "scrollable_column_zones_start_at_the_end_of_the_leading_group"
[w853]: ../native/emerge_skia/src/tree/tests/scrolling.rs#L266 "echo_deadlines_app_replacements_and_stale_receipts_are_axis_local"
[w854]: ../native/emerge_skia/src/tree/tests/scrolling.rs#L327 "legacy_pixels_are_subordinate_to_proposals_and_first_final_edits_do_not_rearm"
[w855]: ../native/emerge_skia/src/tree/tests/scrolling.rs#L367 "malformed_positions_refuse_both_ingresses_and_growth_keeps_live_progress"
[w856]: ../native/emerge_skia/src/tree/tests/scrolling.rs#L440 "fitting_ports_install_no_scroll_hits_even_with_rubber_banding"
[w863]: ../native/emerge_skia/src/tree/tests/scrolling/framed.rs#L48 "responsive_header_and_variable_rows_match_exhaustive_with_old_readers"
[w883]: ../native/emerge_skia/src/tree/tests/scrolling/navigation.rs#L3 "position_receipts_share_focus_order_without_packing_offscreen_stops"
[w887]: ../native/emerge_skia/src/tree/tests/scrolling/recordings.rs#L51 "translation_seals_only_bindings_and_pinned_frames_keep_their_pixels_and_hits"
[w888]: ../native/emerge_skia/src/tree/tests/scrolling/recordings.rs#L119 "nested_windows_and_escape_bands_share_their_translation_boundaries"
[w890]: ../native/emerge_skia/src/tree/tests/scrolling/recordings.rs#L355 "overlapping_local_ink_blends_inside_the_stationary_rounded_clip"
[w894]: ../native/emerge_skia/src/tree/tests/scrolling/recordings.rs#L670 "hidden_replacement_and_hit_only_edit_replace_only_the_affected_program"
[w895]: ../native/emerge_skia/src/tree/tests/scrolling/scopes.rs#L19 "a_sampled_shadowed_wrapper_does_not_repaint_or_steal_the_fixed_header"
[w896]: ../native/emerge_skia/src/tree/tests/scrolling/scopes.rs#L94 "an_offscreen_anchor_hides_its_menu_but_ordinary_shadow_reach_is_unchanged"
[w897]: ../native/emerge_skia/src/tree/tests/scrolling/visibility.rs#L78 "warm_scroll_projects_only_the_saved_run_for_both_streams"
[w898]: ../native/emerge_skia/src/tree/tests/scrolling/visibility.rs#L195 "hidden_edits_changed_reach_reorder_and_undo_match_exhaustive_projection"
[w910]: ../native/emerge_skia/src/tree/tests/scrolling/visibility/content.rs#L152 "fitted_samples_share_a_worker_target_across_shell_and_rotated_local_calls"
[w913]: ../native/emerge_skia/src/tree/tests/scrolling/visibility/content.rs#L366 "paragraph_ports_select_settled_word_owners_including_floats_and_empty_exporters"
[w925]: ../native/emerge_skia/src/tree/tests/size.rs#L308 "source_arrival_replaces_a_width_proof_without_touching_a_clean_row"
[w933]: ../native/emerge_skia/src/tree/tests/slider.rs#L26 "rail_width_is_an_offer_not_an_intrinsic_and_real_viewport_changes_recompute_it"
[w937]: ../native/emerge_skia/src/tree/tests/slider.rs#L166 "imposed_rail_travel_wins_over_the_current_width_sample_after_a_resize"
[w938]: ../native/emerge_skia/src/tree/tests/svg_pictures.rs#L17 "refused_definition_does_not_replace_a_live_source_or_an_outstanding_ticket"
[w941]: ../native/emerge_skia/src/tree/tests/svg_pictures.rs#L156 "changing_background_tile_extent_or_axis_reuses_the_leaf_picture"
[w943]: ../native/emerge_skia/src/tree/tests/text_align.rs#L30 "inherited_text_alignment_consumes_the_offer_not_a_new_glyph_run"
[w945]: ../native/emerge_skia/src/tree/tests/text_align.rs#L105 "font_context_stops_at_an_override_and_a_cancelled_edit_schedules_no_text_work"
[w950]: ../native/emerge_skia/src/tree/tests/text_align.rs#L232 "multiline_reflows_at_viewport_width_and_same_length_edits_match_cold_frames"
[w951]: ../native/emerge_skia/src/tree/tests/text_align.rs#L271 "five_revealed_carets_pick_their_own_installed_row_without_reshaping"
[w953]: ../native/emerge_skia/src/tree/tests/topology.rs#L78 "detached_cache_reuses_glyphs_not_attachment_or_inherited_inputs"
[w955]: ../native/emerge_skia/src/tree/tests/topology.rs#L194 "mixed_batches_resolve_intermediate_ids_and_reject_atomically"
[w957]: ../native/emerge_skia/src/tree/tests/transforms.rs#L36 "only_layout_turns_reserve_the_aabb_and_only_successful_submit_advances_hits"
[w958]: ../native/emerge_skia/src/tree/tests/transforms.rs#L76 "root_offers_swap_on_quarter_turns_and_descendants_keep_the_local_box_on_resize"
[w959]: ../native/emerge_skia/src/tree/tests/transforms.rs#L109 "a_turned_subtree_respects_stationary_and_moving_clips_even_when_its_owner_has_no_ink"
[w979]: ../native/emerge_skia/src/tree/tests/transforms/inline.rs#L300 "equal_bounds_do_not_hide_a_half_turn_or_install_it_early"
[w982]: ../native/emerge_skia/src/tree/tests/viewport.rs#L144 "resizing_only_the_viewport_has_the_same_postwrap_fit_as_an_el_offer"
[w986]: ../native/emerge_skia/src/tree/tests/weighted.rs#L50 "weight_only_edits_invalidate_the_parent_split_not_intrinsic_boxes"
[w987]: ../native/emerge_skia/src/tree/tests/weighted.rs#L96 "weights_keep_device_edge_rounding_and_extreme_finite_ratios_stay_finite"
[w988]: ../native/emerge_skia/src/tree/tests/weighted.rs#L131 "nested_weighted_columns_charge_the_reflowed_nonfill_sibling_once"
[w1002]: ../native/emerge_skia/src/tree/tests/wrapped_width.rs#L18 "measures_padding_and_gaps_choose_line_membership_before_shares"
[w1011]: ../native/emerge_skia/src/tree/tests/zones.rs#L30 "end_zone_is_anchored_as_a_group_in_declaration_order"
[w1012]: ../native/emerge_skia/src/tree/tests/zones.rs#L66 "centers_share_the_remaining_interval_and_clamp_at_the_end_of_start"
[w1013]: ../native/emerge_skia/src/tree/tests/zones.rs#L95 "a_content_column_anchors_its_end_after_width_reflow_and_successful_submission"
[w1017]: ../native/emerge_skia/src/tree/tests/zones.rs#L212 "centers_use_each_wrapped_groups_own_ends_and_cross_extent"
[w1018]: ../native/emerge_skia/src/tree/tests/zones.rs#L276 "centered_siblings_use_the_settled_weighted_shares_in_either_direction"
[w1021]: ../native/emerge_skia/src/tree/tests/zones.rs#L371 "end_group_overlap_keeps_the_later_declared_paint_and_listener"
[we27]: ../test/emerge/animation_change_test.exs#L191 "min/max stay static and are rejected as animation endpoints or change sources"
[we32]: ../test/emerge/attr_codec_test.exs#L9 "encode/decode round trip for supported attrs"
[we34]: ../test/emerge/attr_codec_test.exs#L66 "encode/decode transform attrs"
[we35]: ../test/emerge/attr_codec_test.exs#L73 "encode/decode layout-aware transform attrs"
[we37]: ../test/emerge/attr_codec_test.exs#L91 "width and height keep every ordered min/max pair and both content spellings"
[we38]: ../test/emerge/attr_codec_test.exs#L101 "encode/decode spacing attributes"
[we40]: ../test/emerge/attr_codec_test.exs#L115 "encode/decode on_click presence"
[we42]: ../test/emerge/attr_codec_test.exs#L129 "encode/decode swipe event presence"
[we43]: ../test/emerge/attr_codec_test.exs#L147 "encode/decode mouse event presence"
[we44]: ../test/emerge/attr_codec_test.exs#L167 "encode/decode on_change presence"
[we45]: ../test/emerge/attr_codec_test.exs#L174 "encode/decode focus event presence"
[we47]: ../test/emerge/attr_codec_test.exs#L217 "encode/decode virtual key descriptor"
[we48]: ../test/emerge/attr_codec_test.exs#L234 "encode/decode mouse_over decorative attrs"
[we49]: ../test/emerge/attr_codec_test.exs#L265 "encode/decode focused and mouse_down decorative attrs"
[we50]: ../test/emerge/attr_codec_test.exs#L303 "encode/decode animate attr"
[we51]: ../test/emerge/attr_codec_test.exs#L335 "encode/decode animate_enter attr"
[we53]: ../test/emerge/attr_codec_test.exs#L400 "encode/decode animate_exit attr"
[we54]: ../test/emerge/attr_codec_test.exs#L426 "encode/decode Emerge.UI.Color helper tuples"
[we56]: ../test/emerge/attr_codec_test.exs#L452 "animate_exit encoding rejects non-once repeats"
[we57]: ../test/emerge/attr_codec_test.exs#L465 "animate encoding rejects tuple repeat counts"
[we58]: ../test/emerge/attr_codec_test.exs#L480 "encode/decode direct state style maps normalize single box shadows"
[we60]: ../test/emerge/attr_codec_test.exs#L500 "encode/decode per-edge border_width"
[we61]: ../test/emerge/attr_codec_test.exs#L511 "encode/decode border_style dashed"
[we62]: ../test/emerge/attr_codec_test.exs#L518 "encode/decode border_style dotted"
[we63]: ../test/emerge/attr_codec_test.exs#L525 "encode/decode border_style solid"
[we66]: ../test/emerge/attr_codec_test.exs#L557 "encode/decode multiple box_shadows preserves order"
[we67]: ../test/emerge/attr_codec_test.exs#L570 "mouse_over rejects non-decorative attrs"
[we69]: ../test/emerge/attr_codec_test.exs#L582 "focused rejects nested mouse_over"
[we70]: ../test/emerge/attr_codec_test.exs#L588 "encode/decode image attrs"
[we71]: ../test/emerge/attr_codec_test.exs#L595 "encode/decode focus_on_mount"
[we75]: ../test/emerge/attr_codec_test.exs#L624 "encode/decode image source variants"
[we76]: ../test/emerge/attr_codec_test.exs#L633 "image source variant 0 is neither written nor read, including in backgrounds"
[we90]: ../test/emerge/color_test.exs#L25 "color_rgb/3 returns rgb tuples"
[we91]: ../test/emerge/color_test.exs#L29 "color_rgba/4 always returns rgba tuples"
[we247]: ../test/emerge/stable_identity_test.exs#L125 "reusing a key with another kind retires the old occurrence and its route"
[we256]: ../test/emerge/stable_identity_test.exs#L306 "sparse declarations replay against the preceding state, including Nearby and new owners"
[we257]: ../test/emerge/stable_identity_test.exs#L326 "simultaneous edits, moves and deletions replay on edit and undo"
[we362]: ../test/emerge/viewport_lifecycle_test.exs#L67 "killed callback releases renderer and endpoint even when the handle is retained"
[we367]: ../test/emerge/viewport_lifecycle_test.exs#L135 "concurrent low-level stops observe the same cleanup completion"
[we407]: ../test/emerge_skia/bounded_content_test.exs#L60 "#{axis}: a bounded content box charges its own extent and input follows the submitted split"
[we408]: ../test/emerge_skia/bounded_content_test.exs#L97 "a cap applies to the wrapped height before the Column gives B the remainder"
[we409]: ../test/emerge_skia/bounded_fill_test.exs#L59 "#{axis}: B receives all space A cannot use, with clicks following the submitted split"
[we411]: ../test/emerge_skia/bounded_fill_test.exs#L153 "#{axis}: fill respects a floor, and an infeasible minimum still clips at the host"
[we413]: ../test/emerge_skia/bounded_fill_test.exs#L213 "scaled caps keep fractional hit edges and use the child's coordinate system"
[we454]: ../test/emerge_skia/column_height_fill_test.exs#L35 "the submitted split owns the pixels, gap and click, even across a keyed swap"
[we455]: ../test/emerge_skia/column_height_fill_test.exs#L78 "a non-fill wrapping sibling changes the fill panel's start and height in both directions"
[we492]: ../test/emerge_skia/drm_power_config_test.exs#L111 "automatic API selection remains guarded for every presentation choice"
[we493]: ../test/emerge_skia/drm_raster_hardware_test.exs#L6 "CPU scanout updates, captures RGBA, and releases a single output for reuse"
[we494]: ../test/emerge_skia/drm_renderer_admission_test.exs#L6 "DRM renderer admission is distinct from opening the KMS output"
[we501]: ../test/emerge_skia/el_child_alignment_test.exs#L13 "the direct child's right and center override is installed with its pixels and local click"
[we502]: ../test/emerge_skia/el_child_alignment_test.exs#L67 "signed overflow outside the El remains painted and clickable"
[we510]: ../test/emerge_skia/el_child_fill_test.exs#L172 "content floors overflow the El but not an enclosing Column's paint and hit clip"
[we511]: ../test/emerge_skia/el_child_fill_test.exs#L195 "a one-pixel width edit updates both the wrapper and the wrapped child's own paint and listener"
[we512]: ../test/emerge_skia/enter_translation_test.exs#L25 "#{policy} installs the entering pose and releases to ordinary painted and hit geometry"
[we513]: ../test/emerge_skia/first_frame_fonts_test.exs#L13 "font assets do not present a blank frame before the first tree upload"
[we514]: ../test/emerge_skia/first_frame_fonts_test.exs#L39 "different renderers can register different bytes under the same name"
[we515]: ../test/emerge_skia/first_frame_fonts_test.exs#L71 "late registration and replacement repaint the idle frame without rebasing the application"
[we517]: ../test/emerge_skia/first_frame_fonts_test.exs#L110 "late exact registrations distinguish all nine requested weights without synthesizing italic"
[we518]: ../test/emerge_skia/first_frame_fonts_test.exs#L148 "late font registration animates the width of an idle content label"
[we520]: ../test/emerge_skia/focused_keys_test.exs#L57 "only the focused owner receives a key; repeat, release modifiers and bare button activation"
[we521]: ../test/emerge_skia/focused_keys_test.exs#L126 "matching down suppresses its own text or command, not the next unrelated commit"
[we522]: ../test/emerge_skia/focused_keys_test.exs#L171 "an exact slot and a subset slot are tried in declaration order; release can track two keys"
[we524]: ../test/emerge_skia/focused_keys_test.exs#L232 "repeats with different modifiers complete distinct armed slots in down order"
[we526]: ../test/emerge_skia/focused_keys_test.exs#L292 "blur clears held completions and commit suppression without requiring a new declaration"
[we527]: ../test/emerge_skia/font_spacing_test.exs#L76 "custom spaced #{kind} drag selects a scalar range"
[we530]: ../test/emerge_skia/font_spacing_test.exs#L137 "both policies move glyphs by inherited gaps on a sparse edit and on hover"
[we533]: ../test/emerge_skia/frame_rate_test.exs#L47 "native look-ahead preserves the first and final enter poses and becomes idle"
[we534]: ../test/emerge_skia/frame_rate_test.exs#L96 "an occupied upload leaves the displayed frame and accepted state usable"
[we537]: ../test/emerge_skia/gradient_test.exs#L21 "native rendering includes interior stops, alpha, duplicates, and large angles"
[we539]: ../test/emerge_skia/gradient_test.exs#L50 "native roundtrip and retained attr patches preserve all gradient stops"
[we540]: ../test/emerge_skia/gradient_test.exs#L69 "headless retained patches repaint middle-stop changes and solid switches"
[we543]: ../test/emerge_skia/gradient_test.exs#L183 "font border shadow and SVG gradient attrs survive native roundtrip and patches"
[we544]: ../test/emerge_skia/gradient_test.exs#L224 "retained inherited paragraph colors and SVG tints match fresh rendering after patches"
[we545]: ../test/emerge_skia/gradient_test.exs#L286 "SVG gradient alpha survives direct Gray8 and packed grayscale output"
[we548]: ../test/emerge_skia/headless_grayscale_test.exs#L127 "dither the image through the O counter, never the glyph's ink or AA edges"
[we549]: ../test/emerge_skia/headless_grayscale_test.exs#L156 "opaque fill, inherited opacity and vector coverage select different pixels"
[we551]: ../test/emerge_skia/headless_grayscale_test.exs#L227 "packed capture stays pinned across rejection and replacement"
[we557]: ../test/emerge_skia/image_backgrounds_test.exs#L114 "a file paints at the same layer as a solid fill between outer and inset shadows"
[we560]: ../test/emerge_skia/image_backgrounds_test.exs#L204 "tile modes repeat only their declared axes and leave no internal seams at fractional display scale"
[we574]: ../test/emerge_skia/inherited_scroll_test.exs#L123 "changing a grabbed thumb from always to timed keeps the grip and does not jump"
[we580]: ../test/emerge_skia/interaction_styles_test.exs#L10 "hover, keyboard focus and pressed combine per property without synthesizing events"
[we581]: ../test/emerge_skia/interaction_styles_test.exs#L49 "a listener-free state changes pixels and never becomes a tab stop"
[we582]: ../test/emerge_skia/interaction_styles_test.exs#L88 "nested paint, inherited font strikes and border insets match a static declaration"
[we585]: ../test/emerge_skia/interaction_styles_test.exs#L175 "SVG tint, rotation and opacity match static paint"
[we587]: ../test/emerge_skia/interaction_styles_test.exs#L220 "a style that displaces its own hover target settles without another motion"
[we588]: ../test/emerge_skia/interaction_styles_test.exs#L243 "replacing style declarations alone does not cancel an ordinary button press"
[we589]: ../test/emerge_skia/interaction_styles_test.exs#L264 "a style-only overlap does not take a button's capture or mouse callback"
[we590]: ../test/emerge_skia/layout_card_test.exs#L35 "#{policy} moves the label card and wraps its clickable follower"
[we591]: ../test/emerge_skia/layout_card_test.exs#L61 "#{policy} scales a two-child Column in a Row and installs both local picks"
[we593]: ../test/emerge_skia/layout_card_test.exs#L134 "an inherited device spacing and a locally shadowed spacing both retain the policy"
[we599]: ../test/emerge_skia/layout_scale_test.exs#L24 "scaling default-size text delivers the same glyphs and layout as an explicit 16"
[we601]: ../test/emerge_skia/layout_scale_test.exs#L75 "fractional host clip, child precedence and remaining fill agree cold and after edits"
[we604]: ../test/emerge_skia/linear_even_spacing_test.exs#L53 "wrapped #{axis}: each group owns its submitted gap and local clicks"
[we609]: ../test/emerge_skia/linear_zones_test.exs#L86 "#{kind} end group publishes its origin and routed click only with the frame"
[we610]: ../test/emerge_skia/linear_zones_test.exs#L121 "#{kind} moves its centered card when only the leading card changes size"
[we612]: ../test/emerge_skia/linear_zones_test.exs#L179 "#{kind} trailing group keeps measured breaks and uses the padded main extent"
[we613]: ../test/emerge_skia/linear_zones_test.exs#L197 "overlapping zones retain declaration order and a held keyed press across reorder"
[we614]: ../test/emerge_skia/list_row_lifecycle_test.exs#L57 "#{policy} displays a list departure without retaining input over the advancing follower"
[we616]: ../test/emerge_skia/list_row_lifecycle_test.exs#L144 "#{policy} keeps a nested editor's ink but not its click route during dismissal"
[we621]: ../test/emerge_skia/live_animation_hover_test.exs#L53 "#{label} activates hover when animated paint reaches a static cursor"
[we622]: ../test/emerge_skia/live_animation_hover_test.exs#L71 "first activation is in the first loop, not a later loop"
[we624]: ../test/emerge_skia/live_animation_hover_test.exs#L87 "raw move repatches while travelling right do not delay activation"
[we626]: ../test/emerge_skia/live_animation_hover_test.exs#L124 "hover does not clear while the animation still covers the cursor"
[we633]: ../test/emerge_skia/live_exit_test.exs#L166 "#{policy} keeps a fading removal in layout without its press route"
[we635]: ../test/emerge_skia/live_length_change_test.exs#L24 "a public pixel-to-fill change advances real actor hit geometry"
[we638]: ../test/emerge_skia/live_length_change_test.exs#L41 "#{policy} changes a pixel height to a weighted Column allocation"
[we641]: ../test/emerge_skia/live_length_change_test.exs#L162 "#{policy} a fixed #{axis} reoffer moves an early finisher until its peer's deadline"
[we642]: ../test/emerge_skia/live_length_change_test.exs#L202 "#{policy} withdrawing a held #{axis} gives space back to the passive fill"
[we645]: ../test/emerge_skia/live_length_change_test.exs#L261 "#{policy} forecasts a looping #{axis} fill and releases only its finite sibling"
[we647]: ../test/emerge_skia/live_length_change_test.exs#L287 "#{policy} swaps fill and pixel #{axis} allocation roles"
[we651]: ../test/emerge_skia/live_length_change_test.exs#L370 "#{policy} follows a moving pixel #{axis} offer after the child finishes"
[we653]: ../test/emerge_skia/live_length_change_test.exs#L430 "#{policy} holds the final weighted #{axis} charge instead of taking the residual"
[we655]: ../test/emerge_skia/live_length_change_test.exs#L487 "#{policy} repeats a fill #{axis} source against the continuing sibling"
[we657]: ../test/emerge_skia/live_length_change_test.exs#L557 "#{policy} holds one regular #{axis} charge while the other finishes"
[we661]: ../test/emerge_skia/live_length_change_test.exs#L659 "#{policy} delivers an intermediate regular weighted #{axis} and the jointly allocated endpoint"
[we662]: ../test/emerge_skia/live_upward_test.exs#L8 "#{policy} shares the sampled parent #{axis}, not the viewport or a previous child frame"
[we663]: ../test/emerge_skia/live_upward_test.exs#L69 "#{policy} releases a nested unary #{axis} and preserves the plain leaf after withdrawal"
[we685]: ../test/emerge_skia/mouse_listeners_test.exs#L23 "release targets B, not pressed A; window leave uses the last position"
[we686]: ../test/emerge_skia/mouse_listeners_test.exs#L47 "a layout moving under a stationary pointer uses the departing frame for leave"
[we688]: ../test/emerge_skia/mouse_listeners_test.exs#L100 "reverse paint priority, passive ink and an escaping Nearby barrier"
[we689]: ../test/emerge_skia/mouse_listeners_test.exs#L145 "rebinding leave isn't a crossing; displacement uses the newly installed handler"
[we690]: ../test/emerge_skia/mouse_listeners_test.exs#L177 "withdrawing leave under a stationary mouse (dropdown trigger: #{trigger})"
[we691]: ../test/emerge_skia/multiline_edit_test.exs#L39 "Enter and Shift+Enter splice once; only matching down overrides"
[we696]: ../test/emerge_skia/multiline_geometry_test.exs#L37 "empty, consecutive and trailing LF each own a line, and only automatic height grows"
[we698]: ../test/emerge_skia/multiline_geometry_test.exs#L56 "native edit, late echo and width-only patch match the cold final pixels"
[we699]: ../test/emerge_skia/multiline_geometry_test.exs#L75 "second-row picks, highlight and caret use the wrapped scalar range"
[we700]: ../test/emerge_skia/multiline_geometry_test.exs#L95 "equal multiline fields keep independent predictions through a reset and blur"
[we701]: ../test/emerge_skia/multiline_geometry_test.exs#L134 "editing a fixed-height field clips later lines without moving its sibling"
[we719]: ../test/emerge_skia/nearby_layers_test.exs#L57 "all six mounts follow the padded host; the front without a handler blocks only its box"
[we722]: ../test/emerge_skia/nearby_layers_test.exs#L255 "a held click follows a keyed panel across a new scaled anchor, slot and ordinary role"
[we723]: ../test/emerge_skia/nearby_layers_test.exs#L289 "sibling menus, a submenu and the root overlay are successive installed layers"
[we728]: ../test/emerge_skia/options_test.exs#L60 "build_start_native_opts! normalizes rendering_api"
[we730]: ../test/emerge_skia/options_test.exs#L135 "DRM Vulkan requires an exact independent Vulkan node and rejects GL-only finish"
[we732]: ../test/emerge_skia/options_test.exs#L185 "build_start_native_opts! rejects invalid rendering_api"
[we734]: ../test/emerge_skia/options_test.exs#L205 "build_start_native_opts! validates rendering_api against backend"
[we750]: ../test/emerge_skia/paragraph_alignment_test.exs#L67 "paragraph alignment positions each line of the supplied quote, not only its box"
[we751]: ../test/emerge_skia/paragraph_alignment_test.exs#L97 "live alignment patches and inherited changes match fresh raster frames"
[we752]: ../test/emerge_skia/paragraph_alignment_test.exs#L164 "small paragraphs align within padded content and explicit font alignment wins"
[we753]: ../test/emerge_skia/paragraph_border_test.exs#L27 "inline bottom borders paint blue without recoloring white text"
[we754]: ../test/emerge_skia/paragraph_border_test.exs#L33 "the supplied nested quote paints its bottom border"
[we755]: ../test/emerge_skia/paragraph_border_test.exs#L56 "inline shadow and glow paint without a border"
[we756]: ../test/emerge_skia/paragraph_border_test.exs#L66 "glow is identical to its shadow expansion and transparent decoration stays transparent"
[we757]: ../test/emerge_skia/paragraph_border_test.exs#L78 "all border styles and corners render at fractional scale"
[we758]: ../test/emerge_skia/paragraph_border_test.exs#L109 "live decoration patches, reflow and parent movement match fresh pixels"
[we759]: ../test/emerge_skia/paragraph_border_test.exs#L187 "inline background alpha controls interior shadow visibility at every orbit position"
[we760]: ../test/emerge_skia/paragraph_border_test.exs#L245 "ordinary backgrounds occlude the full box shadow according to their alpha"
[we763]: ../test/emerge_skia/paragraph_flow_test.exs#L124 "a float's available width is not a final share: its minimum can overflow the paragraph"
[we764]: ../test/emerge_skia/paragraph_flow_test.exs#L155 "rounded host and inline corners clip input; translucent gradients and synthetic faces survive equal-size edits and undo"
[we768]: ../test/emerge_skia/raster_images_test.exs#L40 "PNG resolution wakes an idle viewport; each resize, source swap and undo matches cold pixels and hits"
[we771]: ../test/emerge_skia/raster_images_test.exs#L139 "sparse turns and undo match fresh mounts and the inverse-mapped silhouette"
[we773]: ../test/emerge_skia/raster_images_test.exs#L230 "a cropped oriented JPEG and its border turn together inside group opacity"
[we774]: ../test/emerge_skia/raster_images_test.exs#L265 "a fractional cover crop samples the same edge texels after sized decode and a quarter turn"
[we775]: ../test/emerge_skia/raster_images_test.exs#L288 "only a literal pixel axis projects a bare content axis before allocation"
[we778]: ../test/emerge_skia/raster_images_test.exs#L375 "intrinsic and single-axis PNG sizes apply the ratio inside the border box"
[we780]: ../test/emerge_skia/raster_images_test.exs#L413 "a PNG may bleed at its own host edge, never through an outer column's clip"
[we784]: ../test/emerge_skia/raster_images_test.exs#L521 "snapshot does not wait for a PNG; await distinguishes a failed file from a ready image"
[we785]: ../test/emerge_skia/raster_images_test.exs#L534 "a logical name belongs to one renderer's app, even when both are running"
[we789]: ../test/emerge_skia/regular_pixel_sizes_test.exs#L25 "#{policy} installs sampled width and height without moving the pointer or repatching"
[we791]: ../test/emerge_skia/regular_transforms_test.exs#L33 "#{policy} installs composed movement and alpha; the transparent endpoint still accepts a click"
[we814]: ../test/emerge_skia/row_even_spacing_test.exs#L43 "the installed gap owns the local point, including a keyed reorder while pressed"
[we819]: ../test/emerge_skia/scroll_inputs_test.exs#L13 "plain navigation keys use extent, range and installed ancestry; releases and shortcuts do not scroll"
[we821]: ../test/emerge_skia/scroll_inputs_test.exs#L78 "Tab wraps past unpainted rows, reveals, and sends unwrapped messages; autofocus belongs to a mount"
[we826]: ../test/emerge_skia/scroll_inputs_test.exs#L254 "tap, captured drag, directional swipe and a vertical pan have one owner"
[we827]: ../test/emerge_skia/scroll_inputs_test.exs#L288 "a fitting horizontal strip leaves mouse drags to swipe even with rubber banding"
[we828]: ../test/emerge_skia/scroll_inputs_test.exs#L333 "orthogonal nested ports compete once; an ambiguous diagonal never becomes a tap"
[we832]: ../test/emerge_skia/scroll_inputs_test.exs#L468 "a turned biaxial port coasts on its activation axis, not the last move's axis"
[we833]: ../test/emerge_skia/scrolling_test.exs#L30 "both wheel components use the installed port; echoes, releases and resizes do not rewind it"
[we835]: ../test/emerge_skia/scrolling_test.exs#L95 "a subthreshold motion can click; panning over the threshold captures and suppresses the click"
[we836]: ../test/emerge_skia/scrolling_test.exs#L113 "hover thickens only the thumb and removing a captured port cannot drag its replacement"
[we837]: ../test/emerge_skia/scrolling_test.exs#L144 "wheel and click use the inverse of a turned port, without bubbling into a covered sibling"
[we838]: ../test/emerge_skia/scrolling_test.exs#L173 "a horizontal key aligns at the leading inset and controller fractions route to an external PID"
[we839]: ../test/emerge_skia/scrolling_test.exs#L232 "a visible row's knob escapes the port unless the row or port clips Nearby"
[we841]: ../test/emerge_skia/scrolling_test.exs#L332 "ordinary outer shadows can cross the free axis, never the biaxial scroll guard"
[we842]: ../test/emerge_skia/scrolling_test.exs#L369 "a moved or turned carousel clips actual cards and clicks without cutting their outer shadows"
[we843]: ../test/emerge_skia/scrolling_test.exs#L394 "a nested track revealed after clipping pages and drags outside without clicking through"
[we844]: ../test/emerge_skia/single_line_edit_test.exs#L33 "edits append at the focused caret; a late authored echo keeps newer text"
[we845]: ../test/emerge_skia/single_line_edit_test.exs#L64 "an empty field without listeners takes Tab focus and edits without any subscription"
[we848]: ../test/emerge_skia/single_line_selection_test.exs#L39 "a scalar caret, keyboard selection and echo preserve the middle of Aé🙂 B"
[we851]: ../test/emerge_skia/single_line_selection_test.exs#L92 "shift-click, copy, cut, paste and primary selection stay on the owning display"
[we852]: ../test/emerge_skia/single_line_selection_test.exs#L114 "drag outside a turned field selects to the captured local edge; release ends tracking"
[we853]: ../test/emerge_skia/single_line_selection_test.exs#L145 "refusal leaves the selection intact and focus loss cancels a held drag"
[we857]: ../test/emerge_skia/slider_geometry_test.exs#L46 "#{policy} keeps the slider travel while the rail's width and opacity sample advances"
[we860]: ../test/emerge_skia/slider_geometry_test.exs#L111 "default continuous thumb and both tracks rotate with their host"
[we862]: ../test/emerge_skia/slider_input_test.exs#L24 "stepped and continuous sliders capture independently without raw subscriptions or release clicks"
[we863]: ../test/emerge_skia/slider_input_test.exs#L53 "old echo keeps a held prediction; range edit and remount cancel the grab"
[we865]: ../test/emerge_skia/slider_input_test.exs#L125 "focused keys read predicted values, respect modifiers and prefer user bindings"
[we866]: ../test/emerge_skia/slider_input_test.exs#L163 "rotated slider picks use the installed rail even when only thumb size changed"
[we867]: ../test/emerge_skia/stage_isolation_test.exs#L647 "text commits target the installed endpoint and route during replacement"
[we871]: ../test/emerge_skia/stage_isolation_test.exs#L739 "a pending editor touch cannot pick into a replacement"
[we874]: ../test/emerge_skia/stage_isolation_test.exs#L793 "a ready exit still leaves clicks on the installed card; its visible ghost does not"
[we876]: ../test/emerge_skia/stage_isolation_test.exs#L846 "holding the first ready #{kind} past its duration does not consume its clock"
[we877]: ../test/emerge_skia/stage_isolation_test.exs#L883 "rejecting the #{axis} entrance release starts neither successor"
[we878]: ../test/emerge_skia/stage_isolation_test.exs#L954 "an unseen wrap line cannot move a pick or advance either fill clock"
[we879]: ../test/emerge_skia/stage_isolation_test.exs#L979 "an unseen mixed wrap forecast neither starts the loop nor moves the pick"
[we882]: ../test/emerge_skia/stage_isolation_test.exs#L1084 "an uninstalled #{kind} edit cannot move the follower or supply a source"
[we883]: ../test/emerge_skia/stage_isolation_test.exs#L1175 "an unseen width-change target cannot become a replacement's source or click origin"
[we886]: ../test/emerge_skia/stage_isolation_test.exs#L1251 "a ready font notice cannot change installed editor picks"
[we890]: ../test/emerge_skia/stage_isolation_test.exs#L1350 "a ready replacement cannot withdraw an installed listener; removal sends no final leave"
[we891]: ../test/emerge_skia/stage_isolation_test.exs#L1375 "held slider uses installed rail, range and route, never writes through replacement"
[we896]: ../test/emerge_skia/stage_isolation_test.exs#L1479 "two completed images before the opportunity install only the newer pixels and routes"
[we905]: ../test/emerge_skia/stage_isolation_test.exs#L1714 "a press does not survive a skipped absence and remount of the same wire ID"
[we906]: ../test/emerge_skia/stage_isolation_test.exs#L1744 "a definitely unsubmitted claim installs neither pixels nor callback routes"
[we907]: ../test/emerge_skia/stage_isolation_test.exs#L1767 "delayed capture reads the installation it pinned, not a later frame"
[we910]: ../test/emerge_skia/stage_isolation_test.exs#L1843 "stop cancels an incomplete draft and a restarted session rejects its base"
[we911]: ../test/emerge_skia/stage_isolation_test.exs#L1863 "a stalled layout accepts two successors; full refuses before inspecting wire"
[we914]: ../test/emerge_skia/stage_isolation_test.exs#L1988 "a packed host and its fill-width menu change installed pixels and hits together"
[we916]: ../test/emerge_skia/stage_isolation_test.exs#L2052 "wheel bursts use the installed scroll route; held or rejected app jumps cannot replay older input"
[we917]: ../test/emerge_skia/stage_isolation_test.exs#L2102 "four held target leases stop a fifth draw, not edits, input or capture"
[we919]: ../test/emerge_skia/stage_isolation_test.exs#L2136 "a fractional configure invalidates an unfinished proof and unstarted handoff, not the installed image"
[we920]: ../test/emerge_skia/stage_isolation_test.exs#L2173 "a successful handoff reported after configure installs its own pixels, mapping and routes"
[we923]: ../test/emerge_skia/static_size_test.exs#L84 "inline declarations contribute preferred demand, not a substitute for a word fragment"
[we925]: ../test/emerge_skia/static_size_test.exs#L140 "an outer Column assigns both nested height shares before the Row allocates its peer"
[we926]: ../test/emerge_skia/static_size_test.exs#L166 "content width retains the Image minimum while height and the clip follow the header fit"
[we929]: ../test/emerge_skia/static_transforms_test.exs#L16 "turning a container changes the installed local point; only a layout turn moves its peer"
[we930]: ../test/emerge_skia/static_transforms_test.exs#L47 "fractional asymmetric insets align the reserved box, and snap flags do not change metrics"
[we934]: ../test/emerge_skia/static_transforms_test.exs#L180 "group alpha on Row composites once and a transparent Column keeps its listener"
[we935]: ../test/emerge_skia/static_transforms_test.exs#L201 "the outer shadow turns with the box without acquiring its ordinary host's clip"
[we937]: ../test/emerge_skia/static_transforms_test.exs#L237 "paragraph continuations inherit a turned host and move without rebreaking the line"
[we940]: ../test/emerge_skia/still_font_sizes_test.exs#L6 "one-shot font metrics use the regular first row, never the transient font size"
[we951]: ../test/emerge_skia/still_lengths_test.exs#L163 "one-shot regular lengths use their first allocation in RGBA and PNG; lifecycle lengths are dormant"
[we955]: ../test/emerge_skia/svg_pictures_test.exs#L118 "fractional intrinsic, viewBox origin, contain and cover are independent of source transport"
[we957]: ../test/emerge_skia/svg_pictures_test.exs#L177 "absolute files require authorization even when identical inline art is ready"
[we958]: ../test/emerge_skia/svg_pictures_test.exs#L203 "a snapshot never opens the source; await settles both ready and failed SVGs"
[we959]: ../test/emerge_skia/svg_pictures_test.exs#L213 "template tint and group opacity apply once to overlapping translucent ink"
[we961]: ../test/emerge_skia/svg_pictures_test.exs#L270 "template gradient is anchored to the content box; rounded and ancestor clips do not bleed"
[we964]: ../test/emerge_skia/svg_pictures_test.exs#L352 "submitted blank then warm file/bytes remount has no placeholder or stale hits"
[we965]: ../test/emerge_skia/text_alignment_test.exs#L40 "inherited ink moves within the submitted box; explicit left overrides and removal inherits again"
[we966]: ../test/emerge_skia/text_alignment_test.exs#L73 "explicit widths, asymmetric insets and a leading overhang use visual run metrics"
[we967]: ../test/emerge_skia/text_alignment_test.exs#L101 "aligning an un-sized line does not give it a Row share or stretch a content-sized El"
[we968]: ../test/emerge_skia/text_alignment_test.exs#L138 "right alignment scales the run and both insets, including the undeclared 16px default"
[we971]: ../test/emerge_skia/text_column_test.exs#L52 "a centered block clears the float; two paragraphs share it until removal and undo"
[we972]: ../test/emerge_skia/text_column_test.exs#L76 "block defaults and explicit extents do not turn text_column into a height-sharing Column"
[we974]: ../test/emerge_skia/text_column_test.exs#L139 "an opaque later block paints and receives clicks over the earlier stacked float"
[we975]: ../test/emerge_skia/text_composition_test.exs#L24 "a multiline mark underlines the end of the first row, the full middle and start of the last"
[we976]: ../test/emerge_skia/text_composition_test.exs#L66 "#{kind}: preedit replaces the visible selection, not the controlled value"
[we979]: ../test/emerge_skia/unsupported_features_test.exs#L145 "a finite literal child cannot masquerade as the independent loop of a content parent"
[we986]: ../test/emerge_skia/unsupported_features_test.exs#L419 "a paired track cannot claim an ink field owned by any interaction variant"
[we993]: ../test/emerge_skia/unsupported_features_test.exs#L685 "invalid and over-limit edits leave accepted pixels and revision usable"
[we995]: ../test/emerge_skia/unsupported_features_test.exs#L752 "a mixed unsupported regular policy never becomes a partial movement"
[we1001]: ../test/emerge_skia/unsupported_features_test.exs#L931 "a regular pixel-size policy on a scrollport keeps its complete track"
[we1003]: ../test/emerge_skia/unsupported_features_test.exs#L975 "unqualified exit leaves the target, entrance and listener intact"
[we1036]: ../test/emerge_skia/video_interop_session_test.exs#L216 "an installed feed changes fit, not its box, route or follower"
[we1037]: ../test/emerge_skia/video_interop_session_test.exs#L261 "duplicate targets share a sample; retarget and remount start empty"
[we1038]: ../test/emerge_skia/video_interop_session_test.exs#L282 "authored video size participates in content layout; a new frame never supplies that size"
[we1039]: ../test/emerge_skia/video_interop_session_test.exs#L309 "visible binary crop respects plane offset, padding, MSB order and alpha"
[we1040]: ../test/emerge_skia/video_interop_session_test.exs#L346 "private exit keeps its presented sample while another occurrence changes"
[we1043]: ../test/emerge_skia/video_interop_session_test.exs#L422 "ready is not installed membership; an offline submission cannot seed a remount"
[we1047]: ../test/emerge_skia/viewport_constraints_test.exs#L125 "a continuous press follows a keyed child promoted to the viewport and back"
[we1048]: ../test/emerge_skia/viewport_constraints_test.exs#L176 "#{axis}: a sparse root edit publishes pixels, target and callback on the same frame"
[we1049]: ../test/emerge_skia/virtual_keys_test.exs#L52 "soft key sequences preserve #{@kind} focus and distinguish physical and synthetic edges"
[we1050]: ../test/emerge_skia/virtual_keys_test.exs#L99 "contacts release independently, share pressed feedback and stay cancelled on slide off"
[we1053]: ../test/emerge_skia/virtual_keys_test.exs#L158 "hold event has no payload; repeat stops on release without a final tap"
[we1054]: ../test/emerge_skia/wayland_asset_loading_test.exs#L10 "idle cached backgrounds present completed images without capture or animation wakes"
[we1056]: ../test/emerge_skia/wayland_input_protocol_test.exs#L392 "wl_pointer and wl_touch type into the focused editor without focusing the virtual key"
[we1057]: ../test/emerge_skia/wayland_input_protocol_test.exs#L411 "wl_pointer under a still cursor sees the installed moved, mirrored button"
[we1065]: ../test/emerge_skia/wayland_input_protocol_test.exs#L571 "Wayland press, outside release and hover transform install without mouse listeners"
[we1066]: ../test/emerge_skia/wayland_input_protocol_test.exs#L598 "wl_pointer routes left events at listener coordinates; other buttons remain raw"
[we1068]: ../test/emerge_skia/wayland_input_protocol_test.exs#L659 "IME rectangle follows custom spaced preedit across a visual break and a wider patch"
[we1072]: ../test/emerge_skia/wayland_vulkan_sync_test.exs#L8 "Vulkan reuses swapchain images without capture or CPU readback"
[we1074]: ../test/emerge_skia/weighted_fill_test.exs#L40 "fractional weights clip scaled children without rounding the hit boundary"
[we1075]: ../test/emerge_skia/weighted_fill_test.exs#L72 "#{axis}: a weight-only edit changes the submitted split and its click target together"
[we1121]: ../test/emerge_skia_test.exs#L187 "single-axis SVG sizing places the next sibling immediately after the image"
[we1122]: ../test/emerge_skia_test.exs#L216 "fill-axis SVGs and raster images grow the automatic dimension and move the next sibling"
[we1123]: ../test/emerge_skia_test.exs#L271 "a centered responsive SVG and its in_front tint occupy the same frame"
[we1125]: ../test/emerge_skia_test.exs#L380 "render_to_pixels svg/2 applies template tint when Svg.color is set"
[we1126]: ../test/emerge_skia_test.exs#L400 "render_to_pixels svg/2 fails when source resolves to raster"
[we1127]: ../test/emerge_skia_test.exs#L409 "render_to_pixels resolves logical SVG background repeat assets"
[we1131]: ../test/emerge_skia_test.exs#L455 "start/1 rejects unsupported backend #{backend}"
[we1133]: ../test/emerge_skia_test.exs#L471 "start/1 delegates Wayland Vulkan availability to the native feature matrix"
[we1135]: ../test/emerge_skia_test.exs#L496 "headless PRIME rejects raster renderer instead of falling back"
[we1136]: ../test/emerge_skia_test.exs#L511 "headless backend delivers binary frames"
[we1137]: ../test/emerge_skia_test.exs#L546 "concurrent headless renderers isolate asset roots and worker shutdown"
[we1138]: ../test/emerge_skia_test.exs#L611 "file refresh after rejected setup needs no tree edit (decode_at_size: #{decode_at_size})"
[we1139]: ../test/emerge_skia_test.exs#L658 "headless raster preserves pixel order and alpha in #{pixel_format} frames and RGBA screenshots"
[we1143]: ../test/emerge_skia_test.exs#L838 "headless GL backend delivers binary frames when explicitly enabled"
[we1145]: ../test/emerge_skia_test.exs#L962 "headless Vulkan PRIME publishes the complete fd-backed allocation size"
[we1147]: ../test/emerge_skia_test.exs#L1056 "renderer_info reports macOS renderer selection without stats"
[we1156]: ../test/emrg_roundtrip_test.exs#L36 "EMRG roundtrip through Rust preserves tree"
[we1159]: ../test/emrg_roundtrip_test.exs#L326 "EMRG roundtrip preserves paragraph element"
[we1160]: ../test/emrg_roundtrip_test.exs#L363 "EMRG roundtrip preserves text_column element"
[we1162]: ../test/emrg_roundtrip_test.exs#L434 "EMRG roundtrip preserves text_input element"
[we1164]: ../test/emrg_roundtrip_test.exs#L528 "EMRG roundtrip preserves new border features"
[we1165]: ../test/emrg_roundtrip_test.exs#L569 "nearby element named colors are preserved"
[we1166]: ../test/emrg_roundtrip_test.exs#L601 "EMRG roundtrip preserves image element and background image"
[we1230]: ../test/tree_test.exs#L56 "layouts single element with fixed size"
[we1231]: ../test/tree_test.exs#L78 "layouts row with two children"
[we1233]: ../test/tree_test.exs#L146 "applies scale factor to pixel values"
[we1234]: ../test/tree_test.exs#L169 "reports gated stats from retained layout"
[we1235]: ../test/tree_test.exs#L258 "stats track completed work, isolate trees and reset without invalidating layout"
[we1236]: ../test/tree_test.exs#L317 "wrapped_row height expands when items wrap"
[we1237]: ../test/tree_test.exs#L361 "wrapped_row with multiple items per line"
[we1238]: ../test/tree_test.exs#L408 "column with wrapped_row pushes sibling down"
