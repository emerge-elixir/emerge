# Full tab switch: where the time goes

**Workload:** real routed tab-button press/release, 800×600 raster output, normal quotas and 80% headroom. Mount Notes, click Departures, verify the first departure receives a pointer event, click Notes, verify the first note. Do that twice on the same renderer. No scrolling, pagination, preview or preconstructed declarations. Five fresh BEAMs, four schedulers, local release NIF. Report medians in ms by transition (not medians pooled across cold/warm states). Wall times include scheduling and GC, not only CPU execution. This is a profile, not a proposed change to mount lifetime.

| Stage | First → Departures | First → Notes | Again → Departures | Again → Notes |
|---|---:|---:|---:|---:|
| Button input → received changed raster, **stock runtime** | 1,277 | 1,147 | 1,104 | 1,020 |
| Same interval, instrumented | 1,298 | 1,177 | 1,134 | 1,012 |
| Demo constructs declaration | 89 | 52 | 89 | 45 |
| BEAM reconcile incl. registry and label bookkeeping | 627 | 695 | 686 | 560 |
| ↳ Enter/settle incoming declaration | 434 | 520 | 376 | 397 |
| ↳ Retire displaced outgoing nodes | 85 | 73 | 86 | 74 |
| Encode reconciled patch | 21 | 43 | 21 | 45 |
| Native prepare, including validation, provisioning and batch reset | 327 | 123 | 112 | 119 |
| ↳ Validate wire records, topology and actual removals | 35 | 42 | 35 | 39 |
| ↳ Construct missing font metric tables | 194 | 0 | 0 | 0 |
| Native apply **wall**, first slice start through last slice completion | 25 | 29 | 25 | 25 |
| ↳ Slice bodies: withdraw old / write new | 13 / 10 | 12 / 10 | 13 / 9 | 12 / 10 |
| Invalidate + large layout pass drains | 162 | 187 | 157 | 178 |
| ↳ Measure / compose | 28 / 44 | 38 / 40 | 26 / 39 | 36 / 41 |

Nested rows are not additive. Layout profile sums intervals per sample before taking the median and omits tiny passes. The apply split assigns the one slice straddling the boundary to withdrawals. The end-to-end clock starts before `send_input` and ends on the installed tab's header color in a delivered frame; it isn't GPU presentation timing. No end-to-end Wayland latency is inferred from this machine.

## Explanation

- **This is a subtree replacement, not a visibility toggle.** `RetainedDemo.render/1` builds the new active tab with a different scrollport key, different row keys and different listener payloads. Nearly nothing below the header carries over. Toward Departures the native draft removes **60,001** records and writes **55,006**; toward Notes it removes **55,003** and writes **60,004**. That is **115,007 operations and 3,594 dirty NIF slices** in either direction. `Draft::apply_slice` removes first, writes second, at most 32 per call. Each `Records::set` descends a 16-level radix directory of generational keys, updating a private version and sharing untouched pages with the prior version. `edit apply` clocks the bodies only; it is not the time to run the application update. Batching could reduce dispatch overhead, but the measured wall/body difference is only a few ms here.
- **The largest measured wall interval is before native admission.** In `Reconcile.update/6`, `enter`/`close` must match/claim occurrences, bind labels, prepare attrs/routes and assemble nodes/patch bodies for almost the entire incoming tab. They are measured together, not individually ranked. The outgoing tree also walks `retire/2`; finalizing labels and indices is part of reconcile too. Encoding the resulting 1,438,868 or 1,949,281 bytes is a separate, smaller cost. There is substantial run-to-run BEAM variation (including GC); individual medians need not sum to the end-to-end median.
- **Native prepare is not decode and not a single allocation.** On warm switches validation alone is ~35–39 ms. Other repeat costs include counting declarations and reserving keys (~14–16 ms), collecting/sorting outgoing block ownership and removals (~14–17 ms), building immutable records/orders (~17–22 ms), and proving inherited text inputs/strike deltas (~15–16 ms). On the first visit to Departures on this host there were **six new font strikes**: each `Strike::new` requests metrics for *all glyphs in the typeface*, not just the visible strings. Six tables took ~194 ms together; no new strikes on return or on the second visit. The first replacement also provisions a workspace (~11 ms); later switches reuse it. This cold penalty is local to this font/build history; it should **not** be assigned to the user's 146 ms sample.
- **After acceptance the largest cost is full layout.** Context, measure, flow, reflow, placement, paint context and compose each visited ~55k or ~60k owners per switch. Measure and composition are the two largest individual drains. The scroll window bounds the *emitted* drawing and hit entries, not the mounted occurrence geometry, inherited inputs or retained composition work on a cold subtree. On warm switches installing the patch separately evicts outgoing layout entries (~20–23 ms) and binds incoming changes (~7 ms). This is `patch tree actor`, not `edit apply`.
- **Reading the Wayland report:** `Accepted.at` is recorded *after* the final apply slice, so `pipeline submit->frame callback` does **not** include declaration construction, reconciliation, encoding, decode, prepare or apply. `pipeline tree` already includes install, layout and refresh. For the two supplied samples, layout is 168/191 and 173/202 ms of tree time; drawing/presentation is not the switch bottleneck. `fps=0.2` means one frame in an otherwise idle five-second window.

## Reproduction

Use disposable sibling copies of `emerge` at `904547f` and `emerge_demo-retained` at `8853c8a`; the probes intentionally write to stderr and should **not** be used to benchmark scrolling. From their parent directory:

```sh
patch -p1 < emerge/bench/support/full-tab-profile.diff
cd emerge_demo-retained
export ERL_FLAGS='+S 4:4' MIX_ENV=test
mix deps.get
mix deps.compile emerge --force
mix compile
for i in 1 2 3 4 5; do
  mix test --no-compile test/full_viewport_test.exs > /tmp/tab-profile-$i.log 2>&1 || break
done
```

`TP` intervals are microseconds; the first set is initial upload, not a tab switch. For the control keep **only** the test-file hunk: its render/click timers and route assertions remain the same. Rebuild the uninstrumented sibling dependency. The headless control and instrumented round trips passed in all ten measured sessions. No production NIF, quotas or application code need changing.
