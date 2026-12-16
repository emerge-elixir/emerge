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

[plan]: ../../retained-render-cache.md
[tests]: ../../../native/emerge_skia/src/tree/tests/layer_probe/visible.rs
