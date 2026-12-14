# Remaining partial coverage

Start from the 504 Partial entries at `4e773a1`. Use small commits grouped by observable behavior. Read each old assertion, plan a distinguishing check, verify with focused native/public controls and update the [audit](retained-rust-test-audit.md) without rewriting its historical baseline. Keep neighbors partial if an assertion is still missing. Stop on significant divergence before changing production behavior.

## 1. Media dimensions and moving boundaries (D16, D23, D27)

- T0322: a content Row has an image of height 68 and a 10 px sibling. Complete the same logical source twice, wide then tall, without a tree edit. Check widths 64 → 136 → 34, Row demand, marker pixels and inverse picks. Preserve the displayed boundary during an outstanding replacement and a failed submit.
- T0858/859/864: through current declarations and actual asset completion distinguish missing, invalid, known and failed dimensions. Compare literal, bounded, intrinsic and fill sizes against independent numbers. Unknown art and authored video hints do not imply an aspect on either axis. Reject out-of-range declarations rather than replaying obsolete private layout inputs. Do not treat a video frame as a hint.
- T0868: a height-filling 2:1 image in a fixed 100×150 Row, Column or El must overflow by 200 px. Exercise the far endpoint, clipping, local picks and shrinking back into range.

Next chunks: idle background completion (T0341/342), then animation against late content and long elapsed time. Plan each before extending the tests.

**Results.** [Four regressions](../native/emerge_skia/src/tree/tests/images/media_dimensions.rs) passed. The same-path case supplies new decoded SVG bytes on the refresh ticket, without editing the tree. The 136 px pick boundary survived a lost 34 px drawing until retry. Invalid source extents produced no ratio, while invalid literal edges were refused. The three port kinds each went from 200 to 20 to 0 px of overflow. The [live video control](../test/emerge_skia/video_interop_session_test.exs) separately checks producer changes against authored size. Promote T0322, T0858/859/864/868. Default Rust 850 passed / 8 ignored; CPU-only 821 / 7; selected public tests 53 passed. No renderer changes.

## 2. Idle background completion (T0341/342, D5, D16)

Exercise a real gated native image worker and a live headless renderer. Hold completion until after a nested background is drawn blank, and separately until its loading dots are visible. Let the worker alone wake the receiver. Check an authorized absolute file and a missing file, old scene replay, unchanged local picks, failure versus ready pixels, deadline cancellation and idle. On the public path compare against cold pixels, require a single application edit, and wait for unsolicited output before any query, capture or input. Do not depend on disk timing to demonstrate the two pending states.

**Results.** A [gated loader](../native/emerge_skia/src/session/images/tests.rs) woke the actor signal in all four combinations. The blue backdrop and optional dots replayed unchanged after completion, with the same target and local point. No work or indicator deadline remained. The [live output](../test/emerge_skia/image_backgrounds_test.exs) matched the logical-file controls for a copied absolute PNG and a missing path before any query, then stayed silent for 150 ms. One application publication per renderer. No assumption that the first public frame must be blank. Promote T0341/342. Default Rust 851 passed / 8 ignored; CPU-only 822 / 7; 39 public controls passed and the new case passed six consecutive runs. No renderer changes.

## 3. SVG replacement and removal under motion (T0344/556, D2, D5, D16, D31)

- The existing dense Nearby tint control already uses the historical 18 s, 543-key gradient, 12/24/72-hour phases and post-removal comparison against a clean marker-only tree. Extend that case instead of duplicating it: pin the last title, withhold a real replacement ticket on the overlay, remove the title host, deliver the stale reply, then remove the remaining independent loop and require idle.
- Reproduce the 80×20 red → lime SVG replacement on the animated Image itself at 500 ms. Include both identical fill endpoints (constant 300 px, as in the original) and a moving pixel-to-fill trajectory to distinguish a restart from a continued clock. Verify split pixels, sibling picks, pinned old reader, lost terminal handoff, release at the original deadline and subsequent idle. This does not resolve T0555's separate font/query failure case.

**Results.** [Material regressions](../native/emerge_skia/src/tree/tests/motion/materials.rs) cover both outcomes. The dense loop rejects a successfully decoded late SVG, matches 120 clean marker-only frames, then has no active clock or indicator deadline. A pinned title still replays. This is simulated time, not a GPU soak.

The legacy fixture puts regular fill-width keyframes on a bare Image. That owner is outside the retained subset; the test checks refusal. For the supported contract an El owns **both** the SVG background and the regular fill-width keyframes. Its source alone changes, not a child or passive peer. The equal-fill split held at 300/300. The moving width reached 150/200/250/300 px at 250/500/750/1000 ms, kept red until completion, matched a cold lime drawing at 500 ms, and retired only after the terminal retry. Old rasters remained unchanged. This witnesses the same-owner clock and artwork outcome, not new support for Image width keyframes. T0555 remains partial.

Promote T0344/556. All 20 material tests passed; default Rust 852 passed / 8 ignored; CPU-only 823 / 7; 150 selected public controls passed. No renderer changes.

## 4. Concurrent transient clocks and reused names (T0351/359/360, D2, D5, D29, D31)

Install four half-entered cards. Cut them, reuse their names with a fifth entrance, and lose the first combined drawing. Require all nine clocks to await the same receipt and ignore a second acknowledgement. Cut the replacements halfway so two generations of departures have overlapping but distinct deadlines. Verify nested hits, old readers and final vacancy. Separately refuse a multi-entrance edit twice during an admitted entrance, then release workspace pressure and accept the identical declarations: the survivor keeps the original captured policy and deadline, the new arrivals start on installation. Use atomic publication, not the old partial-generation admission machinery.

**Results.** [Cohorts](../native/emerge_skia/src/tree/tests/motion/exit/cohorts.rs) showed four red departures at alpha 64 and five fresh blue entrances at 128 after a delayed first receipt, despite observing it twice. The second cut left no child routes. The two sets vacated at 500 and 550 ms; both pinned predecessors still replayed. Two `storage::BUSY` refusals preserved the mounted 100 ms clock while retry started both new 200 ms clocks at 80 ms. Promote T0351/359/360. Default Rust 854 passed / 8 ignored; CPU-only 825 / 7; 14 public controls passed. No renderer changes.

## 5. Sparse transient and idle work (T0364/365, D1, D31)

Compare the same mounted entrance, successor, terminal release and idle refreshes beside one versus 1,000 visible inert siblings in a separate branch. Check actual ink, inverse picks, layer pass trace, local drawing/hit records and child visits. Require no independent branch work and compare warm work counts rather than reviving a synchronization scan counter. Include a plain document with no policy and a fresh root after idle. Do not equate constant retained work with constant raster cost.

**Results.** [The tile comparison](../native/emerge_skia/src/tree/tests/motion/enter.rs) observed one touched occurrence per moving sample, identical 2 or 3 layer jobs, no static branch pass and no local re-recording. Both idle paths had zero touches, passes, recording and packing over ten refreshes. The new root displaced the old routes without mutating pinned reads.

The first comparison incorrectly included **all output packing** in the constant-work expectation. The historical check measures animation synchronization, not composition. A changed ordinary (non-windowed) port walks its visible edges in `paint.rs`: 3 versus 1,002 for drawing, zero for hits under alpha alone, both sides on translation. Bound each to at most one traversal; do not claim constant composition cost. No renderer change. Promote T0364/365. Default Rust 855 passed / 8 ignored; CPU-only 826 / 7; public controls 12 passed / 32 excluded.

## 6. Bounded length admission (T0403/404, D3, D31)

Mount legal `min(px(50), fill())` and `max(content(), px(50))` declarations on each axis. Refuse an implicit change from each bound to 80 px without losing the 50 px split or accepting any part of the edit. Also refuse both bound/keyframe orders for regular, enter and exit, plus the reverse change. Bypass Elixir for native malformed-wire coverage; on public live sessions neither policy may strip invalid input and publish the rest. Verify the next valid edit uses the original revision and actually changes pixels.

**Results.** [Native live and detached](../native/emerge_skia/src/tree/tests/motion/sidebar.rs) both refused the 24 malformed keyframe cases, both implicit targets (including the same 50 px resolved size) and reverse bounded changes. Both accepted attaching the policy to an unchanged plain 80 px literal. [Eight live public combinations](../test/emerge_skia/bounded_fill_test.exs) kept the full installed raster, published the valid replacement as revision 2 and preserved that drawing after rejecting the reverse change. Promote T0403/404. Default Rust 856 passed / 8 ignored; CPU-only 827 / 7; 77 public controls passed. No renderer changes.

## 7. Competing and independent animation fields (T0370–374, D25, D31)

Exercise both directions of spacing/XY and layout/paint scale and rotation conflicts, including normalized duplicate policies and a conflict introduced only in the second keyframe. Distinguish invalid multiple owners from last-write builder semantics. Check that layout and paint transforms with the same numeric midpoint move the sibling differently, reject competing edits without interrupting the sampled clock, and preserve the positive regular-alpha plus fill-change case in both wire orders. Do not equate rejecting unsupported layout-change policies with a pending phase handoff.

**Results.** [Builder and encoder](../test/emerge/animation_change_test.exs) reject competing owners and a field appearing only in row two (nonuniform key sets are invalid before ownership checks). Successive spacing declarations leave just the last policy. At halfway, [layout scale and turn](../native/emerge_skia/src/tree/tests/motion/transforms.rs) charge 60 and 20 px while paint transforms leave the follower at 40 px. Refused collisions preserved the original deadline, cold raster and inverse hits. [Fill change plus regular opacity](../native/emerge_skia/src/tree/tests/motion/disjoint.rs) passed on both axes with reversed fields as well. Promote T0371–374. T0370 stays partial: distinct transform writes and conflict rejection do not demonstrate the old deferred handoff. Default Rust 857 passed / 8 ignored; CPU-only 828 / 7; 83 public controls passed. No renderer changes.

## 8. Inner clip geometry (T0683–690, D6, D25)

Overdraw a linear host with a translated, clickable solid, without an explicit clip attribute. Compare each 100×50 frame with an ordinary control at its expected inner bounds, including padding, asymmetric borders, uniform and four different radii, fully consumed radii and no border. Compare complete rasters and independently classify pixel-center picks at the corners. Move the host by (−3,−5), checking the whole mask and local coordinates. Include the original 30×40 radius-4 offset case. Do not impose a new implicit clip on El.

**Results.** [The mask matrix](../native/emerge_skia/src/tree/tests/boundaries.rs) matched every control pixel, including AA. All 70,200 translated pixel centers matched independent circular-corner picks and local coordinates. The asymmetric 1/2/3/4 border clips at (4,1), size 94×46; the 3 px border reduces 12/8/4/16 radii to 9/5/1/13 even with padding. Promote T0683–690. Default Rust 858 passed / 8 ignored; CPU-only 829 / 7; 48 public controls passed. No renderer changes.

## 9. Nearby panels on transformed roots (T0837/838/842, D6, D25, D26, D29)

Repeat the 1.25× root with a 196×80 menu, with and without a separately scaled ordinary child. Change the child scale during removal. Check all 245×100 departure pixels, lack of routes throughout the removed branch, midpoint, terminal receipt and old reader. In a separate check turn a 480×320 viewport ±90°, assert the 320×480 logical root at (80,−80), and check full panel extent and inverse picks at every edge before and after the turn. Use the original square and an asymmetric panel.

**Results.** [The front menu](../native/emerge_skia/src/tree/tests/motion/exit/list_row.rs) remained 245×100 through full and half opacity while its live sibling grew from 27.5 to 30 px. Both the card and child lost their targets and captures; terminal receipt alone allowed retirement. [Quarter turns](../native/emerge_skia/src/tree/tests/transforms.rs) mapped the menu to the top right and bottom left, including the first pixel outside each exposed edge. Promote T0837/838/842. Default Rust 860 passed / 8 ignored; CPU-only 831 / 7; 30 public controls passed. No renderer changes.

## 10. Empty prose and span ink (T0891–893/896/897, D14)

Compare no children, empty Text, and an intervening non-floating Row with plain paragraphs. Verify line origins, visible ink and following marker; if the Row is outside current admission, check refusal without disturbing the paragraph. Exercise two real spans with default black and explicit red, change only their colors, and require unchanged advances, no paragraph reflow, independent premultiplied glyph pixels and exact undo.

Also cover T1089: remove every span from a warm paragraph and require no stale glyphs or line charge. An empty Text and no children are different inputs. Compare the body ink separately from the marker because skipped spans can still contribute ordinary intrinsic height. Test color against each glyph's own coverage, not a requirement for identical antialiasing between black and red.

**Results.** Seven 200×100 detached controls matched `main@1807828` byte-for-byte in separate matched VMs: childless, empty Text, Hello with/without an empty prefix, Hi/There alone or around a 20/50 px Row. [Warm checks](../native/emerge_skia/src/tree/tests/prose/boundaries.rs) confirmed the Row supplies an intrinsic height floor but no inline words, hit or ink. Removing the last empty Text clears its font height. Changing a single span to red preserved all black pixels outside it, line origins and the follower without reflow. AA alpha itself can change with glyph color. Promote T0891–893/896/897 and T1089. Default Rust 863 passed / 8 ignored; CPU-only 834 / 7; 19 public controls passed. No renderer changes.

## 11. Inline box boundaries (T0904/906/907, D14, D15)

Check a 4 px border around empty, whitespace and oversized words in a 20 px paragraph. Use actual measured word and space advances to bracket the exact trailing-space threshold, with and without a wrapper, checking the closing border, final line height and picks. Compare the same bordered phrase beside local and shared 24×20 left floats through narrowing and widening, including visible pixels, positions and clicked continuation origins.

**Results.** [Bordered spans](../native/emerge_skia/src/tree/tests/prose/inline_boxes.rs) kept 8×8 empty and whitespace boxes. The long word retained both insets even where the 20 px paragraph clipped its ink and hits; widening exposed the right border. The final space contributed only when it fit, with no extra line. Shared and local floats gave identical continuation geometry, pixels and local picks at 80→64→96→80 px. Promote T0904/906/907. Default Rust 866 passed / 8 ignored; CPU-only 837 / 7; 24 public controls passed. No renderer changes.

## 12. Alignment and float expiry (T0874/875/877/878/880, D14, D15)

Compute expected word positions from ordinary measured advances and known offers, not from the aligned result. Cover empty/single/oversized words, leading vs trailing whitespace, mixed sizes and a child alignment override. Verify centered and right-aligned lines in a two-float channel through expiry, a new float after existing text, and a moving shared right float beside a centered paragraph. Compare warm edits and inverse picks with a cold control.

**Results.** [Alignment checks](../native/emerge_skia/src/tree/tests/prose/alignment.rs) passed with centered and right-aligned 2+2+4 word bands, a float after two words and a centered x=40 paragraph beside a moving right edge. A mixed-size separator that fits on the first line does not count towards alignment; one that wraps indents the next line. Bracketed that threshold by one pixel, including exact fit and undo. Promote T0874/875/877/878/880. Default Rust 870 passed / 8 ignored; CPU-only 841 / 7; 24 public controls passed. No renderer changes.

## 13. Paragraph paint order and rule positions (T1084–1086/1088/1090, D13, D14)

Toggle underline and strike separately and together on centered and right-aligned wrapped text. Check glyphs and both rules against each word's baseline and an independent solid or inner-box gradient calculation. Check regular white and bold red runs over navy, with a left float translated into the first run to make declaration order visible. Use visible pixels and picks rather than old command lists.

**Results.** [Paint checks](../native/emerge_skia/src/tree/tests/prose/ink.rs) verified the 2+1 wrap and both rule bands per word; changed pixels never crossed a word gap. Premultiplied samples with alpha ≥100 matched the independently computed paragraph gradient or solid channels within 3/255. The bold run contributed more solid red ink than regular without changing the white run. Translating the green float behind the first word preserved the white interior, and exposed navy elsewhere. Promote T1084–1086/1088/1090. Default Rust 872 passed / 8 ignored; CPU-only 843 / 7; 31 public controls passed. No renderer changes.

## 14. Inline shadow overflow (T1092/1093, D14, D27)

Put a shadowed inline wrapper behind a port. Test a wholly offscreen paragraph with only its shadow reaching the window, comparing retained selection against exhaustive traversal, and a visible wrapped phrase exporting horizontal and vertical shadows through all four enabled-axis combinations. Shadow ink must not extend link hits. Check repeated scroll, shadow edits, axis changes and undo.

**Results.** [Scroll scope checks](../native/emerge_skia/src/tree/tests/scrolling/scopes.rs) found the second continuation's blue shadow in the 40 px port with the paragraph at y=160. Reducing the offset removed it; scrolling brought the actual link into the port. The underlying tile owned the pick throughout shadow-only exposure. Exhaustive and selected rasters agreed. Each enabled axis clipped only its own exported shadow, including after both were disabled again. Promote T1092/1093. Default Rust 874 passed / 8 ignored; CPU-only 845 / 7; 45 public controls passed. No renderer changes.

## 15. Continuation decoration (T1091/1094–1096, D14, D16)

Compare the 3 styles × 2 corner sets × solid/gradient border and shadow matrix on unequal-width lines to independently placed ordinary El controls, isolating decoration from glyph ink. Check background gradients against each continuation's own width, corners and missing-fill controls over an ancestor. Use distinct colors and deliberate overlap to test visible outer/fill/inset/text/border order, not command counts.

**Results.** [Decoration checks](../native/emerge_skia/src/tree/tests/prose/decoration.rs) matched ordinary boxes over both strips for all 12 combinations, preserving white text. Rounded corners were clear, and each unequal-width line matched its own gradient at the center and 80% across. Translucent ancestor alpha stayed at 128 without a wrapper fill. Distinct yellow outer, red background, green inset, white shifted text and blue border proved the stack through border removal and undo. Promote T1091/1094–1096. Default Rust 877 passed / 8 ignored; CPU-only 848 / 7; 46 public controls passed. No renderer changes.

## 16. Unequal spacing (T0935–938, D6, D7, D15)

Exercise the old Row 12/30, Column 5/14 and WrappedRow 5/7 gaps with fixed boxes, then swap axes and return. Cross the exact wrap threshold by one pixel. Compare a 100 px TextColumn with ordinary Column using fill-width blocks and scalar versus split spacing. Check content extents, the second item’s ink and local picks, gap misses and cold controls.

**Results.** [Gap checks](../native/emerge_skia/src/tree/tests/layout_rules.rs) put the second Row and Column tiles at 22 and 24 px. The 40 px WrappedRow pair broke at 84 and fit at 85 px with a 5 px x gap, then broke at 85 and fit at 87 when swapped. The TextColumn and Column both placed the second block at y=32 and measured 62 px with a 12 px vertical gap. Promote T0935–938. Default Rust 879 passed / 8 ignored; CPU-only 850 / 7; 43 public controls passed. No renderer changes.

## 17. Port ranges and axis withdrawal (T0976/988–993, D6, D27)

Recreate the six-row content-capped column with title, controls and footer across the overflow threshold. Verify a scrollable El reads its direct child's 50 px stacked height, not a deeper painted overflow. Test 40/60 px scroll keys, repeated layout, viewport shrink/growth through zero range, and initial fitting versus established progress. Disable axes on the live 12/15 px two-axis port; check retained payload, thumb eligibility and picks, including a pinned predecessor. Keep ordinary resize distinct from the existing directly animated port clamp test.

**Results.** [Range tests](../native/emerge_skia/src/tree/tests/scrolling/ranges.rs) distinguished a pixel proposal first read while fitting (zero) from established progress, which survives a zero range. Compare the [directly animated port](../native/emerge_skia/src/tree/tests/motion/pixels.rs), which instead preserves and clamps a pixel offset. Sealed scenes kept both bars, x alone and neither with matching picks, independent of later edits. The 30 px El saw 20 px of range despite the deeper 100 px grandchild. At 300 px the capped app measured 230, entries 150 of 300, footer y=280. The last row, controls and footer stayed clickable at the 449→450 threshold and after undo. Promote T0976/988–993. Default Rust 883 passed / 8 ignored; CPU-only 854 / 7; 38 public controls passed. No renderer changes.

## 18. Adjacent exit slots (T0931/932, D5, D29)

Cut the middle three cards of an eight-card content Column at once. Set the middle departure's deadline first, then the upper, then the lower. Check color, alpha, sibling positions, total extent and lost input for the whole subtree. Drop each terminal handoff before retry. Only a terminal receipt and cleanup can release that slot. Retain the single-departure and nested-label controls.

**Results.** [Adjacent fades](../native/emerge_skia/src/tree/tests/motion/exit/cohorts.rs) kept slots 20/40/60, the first follower at 80 and height 160. Neither owners nor children could be picked or captured after removal. Discarding each terminal sample kept its transparent slot. Successful receipts and cleanup at 100/200/400 ms shortened the Column to 140/120/100; pinned scenes still replayed and the final clock stopped. The [single row](../native/emerge_skia/src/tree/tests/motion/exit/list_row.rs) covers first-slot withdrawal. Promote T0931/932. Default Rust 884 passed / 8 ignored; CPU-only 855 / 7; 18 public controls passed. No renderer changes.

## 19. Sampled front-panel winners (T0053–56/987, D5, D26, D31)

Recreate the 128×82 host with centered 96→156 px front panel translated −16→26 in 1000 ms, with and without a competing move listener. Use a larger output so x=130 is actually on screen. Verify layout, visible edges, inverse move and click picks at x=48/110/130/175 and adjacent boundary pixels at 0/500/1000 ms. Discard each changed scene once and keep the last displayed picks until retry. Do not equate sealed picks with spawned actor transitions or claim legacy cursor actions without evidence.

**Results.** [Installed raster probes](../native/emerge_skia/src/tree/tests/motion/transforms/public_hover.rs) verified layout x=16/1/−14, width=96/126/156 and painted intervals [0,96), [6,132), [12,168). All 180 cells matched; movement and click picks were checked at every integer and half pixel. Exact geometric edges are inclusive (`Rect::contains`), unlike pixel centers beyond the edge. Failed mid and terminal submissions kept installed pixels and picks. Promote T0053/55/987. T0054/56 remain partial: the no-competitor matrix also passed but there is no assertion of the old explicit default-cursor action. Wayland selects its default at pointer entry; these are not actor-delivery tests. Default Rust 885 passed / 8 ignored; CPU-only 856 / 7; 22 public controls passed / 32 excluded. Only test code changed.

## 20. Hover sizing (T0926/927, D13, D31)

Select hover on omitted-width Text and on a content-sized El containing a short label. Compare each warm change with a cold ordinary declaration, checking actual measured growth, old and expanded hit edges and reversal. Exercise real headless pointer movement into, through the new edge and out of the expanded geometry. Keep local Text selection distinct from inherited paragraph or parent alignment.

**Results.** [Headless tests](../test/emerge_skia/text_alignment_test.exs) used the existing 160×64 fixture. The unstyled label missed x=159, then expanded to exactly 160 px with unchanged height and a click at (159,4). The wrapper grew 6 px in both dimensions and accepted a click on its new rim. Both matched plain declarations, reverted and expanded again. White glyph extents over blue include antialiasing here because the set of fully white pixels can change under fractional centering; the earlier tests retain their opaque-white threshold. Promote T0926/927. Six focused runs passed; default Rust 885 passed / 8 ignored; CPU-only 856 / 7; 25 public controls passed. No renderer changes.

## 21. Inherited numeric font weights (T0828, D13)

Register different real faces as 200 and 400 of one local family. Move a retained label between extra_light and regular parents with no local override. Compare against separate cold face controls, including pixels, advance, local clicks and a pinned old scene. Override locally, then remove the override and return.

**Results.** [Numeric registrations](../native/emerge_skia/src/tree/tests/font_publication.rs) used Lobster in the 200 slot and JetBrains Mono in 400 so fallback cannot hide a missed change. Each matched its own independent regular-only control in pixels and width. Moving the label, overriding, clearing and returning kept its attachment and changed its right pick boundary with the selected face. The old raster remained readable. Promote T0828. Default Rust 886 passed / 8 ignored; CPU-only 857 / 7; 21 public controls passed. No renderer changes.

## 22. Device units across effective declarations (T0983–985, D6, D31)

Compare actual scaled draws against ordinary 1× controls authored in device pixels. Cover nested literal bounds, asymmetric borders, radii, shadow offset/blur/spread, movement and scroll keys at 1.5×. Select hover/focus/press independently at 2×, checking styled typography and unscaled alpha, alignment and border style. At a controlled clock compare width, padding and translation keyframes including a loop boundary. Check local coordinates, since the identical raster alone cannot distinguish their units.

**Results.** [Effective unit comparisons](../native/emerge_skia/src/tree/tests/scale/units.rs) matched frames, full rasters and sampled inverse picks. A 5 px key produced 7.5 device px, while 50% produced 30 of 60. Each style and withdrawal matched ordinary 2× literal inputs. Width/padding/movement reached 80/16/18 device px on the finite terminal sample and reset to 40/8/6 on the loop boundary. Promote T0983–985. Default Rust 889 passed / 8 ignored; CPU-only 860 / 7; 46 public controls passed. No renderer changes. All 40 original Partial and 6 Gap entries in the layout/reflow section now have witnesses; Changed and Retired entries remain separate.

## 23. Runtime state across style and axis patches (T1009–1011, D5, D27)

Drive a real wheel and hover on a two-axis headless port. Change unrelated ink while retaining the axes, remove each axis, and check thumb thickness, scroll payloads and local clicks rather than pre-layout scratch fields. Separately withdraw and restore a hover style under a stationary pointer with enter/leave listeners still installed; require the correct pixels and only genuine boundary notifications.

**Results.** [The hovered port](../test/emerge_skia/scrolling_test.exs) kept a 7 px thick vertical thumb and (12,34) offsets through a color change. With x removed the panel still picked at y+34; removing y restored unshifted clicks and neither thumb. No duplicate progress callbacks. This tests installed state, not the old layout scratch before a disabled axis clears. [Style withdrawal](../test/emerge_skia/interaction_styles_test.exs) cleared blue on the first frame; reinstallation reselected it through the installed pointer path without a synthetic enter, leave or move. Hover follows actual cursor movement, not a click at another coordinate. Promote T1009–1011. Both tests passed six consecutive runs. Default Rust 889 passed / 8 ignored; CPU-only 860 / 7; 35 public controls passed. No renderer changes.

## 24. Label geometry after content edits (T1021/1022, D6, D13)

Patch only the nested Text of a centered 48 px slide label in a padded 400×200 Column and of an intrinsic label beside a Row follower. Check recentering, sibling displacement, ink, local clicks and cold frames. Include equal advances and undo. Use actual fonts rather than the old mock measurer; distinguish saturation of the padded offer from a stale width.

**Results.** [Label patches](../native/emerge_skia/src/tree/tests/text_align.rs) moved “Second slide notes” farther left than “Say intro here”, with the midpoint still x=200. Real 48 px text overflowed the viewport: the wrapper's full advance, not a cropped width, determines placement, but a point beyond the output does not pick it. The Row peer moved on `Value: a`→`Value: ab`, remained fixed on equal-advance `Value: ac`, and returned with the original pixels. Promote T1021/1022. Default Rust 891 passed / 8 ignored; CPU-only 862 / 7; 19 public controls passed. No renderer changes.

## 25. Editor proposals across publication (T1018/1019/1026–1029, D5, D28)

Check both editor kinds between publication preparation and installation. Hold the old endpoints and rasters, type before installation, distinguish a retained declaration and stale/matching echoes from actual replacement. Check single-line ink and multiline follower and picks through replacement and undo, including a callback from a stale endpoint. Verify focused versus blurred authority with public input. For T1027 distinguish a kept attribute block from a complete replacement missing tag 21: the latter cannot be assumed to mean keep under v11. Do not reproduce an obsolete private proposal counter.

**Results.** [Native publication checks](../native/emerge_skia/src/tree/tests/publication/proposals.rs) prepare replacement and undo ahead of installation. Old endpoints and pinned pixels stay usable, but input queued for a replaced endpoint does not overwrite its successor. At installation, single-line ink changes without moving the follower; a new LF doubles its y and moves the pick. Unchanged declarations and both echo ages preserve the prediction and cursor. For T1027, a kept block retains native text, as does a style replacement omitting text when the authored value was already empty. A complete replacement omitting a previously nonempty authored value means empty, not keep, per [v11](../guides/internals/emrg-format.md); public constructors always supply the value. [Blurred app replacement](../test/emerge_skia/single_line_edit_test.exs) survived two late echoes and refocus with no duplicate callback, six consecutive runs. Promote T1018/1019/1026–1029, not the old origin enum or proposal ID. Default Rust 894 passed / 8 ignored; CPU-only 865 / 7; 26 public controls passed. No renderer changes.

## 26. Visible Borders workload (T0002/0009–0014, D31)

Use the actual v11 Borders showcase fixture and its three shadow orbits. Select a scroll position from laid-out geometry, not an old offset. Move an earlier section by 400 px and require the same local sample regions. At fixed phases compare each animated region independently and require invariant nonblank painted detail inside the adjacent recipe. Exercise the checker with frozen, offscreen, partially frozen, blank and changed controls. Replace stale instructions for the deleted cache benchmark, not its convergence counters. This is a CPU coverage gate, not a timing run.

**Results.** [The 960×900 probe](../native/emerge_skia/src/tree/tests/motion/borders.rs) caught a false positive in the initial full-width sampling scheme: a neighboring shadow changed the center card's edge at its own 2400 ms reset. Insetting each horizontal sample by 32 px isolates the orbits. All three changed at 112 ms; exactly one returned to its original pixels at each of 2400, 2800 and 3400 ms. Growing an earlier section by 400 px moved the selected scroll by exactly 400 with unchanged local regions. Offscreen, frozen, changed-label and blank-recipe controls all failed the coverage predicate as intended. Promote T0002/0009–0014. Default Rust 895 passed / 8 ignored; CPU-only 866 / 7; 33 public controls passed, 32 excluded. No renderer changes.

## 27. Native color bytes and unknown names (T1050/1051, D3)

Check each historical named color with both gray spellings and asymmetric RGB/RGBA through native decoding and installed pixels. Keep straight authored bytes distinct from premultiplied surface bytes. `main`'s private `named_color` returned white for unrecognized names, whereas retained wire validation rejects them. Before treating that as a changed internal detail, check matched public background calls on both revisions, including the typed palette name `:sky`, the explicit palette helper, `:transparent` and an actual typo. Keep any unresolved public difference out of Witness.

**Results.** [Color swatches](../native/emerge_skia/src/tree/tests/colors.rs) verify the 15 recognized historical names, RGB `0xff8040ff` and straight `0xff8040c8` → raster `(200,100,50,200)`. Promote T1051 only. Default Rust 897 passed / 8 ignored; CPU-only 868 / 7; 44 targeted public controls passed. Full Mix seed 17 (four cases): first run one unrelated exact-coordinate failure at `independent_paint_test.exs:15` (y=6.0002899169921875 instead of 6); all four generated cases passed six focused runs and the full rerun passed 1,417, 48 excluded. No assertion, timeout or renderer change.

**T1050 remains Partial pending a policy decision.** Three runs per matching Elixir/NIF pair with [the 2×2 public probe](checkpoints/named-colors.exs) agreed within each revision. `Background.color(:unknown)` and `Background.color(:sky)` painted opaque white on `main@1807828`, but retained rejected the render with `unsupported named color`. `:transparent` painted white on main and transparent on retained. `:cyan`, `Emerge.UI.Color.color(:sky)` (0,188,255,255) and explicit RGBA agreed. The palette helper is distinct from a bare atom. This difference is visible to callers, not just an old helper default. Do not silently restore white fallback or lock the rejection into a parity test.

## 28. Resolve palette-only color names (T1050, D3)

The requested policy is strict rejection for unknown names and support for `:sky` if present in Tailwind. It is present: the project's `Color.color(:sky)` returns shade 400, `#00BCFF`. Preserve the existing renderer meanings for common names (e.g. `:cyan`) and `:transparent`. Resolve palette-only atoms at the shared native color reader so ordinary values, gradient stops, styles and animation inputs keep the named wire representation. Compare every added name with the Elixir palette, test rejection without losing accepted state, and re-run the public checkpoint against the rebuilt pair.

**Results.** [The native test](../native/emerge_skia/src/tree/tests/colors.rs) failed first with `unsupported named color sky`. The shared reader now accepts all 16 palette-only names, checked against [Elixir shade 400 and a mixed gradient roundtrip](../test/emerge_skia/gradient_test.exs). Rebuilding the matched NIF and rerunning the checkpoint gave `(0,188,255,255)` for both `:sky` and `color(:sky)`, unchanged cyan and transparent pixels, and explicit refusal of `:unknown`. A refused edit preserves the accepted encoding, raster and click. Promote T1050 under the approved rejection contract, not the historical white fallback. Default Rust 898 passed / 8 ignored; CPU-only 869 / 7; 45 targeted Mix checks and strict library Clippy passed.

## 29. Gradient shape and stop positions (T1075–1078/1083, D25)

Paint a 100×50 ordinary block with no radius, a uniform radius, and alternating 10/5 px corners. Compare every alpha to an opaque solid shape and every fully covered pixel to an unrounded gradient. Check the distinct corner arcs, central stop replacement, direction and very large angle reduction. Use the existing public gradient test helpers and real Skia pixels, not command tags.

**Results.** [The block gradient matrix](../test/emerge_skia/gradient_test.exs) matched solid alpha masks and unrounded interior colors at 0°, 90°, 135°, −450° and 1e300°. Alternating arcs cut away the two large-radius diagonally opposite samples while leaving visible ink in the other two. The middle changed from green to white, and reducing the angle before rendering gave identical bytes. Promote T1075–1078/1083. Default Rust 898 passed / 8 ignored; CPU-only 869 / 7; 23 Mix controls passed. No renderer changes.

## 30. Ordinary borders and shadow order (T1066–1070/1079–1082, D16, D25)

Extend the existing native edge coverage matrix with 1/2/3/4 and explicit 2/2/2/2 side widths. Compare the latter against a uniform rounded border; distinguish solid/dashed/dotted with actual painted spans and gaps. Recreate the 104×36 pill at (8,12), comparing 999 vs 18 px radii at every pixel with independent corner, stroke and center probes. On a standalone block show both outer and inner shadows at the fill boundary and verify their paint order by removing the fill and each shadow independently.

**Results.** [Border and shadow pixels](../native/emerge_skia/src/tree/tests/boundaries.rs) matched for uniform and explicitly equal sides in all styles; dots had more separated runs than dashes and solid had no gap. Pill pixels matched 18 px exactly, including the eight historical corner and tinted stroke probes. With both shadows authored in reverse order, the outside stayed red, the white fill hid the outer shadow, and the inset rim stayed blue over white. Promote T1066–1070/1079–1082. Default Rust 901 passed / 8 ignored; CPU-only 872 / 7; 27 Mix controls passed. No renderer changes.

## 31. Background leakage at fitted image edges (T1056–1058, D18, D22)

Recreate the direct 54×38 JPEG cover with 1.5 px translucent border and a nested 24×16 opaque bitmap in a 280×120 cover and 140×240 / 180×180 contain. Render dark and bright backdrops. Compare the historical inner band, straight edges and corner allowances, and both touching contain edges away from the letterbox. Require visible bitmap centers and changed letterbox pixels so empty or misplaced samples cannot pass.

**Results.** [The direct JPEG test](../test/emerge_skia/raster_images_test.exs) passes at the original 8/255 limit. Promote T1056 only. Default Rust 901 passed / 8 ignored; CPU-only 872 / 7; 40 image controls and full Mix 1,420 passed / 48 excluded with the rebuilt NIF. No renderer changes in this pass.

**T1057/1058 remain Partial pending discussion.** Three runs per matched checkout with [the public edge probe](checkpoints/image-border-bands.exs) reproduced a nested bitmap discrepancy. With a one-pixel translucent border on a rounded El and a 24×16 opaque child, changing only the parent background changed the border pixels. On `main@1807828`, all three bands had maximum RGB difference 0. Retained: cover had 771/780 samples above 8, peak 60 at local (0,113); the original test allowed at most two above 8 and peak 24. Contain had 76/76 and 102/102 right-edge samples at 15 (limit 8); mid-height left/right differences were 30/15 for all three boxes. Centers were green; both contain letterboxes showed the intended backgrounds. The discrepancy was also visible with inline PNGs. Keep bitmap sampling allowance, ancestor clipping and inverse hits separate per D22; no failing or weakened suite assertion committed.

## 32. Restore the seam-free borrowed bitmap edge (T1057/1058, D18, D22)

`main@1807828` uses `nearest_self_clip` (the host's **outer** box and radii) for an image with no padding, border or radius of its own. The retained sampler already expands a filled axis by one device pixel, but the borrowed rectangular and rounded masks are the **inner** shape plus half a pixel. Those masks cut off the overlap before the host paints its border. Restore the outer borrowed shape for actual bitmap samples only; retain the device-space limits, stationary ancestor clips, scrollports, letterboxing, vector bounds, own masks, hit geometry and layout. Share the already funded outer mask with the host backdrop rather than adding one per child. Check the original two-background limits before and after the change, plus both edges, parent and child click boundaries, strict clips, cold and retained paths. Re-run the matched public probe and suites.

**Results.** Before the repair the [public tests](../test/emerge_skia/raster_images_test.exs) failed with 771 cover samples over 8 and a 30-level change on the left contain edge. The [sampler](../native/emerge_skia/src/tree/paint/image.rs) now borrows the outer clip for loaded bitmaps. One direct-child flag in the existing draw topology selects the host mask without rescanning children. The mask is shared with any backdrop, within the two already priced per material. The destination allowance and sizing calculation did not change. Three rebuilt [probe](checkpoints/image-border-bands.exs) runs matched `main@1807828`: maximum difference **0** for all 780 cover and 76/102 contain samples. The tests also check the opposite contain edge and both letterboxes. A separate 64×64 check passed both fits at 0°, 90° and 180° with radii 0, 1 and 8.

[Native controls](../native/emerge_skia/src/tree/tests/images/fit_boundaries.rs) kept a 40×20 decode in a 42×22 frame through scrolling, changed backdrop, padding and undo. The edge paints bitmap ink but still picks the parent. The port stops both ink and hits; switching to SVG restores the exact inset. Default Rust 902 passed / 8 ignored; CPU-only 873 / 7; 86 public controls, strict library Clippy and the 20k-row content-edit heap gate passed. Full Mix 1,422 passed, 48 excluded. Promote T1057 and T1058.

## 33. Fractional bitmap hairline (T0288, D16, D22)

Recreate the solid green crop on a 51×35 inner rectangle at (13.5, 9.5). Exercise the nested frame with actual 1.5× rendering and independently authored device geometry at 1×. Share the existing JPEG band oracle, not the historical private draw machinery. Require the original maximum 8/255 inside the 1.5 px stroke, and verify actual image ink, frame edges and backdrop sensitivity with a missing-image control.

**Results.** [The shared fractional band](../test/emerge_skia/raster_images_test.exs) had maximum RGB change 240/255 without the image and 0/255 with the bitmap at both scales. The tinted stroke, green center and transparent exterior stayed distinct. The direct JPEG control retains its original limit. Default Rust 902 passed / 8 ignored; CPU-only 873 / 7; 54 public controls passed. Promote T0288. No renderer changes.

## 34. Centered image crops and hostile edge texels (T0266–270/272, D18, D23)

Check the shared `ImageFit::place` output against the original centered 640×420 fits in wide, tall and square slots to within 0.001 px, including fractional offsets. Separately render the original 8×4 red/green/blue bands in a 15×15 cover at (8,8), and transpose them. Verify the green-only crop with hostile texels immediately outside each edge and actual contain colors and letterboxes. Include fractional placement. Do not equate source crop, destination and uncut fit demand.

**Results.** [Placement](../native/emerge_skia/src/tree/paint/image.rs) matched at (0,0) and (8.25,12.75) for all six fit/shape pairs, including the 245×420 crop starting at x=197.5 for tall cover. [Red/green/blue PNGs](../test/emerge_skia/raster_images_test.exs) showed the two outside bands under contain, with clear letterboxes. Cover met the green-only crop limits along each edge at 8 and 8±0.25 px on both axes. Default Rust 903 passed / 8 ignored; CPU-only 874 / 7; 61 public controls passed. Promote T0266–270 and T0272. No renderer changes.

## 35. Restore paint scopes before the next sibling (T0249–251/257, T1119–1121, D16, D25)

Exercise a clipped oversized red child, a translated child, a half-alpha child and nested clip/turn/alpha on the left side of a Row. Check each pixel and inverse pick of the fixed opaque blue follower, as well as exposed space, the red child and the position where a leaked transform would put the follower. Include an actual plane change, not just a translated layout rectangle. Patch and undo on the same tree; compare against fresh output.

**Results.** [The Row matrix](../native/emerge_skia/src/tree/tests/boundaries.rs) kept every follower pixel blue with local clicks `(x−30,y)`. The preceding 30 px tile was clipped to 20 px, the translated tile started at x=10, and the half-alpha tile painted red 128/255. The quarter-turn clipped two rows at each end and returned inverse coordinates `(y+2,20−x)`; the gap, exposed space and undo all matched. Default Rust 904 passed / 8 ignored; CPU-only 875 / 7; 69 public controls passed. Promote T0249–251/257 and T1119–1121. No renderer changes.

## 36. Transparent shadow centers and stacking (T0262–265, T1113–1116, D16, D25)

Use real declared shadows. Check half-alpha gradient centers for both offsets, square/asymmetric radii, sharp/blurred edges, and exact blue/red stack order in premultiplied bytes. Pin the full interior and halo on square and rounded transparent boxes, including four-sided glow. Check a half-alpha white body and halo inside an active vertical port and a red body clipped by a non-nearest rounded ancestor while its translated shadow escapes. Test visible ink and picks rather than the retired instrumented draw path or a command enum.

**Results.** [Four native shadow checks](../native/emerge_skia/src/tree/tests/boundaries/shadows.rs) passed. Eight gradient cases retained center alpha 120–128, distinct stop colors and sharp-corner differences. Two half-alpha shadows produced alpha 192, with top/bottom channels 128/64 in either order. Centers exceeded 240 under transparent bodies. Halos appeared on all sides but never picked. The grandparent clipped the body at (1,1) without losing its half-alpha shadow at (110,50). Default Rust 908 passed / 8 ignored; CPU-only 879 / 7; 37 public controls passed. Promote T0262–265/1113–1116. No renderer changes.

## 37. Shadow reach beyond ordinary clips (T1146–1149, D25, D27)

Use Columns with real child clipping. Compare a translated blurred shadow beneath the white child with a shadow-only control through one and two ordinary boundaries. Bring the second clip inside the halo; require white ink and clicks to stop but the shadow to continue. Test a four-pixel spread inside actual ten-pixel padding over both a clear and an opaque parent, with a left-aligned and then a right-aligned child and undo. Probe outside the halo as well as inside.

**Results.** [The blurred shadow beyond each clip](../native/emerge_skia/src/tree/tests/boundaries/shadows.rs) matched a shadow-only control through the far edge of the viewport, while white ink and the child's target stopped. Both padded cases showed exactly four black pixels per straight edge between the white box and the untouched background, then restored on undo. The initial square-corner expectation at (6,6) was wrong: spread adds to the radius on both `main` and retained. The corrected test checks the straight bands and requires background at the rounded tip. Default Rust 910 passed / 8 ignored; CPU-only 881 / 7; 37 public controls passed. Promote T1146–1149. No renderer changes.

## 38. Installed scroll chrome and panel edges (T1071/1179–1182, D27)

Check 5→7→5 px tracks and thumbs on both axes with the historical ranges. Exercise actual out-of-range signed pixel proposals on a 50 px port, not invalid progress injected into a `View`. Require a 24 px minimum with a 5,000 px child and no travel on a shorter track. Render the rounded Interaction panel with true 132 px overflow, checking its top edge, right edge under the thumb, and cut corner at both ends of a scroll and on return.

**Results.** [The two-axis controls](../native/emerge_skia/src/tree/tests/scrolling/ranges.rs) check sealed thumb pixels, thumb hits and track-only hits. Only the hovered axis expanded to 7 px. Keys −123 and 9999 gave the 0 and 26 px endpoints, including with a 5,000 px child. A 10 px track kept a 10 px thumb without draggable travel. The rounded panel's top stayed light blue while the right probe switched between opaque thumb-over-panel and plain panel as the offset moved 0→132→0. Default Rust 913 passed / 8 ignored; CPU-only 884 / 7; 41 public controls passed. Promote T1071 and T1179–1182. No renderer changes.

## 39. Wrapped glow cards inside a vertical port (T1072/1073, D25, D27)

Recreate the six-card 980×360 panel and the 980×760 panel with two nested wrapped grids. Use actual 300×110 cards, measured wrapping, opaque panel fill, and the historical cyan, blue and combined dotted/inset probes. Compare outer glow on/off instead of accepting any nonzero alpha over the opaque panel. Scroll the last row, require the glow to move with it without becoming a hit, and check removal and restoration.

**Results.** [The two grid variants](../native/emerge_skia/src/tree/tests/scrolling/scopes.rs) passed all six historical pixel probes. With just the selected outer shadow removed the sample returned to `(35,35,55,255)`, including beside the retained inset; restoration changed a channel by more than six levels. The last glow moved 160 px with the wrapped content and never owned a click. Scrolling back restored the complete output. Default Rust 914 passed / 8 ignored; CPU-only 885 / 7; 64 public controls passed. Promote T1072/1073. No renderer changes.

## 40. Border and local behind masks (T1158–1160/1174, D25–27)

Check a square and rounded 100×50 vertical port before and after overflow. Isolate the red stroke from blue content and compare it with a standalone border across the full frame. Compare an otherwise empty rounded background with one rounded mask, including fractional edge coverage. For an oversized local behind on an asymmetrically bordered port compare ink and hits against the calculated inner shape, with an ordinary child control. No clip stack or command-count contract.

**Results.** [The mask controls](../native/emerge_skia/src/tree/tests/boundaries.rs) matched a single rounded silhouette byte for byte and verified the independent red stroke while the child moved 100 px and back. The behind matched every pixel and local pick of an ordinary 92×44 reference with inner radii 10/8/6/12. Default Rust 917 passed / 8 ignored; CPU-only 888 / 7; 36 public controls passed. Promote T1158–1160 and T1174. No renderer changes.

## 41. Text in a scroll port and a Nearby layer (T1171/1172, D13, D15, D26, D27)

T1171's historical fixture is a Column of two labels, despite the name. Verify both actual labels, different ink, scrolling through the edge and return. Also exercise the TextColumn variant with a shared left float, comparing exact glyph strips before/after scrolling. For a bare `Hi` in front of a 100×50 host, patch only the host's size of type, family and letter spacing. Compare pixels and advance to a directly styled ordinary Text with stationary host geometry.

**Results.** [The two line strips](../native/emerge_skia/src/tree/tests/document.rs) both contain distinct white ink; after 26 px of scroll the second strip replaced the first exactly. The float shifts both lines by 30 px (the document gap separates blocks vertically, not words horizontally). Scrollback restored the full output. [Nearby `Hi`](../native/emerge_skia/src/tree/tests/text_align.rs) changed ink at every step and matched the explicitly styled ordinary label, including the 24 px return. Default Rust 919 passed / 8 ignored; CPU-only 890 / 7; 33 public controls passed. Promote T1171/1172. No renderer changes.

## 42. Turned root content and slider endpoints (T1132–1134, D25–27)

Extend the existing full-surface root quarter-turn test to the historical 72 px front panel. Put a 96 px header, padded rounded shadowed port and 1,600 px child under fill wrappers in the 480×320 output. Verify independent inverse positions in the header and scrolling body. Recreate the −90° 180×38 slider at both endpoints, center and return. Check track/fill and thumb ink against the known 156 px travel, navigation geometry and local coordinates.

**Results.** [The root matrix](../native/emerge_skia/src/tree/tests/transforms.rs) passed both directions with 72×72, 40×40 and 40×24 front panels. Scrolling the nested green content 1,296 px changed its inverse coordinate without moving the red header, panel inset or their pixels. [The Slider](../native/emerge_skia/src/tree/tests/slider.rs) retained a 12 px leading inset and 156 px travel. All 228 center-line pixels and inverse listener points matched for thumb centers y=192/114/36/192. Default Rust 921 passed / 8 ignored; CPU-only 892 / 7; 32 public controls passed. Promote T1132–1134. No renderer changes.

## 43. Camera with six live sliders (T1041, D1, D5, D26)

Recreate the 800×600 video leaf behind top/bottom Nearby with six distinct 300×24 sliders and three static markers. Install real frames through the registry. Check a clean refresh and a media-only handoff share the drawing while video pixels change, all overlay pixels stay fixed and pinned samples replay. Shorten only the third slider by five and grow its filled reach by seven through declarations rather than overwriting layout frames. Verify changed bounds and picks, unaffected peers, real retained pass trace and a further media handoff. This tests live composition, not the old 22 cache entries or hardware DMA-BUF import.

**Results.** [The console](../native/emerge_skia/src/tree/tests/warm_panel.rs) shared its sealed drawing on clean refresh with an empty trace. Both feed transitions changed every exposed pixel in rows 80–359 and none outside. After the edit only the third control, its parts and two ancestors ran passes. Travel shrank 280→275, thumb center moved x=220→227 and x=338 stopped picking. The pinned initial sample replayed exactly. Default Rust 922 passed / 8 ignored; CPU-only 893 / 7; 30 public controls passed. Promote T1041. No renderer changes.

## 44. Multicolor SVG cover and tiling (T0276–281, D18, D20)

Check the red/green 8×4 source cropped to 4×4. Use the original four-color 2×2 source in one frame as a tiled background, a white template and untinted cover; compare every output pixel to literal colors. Verify the supported surface before claiming tinted repeat or raster template behavior: `image_fit/1` permits only contain and cover, `Background.image/2` tiles but has no tint, and native template colors require an SVG leaf. Do not invent a hidden command to test unsupported combinations.

**Results.** [The two public controls](../test/emerge_skia/svg_pictures_test.exs) matched all 16 cropped and 192 shared-source pixels. The white template did not recolor the original or its 16 tiles. Promote T0276–278. T0279–281 stay Partial: no tinted repeat declaration, and `image/2` rejects `Svg.color/1` ([DSL control](../test/emerge/ui_test.exs)). SVG compositing is not a raster-tint or no-layer profile. Default Rust 922 passed / 8 ignored; CPU-only 893 / 7; 157 public controls passed. No renderer changes.

## 45. Independent border sides and asymmetric corners (T0293–297, D25)

Extend the translucent square ring matrix to each single edge and a four-pixel stroke. On an inset rectangle, check a 12 px top-left radius alongside three square corners for border, inset and outer shadow. Check the original top-right arc probe for a 4/1/4/1 rounded stroke and verify all styles leave exterior and interior clear without accepting a blank edge.

**Results.** [The boundary suite](../native/emerge_skia/src/tree/tests/boundaries.rs) passed all 20 tests. Nine side sets × three patterns preserved single coverage on square rings. The asymmetric stroke and both shadows left only the rounded tip clear. The 4/1 junction held the original ≥96 alpha threshold, and solid, dashed and dotted strokes all produced ink on every side without crossing the box or filling its center. Default Rust 924 passed / 8 ignored; CPU-only 895 / 7; 42 public controls passed. Promote T0293–297. No renderer changes.

## 46. Gradient policy and malformed paints (T0301/302, D16)

Render a narrow vertical four-stop gradient over a protected white stroke. Inspect both real pre-threshold Gray8 planes. White eligibility must follow source alpha and black occlusion must leave its complement, including intermediate stops. Compare with the transparent RGBA control and independently chosen stop samples. Reject empty, singleton, invalid angle and truncated native gradients on initial upload and replacement. Check accepted bytes, drawing and picks survive and a legal successor installs.

**Results.** [The two native regressions](../native/emerge_skia/src/tree/tests/grayscale.rs) compared all 301 samples for both `[0,128,255,255]` and `[255,32,192,0]`. Both [policy planes](../native/emerge_skia/src/tree/paint/grayscale.rs) agreed within one level of RGBA alpha or its complement, within two of authored stops. All five malformed inputs rejected before initial mount and on replacement; a valid 90° edit then repainted. Default Rust 926 passed / 8 ignored; CPU-only 897 / 7; 32 public controls passed. Promote T0301/302. Test-only plane access; no renderer changes.

## 47. Warm inline decoration edits and sampled insets (T0303/811, D14, D31)

Recreate the 180 px Paragraph padded 20 px with a wrapped El. Change shadow offset and border color together and independently, require cold pixel equality, stable fragments, and real drawing reuse on each clean repeat. Then sample the 100 ms loop of opacity in the fill, asymmetric radius and shadow translation, with and without a 1→6 px border width. Compare fragment geometry and complete pixels to literal cold declarations through reset and check that only sampled border width causes paragraph reflow.

**Results.** [The two continuation tests](../native/emerge_skia/src/tree/tests/prose/decoration.rs) matched independent cold drawings after combined and isolated edits and on undo. Repeats reused pixels; no patch rewrapped the words. All twelve loop samples matched literal controls including every fragment and 100/125 ms reset/repeat. Only the changing width reflowed the paragraph. Pinned initial frames replayed unchanged. Default Rust 928 passed / 8 ignored; CPU-only 899 / 7; 47 public controls passed. Promote T0303/811. No renderer changes.

## 48. Inherited text color and middle-stop edits (T0764/765/810, D1, D13, D31)

Sample the 160×64 red-to-blue font loop for ordinary and front-mounted `Inherited`, plus a wrapped Paragraph. Check pixels against static intermediate colors, stable frames and fragments, no layout work and return to red. For Text background and font gradients separately replace only the middle stop, reject a malformed follow-up and undo. Require real ink changes and stable glyph geometry, not an old layout-cache counter.

**Results.** [The color matrix](../native/emerge_skia/src/tree/tests/colors.rs) matched literal 191/64, 128/128, 64/191 and 255/0 red/blue frames for all three sites. Every label kept its frame, the Paragraph kept its two-line fragments, and the original scene remained red. Green→white→green changed both gradient sites independently; malformed replacements preserved the accepted tree and ink. No Measure, Flow, Place or Reflow visits. Default Rust 930 passed / 8 ignored; CPU-only 901 / 7; 29 public controls passed. Promote T0764/765/810. No renderer changes.

## 49. Shadow samples, scroll and text edits (T0762/763/766/776, D1, D31)

The existing 120×64 loop already checks 25 ms against literal offset (3,−9), pinned pixels and no layout. Strengthen its 100×64 scroll variant with local picks after 24 px and a second scroll/sample. Isolate a static `Hello` shadow change in a Column, and the same change beside the parent pulse. Distinguish storage growth on initial addition from a fitting shadow edit. Require the child alone to change visible pixels relative to an otherwise identical parent sample; use measured pass traces before crediting no-layout cases.

**Results.** [The material tests](../native/emerge_skia/src/tree/tests/motion/materials.rs) matched ordinary cold pixels. Scroll offsets 24/51/0 yielded local y=32/59/8 under a fixed y=8 pointer at 25/50/100 ms, with no layout and unchanged pinned samples. The isolated 5 px and combined 7 px text shadows each changed ink versus the same parent phase without the edit. The combined case restored the child at 125 ms with the parent again at (3,−9).

**Scope of the no-layout result.** The first addition to a fixture with no child shadow ran layout when growing storage, even though its geometry was unchanged. Do not promise otherwise. Fitting edits, including removal and absent→present restoration in the funded workspace, ran no Measure, Flow, Place or Reflow in either fixture. This is the [D4](../guides/internals/retained-decisions.md#d4-reserve-before-committing) distinction between provisioning and fitting updates. Promote T0762/763 and T0766/776 for the fitting contract. Default Rust 930 passed / 8 ignored; CPU-only 901 / 7; 36 public controls passed. No renderer changes.

## 50. Border-box offers and intrinsic charges (T0734–738/740, D6)

Patch a 200×100 host through uniform, padded and independent sides; check the filled child's four boundaries and local clicks. Compare a natural `Hello` El and `Hi`/`Lo` Row with separately measured labels plus each inset and the gap. Reproduce the fixed child inside a padded content wrapper with omitted and explicit content dimensions in Row/Column, two fixed sizes and 1×/1.5×/2×. Vary the descendant label from empty to overflowing and back while checking the sibling boundary on warm and repeated frames.

**Results.** [The inset and overflow matrix](../native/emerge_skia/src/tree/tests/el_child/border_box.rs) checked all 20,000 pixel centers per fill configuration. Width×height reached 190×90, 170×70, 188×92 and 182×82 at the specified origins. Both natural sizes matched independent text metrics and cold output. Across 24 wrapper configurations the long label really exceeded its parent; the sibling kept its exact position and local click, and repeat frames ran zero passes. Promote T0734–738/740. Default Rust 933 passed / 8 ignored; CPU-only 904 / 7; 20 public controls passed. No renderer changes.

**Checkpoint.** Passes 40–50 added 35 witnesses, bringing the campaign to 183 of 504. Full Mix after the public changes: 1,426 passed (15 doctests, 1,411 tests), 48 excluded, seed 17 with four concurrent cases. All 11 passes were test and audit changes only.

## 51. Shared color payloads at native ingress (T0648–650, D3, D31)

Exercise mixed RGB, translucent RGBA and named stops at −450° through ordinary and sparse hover/focus/down declarations. Compare selected pixels to explicit straight colors at 270°. Keep the outer EMRG framing valid while cutting every prefix of each color field (background, border, font, shadow and SVG), including dormant styles. Check nested gradients, huge and short counts, invalid tags, trailing bytes, nonfinite and extreme finite angles. Require identical atomic refusal on live and detached paths followed by a valid edit.

**Results.** [The native matrix](../native/emerge_skia/src/tree/tests/attribute_table/gradients.rs) refused every truncated field, nested paint, invalid count, nonfinite angle and trailing byte on both ingresses across all 20 slot/state combinations. A legal successor including `f64::MAX` survived byte for byte. All three live selections matched the ordinary 270° control (center `[2,3,3,128]`) and cleared on withdrawal. Use a sealed live scene for this comparison: the detached Raster helper's previous pixels are not an installed live reader across a publisher workspace swap. Default Rust 935 passed / 8 ignored; CPU-only 906 / 7; 82 public controls passed. Promote T0648–650. No renderer changes.

## 52. Nested decorative declarations on a live target (T0625–628/630/647, D3, D31)

Patch actual headless declarations while selected; compare full output against ordinary decorations and verify retreat. Exercise the historical spacing, rules, bold italic type, alignment, four widths, dashed rim, radius, alpha and named shadows, including the stacked variant. Check focused alpha combined with pressed translation and shadow, and an SVG tint change with unchanged source. Include a solid→dormant gradient edit on the actual live session to check that no prior pixels leak after workspace replacement.

**Results.** [The dispatcher controls](../test/emerge_skia/interaction_styles_test.exs) matched each static declaration, including withdrawal, changing the SVG tint to `[1,2,3,255]`, focused red at alpha 64 and replacement of a selected pressed translation. Install a down style **before** pressing: a new declaration does not retroactively capture an earlier press. The real live session cleared the complete gradient on the dormant edit and restored it under the pointer. All 14 style tests passed six consecutive runs. Default Rust 935 passed / 8 ignored; CPU-only 906 / 7; 85 public controls passed. Promote T0625–628/630/647. No renderer changes.

## 53. Length animation ingress (T0454/621, D3, D31)

Extend the existing cap/floor checks to the original two identical bounded keyframes as well as either order against a literal. For a 40 px→fill animation beside a fill peer, refuse invalid once, finite and looping durations, bad repeat counts and incomplete payloads on full and sparse live/detached paths. Include legal repeat controls and prove an installed clock continues to allocate the right pixels after the refusals.

**Results.** [The sidebar controls](../native/emerge_skia/src/tree/tests/motion/sidebar.rs) rejected all 12 double-bound rows in addition to the prior mixed-row and change checks. The 23 invalid timing combinations could neither start nor displace a length track. Counts 1, 2 and `u32::MAX` and a legal loop passed; the original single cycle kept the exact 40→170→300 px split and retired after observation. Default Rust 936 passed / 8 ignored; CPU-only 907 / 7; 62 public controls passed. Promote T0454/621. No renderer changes.

## 54. All element-kind bytes (T0656, D3)

Mount all fourteen independently numbered kinds, including a properly formed Slider and actual Image/Video declarations. Require live and detached shape agreement and exact roundtrip. Check the other 242 byte values on both full input and sparse replacement without changing the prior target.

**Results.** [The tag sweep](../native/emerge_skia/src/tree/tests/attribute_table.rs) verified 14 live/detached roundtrips and rejected 242 unassigned tags on both mount and sparse edit without replacing a WrappedColumn. Default Rust 937 passed / 8 ignored; CPU-only 908 / 7; 57 public controls passed. Promote T0656. No renderer changes.

## 55. Two-axis proposals, chrome and wheel precedence (T0612/661–664/126–129, D3, D27)

Distinguish native 12/34 pixel proposals from fractional controller keys and reject values beyond both ends atomically. Move the actual pointer from horizontal thumb to vertical and away; withdraw axes and check the same locations for clicks and no phantom hover. Exercise 30/25 px wheel movement, no-ops and ±500 clamping. In nested biaxial ports send each component into an interior, then a blocked leading or trailing edge. Compare exact callbacks, cold frames and local picks. The archived directional matchers route a whole component to the first port able to move; verify the next delta at the limit, not a new within-delta overshoot policy.

**Results.** [The native pair](../native/emerge_skia/src/tree/tests/scrolling/ranges.rs) mapped pixels to (12,34) and fractions to (20,35); all eight invalid edits preserved wire, offsets and inverse picks. [Real wheels and thumb switches](../test/emerge_skia/scrolling_test.exs) reached (30,25), (80,70) and (0,0) with no zero-delta callbacks. Six nested diagonal/axial inputs matched independent cold declarations, including two recipients in one turn and one combined outer update. The 14 scrolling tests passed six consecutive runs. Default Rust 938 passed / 8 ignored; CPU-only 909 / 7; 36 public controls passed. Promote T0126–129/612/661–664. No renderer changes.

## 56. Pressed paint and release ownership (T0037–041/060–063, D5, D28)

Co-locate the down and up listeners, click, button press and down style. Verify ordered callbacks at distinct local coordinates, visual clearing inside, outside, on boundary departure and blur. Replace the captured source while held, and pan on a clickable port before release. Check one targeted up independent of activation, no inherited click and a clean next press. Include the style-only and press-only subsets, not the old private tracker actions.

**Results.** [The installed mouse cases](../test/emerge_skia/mouse_listeners_test.exs) delivered down at (10,5), then up, click at (12,6) and one press in order. Release elsewhere, movement away and blur each restored red. Replacing A by B under capture delivered only B's up; a subsequent tap activated B normally. A 30px horizontal pan to the edge suppressed click, not up. Standalone style and press-only controls also cleared exactly. All ten mouse tests passed six consecutive runs. Default Rust 938 passed / 8 ignored; CPU-only 909 / 7; 43 public controls passed. Promote T0037–041/060–063. No renderer changes.

## 57. Locked pan and swipe axes (T0065–066/072–074, D25, D28)

Activate horizontal movement from (50,50) on a plain x port and quarter-turned y port. Read the actual fraction and compare each 15px delta with an ordinary control before release. Finish at a boundary to avoid measuring momentum. For swipes, lock horizontally, release straight, with larger vertical drift or after reversing to a short horizontal distance. Require up before the directional payload, no competing down swipe or click, then a clean tap.

**Results.** [The installed gestures](../test/emerge_skia/scroll_inputs_test.exs) changed progress from 50% to 65/80/100% horizontally and 35/20/0% on the +90° local vertical axis. Each frame matched the static target; neither pan clicked. Unlike the historical internal promotion action, the first accepting sample already moves the port. From (10,10) the releases at (35,10) and (30,48) emitted up then right with exact endpoints, (18,40) emitted up only. All three passed six consecutive runs. Default Rust 938 passed / 8 ignored; CPU-only 909 / 7; 46 public controls passed. Promote T0065–066/072–074. No renderer changes.

## 58. Warm listener paths and transparent ink (T0017–020, D1, D5, D16, D26)

Edit root listeners over 32 nested edges, then a descendant and a separate escaping Nearby without disturbing the other branches. Compare installed down and click winners and local points to a fresh mount and a pinned old reader. Inspect actual layer passes rather than obsolete registry counts. Distinguish zero-opacity input from ordinary clipped overflow and a completely culled listener.

**Results.** [The route probes](../native/emerge_skia/src/tree/tests/nearby/listeners.rs) observed Hit-only Compose on exactly the edited path (1, 2, 3 or 33 layers), including undo. Removing and restoring the last listener rebuilt the deep path without touching its siblings. Down-only ordinary children defer click to a clickable parent; the escaping right panel blocks that fallback. Warm, fresh and pinned readers distinguished those routes. Alpha zero retained the first 60px of an 80px target; translating it entirely outside the clip removed all hits even when opaque. Default Rust 940 passed / 8 ignored; CPU-only 911 / 7; 29 public controls passed. Promote T0017–020. No renderer changes.

## 59. Rotated root and front wrappers (T0035/048–049/051–052, D5, D25, D26)

Recreate the 480×320 quarter-turned root with clipped front menu and probe its 40px box and both sides of the physical edge. Put an empty blocker, interactive overlay with passive child, then passive wrappers around a smaller target over a live move listener. Check moves, local coordinates, hover pixels and uncovered recovery. Keep cursor assertions separate from headless evidence.

**Results.** [The pointer checks](../test/emerge_skia/mouse_listeners_test.exs) found the turned menu at (460,20) and (440.5,39.5) and the blue page just beyond both edges. A passive front prevented move delivery. A real listener won directly, through a passive child and inside two passive wrappers (50,30 → 10,5), with green hover restored to plain red on exit. All five passed six consecutive runs. Default Rust 940 passed / 8 ignored; CPU-only 911 / 7; 34 public controls passed. Promote T0035/049/051–052; T0048 still needs default-cursor evidence. No renderer changes.

## 60. Boundary-only hover and the actual Wayland cursor (T0026–031/048/054/056, D5, D26)

Exercise event-only enter/leave through a passive child and repeated crossings. For cursor evidence use the private Wayland socket, not a headless raster: supply a unique default Xcursor, observe the committed cursor surface, serial and hotspot, and verify the selection persists across moves and styling. Distinguish plain empty blockers, covered and uncovered listeners, and an initially missed front panel growing into the pointer. Pair with §19's exact fixed-clock boundary matrix. Do not equate server cursor persistence with a per-motion internal action or claim physical desktop coverage.

**Results.** [The private peer](../native/emerge_skia/tests/wayland_input_peer.c) saw the [test theme's](../scripts/test-wayland-input.exs) actual 4×4 SHM image, marker pixel, (2,1) hotspot and enter serial. An xdg ping/pong ordered each check. Changing only the marker produced `CURSOR OTHER` and failed just this test. [Three full socket runs](../test/emerge_skia/wayland_input_protocol_test.exs) passed 18/18 each. The selected default persisted through passive-child motion, enter/leave styling, an empty barrier and the uncovered paper, style alone, and x=55/70 changing from misses to panel-local 47/62. This is the compositor-visible equivalent, not re-emission on each move; §19 covers the precise animated boundaries and discarded samples. [Enter/leave and leave-only controls](../test/emerge_skia/mouse_listeners_test.exs) passed six consecutive runs without extra frames. Default Rust 940 passed / 8 ignored; CPU-only 911 / 7; 41 public controls passed, 32 excluded. Promote T0026–031/048/054/056. No renderer changes.

## 61. Bitmap opacity versus overlapping draws (T0254–255, D16)

Recreate the white 1×1 source in an 8×8 cover slot, then overlap that bitmap with a solid in both paint orders. Check every pixel against isolated composition, including the intersection on transparent and opaque backgrounds. Require one direct sample and no layer for the bitmap alone per D16, but a single bounded layer for either ordering of the pair. Keep the single non-bitmap profile question separate.

**Results.** [The overlap probe](../native/emerge_skia/src/tree/paint/opacity/tests.rs) matched isolated bytes on transparent and blue backgrounds. The 1×1 source drew once without a layer alone. Both ordered pairs produced exactly one layer bounded by (1,1)–(15,13), overlap alpha 128 and the top color, not two separately faded draws. Default Rust 941 passed / 8 ignored; CPU-only 912 / 7; 54 public controls passed. Promote T0254–255 under D16, not the superseded mandatory bitmap layer. No renderer changes.

## 62. Synthetic overhang and exact fallback (T0261, D13)

Both catalogs try an exact default variant before synthesizing the requested regular. The historical 700 italic label alone therefore need not use synthesis. Register Lobster regular alone, compare `Asset Fonts 123` at 22px in 700 italic and 600 italic, and prove which actual strike is synthetic. Measure independent Skia advance and bounds and compare the run, natural frame and click extent. Include restoration and old-reader checks.

**Results.** [The strike and hit test](../native/emerge_skia/src/tree/tests/font_publication.rs) found exact Inter 700 italic (170.5752 advance, 171.5752 width including left overhang), then synthetic Lobster 600 italic with emboldening and −0.25 skew (129.62444 advance, 134.31639 width). Nontransparent pixels beyond the synthetic advance, both extended click edges, restoration and pinned replay passed. Default Rust 942 passed / 8 ignored; CPU-only 913 / 7; 19 public controls passed. Promote T0261. No renderer changes. The full Mix checkpoint after §60 passed 1,444 including 15 doctests, 48 excluded (seed 17, four cases).

## 63. Fading individual primitives (T0252–253/256, D16)

The archived tests explicitly required zero alpha layers for a rounded rectangle, a text run and a half-clipped red rectangle. Unlike the bitmap case, D16 does not explicitly retire those checks. Measure actual replay from complete declarations at 1, 0.5 and 0 opacity, not just delimiters in a synthetic command list. Check the surviving ink against the opaque reference, the clip, click geometry, and the number and bounds of group layers. Investigate any divergence before changing the renderer or promotion status.

**Results.** [The native controls](../native/emerge_skia/src/tree/tests/boundaries.rs) verified alpha, clipped pixels, inverse clicks and layer bounds. `cargo test --offline tests::boundaries::a_single -- --nocapture` measured zero layers at 0 and 1, but **one** at 0.5 for each of the 24×12 rounded fill (25×13 bound), 16px `alpha text` run (75×18) and clipped red rectangle (9×17). These are Skia layer requests and bounds, not allocation sizes or measured latency. `main@1807828`'s old single-primitive profile asserts zero in each case. Its primitive path and its paint-layer content path are different; this does not establish a slowdown on the same public workload.

[The public control](checkpoints/primitive-opacity.exs) (`mix run --no-compile plans/checkpoints/primitive-opacity.exs`, use the absolute script path in each matched checkout) gave the same statistics three times per revision. Element opacity matched fading the completed opaque raster once in all four cases. Applying half alpha to the paint instead differed by at most one channel level for plain text and a rounded fill, zero for the clipped fill. For `WWWWW` at −8px letter spacing, the latter technique raised peak alpha **128 → 191**, affecting 579 channel values by more than one level. A single glyph command does not imply non-overlapping ink. Both tests guard the correct semantics without requiring the extra layer. Default Rust 944 passed / 8 ignored; CPU-only 915 / 7; 30 public controls passed. No renderer changes. See §64 for the disposition of the zero-layer checks.

## 64. Defer drawing optimizations

Leave rendering unchanged. Keep correctness checks active and record outstanding drawing-performance requirements separately, without treating deferral as evidence that they pass. Continue the audit with input and other behavior independent of future drawing work.

**Decision.** Defer direct-opacity fast paths, layer-elision benchmarks and similar drawing optimizations to the planned multi-layer rendering work. T0252, T0253 and T0256 remain Partial only for their zero-layer assertions. Keep §63's pixel, overlap, clip and hit controls as constraints on any future design. This does not select a permanent isolation strategy or change D16. At deferral, 3 of 266 partial cases are parked for this reason.

## 65. Key routing and unfocused traversal (T0083–084/090/092, D28)

Exercise a single focused Space declaration with down, up and completion together, including repeats, unarmed releases and a focus change. Start Tab in both directions without an initial stop, cycle three owners and wrap; include every Shift/Ctrl/Alt/Meta combination and use ordered callbacks and selected pixels rather than private matcher counts. Investigate Enter separately because the historical matcher served both buttons and multiline editing.

**Results.** [The focused-key controls](../test/emerge_skia/focused_keys_test.exs) delivered repeated downs, a single up before completion, no early activation, and no completion transferred to the second owner. Tab selected 0→1→2→0, Shift+Tab 2→1→0→2. The other fourteen modifier sets neither moved focus nor changed the selected ink. Eleven tests passed six consecutive runs. Default Rust 944 passed / 8 ignored; CPU-only 915 / 7; 36 public controls passed. Promote T0083–084/090/092. No renderer changes.

## 66. Window focus loss (T0123–125, D5, D28)

Send focus true and false more than once, first without a focused target and then with a button holding Space and a pointer press. Verify one blur, no stuck style, cancellation of both activations and no implicit refocus. Reacquire by Tab and use fresh presses to check delivery resumes. Distinguish application focus from window focus.

**Results.** [The focus-loss test](../test/emerge_skia/focused_keys_test.exs) distinguished idle red, focused green and pressed blue. Blur restored the idle raster and sent exactly one notification. Repeated focus transitions without a focused target did not notify, and neither a stale button release nor a stale Space completion activated the refocused owner. Fresh Space and pointer activations succeeded. Six focused runs passed. Default Rust 944 passed / 8 ignored; CPU-only 915 / 7; 49 public controls passed. Promote T0123–125. No renderer changes.

## 67. Editor input boundaries (T0093–096/103, D2, D28)

Prove cut/paste requires Ctrl or Meta, including Meta+Alt cut, and distinguish command keys from Ctrl/Meta-suppressed text commits. Exercise forward and backward deletion around a Unicode caret. Prime primary selection, miss just outside the field and deliver a release inside before a real middle press. Replace a selected editor under an active mouse drag, then check stale motion and release cannot select or edit its successor. Use ordered change messages and actual selection pixels.

**Results.** [The installed editor tests](../test/emerge_skia/single_line_selection_test.exs) round-tripped `A猫🙂B` through both shortcut families, blocked modified commits, and distinguished `A猫é🙂B` → `A猫éB` → `A猫B`. Only middle press inside pasted `BC` once. The replacement kept `fresh!` after stale drag/release. An early fresh drag selected `fresh` before `!` was installed, leaving `Z!`; waiting for the sixth scalar's displayed caret before dragging produced `Z` on all 16 focused runs. Default Rust 944 passed / 8 ignored; CPU-only 915 / 7; 34 public controls passed. Promote T0093–096/103. No renderer changes.

## 68. Clipped virtual key (T0108, D27–28)

Put a 40px text key at y=100 inside a 120×60 port with 180px of content. Keep its unscrolled position inside the output so the viewport cannot account for misses. Click that point before reveal, scroll by 100px, then withdraw again. Require the hidden presses to behave as blank space while a visible press changes key ink, commits exactly once and preserves the focused editor.

**Results.** [The installed virtual key](../test/emerge_skia/virtual_keys_test.exs) missed at y=142 before and after the round trip, blurring the editor without committing text. At 100/120 progress it was blue at y=40, pressed red, returned blue, delivered one raw commit and one `a` edit with no blur. Final ordinary input produced `a!`. Six focused runs passed. Default Rust 944 passed / 8 ignored; CPU-only 915 / 7; 41 public controls passed. Promote T0108. No renderer changes.

## 69. Moving and turned mouse targets (T0107/109–110, D5, D25, D27)

Use a private Wayland pointer on a nested target before and after scrolling, translating or quarter-turning it. Compare coordinates at a newly covered point with a point inside only the old box. Verify stationary leave/enter at installation, no invented movement, updated hover ink and the actual default cursor on hits and misses. Exercise undo in the same window.

**Results.** [The private peer](../native/emerge_skia/tests/wayland_input_peer.c) now accepts an optional second motion coordinate. [The window test](../test/emerge_skia/wayland_input_protocol_test.exs) found the old (12,36) hit gone and (34,18) mapping to (34,6), (6,6) or (14,4), respectively. Stationary leave used the old origin, stationary entry the new one. The y=12 raster probe showed white/red/green and cursor checks rejected extra moves. Four private runs of 19 passed. Default Rust 944 passed / 8 ignored; CPU-only 915 / 7; 45 public controls passed. Promote T0107/109–110. No renderer changes.

## 70. Nested turned thumb (T0106/111–114/121, D5, D27)

Rotate a live scrollport inside an already scrolled parent with a competing click listener. Verify idle and enlarged thumb pixels, actual cursor and leave. Compare offset thumb grip against centering a track press, drag out of the port, release outside and prove ordinary motion no longer scrolls. Contrast a content click and check neither chrome path activates the listener.

**Results.** [The private window](../test/emerge_skia/wayland_input_protocol_test.exs) placed the inner right edge at screen y=18 after 60px outer scroll and a quarter turn. Row 12 switched blue → green → blue as the 5px thumb widened to 7px and retreated. Content clicked locally at (19,22); a thumb grip 6px from its end tracked 25% → 50% → 75%, while the same x on the bare track centered it at 10%, then dragged to 50%. Outside releases stopped capture. The default cursor stayed selected, with no outer scroll or stray clicks. Four private runs of 20 passed. Default Rust 944 passed / 8 ignored; CPU-only 915 / 7; 51 public controls passed. Promote T0106/111–114/121. No renderer changes.

## 71. Configure, resize and cursor (T0104, D1)

Send a real xdg-toplevel configure from the private peer. Check resize notification separately from the dimensions of the committed buffer, a newly exposed click and a still-default cursor. Shrink back and check the new boundary again. Pair this 1× round trip with the existing fractional configure/held-install stage control, not a reconstruction of retired tree messages.

**Results.** [The private peer](../native/emerge_skia/tests/wayland_input_peer.c) reported actual SHM dimensions after 96×48 → 144×72 → 96×48. [The window test](../test/emerge_skia/wayland_input_protocol_test.exs) checked both 1× notifications, right/left/right clicks at (60,24), the bottom-right pixel's local click in both sizes and the actual default cursor. [The fractional configure control](../test/emerge_skia/stage_isolation_test.exs) covers 101×75 at 1× → 152×113 at 1.5× and the old/new click mapping separately; not rerun here. Three final private runs of 21 passed. Default Rust 944 passed / 8 ignored; CPU-only 915 / 7; 43 public controls passed. Promote T0104. No renderer changes.

## 72. Enter modifier policy (T0091, D28)

Compare historical `KeyEnterPressNoCtrlAltMeta` consumers with installed multiline, ordinary button and explicit Shift+Enter binding paths. Exercise all 16 modifier combinations on each and guard key-release silence. Do not settle or change button precedence by accident: isolate the divergent observation from assertions on the shared behavior. Check the historical source for both the matcher and actions, not just the test name.

**Shared behavior.** [The focused test](../test/emerge_skia/focused_keys_test.exs) blocks all 14 combinations containing Ctrl, Alt or Meta for both default actions, including releases. Plain Enter activates the button once. The multiline value progresses `A` → `A\n` → `A\n\n` on plain and shifted Enter. Focus changes delimit the callback stream. Six focused runs passed; default Rust 944 passed / 8 ignored; CPU-only 915 / 7; 37 public controls passed.

**Decision needed; T0091 stays Partial.** `main@1807828`'s `events/registry_builder.rs` uses the matcher at lines 2629, 8369 and 8475 for both newline and ordinary focused `on_press`. Its precedence table (6360–6390) places ordinary button defaults before key bindings. Shift alone passes the matcher. Retained [keyboard dispatch](../native/emerge_skia/src/session/dispatch/keyboard.rs) instead requires `mods == 0` for default activation. A separate headless probe ran all 16 combinations six times on each of two buttons: `Event.on_press(:activate)` alone, then also `Event.on_key_down([key: :enter, mods: [:shift]], :shortcut)`. After each Enter press/release, an independent Space binding delimited the actions. Plain Enter emitted only `:activate`; Shift+Enter emitted nothing without a binding and only `:shortcut` with one. No other combination emitted either action. That is a real policy difference, not an editor failure. Restoring the old matcher ahead of ordinary bindings would take this explicit shortcut away. No production changes or assertion fixing either button policy in place.

**Checkpoint through §72.** Full Mix seed 17 with four concurrent cases: 1,453 passed (15 doctests, 1,438 tests), 48 excluded. The private Wayland suite passed 21/21 separately. §§65–71 added 23 witnesses; 775 witnessed, 243 Partial (98 Behavior, 145 Mixed), zero Gap. T0091 is the only remaining Partial in listeners/gestures. The three opacity performance cases remain deferred to multi-layer drawing.

## 73. Unbound Shift+Enter activation (T0091, D28)

Restore focused button activation on Shift+Enter only when the installed button has no matching shortcut. First reproduce the missing press. Check exact down, up-only and completion-only handlers, subset matchers, unrelated bindings and an installed shortcut replacement. Use ordered callbacks to separate key down from key release and ensure exactly one action. Keep plain Enter precedence, blocked modifiers, focus routing and editor newline/override behavior. Rebuild the matching pair, run focused and full Mix, native default and CPU-only, formatting, Clippy and audit checks. Drawing optimizations stay deferred.

**Results.** Before the fix [both focused checks](../test/emerge_skia/focused_keys_test.exs) failed: a bare button sent no activation and a button with only a plain Enter binding reached the Space barrier without activating. [Dispatch](../native/emerge_skia/src/session/dispatch/keyboard.rs) now considers Shift+Enter after button down and completion matchers, reserving even an up-only shortcut for release. No change to plain Enter or editing. Across five successive binding installations the shifted sequences were down → barrier, barrier → up, barrier → completion, subset → barrier and activation → barrier. Plain Enter remained a single activation throughout. All 14 focused tests passed six consecutive runs. Default Rust 944 passed / 8 ignored; CPU-only 915 / 7; 131 public controls passed. Strict library Clippy and formatting passed. Promote T0091 under the approved explicit-shortcut precedence. No remaining Partial in listeners/gestures.

Full Mix seed 17 with four concurrent cases: 1,454 passed (15 doctests, 1,439 tests), 48 excluded.

## 74. Text measurement boundaries (T0782–784/796, D1, D6)

Patch `Hi` → `Hello!` → `Hi` beneath content Row and El, then beneath one and two fixed boxes with right/bottom alignment. Compare text demand with a standalone label, updated origins and click edges with geometry, pixels and frames with fresh layouts. Trace the measurement path and placement separately and verify a clean repeat. Do not equate subtree cache counters with retained pass counts.

**Results.** [The warm trace](../native/emerge_skia/src/tree/tests/warm_layout.rs) shows Measure on the changed label and its immediate parent. The fixed parent takes the literal fast path once, without child-dependent intrinsic calculation, Flow or Reflow. It places the new text, but no layout pass reaches the fixed grandparent. Both content parents follow the measured 15.765625 → 43.164063 → 15.765625px widths through Flow/Reflow. Cold pixels and local picks agreed; repeats ran no passes. Default Rust 945 passed / 8 ignored; CPU-only 916 / 7; 18 public controls passed. Promote T0782–784/796. No production changes.

## 75. Fitting label edits and reorder (T0778–780/798, D1, D2, D4–6)

With materials and listeners funded, remove and restore only a Text background or click handler. Check reuse, hit changes, pixels and absence of layout. Move the label by alignment alone, then reverse two keyed Row labels. Require new placements and correct local picks, preserved identities and no glyph remeasurement; compare with fresh layouts and undo.

**Results.** [The two warm checks](../native/emerge_skia/src/tree/tests/warm_layout.rs) observed only Draw composition on both background edits, only Hit composition and raster reuse on both listener edits, and Place without Measure/Flow/Reflow for centering and undo. Reversing `One` and `Two` in a content Row measured only the Row, changed both positions and picks, kept attachments and restored the original bytes. Default Rust 947 passed / 8 ignored; CPU-only 918 / 7; 27 public controls passed. Promote T0778–780/798. No production changes.

## 76. Runtime Slider placement (T0781, D1, D5)

Use the installed Slider endpoint, not an attribute patch, to move 25 → 75 → 25 on a fixed 200×40 host. Check the fill, thumb, stationary rail, separate predicted/collected states, cold output, old pinned readers and a redundant proposal. Trace actual placement without any new Measure on the control or slots.

**Results.** [The runtime Slider](../native/emerge_skia/src/tree/tests/slider.rs) held the old thumb before collection, then moved the fill width and thumb x 45 → 135 → 45px. Host, fill and thumb placed with zero Measure, no work on the rail, and stable [10,180] navigation. Each sample matched a newly authored control; the pinned first picture replayed and duplicate proposals scheduled no work. All nine Slider cases passed. Default Rust 948 passed / 8 ignored; CPU-only 919 / 7; 13 public controls passed. Promote T0781. No production changes.

## 77. Shifted sibling and paragraph work (T0757–758/799/802, D1, D14)

Read actual `LayoutWork` and the retained pass trace together on cold, warm and edited layouts. Shift a nested Body label via an earlier 10 → 20px control; measure only the changed path. Reflow a 120px Paragraph and the historical 128px TextColumn with a Paragraph and tail. Verify stored word geometry on no-op, width and font changes, tail placement, cold pixels and undo. Do not count unvisited descendants as stats hits.

**Results.** [The work counters](../native/emerge_skia/src/tree/tests/warm_layout.rs) matched actual Measure and Place visits. The sibling shift reduced four measures to two, still placing all four boxes, with no Flow or Body remeasurement. Clean reads reused both root results without visiting any element. Both direct Paragraphs and the TextColumn preserved every word range, bounds and baseline against fresh controls. The document went 2 → 3 → 4 → 2 lines with a 4px gap before the tail; narrowing alone did not remeasure Text. Default Rust 950 passed / 8 ignored; CPU-only 921 / 7; 24 public controls passed. Promote T0757–758/799/802. No production changes.

## 78. Wrapped labels and installed multiline carets (T0800–801/803, D1, D14)

Exercise the three-label WrappedRow at 160 → 72px and undo. Require independent horizontal and vertical gaps, picks and fresh results while keeping glyph work out of the width edit. Compare live Multiline at 72/16, 120/16 and 56/20 with freshly mounted frames, pixels and every pixel-center caret. Require a zero-work repeat and stable earlier reader across combined width and font changes.

**Results.** [The warm layouts](../native/emerge_skia/src/tree/tests/warm_layout.rs) wrapped three labels into separate rows then restored the original one-line pixels. Only the host measured; glyph shape counts held. The multiline row starts changed [0,6,11,17] → [0,11] → [0,5,11,14,17] → [0,6,11,17]. All 20,400 caret probes (including clamped coordinates) agreed with fresh scenes and pinned readers. Repeats took no passes, drawing replacement or shaping. Default Rust 952 passed / 8 ignored; CPU-only 923 / 7; 31 public controls passed. Promote T0800–801/803. No production changes.

## 79. Filtered Todo port (T0768, D1, D6, D27)

Shrink a warmed four-row Todo list to one and zero rows, then restore its order and members. Use the original 760×900 viewport plus 760×250 to start with overflow. Verify the 65px header, 58px rows, 1px gaps, port range, content-capped app and 48px controls against hand arithmetic, local picks and independent cold trees at each size.

**Results.** [The filter sequence](../native/emerge_skia/src/tree/tests/scrolling/ranges.rs) collapsed the port to 58 and then 0px, moving the controls to y=123 and 65. At 250px viewport height the scroll range went 98 → 0 → 0 → 98. At 900px the full list occupied 235px with no overflow. Cold frames, pixels, range and local controls/row picks agreed, including restoration. Default Rust 953 passed / 8 ignored; CPU-only 924 / 7; 20 public controls passed. Promote T0768. No production changes.

## 80. Sampled width work (T0759–760/777/797, D1, D31)

Use a 100ms finite 10→20px root, a 120→160px looping root and a 20→60px child under either a content Row with `Sibling` or a fixed 100px El. Compare 1/25/50/75ms and the reset with static literals, installed hits, work counts, fixed fast paths, sibling shapes, pinned readers and continued versus finished clocks. T0761's alignment keyframes are outside the current animation contract; plain alignment edits in §75 are not that witness.

**Results.** [The clocked width check](../native/emerge_skia/src/tree/tests/motion/warm_width.rs) matched literal pixels, frames and either side of the clickable edge in all 20 samples. Measure/Place/fixed shortcuts: 1/1/1 on both roots, 2/3/1 in the Row and 2/1/2 inside fixed El. The label moved with no new Measure, Flow, Reflow or shape. At 100ms only the finite clock retired. Instrumented layout counts on the live test tree are not detached stats running a clock. Default Rust 954 passed / 8 ignored; CPU-only 925 / 7; 14 public controls passed. Promote T0759–760/777/797. T0761 stays Partial: [alignment is not animatable](../lib/emerge/ui/animation.ex). No production changes.

## 81. Single-line prediction work (T0673–674, D1, D28)

Append `!` to `hello` using the focused installed endpoint, once at fixed 180×32 and once with fill width and intrinsic height. Put the field in a Column above a measurable, clickable label. Check the moving caret, unchanged field and peer geometry and picks, pixels, old reader, clean repeat and accepted echo. Distinguish the changed run's own necessary work from needless sibling remeasurement; do not claim a retired paint-only invalidation enum.

**Results.** [The installed single-line edit](../native/emerge_skia/src/tree/tests/publication/proposals.rs) changed the last caret from scalar 5 to 6 and matched fresh focused pixels. Both forms shaped the new run via field Measure; fill additionally measured the Column's preferred demand and ran field Flow/Reflow. Neither placed anything or visited the peer. The accepted echo kept the same endpoint, the old reader retained its old picks and raster, and the clean repeat did no work. This witnesses the retained geometry and reuse contract, not literal zero layout visits. Default Rust 955 passed / 8 ignored; CPU-only 926 / 7; 20 public controls passed. Promote T0673–674. No production changes.

## 82. Scalar selection across pending edits and composition (T0671–672/676, D5, D28)

While the previous frame is pinned, grow an empty prediction to `é🙂`, shorten a long one to two scalars, and clear two scalars. Apply stale anchor/cursor picks before collection, overlay a valid mark and check range, visible value, replacement, blur and retained old pixels/picks for both field kinds. Preserve strict rejection of invalid IME offsets rather than reintroducing a legacy setter that silently clamped malformed preedit. Compare final committed values with fresh unfocused controls.

**Results.** [The publication checks](../native/emerge_skia/src/tree/tests/publication/proposals.rs) exercised six stale-range cases and a selected `hello` → `pre` mark → `hey` commit. The overlay selected exactly `候` over the current prediction, not the pinned text. Out-of-range anchor/cursor picks clamped to two or zero; an invalid preedit cursor instead rejected atomically with `invalid IME cursor`, preserving the valid mark. Blur removed all marks and selection; old and marked scenes replayed independently. The shorter commit left a collapsed scalar-3 caret. Its first echo revisited only the field's Measure, reusing the drawing; a second identical declaration ran nothing. Default Rust 957 passed / 8 ignored; CPU-only 928 / 7; 25 public controls passed. Promote T0671–672/676 for safe normalization, not silent acceptance of invalid IME input. No production changes.

## 83. Stationary Nearby blockers (T0792–795, D5, D26)

Insert and remove a visible listener-free mount in each front slot, contrasting local behind content. Keep a listener underneath at a fixed point and check actual enter/leave/click delivery, replacement of an active subtree, and no fabricated move or leave to a removed listener. Probe fitting host work and picks separately from storage growth. Require an unblocked outside control.

**Results.** [The private headless viewport](../test/emerge_skia/nearby_layers_test.exs) saw one real leave and re-entry for each of five passive escaping slots, no boundary change behind, no manufactured movement, no click through the blocker and no leave to the removed menu. [The warm native control](../native/emerge_skia/src/tree/tests/nearby/listeners.rs) kept host and root out of layout on all insertions and removals. Escapes propagated both outputs to the root, behind only Draw. Six focused runs passed. Default Rust 958 passed / 8 ignored; CPU-only 929 / 7; 37 public controls passed. Promote T0792–795. No production changes.

## 84. First installed hover sample (T0173–175, D5, D30, D31)

Drive the actual width-and-move Nearby loop with a stationary pointer outside the host. On the headless presenter, read binary frames, enter notifications and installation serials in order in one mailbox. Observe the first selected hover path through a stage-only probe, not just the later highlighted pixels. Compare against the first enter and the changing painted edge with AA tolerance. Do not prescribe a wall-clock pulse, wait for tree quiet or force a render between frames.

**Results.** [The opt-in live test](../test/emerge_skia/live_animation_hover_test.exs) pins the cursor at (130.5, 41.5) on an 180×82 output. Earlier frame/installation pairs had at most half coverage (±8/255); the first entry had at least half, local y=41.5 and unchanged ordinary center ink. `mouse_enter` and the [empty→nonempty hover selection](../native/emerge_skia/src/session/dispatch/styles.rs) arrived before that very frame's installation receipt, with matching selection and receipt serials. Later highlighted pixels confirmed application. No quiet wait, second move or synthetic pulse. Six focused runs passed; rebuilt `stage-probes` headless stage/input-boundary suite plus the new case 70 passed; strict stage library Clippy clean. Default Rust 958 passed / 8 ignored; CPU-only 929 / 7; 12 public controls passed. Promote T0173–175. No release code changes.

## 85. Hot text and keyed branches (T0741/743/746–749/752, D1, D4, D6)

Pair actual glyph metric query counters across edits and draws with Measure/Place traces. Test a warm standalone Text, then extend §75's Column and two-label Row cases for paint/route toggles and both reorder directions. Check cold positive controls, repeated clean geometry, and whether preparation or drawing requests any new glyph metrics. Keep cold comparisons outside the measured interval.

**Results.** A cold detached dense strike did not increment `take_queries` even with Unicode — that counter covers sparse and sampled queries, not this path. [The warm assertions](../native/emerge_skia/src/tree/tests/warm_layout.rs) instead pin the actual immutable strike and check `TextStore.shapes`: one cold shape standalone or in a Column, two in the Row, unchanged across all edits and draws. Clean draws ran nothing, repaint ran Draw composition only, route changes reused pixels, reorder measured only the Row. No claim about all Skia calls. Default Rust 959 passed / 8 ignored; CPU-only 930 / 7; 20 public controls passed. Promote T0741/743/746–749/752. No production changes.

## 86. Deep measurement boundary (T0742, D1, D6)

Recreate the 64-edge chain of fixed Columns ending in natural text. Change the root width and restore it instead of manually dirtying private state. Require real root work but no Measure below it; distinguish layout and composition. Confirm visibility, local picks, cold equivalence and one retained shape. Then change the leaf as a positive invalidation control.

**Results.** [The 64-edge chain](../native/emerge_skia/src/tree/tests/warm_layout.rs) measured 65 owners cold. Width 320→316→320 ran Measure, Flow, Reflow, Place and PaintContext on the root alone, leaving the glyphs at (63,63) and the (64,65) pick at local (1,2). Shortening the label measured only it and its direct parent and shaped exactly one new run. All cold comparisons passed. Default Rust 960 passed / 8 ignored; CPU-only 931 / 7; 15 public controls passed. Promote T0742. No production changes.

## 87. Changed text readers (T0744/750/751/753, D1, D6)

Change one Row label's content, inherited size and local size independently. Keep the peer on an explicit separate font size. Check its changed placement without reshaping, then double and restore display scale to force both readers. Compare device metrics, measured paths, real shape counts, cold pixels, hits and clean repeats, not historical mock glyph widths.

**Results.** [The two-label Row](../native/emerge_skia/src/tree/tests/warm_layout.rs) shaped twice cold, then once per `Hi`→`Hello`, inherited 16→20 and local 22 edit. Measure visited only label 2 and Row 1; the 12px peer moved to x=38.5625, 48.203125 and 53.023438. At 2× and back, both labels shaped and both plus the Row measured. Local (1,1) and independent cold rasters matched throughout. Clean repeats ran no passes or shapes. Default Rust 961 passed / 8 ignored; CPU-only 932 / 7; 20 public controls passed. Promote T0744/750/751/753. No production changes.

## 88. Two intrinsic image axes (T0745, D1, D16, D18)

Change a natural Image's real decoded dimensions from 10×20 to 30×40 under the same logical name and back. Contrast equal-size new pixels. Prove natural demand, hits and ink change together, not while the request is pending. Count actual Measure visits, not the old private intrinsic key or the unrelated Video hint.

**Results.** [The natural Image test](../native/emerge_skia/src/tree/tests/images/media_dimensions.rs) bound four generated PNGs to successive `natural.png` tickets. The two-axis change and reversal measured the Image, while the 30×40 replacement with a different red channel skipped layout. Each pending refresh ran no passes. All 30,600 pixel centers and picks per frame agreed with the bound artwork. Default Rust 962 passed / 8 ignored; CPU-only 933 / 7; 46 public controls passed. Promote T0745. No production changes.

## 89. Last size cancellation and image completion (T0732, D16, D31)

Cancel a root El's sole 40px→fill track at its midpoint while exchanging different-aspect artwork below it. Complete the image both before and after the first ordinary cleanup draw. Compare current dimensions, ink and picks to ordinary declarations, retain the earlier scene, and sample beyond the old deadline. No reinstatement of private projection context or cleanup flags.

**Results.** A bare root El rejected the fill key (`fill-width change requires an ordinary Row allocation`), and a viewport Row cannot directly allocate this Image. [The supported equivalent](../native/emerge_skia/src/tree/tests/motion/viewport.rs) gives the El the entire 600px offer of a fixed Row. At 500ms the 320×192 image was still active. Cancellation restored 40×24 while the file was pending and 40×20 after completion; an early completion went directly to 40×20. Both matched ordinary rasters and picks, had no active motion and ran no passes at 2s. The pinned earlier scene retained its pixels and far-edge pick. Default Rust 963 passed / 8 ignored; CPU-only 934 / 7; 54 public controls passed. Promote T0732 for cleanup of the last resolved run, not new root keyframe support. No production changes.

## 90. Vector removal and idle eviction (T0315–316, D20–21)

Load `cache_complex.svg` and remove it before the first raster. Revisit by name with one idle picture slot, replay at 24, 68 and 200px for both fits plus a non-square crop. Evict with unrelated artwork, keeping a sealed scene but not a pixel cache. Prove an actual miss after all pins drop and compare each reload against independent cold pixels. Do not require independently evictable SVG bitmap variants.

**Results.** [The removal test](../native/emerge_skia/src/tree/tests/svg_pictures.rs) cleared an undrawn 16×8 declaration, then remounted without I/O. For both fits at 24², 68², 200² and 68×34, a second SVG displaced the sole idle slot. A sealed scene still replayed exact cold pixels; dropping it left no named picture, a new open was necessary, and reloading reproduced those pixels. The two rectangular fits differed. Default Rust 964 passed / 8 ignored; CPU-only 935 / 7; 46 public controls passed. Promote T0315–316 for the observable D20 lifetime and redraw behavior, not separate parsed and pixel caches. No production changes.

## 91. Missing SVG and live alias renewal (T0320, D5, D20)

Use a temporary source directory and the actual worker. Seal a failed logical SVG, create the file and request refresh without editing the tree. Rewrite the same name again while its old picture is resident. Check pixels, sibling picks and old readers across both refreshes and a clean repeat. No cache revision counters.

**Results.** [The real worker test](../native/emerge_skia/src/session/images/tests.rs) sealed a failed `renew.svg`, then refreshed twice under a pinned directory without re-upload. The blue follower and local (2,1) pick moved from y=64 to 80 under red artwork and to 40 under green. The resident red alias remained visible until its replacement bound. Both older scenes replayed their original pixels and picks; the worker then had no further change. Six focused repeats passed. Default Rust 965 passed / 8 ignored; CPU-only 936 / 7; 47 public controls passed. Promote T0320. No production changes.

## 92. Configure before any valid tree (T0323, D3, D5)

Start a real private Wayland raster renderer without a viewport auto-upload. Configure a new size, reject a malformed first upload, and verify no committed buffer, accepted revision or capturable frame. Contrast a deliberately empty valid EMRG declaration. Require a commit at the configured size and matching capture and revision.

**Oracle clarification.** The proposed universal no-buffer assertion was wrong. The private peer observed transparent Wayland SHM commits before any upload, while `renderer_revision_nif` remained at 0. `main`'s Wayland `runtime.rs` also consumed scenes without checking the `application_frame` bit; the old unit test checked *application* readiness, not window mapping. Retained `tree_actor.rs` explicitly requests an initial Wayland surface on configure, unlike binary headless and DRM. Split the checks: real Wayland configure/commit versus accepted revision; actual headless absence of delivery and capture until intentional empty content. Do not infer DRM scanout from either.

**Results.** [The private Wayland peer](../test/emerge_skia/wayland_input_protocol_test.exs) saw 144×72 transparent pixels at revision 0 before and after malformed upload, then a valid empty declaration at revision 1 and a 96×48 commit still at revision 1. [Binary headless](../test/emerge_skia/live_admission_test.exs) had no frame or capture at revision 0, then exactly one transparent 4×4 delivery and a matching capture at revision 1. Six headless repetitions and three private suites (22 each) passed. Default Rust 965 passed / 8 ignored; CPU-only 936 / 7; 16 public controls passed. Full Mix through §91 passed 1,455 (48 excluded). Promote T0323 for the application boundary, not a universal ban on blank window buffers. No production changes.

## 93. Hover and a pending display scale (T0330, D1, D6)

Post a vertical thumb hover against the installed 1× port and refresh directly at 2×, without a tree edit or intermediate layout. Compare with a port prepared at 2× before hovering. Prove a same-scale hover does not need layout while a pending scale change reaches the text run, thumb and pick geometry. Check the reverse transition and pinned reader.

**Results.** [The combined refresh](../native/emerge_skia/src/tree/tests/scrolling/ranges.rs) changed the port 100→200→100 and text 16→32→16, measured the label on both transitions and matched independent same-scale hover controls, which needed no layout. The initial 14px assumption was wrong: automatic widths are 5/7 device pixels on both revisions; only authored thickness scales. All 200 thumb probes, logical (70,30) and pinned pixels matched. Default Rust 966 passed / 8 ignored; CPU-only 937 / 7; 47 public controls passed. Promote T0330. No production changes.

## 94. Blocked wheel completion (T0332, D5, D27)

Exercise wheel bursts beyond both ends of a live port with no ancestor to consume them. Use raw input delivery and a routed click as a processing barrier; distinguish input consumption from logical movement. Require unchanged capture, no phantom scroll or delivered frame, and immediate correct reverse progress. Do not invent a registry reply or zero-delta callback.

**Results.** [The controller test](../test/emerge_skia/scrolling_test.exs) delivered four increasing outward deltas at each edge. Every raw input arrived and the following click still routed locally, without a scroll callback, changed capture or new frame. The first opposite delta reached exactly 1.0 or 0.0, changed pixels and moved the click to the other card. Six focused runs passed. Default Rust 966 passed / 8 ignored; CPU-only 937 / 7; 47 public controls passed. Promote T0332 for controller liveness at a blocked edge, not historical registry traffic. No production changes.

## 95. Live Wayland Vulkan report (T0133, D8)

Rebuild a matched Vulkan-enabled test renderer and use a private headless GPU compositor only. Verify selected hardware and driver metadata, reported screenshot and input capabilities, and real capture. Compare the node report with actual compositor feedback; do not assume PRIME support on every Vulkan device. Probe an explicitly nonexistent `renderer.device` separately from automatic selection before deciding what exact device claim is warranted.

**Report and capture.** [The opt-in Vulkan suite](../test/emerge_skia/wayland_vulkan_sync_test.exs) now checks the selected API, hardware report, capture and qualified inputs together. Both tests passed on private GPU-backed Weston, AMD Radeon 890M Graphics (RADV STRIX1), `radv` / `MESA_RADV`, feedback `:render` 226:128, `ABGR8888` and `NV12`. `/sys/dev/char/226:128` resolved to `renderD128`; the synthesized report path `/dev/char/226:128` itself does not exist on this host. [The renderer pair](checkpoints/video/renderer_pair.exs) also passed on both Vulkan and GL consumers with two real ABGR8888 imports, two releases, captures and zero host snapshots. No new decoder or physical scanout claim. Default Rust 966 passed / 8 ignored; CPU-only 937 / 7; 18 public controls passed. Promote T0133 for reporting the selected device and actual capabilities, not for explicit device selection. No production changes.

**Investigation (resolved in §96) — Wayland Vulkan ignores `renderer.device`.** Twice on the same private compositor, starting a Wayland window with `renderer: [api: :vulkan, device: path]` succeeded with `nil`, `/dev/dri/renderD128` **and a verified nonexistent** `/dev/dri/emerge_nonexistent_<pid>`. All six sessions rendered and captured the same red pixel on 226:128. `Config.Native.options/1` preserved the path. Only the DRM presenter consumes `vulkan_drm_node`; `session/wayland/gpu.rs` sends compositor feedback alone into device selection. Historical Wayland also used compositor identity, so this is not evidence of a newly introduced regression. Recommend treating an explicit request as a constraint in addition to surface eligibility and compositor compatibility: reject invalid or incompatible paths, accept primary/render aliases only for the same qualified physical device, report the matched requested path, and leave automatic selection unchanged. Do not silently substitute another GPU. Alternative: explicitly reject the setting for Wayland and document it as DRM-only. Private Weston stopped.

## 96. Enforce explicit Wayland Vulkan selection (approved §95 fix, D8)

Carry `renderer.device` through Wayland startup. Resolve a primary or render node by character-device identity, preserving the requested path. Require its exact field and the compositor's identity, when known, on the **same** eligible hardware candidate before queue selection. Do not select another GPU or fall back to shm on a pinned request. Preserve the existing no-device behavior. Test ambiguous GPUs, cross-field aliases, mismatches and missing presentation support without hardware; repeat §95's bad-path, automatic and explicit live captures on private Weston. No KMS operations.

**Implementation.** Resolve the requested path with Linux `O_PATH` and share the headless character-device and sysfs identity check, without opening a primary node as a DRM client. [Surface selection](../native/emerge_skia/src/backend/vulkan/capabilities.rs) filters the exact field and compositor identity together before checking uniqueness. A pinned request makes all Vulkan probe errors terminal, including missing WSI or split queues. The report preserves the original path. Wayland rejects `device` with a non-Vulkan API; no change to unpinned Vulkan selection, DRM dispatch or headless producer selection.

**Evidence.** Both new [private Weston cases](../test/emerge_skia/wayland_vulkan_sync_test.exs) failed before the fix: the missing path started, and a symlink was replaced in the report by `/dev/char/226:128`. With the fix, all four hardware tests passed on RADV. Missing, regular-file and `/dev/null` requests failed. Separate red-pixel captures succeeded unpinned, on `renderD128` (226:128) and on `card1` (226:1, same physical GPU), each reporting the correct field. With `VK_DRIVER_FILES` pointing at a nonexistent file, the unpinned window still selected raster, but the pinned window returned “no compatible Vulkan WSI driver”. Synthetic candidates cover simultaneous GPUs, missing feedback, ambiguity, ineligible devices and conflicting identities. Real renderer-pair imports, captures and release checks passed on unpinned GL and both pinned and unpinned Vulkan. No physical display use or real multi-GPU claim. T0133 was already counted.

**Checks.** Rust default 966 / 8 ignored, CPU 937 / 7, Wayland Vulkan 995 / 8, combined 1,046 / 12 plus three render-node tests. Strict library Clippy passed six configurations; 31 public controls passed. The first full Mix run had one unrelated `regular_transforms_test.exs:33` timing failure: a transparent frame was followed by a click at (6.049, 4.006) rather than (6, 4). Both policy variants passed six focused runs without changing any assertion or timeout.

## 97. Headless Vulkan dispatch with and without presenters (T0163–164)

Compare matched CPU-only, OpenGL-only, Vulkan-only and Wayland+Vulkan builds at public startup. Distinguish binary rejection, PRIME producer admission and device resolution using a nonexistent explicit `PrimeFrames.device`, then prove real export and release on a render node where available. The [build guide](../guides/reference/native-renderer-builds.md) describes Vulkan as shared and `[headless: [:vulkan]]` as sufficient. Check that specific artifact, not just a build carrying Vulkan for a window. Stop for discussion if these contracts diverge. No physical output or build-default change.

**Controls.** Run [the startup probe](checkpoints/headless-vulkan.exs) from each matched project (`mix run --no-compile` with the absolute script path), with `EMERGE_DRM_TEST_RENDER_NODE=/dev/dri/renderD128` for the export check. Vulkan binary output was rejected as expected. The standard Wayland/OpenGL build refused PRIME with “requires a compiled Vulkan producer” before touching the device. Wayland/OpenGL/Vulkan refused the missing path by name and validated and released a real sync-file frame on the render node, without starting a compositor.

**CPU-only divergence.** With `[headless: [:raster]]`, public PRIME startup instead returned `{:error, {:nif_not_loaded, stack}}` for both paths. The matched NIF was loaded (binary admission worked), but `HeadlessPrimeSession.init/1` calls `headless_prime_release_dispatcher_new/0` before the native producer check. This release dispatcher is not compiled without video interop. Reject an unavailable producer before starting its relay, not by adding missing-NIF compatibility stubs.

**Vulkan-only divergence.** `[headless: [:vulkan]]` built successfully with optional features `["vulkan"]`, but returned the same unavailable-producer error as the GL-only build for both paths. [The existing hardware test](../test/emerge_skia_test.exs#L962) passed its compiled-backend assertion and failed at startup, before device access. `lib.rs` gates `vk_window`, and `session/mod.rs` gates `prime_output` and dispatch, on `wayland` or `drm` in addition to Vulkan. Recommend making the existing producer and its GPU timers available in a standalone Linux Vulkan build without enabling either presenter. Preserve explicit device selection, sync and release obligations; do not enable binary Vulkan or GL exports. T0163 and T0164 remain Partial pending discussion.

**Checks.** Default Rust 966 / 8 ignored, CPU 937 / 7, nine public controls passed. The unchanged §96 full Mix rerun passed 1,457 (49 excluded). The isolated opt-in Vulkan-only startup failure above is not part of that default suite. No release changes.

## 98. Presenter-independent PRIME startup (approved §97 fix, T0163–164)

Exercise public startup with a missing explicit node across CPU-only, GL, Vulkan-only and window-capable Vulkan builds. Refuse unavailable producers before creating a release dispatcher; gate the existing Linux Vulkan producer, device reporting, retained painting and timers on Vulkan itself. Preserve binary output rules, exact node selection, independent video-input qualification and holder ownership. Verify the standalone artifact with the existing allocation test, explicit sync-file release and GPU stats; repeat native, public and combined build controls. No new defaults, dependencies or fallback.

**Implementation.** [PRIME preflight](../lib/emerge_skia/options.ex) checks the selected API and build-wide Vulkan support before relay creation, preserving the specific raster refusal. [Native startup](../native/emerge_skia/src/session/mod.rs) and the existing Vulkan device, geometry painter, outlines, export counters and elapsed queries no longer require a Linux presenter. Input support still depends on the drawing context; no OpenGL producer or binary Vulkan output was added.

**Red/green.** [Public admission](../test/emerge_skia/headless_prime_session_test.exs) failed before the changes on both matched standalone builds. With the changes, CPU-only and GL builds rejected unsupported producers normally, while both Vulkan builds reached the explicit missing path. `[headless: [:vulkan]]` passed the [allocation test](../test/emerge_skia_test.exs#L962) and six repeats on AMD 226:128, with two one-credit exports, allocation size and sync-file checks, release and stats, without advertising screenshots or DMA-BUF input. The headless leg of [the timer probe](checkpoints/gpu-timers.exs) measured all 72 draws without loss. Private Weston controls retained direct imports, two exact captures and holder backpressure with both GL and Vulkan consumers. No physical display use.

**Checks.** Rust default 966 / 8 ignored, CPU 937 / 7, standalone Vulkan 957 / 7, combined 1,046 / 12 plus three render-node tests. Strict library Clippy passed six configurations. Public controls 47 passed; matched admission suites 28 (one existing skip on CPU) and 29 each on GL, standalone Vulkan and GL+Vulkan. Full Mix 1,458 passed / 49 excluded. Promote T0163 and T0164 for explicit producer availability, not general headless GPU support.

## 99. DRM admission, power and reported raster paths (T0131, T0157, T0166)

Exercise explicit power policy for all five API choices at public startup, separately from missing build support and the retained presenter's rejection of power changes. Use only a nonexistent KMS path. Verify that compiled Vulkan reaches DRM runner discovery, missing APIs fail before discovery, and automatic selection without GL uses CPU raster. Extract the existing raster capability calculation unchanged for hardware-independent reporting tests. Check matched DRM raster-only and Vulkan-only builds; do not infer working backlight or scanout.

**Results.** [Public admission](../test/emerge_skia/drm_renderer_admission_test.exs) distinguished the auto/Metal power-policy error, missing build support, rejection of initial-off by each compiled presenter, and the missing-card path reached by supported ordinary launches including Vulkan. Matched DRM raster and Vulkan builds passed eight tests each; GL passed seven. [Native selection](../native/emerge_skia/src/session/drm/mod.rs) and the [report calculation](../native/emerge_skia/src/session/mod.rs) agreed on CPU alone without GL and upload plus CPU with GL, regardless of selected GPU. Both tests and strict library Clippy passed on `drm-raster`, `drm-vulkan` and `drm-all`. Default Rust 966 / 8 ignored; CPU 937 / 7; 38 default public controls passed. Promote T0131, T0157 and T0166 for admission and reporting only. No runtime policy change.

## 100. Presenter panic during saturation (T0142)

Use the opt-in headless stage build to unwind a real presenter thread, not fake a lifecycle failure. Pin a screenshot, park layout and fill both publication slots first. Require the unwind alone to cancel the reader and stop health before any caller asks for stop. Then require cleanup completion, session-scoped failure preserved after repeated stop, and no new installation. Keep the fault injection out of normal and aborting builds.

**Results.** [The saturation fixture](../test/emerge_skia/stage_isolation_test.exs) now covers both an ordinary four-waiter stop and an actual `emerge-headless` panic injected outside locks in an unwind-capable `stage-probes` build. The pinned revision-2 reader returned “renderer is stopped” and health was false without a stop caller. Both subsequent stops completed with the same session ID and preserved `renderer worker panicked`, scope `:session`, recovery `:after_cleanup`. Revisions 3–5 never installed. Six focused repeats and 71 stage controls passed. Strict stage library Clippy passed. Default Rust 966 / 8 ignored; CPU 937 / 7; 14 public controls passed. Promote T0142 for failure reporting and completed cleanup, not preservation of the historical panic payload. No release behavior change.

## 101. DRM capture ownership and idle GPU reads (T0134, T0136, D5, D8)

Verify the CPU scanout copy returns the original RGBA allocation for capture, including alpha and padded pitch. On a render node check GL upload carries the CPU picture while direct GL and Vulkan do not read back during rendering or swaps. Count actual device capture reads and compare each requested result with the CPU control. A mapped GBM test oracle is separate from application capture. No physical scanout or revival of main's screenshot-generation store.

**Results.** [Raster](../native/emerge_skia/src/session/drm/raster.rs) now returns the same owned RGBA allocation from the scanout conversion helper instead of wrapping it at the call site. A pin retained its address, bytes and alpha after replacing the padded XRGB destination. This is reuse of already-rendered pixels, not main's CPU on-demand reconstruction. [GL](../native/emerge_skia/src/session/drm/gl.rs) upload carried matching CPU pixels with no device canvas. [Direct GL and Vulkan](../native/emerge_skia/src/session/drm/gpu.rs) made no automatic capture reads across three draws each, then exactly one per requested read, matching ordinary scene pixels. Both `/dev/dri/renderD128` tests passed independently of KMS. DRM-all 1,015 / 11 ignored, raster-only pitch control and strict DRM-all library Clippy passed. Default Rust 966 / 8 ignored; CPU 937 / 7; 13 public controls passed. Promote T0134 and T0136 for capture ownership and absence of idle capture copies, not a particular storage strategy.

## 102. Unchanged output replay (T0324, D5)

Exercise the same `Owner::geometry` generation change used on recovery, with the installed dimensions unchanged, through a one-shot binary presenter probe. Compare with simple capture. Require fresh layout requests, actual repeated binary deliveries, increasing installation serials and stable revision, pixels and routes. Pair with §92's pre-upload configure and §71's resize evidence. No physical recovery claim or public frame-request API.

**Results.** [The stage regression](../test/emerge_skia/stage_isolation_test.exs) pinned revision 2, then requested two new generations of the same view. Each ran the layout entry point and installed another identical RGBA delivery with the next serial and unchanged revision/base. Captures pinned those serials without adding frames. The original route continued receiving clicks; the next real edit installed revision 3 with blue pixels and its new route. Six focused repeats, 72 stage controls and strict stage library Clippy passed. Default Rust 966 / 8 ignored; CPU 937 / 7; 16 public controls passed. Promote T0324 for redraw without upload, not a private request counter or mandatory full layout. No release change.

## 103. Installed feeds across an interleaved Nearby layer (T0185, D5)

Drive a repeated base feed beneath a distinct middle overlay and a hidden feed. Check actual submission receipts and ordered pixels before and after switching visible overlays, including stale offline submissions, a base-only update and removal. Do not infer activity from the declaration tree or recreate the legacy scene summary.

**Results.** [The binary session test](../test/emerge_skia/video_interop_session_test.exs) drew three `preview` occurrences, with `secondary` then `other` visible above the middle copy. Deliveries and captures both followed clear → RRR → RGR → BGB → BBB → BRB → clear. Hidden `other` returned `:released` and did not seed its reveal; visible submissions returned `:transferred`. The withdrawn overlay and finally all three names returned `:released`. Six focused repeats, default Rust 966 / 8 ignored, CPU 937 / 7 and 22 public controls passed. Promote T0185 for installed membership and ordered drawing.

## 104. Interleaved ink under one opacity boundary (T0194–195, T0199–200, D1, D11, D16)

Insert a nested child between two already warm, overlapping draws. Check the first, middle and last winner at every pixel and inverse picks, then change just the first color and require no work on the other owners. Repeat at full and half opacity against a cold control, withdraw the child, and check clean repeats. Test ordering and retained work rather than old run keys or cache counters. Leave drawing optimizations deferred.

**Results.** [The interleaving regression](../native/emerge_skia/src/tree/tests/boundaries/interleaved.rs) overlays 0–60, 10–50 and 30–60px draws. Middle insertion exposed green only on 10–30 and the later blue still won on 30–60. At half opacity even triple overlap had alpha 128. All pixel centers, local picks and cold comparisons passed before insertion, after insertion, after a red→yellow edit and after removal at both opacities. That edit revisited only the first owner and Row, without layout. Every clean repeat reused pixels with no passes. Default Rust 967 / 8 ignored; CPU 938 / 7; 40 public controls passed. Promote T0194–195 and T0199–200 for ordered ink, independent warm work and shared opacity, not historical cache stores.

## 105. Pixel reuse across sampled paint and group boundaries (T0232, T0237, D1, D5, D16)

Sample a dynamic-only box and rounded inset at fixed times, distinguishing changed paint from repeated samples. Separately switch overlapping half-opacity siblings between one shared group and independent groups without changing geometry or opaque colors. Check actual submission reuse, one failed handoff, retry and the exact overlap on both sides. No layer optimization or legacy fingerprint.

**Results.** [Actual raster submissions](../native/emerge_skia/src/tree/tests/boundaries/interleaved.rs) redrew at 0/50/100ms, matched independent literal boxes including the stationary rounded white inset, and reused pixels on each second sample. The opacity split changed overlap from premultiplied `(0,0,128,128)` to `(64,0,128,192)` and back while the later blue card kept local hit (6,8). Both rejected submissions preserved installed pixels, both retries redrew, and each clean repeat reused. Default Rust 969 / 8 ignored; CPU 940 / 7; 25 public controls passed. Promote T0232 and T0237.

## 106. Bitmap-only edge invalidation (T0198, T0234, D5, D18, D22, D25)

Change an enclosing borrowed bitmap mask into a scroll boundary without moving the fitted child or changing its source. Compare both warm directions to independent cold controls. Separately place the image slot just beyond the viewport and refresh only the logical file: require a real visible bleed pixel before testing whether its replacement redraws. Check ordinary hits remain unexpanded.

**Results.** [The two edge regressions](../native/emerge_skia/src/tree/tests/images/fit_boundaries.rs) kept a 16×16 image stationary in a bordered 18×18 host. Switching on the port restored the blue border band; switching off restored the original bitmap edge. Both matched cold controls, needed no new image and kept the border out of the hit. A 2×16 slot starting at x=24 in a 24×16 viewport changed exactly the exposed x=23 band from red to blue after decoding replacement bytes for the same ticket name. All 16 pixels still belonged to the green sibling for input. Clean and pending draws reused pixels; completed changes did not. Default Rust 971 / 8 ignored; CPU 942 / 7; 46 public controls passed. Promote T0198 and T0234.

## 107. Source sharing across sealed readers (T0308, D4, D18, D20)

Draw contain and cover occurrences of one logical PNG or SVG alongside a loaded but unpainted source. Pin distinct drawings and a clone, discard the tree and loader, then drop readers one at a time. Check actual retained bitmap charges or weak picture aliases and replay, not historical snapshot maps. Distinguish encoded records from the fitted pixels owned by the sealed scene.

**Results.** [The overlap test](../native/emerge_skia/src/tree/tests/images.rs) uses a live publisher because the detached workspace does not fund two distinct sealed drawings. Duplicate uses shared a single source identity. The sealed drawings and clone replayed their own letterboxes and alpha after dropping tree, publisher and loader. Unpainted artwork was gone; one eager bitmap (80,000 bytes), one fitted bitmap (3,200 bytes) or one named SVG survived through the last reader. No encoded bytes were needed for replay. Final raster charges and weak picture lookup cleared. Default Rust 972 / 8 ignored; CPU 943 / 7. An unrelated public image-background click timed out in three concurrent runs, passed six focused repetitions and then all 46 controls in four runs including the final suite. No timeouts or assertions changed. Promote T0308 for sparse sharing and last-reader release.

## 108. Warm italic extent and device text phase (T0197, T0201, D8, D13, D25)

Compare recorded scrolling text to a direct, unscrolled drawing at its resolved position. Include 18px italic `WWW`, 14px `Up: 0`, offsets 5336 and 5335.513, scale and quarter turns. Check real warm recording reuse, nonempty pixels, pinned replay and fractional versus integral output on the same GPU. Run the comparative fixture on raster and both available render-node drawing contexts. Do not equate GPU outlines with CPU hinting or reinstate a payload cache.

**Results.** [The shared text fixture](../native/emerge_skia/src/tree/tests/text_phase.rs) verified the initial recording and zero replacement recordings at 5336→5335.513→5336. The 64×32 direct and recorded controls matched byte-for-byte on raster and independently on each [GPU canvas](../native/emerge_skia/src/session/drm/gpu.rs). Wide italic ink extended past x=52 with both outer columns clear. Each GPU distinguished the fractional offset from integral in all four cases, including 1.25× and 90°, and pinned replay restored identical pixels. Default Rust 973 / 8 ignored; CPU 944 / 7; DRM-all 1,022 / 11; 28 public controls. Both `/dev/dri/renderD128` tests passed twice. Promote T0197 and T0201 for observed extent and phase, not cache admission, necessarily different CPU samples, or scanout.

## 109. Recorded card transforms and outer fades (T0219, T0222–225, D16, D25)

Exercise a moving rounded label and a blue card with a smaller rounded white inset inside a recorded scroll port. Compare fractional translation, rotation, scale and 0.48→0.72→0.36 root fades to fresh exhaustive output. Require actual nonempty ink and local picks, and measure retained recording work across outer-only alpha changes. No drawing optimization.

**Results.** [The warm card matrix](../native/emerge_skia/src/tree/tests/scrolling/visibility/moving.rs) recorded the card before scrolling 20px. All four variants (rounded bold label, x=8.5, 8° and 1.08×) matched every exhaustive raster byte and every pixel-center winner over five fades. Inverse rotation and scroll addition in different f32 orders differed by ~0.00000048px at one probe; the new comparison requires local coordinates within 0.00001px without modifying existing exact controls. Both card and inset ink remained visible. Center alpha followed 255→122→184→92→255 with no new recordings or layout. Default Rust 974 / 8 ignored; CPU 945 / 7; 41 public controls passed. Promote T0219 and T0222–225 for output and warm reuse, not old eligibility rules.

## 110. Independent child visibility and recording (T0220, T0226–227, D1, D6, D25)

Move an ordinary El entirely offscreen while its child translates back into the viewport. Compare with a flat control and an actual clipping owner. Separately change the color of a direct parent around a recorded port. Require exact child pixels and hit placement, a changed parent, no re-recording of the child and clean subsequent reuse.

**Results.** [The two nested cases](../native/emerge_skia/src/tree/tests/scrolling/visibility/moving.rs) put the parent at (80,80) on 32×24 output. Its child at (4,4) matched the flat control including local (3,2) under an El; a Column suppressed all pixels and hits. A 34×22 direct parent's color changed and reverted around a recorded 22×16 port. Both matched exhaustive controls, retained the blue card and white rounded inset, and kept the center click at (11,8). Only the parent ran passes, with no layout, no new recordings and no subsequent clean draws. Default Rust 976 / 8 ignored; CPU 947 / 7; 41 public controls passed. Promote T0220 and T0226–227.

## 111. Rotated natural text through late metric changes (T0709–710, T0715, D13, D25)

Alternate 33° and 0° layout rotation and sizes 12, 24, 18 and 12 on one content-sized label. Replace the selected face without editing that declaration. Compare both occupied axes and a fill follower to the independently measured visual text box rotated once and a fresh ordinary tree. Include overhang, old pinned output, route coordinates and restoration. Do not copy the removed endpoint resolver.

**Results.** [The rotated font test](../native/emerge_skia/src/tree/tests/font_publication.rs) cycled fallback → Lobster → JetBrains Mono → Lobster without changing element identity or declaration bytes at any font notice. All 20 turns matched both independently calculated occupied extents (including actual glyph overhang beyond advance) and a fresh publisher's pixels and frames. The follower took exactly the residual width and kept its local (2,3) pick. The initial sealed drawing replayed throughout. Default Rust 977 / 8 ignored; CPU 948 / 7; 19 public controls passed. Promote T0709–710 and T0715 for current text demand and metric invalidation, not model-copy counts or mock query APIs.

## 112. Installed scroll versus dropped width samples (T0708, T0712, D5, D25)

Drive a 600px horizontal port through child widths 900→1200→700→1200→500→1200, keeping an explicit zero declaration while live input follows the end. Reject samples and compare to literal fresh controls. Alternate the 600px end offset and 125px override at the same width, including a full declaration replacement and sparse change, without changing an older installed reader. No second projection tree in production.

**Results.** [The fixed-clock range regression](../native/emerge_skia/src/tree/tests/scrolling/ranges.rs) moved through offsets 300→600→100→600→0→600, including the zero-overflow interval. Each unacknowledged sample matched a literal ordinary scene while the pinned 900px drawing kept its pixels and local x=304. Dropping the terminal sample left motion active; observing its retry stopped it. Subsequent 125→600→125px input won over the unchanged authored zero across sparse and full replacements, while the older end reader kept 600. Default Rust 978 / 8 ignored; CPU 949 / 7; 40 public controls passed. Promote T0708 and T0712.

## 113. Hover selection at one sampled font instant (T0711, D5, D13, D31)

Alternate selected 64px and ordinary 32px text demand at the same fixed animation time, without an authored edit. Reject a hovered candidate, clear and reselect, then advance while covered and withdraw hover. Compare literal heights, follower picks, pixels, and the final underlying motion phase.

**Results.** [The inherited font case](../native/emerge_skia/src/tree/tests/motion/sampled_layout.rs) uses a Column font clock and Text hover. A regular font clock and metric overrides on the same Text are not an admitted combination. At 50ms a rejected 64px drawing kept the 32px installation's pixels and follower pick. Clearing and reselecting matched fresh 32px and 64px controls; clearing again at 75ms exposed 40px, then 48px at completion. The declaration never changed. Default Rust 979 / 8 ignored; CPU 950 / 7; 27 public controls passed. Promote T0711 for independent hover and underlying demand.

## 114. Repricing a capped lane across sparse parent edits (T0700, T0703, T0707, T0717; D5, D6, D31)

Hold a pixel→fill track at one instant next to a 50px capped fill and a passive fill. Change scale, viewport, implicit padded versus explicit unpadded width, restore missing fields, and refuse both malformed edits and a real drawing. Check the original clock, literal allocations, declaration bytes and installed input through retry. D6 redistributes the residual, not the historical uncapped charge. Assess separately what can be claimed about ignoring a declared loop.

**Results.** [The capped-lane test](../native/emerge_skia/src/tree/tests/motion/ordinary_endpoints.rs) uses an explicit fill Row with padding (a regular fill pool needs an independent offer), alternating with an 800px Row omitting padding and height. At 500ms, 600px and 700px padded offers produced 147.5 and 172.5 logical pixels; the fixed Row produced 207.5. Both 1× and 2× output matched fresh literal allocations. Unknown owner and unsupported bounded key refusals preserved declaration bytes. Refusing the 800px Row drawing retained the previous cap pick (3,4); retry needed no edit. Release at 1s restored 50/255/255. Promote T0703, T0707 and T0717. Keep T0700 partial: refitting a sampled owner is not evidence that a hypothetical unanimated query ignores a declared loop. Default Rust 980 / 8 ignored; CPU 951 / 7; 17 public controls passed. Full Mix checkpoint after §113: 1,460 passed, 49 excluded.

## 115. Resizing a label inside a Column (T0586, T0591–592, T0594; D6, D13, D31)

Edit the nested 18px label under natural and fixed 20px Columns at 0.5×, 1× and 2×. Compare intrinsic text, clip, all ancestor frames and a Row follower against cold output. Exercise an imposed animated slot separately if supported; distinguish a parent-owned slot from direct Text width motion.

**Results.** [The nested label](../native/emerge_skia/src/tree/tests/warm_layout.rs) grew, shrank and grew again at all three scales. Text and El matched independent visual metrics. Natural Column and follower tracked the changes; fixed Column clipped oversize ink and input without changing intrinsic width. All five frames and output matched cold layouts and clean repeats ran no passes. [The imposed slot](../native/emerge_skia/src/tree/tests/motion/warm_width.rs) kept Text at 80px through a same-instant change from narrower to wider ink, then 100 and 120px through two more label edits. Both sides of the moving hit boundary matched, without retiming. Promote T0586, T0591–592 and T0594 for preserving sampled width against intrinsic edits: the supported slot owner is El, not direct Text width keyframes or an injected axis sample. Default Rust 982 / 8 ignored; CPU 953 / 7; 18 public controls passed.

## 116. Quiet natural width observers (T0465, D1, D31)

Install growth and return on a content label. After each completion, sample later timestamps and require no active clock, invalidation, layout, glyph queries or new drawing. Verify the retained policy still responds to the next text edit. Check real headless delivery after settling as well.

**Results.** [The fixed-clock observer](../native/emerge_skia/src/tree/tests/motion/labels.rs) retained the same sealed drawing at +0/16/32/99ms after growth and return. No active run, changed sample, layout pass, reshaping or glyph query. [The live binary check](../test/emerge_skia/content_label_change_test.exs) reached each detached endpoint, stayed quiet after any queued identical frame and captured the same bytes. Six focused runs, 103 public controls, default Rust 983 / 8 ignored and CPU 954 / 7 passed. Promote T0465.

## 117. Natural retarget retry versus reversal (T0458, T0461; D5, D31)

Distinguish a refused layout from a successfully measured target whose drawing never installs. Compare reversal before measurement, after preflight refusal, and after discarding the measured pose. Also retry the discarded target. Check the original and new deadlines, installed width, sibling input and prior readers. Use [the existing accepted-edit distinction](high-risk-partials.md#1-installed-interruptions-d2-d5-d31), not the legacy private resolver or a hidden clock.

**Results.** [Five fixed-time detours and retry](../native/emerge_skia/src/tree/tests/motion/labels.rs) distinguish a failed computation from a lost delivery. Coalescing before Measure and failing scale preflight both kept the original midpoint at 600ms and deadline at 1100ms. A successfully measured destination is a real edit: reversing after discarding its scene used the installed quarter width, not the would-be midpoint. Retrying that scene also started from the quarter width. Installing it first provided a distinct 20%-advanced source. All three new runs reached midpoint at 1100ms, and only observing the 1600ms retry stopped them. Pinned old ink and follower picks survived. Promote T0461. Keep T0458 partial: after failure at 100ms and loss at 150ms, first observation at 200ms supplied phase **0**, not `main`'s 10%; a subsequent loss at 250ms did not restart that installed clock. This is the established first-install rule, not elapsed-time parity. Default Rust 985 / 8 ignored; CPU 956 / 7; 20 public controls passed.

## 118. Empty publication and old size readers (T0593; D2, D4, D31)

Remove a changing owner at the root while a width receipt is pinned and a later text target is pending. Check empty output, retired motion and remount of the same names without any inherited width or input. Verify the old run stays alive for the reader, cannot seed the replacement, and becomes reclaimable after dropping readers and reusing funded receipt storage.

**Results.** [The empty publication test](../native/emerge_skia/src/tree/tests/motion/labels.rs) cut the root after a midpoint installation and another text edit. The blank frame had no active or retained tracks, pixels or routes. A stale size observation could not move the fresh same-name label or restore the old route. The old scene replayed until dropped. A test-only weak reference to its size run expired by the next receipt-slot reuse while the renderer was still live. The replacement's first change followed its own source through midpoint and completion. Default Rust 986 / 8 ignored; CPU 957 / 7; 15 public controls passed. Promote T0593.

## 119. First installed source across a scaled move (T0585, T0587, T0589; D2, D3, D5, D31)

At 2×, coalesce two accepted descendant edits, reject a malformed successor and reparent the label to a different Row before presenting. Verify the last accepted target, scaled installed source, old and new row followers and exact midpoint. Reapply the same declaration during the transition and after completion. No legacy partial transaction or source-history requirement.

**Results.** [The two-Row test](../native/emerge_skia/src/tree/tests/motion/labels.rs) retained the displayed `S` width through two differently sized accepted edits, a malformed declaration refusal and a move. The same attachment appeared in row two with the last accepted text. Row one released its full 600 device pixels; row two's follower kept local (1,2) past the changing boundary. Reapplying at 600ms kept the midpoint and 1100ms end; at 1200ms it ran no passes. The old row and picks replayed throughout. Default Rust 987 / 8 ignored; CPU 958 / 7; 15 public controls passed. Promote T0585, T0587 and T0589 for installed source and accepted-prefix preservation across separate atomic submissions.

## 120. Separating timing, ink and selected metrics (T0590; D1, D13, D31)

While a width change is running, modify its timing and alpha and a selected peer's underline at the same sample instant. Compare ordinary pixels, text reshaping and follower geometry. Then change only selected font size, require new demand, and check the original running deadline. Use distinct owners for the clock and metric selector.

**Results.** [The selected-ink test](../native/emerge_skia/src/tree/tests/motion/sidebar.rs) repriced no geometry and reshaped no text when changing a running width policy from 1s to 2s, reducing alpha and toggling a selected underline off and on at 350ms. The style inbox rebinds after publication, as in the live actor. Changing selected size 24→25 at the same instant reshaped once and moved the follower. Literal pixels and local picks agreed; width still reached 80 at 600ms and 120 at the original 1100ms deadline. The no-layout check uses existing alpha and underline storage: introducing them from scratch in the first fixture ran a full layout. Default Rust 988 / 8 ignored; CPU 959 / 7; 27 public controls passed. Promote T0590, not T0588's synthetic unequal charge.

## 121. Changing listeners and blockers without changing pixels (T0557–558, D5, D26, D31)

Sample a growing slot beside a passive fill. Remove one click route and add the other without moving the sampled boundary. Reject the first handoff and check installed click and capture membership, then advance to the original deadline. Independently move an invisible click region by focus selection and toggle an unpainted Nearby blocker. No private listener registry or same-revision mutation hook.

**Results.** [The route tests](../native/emerge_skia/src/tree/tests/motion/routes.rs) kept a target through 40→55→70→85px. Failed route-only delivery preserved it at 85px; retry removed it and adding its peer changed the winner without changing pixels. It reached 100px on time. Focus moved a transparent click box between x=0 and 40. An unpainted front mount blocked both positions, withdrawal restored them, and discarded scenes changed neither installed result. For topology growth the independent sealed reader is essential: the writer can replace its working hit buffers. Default Rust 990 / 8 ignored; CPU 961 / 7; 37 public controls passed. Promote T0557–558 for input eligibility, not private visit counters.

## 122. Warm synchronous shares and paint-only samples (T0384, T0444, D4, D5, D31)

Use the isolated allocator probe on paired 40px→fill siblings and an opacity-only control. Drop and retry midpoint, pin the first reader, check geometry, pixels and local picks, and measure warm sample through seal separately from raster replay. Require no layout on fitting paint samples and no heap traffic in either warm preparation. No private projection-query counts.

**Results.** [The interposed heap test](../native/emerge_skia/src/tree/tests/allocations.rs) measured zero allocations, reallocations and frees through warm sample, refresh and seal at 250, 500 (discard and retry), 750 and 1000ms. Both shares reached 170 at midpoint and 300 at release. The paint-only control kept the 40/560 split, alpha 128 at midpoint, with no layout. The quarter reader retained its position and alpha through loss; initial output and picks replayed throughout. Raster replay and endpoint receipt construction are outside this allocation gate. Default Rust 991 / 8 ignored; CPU 962 / 7; 34 public controls passed. Promote T0384 and T0444.

## 123. Coincident restarts and old endpoints (T0536–537, T0541–542; D2, D5, D31)

Replace fill weight and restore it at one instant under both change and regular policies. Keep the same occurrence and compare later trajectories, including a timing-only update on the change. Delay the terminal observation of an older run until a different target is accepted, then verify the replacement starts and finishes only on its own observations. Distinguish an older successful claim from a discarded scene, without modifying a receipt or a private generation.

**Results.** [The replacement tests](../native/emerge_skia/src/tree/tests/motion/sidebar/replacements.rs) returned from 3:1 to 1:1 at 500ms with the 170px installed source. A timing-only update kept 235px at 1000ms and 300 at 1500ms. A regular A→B→A restart at one instant also waited for its own installation when delayed 250ms. For both policies, a pending 300px terminal claim was dropped, installed before measuring the next destination, or installed after the replacement was sealed. Only delivery **before Measure** supplied the new change source of 300 rather than 170; regular keys restarted at 40. An older endpoint could not rewrite the ready scene or retire its replacement. All reached the 450px goal exactly 1s after the replacement installed. Default Rust 994 / 8 ignored; CPU 965 / 7; 36 public controls passed. Promote T0536–537 and T0541–542 for observable run independence, not generation IDs.

## 124. Terminal input after growth from zero overflow (T0533–534, D5, D27, D31)

Grow a horizontal scroll lane from 600 to 900px in 1s. Post a live fraction only once it overflows and select 20px hover typography over a 10px label at the exact deadline. Compare with fresh literal controls, drop the terminal receipt and update scroll again before retry. Verify both the preterminal and successful input coordinates and no late rewind.

**Results.** [The deadline regression](../native/emerge_skia/src/tree/tests/motion/pixels.rs) started at zero range, acquired a 150px range and scrolled 75px. After the 999999µs drawing, selecting hover at completion changed the text metrics from 10 to 20px while the offset reached 150px. The dropped terminal left the clock active. New input changed the retry offset to 75px, without undoing selection. Both attempts matched literal 900px controls including label and follower picks, and earlier scenes kept their own coordinates. Default Rust 995 / 8 ignored; CPU 966 / 7; 49 public controls passed. Promote T0533–534 for current input authority.

## 125. Last mover cancellation and a change arriving at release (T0400–401, D5, D6, D31)

In a 600px Row or Column start two 40px→fill change policies at 1s/2s and withdraw only the slower policy at 1.5s. Separately introduce a 1s change on the still-fixed sibling exactly at the original 1s deadline. Verify charges, hits and clocks from the last installed sample 1µs before the boundary through the new midpoint and end.

**Results.** [The change pair](../native/emerge_skia/src/tree/tests/motion/sidebar/replacements.rs) settled from 300/235 to 300/300 and stopped at 1.5s when the last moving policy was withdrawn. On arrival instead, the pinned 999999µs pair was within 0.001px of 560/40. Joining at 1s kept that boundary, moved through 430/170 and finished 300/300 at 2s. Row and Column both matched sampled ink and inverse hits near each end of each slot. Default Rust 996 / 8 ignored; CPU 967 / 7; 17 public controls passed. Promote T0400–401.

## 126. Peer edits during a repriced hold (T0531–532, D5, D6, D31)

Reoffer 600→800 at 1.25s after a 1s/2s pixel-to-fill pair's early finish. At 1.5s withdraw the slow clock to ordinary fill, or add an unchanged-charge late mover if admitted. Drop and retry the edit's drawing. Check whether the first owner's 300→400 interval survives on both axes and ends at 2s, independently of any later peer deadline.

**Results.** [The hold test](../native/emerge_skia/src/tree/tests/motion/adjacent.rs) used a stationary two-owner lane on both axes. Withdrawing the peer or remounting a fresh 1.5s peer with the same final charge kept the hold at 333⅓, 366⅔ and 400px at 1.5, 1.75 and 2s despite scale preflight failure and a dropped first drawing. Only the fresh peer changed attachment and ran to 3s. Both matched raster bands and local picks; the pinned 1.25s scene stayed unchanged. Promote T0531–532 for cancellation and an arriving same-goal clock, not a three-owner claim: adding `0px→0px` as a third literal clock is refused (`finite literal peer requires a stationary pixel pool and one pixel-to-fill sibling`). Default Rust 997 / 8 ignored; CPU 968 / 7; 17 public controls passed.

## 127. Refusal at a resized release boundary (T0522, T0526–527; D4, D5, D31)

At exactly 1s, reoffer 600→800 through viewport alone or a sparse fixed parent edit. Keep a plain 40px→fill control without resizing. Fail layout preflight, reject a real raster submission, then retry without another edit. Verify the installed pixels and inverse picks through both failures, the new ordinary allocation at three scales, one retirement and idle reuse. Only use independently offered main axes.

**Results.** [The release retry matrix](../native/emerge_skia/src/tree/tests/motion/viewport.rs) checked 24 combinations: two axes, three scales and four offers (unchanged, viewport only, parent only, and viewport fill→fixed plus resize). Both failed scale preflight and refused raster delivery retained the 999999µs pixels and local pick. Retry without an edit matched a cold 600/200 or 300/300 split. Observation retired the motion; another draw did no passes or raster work. Promote T0522, T0526 and T0527 for retry and current-offer authority. The model cases use independently offered fill or fixed dimensions, not omitted dimensions or private corrupted reservations. Default Rust 998 / 8 ignored; CPU 969 / 7; 17 public controls passed.

## 128. Continuous parent offers through a lost child release (T0411, T0530; D6, D31)

Sample a 600→800 pixel parent over 2s and a 40px→fill child over 1s against a passive fill. Check both axes at 30/60/120Hz for four curves using independent arithmetic. Fail the exact child deadline, recover at 350/350, and check the parent continues after releasing the child. Keep the two-moving-sibling case separate.

**Results.** [The continuous-offer test](../native/emerge_skia/src/tree/tests/motion/viewport.rs) compared all three extents on every 30/60/120Hz sample on both axes with linear, cubic in, out and in-out curves. The fast child used `40 + (current_room/2 − 40) × ease(t)`. Failed scale preflight and the dropped terminal left the prior reader unchanged. Retry at 1s reached 350/350. Subsequent offers kept splitting equally through 400/400 at 2s, including both edge pixels and local picks. Default Rust 999 / 8 ignored; CPU 970 / 7; 17 public controls passed. Promote T0411 and T0530 for continuous repricing and release recovery.

## 129. Early finisher under a continuously growing parent (T0412; D6, D31)

Change the passive peer in §128 to a second 40px→fill clock lasting 2s. Compare the historical sparse schedule with denser opportunities on both axes, including exact boundary ink and local picks. Distinguish the stationary reoffer continuation in §126 from a parent animation sample. Measure before deciding whether the historical hold trajectory is appropriate here.

**Results — decision needed.** The [two-clock check](../native/emerge_skia/src/tree/tests/motion/adjacent.rs) covers both axes, the historical six instants and 10ms opportunities. In both runs the parent grows 600→800 over 2s. Each child goes 40px→fill, the first over 1s, the other over 2s. Both reach 400/400 at 2s. The early finisher follows half the current parent offer immediately, unlike T0412 on `main`:

| Time | First, historical assertion | First, retained (both schedules) | Second, retained |
| --- | ---: | ---: | ---: |
| 1.25s | 350 | 362.5 | 241.5625 |
| 1.5s | 358⅓ | 375 | 291.25 |

At 1.5s the retained pixel at main-axis coordinate 365 was red and picked child 2 at local 365. The historical split would put that point in blue child 3. This is not a rounding or ordering difference. The test checks the slow peer's curve, the early owner's approach and release, monotonicity during the hold and matching pixels and local picks on either side of the measured boundary, without prescribing either disputed intermediate value. Keep T0412 Partial pending a choice. Following current offers treats animation samples as samples, not edits; the separate stationary parent edit in §126 must still preserve the remaining interval. No production change. Default Rust 1,000 / 8 ignored; CPU 971 / 7; 17 public controls passed.

## 130. Keep the completed sibling on its current share (T0412; D6, D31)

Decision: keep retained behavior. Strengthen §129 to require the exact growing parent and both shares at every sample, with no shrinkage. Confirm coordinate 365 moves from B to A between 1.25s and 1.5s in pixels and local input on both axes. Preserve the separate real-edit control (§126). Record the historical trajectory as Changed, not witnessed parity. No renderer change.

**Results.** [The strengthened test](../native/emerge_skia/src/tree/tests/motion/adjacent.rs) matched the [approved rule](animation.md#sibling-width-allocation-keep-main-as-the-reference) at every sparse and 10ms sample on both axes. A grew through 350→362.5→375→400px without shrinking; B reached 291.25px at 1.5s. At 365px the pixel and pick changed from blue B (local 2.5) to red A (local 365). All eight adjacent tests passed, including explicit reoffers. Default Rust 1,000 / 8 ignored; CPU 971 / 7; 112 public controls passed. T0412 moves from Partial to Changed; historical baseline unchanged.

## 131. Last microsecond of a finite sibling hold (T0375, T0390–391, T0394; D5, D6, D31)

Extend the existing Row/Column rate and scale matrix through 1,999,999µs, a discarded joint terminal drawing and same-time retry. Compare every participant with independent charges and cold ordinary geometry, including the passive residual next to a 3:1 finisher. Verify that observation, not preparation, stops work and that repeating the same declarations stays idle. For a real 600→800 edit at 1.25s also check the exact midpoint of the remaining interval and last microsecond. Do not prescribe private ledger or resolver query counts.

**Results.** [The finite matrix](../native/emerge_skia/src/tree/tests/motion/sidebar.rs) needed one initial endpoint solve and no new solves before release across five pools × two axes × three scales × three rates. The weighted 3:1 case left the passive peer 160px at 1s and 120px at 2s. Dropping terminal observation kept motion active; retry matched all ordinary frames and pixels. An equal full publication did not restart either clock and the next sample did no passes. [The reoffer matrix](../native/emerge_skia/src/tree/tests/motion/adjacent.rs) also reached 350/301.25 at 1.625s and held through 1,999,999µs before 400/400 release. Promote T0375, T0390–391 and T0394. Default Rust 1,000 / 8 ignored; CPU 971 / 7; 17 public controls passed.

## 132. Two independent parents at one release (T0407; D4, D5, D31)

Install two independent 300px pools at midpoint. Prepare but discard the last microsecond, fail terminal preflight and refuse actual raster delivery. Check both installed color bands and local picks. Retry both together or withdraw either clock to its ordinary goal before retry to prove the other still needs a receipt. Check all four cold terminal boxes and post-release idle. Keep T0399's structural move and T0406's distinct charge separate.

**Results.** [The two-Row test](../native/emerge_skia/src/tree/tests/motion/sidebar/replacements.rs) kept both 95/205 splits and blue local x=25 hits at 120 and 420 through refusal. The terminal candidate matched two cold 150/150 splits. With neither, left or right clock withdrawn, retry switched both points to red local x=120; only observation retired the remaining work. Clean repeats did no passes or raster work. Promote T0407 for joint delivery and independent retirement, not private charge corruption or query counts. Default Rust 1,001 / 8 ignored; CPU 972 / 7; 17 public controls passed.

## 133. Reversing paired changes after a dropped release (T0393; D5, D31)

Extend the existing two-axis 40px→fill change test. Lose the terminal receipt, verify the held 300/170 reader and retry both 300px goals. Confirm the next idle sample has no active clock or work. Reverse to 40px from the installed joint end, not the pre-release state or the initial source. Retain the distinct 1s and 2s durations and original per-pixel assertions.

**Results.** [The change-policy test](../native/emerge_skia/src/tree/tests/motion/sidebar.rs) checked every main-axis pixel and winner through 300/170, 300/235 and a rejected 300/300 receipt. Retry settled both clocks and an idle sample ran no passes. Reversal from the installed split went through 170/235 and 40/170 back to 40/40. The old held scene still drew and picked at 300/170. Promote T0393 for independent sources, joint completion and reuse, not destruction of funded source storage. Default Rust 1,001 / 8 ignored; CPU 972 / 7; 17 public controls passed.

## 134. Finite release on a parent segment or cycle boundary (T0484–485, T0487–488; D5, D6, D31)

Exercise a 2s child finishing on its parent’s 2s turn or repeat. Cover 600→800 pixel parents (loop and 2,000 repeats) and both directions of 200px↔viewport fill with all four curves. Use both axes and three scales. Compare current parent offer, child and residual, ink and inverse picks on direct, skipped and refused-then-late release. Limit endpoint solves when skipping thousands of seconds. Remove only the parent clock after observation to confirm the child is done. Exclude private charge corruption and the distinct still-running child reset cases.

**Results.** [The boundary matrix](../native/emerge_skia/src/tree/tests/motion/viewport/boundaries.rs) checked 360 releases across Row/Column and 0.5×/1×/2×. A 2s turn yielded 800px, a cycle reset 600px and a jump to 2001.75s 775px. The 2.1s retry after failed preflight and refused raster delivery used 790 or 610px, not the discarded offer. Mixed linear parents similarly gave 580 or 220px; reverse and cubic schedules followed independent arithmetic. Installed pixels and picks survived failure; the finite child took half the live offer with at most one endpoint solve at release. Removing only the parent clock left no motion. Promote T0484–485 and T0487–488 for release and refusal outcomes, not legacy query injection. Default Rust 1,003 / 8 ignored; CPU 974 / 7; 17 public controls passed.

## 135. Crossing retained pixel intervals and a weighted outer allocation (T0490, T0492; D6, D31)

Sample a 4s finite child under a viewport→200→400→600 parent through the second turn and into the last pixel interval. Separately, wrap the same 2s child fixture in a 600px outer lane with a 1→3 weight loop and a passive peer. Verify outer charges and inner split after the wrap, including the peer's pixels and local coordinates. Try both axes; do not extend admission for an unsupported nesting.

**Results.** [The multi-interval control](../native/emerge_skia/src/tree/tests/motion/viewport/boundaries.rs) crossed viewport fill→200→400→600 on both axes at three scales. Sampling at 3.75s then 4.1s used the current 410px and 205/205 split, followed by 250/250 at 5s and 300/300 at the 6s reset, including ink and local picks. Promote T0490. T0492 stays Partial: `Spec::validate_pool` does not accept a weighted key on the nested Row/Column and a weighted El wrapper cannot give the inner pool an independent offer (`regular length pool requires an independently offered linear main axis`). Neither a pixel surrogate nor rejection proves the weighted outer charge. Default Rust 1,004 / 8 ignored; CPU 975 / 7; 17 public controls passed.

## 136. Independent panel clocks during lost motion and release (T0496, T0498; D5, D31)

Reuse the admitted cross-axis panels in `viewport.rs`. Refuse actual delivery after scale preflight failure at 500ms and again at the 1s release in distinct runs. Compare retry 750ms and 1.1s with uninterrupted controls for foreground and foreign loop, including far-edge pixels and local picks. Preserve original installation through each refusal and verify the finite owner needs no further ticks after withdrawing just the loops. Distinguish the old unbounded content-parent loop from the supported independent viewport loop.

**Results.** [The independent-panel test](../native/emerge_skia/src/tree/tests/motion/viewport.rs) now compares two refused streams with an uninterrupted reader at both orders, axes and three scales. Each refusal would change both panels’ picks. Installed pixels and targets stayed fixed. Retry at 750ms gave the finite child 141.25px; at 1.1s the two panels reached 420px and 283⅓px with a 210px finite allocation. Both loops could then be withdrawn with no remaining motion. Promote T0496. T0498's foreign sample depended on its own child's loop: a single viewport loop alone does not establish that distinction.

Default Rust 1,004 / 8 ignored; CPU 975 / 7; 17 public controls passed.

## 137. Finite release alongside a nested foreign loop (T0498; D5, D31)

Pair a stationary 600px finite allocation with a cross-offered natural parent (100px→content over 2s) and its own 200px→fill loop. In retained layout the parent uses the first 200px key, not the current child, and the child consumes the current parent offer. Check both panels through a failed release at 1s, an uninterrupted control and a retry 100ms later. Check visible clipping, child clock continuity and later wrap. No historical upward feedback or content-parent loop admission.

**Results.** [The nested retry](../native/emerge_skia/src/tree/tests/motion/viewport/upward/unary.rs) used a qualified explicitly sized child with an 800ms loop on both axes. Both points would have switched targets at 1s; preflight failure and sink refusal left blue and clear installed. At 1.1s retry matched uninterrupted 300/300 and foreign 155px clipping a 183.125px child. Just before and at the child's 1.6s wrap, geometry, clipped pixels and hits stayed synchronized. Promote T0498 for the continued nested sample through failed release, not the old upward feedback result (the parent is once-only and uses the first pixel key). Default Rust 1,005 / 8 ignored; CPU 976 / 7; 17 public controls passed.

## 138. Sharing an allocation across 64 consumers (T0500; D6, D31)

Reproduce the 200px→fill moving pool with 64 finite 40px→fill cells, a passive fill and another panel looping independently. Compare with one consumer on each axis. Verify every allocation and overflow, the final passive share, remote geometry and local hits. Bound actual shared solves and retained pass work rather than counting historical query cohorts. Do not raise a limit if the larger configuration is not admitted.

**Results.** [The shared-offer test](../native/emerge_skia/src/tree/tests/motion/viewport/boundaries.rs) compared one and 64 active allocations, each beside one passive fill. At 1s all 65 cells took 400/65px; before release overflow was clipped and passive residual zero in the large pool. Both sizes needed one endpoint solve per changing offer, with identical remote frame and pick. Warm pass traces rose from 25 to 401–403 (Row) and 20 to 335 (Column), within one seven-pass traversal per extra cell; this bounds recorded passes, not elapsed time. Promote T0500. Default Rust 1,006 / 8 ignored; CPU 977 / 7; 17 public controls passed.

## 139. Independent curves in moving sibling and parent offers (T0501, T0506–507; D6, D30, D31)

Cover both historical branches. In a 600px sibling pool sample 40px→fill beside a 200px→fill loop at 30/60/120Hz with four curves; compute both prior charges before changing either goal. Extend the existing sparse release matrix with the natural-parent case under retained first-key sizing. Verify the child's own elapsed phase through exact, late and skipped parent deadlines. Keep historical upward reservations out of the parent branch.

**Results.** [The sibling matrix](../native/emerge_skia/src/tree/tests/motion/feedback.rs) computed each prior loop charge using the remaining eased progress and each finite width from the original 40px source. [The parent matrix](../native/emerge_skia/src/tree/tests/motion/viewport/upward.rs) used the first 40px key as natural destination and the child's own elapsed phase against the current offer. Both passed all four curves × three rates × two axes × three scales. At sparse linear 1s the siblings reached 280/320; the natural branch reached 40px with 30/10, not the superseded upward reservation of 46⅔. Exact, late and 2001.1s release samples matched the respective rules. Promote T0501, T0506–507 for the two supported trajectories, not a reinstated upward forecast. Default Rust 1,008 / 8 ignored; CPU 979 / 7; 17 public controls passed.

## 140. Coupled motion after refused samples (T0502, T0509; D4, D5, D31)

For both §139 branches refuse preflight at 500ms, 1s release and 2s simultaneous wrap/release. Compare recovery with an independent renderer that skipped the failed computation. Separately reject a measured delivery and compare with a renderer that measured the same sample. Preserve the last installed pixels and local picks during refusal and check all three frames on recovery, including a later loop sample. Do not equate missed layout with successful measurement and lost delivery.

**Results.** [The two-history test](../native/emerge_skia/src/tree/tests/motion/feedback.rs) covered both axes and branches at 500ms, 1s and the 2s wrap. Failed preflight matched a skipped control, while refused raster output matched an independently sealed but unobserved control. Pixels and picks remained installed; retry and two later samples matched all frames, raster and local picks. At 1.25s after 1s refusal the sibling loop measured 320px (skipped solve) or 317.5px (measured but not delivered). A trial control that **acknowledged** 1s instead got 314⅙px: that released the finite reservation earlier, a different history under D5. Promote T0502/509 for failed computation and delivery, not corrupted private forecasts. Default Rust 1,009 / 8 ignored; CPU 980 / 7; 17 public controls passed.

## 141. Exact and late wraps before finite completion (T0510; D6, D31)

Extend the 4s finite/2s loop pair through 2s exact or 2.1s missed wraps. For siblings, calculate the old trajectory's charge at the crossing and interpolate only the residual interval to the updated goal. For the natural parent, retain its original first-key trajectory while the child wraps. Verify both axes, local picks, continued samples and release at the original 4s deadline.

**Results.** [The sibling reset](../native/emerge_skia/src/tree/tests/motion/feedback.rs) kept 81.25px at 2s or 83.3125px when the first post-wrap sample was 2.1s, then used the remaining interval to reach 400/200 at 4s. Withdrawing the loop gave 300/300 and idle immediately. [Natural parents](../native/emerge_skia/src/tree/tests/motion/viewport/upward.rs) kept the original first-key trajectory across both schedules and all curves and scales while the child wrapped. Promote T0510 for original clock and appropriate per-site continuation, not a parent forecast anchor. Default Rust 1,010 / 8 ignored; CPU 981 / 7; 17 public controls passed.

## 142. Scaled departure of a sampled descendant allocation (T0416; D5, D29, D31)

Fade a 200px inner lane whose first child animates from fill weight 1 to 3 beside a passive fill. Pin the displayed 125/75 midpoint, discard a later sample, then remove the parent. Check both axes at 0.5×, 1× and 2× against literal controls throughout the fade. All ghost hits must disappear, including both previously clickable children, without moving the live follower until observed terminal cleanup.

**Results.** [The descendant cut](../native/emerge_skia/src/tree/tests/motion/exit/shares.rs) kept the displayed 125/75 split, not the later discarded 137.5/62.5. Every raster byte and main-axis pixel-center target matched the literal fade control minus ghost routes at four instants across six axis/scale combinations. Terminal installation and cleanup gave the follower all 600px, with no remaining tracks; the original scene still replayed. Promote T0416. Default Rust 1,011 / 8 ignored; CPU 982 / 7; 21 public controls passed.

## 143. Installed weighted source versus direct exits (T0417, T0420; D5, D29, D31)

Install a 375px weighted midpoint, then accept the bounded 40px→0 exit policy before cutting without displaying the replacement. Compare the cut and shrink with ordinary 375→187.5→0 controls on both axes at three scales. Exercise direct 40px shrink and paint-only fade separately. Verify disappearing input, live follower, terminal retry and reclamation of the departing branch with the prior reader still replayable. Do not combine a symbolic clock with a simultaneous unsupported size-exit declaration.

**Results.** [The three cuts](../native/emerge_skia/src/tree/tests/motion/exit/shares.rs) matched literal pixels and live follower picks, including the weighted midpoint shrink to 187.5px with 412.5px left for the follower. No ghost had a size receipt or triggered a symbolic endpoint solve. A discarded terminal kept the private branch alive; retry, observation and cleanup released its last strong reference while the old scene still replayed and answered its original hit. Promote T0417 for displayed-source precedence across supported successive policies and T0420 for absence of continued size work/ownership, not absence of frozen geometry. Default Rust 1,012 / 8 ignored; CPU 983 / 7; 21 public controls passed.

## 144. Moved source across two refused layouts (T0576; D2, D29, D31)

Move a running pixel-to-fill owner from a wider to a narrower paired lane. Display its repriced 600ms sample, replace the exit policy without presenting, then cut. Refuse layout at removal and at the shrink deadline; verify the pinned preceding frames, retry the same instant against ordinary literal scenes, and check cleanup on both axes at 0.5× and 2×. Keep T0581’s compound remount separate.

**Results.** [The moved owner](../native/emerge_skia/src/tree/tests/motion/exit/moves.rs) went from 70px in the 200px lane to 52px at 60% in the 120px lane. After two failed scale preflights, retry matched 52→26→0 rather than the old 70 or new nominal 1px. All pixels and local picks matched controls, with only private routes absent; the pre-move reader survived cleanup. Starting without an installed exit policy gave immediate removal as [designed](notification-dismissal.md); install a fade before replacing it with the bounded shrink. Promote T0576. Default Rust 1,013 / 8 ignored; CPU 984 / 7; 21 public controls passed.

## 145. Compound moved ghost and same-name remount (T0581; D2, D29, D31)

Move a wrapped or floating document with SVG, text and a Nearby front child, install it, then cut. Compare the fade against literal controls, withdrawing every child hit. Drop a terminal, retry and remount a running same-name owner across refused layout before the next successful display. Verify old reader isolation, new attachment, independent clock and no leftover private ink or routes. Use device scale and a paint exit instead of an unsupported turned symbolic shrink; §144 covers the moving size cut separately.

**Results.** [The moved documents](../native/emerge_skia/src/tree/tests/motion/exit/moves.rs) retained their displayed 128px content through the fade at 0.5× and 2×. All four prior child routes disappeared, including the front mount. A real decoded lime SVG completion issued against the former red picture was refused; the quarter-alpha retry still matched the original art. A lost terminal kept that reader intact. After terminal delivery the same-name remount received a different key; refused layout left the terminal reader unchanged and first display started 80→120→160 on its own second. Full pixel and point comparisons matched ordinary controls. Promote T0581 for the compound move, stale artwork, input and remount lifecycle, not rotated size-key admission. Default Rust 1,014 / 8 ignored; CPU 985 / 7; 27 public controls passed.

## 146. Failed reparenting detours before and during a hold (T0563, T0575; D2, D5, D31)

In two paired lanes of 600 and 400px, move an active or early-finished fill owner to the smaller lane. Fail preflight and reverse without display, or seal the new placement and drop it before reversing. Compare restored allocations, pixel bands and inverse picks to an uninterrupted clock through the original 1s or 2s release. Distinguish the old installed reader from speculative placements. Run both axes; checkpoint the complete public suite as well.

**Results.** [The two-lane test](../native/emerge_skia/src/tree/tests/motion/adjacent/moves.rs) checks the original attachment, pixels, local hits and old scene for both axes. With an active 1s owner beside passive fill, either kind of failed detour gave 235/365 at 750ms and 300/300 at 1s. With the 500ms finisher and 2s peer, **refusing computation** at 1.1s left 300/196 at 1.2s, 300/235 at 1.5s, then 300/300 and idle at 2s. Promote T0563 and T0575 for their failed-computation reversals. Neither historical test delivered a successfully measured detour.

**Pre-fix measured case (resolved in §147).** At 1s the 600px lane shows A/B = 300/170 (130 unused); the separate 400px lane has one passive C. At 1.1s move A beside C: Measure gives A/C = 200/200 and B alone at 183 heading for 600. Discard that drawing and return A before the next display. The installed 1s reader stays intact, but the next successful display differs:

| Time | Failed before Measure: A / B | Measured, discarded: A / B | Unused in 600px after discard | C after return |
| --- | ---: | ---: | ---: | ---: |
| 1.2s | 300 / 196 | 200 / 229⅓ | 170⅔ | 400 |
| 1.5s | 300 / 235 | 237.5 / 255⅚ | 106⅔ | 400 |
| 2s | 300 / 300 | 300 / 300 | 0 | 400 |

The measured detour changes both cached destinations; the returning pair now interpolates from the 200px share and B’s progress towards 600. The user sees A shrink 100px and coordinate 250 switch to B (local 50) despite never seeing the move. A diagnostic run displaying the detour gave the same return. This is an explicit topology edit, not §130's continuously growing parent. The regression checks paint/input agreement and the original deadline without imposing either disputed intermediate trajectory on the measured return. No production change.

Default Rust 1,015 / 8 ignored; CPU 986 / 7; 17 targeted public controls. Complete seed-17 Mix checkpoint: 1,461 passed (15 doctests, 1,446 tests), 49 excluded.

## 147. Reverse a move the display never saw (§146 follow-up; D2, D5, D31)

User approved preserving the original pair when an accepted move is reversed before display. Pin the failing 300/196 vs 200/229⅓ return and 300/235 vs 237.5/255⅚ at 1.5s, including coordinate 250, for both axes. Preserve the latter path when the move **was** installed. Keep a bounded, funded record of the interrupted joint intervals for a separated pair, not a second layout or clock. Only successful display of the separation commits it. Match the same parent and continuing occurrences, restore before ordinary endpoint fitting, and leave actual edits, remounts, independent pairs, growing parents, receipt ordering and terminal deadlines authoritative. Exercise multiple discarded samples, real installation, and replacement. Run focused, allocation, default and CPU native checks, strict Clippy and matching Mix tests.

**Implementation.** [The allocation solver](../native/emerge_skia/src/tree/motion/allocation.rs) marks the parent and partner of each stationary, finite two-key pair. When reparenting separates the runs, the existing sparse fit rebuild saves one interval and peer clock on each track before either new lane is fitted. The [installation receipt](../native/emerge_skia/src/tree/motion.rs) carries a shared counter and the last separation it covers, independent of which sibling is still ticking. Only observation advances it. The same two runs returning to the same parent before observation restore their intervals, not a sampled frame. Normal fitting still uses today's scale, offer and elapsed time. The interval storage is inline in the priced track bank; the single shared counter is funded with the workspace and created only on separation.

**Results.** Before the fix [the stronger test](../native/emerge_skia/src/tree/tests/motion/adjacent/moves.rs) saw blue instead of red at 200.5px. Both axes now give 300/196 at 1.2s and 300/235 at 1.5s after failed preflight or two discarded drawings. With an installed move the returning pair still measures 200/229⅓ then 237.5/255⅚. Coordinate 250 belongs to A in the first case and B in the second. Both finish 300/300 at 2s. Resizing the original lane to 500px on return instead gives 300/196 → 275/223 → 250/250. A restarted or remounted A starts at its own 80px. A late claim for an earlier separation cannot commit a second one.

Default Rust 1,017 / 8 ignored; CPU 988 / 7. Both strict library Clippy checks, formatting and 17 public controls passed. All eight 5,000-node/32-owner sparse cases had zero warm heap calls and zero visits to passive leaves. The default 20k rows delivered a frame and all six fitting content edits had zero heap calls from apply through seal.

Matching release NIF rebuilt; full Mix seed 17 passed 1,461 (15 doctests, 1,446 tests), 49 excluded. No audit count change: T0563 and T0575 were already witnessed for failed computation in §146.

## 148. Displayed moves during a run and across repeat boundaries (T0561, T0569; D2, D25, D31)

Keep A in the 400px lane through release rather than reversing §146's move. On both axes move at 600ms for a single run, or exactly at 1s and after a missed reset at 1.1s for two cycles and a loop. Check the original attachment, pixels and inverse picks across both lanes, distinguishing elapsed phase in the new offer from a copied physical box. Discard and retry the final opportunity, check finite idle versus continued looping, and replay the old reader.

**Results.** [Displayed moves](../native/emerge_skia/src/tree/tests/motion/adjacent/moves.rs) preserved the original attachment and elapsed phase. A single run repriced to 136px at 600ms and released at 200px; the original lane's passive peer regained 600px. Exact and late wraps gave 40 and 56px, then 120 at 1.5s. After the discarded 2s drawing, two cycles finished at 200 while the loop reset to 40 and reached 80 at 2.25s. Promote T0561/569 for occurrence, timing and native release under [retained move semantics](motion-across-moves.md), not historical pauses at the preceding 170/235px. Default Rust 1,018 / 8 ignored; CPU 989 / 7; 17 public controls passed.

## 149. Numeric motion through inherited scale and a layout turn (T0570, T0577; D2, D25, D31)

Move a 40→80px one-second animation between two fixed parents with different layout scales. Check both axes at 0.5×→2× and back, plain and with a 15° layout turn. Verify logical time at the new scale, occupied box, peer, painted ink and local hits against ordinary controls. No symbolic endpoint solve for a numeric move. Preserve pinned pre-move pixels through the original deadline. Do not equate numeric turn support with rotated symbolic key admission.

**Results.** [The scaled move](../native/emerge_skia/src/tree/tests/motion/pixels/moves.rs) preserved its attachment and original clock through a lost 600ms drawing. From 0.5× to 2× the plain main dimension measured 30 device pixels at 500ms, 128 at 600ms, 144 at 800ms and 160 at 1s; the reverse gave 120→32→36→40. At 15° the occupied extent matched `scale × (length × cos(15°) + 40 × sin(15°))`. Every frame, raster and sampled local hit matched a literal control with no symbolic endpoint solves. Promote T0570/577 for turned native extents and numeric transport without a second solver, not the historical frozen physical pose or rotated fill keys. Default Rust 1,019 / 8 ignored; CPU 990 / 7; 11 public controls passed.

## 150. Promotion to root and stale Nearby ancestry (T0564, T0580; D2, D31)

Promote a running Row/Column from a smaller definite cross offer to the viewport. Separately promote a numeric owner from a real front mount, then attempt to reintroduce an unreachable host referring to the root. Preserve the attachment and current phase despite a discarded promotion drawing and rejected stale edge. Compare each axis to an ordinary root through the original deadline, retaining the old parent reader. Avoid manufacturing orphan links in accepted trees.

**Results.** [The promotion test](../native/emerge_skia/src/tree/tests/motion/pixels/moves.rs) enlarged a 100px cross offer to 200px wide or 240px high, giving 136/160px at 600ms and full viewport extent at 1s. A former front child kept 64→70→80px without its old slot. Reattaching an orphan host was refused as `unreachable patch record`; retry gave identical geometry, pixels and sampled local picks. Promote T0564/580 for real promotion authority, not a stale parent in an accepted tree or a frozen move pose. Default Rust 1,020 / 8 ignored; CPU 991 / 7; 15 public controls passed.

## 151. Two-axis movement across five roles (T0562, T0578; D2, D25, D31)

Move one two-axis regular owner from Row or Column into a parallel, perpendicular, wrapped, paragraph or front role. Compare inherited 1×, 0.5×→2× and 2×→0.5× with independently eased literal frames after a lost candidate and at the original deadline. Check both follower coordinates, attachment, occupancy, pixels and local picks. Probe the two-symbolic-axis declaration separately; do not infer joint fill admission from numeric motion.

**Results.** [The two-axis matrix](../native/emerge_skia/src/tree/tests/motion/pixels/moves.rs) passed all 90 configurations. Width and height stayed on one elapsed curve; for linear motion they gave 60×50 at 500ms, 64×52 on the lost move, 70×55 at 750ms and 80×60 at 1s before inherited scale. Compare all placed frames, raster bytes, sampled local picks and the pinned pre-move raster. Promote T0562 for the role and unit transitions at retained elapsed time. T0578 remains Partial: two fill destinations return `unsupported animation keyframe field: expected pixel length`; two numeric extents do not prove simultaneous horizontal and vertical symbolic allocation. Default Rust 1,021 / 8 ignored; CPU 992 / 7; 17 public controls including `paragraph_flow_test.exs` passed.

## 152. Replace the allocating parent without remounting its child (T0574; D2, D31)

Reject a kind change at the same live ID. Replace Row with Column or vice versa using a new parent and the original child. Move a running 40px→fill loop from paired to cross-offered and back, checking owner identity, both peer boxes, inverse picks, prior reader and exact wrap. A finite numeric control must release on its original deadline. Do not require a finite cross-axis fill if that combination is not admitted.

**Results.** [The replacement test](../native/emerge_skia/src/tree/tests/motion/pixels/moves.rs) rejected in-place shape mutation but kept the child when the parent was replaced. Loop extent 70px at 500ms became 136px at 600ms against the full cross offer, wrapped to 40px and returned to the paired 70px at 1.5s. Finite pixels reached 200px and went idle at 1s. The loop needs a declared fill axis; a finite fill move to a perpendicular lane was refused (`fill-width change requires an ordinary Row allocation`). Promote T0574 for changing the allocating parent kind with the same child, not for admitting that finite combination or freezing the old physical box. Default Rust 1,022 / 8 ignored; CPU 993 / 7; 16 public controls passed.

## 153. Change handoff in the move itself (T0571; D2, D31)

Display a 40px→fill regular width at 170px in a 600px Row. In one patch move it beside a passive fill in 400px and replace the regular animation with a 100px width change. Distinguish the old installed source from a later dropped 196px sample, the new lane’s 136px regular sample and the 100px target. Check immediate and delayed first delivery, midpoint, deadline, attachment and both lanes’ pixels and hits.

**Admission check.** The historical first-time attachment failed with `attach pixel-width change at the unchanged plain width before retargeting`, the explicit guard in `wire/batch.rs` (§6). Exercise atomic refusal and continued regular motion. For the supported interruption use the same visible 40→170→196 sequence with the width change policy present from mount and the same move and retarget patch. Keep the two admission paths distinct.

**Results.** [The handoff](../native/emerge_skia/src/tree/tests/motion/adjacent/moves.rs) reproduced 170→135→100px from the installed fill allocation, not the lost 196px sample, for both immediate and 200ms delayed installation. The original passive peer took all 600px and the new peer tracked 230→265→300px. On refusal neither the move nor retarget was applied: the old lane continued at 196px and finished at 300px. Promote T0571 for installed fill→pixel change interruption on the move with an existing policy only, not for introducing the policy over regular motion. Default Rust 1,023 / 8 ignored; CPU 994 / 7; 104 public controls passed.

## 154. Move during a real remaining hold (T0568; D2, D31)

Give a 500ms finisher a changing allocation before its 2s peer completes. Reoffer 520px at 1s, then move the finisher into a 400px lane at 1.2s. Unlike the already settled 300px case in §147, this owner has a visible 300→260px hold. Check 292px at the move, 246px at 1.6s, 200px at the original 2s deadline, both passive and continuing peer charges, and retry after a lost terminal. Keep the prior reader to distinguish delayed release from mere equality of final targets.

**Results.** [The moved hold](../native/emerge_skia/src/tree/tests/motion/adjacent/moves.rs) passed on both axes. The reoffer moved A from 300px to 296px and B from 170px to 179px by 1.1s. At 1.2/1.6/2s A took 292/246/200px, the passive destination peer 108/154/200px and B 188/354/520px. Loss at 2s did not retire motion; retry did. Pinned 300/170px still replayed. Promote T0568 for the moving hold’s original deadline rather than a private clock key. Default Rust 1,024 / 8 ignored; CPU 995 / 7; 17 public controls passed.

## 155. New peer before and at the migrated deadline (T0582; D2, D31)

Reuse §154’s displayed move. Make the passive destination peer start its own 40px→fill clock at 1.4s or exactly 2s. Refuse layout and lose the first candidate before retrying. Check both axes with cancellation 400ms later or completion after two seconds. Verify the original A and B deadlines independently of the late peer, including unused space, restored passive fill, pixels and local picks.

**Results.** [The migrated release matrix](../native/emerge_skia/src/tree/tests/motion/adjacent/moves.rs) preserved 269/271, 246/354, 223/437 and 200/520px for the original owners. The new peer started at 40px even on a failed deadline attempt. It either gave up its clock and filled the remainder at 1.8/2.4s or reached 200px on its own 3.4/4s deadline. Unused portions were clear and untargeted until filled. No motion remained after the last observed release. Promote T0582. Default Rust 1,025 / 8 ignored; CPU 996 / 7; 17 public controls passed.

## 156. Two unshown parent edits and a new root (T0579; D2, D31)

Run a three-cycle 40px→fill animation beside a passive fill. Wrap the root before or after two moves, reversing the patch record order independently. Unlike a historical orphan, use a reachable temporary lane removed without a drawing. Fail layout at 600ms, 1s or 2.1s, then compare retry, next sample and release to ordinary layout on both axes. Preserve the old attachment and reader. Check parallel and cross offers where admitted.

**Results.** [The wrapper matrix](../native/emerge_skia/src/tree/tests/motion/pixels/moves.rs) passed all 48 cases. Parallel fill moved from a 100px goal to 80px, giving 64/40/44px at the three retries. As in §152, finite fill cannot move across the distributing axis, so the perpendicular branch uses a 160px literal goal, giving 112/40/52px. All runs released at 3s regardless of record or wrapping order. The failed preflight left the old hits and raster intact. Promote T0579 for retained multi-edit occurrence and phase continuity, not intermediate orphan storage or a paused box. Default Rust 1,026 / 8 ignored; CPU 997 / 7; 18 public controls passed.

## 157. Transport both forecasting siblings (T0567; D2, D31)

Move the 1s finite and 2s looping siblings together at 600ms into a different parent with a third charge. Use a fixed third participant in the admitted forecast pool. Compare the resulting 500px budget to a direct 500px lane. Check independent forecasts at 750/900ms, finite release at 1s and continuing loop reset at 2s, both orders and axes, preserving attachments and the old reader.

**Results.** [The transferred forecast](../native/emerge_skia/src/tree/tests/motion/feedback.rs) matched the 500px control byte for byte with either order at 0.5× and 2× on both axes. Both carried the 202/296px charges at 600ms, repriced from the new budget at 750/900ms, filled exactly 500px at 1s, and reset to 300/200px at 2s. Both original attachments stayed live. Promote T0567 for moving both clocks to a new pool with a fixed 100px charge, not for admitting an additional passive weight or inspecting a forecast cache. Default Rust 1,027 / 8 ignored; CPU 998 / 7; 17 public controls passed.

## 158. Failed joint release with a real Nearby ghost (T0336–338; D5, D29, D31)

Exercise the session clock and live tree together. Display a weighted 1→3 change in a fixed 600px Row and optionally remove an installed front overlay at the start. Keep its nonzero exit endpoint distinguishable from cleanup. At 999999µs pin the installed picture and hit routes. Fail actual layout preflight at the deadline, once or for 1,000 successive millisecond polls. Check bounded attempts on one output opportunity, unchanged installed pixels, absent ghost input and no cleanup credit. Retry with no further edit; require terminal delivery before separate cleanup and idleness. Separate unchanged offer from a genuine 600→800px parent change; an edited change destination may need a fresh interval under D31.

**Results.** [The clock/tree test](../native/emerge_skia/src/tree/tests/motion/exit/retry.rs) passed all 12 cases. With persistent failure, 1,000 polls led to eight layout attempts at 1000/1016/1048/1112/1240/1490/1740/1990ms, then recovery at 2240ms on the original opportunity. A single failure retried at 1016ms. The pinned raster and all 800 sampled routes stayed intact. The front exit remained visibly half red at delivery, with only the underlying live button answering, then disappeared on a separate cleanup. Delivery alone advanced the opportunity and invalidated the stale failure ticket. The unchanged lane settled at 450/150px. A true parent edit retargeted from the last displayed width (390→495→600px in the earlier pin control), not an instant jump to 600px as on `main`; this is the existing change policy, not regular keyframe repricing. The clock disarmed in every case. Promote T0336–338 for bounded failure, retry and cleanup, not legacy decode policies, the separate T0335 viewport case or actor scheduling under load. Default Rust 1,028 / 8 ignored; CPU 999 / 7; 21 public controls passed.

## 159. Late font registration on a refused deadline (T0555; D5, D31)

Pin fallback `Wavy raster` at 999999µs in a fill→fill El sharing a Row. Publish Lobster at 1s, alone or with a padded root edit, 800×120 viewport and 2× scale. Refuse layout, then retry from accepted inputs only. Require new glyph pixels even at unchanged bounds, an independent unanimated comparison with the registered face, matching local picks and unchanged old replay after release.

**Results.** [The late face test](../native/emerge_skia/src/tree/tests/font_publication/deadline.rs) preserved fallback pixels through refusal and recovery. The font-only retry changed the glyph raster with the same label bounds. With padding, viewport and scale changes the label started at device (20,20) and occupied 380px. Both retries matched independent unanimated trees in every frame, byte and sampled local pick, then went idle. Promote T0555 with the supported allocation on the label’s El, not direct Text keyframes. Default Rust 1,029 / 8 ignored; CPU 1,000 / 7; 16 public controls passed. Full seed-17 Mix checkpoint: 1,461 passed (15 doctests, 1,446 tests), 49 excluded.

## 160. Failed and coalesced fill retargets (T0421–422, T0424, T0426, T0428, T0431; D5, D31)

Reproduce 40→300 over 2s and the displayed 105px at 500ms. Accept a 450px destination and either reverse before Measure, refuse preflight then reverse, retry, or cancel. Check the original 137.5px sample and deadline on reversal, a fresh first-display origin on retry, and independent installed pixels, routes and quiescence. Include a cancelled first run and a reversal at the original deadline, distinguishing same-offer release from a genuine reoffer per §158.

**Results.** [The seven-path check](../native/emerge_skia/src/tree/tests/motion/sidebar/replacements.rs) kept 137.5px at 750ms and the 2s deadline across both unmeasured reversals, even with 9s replacement timing. Retry of B started at the installed 105px at 750ms, then reached 243 and 450px. That is first-display time, not `main`’s acceptance-time 191.25px. The original deadline released to 300px; a genuine 800px reoffer instead started 105→252.5→400 at that instant (§158). Cancelling the first or running change left no ticking history, and prior readers still replayed. Promote T0421/422/424/426/428/431 for source, retry, cancellation and release authority under the retained clock rules, not old generation or transaction storage. Default Rust 1,030 / 8 ignored; CPU 1,001 / 7; 17 public controls passed.

## 161. Identical regular declarations after a detour or remount (T0427, T0429; D2, D31)

Display a 40px→fill keyframe at 170px in a 600px Row. Compare an unchanged submission, same-name remount, and replacing the target by weight 3 before restoring the original declaration at 750ms. Vary admission failure, failed preflight, discarded draw and displayed replacement. Check both full and sparse submissions, attachment, the 250ms of elapsed time and completion. Distinguish replacing the authored table from merely moving a continuing owner (§147).

**Results.** [The seven histories](../native/emerge_skia/src/tree/tests/motion/sidebar/replacements.rs) agree between full and sparse submissions. Only removal and reinsertion changed the attachment. Both a new occurrence and restoration after an installed replacement started at 40px, reached 105px at 1s and released at 1.75s. An unchanged submission or rejected declaration kept 235px at 750ms and released at 1s. Original readers kept 170px and their local hits throughout. Promote T0429. Default Rust 1,031 / 8 ignored; CPU 1,002 / 7; 19 public controls passed.

**T0427 needs a decision.** A is a 1s 40px→fill regular keyframe alongside a passive fill. B changes only the final key to weight 3, making its target 450 instead of 300px. A was installed at 170px at 500ms. Accept B then return to the identical A at 750ms without installing B. The current renderer restarts at 40px whether B was never laid out, refused at preflight, or sealed and dropped. At x=150 the next displayed frame changes from the red owner to its blue sibling (local x=110). At 1s it is still blue (local x=45). The archived failed-preflight case instead continues A to 235px then 300px, keeping x=150 red. `Motion::bind` removes a different regular specification immediately, before the new run gets an installation receipt. This is not §147’s continuing pair: the animation table itself was replaced. The regression checks full/sparse, pinned output and pick agreement but intentionally does not choose a reversal policy. Recommend restoring the original elapsed run for identical A on the same occurrence if B was never installed. Do not recover across remount or displayed replacement.

## 162. Resume the displayed regular clock on an unshown reversal (T0427, §161 follow-up; D2, D5, D31)

User approved resuming the original elapsed run for identical A on the same occurrence when replacement B never appeared. Strengthen §161 first. Preserve the current presentation rules on displayed replacements, true removal, a new table, and independent change targets. Carry at most one installed origin per regular owner while a replacement is pending. Reuse the display acknowledgement boundary so later claims cannot commit a newer replacement. Reapply the current declaration at elapsed phase, not an old frame. Check repeated detours, timing, late receipt, and ordinary paint alongside an independent change. Rebuild the NIF, run full native, CPU and Mix checks, strict Clippy and sparse/heap controls. Commit before the next audit group.

Include T0549’s post-entrance reversal in the same pass: vary regular ink while another field has independent timing, check the selected clocks after a failed layout. Do not equate this with the earlier split-phase handoff in T0547.

**Results.** Before the repair the strengthened §161 check failed on the first unmeasured reversal (40/105px, still active). [Motion](../native/emerge_skia/src/tree/motion.rs) now carries one interrupted regular origin per track. It keeps the granting declaration for equality, installation time and any installed content source, not a chain of tracks. The same funded installation counter used by §147 covers replacement tickets; intervening unshown tables do not overwrite the origin, and a late claim cannot commit a newer detour. A match samples the current declaration and refits the current offer. No withdrawal, attachment change or displayed replacement inherits the old origin.

[Full and sparse submissions](../native/emerge_skia/src/tree/tests/motion/sidebar/replacements.rs) now agree at 235/300px and idle at 1s; displayed and remounted controls remain 40/105px. Resizing to 800px produced 310→400px, versus 40→130px after withdrawal. [Late ink](../native/emerge_skia/src/tree/tests/motion/disjoint/detours.rs) distinguished a delivered B after C was accepted from a dropped B, without changing the 800ms size deadline. [After entrance](../native/emerge_skia/src/tree/tests/motion/disjoint/box_handoff.rs), a refused translation reversal preserved 12→16→24px at 800/1200/2000ms and the 400/800ms independent width/height changes. A real target edit during capture was necessary; unchanged axes release to authored sizes. [Installed natural sources](../native/emerge_skia/src/tree/tests/motion/viewport/distribution.rs) of 40 or 60px still gave 460 or 465px at 75% despite 100px of latest demand. Promote T0427 and T0549 for restoring the selected clocks, not split admission of a single multi-field table.

Default Rust 1,034 / 8 ignored; CPU 1,005 / 7. Both strict library Clippy checks passed; 23 existing test warnings. Rebuilt release NIF, 19 public controls and full Mix seed 17 (1,461 passed, 49 excluded). All eight 5k/32 sparse workloads had zero warm heap calls and zero passive visits. Six fitting 20k edits had zero heap calls from apply through seal. Default 20k rows delivered a frame (563.44 MiB peak above started RSS).

## 163. Refused regular motion and release with a pending edit (T0434, T0525; D5, D31)

Exercise a paint-only edit to a moving or completing fill and a new weighted run over an installed one. Refuse preflight, discard a sealed candidate and retry without a new edit. Compare every pixel and local pick to an ordinary tree, full and sparse. Distinguish the existing deadline from a replacement awaiting its first installation; no legacy endpoint-query injection.

**Results.** [Six paths](../native/emerge_skia/src/tree/tests/motion/sidebar/replacements.rs) matched literal frame geometry, complete rasters and sampled local picks. Changing opacity to ¼ at 750ms or 1s preserved 235→300px or 300px and the 1s deadline. Replacing the goal with weight three at 250ms kept the 105px installed reader through refusal and discard; retry displayed 40px at 400ms, 245px at 900ms and 450px at 1400ms. Promote T0434/525 for refused computation, unpublished output and retry, not separate source/target query counters. Default Rust 1,035 / 8 ignored; CPU 1,006 / 7; 17 public controls passed.

## 164. Same-target retry across an entrance release (T0430, T0548; D5, D31)

Resubmit the pending destination at the exact handoff. Fail preflight and drop release output; retry unchanged or after a delay. Check opacity, width and regular paint against ordinary geometry, ink and routes across all three deadlines. The retained origin is the first displayed release, not the failed sample.

**Results.** [The handoff](../native/emerge_skia/src/tree/tests/motion/disjoint/opacity_handoff.rs) matched ordinary boxes, complete rasters and sampled local picks on both ingresses. Delivery at 400ms or 650ms gave width 30, opacity ¼, X=8. After 200ms the same group gave 54, 0.2578125 and 10; width settled at 400ms elapsed, opacity at 800ms and translation at 1600ms. Both the dropped release and the refused layout started nothing. The 200ms reader retained its follower hit. Promote T0430/548 for the same-target and regular handoff retry under installed-time rules, not `main`’s failed-attempt clock or early geometry hold. Default Rust 1,036 / 8 ignored; CPU 1,007 / 7; 24 public controls passed.

## 165. Cancel or skip a regular successor (T0550–552; D5, D31)

Replace the successor during a captured entrance. Test withdrawal while its release is in flight, receipt isolation and actual reference lifetime. On both axes compare cold second-segment samples after no missed cycle or a thousand, for once, 500 repeats and infinite repeat. Compare ordinary frames, pixels, local hits, bounded retained layout work and idle state. Do not retain obsolete generation objects.

**Results.** [The cold successor matrix](../native/emerge_skia/src/tree/tests/motion/disjoint.rs) matched ordinary boxes, RGBA and local picks. At 750ms into 32→64→24px the second segment gave 44px. At 499 and 1000 skipped cycles only unfinished repeats still showed 44px; exhausted finite clocks held 24px and stopped. No skipped case took more retained pass visits than its direct control. Withdrawing the pending successor gave 60px even after the stale release claim. A retired declaration page held one reference until ordinary `Publisher::collected`; collection released the weak table before observing the replacement frame. Weak entrance start and end receipts both expired while the initial drawing replayed. Promote T0550–552 for the installed pixel successor, not a pending symbolic geometry sub-clock. Default Rust 1,037 / 8 ignored; CPU 1,008 / 7; 4 public controls passed.

## 166. Lost output inside dependent parent intervals (T0471–473, T0478, T0483; D5, D31)

Reject a real raster candidate in the pixel segment after a viewport key, both with and without a previous sample in that segment. Compare the parent, dependent and residual charges and picks before refusal, at retry and joint completion. Exercise a repeating mixed parent and a looping pixel wrapper at a child deadline separately. Distinguish current ordinary allocations from the removed parallel witness and private corruption hooks. Keep the existing scaling and release fixtures.

**Results.** [The 24-path check](../native/emerge_skia/src/tree/tests/motion/viewport/boundaries.rs) verified both axes at 0.5×/1×/2×. Every refusal preserved installed pixels and all sampled main-axis picks. With or without prior sampling of the second segment, retry at 1750ms gave 272.5/427.5 in 700px; both released to 400/400 at 2s. Mixed-parent retry gave 141.25/208.75 in 350px at 750ms. A repeating pixel wrapper gave 152.5/152.5 at 2100ms and 100/100 at wrap. The latter uses a 200→600px outer host; viewport keys on a root with a container child were refused (`viewport length keys require independent ordinary El leaves`). Promote T0471–473/478/483 for real refusal, current charges, both prior-sample paths and retry, not deliberate corruption of historical parallel policy records or a shared ancestor forecast. Default Rust 1,038 / 8 ignored; CPU 1,009 / 7; 17 public controls passed.

## 167. A parent wraps while the child is still moving (T0486, T0491; D6, D31)

Unlike §134, the child is only halfway done at the 2s wrap. Run the exact archived sparse schedules for pixel 600→800 and mixed 200→fill parent loops in a 600px viewport. Compare a near-boundary sample and an omitted boundary. Verify both axes, pixels, local coordinates and eventual finite release. Check whether the prior offer or the current one sets the boundary before deciding the audit outcome.

**T0486/491 need a decision.** This is a discontinuous parent reset during an unfinished child, not continuous growth after a sibling finished (§130), a reset of the child's own clock or a simultaneous release (§134). A Row or Column repeats every 2s. A red 40px→fill child takes 4s and shares the parent with a passive blue fill. There are no gaps or insets. At 2s the parent resets and the child is halfway through its one run. [Both axes](../native/emerge_skia/src/tree/tests/motion/viewport/boundaries.rs) gave the following logical sizes:

| Parent loop | Last archived opportunity before reset | Parent at 2s | Red at 2s, retained / main | Red at 2.5s, retained / main | Red at 4s, both |
| --- | --- | ---: | ---: | ---: | ---: |
| 600→800px | 750px at 1.5s | 600 | 170 / 207.5 | 218.125 / 236.875 | 300 |
| 200px→viewport fill | 550px at 1.75s | 200 | 70 / 157.5 | 108.75 / 155.625 | 100 |

Retained evaluates `40 + (current_room/2 − 40) × elapsed/4s`. `main`’s assertions match advancing to 50% against the previous sample’s offer, then continuing over the remaining 2s toward the new joint goal. At 2s the mixed lane is 70 red / 130 blue rather than 157.5 red / 42.5 blue. A click at 120 hits blue at local 50 rather than red. At 190 in the pixel case blue wins at local 20 instead of red. Sampling at 1999ms gave 169.885 red in the mixed lane and 219.885 in the pixel lane: the reset can visibly shrink the child. The retained 2.5s sizes were identical whether or not the 1999ms or 2s opportunities ran. Removing the loop after the 4s release gave 300/300 and idle in all twelve cases.

Recommend keeping the current-offer rule: previous sampling opportunities should not determine which child receives a click at the same time. Record as a changed contract if approved. The check currently asserts the original deadline, pre-wrap geometry, full charges, edge ink and local picks without choosing the disputed post-wrap split. No production change.

Default Rust 1,039 / 8 ignored; CPU 1,010 / 7; 17 public controls passed. T0486 and T0491 remain Partial.

## 168. Apply the current parent offer on every reset (T0486, T0491; D6, D31)

User approved retaining §167's current-offer result. Assert the exact split before, at and after reset, and the distinguishing blue hit and pixel at reset on each axis. Record both as Changed without changing renderer behavior or the audit baseline.

**Results.** [The twelve schedules](../native/emerge_skia/src/tree/tests/motion/viewport/boundaries.rs) verified the current-offer formula through release. At 2s the mixed loop gave 70/130px, the pixel loop 170/430px. The blue sibling answered at 120 and 190 respectively with local coordinates 50 and 20. Both full and skipped histories gave 108.75px or 218.125px at 2.5s, then 100px or 300px at 4s and idle after loop withdrawal. T0486 and T0491 are approved changes, not parity witnesses. Default Rust 1,039 / 8 ignored; CPU 1,010 / 7; 17 public controls passed. No renderer change.

## 169. Joint release with new allocation inputs (T0514–515; D5, D6, D31)

At the first opportunity after a mixed sibling loop resets, change padding, viewport and scale together. Separately toggle a fixed peer’s scroll port in either direction at a finite deadline. Reject preflight before retry; pin the old scene. Verify the current allocation, all ordinary local picks, continued loop and retirement after withdrawing only the loop. Test admission rather than assuming a third scrollable peer is supported.

**Results.** [The mixed-group regression](../native/emerge_skia/src/tree/tests/motion/feedback/several.rs) exercised both axes and 0.5×/1×/2×. The combined 600→800 viewport edit and 10px inset yielded 559/221px at 2100ms and 580/200px at 4s. The port edit left 267.5/322.5px at 1100ms, then 390/200px at 4s. Every sampled local route, scroll membership and interior pixel agreed, the pinned reader kept the old membership and ink, and withdrawing only the loop left idle. An overflowing fixed peer with hidden chrome is necessary to observe the port. It sits beside the 590px group in its outer linear parent: a direct scrolling forecast participant, even inside a fixed El, was refused (`regular fill width requires passive allocation peers`). Promote T0514/515 for joint model/display edits and real port membership on the release publication, not that unsupported allocation role or the removed seed set. Default Rust 1,040 / 8 ignored; CPU 1,011 / 7; 37 public controls passed.

## 170. Withdrawal during a coupled hold (T0508; D5, D31)

In the existing two-finite/one-loop driver, cancel the longer finite owner after the earlier finisher starts its hold. Check the original remaining interval, the ordinary residual at release and the continuing loop. Try the historical passive fill and, if unsupported, a fixed charge. Check both axes and both orders without reopening admission.

**Results.** [The cancellation test](../native/emerge_skia/src/tree/tests/motion/feedback/several.rs) matched the original reference through the start of the early hold at 750ms. Passive fill beside the continuing loop was refused, so the accepted cancellation left an 80px fixed charge at 850ms. The early finisher carried 336.79016px, moved halfway toward the current residual at 925ms (451.11353px), reached it at the original 1s deadline (558.0173px) and followed it through the 2s wrap (744px). Both axes and both orders agree on hits and ink. Promote T0508 for the retained hold deadline, not passive fill admission in that group. Default Rust 1,041 / 8 ignored; CPU 1,012 / 7; 17 public controls passed.

## 171. Local arrivals, Nearby roles and foreign clocks (T0376–378; D2, D31)

Join a third finite run after an early finisher. Cancel the remaining movers or let them finish. Independently move a Nearby clock from Above to Below with a five-second ordinary sibling. Compare full geometry, RGBA and hits against ordinary poses. Check an actual remount and separate finite versus looping paint deadlines; nonfinite timing must be refused without changing the running declaration.

**Results.** [The publication test](../native/emerge_skia/src/tree/tests/motion/withdraw.rs) compared all frames, raster bytes, sampled picks and individual ticking owners to the expected sequence. At 1s the Row gave 200/120/280px. The 1.5s join gave 200/160/40px. Cancellation at 1.75s gave 200/200/200px immediately; otherwise the newcomer finished at 3.5s. Moving Above→Below preserved the paint attachment and phase. The three-cycle clock stopped at 3s while a loop continued past the foreign ordinary deadline of 5s. Removing and reinserting the host reset both foreign children but left the Row settled. NaN and infinite paint durations were refused. Promote T0376–378, not the retired group ledger. Default Rust 1,042 / 8 ignored; CPU 1,013 / 7; 32 public controls passed.

## 172. Natural retry ownership and dual-axis admission (T0458–459; D5, D31)

Close the §117 timing comparison by proving whether the actual measured run survives a discarded first drawing and a discarded later sample. Keep first delivery as phase zero. Check the original two-content-axis declaration explicitly, with a matching two-literal control and a refused live edit during interpolation at 0.5×/1×/2×. Do not infer joint natural-size support from separate clocks.

**Results.** [The label tests](../native/emerge_skia/src/tree/tests/motion/labels.rs) verify the same weak run identity from the measured but lost 100ms sample through every retry and terminal at 1200ms. Delivery at 200ms gave zero, not `main`’s acceptance-time 10%; 300ms gave 10%. The refusal and reversal controls in §117 distinguish which edit actually bound. Dual content targets were explicitly rejected at mount and on full/sparse replacement (`group size requires a literal pixel dimension`). At three scales the accepted literal control retained its wire, reached 40×20, 80×40 and 120×60 with exact edge pixels and picks, then retired. Promote T0458 for preserving the measured run under the mandatory first-install clock, T0459 for the audit’s explicit refusal alternative and positive control, not joint content support. Default Rust 1,043 / 8 ignored; CPU 1,014 / 7; 16 public controls passed.

## 173. Exhaustion at a ready entrance handoff (T0544–545; D4, D5, D31)

Exhaust a real workspace grant while both dimensions and regular paint are ready to take over. Check failure before sealing, after sealing and after delivery but before retiring the completed entrance. The rejected additional field must not take an endpoint, change any sibling geometry or shift the installed release clock. Keep identifier exhaustion separate (T0543).

**Results.** [The quota-bound release](../native/emerge_skia/src/tree/tests/motion/disjoint/box_handoff/fade.rs) refused the third operand in all four windows, retained the exact same pending release point, then recorded its 400ms installation once. Collection dropped the last release reference. Width, height and translation reached 54/14.5/12 at 600ms, 78/18/16 at 800ms and 78/46/24 at 1200ms, then idle. Literal controls matched frames, rasters and picks. Promote T0544–545 for atomic group preservation under real exhaustion, not a legacy numeric generation. Default Rust 1,043 / 8 ignored; CPU 1,014 / 7; 24 public controls passed.

## 174. Equal width is not an interchangeable move source (T0399/588; D4, D5, D31)

Try to move a 170px cell into a second Row and arm a new pixel change in the same patch. Compare a running fill, a binding fill cap and plain 170px. Stage another valid edit in both record orders, check rejection does not replace either track, and exercise an admitted move with the same visible width. Use real source qualification, not an injected impossible mixed charge.

**Results.** [The two-lane test](../native/emerge_skia/src/tree/tests/motion/adjacent/moves.rs) verified identical 170px red ink from three sources. Only the plain source could move and arm at 170, then retarget to 100 via 135. The capped 170/430 and running 170/105 sources were refused in either attribute order. Neither the move nor the companion replacement took effect. Both original runs continued to 300/170 at 1s, 300/300 and idle at 2s. Prior readers kept their pixels and local hits. Promote T0399/588 for structural atomicity and source compatibility; no injected legacy charge or private track snapshots. Default Rust 1,044 / 8 ignored; CPU 1,015 / 7; 17 public controls passed.

## 175. Same terminal width, distinct residual allocation (T0406/523/528–529; D4, D5, D31)

At a weighted release keep red at 450px but change blue’s remaining allocation from 150px to 300px by changing both the parent and peer. Compare paint-only and changed offers, including a reversed then restored child order. Fail preflight and drop the measured terminal; require retry against the accepted model, not an old order or cached share. Check regular and change timing independently, without a private corruption hook.

**Results.** [Six weighted releases](../native/emerge_skia/src/tree/tests/motion/sidebar/replacements.rs) covered regular and change ownership with paint only, reoffer or reoffer after a real order reversal. Invalid duplicate edges changed nothing. Accepted order restoration, failed preflight and discarded release left the 245px reader intact. The same 450px half-opaque terminal had a 150px or 300px blue peer; x=700 was clear or blue-local 250 respectively. Cold literal frames, all pixels and both local pick sweeps matched through retry and the next idle draw. Promote T0406/523/528–529 for charge and release authority under retained edits, not rejecting a valid topology round trip or fabricating corrupt preimages. Default Rust 1,045 / 8 ignored; CPU 1,016 / 7; 17 public controls passed.

## 176. Four length spellings and four owners (T0553; D5, D29, D31)

Enumerate pixel, natural, fill and weight-three pairs for regular, enter, change and exit in a 600px lane on both axes at three scales. Establish explicit admission rows for this fixture. For accepted pairs compare quarter samples to fresh literal scenes, including residual picks and pinned replay; remove through the real installed exit path. Do not equate refused pairs with positive support.

**Results.** [The pair matrix](../native/emerge_skia/src/tree/tests/motion/length_pairs.rs) ran 408 configurations (the original 16 pairs plus a nonconstant 40→120px control × four owners × two axes × three scales). All regular pairs, non-content changes, pixel entrances/exits and the horizontal pixel→fill entrance ran: 189 accepted. The remaining 219 were refused for this specific lane and inner El, not a blanket claim about text labels or accordions. Every accepted case matched five fresh literal rasters and every main-axis inverse pick, then replayed the pinned first drawing. Exits had only blue follower hits. Promote T0553. Default Rust 1,046 / 8 ignored; CPU 1,017 / 7; 25 public controls passed.

## 177. Owner matrix at foreign resets and coupled releases (T0559–560; D5, D31)

Reuse §176’s four owners for 40px→fill under a resetting 200px→fill parent or beside a 200px→fill peer. Check each admission, terminal refusal and late retry across both axes and scales. Require exact retained pixels and local picks on either side of the change and in the uncovered tail; distinguish unsupported sites from successful releases.

**Results.** [The foreign-owner matrix](../native/emerge_skia/src/tree/tests/motion/length_pairs.rs) checked all 48 combinations. Only regular 40px→fill is admitted with these foreign clocks. The mixed parent’s 245.625/304.375 at 1750ms became 110/110 on the 2100ms retry. The sibling loop’s 231.25/305 and clear tail at 750ms gave way to 280.3/319.7 at 1100ms. Both refused preflights retained the finite clock. Successful retry left only the foreign owner ticking. Cold raster and inverse picks matched, including replay. Promote T0559–560 for every admitted owner, not wider support. Default Rust 1,047 / 8 ignored; CPU 1,018 / 7; 17 public controls passed.

## 178. Natural and nested release authority (T0489/535; D5, D6, D31)

Refuse terminal delivery of equal-extent natural↔literal parent transitions: the two endpoints have different child allocations even though both are 600px. Check retry and following quiet turn against ordinary frames. Separately fail a dependent finite child at its own or its parent’s coincident deadline in a supported pixel-offer lane. Neither owner may retire prematurely. Distinguish the unsupported nested natural/finite combination.

**Results.** [The dependent boundary test](../native/emerge_skia/src/tree/tests/motion/viewport/boundaries.rs) verified rejected raster delivery at 2s, retry at 2.1s and quiet 2.3s output on both axes at three scales. Equal 600px parents moved through 160/440 and released to either 20/580 or 300/300. Nested 200→600px and 40px→fill clocks released together or child last: only outstanding clocks survived failure. All recovered pixels and main-axis local picks matched cold ordinary scenes. A finite fill child under the parent animating to content was refused. Promote T0489/535 for full natural allocations and dependent release authority separately, not that unsupported combination. Default Rust 1,048 / 8 ignored; CPU 1,019 / 7; 21 public controls passed.

## 179. Concurrent, unexpired screenshot requests (T0137; D5)

Distinguish a timed-out reader (§100 and the high-risk checks) from two valid requests for the exact same region. Pin a red installation. Request it again before any edit, then request pixels and PNG after a blue installation while red is still pinned. Observe the actual responses, pin count, release and recovery. Compare the public contract to `main`’s on-demand capture path before deciding how to classify. No production change.

**Results before the §180 correction.** On `main@1807828`, `src/lib.rs::capture_renderer_frame` used `request_capture` and `wait_for_capture` for Wayland GL/Vulkan and on-demand DRM. One completed generation could satisfy two pending requests. [The current NIF](../native/emerge_skia/src/session/capture.rs) instead admits one capture per renderer before enqueuing the pin. [The new stage case](../test/emerge_skia/stage_isolation_test.exs) pinned a red pixel on revision 2. A second identical request returned `{:error, :busy}`. After revision 3 installed blue, both pixel and PNG requests were still busy. The original caller got red; the next admitted caller got blue from revision 3. No extra pins. This is a public concurrency difference, not just removal of the generation store.

Six runs each passed on binary headless and private Weston Wayland raster and hardware OpenGL. The first combined input experiment required a Sway pointer fixture absent on Weston; kept the original click test intact and isolated the capture case so no seat injection is needed. All 73 headless stage controls passed. Default Rust 1,048 / 8 ignored; CPU 1,019 / 7; 14 public controls passed. No renderer change. Recommend keeping one capture per renderer, documenting `:busy` for overlapping calls, and classifying T0137 as Changed. Any future sharing would have to respect installation identity, independent deadlines and bounded memory. This recommendation was rejected; see §180.

## 180. Serve overlapping screenshot callers (T0137; D5)

User decision: a screenshot is an idempotent read. Valid concurrent requests must receive a screenshot, not `:busy`. Retain one capture worker and one pinned installation per renderer at a time. Queue bounded request metadata, share a pin and encoded result across matching pending requests and apply per-caller deadlines. Excess demand waits off the schedulers within the original timeout. Keep rendering, input and stop independent; no idle readback, invented pre-upload image or substitution for an already pinned frame.

Replace the exclusive-admission assertions with live concurrency, differing formats/regions, independent timeout, over-capacity and shutdown cases. Observe actual pin count and installation serials. Verify the default public path, headless stages and private Wayland renderers, plus Rust suites, feature checks and a matched full Mix run. Update the public docs and audit.

**Implementation.** The new [public burst test](../test/emerge_skia/headless_grayscale_test.exs) reproduced `{:error, :busy}` before the change. [The renderer queue](../native/emerge_skia/src/session/capture.rs) keeps at most 32 waiting descriptors in addition to the batch being served. The first waiting request selects the next region and encoding. All matching pending callers share one dispatcher pin, readback, encoding and reply binary. A later arrival never inherits an earlier pin. The same lock protects queue admission and the final idle transition. Each reply retains its own deadline; the worker uses the latest deadline in a batch so a shorter wait cannot cancel the others. The [reply process](../lib/emerge_skia/native.ex) retries capacity contention with capped backoff inside the original timeout. The renderer’s ordinary control, shutdown and global worker bounds remain unchanged.

**Results.** Ten runs of the 96-caller public burst passed without extra frame deliveries. [Stage probes](../test/emerge_skia/stage_isolation_test.exs) confirmed one red reader kept its pin while eight matching blue readers shared a single later pin. A shorter wait expired without cancelling 31 others in its batch. An additional request beyond capacity timed out rather than reporting busy. Queued RGB/PNG, independent regions and stop with queued callers passed. Six focused headless repetitions and 74 stage controls passed. A first exploratory run started before the rebuilt Elixir module reached the isolated stage build and returned the old busy error; matched builds passed. Six private Weston repetitions each passed for raster, hardware GL and Vulkan. Full matched Mix: 1,462 passed, 49 excluded. Promote T0137. Default Rust 1,048 / 8 ignored; CPU 1,019 / 7; 15 public controls; strict library Clippy passed default, CPU, stages and combined Wayland/DRM. No physical display used.

## 181. Actual default Wayland selection (T0148; D8)

Launch a private Wayland window with the renderer omitted, `api: :auto`, explicit OpenGL and raster. Compare startup, selected API and installed pixels in matched GL, GL+Vulkan and no-GL builds. Check `main` and the current public default before choosing the selection policy; do not silently change startup behavior.

**Results and decision needed.** [The private Weston probe](checkpoints/wayland-selection.exs) reproduced `unsupported Wayland renderer auto/auto` on all four builds, both with `renderer` omitted and with explicit `api: :auto`. The same windows delivered the expected red pixel through explicit raster in all four builds, explicit hardware OpenGL in both GL builds, and explicit hardware Vulkan in both Vulkan builds. Uncompiled explicit APIs were refused. This is [selection](../native/emerge_skia/src/session/wayland/mod.rs) before connection, not missing compositor or hardware support. No renderer change. Default Rust 1,048 / 8 ignored; CPU 1,019 / 7; 31 public controls passed.

`main@1807828`’s `ensure_wayland_rendering_api_supported` and `selected_rendering_api_for_config` chose OpenGL for automatic Wayland, but refused `:auto` entirely in a build without GL. The current [public default](../lib/emerge/config/renderer.ex) promises an available API for the output and build. Recommend GL when compiled, otherwise Vulkan if compiled, otherwise raster. Preserve D8’s startup-only fallback for proven GPU unavailability, hard device constraints and explicit API errors. Keep requested `:auto` distinct from selected. This extends historical selection to builds without GL, so confirm policy before implementation. T0148 remains Partial.

## §182 — Automatic Wayland selection (T0148)

User decision superseding §181's proposal: Vulkan → OpenGL → raster, according to availability. Test the default and explicit `:auto` on each feature combination, including absent Vulkan and software GL. Keep compositor feedback, device constraints, fatal errors, explicit requests and the selected API report independent. Exercise a real installed pixel on private Wayland and verify default, CPU and matched builds. No changes to DRM/headless selection or build defaults.

**Implementation and results.** The new native admission test first failed on `auto/auto`. [Wayland startup](../native/emerge_skia/src/session/wayland/mod.rs) now chooses the first compiled API before requesting surface feedback. In a dual build only a Vulkan `Unavailable` result for `:auto` may try [OpenGL](../native/emerge_skia/src/session/wayland/gpu.rs) on the same thread. An absent/old loader is optional for automatic selection, not for explicit requests. Startup still distinguishes ambiguous identity, validation and runtime errors from absence of a compatible driver. Font admission uses the actual selected renderer, not the request, so CPU fallback does not provision GPU paths.

[The checkpoint](checkpoints/wayland-selection.exs) now asserts the default and `:auto` results against explicit probes and the installed red pixel. Four matching release builds on private Weston, AMD Radeon 890M; columns are normal, then `VK_DRIVER_FILES=/nonexistent`, then additionally `LIBGL_ALWAYS_SOFTWARE=1`:

| Compiled alongside Wayland | Normal | No Vulkan driver | Neither hardware API |
| --- | --- | --- | --- |
| Neither | Raster | Raster | Raster |
| OpenGL | OpenGL | OpenGL | Raster |
| Vulkan | Vulkan | Raster | Raster |
| Both | Vulkan | OpenGL | Raster |

Every automatic report kept requested `:auto`. Explicit unpinned Vulkan without a driver kept D8's raster fallback, not GL. With both APIs available and missing requested Khronos validation, automatic startup failed with the validation error. Four hardware Vulkan tests passed, including explicit device and capture. Default / CPU / Wayland-all Rust passed 1,049 / 1,019 / 1,079 (8 / 7 / 9 ignored), five strict library Clippy profiles and 38 public controls passed. T0148 covers automatic and explicit GL admission; Vulkan priority is the approved selection policy rather than an assertion from the historical test.
Full matching Mix suite: 1,462 passed, 49 excluded.

## §183 — macOS host admission boundary (T0168)

Exercise public window startup against the real `Macos.Host` client with a private Unix socket peer, without starting AppKit. Compare invalid GPU and raster presentation requests with supported automatic, Metal and raster requests. Require no connection or new start request for a refused call; distinguish host admission from actual macOS rendering.

**Results.** [The socket test](../test/emerge_skia/macos/admission_test.exs) starts through `EmergeSkia.start/1`. OpenGL, Vulkan and four explicit raster presentation combinations raised the relevant API errors before a host connection. On the live connection the same attempts interleaved with auto, Metal and raster consumed no request IDs. The peer received only those three supported tags in order, then EOF. This witnesses the historical startup refusal at the shipping host-client boundary: the protocol has no GL or raster-present tag for AppKit to reject. No claim about native Darwin window support. The initial absolute socket path exceeded the Unix path limit; the checkout-relative fixture passed six consecutive runs. Public controls 45 passed, native 1,049 / 8 ignored, CPU 1,019 / 7.

## §184 — Headless OpenGL selection (T0160)

Enable the existing opt-in GL binary, automatic PRIME and explicit GL PRIME tests in an OpenGL build. Compare actual headless startup under the four §182 builds. Distinguish frame output from GPU input and Wayland presentation. Check the historical implementation and retained API assertions before proposing any change.

**Results and decision needed.** Ran `EMERGE_SKIA_HEADLESS_GL_TEST=1 mix test --no-compile --include headless_prime_hardware test/emerge_skia_test.exs:838:873:1035` in the four §182 builds. All three [existing opt-in tests](../test/emerge_skia_test.exs#L838) failed at startup, **including both GL-enabled builds**. Explicit binary GL returned `unsupported output: expected binary headless raster`; automatic and explicit GL PRIME returned `retained headless PRIME output requires a compiled Vulkan producer; requested auto` / `… opengl`. No GL probe is attempted. In both Vulkan builds [explicit Vulkan PRIME](checkpoints/headless-vulkan.exs) validated and released a sync-file frame on `/dev/dri/renderD128`. The same GPU drew via Wayland GL in §182. Neither is evidence of a headless GL path.

`main@1807828`'s `backend/headless/mod.rs` supported explicit GL for both outputs. Automatic binary tried GL before raster; automatic PRIME used GL, not Vulkan. Retained [binary controls](../test/emerge_skia/diagnostics_test.exs#L45) explicitly expect raster for auto and refusal of GL. [PRIME controls](../test/emerge_skia/headless_prime_session_test.exs#L7) and [documentation](../lib/emerge/config/prime_frames.ex) require explicit Vulkan. Both controls passed on every build. The old GL renderer depends on retired scene and cache types. Restoring it requires retained GPU drawing, binary readback and separate DMA-BUF export/synchronization and lease handling, not a feature switch. No renderer or test change. Default / CPU Rust passed 1,049 / 1,019 (8 / 7 ignored); 16 public controls passed.

Recommend restoring explicit GL on both outputs, with automatic selection limited to compatible presenters: GL → raster for binary and Vulkan → GL for PRIME. This changes automatic headless defaults, including potential text rasterization differences; raster-only dithering still requires explicit raster. Keep explicit choices strict, with no CPU fallback for PRIME. Confirm before changing the retained headless contract. T0160 remains Partial.

## §185 — Headless binary GPU drawing (T0160, first part)

Approved: select hardware Vulkan → OpenGL → CPU for automatic binary output; strict explicit requests. Use the retained painter and one bounded asynchronous Skia readback on the context owner. Keep installation, captures, packed formats, dither admission, startup reporting and draw timing distinct. Verify colors, row order, repeated edits, captures and feature/driver combinations on render nodes without KMS. Do not require export extensions for binary drawing.

**Results.** [The private GPU owner](../native/emerge_skia/src/session/headless.rs) submits one Ganesh readback, polls completion while serving controls and uses the existing completed-frame gate, capture pixels and channel packing. No per-frame device wait requested for binary output; Skia may complete a read synchronously. [The 13×9 checkpoint](checkpoints/headless-binary.exs) matched complete raster frame and capture bytes through four colors, transparent gaps, all six formats and PNG capture on AMD Radeon 890M. An initial packed screenshot discrepancy (red 76 vs 53) required Skia Gray8 luminance over white, distinct from Gray8 transport. Tested GL-only, both APIs, Vulkan driver unavailable, and both drivers unavailable (`VK_DRIVER_FILES=/nonexistent __EGL_VENDOR_LIBRARY_FILENAMES=/nonexistent`; forcing software GL alone did not disable GBM). Automatic picked GL, Vulkan, GL and CPU respectively. The explicit GL test and selection control passed six runs. Rust default 1,049 / 8 ignored; CPU 1,019 / 7; five strict library Clippy profiles; 81 public controls. T0160 still awaits PRIME.

## §186 — OpenGL PRIME (T0160, second part)

Approved: Vulkan → OpenGL for automatic PRIME, never CPU. Draw into an independently owned export allocation; share lease/backpressure, stop and credit rules. Check actual sync, dimensions, format, pixels, held allocations and node constraints, including builds with no window presenter. Update the old raster-only / Vulkan-only controls for the approved selection policy, not the general build defaults.
