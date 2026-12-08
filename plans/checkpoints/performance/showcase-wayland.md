# Showcase: clicking Interaction on Wayland/OpenGL

**Stock: 883 ms on the first click, 95.4 ms on a repeat.** The cold stall is mostly *before* Rust publishes the edit: the writer builds font metrics and grows the retained tree workspace. On a repeat, the four Elixir producer calls take about 39 ms, including 27 ms reconciling; native tree work is also substantial. The OpenGL draw is not the largest interval in either case.

This is the actual **Layout → Interaction** button in `emerge_demo@8f999cd`, Emerge `a88509f`. Layout is already visible at the start; no Text visit, direct `:set_page` on the measured edge, prebuilt Interaction tree, or average over tabs. The return click installs Layout for the next measurement. Only the demo's Solve apps and its real viewport run, not the video pipelines.

## End to end, without profilers

| Virtual button → observed callback for the changed page, ms | First visit | Repeat visit |
|---|---:|---:|
| Stock | **883.1** | **95.4** |
| Styled snippet leaves, same engine | **774.4** | **71.7** |
| Median paired change | −12.5% | −24.8% |

Ten pairs of fresh VMs, alternating order; round 1 is the direct first visit after mounting Layout, not cold boot or an empty OS/driver cache. For repeats take the median of rounds 2–5 **within each VM**, then the median across VMs. The styled version won all ten pairs: first-click changes −20.1% to −7.6%, repeat changes −36.2% to −20.7%. Stock repeat VM medians ranged from 87.1 to 99.8 ms. [Individual clicks, µs](showcase-wayland/clicks.csv) (`stock` vs `styled`; the codec columns are a separate experiment).

**What stops the clock:** the [driver](../../../bench/support/showcase_wayland.exs) asserts `backend: :wayland`, requested **and selected** `:opengl`, and `gpu: true`. It finds the routed buttons from an initial Layout declaration. A [persistent virtual pointer](../../../bench/support/showcase_pointer.c) moves on the compositor seat; a `grim` capture must show Layout active and Interaction hovered. From just before sending the button command, time includes both real `wl_pointer` edges (no intentional hold), native input, Solve/viewport messaging, the producer, native writer, tree, GL draw and swap. It ends on observation of **one accepted-edit frame callback**, not on the first redraw or successful `eglSwapBuffers`. Native stats join a successful handoff and callback by frame ID; hover/focus/press-only draws cannot satisfy the accepted-edit timing. Check both button fills again in compositor pixels *after* timing: Interaction active, Layout inactive. The reverse click must pass the same checks. Separate digest runs matched all three full 1280×720 RGB images across the two demos, including the Interaction image (`96d02af54b76b430232325a264ce66f0efd390e1e86e2ee56f09120793bcb496`). This does not qualify every offscreen line or width.

The stock NIF has no per-callback notification for the probe. Its clock includes port dispatch and observing `stats(:peek)` (1 ms sleep; about 2.1 ms between bounding reads here). Stats collection was on, periodic logging, BEAM tracing and native probe prints were off. The separate profile below timestamps the actual client-side events without polling uncertainty. The screencopy process, digest, pointer setup and movement are outside both intervals.

**What this is not:** a `Config.Headless` raster frame, a hardware mouse, or scanout. The private Cage 0.3.1 / wlroots 0.20.2 compositor has a virtual output, 1280×720 at (0,0), scale 1, **no advertised refresh rate**. The client really used EGL/Ganesh on **AMD Radeon 890M, radeonsi, OpenGL ES 3.2, Mesa 26.3.1, `/dev/dri/renderD128`**. A physical compositor/monitor can add a different presentation wait. This measures a Wayland frame callback, not `wp_presentation` feedback or input-to-photon latency.

## Where the click goes

Separate diagnostic run, six fresh **stock-demo** VMs, same first/repeat summary. Times in ms, rounded. [Per-click profile, µs](showcase-wayland/profile.csv). `:tprof` counted exactly one call to each of the four functions on the real viewport PID. The [disposable Rust probe](../../../bench/support/showcase-native-stages.diff) records the left press at Wayland dispatch and the original frame-callback receipt time, even if the device's handoff report arrives later. Join writer by revision, and draw/handoff/callback by **revision and serial**. The `target` line marks the revision expected for that click.

| Measured interval | First | Repeat |
|---|---:|---:|
| **Client left press → matching frame callback** | **865.6** | **101.1** |
| Press → native edit acceptance | 769.6 | 59.3 |
| Elixir: `EmergeDemo.render/1` | 28.2 | 2.3 |
| Elixir: `Compatibility.project/2` | 5.6 | 5.2 |
| Elixir: `Reconcile.update/6` | **34.1** | **27.3** |
| Elixir: `Patch.encode/2` | 3.4 | 3.9 |
| Four producer calls together | **71.1** | **39.4** |
| Rust writer: wire decode slices | 0.5 | 0.5 |
| Rust writer: prepare | **684.7** | **13.6** |
| ↳ Font domain/strike proof, including the metric calls below | 402.9 | 1.4 |
| ↳↳ Skia `get_widths_bounds` in new strikes | **394.8** | **0.16** |
| ↳ `Capacity::provision` on workspace growth | **267.0** | **no growth** |
| Rust writer: apply slice bodies | 2.5 | 2.8 |
| **Native acceptance → callback** (`stats.timings.pipeline`) | **98.3** | **41.0** |
| Acceptance → target scene queued | 86.1 | 31.1 |
| ↳ Tree actor: install the accepted patch | 62.9 | 4.1 |
| Layout, summed over all tree turns in the click window¹ | 22.2 | 26.7 |
| Target render queue wait | 0.03 | 0.03 |
| GL drawing worker, target frame only | 9.4 | 9.2 |
| ↳ Record drawing / finish+flush (includes submit) | 7.6 / 1.7 | 7.7 / 1.4 |
| Presentation worker: blit, sync, swap, connection flush | 0.50 | 0.46 |
| Target handoff → frame callback | 0.62 | 0.24 |

¹ The public per-window `layout` and `event_resolve` counters can include native style redraws: they are **not** per-target-serial timings. Native event resolution across the window was 0.06 / 0.03 ms. Don't sum the table: intervals nest, some work overlaps, and medians are taken per metric. Draw/flush are **host** wall times, including any waits inside those calls, not GPU elapsed queries. On these profiled runs the external observer stopped about 1.3 / 1.1 ms later than the native press-to-callback interval. Don't subtract a profiled stage from an unprofiled click.

* **First visit:** every stock profile made ten new font strikes. [`Strike::new`](../../../native/emerge_skia/src/tree/text.rs) requests both advances and bounds for *every glyph ID in the face*, not just the visible strings. That was 25,252 glyph IDs across the ten calls, zero custom outline paths. A single [workspace replacement](../../../native/emerge_skia/src/tree/wire/publisher.rs) was provisioned during prepare; installing the edit is a separate tree-actor cost. The four Elixir calls were only **8.2%** of the full profiled click (ratio per click). A faster diff alone cannot remove the first-visit stall.
* **Repeat:** no new workspace; two metric tables still constructed, but their Skia metric calls together took ~0.16 ms, not another 395 ms. The Elixir share rose to **39.1%**. Layout → Interaction reuses 39 IDs and creates 4,364; it is a keyed page replacement, not a reorder. In six separate untraced, producer-only VM pairs the four stages took **40.0 → 29.6 ms** warm with the compact snippets. That agrees in direction with the live click; it is not the end-to-end clock.
* **Why the public pipeline number is smaller:** [`Accepted.at`](../../../native/emerge_skia/src/session/admission.rs) is set **after** decode, writer preparation and final apply. A renderer log saying ~98 ms from submit to frame callback on a first click does not contradict a roughly 0.9 s pause.

## Priorities

1. **For the first click, investigate font-table construction and workspace growth separately (hypotheses).** Try preparing reusable metrics for the exact face/size/hinting inputs off the click path, or proving a smaller glyph set while retaining conservative bounds. Keep font catalog invalidation, scale, installed readers and admission limits intact. Compare first-click *and startup/total* time and retained bytes; moving a 395 ms wait to mount isn't a net saving. For the workspace, measure which stores actually outgrow capacity before trying to reuse or reserve individual stores. Preserve refusal without modifying the installed frame; don't raise the 1 GiB demo limit to mask the cost. No native optimization is claimed here.
2. **For repeat clicks, flatten only the formatter's style-only snippet wrappers (measured).** [Demo-only trial](../../../bench/support/showcase-inline-spans.diff): 1,547 fewer new nodes, 149,671 → 110,582 wire bytes; real OpenGL repeat clicks improved by about a quarter. Both BEAM and native process fewer occurrences. It doesn't remove the first visit's font requirements. A public styled-leaf API and layout/whitespace/route parity tests are needed before shipping. Don't flatten application boxes in the reconciler.
3. **If the tree and wire must be identical**, the [exact attribute-map fast paths](../../../bench/support/showcase-attr-shapes.diff) remain a smaller candidate. In a separate alternating stock/codec run, repeat clicks were faster in 8 of 9 complete pairs, paired median **−5.9%**, range **−7.4% to +137%**. The slow session is retained: this isn't a reliable end-to-end win like the styled leaves. See the [producer and equality controls](../../showcase-tab-diff.md#2-make-common-local-attribute-encodings-cheap-before-they-reach-the-wire-table). Copy-on-change projection and avoiding the second bulk-index traversal are further, unmeasured alternatives. GL swap tuning would not address the dominant measured costs on this seat.

**Missing observations:** all ten primary stock/styled pairs completed. In the *separate* codec experiment VM 4 on the codec arm produced a first click but not a full five-round session; it is excluded from paired estimates. In the native diagnostic run all six stock VMs completed, five of six styled VMs completed. The failed styled probe counted one accepted edit but no attributed handoff; the failed codec run counted an accepted edit and handoff but no matched callback. Other frames were reported. The collector does not assign another frame's feedback to an edit; the precise cause was not established. These are failed measurements, **not** 10 s click latencies or proof that nothing was displayed. Neither was retried or replaced with the first arbitrary callback.

## Reproduction

Use the [disposable sibling setup](../../showcase-tab-diff.md#reproduction), not an unrelated compiled NIF. Here: release `wayland,opengl` NIF, EMRG v11, OTP 29 / Elixir 1.20.2, Ryzen AI 9 HX 370, `taskset -c 4-7`, `+S 4:4`, exclusive performance lock, 1 GiB demo workspace limit, normal 80% tree headroom, Linux demo `:warn_and_skip`. The tool below needs only Wayland client headers, `wayland-scanner` and the wlroots protocol XML; **no** NIF changes for the stock timings. With a compiled demo as the working directory:

```sh
probe=$(realpath ../emerge/bench/showcase_tabs.exs)
support=$(dirname "$probe")/support
tmp=$(mktemp -d); mkdir -m 700 "$tmp/seat"
# Set XML to wlr-virtual-pointer-unstable-v1.xml, e.g. from the checked-out Cargo dependency:
XML=$(echo "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/wayland-protocols-wlr-0.3.11/wlr-protocols/unstable/wlr-virtual-pointer-unstable-v1.xml)
wayland-scanner client-header "$XML" "$tmp/virtual-pointer.h"
wayland-scanner private-code "$XML" "$tmp/virtual-pointer.c"
cc -O2 -I"$tmp" "$support/showcase_pointer.c" "$tmp/virtual-pointer.c" \
  $(pkg-config --cflags --libs wayland-client) -o "$tmp/pointer"
export MIX_ENV=test ERL_FLAGS='+S 4:4' TAB_BACKEND=wayland TAB_POINTER="$tmp/pointer"
# Cage, grim and GNU timeout must be on PATH. Only ever inject into a PRIVATE seat.
run_seat() {
  ../emerge/scripts/performance-lock.sh exclusive env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u DISPLAY \
    XDG_RUNTIME_DIR="$tmp/seat" WLR_BACKENDS=headless WLR_RENDERER=gles2 \
    WLR_RENDER_DRM_DEVICE=/dev/dri/renderD128 cage -- sh -c \
    'taskset -c 4-7 mix run --no-compile --no-deps-check --no-start "$1"; echo $? >"$XDG_RUNTIME_DIR/status"' sh "$probe"
  test "$(cat "$tmp/seat/status")" = 0 && rm "$tmp/seat/status"
}
run_seat                             # five direct entries; no BEAM/native probe prints
TAB_PROFILE=1 run_seat               # four viewport calls + public native window counts/times
TAB_ROUNDS=1 TAB_DIGEST=1 run_seat   # independent complete compositor RGB hashes
```

For the detailed native profile, use a **second** disposable Emerge dependency at `a88509f`, apply `patch -p1 < "$support/showcase-native-stages.diff"` from its Emerge root, rebuild that demo's release NIF (`EMERGE_SKIA_BUILD=true MIX_ENV=test mix deps.compile emerge --force`), and run with `TAB_PROFILE=1`. Keep stock untouched. `SC writer` is the accepted edit; `SC draw/handoff/callback` identify its frame. Count `SC strike/domains/provision` only between the matching `target` and `SC writer` lines. Do not mix in the initial mount, the detached Layout locator, or a return click. The measured stock/probe NIF SHA-256s begin `6f4ce4bc2ffa1e75` / `d0d831ff528881ff` respectively.

Follow-up on the **unchanged** declaration: [metric batching vs parallel full strikes, including the repeat and memory gates](large-tree-metrics.md).
