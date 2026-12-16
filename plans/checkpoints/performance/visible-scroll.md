# Which scroll pixels can be reused?

**Experiment, not rollout.** The [cache plan][plan] targets lower median
and p95 changed-frame times. The visibility probe (`136a83eb`) stores no
pixels. Only the separate test binary can force scroll substitutions.

## What the recording boundary sees

With `bench-diagnostics`, set `EMERGE_BENCH_VISIBLE=1` instead of
`EMERGE_BENCH_LAYER` on a PRIME run. The same observer runs in the
[CPU tests][tests]. It samples the existing ordered child calls, not flat
panels, every node in the tree or every bound owner. It does not instrument
production builds. No second walk and no ownership of drawings or leases.

A workspace-local ticket follows each published closed draw program. A new
order gets a fresh ticket even if the owner's own epoch survived. Tickets
stop at exhaustion. Replaying a ticket on another changed draw turn counts
as reuse, even if the enclosing window moved without running Compose. A
repeat, older pinned turn or hit-only update does not advance the trace.
Coalesced writer updates count at most once at replay.

The observer keeps 128 sets of four samples. It expires entries lazily after
120 changed frames and drops excess observations rather than evict a sample
already seen this frame. A selected parent suppresses nested charges for
that threshold, not observation of its children. The four controls require
1, 2, 4 or 8 repeats with the same local exposure and fractional origin.
These are conservative rectangular estimates, not actual covered pixels,
proof of destination compatibility or a profitability test.

### Cards → View source, 584×506, 80% tree headroom

Both the 65- and 195-paragraph uploads gave the same counts. For each move,
`same` counts repeated tickets, all moving. `changed` counts those whose
local exposure changed. `N=1` estimates the highest stable regions. Every
one was cropped. Area is summed, not unioned.

| Offset    | Same | Changed | N=1 | Commands | Glyphs | Area (px) |
| --------- | ---: | ------: | --: | -------: | -----: | --------: |
|   0 → 30  |   93 |      22 |  71 |       81 |    287 | 1,163,120 |
|  30 → 31  |  119 |      29 |  90 |      100 |    337 | 1,374,304 |
|  31 → 180 |   89 |      21 |  68 |       68 |    176 |   934,784 |
| 180 → 181 |  115 |      19 |  96 |       97 |    254 | 1,249,416 |
| 181 → 30  |  119 |      29 |  90 |      100 |    337 | 1,374,304 |

At 30 → 31, no Compose, descendant recording or assembly ran. Replaying
90 clipped images at the conservative bounds would touch 4.65 whole output
frames for a 560×398 port. The corresponding N=2 control nominated 71
regions; N=4 and N=8 none. Don't buy one image per stable syntax token.

On the synthetic 20,000-row list, 5,000 disjoint four-row windows yielded
20,000 cold observations, 19,488 expired-slot replacements and zero reuse,
drops or live evictions. All frames matched direct pixels. This measures
bounded observation, not a 20k pixel-cache residency result.

## Forced CPU substitutions

The [test-only probe][probe] at `31d4c22e` compares the following on the
same static document. It borrows the current writer's unscrolled ink reach
only for the scene just sealed. Production readers cannot do that. Keep
reach with the immutable recording before considering installed frames.

- **Rows** freeze a vertically complete body on transparency. This passes
  the flat list but failed Cards before any scrolling: at (262,110) direct
  RGBA was (50,56,35,255), cached (51,57,35,255). Isolating text and then
  blending it over the background was not byte-exact. Exclude from timing.
- **Strips** cover disjoint 64 px content bands. Only store full bands;
  replay both exposed ends directly. Drawing on translated strip surfaces
  also failed on the first frame at (45,192), including with 2, 8 and 32 px
  guards. The cause was not isolated. Instead draw into the actual raster
  target on a miss and capture its pixels before live chrome resumes.
- **Overlap** captures one 560×398 port in the same way. Keep its original
  content coordinates, reuse the intersection when at least half the port
  remains and replay uncovered edges directly. Otherwise replace it.

The latter two bake a uniform backdrop. Verify **every** backdrop pixel
before drawing in the untimed pass; timing assumes this fixture invariant.
Both compare ordered contributing tickets and coverage for the reused
region. Neither draws outside the current selection. Each gets the same
2 MiB image payload cap and 64-entry maximum. Counts exclude metadata,
allocator overhead and the output itself. This is not a GPU memory budget.

Test three transfers: ordinary `draw_image` (blend), `BlendMode::Src`
(replace) and `write_pixels` (copy). The last ignores the canvas clip and
matrix; restrict both source and device destination to the intersection.
These are CPU-only trials, not a proposal for GPU readback.

On **each** Cards upload, all six variants matched all output pixels for
0 → 30 → 31 → 180 → 181 → 30 and both timed sequences below. The synthetic
list also checks that changing a visible fill invalidates an overlap hit.
A separate 20k sweep verified direct pixels throughout. All three storage
modes plateaued by window 513 and got **zero** hits, with peak payloads
of 563,200 B for rows, 32,000 B for overlap and 1,638,400 B for strips.
Their 10,000, 5,000 and 2,500 stores respectively were all wasted.

### Changed-frame times

Ryzen 9 7950X, CPU 6, release dual-API build, 195 paragraphs. On each
trace rotate the seven arms, discard one round and measure 31 rounds of
128 changed frames. Start each arm at offset zero with an empty pixel
cache. Reverse alternates 30 and 31; advance moves 3 px at a time through
384. Include scroll input, layout, collection, sealing, replay, selection,
stores, eviction, fresh output and release. Exclude upload, initial layout,
cache object creation, verification, BEAM delivery and presentation. The
observer is off in this comparison. Report medians of run statistics.

[Raw runs][samples] include a first series with unrelated Rust builds
active despite the exclusive lock. Repeat with no `rustc` observed at 1 s
intervals. Below: repeat, milliseconds, savings against matched direct.
Negative savings mean slower. No scroll samples exceeded 1000/240 ms in
either series. The observer-only control did not count late frames.

| Motion  | Replay        |    p50 |    p95 | Save p50 | Save p95 |
| ------- | ------------- | -----: | -----: | -------: | -------: |
| Reverse | Direct        | 0.2375 | 0.2445 |        — |        — |
| Reverse | Overlap blend | 0.2319 | 0.2386 |     2.3% |     2.4% |
| Reverse | Overlap Src   | 0.1078 | 0.1129 |    54.6% |    53.8% |
| Reverse | Overlap copy  | 0.1074 | 0.1124 |    54.8% |    54.0% |
| Reverse | Strips blend  | 0.2534 | 0.2601 |    −6.7% |    −6.4% |
| Reverse | Strips Src    | 0.1292 | 0.1349 |    45.6% |    44.8% |
| Reverse | Strips copy   | 0.1283 | 0.1341 |    46.0% |    45.1% |
| Advance | Direct        | 0.2374 | 0.2808 |        — |        — |
| Advance | Overlap blend | 0.2363 | 0.2661 |     0.5% |     5.2% |
| Advance | Overlap Src   | 0.1348 | 0.1819 |    43.2% |    35.2% |
| Advance | Overlap copy  | 0.1345 | 0.1813 |    43.3% |    35.5% |
| Advance | Strips blend  | 0.2475 | 0.2778 |    −4.3% |     1.1% |
| Advance | Strips Src    | 0.1415 | 0.1750 |    40.4% |    37.7% |
| Advance | Strips copy   | 0.1408 | 0.1736 |    40.7% |    38.2% |

Every Src and copy arm beat direct at both percentiles in all 31 repeat
rounds. For overlap Src, reverse saved 0.130 / 0.132 ms, advance saved
0.103 / 0.099 ms. In the first series those savings were 54.3% / 59.1%
and 42.8% / 34.9%. Transfer choice matters more here than hit count.
Blended strips lost every reverse round; replacing just the blend with Src
removes that regression with identical hit and store counts.

| Motion  | Mode    | Hits | Stores |  Reused px |   Edge px | Peak bytes |
| ------- | ------- | ---: | -----: | ---------: | --------: | ---------: |
| Reverse | Overlap |  127 |      1 | 28,269,920 |    35,840 |    891,520 |
| Reverse | Strips  |  762 |      6 | 27,310,080 | 1,003,520 |    860,160 |
| Advance | Overlap |  124 |      4 | 22,723,120 | 4,914,000 |    891,520 |
| Advance | Strips  |  659 |     11 | 23,618,560 | 4,515,840 |  1,576,960 |

These are per round. Reused plus edge plus stored pixels equal 128 ports.
Strips win advancing p95; overlap wins both medians, has fewer composites
and costs less memory on advance. Prefer overlap Src for the next trial.
**Only** use replacement where the captured backdrop and destination are
proven identical. This does not justify replacing ordinary alpha blending.

Separately, 31 alternating pairs of 128 reverse frames measured the full
observer with no storage. Median / p95 rose from 0.2352 / 0.2418 ms to
0.2499 / 0.2561 ms (+6.2% / +5.9%). The earlier per-child canvas queries
were moved to the shared sibling caller, but the four controls still track
tokens even below nominated parents. Don't run this diagnostic as the
selector. Measure a single port-level decision and the cost of proving the
backdrop before considering production admission. Neither timing includes
that proof, installed-reader ownership or general cache pressure.

### Reproduction

Use the existing external [Cards source view][cards] with the current
`Emerge.Engine.encode_full/2`, port ID 17. In a VM with the matching
Emerge code and compiled WaylandCards modules on the path:

```elixir
alias Emerge.Engine
state = %WaylandCards.MovingCards{page: :source}
tree = WaylandCards.render(%{screen: :cards, cards: state})
{wire, _, _} = Engine.encode_full(Engine.diff_state_new(), tree)
File.write!(System.fetch_env!("CARDS_WIRE"), wire)
```

Full upload SHA-256, three copies then one:

```text
54560712bc2e54f7ed0ef6e14f415a912a4a7ba834aed862557e65cab1c0b507
9403e41d140d62b11e2a0378438e770061eff65e57d7e62192142734581b63fd
```

From the repository root, with the dual-API Skia build, set `CARDS_WIRE`
to the absolute path. Use the test executable printed by the first command
as `$BIN`. The synthetic list tests do not require Cards.

```bash
scripts/performance-lock.sh shared cargo test --release --locked \
  --manifest-path native/emerge_skia/Cargo.toml \
  --features wayland-all,presentation-probes,bench-diagnostics \
  layer_probe -- --include-ignored --skip cost --skip prices --test-threads=1
scripts/performance-lock.sh exclusive taskset -c 6 "$BIN" --ignored \
  --nocapture --test-threads=1 cards_scroll_cost cards_trace_cost
```

[probe]:
  ../../../native/emerge_skia/src/tree/paint/recording/local/scroll_probe.rs
[cards]: ../../retained-scroll-composition.md#measured-work-cards--view-source
[samples]: visible-scroll.csv
[plan]: ../../retained-render-cache.md
[tests]: ../../../native/emerge_skia/src/tree/tests/layer_probe/visible.rs
