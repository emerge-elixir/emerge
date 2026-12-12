# Priority 2 — Fractional clips and border coverage

**Plan.** Exercise retained layout and drawing on transparent pixels (D25), not the legacy scene graph or private clip polygons.

- T0192–T0193: draw overflowing opaque ink through a single Column clip and two coincident Column clips at (2, 2.5), 18×9, radius 0 or 4. Compare the whole surface including edge coverage, and confirm the clips really constrain the child. Check picks independently.
- T0289–T0292: use semi-transparent asymmetric and bottom-only borders. Check the full rectangular ring, including edge midpoints and near-corner seams. Exercise patterned edge partitioning with asymmetric widths too, without prescribing a private dash algorithm.
- T1074: omit border color, check that child insets still apply and no ink is added.

If a significant visible difference is reproducible, capture the evidence and stop for discussion. Otherwise verify native and public controls, update the audit and commit.

## Results — stopped at T0193

[Native controls](../native/emerge_skia/src/tree/tests/boundaries.rs) pass for T0192, T0289–T0292 and T1074. The fractional rectangle is byte-identical with one or two clips. The solid rings have exactly alpha 128 throughout (including the top-right and both bottom corners), with no coverage outside. Dashed and dotted bands reach each enabled side without exceeding that alpha. Omitting color yields no ink and insets the child to (2,4), 97×43. Nested rounded and rectangular picks agree with the single clip.

**T0193 remains open.** The original `rounded_clip_is_idempotent_at_fractional_edges` required a second identical clip to leave the raster alone. The new native comparison failed on 32 pixels. The same issue is reproducible with public Columns, without inspecting internal clip structures. Run [this failing comparison](checkpoints/fractional-clips.exs) in each revision's own matched build:

```sh
MIX_ENV=test mix run --no-compile plans/checkpoints/fractional-clips.exs
```

Three runs per revision with `render_to_pixels` on a 24×16 transparent surface:

| Build | Rectangular changes | Radius 4 changed alpha samples | Largest change (x,y): single → nested |
| --- | ---: | ---: | --- |
| retained `e656d1c` | 0 | 32 | (6,11): 128 → 64 |
| `main` `1807828` | 0 | 46 | (2,4): 151 → 53 |

The legacy primitive test does not establish that the public Column scene worked on `main`. Its renderer skipped a matching active single clip in some paths. Retained `tree/paint/clips.rs` applies each rounded mask in turn. Applying half coverage twice explains 128 → 64. No renderer change, ignored test or golden for compounded alpha. Decision needed: should consecutive identical rounded clips in the same coordinate system with the same effective coverage act as one? Do not merge distinct transforms, relaxed clips or different shapes just because local rectangles agree.

Default native 828 passed / 8 ignored; CPU-only 801 / 7. Public border, transform and scrolling controls 34 passed. The separate comparison above exits nonzero on radius 4.
