# Hover follows the installed scene

**Implemented** in the shared retained headless and Wayland dispatcher. Pointer movement and scene installation use the same hover-path comparison. A ready but uninstalled frame has no effect on input.

A departure uses the old element-local coordinates, but it can notify **only a leave handler on the same attachment in the installed scene**. Moving a subscribed element away from a stationary pointer sends one leave. Withdrawing the handler, removing the element or rebinding a handler without changing the hit path sends none. A replacement under the pointer can receive enter. Installation never synthesizes a move.

## What changed

- `session/dispatch/mouse.rs` uses one callback route. The existing hover-parent link says whether the attachment accepts leave, even when clipped out of the incoming hit geometry. No retirement records, new indexes, credits or reader pins.
- `session/scroll.rs` no longer keeps or remaps a second cursor position. Thumb hover and unfocused keyboard scrolling read the dispatcher's pointer sample. Capture still has its own drag coordinates. Visual hover still uses its own pick: a style-only overlay can highlight while a button underneath receives the callback.

## Verification

- The original demo dropdown test passed headless with its pre-workaround `menu_button` loaded in the test VM: open under a stationary pointer, enter the popup, leave to dismiss, reopen and select Showcase. No demo source change.
- 50 focused headless tests, 34 installation-stage tests and 6 private Wayland protocol tests passed. Controls include passive withdrawal, changed route plus displacement, pre-first-frame input, real exit before installing a replacement, cleared cursor on target reset, and a Wayland unsubscribe. No physical seat test.
- Rust: 454 passed, 4 ignored; Clippy clean. Full Mix seed 17: 1,025/1,054 passed, 21 excluded, the same 29 failing test names as step 10.
- Five pinned frames kept their own leave eligibility and geometry. Both 256 and 20,000 rows delivered at the default limit and 80% headroom; the release sparse edit gate recorded zero allocator calls from prepared apply through sealing. These are not measurements of combined listener peak memory.
