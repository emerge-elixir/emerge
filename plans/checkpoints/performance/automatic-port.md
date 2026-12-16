# Automatic CPU scrollport overlap

**Diagnostic only.** Two of three live scroll traces met the [plan][plan]
target of 20% lower median and p95. Against direct without diagnostics,
the fast sweep saved 27.1% at median but only 19.9% at p95. Reusing the
capture allocation mattered much more for delivery than for native drawing.
No production switch, EMRG change or GPU substitution.

## What the reader can prove

The [selector][selector] runs at the existing top-level window call. It
never reads writer state, scans destination pixels for eligibility or
walks the document. The [forced controls][forced] now also use sealed reach.

- Only accept a base RGBA raster target, rectangular integer device clip,
  identity matrix and integer vertical pan. Require an immediately preceding
  opaque solid overwrite of exactly the port, with no intervening ink. Match
  workspace, port, viewport, device bounds, scale and backdrop. Thumb and
  later overlays still draw, and the original hit programs remain installed.
- Seal a row's unscrolled ink reach with a one-pixel outset. Share space with
  inline continuation metadata, keeping `Local` within 224 B on x86-64.
  Check solid commands when publishing and combine child eligibility during
  existing order assembly. Bypass uncertain reach, shadows, complex scopes,
  nested windows, floats, slices, custom fonts, video and streamed values.
- Compare **all** ordered contributing closed publication tickets and bounds
  from both selections in the proposed band. No numeric ID or digest alone.
  If a newly selected row's guard crosses an edge, try again one pixel in
  from both ends, repeating the entire proof. Otherwise replay directly.
  Replace only the proven band with `Src`; replay disjoint exposed edges on
  the real target. Never blend isolated text or reuse an uncovered pixel.
- No learning on duplicate or older draw turns. Consider at most one eligible
  window per frame, at most 64 selected rows, one image up to 2 MiB, one
  composite and one capture. Forget unused storage after 120 changed turns.
  Never retain drawings, input tables, frames or a document-sized bitmap.
  These are image payload limits, not RSS, workspace credits or VRAM.

## Why refresh before a miss?

Require evidence of motion and matching overlap before the first store.
Skip windows below 64 glyphs. Price only rows not needed on either edge:
125 ns per glyph plus 650 ns per command capped at that row's glyph count.
Charge 0.14 ns per port pixel for each transfer plus 4 µs for a hit. Require
positive predicted savings over three uses including a new store. On a hit
moving farther from the snapshot, refresh from the completed frame before
chrome if three uses of the recently observed overlap would repay the copy
versus the current band. Not a fixed overlap fraction or a universal model.

[Calibration][prices] is separate: five fixed offsets, 31 rotating rounds
of 16 replays per arm. At `e9e0eed3`, medians of round means ranged from
211 to 282 µs direct, 93 to 94 µs forced full-overlap and 234 to 305 µs for
direct plus capture. These include fresh output, not layout or delivery.

- `a4d5e0c0`: the first glyph-only estimate admitted just 45/128 advancing
  hits. Mean improved 15.5%; sweep p95 regressed 1.8%.
- `49560e3b`: qualify the simple command subset and price dispatch too.
  Advance hit 123 times, reducing p95 by 27.9%. Sweep p95 improved only
  4.0%. Renewing from hits alone still left boundary misses.
- `e9e0eed3`: renew on profitable pans and revalidate the inset band.
  Sweep hits rose from 114 to 126, including costly edge transitions.

## Native changed frames

Ryzen 9 7950X, Linux, release dual-API build, CPU 6, exclusive lock. Cards
source view (195 paragraphs, 584×506, default 80% tree headroom). Discard
one round, alternate arms for 31 pairs, empty image cache per arm. Measure
128 changes from scroll input or edit through layout, collection, sealing,
selection, direct work, transfers, allocation and release. Exclude upload,
reset, cache object setup, differential comparison and BEAM delivery. Both
arms include diagnostic publication metadata; this does not isolate its
cost against a production build. [Raw runs][native] include earlier trials.
The first two series used the staged trees later committed as `a4d5e0c0`
and `49560e3b`; use them for development history, not qualification.

Medians of run statistics in µs at `e9e0eed3`. Positive means less time.
Each reuse trace won both percentiles in every pair. Zero intervals exceeded
1000/240 ms in either arm. No concurrent rustc sampled in the final series.

| Trace   | Direct p50 | Auto p50 | Saved | Direct p95 | Auto p95 | Saved |
| ------- | ---------: | -------: | ----: | ---------: | -------: | ----: |
| Reverse |      244.4 |    100.7 | 58.8% |      249.8 |    105.9 | 57.6% |
| Advance |      244.2 |    113.3 | 53.6% |      285.4 |    148.5 | 48.0% |
| Sweep   |      270.5 |    117.3 | 56.6% |      302.6 |    167.2 | 44.8% |
| Jumps   |      256.6 |    248.2 |  3.2% |      272.2 |    266.4 |  2.1% |
| Cheap   |       21.9 |     21.9 |  0.0% |       22.3 |     22.2 |  0.4% |
| Churn   |       70.0 |     70.9 | −1.3% |       74.8 |     75.8 | −1.3% |

Reverse alternates 30/31 px. Advance moves 3 px each frame. Sweep moves
11 px up to offset 899 then back to 195. Jumps alternate 615/15. Synthetic
340×200 controls alternate 6/5 on short labels or edit a visible label
every frame. Jumps, cheap and churn stored nothing; small changes in those
controls are not cache savings.

| Trace   | Hits | Stores | Reused pixels | Direct pixels | Peak bytes |
| ------- | ---: | -----: | ------------: | ------------: | ---------: |
| Reverse |  126 |      1 |    28,047,600 |       481,040 |    891,520 |
| Advance |  126 |      7 |    25,468,240 |     3,060,400 |    891,520 |
| Sweep   |  126 |     22 |    24,912,720 |     3,615,920 |    891,520 |

Pixels count port content only (560×398 × 128). A store can also be a hit.
Both Cards uploads matched direct bytes on all traces and every integer
step from 1 to the end. The short listing had 1,069 hits and 19 captures
in 1,071 steps; the long one had 3,960 and 65 in 3,962. [Tests][tests]
also cover visible and hidden edits, reorder, pinned old frames and picks,
workspace replacement, missing and changed backgrounds, fractional motion,
transformed and isolated rows, and over-budget ports.

## Live headless delivery

[Wheel to frame][harness], `b8f77e59`: same long upload, one input in flight
at (200,200). From `send_input` through receipt of owned RGBA bytes, including
native routing, scheduling, drawing and BEAM delivery, not VM startup, upload
or shutdown. Four physical cores (4–7), `+S 4:4`, target ceiling 100,000 FPS.
One fresh VM per arm, fresh session per trace, discard the first pair and
alternate order for 31 pairs of 128 events. In each cached run, upload also
establishes a sample: 129 candidates, 127 hits and 1/7/22 stores respectively
on reverse/advance/sweep. Jumps still get zero hits and zero stores.

Separate direct and cached VMs compared the **actual delivered bytes** of
both uploads, including mount and all four traces. All 1,032 frames matched.
No file I/O or verification in timing. This is not Wayland presentation.

Medians of the run percentiles in µs. [Paired records][live] include the
number over the 240 Hz deadline. All four traces had zero late frames.

| Trace   | Direct p50 | Auto p50 | Saved | Direct p95 | Auto p95 | Saved |
| ------- | ---------: | -------: | ----: | ---------: | -------: | ----: |
| Reverse |      522.9 |    372.3 | 28.8% |      604.5 |    475.6 | 21.3% |
| Advance |      529.0 |    401.3 | 24.1% |      616.9 |    597.6 |  3.1% |
| Sweep   |      559.7 |    413.0 | 26.2% |      644.7 |    678.3 | −5.2% |
| Jumps   |      523.2 |    534.8 | −2.2% |      615.1 |    620.7 | −0.9% |

Every reuse trace won mean and median in 31/31 pairs. But p95 won in only
28, 24 and **four** pairs respectively. More frequent captures coincided
with a worse delivery tail even though the native sweep saved 135 µs at
p95. Do not infer the cause by subtracting percentiles of different runs.

### Test reusing the capture allocation

`2a1ca52a` keeps the private raster surface. Drop the sole image before
notifying Skia and overwriting a same-size surface; evict before a resize.
The snapshot and surface share tightly packed pixels. Tests check their
addresses and that the allocation survives replacements across a text and
background edit. No mutation of an output frame or reader-owned pixel data.

Repeated both full byte checks and all 31 live pairs. Same candidate, hit,
store and byte counts. Final same-build live results in µs:

| Trace   | Direct p50 | Auto p50 | Saved | Direct p95 | Auto p95 | Saved |
| ------- | ---------: | -------: | ----: | ---------: | -------: | ----: |
| Reverse |      530.6 |    373.2 | 29.7% |      604.8 |    481.5 | 20.4% |
| Advance |      530.4 |    397.8 | 25.0% |      618.2 |    491.5 | 20.5% |
| Sweep   |      560.9 |    405.8 | 27.7% |      651.1 |    527.5 | 19.0% |
| Jumps   |      528.2 |    531.7 | −0.7% |      610.0 |    613.1 | −0.5% |

Median savings were 0.157, 0.133 and 0.155 ms. The three reuse traces won
31/31 pairs at median and 30/31, 31/31 and 31/31 at p95. Zero late events
in either arm (15,872 events per arm including jumps). The repeated native
series also won 31/31 at both percentiles on all three traces. Native p50
and p95 savings were 56.9/56.1%, 51.9/47.5% and 55.1/45.8% respectively.
Native cheap, churn and jump controls stayed within 1.4% at both percentiles.

### Compare with direct without diagnostic metadata

At `2a1ca52a`, remove `bench-diagnostics` from **only the direct build**.
Keep `wayland-all,presentation-probes` and matching Elixir modules in both.
Repeat both byte comparisons and the [31 live pairs][production]. This
charges the automatic arm for diagnostic publication and tracking too.
Results in µs, not paired against the earlier series:

| Trace   | Direct p50 | Auto p50 | Saved | Direct p95 | Auto p95 | Saved |
| ------- | ---------: | -------: | ----: | ---------: | -------: | ----: |
| Reverse |      519.6 |    372.7 | 28.3% |      602.6 |    479.8 | 20.4% |
| Advance |      525.0 |    396.3 | 24.5% |      622.1 |    490.3 | 21.2% |
| Sweep   |      554.0 |    403.7 | 27.1% |      646.9 |    518.1 | 19.9% |
| Jumps   |      519.6 |    537.2 | −3.4% |      613.0 |    619.6 | −1.1% |

Median savings were 0.147, 0.129 and 0.150 ms. Same win counts at both
percentiles as the same-build run, no late events and 1,032/1,032 exact
frames. No jump stores; the extra 0.018 ms median is a cost, not a win.

**Not qualified for rollout.** Sweep p95 still misses 20% in both series,
and the other two p95 results are close to the threshold. Only one Cards
document and one CPU were timed live. No live edit, GPU scroll, simultaneous
candidate, pressure or physical presentation claim. Next isolate delivery
variance and test other documents, scale changes and nested ports before
broadening eligibility.

## Reproduction

Follow the [fixture and build instructions][fixtures]. Use the same
release binary for both native arms, separate from pixel checks. Set
`CARDS_WIRE` to an absolute path. Use the test executable reported by Cargo
as `$BIN`. The per-frame cases are in [measurements][measurements].

```bash
lock=scripts/performance-lock.sh
"$lock" shared "$BIN" --include-ignored --nocapture --test-threads=1 \
  layer_probe --skip cost --skip prices
"$lock" exclusive taskset -c 6 "$BIN" --ignored --nocapture \
  --test-threads=1 cards_port_prices cards_port_cost
```

For live runs, use matching Emerge modules and the dual-API NIF built with
`bench-diagnostics`. Set `EBIN` to that application's `ebin` directory and
put its dependencies on the code path. Example for one verification pair:

```bash
export ERL_FLAGS='+S 4:4'
export PORT_REFERENCE="$(mktemp -d)/frames"
unset EMERGE_BENCH_PORT
run=(taskset -c 4-7 elixir -pa "$EBIN" bench/scroll_frames.exs)
"$lock" exclusive "${run[@]}"
EMERGE_BENCH_PORT=1 "$lock" exclusive "${run[@]}"
rm "$PORT_REFERENCE"
rmdir "$(dirname "$PORT_REFERENCE")"
unset PORT_REFERENCE
```

For timing, repeat the two `exclusive` lines with `PORT_REFERENCE` unset,
alternating order. `EMERGE_BENCH_PORT=0` is still set; omit for direct.
Check the CPU port counters on stderr at shutdown. CSV output is trace,
mean, p50, p95 (ns), late count. Do not mix in verification samples.

[plan]: ../../retained-render-cache.md
[selector]: ../../../native/emerge_skia/src/tree/paint/recording/local/port.rs
[forced]: visible-scroll.md
[fixtures]: visible-scroll.md#reproduction
[tests]: ../../../native/emerge_skia/src/tree/tests/layer_probe/port.rs
[measurements]:
  ../../../native/emerge_skia/src/tree/tests/layer_probe/port/measurements.rs
[harness]: ../../../bench/scroll_frames.exs
[prices]: automatic-port-prices.csv
[native]: automatic-port.csv
[live]: automatic-port-live.csv
[production]: automatic-port-production.csv
