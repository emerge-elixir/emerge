# Events System

The registry and event actor below describe the reference renderer. For retained binary headless and Wayland, see [frame installation](layout-refresh-render-flow.md#current-retained-path-binary-headless-and-wayland) and [Nearby clicks and blockers](nearby-semantics.md#paint-and-hits).

## Retained element dispatch

The [mouse dispatcher](../../native/emerge_skia/src/session/dispatch/mouse.rs) sends departures, ordinary move or left release, then arrivals. Common hover ancestors stay active. On installation, leave uses the old geometry but only a surviving listener in the newly installed route table can receive it. Enter uses the new geometry. Neither transition invents a move. Drag capture keeps its own source without redirecting the ordinary mouse callbacks.

The [style inbox](../../native/emerge_skia/src/tree/interaction/styles.rs) carries the latest hover path, focus and pressed attachments, not a queue of toggles. A held layout can paint only the final selection without losing any of the ordered application messages. See [installed listeners](../../test/emerge_skia/installed_listeners_test.exs) and [held handoffs](../../test/emerge_skia/stage_isolation_test.exs).

## Retained single-line input

On binary headless and retained Wayland, a pointer press or Tab can focus an `Input.text/2` field with no listener. A text commit replaces the selection or inserts at the caret. For example, `{:text_commit, {"b", []}}` at the end of `"a"` paints `ab` and delivers `{:edited, "ab"}` if the field declares `Event.on_change(:edited)`. A matching controller echo is not another edit.

Click or drag to select using the installed glyph positions; Shift extends the selection and a double click selects a Unicode word segment. Left/Right and Home/End move by scalar or to the line boundary; Shift extends those moves. Backspace and Delete operate on a selection or one scalar. Ctrl/Meta+A selects all. Copy, cut and paste use the Wayland seat clipboard when available; the binary headless clipboard and middle-button primary selection are renderer-local. Moving or copying a selection sends no `on_change`. A narrow field reveals its steady caret without scrolling an enclosing port. On Wayland, forwarded keyboard text and optional `text-input-v3` feed the focused editor independently of raw subscriptions. Preedit replaces the visible selection, not the controlled value; only a committed value change sends `on_change`. See [scope, bounds and tests](../../plans/input-parity.md#step-2-single-line-selection-and-editing).

## Retained multiline geometry

`Input.multiline/2` is one focused editor, not a column of fields. Its installed row table maps local y to a visual line, then local x to a scalar caret or word. Hard newlines consume one scalar; a soft break consumes none. An empty last line after LF has its own caret position. Replacing the width or route affects picks only after installation. Text commits use the mounted prediction and one binary change callback; a selection or width change sends none.

Enter and Shift+Enter replace the selection with one LF unless an installed keydown binding intercepts them. Up/Down choose the nearest pen on the adjacent visual row; Home/End stay line-based, and Shift extends across hard or soft breaks. If a keystroke precedes presentation of the previous edit, it uses predicted text but **installed** width and advances. Pointer picks always use visible rows. A constrained field reveals the caret inside its padding; selection, glyphs and inverse hits move together without an application scroll callback. Mouse drag selects; touch tap picks on up. A touch pan uses the enclosing port unless the field itself has an enabled, overflowing axis. Explicit editor scrollbars share the controller below. While focused, manual scrolling can move the caret out of view. A subsequent edit or caret move reveals it without emitting an `on_scroll` callback. See [D37](retained-decisions.md#d37-scroll-wrapped-editor-rows-and-reveal-the-caret) and [step 5](../../plans/input-parity.md#step-5-multiline-editing-and-internal-scrolling).

## Retained focused keys

A key binding makes its element focusable. The installed frame supplies both the matcher table and the route epoch. `:exact` requires the same modifier set; `:all` permits extras. On a matching release, `:key_up` is delivered before a completed `:key_press`. A repeat is another down, not another completed press. Changing focus or removing the matched binding cancels completion. The native route string selects a registry entry; it is not an application payload. The [viewport](../../lib/emerge/runtime/viewport.ex) sends the stored message unchanged, even to another PID. A binary `:change` still passes through `wrap_payload/3` exactly once. [Epoch and wrapping tests](../../test/emerge/viewport_submit_routes_test.exs).

A matching editor down intercepts its default command. A separate injected text commit is suppressed only if it corresponds to the intercepted key and modifiers. Plain Tab/Shift+Tab keep their traversal semantics. See [precedence, repeat and install-race tests](../../plans/input-parity.md#step-3-focused-keys-and-button-activation).

## Retained scroll dispatch

On binary headless and Wayland, each installed frame carries its scroll regions, the links to their enclosing scrollports, the inverse transforms and the callback route. A wheel component bubbles from the winning region to the first enclosing port that can move in that direction; it does not fall through to a covered sibling. A track press centers the thumb. A thumb drag preserves the grab point; a content drag selects a port after 8 device pixels of motion. A captured scroll consumes the click. A new installation rechecks capture and thumb hover, even with a stationary pointer.

The [display driver](../../native/emerge_skia/src/session/scroll.rs) accumulates from the last installed or newer pending fraction. It posts an absolute receipt, wakes the tree actor, then sends at most one `%{x: float, y: float}` for each changed emitting port. Raw `:pointer_scroll` subscription is independent. The actor checks attachment, axis epoch and receipt before applying the update. A matching callback echo within five seconds is not a jump. Resize, application proposals and hover changes do not emit callbacks. A held or rejected handoff cannot replace the installed route. [Controller and installed-frame controls](../../plans/scrolling.md#verification).

Wayland chooses one source per axis: use `value120 / 120` in preference to discrete steps, multiplying either by `scroll_line_pixels` (startup default `30.0`). With neither, convert the continuous surface delta by the installed buffer-to-surface ratio. Headless injection already supplies pixel deltas.

Tab uses a separate [installed focus order](../../native/emerge_skia/src/tree/paint/navigation.rs), not pointer hit rectangles. Offscreen controls can be focused and revealed without receiving offscreen clicks. Keyboard scroll, reveal, wheel, pan and release momentum all update the same per-axis controller. Routed focus, blur and press are two-tuples with no payload; the viewport resolves them against the installed route epoch.

[One dispatcher](../../native/emerge_skia/src/session/dispatch/gesture.rs) arbitrates chrome, explicit drag, pan, swipe and tap. Only the primary source owns a gesture; raw observers can see every contact. Wayland keeps the surface position for its coordinate-less up and cancel. If a new buffer changes the coordinate ratio, a held contact is rebound, not moved. A touch fling samples elapsed time and waits for an installed receipt before another update. Editor input, pinch/zoom and focus styling are separate. [Behavior and isolation checks](../../plans/other-scroll-inputs.md#verification).

## Overview

EmergeSkia keeps event state in the retained UI tree and dispatches input by
matching it against listeners rebuilt from that tree in precedence order.

- The tree actor owns tree mutation, layout, rendering, and `base_registry`
  rebuilds.
- The event actor owns listener dispatch, runtime overlay state, and input
  buffering while listener data is stale.
- Listener dispatch is
  `InputEvent -> ListenerInput -> first matching listener in precedence order -> ordered ListenerAction list`.
- The rebuild output is generated during the same main-tree walk that produces
  the render scene.

At a high level:

- Rust owns hit testing, hover/focus/button state activation, scroll behavior,
  scrollbar behavior, and focused text-input runtime.
- Elixir owns payload routing for emitted element events.

## Actors And Responsibilities

### Tree Actor

The tree actor:

- receives `TreeMsg` mutations
- applies and coalesces those mutations against the retained tree
- runs `layout_and_refresh_default(...)` when the tree actually changed
- produces:
  - render scene
  - IME state
  - `RegistryRebuildPayload`
- sends `EventMsg::RegistryUpdate { rebuild }` to the event actor
- sends the render scene to the render thread

### Event Actor

The event actor:

- receives backend `InputEvent`s
- forwards raw observer input to the configured input target
- dispatches listener input against the current precedence order
- owns runtime overlay state such as:
  - click/press trackers
  - drag trackers
  - scrollbar drag trackers
  - text-drag trackers
- buffers listener-lane input while listener data is stale
- retains unsent operation packets and selects send readiness alongside input/control/timers
- installs fresh registry rebuilds from the tree actor
- rebuilds overlay listeners from runtime state after registry changes

### Text multi-click selection

The shared event runtime recognizes repeated unmodified left clicks in editable
text inputs: at most 500 ms apart, within 5 buffer-coordinate pixels, on the same
mount, with a release between presses. Further rapid clicks continue selecting
the word; triple-click line selection is not implemented. Unicode word boundaries
are computed in scalar-index space, and hit testing uses the character under the
pointer rather than the nearest caret (including the right half of a final glyph).

Backends use `EventMsg::input_event` to timestamp button edges before channel
backpressure. `TimedButton` keeps that time through the stale listener queue;
replay time must not turn unrelated clicks into a double click. Motion/scroll
still use the existing coalescing path, and raw observer payloads are unchanged.
Host-owned native dispatch timestamps at entry. Tests inject time without sleeps.

The event-owned click chain resets on other input, edits, focus loss, leaving the
window, mount replacement, excessive motion or timeout. Cursor jitter during the
second press does not collapse word selection. Beyond the movement threshold,
dragging extends a character range from the selected word's start. Selection
uses the existing runtime/tree synchronization and primary clipboard path, so
controlled-input echoes cannot collapse it.

### Render Thread

The render thread only consumes the render scene and IME state. It does not perform
event matching.

## End-To-End Flow

```text
Backend input
  -> InputEvent
  -> Event actor
       -> observer lane forwards raw input (mask-gated)
       -> listener lane dispatches current precedence order
       -> matched listener emits ordered actions
            -> TreeMsg batch
            -> Elixir element event
            -> runtime state mutation
  -> Tree actor
       -> drains and flattens queued TreeMsg batches
       -> applies/coalesces tree mutations
       -> if tree changed: layout + render + rebuild base listener data
       -> if only registry rebuild was requested: may reuse cached rebuild
       -> sends EventMsg::RegistryUpdate { rebuild }
       -> sends RenderMsg::Scene
  -> Event actor
       -> installs rebuild
       -> reconciles retained rebuild state
       -> rebuilds overlay listeners
       -> replays buffered listener-lane input
```

## Listener Data

The event system uses two listener registries:

- `base_registry`
  - built by the tree actor from the retained tree during refresh
- `overlay_registry`
  - rebuilt by the event actor from transient runtime state

Dispatch uses one logical precedence order:

- overlay listeners outrank base listeners
- later-painted children outrank parents and earlier siblings
- within one element, builder code is written in precedence order

The rebuild payload sent from tree actor to event actor contains:

- `base_registry`
- `text_inputs: HashMap<NodeId, TextInputState>`
- `scrolls: HashMap<NodeId, ScrollNode>` (geometry, proposals, mount identity)
- `scrollbars: HashMap<(NodeId, ScrollbarAxis), ScrollbarNode>`
- `focused_id`

## Precedence Order

Listener precedence matches visual precedence.

- The tree walk follows paint order.
- Children are accumulated after their parents.
- Later-painted descendants therefore outrank earlier siblings and parents.
- Within one element, listeners are assembled in explicit precedence order.

There is no bubbling, capture, or handler-side fallback chain. Precedence is
the only conflict rule.

## Listener Inputs

Listeners can match either backend input directly or derived internal input.

Current internal listener inputs are:

- `Raw(InputEvent)`
- `ScrollDirection`
- `PointerLeave`
- `PointerEnter`

This keeps one listener model while still allowing multi-step behavior such as
directional scroll dispatch and pointer lifecycle ordering.

## Dispatch

Dispatch is deterministic.

For one dispatch:

1. scan listeners in precedence order
2. first matching listener wins
3. compute its ordered actions
4. apply those actions in order
5. stop that dispatch

There is no bubbling, capture, or handler-side fallback chain.

## Splitter Listeners

Some behavior is implemented by top overlay listeners that turn one physical
input into a sequence of derived listener inputs.

### Controlled scroll positions

`Emerge.UI.Scroll.scroll_x/1` and `scroll_y/1` accept float fractions in
`[0.0, 1.0]` or semantic child keys. `Event.on_scroll/1` emits a fixed-shape
`%{x: float, y: float}` payload through normal viewport/PID routing, including
macOS host transport. Solve controllers can store the fractions unchanged.
Position attrs do not enable scrolling; keep `scrollbar_x/0`/`scrollbar_y/0`.

Every enabled container has a mount-scoped event session, even without overflow
or a visible thumb. Wheel, drag, inertia, keyboard, scrollbar and focus-reveal
requests converge at the event driver's operation boundary. It applies movement
against live fractions/current geometry, emits at most one callback per changed
container, and publishes an absolute `SetScrollPosition` in the existing
mount-qualified envelope. The tree projects that fraction for rendering and
hit testing. Runtime delta requests no longer reach the tree delta accumulator.

Each axis has its own app-proposal ID, processed watermark and callback-only
five-second echo history. Native receipts do not consume or extend echoes.
Repeated declarations/processed snapshots cannot rewind state or trigger
corrective writes. Fresh unmatched proposals apply once without callbacks;
removing an attr releases control without jumping. No-op/echo proposals preserve
momentum; real jumps cancel affected inertia/thumb anchors and suppress stale
drag-release momentum without turning the release into a click.

Reconciliation assigns semantic keys numeric target IDs after assigning their
new descendants, with one shared lookup index only when key targets are present.
A separate declaration token survives target remounts/resolution changes, so an
old jump cannot reapply merely because geometry or target identity changed.
Targets align layout-box leading edges against the padded content origin and
clamp to range. Nearby mounts and intervening same-axis scrollports are excluded;
a target's `Transform` changes do not move its reserved layout box. Missing targets are consumed
no-ops with a diagnostic when event debug logging is enabled, not deferred jumps.

Geometry changes preserve the live fraction without callbacks. Temporary zero
range renders zero pixels but retains latent progress; disabling an axis resets
it. Callback values round-trip as f64, not through rendered f32 pixel offsets.
As with text inputs, an intentional reset equal to an unexpired echo is ambiguous,
and first-seen responses older than five seconds can become replacements.

### Scroll Splitter

Physical scroll input may contain both `dx` and `dy`.

The runtime installs a top overlay scroll splitter listener that:

- matches raw scroll input
- splits it into directional component inputs
- runs those derived inputs back through the base registry
- aggregates the returned actions

This lets one physical input resolve horizontal and vertical scrolling
independently while keeping normal first-match dispatch.

### Pointer Lifecycle Splitter

Pointer lifecycle ordering is preserved explicitly.

For pointer movement and left-button release inside the window, the splitter
runs:

1. synthetic `PointerLeave`
2. raw pointer input
3. synthetic `PointerEnter`

For window leave, it runs:

1. synthetic `PointerLeave`
2. raw window-leave input

This preserves leave -> raw -> enter semantics without separate runtime-specific
dispatch passes.

## Freshness, Rebuilds, And Buffered Input

The event runtime has two lanes:

- listener lane
- observer lane

Observer lane:

- forwards raw input immediately
- continues forwarding while the listener lane is stale

Listener lane:

- dispatches only while fresh
- buffers/coalesces input while stale
- resumes after `EventMsg::RegistryUpdate`

The listener lane becomes stale when a matched listener produces:

- at least one `TreeMsg`, or
- at least one Elixir element event

Runtime-only overlay mutations do not make listener data stale by themselves.

If a matched listener emits Elixir events but no tree messages, the event actor
adds `TreeMsg::RebuildRegistry` so the tree actor will still send a fresh
`RegistryUpdate`.

A registry update is not automatically a response to the latest listener action:
an animation frame may already have been queued before that action. The shared
actor/host driver sends an opaque native `ListenerBarrier` after each dispatch that
marks the listener lane stale. The tree engine includes that receipt only in a
successful output covering the request; a valid cached no-op response also carries
it without constructing a scene. Failed preparation does not acknowledge it.

The stale listener lane owns a FIFO. Enqueue coalesces only its adjacent tail:
latest cursor position/resize or summed scroll; keys, commits, composition events and
button edges remain ordering barriers. Replay pops from the front and transfers an
untouched remainder when another receipt becomes necessary, rather than rescanning
and rebuilding it. Each registry installation replays at most 64 top-level inputs.
If work remains without another action already making the lane stale, it explicitly
requests a rebuild and yields through the existing causal receipt gate. A cached
no-op response can continue replay without constructing a scene. New raw input stays
behind the retained tail; a previous response cannot acknowledge a later yield.
Replay diagnostics preview only the first 16 labels.

Host text commands, edits and replacement ranges use this same ordered queue;
previously they could bypass a pending raw click/focus decision. While waiting,
acceptance returns `true` to prevent a platform responder fallback, but text,
selection, clipboard effects and callbacks are not applied until dispatch. Host
operations are coalescing boundaries and count toward the same 64-item quantum;
they are not forwarded as additional raw observer events. A replacement range is
bound to the queried mount and an opaque text/focus context: a remount, focus
away/back, intervening content/preedit change or accepted external replacement
cancels the old range. Later ordinary input still resolves against current focus.

This is an ordering prerequisite, **not yet asynchronous local editing**. Per-edit
tree waits remain. Text proposals have mount-scoped IDs, while callback echoes
are matched by value within a fixed five-second window (see below). Removing the
native waits is separate work requiring batched publication and edit/echo authority.
Input/output queues remain unbounded.

Fresh cursor-channel draining also stops after 64 messages, including the initial
input, and never crosses a control message. The host feedback pump processes at most
eight batches per invocation and leaves the next request queued for the next call.
It must not drain that request before checking its budget. These limits count work
items/rounds, not elapsed time, callback work or total retained bytes.

This queue is **not memory-bounded**. Once admitted to it, noncoalescible input remains
lossless and its storage grows with the burst. This is **not end-to-end ingress
qualification**: the current Wayland full-channel sender discards events before this
FIFO, including semantic input. Other backends have different pressure behavior.
Terminal overflow failure and default limits have not been approved. Spare FIFO
capacity persists during partial replay and is released synchronously on full drain
or runtime destruction; coalescing alone is not an overflow policy. A hard limit
requires explicit backpressure/overflow semantics that preserve control/Stop
independently, not silent input eviction.

The event driver also owns an outgoing FIFO when the tree channel is full. It does
not block inside dispatch or split/coalesce operation envelopes: source mounts and
receipts stay attached until delivery. New packets cannot bypass an older deferred
packet. The actor selects output readiness alongside input/control and due timers;
Stop can be consumed without a free outbound slot or registry acknowledgment. A
pending send discovering tree disconnection terminates the event actor. Full drain,
Stop and disconnection dispose owned queue storage synchronously.

The host runtime drains already-queued packets before its outgoing FIFO, at most
512 packets per call (the former host channel capacity). The eight-round feedback
budget still leaves subsequent work queued. These are work quanta, not memory caps.
Outgoing pressure now consumes retained memory rather than blocking dispatch; it
can increase peak retention and does not bound input, callback or BEAM queues.

Renderer shutdown signals render Stop and backend wake before waiting on actor
channel slots. Tree/event Stop sends are selected independently, so one full actor
channel does not withhold the other actor's Stop. Test-harness shutdown uses the
same actor signaling helper. Completion still waits for delivery/disconnection and
thread joins: callbacks, asset teardown and blocked native driver calls are not
preempted. This is not a hard shutdown-latency guarantee.

While awaiting a receipt, older/unrelated rebuilds cannot replace listener state or
release buffered input. A matching rebuild may replay an edit which makes the lane
stale again; that edit gets a new receipt. Receipts are ownership identities, not
reusable counters, and never cross the BEAM or macOS wire protocol. Initial,
unsolicited rebuilds remain installable when no request is outstanding.

Installing an eligible `EventMsg::RegistryUpdate`:

- replaces `base_registry`
- updates retained scrollbar/text rebuild state
- rebuilds `overlay_registry`
- replays buffered input if reconciliation did not immediately stale the lane
  again

Event-side registry draining is also capped at 64 rebuilds and never crosses an
intervening input/control message. Coalescing and causal waits preserve at most one
pending mount-focus request. Native metadata rebinds it to the same still-eligible
mount and current reveal geometry; removal, remount, loss of eligibility or a later
explicit focus choice invalidates it. Eligible-target metadata is immutable/shared
and absent when there are no such declarations. Stop does not wait for a receipt.

Pointer captures and local edit state belong to a mount, not a reusable numeric
node ID. Native registries carry shared mount metadata for listener sources and
retained input/scroll state and focused nodes, built during the existing registry walk. Before
reconciling an accepted rebuild, the runtime discards old-mount captures, hover
state and pending text/slider edits. A buffered release cannot click a replacement,
and old selection/value anchors cannot transfer to a newly mounted input. Same-mount
captures continue using the accepted native geometry and transforms.

Obsolete registry crossings skipped during a causal wait do not generate historical
hover callbacks. After a matching response, stationary hover is revalidated against
accepted geometry when no pointer capture is active. Ordinary fresh crossings still
emit enter/leave, and buffered motion remains ordered before its release. Raw
observers are not called again by revalidation/replay. Real buffered cursor
movement emits its retained/coalesced mouse-move callback once during ordered
replay; only stationary geometry revalidation suppresses synthetic mouse-move
callbacks. Fresh cursor batching can coalesce intermediate positions before
observer forwarding.

This is event-request causality, not a renderer/compositor installation
acknowledgment. Scene enqueue-before-render ordering still does not prove that input
and physically displayed pixels are synchronized. The existing buffered-input queue
and prolonged failure behavior need separate retention/latency qualification.

Binary headless draw/readback failures retain only the newest failed render state.
Autonomous retries back off from 16 ms to a 250 ms cap; a new scene can be attempted
immediately and synchronously replaces the pending one. Successful drawing resumes
normal native animation pulses without restarting admission clocks. Static/terminal
recovery needs no tree pulse. Stop/disconnection remain selectable between attempts.
Registry receipts and input may progress while output is failing: none of this is a
display acknowledgment. Persistent backend errors can remain pending until success
or Stop; this does not reconstruct a lost GPU context. PRIME terminal synchronization,
packed conversion/delivery failures and blocked native driver calls are separate
contracts, not newly qualified by binary draw/readback retry tests.

## Tree Message Batching

The shared actor/host driver collects tree effects from one dispatch, including its
response fence. Operations with node targets travel in a native `EventBatch` with
sorted, deduplicated `(node ID, source mount)` evidence from the installed registry.
Packets retain only target evidence and commands, not a registry or tree snapshot.
Control-only operations use ordinary `Batch` messages.

The tree actor drains at most 64 channel messages per batch, including while
registry output is blocked. Ordinary nested batches flatten; event envelopes remain
intact until the tree engine reaches their position in the message sequence.

At consumption, every target must still be live with the recorded mount. Missing
source evidence or one stale target rejects all node mutations of that operation,
so an obsolete focus destination cannot partially blur a still-valid source. Resize,
rebuild, response-fence and Stop controls remain deliverable. Rejection requests a
current registry; only successful output acknowledges the fence, as usual. Same-mount
work remains valid across unrelated revision changes. This internal protocol does
not undo element callbacks already emitted to Elixir or the host.

Tree-side coalescing happens before refresh:

- event-owned absolute scroll positions apply in operation order; the legacy
  low-level scroll-request accumulator remains available outside runtime dispatch
- hover/active states are last-write-wins per `(element, mount)`
- deferred writes recheck that mount after later topology edits in the same batch
- text content/runtime and slider updates apply in message order

Thus an earlier scroll/style command cannot mutate a replacement even when its
remount occurs later in the same tree batch. One dispatch still normally causes one
refresh, not one refresh per command. Diagnostic command views may inspect envelopes,
but delivery must never strip their mount evidence. Collection, target sorting/checks,
queue retention and synchronous disposal still require cost qualification.

### Retained Registry Output

The tree owns per-node event contributions and persistent ordering records in
`events/registry_builder/retained.rs`. Changed inputs update affected records;
a changed contribution version materializes a complete flat
`RegistryRebuildPayload`. Unchanged versions retain the listener allocation.
Ordering storage reuses identical records, not just equal contribution versions:
neutral records may still need to replace dependencies or release removed owners.

`TreeUpdateEngine.cached_rebuild` tracks the last successfully admitted output.
It is distinct from the tree's compiled candidate: a failed frame can leave
reusable candidate records that a retry must still publish. Explicit
`TreeMsg::RebuildRegistry` requests publish the current candidate, including
mount/fence metadata, without requiring paint when layout remains valid. Input,
scroll and slider state use the same contribution compiler, not a second scan of
the old payload's maps. IME ownership is compiled independently of painting.

## Hit Testing And Interaction Geometry

The tree-side compiler resolves frames and `tree::scene` context into listener
regions, clips and coordinate transforms. Matching is clip-, rounded-corner-,
scroll- and transform-aware. The event actor dispatches directly through the
flat registry; it never walks the element tree, retained scene or property graph.
Paint and event compilation are independent, with shared geometry conventions
rather than a fused render/rebuild traversal.

## Pointer Behavior

### Click And Press

Pointer `on_click` and pointer `on_press` share the same left-button tracker
flow:

- left press starts:
  - click/press tracker
  - drag tracker candidate
- drag threshold promotion drops the click/press tracker and clears its pressed feedback
- release followups are looked up again from the current base registry

`on_press` also has focused keyboard `Enter` support.

Pointer swipe listeners (`on_swipe_up`, `on_swipe_down`, `on_swipe_left`,
`on_swipe_right`) reuse the same press-origin drag threshold flow:

- left press starts a drag tracker candidate
- once movement clears the deadzone, runtime waits for a dominant axis intent
- if vertical or horizontal intent is clear, scroll gets first claim on that axis only
- if no scroll listener matches the locked axis, runtime promotes to swipe tracking instead
- active drag-scroll and swipe tracking both stay axis-locked until release
- swipe direction is decided on release from final net displacement along the locked axis
- short locked-axis displacement does not emit a swipe event

Focused elements can also register direct keyboard listeners:

- `on_key_down`
- `on_key_up`
- `on_key_press`

Keyboard listener matchers use canonical key atoms such as `:enter`, `:a`,
`:digit_1`, `:arrow_left`, and `:plus`, plus modifier filters drawn from
`[:shift, :ctrl, :alt, :meta]`.

`on_key_press` is release-based: it arms on matching key-down and completes on
matching key-up. `on_key_up` runs before `on_key_press` completion.

Raw key events stay canonical and layout-independent. Text input still arrives
through text commit events, so `Shift+=` matches raw key `:equal` with `:shift`
while committing the text `"+"`.

### Element-local pointer payloads

`click`, `mouse_down`, `mouse_up`, `mouse_enter`, `mouse_leave` and `mouse_move`
carry `%{x: float, y: float}` in the receiving element's logical pixels. Cached
listener actions retain a coordinate descriptor, not a sampled position. Dispatch
inverse-transforms the surface sample, subtracts the scroll-adjusted painted
border-box origin and divides by the prepared layout scale. Hover stacks resolve
each element independently; click followups rebind to accepted source geometry.
Leave coordinates are unclamped. Window leave uses a listener-order snapshot,
separate from the ingress snapshot which may already contain later buffered input.
The NIF emits a map; macOS protocol 20 carries two big-endian f64 fields and decodes
the same map. Normal viewport payload wrapping handles delivery without new routes.
`press` and raw observer payloads are unchanged.

### Completed swipe metadata

All four swipe directions carry `%{start: %{x: float, y: float}, end: %{x: float,
y: float}, duration_ms: float}`. The candidate stores the local press position
and monotonic input time; promotion retains them. Release uses the current
source coordinates and elapsed press-to-release milliseconds. Mouse/touch edges
retain ingress timestamps through buffering and touch-to-pointer emulation.
The macOS protocol 20 swipe body is five big-endian f64s in order:
start x/y, end x/y, duration_ms. Older hosts are rejected during initialization.

### Explicit captured drag

`on_drag` adds a separate `drag` route with `%{phase: :start | :move | :end |
:cancel, x: float, y: float}`. A left press installs a mount-owned pointer-capture
tracker. Overlay listeners own subsequent real moves and release anywhere; each
registry rebuild rebinds the source coordinate descriptor. Stationary cursor
revalidation does not emit drag moves or initiate another feedback cycle.
Window leave/focus loss cancels at the listener-order last position. Missing,
removed-handler or remounted sources drop capture; it never transfers to a
replacement. Physical hover enter/leave and raw observers are unchanged.
The NIF emits a map; the macOS drag body is a phase byte followed by two f64s.

### Mouse Down / Mouse Up

- `on_mouse_down` is left-button only
- `on_mouse_up` is left-button only
- `on_mouse_up` remains targeted to the release location
- some style-clear behavior is release-anywhere, leave, or blur-driven

### Hover

Hover tracking is listener-driven. Retained active flags can bootstrap a fresh
runtime, but after an observed transition the runtime hover stack is authoritative,
including when empty. Rebuilding or reusing cached listener geometry must not
reactivate a source that already left. This keeps event-only and paint-only hover
updates free of forced full-registry rebuilds without replaying stale ownership.

- event-only hover and style hover both retain hover-active state
- hover enter/leave listeners are built from current retained state
- `:mouse_enter`, `:mouse_leave`, and `:mouse_move` are emitted only when the
  corresponding listener flags exist
- pointer lifecycle transitions are resolved as leave -> raw -> enter
- raw move handles hover transitions while the pointer stays inside the same
  element

Scrollbar thumb hover is element-local:

- raw move computes thumb enter/leave while the pointer remains inside the
  element
- element leave clears any active scrollbar hover
- there are no separate scrollbar enter/leave dispatch passes

### Style Activation

These are style-only tree/runtime states, not element events:

- `mouse_over`
- `mouse_down`
- `focused`

They are activated by tree messages such as:

- `TreeMsg::SetMouseOverActive`
- `TreeMsg::SetMouseDownActive`
- `TreeMsg::SetFocusedActive`

Layout then merges active style blocks in this order:

- `mouse_over`
- `focused`
- `mouse_down`

Later style layers win on conflicts.

State style blocks currently support decorative attrs from these categories:

- background
- border: `border_radius`, `border_width`, `border_style`, `border_color`, `box_shadow`
- font: `font`, `font_weight`, `font_style`, `font_size`, `font_color`, `font_underline`, `font_strike`, `font_letter_spacing`, `font_word_spacing`, `text_align`
- svg tint: `svg_color`
- transforms: `move_x`, `move_y`, `rotate`, `scale`, `alpha`

Because these styles are merged before measurement and resolution, layout-affecting
decorative attrs such as `border_width` and `text_align` participate in the
same frame as the active interaction state.

## Scroll Behavior

Wheel, drag-scroll, and key-scroll all use the same directional availability
model.

### Directional Listener Registration

A scrollable element only registers listeners for directions it can currently
satisfy:

- `x-` if `scroll_x > 0`
- `x+` if `scroll_x < scroll_x_max`
- `y-` if `scroll_y > 0`
- `y+` if `scroll_y < scroll_y_max`

If an element cannot scroll in a direction, it does not register a listener for
that direction at all.

This is what allows propagation to parents naturally: if the child has no
matching listener for that direction, the parent can win through normal
precedence order.

### Wheel And Trackpad Scroll

Physical scroll input may contain both `dx` and `dy`.

The runtime handles that by installing a top overlay scroll splitter listener:

- it matches raw scroll input
- splits it into directional component inputs
- runs those derived inputs back through the base registry
- aggregates the returned actions

This preserves first-match dispatch while letting one physical input resolve
both horizontal and vertical scrolling independently.

### Drag Scroll

Drag scroll uses the same path as wheel scroll after drag activation.

- pointer movement becomes synthetic scroll input
- that synthetic input is split into directional components
- those components are run back through the base registry

So drag scroll and wheel scroll follow the same propagation and precedence
rules. Release momentum targets the container that consumed the latest movement
on the fling axis, not the element where the press started. A drag starting on a
pressable list item therefore flings its scrolling parent without pressing the item.

### Key Scroll

Arrow-key scrolling is ordinary per-element listener matching in the base
registry.

It uses the same directional availability rules as wheel and drag scroll.

There is no separate fallback key-scroll subsystem.

### Scrollbar Hover And Drag

Scrollbar behavior is also listener-driven.

- scrollbar hover is computed by the element's raw move listener
- element leave clears active scrollbar hover
- thumb or track press starts runtime scrollbar drag state
- thumb drag emits `ScrollbarThumbDragX` / `ScrollbarThumbDragY`
- release clears scrollbar drag state

Scrollbar press listeners are more specific than the generic element-wide
left-press listener, so scrollbar drag starts from the scrollbar region rather
than from generic click/drag bootstrap.

### Scroll State And Clamping

Scroll state is owned in Rust.

Per axis, retained state includes:

- offset
- max offset

Clamping rules:

- offsets are clamped to `[0, max]`
- if max shrinks, offset clamps toward start
- if max grows and previous offset was at end, end anchoring is preserved
- if a scrollbar axis is disabled, that axis offset and max are cleared

### Scroll Rendering Notes

Rendering applies scroll state directly:

- child content renders under translated scroll offset
- clip rects are padding-aware
- scrollbar thumb geometry is derived from viewport/content ratio and current
  offset
- hover is axis-specific and widens thumb thickness for the hovered axis

## Focus Behavior

Focusable elements are not limited to text inputs.

Current focusable behavior includes elements that are:

- text inputs
- pressable
- explicitly focus-listening (`on_focus`, `on_blur`)
- keyboard-listening (`on_key_down`, `on_key_up`, `on_key_press`)

### Focus Changes

Focus transitions are expanded into concrete actions such as:

- Tab / Shift+Tab traversal is handled on key-down, matching mainstream toolkit behavior
- `on_key_press` remains available for completed key gestures that should fire on release

- blur element event
- focus element event
- `SetFocusedActive`
- text-input runtime sync
- reveal scroll requests

Reveal scroll requests are precomputed during rebuild from retained scroll
contexts and emitted during the focus transition itself.

### Tab And Shift-Tab

Tab handling is global, but derived from paint-order focus entries gathered
during the rebuild walk.

Behavior is:

- no focused element:
  - `Tab` -> first painted focusable
  - `Shift-Tab` -> last painted focusable
- focused element:
  - `Tab` -> focusable painted after it
  - `Shift-Tab` -> focusable painted before it

Window blur clears focus through a window-level blur listener.

## Text Input State

Text input state is modeled with unified `TextInputState` for both single-line
and multiline inputs.

It contains both live editing state and layout metadata used for caret
hit-testing:

- content
- cursor
- selection anchor
- preedit text
- preedit cursor range
- focused flag
- `emit_change`
- text frame, alignment, and font metadata

### Editing Semantics

- text editing works regardless of `on_change`
- `on_change` only gates emitted `:change` element events
- typed insertion, backspace, delete, cut, paste, and selection replacement are
  handled in Rust
- multiline inputs insert newline on `Enter` by default and support wrapped
  caret movement and hit-testing
- matching `on_key_down` handlers can suppress default keydown-derived editing
  before the following text commit is applied
- focused cursor, selection, and preedit state are preserved across rebuilds
- focused runtime edit state remains the source of truth across rebuilds
- rebuild metadata refreshes geometry and style data used by later editing and
  caret hit-testing

### Controlled Values And Echoes

The event runtime owns live editing state for each mounted input; the retained
tree mirrors it for rendering. Native content snapshots do not replace live text
or cause corrective content resends. Geometry/style and native ordering receipts
still update normally.

Every changed Elixir text declaration becomes a `TextInputContentProposal` with
an increasing ID within its mount. The latest declaration is retained separately
from native content, even while unfocused. Native edits never clear that proposal.
Style-only patches repeating the last app value do not create a new proposal.
Registry/animation snapshots retain its ID; the event runtime processes it once
using `last_processed_proposal_id`.

For a new proposal:

- An expected `on_change` echo acknowledges the matching value and earlier queued
  values, without changing live text, cursor, selection, or IME composition.
- A value already equal to live content is a no-op.
- Otherwise, accept it as an app replacement and publish content/runtime state to
  the tree once, without emitting another `on_change`.

Expected echoes are recorded only for emitted change callbacks. Native tree
acknowledgments do not consume them. Unmatched entries expire five seconds after
recording, independently of frame rate; rebuilds do not renew them. Entries are
pruned on enqueue and reconciliation. A first-seen response beyond that window
may be treated as a replacement; an already-processed proposal stays ignored by
ID even after its echo expires. History survives blur/refocus but is discarded
with its mount. These rules apply equally to physical and virtual keyboards.

This value-based contract assumes ordered app publication, with possible render
coalescing. An intentional reset equal to an outstanding unexpired echo cannot
be distinguished from that echo. Proposal IDs identify app declarations, not the
native edit that caused a controller update; they are not an end-to-end edit
acknowledgment protocol.

### Selection And Clipboard

- selection is tracked by cursor + selection anchor
- mouse drag selects text in focused text inputs
- `Shift` with arrows/home/end extends selection
- multiline inputs also support `ArrowUp` / `ArrowDown` movement and line-based
  `Home` / `End`
- Linux PRIMARY selection is tracked separately
- middle mouse button pastes from PRIMARY
- copy/cut/update of PRIMARY selection happens in Rust runtime

## Observer Input And Elixir Responsibilities

Raw input forwarding is separate from listener dispatch. Applications subscribe
with `config.input.events`, an atom list defaulting to `[]`; numeric masks remain
private to native/transport code. The viewport converts native `:cursor_pos`,
`:cursor_button`, `:resized` and similar names, plus numeric actions, into the
`Emerge.Input` callback contract. See the [input guide](../tutorials/handle_input.md)
for the full table; standalone `EmergeSkia.set_input_target/2` retains its native
message envelope. Window close bypasses observer subscriptions.

Subscription replacement does not disable element listeners or native text/scroll
processing. DRM display-off uses a separate backend gate to ignore UI input and
clear transient buffered interactions; it is not an observer mask or a strict
power-cycle epoch guarantee. The application's independent wake reader stays active.
Optional DRM touch wake runs before this gate and never forwards its consumed
contacts to observers or elements. Its accepted-wake control notification bypasses
raw subscriptions to synchronize viewport intent. The viewport delivers
`{:display_wake, gesture}` to `handle_input/2` only when `input.events` includes
`:display_wake`. This category has no native raw-input mask bit: filtering it must
not suppress the internal control notification or intent/recovery updates.
It does not reopen UI input before presentation.

Observer input:

- is forwarded to the configured input target
- is filtered by the current input mask
- continues while the listener lane is stale

Elixir responsibilities remain:

- build the `%{element_id_bin => %{event_atom => {pid, msg}}}` routing map
- encode event attrs as presence flags in EMRG
- receive Rust-emitted element events and forward stored payload routes

## Supported Element Events

Current emitted element events are:

- `:click`
- `:press`
- `:swipe_up`
- `:swipe_down`
- `:swipe_left`
- `:swipe_right`
- `:mouse_down`
- `:mouse_up`
- `:mouse_enter`
- `:mouse_leave`
- `:mouse_move`
- `:change`
- `:focus`
- `:blur`

`mouse_over`, `mouse_down`, and `focused` styling do not emit element events.
They are retained tree/runtime state used by layout/style merging.

## Nearby Status

In the reference registry:

- nearby mounts are retained on host elements, not decoded ad hoc during render
- layout computes nearby frames once and shares them with render, hit testing,
  and listener rebuilds
- nearby traversal order now participates in listener precedence and focus order
- nearby nodes are hit-testable, focusable, and preserve runtime state like
  normal retained nodes

## Current Limits

- no bubbling or capture propagation
- no double-click semantics
- no button/modifier metadata on element pointer events (only local position)
- no right/middle element-level down/up events
- no multi-touch or gesture event model yet

## Key Files

- `native/emerge_skia/src/events.rs`
- `native/emerge_skia/src/events/registry_builder.rs`
- `native/emerge_skia/src/events/runtime.rs`
- `native/emerge_skia/src/lib.rs`
- `native/emerge_skia/src/tree/layout.rs`
- `native/emerge_skia/src/tree/render.rs`

## DRM contact-local virtual keys

DRM uses the private `native/emerge_input` crate: PIC-static libinput, libevdev,
mtdev and libudev-zero. A path context avoids requiring a udev daemon, database or
hotplug helper. Emerge reconciles device nodes itself; libinput owns evdev packet
and contact decoding. The C shim copies normalized scalar events and destroys the
native event before Rust dispatch. Native context/device references remain on the
input-owner thread. Quirks are immutable data embedded in the NIF.

`InputEvent::Touch` carries a contact lifetime ID and down/move/up/cancel phase.
The adapter allocates a new ID on down, independent of reusable seat slots, and
stores each contact's position for up/cancel. Device removal emits cancellations,
not releases. Touch phases are delivered in order, never coalesced across IDs.
The `:touch` raw subscription has its own bit (0x100); pointer masks do not opt
into new callback shapes.

The event runtime resolves a virtual-key down against the base registry, then
stores its tracker, pressed-style ownership, focused-input mount and hold/repeat
deadline by contact ID. It does not overwrite the mouse click/virtual-key capture.
Only that contact's movement can disarm it; release commits one armed tap, while
cancel never activates. Same-key contacts share visual feedback until the last
armed owner releases/cancels. A mouse release cannot clear another contact's
feedback either.

Touch input retains identity through the normal stale-listener FIFO and raw
observers are forwarded only at receipt, not replay. Rebuilds refresh contact hit
regions and discard captures for changed key declarations, removed/remounted keys
or changed focused-input mounts. Hold timers pause while listener data is stale
and resume only after capture reconciliation; hold/repeat releases do not append
an extra tap. Blur and disabled-input lifecycle cleanup discard pending captures.

Non-key UI still uses one primary touch projected onto the existing pointer
pipeline, preserving row taps, drag capture and scroll inertia. Cancelling that
primary touch cancels its pointer capture without activating a row or cancelling
an independently held virtual key. This is not a general pinch/swipe/multitouch
listener API. Wayland and macOS pointer handling remain unchanged.
