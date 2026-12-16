# Retained workspace demand

Separate from [render caching][cache]. Reduce actual reservations and their
credits together. Keep the 512 MiB default, 80% spare headroom, five pinned
readers, editor limits, and input from the last successful installation.
[Interaction][why] is a measurement, not an eligibility rule.

## Work

- [x] Measure publication cost before changing the writer (`7566eccb`).
- [x] Count possible inline hits and masks during staging (`58365a48`).
- [x] Price draw commands by contribution in the same delta (`58365a48`).
- [x] Share long multiline row data across ink and bands (`dc8edb94`).
- [x] Check sparse edits, pinned readers, allocator gates, maximum edits,
      the captured upload and default-headroom Showcase delivery.

## Cost rules

No per-frame reservation sweep, new per-element maps, per-word scans or
new queue. Use existing declaration bounds and fixed-size totals. Charge
headroom once. Count an edit against its old and new parent even if only
one end of the edge occurs in the patch. Provision on growth, not every
update. Reader lifetime bounds, not first-frame usage, determine capacity.

### Paragraphs

Both ingress paths use the [same delta][delta]. If the patch names Text,
count it there; otherwise an edited El accounts for its closed Text child.
The old and final edges can disagree about floats or inline ownership.
Include frozen declarations when projecting departures. Keep the full
layout and draw-mask word count, including empty wrapper contributions.

Each listening wrapper and source can contribute one hit per word. One
mask per eligible listener also covers separate backdrop and ink passes
around behind content. Parent actions still have their ordinary target.
The bound sizes flat hits, local compiler scratch and frozen recordings.

Fund a glyph command per word, plus up to two inherited rules if any
rule is possible. A plain wrapper needs no decoration command, a solid
fill needs one, and materials or uncertain dynamic styles get both phases.
Opacity surrounds a span, not each word. Keep the per-owner group budget.
This matches the [actual emitters][inline], including the split pass.

### Multiline fields

Each live field still has room for 65,535 UTF-8 bytes and full layout,
selection, IME and installed picking data. Long fields used to reserve an
extra point per scalar in every flat and recorded generation. Now:

- Up to 256 bytes: emit the usual glyphs and bands. Two points per scalar
  still fit well within the maximum. Detached raster keeps expanded ink.
- Longer: record a length and a shared `(width, y)` per nonempty row in
  the existing ID and position buffers. Hard breaks consume no ink. The
  longest possible field of one-glyph rows fits the original glyph room.
- The [reader bank][values] packs both kinds of editor in one immutable
  UTF-8 image. It also supplies exit receipts, replacing a separate copy.
  Frozen values cannot grow. Reserve their actual byte bounds.

There is a replay trade-off, not a free reduction. Long fields map glyphs
again in bounded stack batches using the pinned strike and spacing. They
never rewrap or consult current editor state. The packed ID count includes
row lengths for these fields, not the number of glyphs Skia will receive.
The layout and navigation banks still reserve their full worst cases.

## Writer timing

Nine interleaved before/after runs on CPU 6 (Ryzen 9 7950X). Median of
per-run means, microseconds per live publication. Compare `7566eccb` and
`dc8edb94` with the [same probe][probe]. Includes stream, staging, growth,
publication and release. Excludes BEAM work, layout, drawing and replay.

| Wrappers | Operation   | Before µs |  After µs |
| -------: | ----------- | --------: | --------: |
|       16 | Cold upload |    38.433 |    37.904 |
|       16 | One label   |     3.003 |     2.991 |
|       16 | One wrapper |     2.677 |     2.670 |
|       16 | Batch edit  |    37.651 |    36.320 |
|    1,024 | Cold upload | 1,828.507 | 1,774.748 |
|    1,024 | One label   |     3.058 |     3.057 |
|    1,024 | One wrapper |     2.741 |     2.721 |
|    1,024 | Batch edit  | 2,376.353 | 2,286.105 |

No measured regression above the 5% investigation threshold. Treat small
changes as noise. A sparse edit stayed near 3 µs at both sizes; it did not
become a scan of all 1,024 wrappers. This does not time a UI tab switch.

Build each revision with the shared lock. Run the resulting release test
binary under the exclusive lock, alternating binaries between samples:

```sh
scripts/performance-lock.sh shared cargo test --release --no-run \
  --manifest-path native/emerge_skia/Cargo.toml
scripts/performance-lock.sh exclusive taskset -c 6 "$test_binary" \
  workspace_writer_cost --ignored --nocapture
```

[cache]: retained-render-cache.md
[why]: checkpoints/performance/interaction-workspace.md
[delta]: ../native/emerge_skia/src/tree/wire/batch/layout_sites.rs
[inline]: ../native/emerge_skia/src/tree/paint/inline.rs
[values]: ../native/emerge_skia/src/tree/paint/values.rs
[probe]: ../native/emerge_skia/src/tree/tests/prose/reservations.rs
