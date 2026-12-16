# Did GPU residency make automatic replay faster?

**No.** Under the [slice comparison rule][plan], residency is a safety
change with a measurable cost, not a performance improvement. Both versions
cache scroll overlap. This is a new paired run, not the difference between
two earlier speedups against uncached replay.

For example, on the linear Vulkan ledger sweep the median rose from 252.53
to 256.45 µs and p95 from 328.95 to 330.61 µs. On tiled Vulkan, the same
sweep's p95 improved by 8.45 µs but the median got 0.71 µs worse. A faster
tail alone doesn't make that a win.

Keep the completion and pressure safeguards. Compare the next candidate
with `73490564` and also with `c4737219` where the latter was faster and
pixel-correct. The older build is a timing reference only, not a proposal
to remove retirement accounting. Start by measuring work on every hit
separately from work needed only when replacing or evicting an image.

## Time saved by the new slice

Positive numbers are faster. For each percentile, take the median of 31
run statistics in each arm. Report previous minus current in µs, and that
difference divided by previous as a percentage. Wins count rounds where the
current arm was faster at that percentile, out of 31. Don't average the
percentages across inputs or count small differences as reliable wins.

### Cards

| Path   | Trace   |  p50 µs |   p50 % | Wins |  p95 µs |   p95 % | Wins |
| ------ | ------- | ------: | ------: | ---: | ------: | ------: | ---: |
| Tiled  | Reverse |   −1.67 |  −0.79% |   11 |   −0.37 |  −0.15% |   14 |
| Tiled  | Advance |   −2.54 |  −1.04% |    9 |    1.17 |   0.37% |   15 |
| Tiled  | Sweep   |   −1.62 |  −0.66% |   17 |   −1.91 |  −0.57% |   14 |
| Tiled  | Jumps   |   −1.87 |  −0.40% |    6 |   −4.00 |  −0.79% |   13 |
| Linear | Reverse |   −1.46 |  −0.64% |   14 |   −1.78 |  −0.65% |   16 |
| Linear | Advance |   −1.67 |  −0.62% |   15 |    8.40 |   2.39% |   15 |
| Linear | Sweep   |    1.40 |   0.52% |   15 |   −3.66 |  −1.02% |   13 |
| Linear | Jumps   |   −0.99 |  −0.20% |   11 |   −4.31 |  −0.78% |   15 |

### Ledger

| Path   | Trace   |  p50 µs |   p50 % | Wins |  p95 µs |   p95 % | Wins |
| ------ | ------- | ------: | ------: | ---: | ------: | ------: | ---: |
| Tiled  | Reverse |   −4.03 |  −2.36% |   11 |   −4.15 |  −1.98% |   10 |
| Tiled  | Advance |    0.83 |   0.35% |   17 |    3.25 |   1.10% |   16 |
| Tiled  | Sweep   |   −0.71 |  −0.30% |   16 |    8.45 |   2.78% |   19 |
| Tiled  | Jumps   |  −10.44 |  −1.23% |   10 |   −7.59 |  −0.84% |   10 |
| Linear | Reverse |   −0.44 |  −0.23% |   16 |   −1.61 |  −0.66% |   15 |
| Linear | Advance |   −4.66 |  −1.87% |   10 |   −3.31 |  −1.01% |   15 |
| Linear | Sweep   |   −3.92 |  −1.55% |   11 |   −1.66 |  −0.50% |   12 |
| Linear | Jumps   |    0.98 |   0.11% |   11 |    3.71 |   0.39% |   16 |

Of 12 Vulkan reuse cases, 10 had a slower median. Only tiled ledger advance
improved both summary numbers, winning just 17/31 median and 16/31 p95
pairs. Across the 372 reuse pairs the new slice won 162 medians, 174 p95s
and both in 113 pairs. The data do **not** show a repeatable speedup.
The Vulkan arms had identical candidate, hit, store and reused pixel counts.
Neither build missed a 1000/240 ms deadline in 63,488 Vulkan events per
arm including jumps. The VM-boundary checks saw no concurrent `rustc` in
these series.

### OpenGL: inconclusive

Three complete GL series under the exclusive lock all overlapped unrelated
Rust builds. Keep [all three series][busy] separate from the Vulkan result.
The CSV flags whether `rustc` was present at each VM's end, not whether the
entire sample was quiet. Do not select only the fastest or quietest rounds.

| Series | Busy VM ends | Previous late | Current late | Faster p50 and p95 |
| -----: | -----------: | ------------: | -----------: | -----------------: |
|      1 |           18 |             0 |            1 |          0/6 cases |
|      2 |           48 |             5 |            7 |          0/6 cases |
|      3 |           28 |             2 |           10 |          1/6 cases |

Each series has 31,744 events per arm including jumps. The last column
counts reuse cases only. Repeat without contention before assigning a cost
to the GL changes.

## What was paired

- Previous: [automatic GPU port][previous],
  `c47372196bc791f2c1db79cf953bc21d1900bbfe`.
- Current: [residency and completion tracking][current] including the
  optional jump control, `7349056465d8e6e939be6695391e34b9764b14fa`.
- Both use the same [harness][harness] at the current revision, identical
  Elixir modules, release NIFs with `bench-diagnostics`, and automatic
  caching enabled. No forced layer or interleaved selector mode. The
  comparison includes all code changes between the two revisions. It
  doesn't isolate a particular driver call or estimate physical VRAM.
- Same Ryzen 9 7950X, Radeon RX 7900 XTX, renderD128, CPU cores 4–7,
  `+S 4:4`, one PRIME credit and 100,000 FPS ceiling. GL is linear OpenGL;
  tiled and linear are Vulkan. Both arms use the **same modifier**. The
  previous checkpoint gives the [fixture hashes and device][previous].
- Cards source and invoice ledger, 584×506, same 560×398 port. Each fresh
  VM drives four fresh sessions: 1 px reversal, 3 px advance, 11 px sweep
  and disjoint jumps. One outstanding input. Time wheel submission through
  receipt of the actual frame, including selection, stores, compositing,
  accounting and handoff. Exclude mount, lease release and teardown. No
  readbacks, consumer sampling or physical presentation in these timings.
- Discard round zero. For 31 rounds per layout, run both arms on Cards,
  then both on the ledger. Current first on odd rounds, previous first on
  even rounds. Each round measures 128 changed frames per trace per arm.
  The [paired CSV][csv] has one row per layout, fixture, trace and round.
  Times are ns. Counters include mount. `peak_bytes` is the peak single
  image payload shared by both reporting formats, not the new reservation.

## Reproduction

Use the [prior setup][setup] to build each revision with its own immutable
source ID and separate app directory. Run the same script from `73490564`.
After setting the fixture, matching dependencies, `API`, render node and
modifier, run both arms in the order above under the exclusive lock:

```bash
unset PORT_REFERENCE SCROLL_JUMPS EMERGE_BENCH_PORT_BYTES
export EMERGE_BENCH_PORT=1 ERL_FLAGS='+S 4:4'
run() {
  scripts/performance-lock.sh exclusive taskset -c 4-7 \
    elixir -pa "$1" bench/scroll_frames.exs
}
run "$PREVIOUS_EBIN"
run "$CURRENT_EBIN"
```

[plan]: ../../retained-render-cache.md
[previous]: port-gpu.md
[current]: port-residency.md
[setup]: port-gpu.md#reproduction
[harness]: ../../../bench/scroll_frames.exs
[csv]: port-slice-delta.csv
[busy]: port-slice-delta-busy.csv
