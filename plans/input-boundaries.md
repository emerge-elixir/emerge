# Priority 2 — Gesture and editor boundaries (T0064, T0089, T0122)

**Implemented as tests.** Test installed headless input, not old drag tracker or registry objects (D5, D28).

- Press, cross 8 px slop, return and release. A plain mouse click survives without a pan target. Contrast touch cancellation, a fitting port and an actual scrolling port. Use a subsequent positive event as a message barrier.
- Mount two keyed editors with autofocus in one revision. Verify the first receives text, a retained attribute edit cannot steal focus, and a later new contender wins even when ordered last.
- Move to the start of nonempty multibyte text, press Backspace, then insert a marker. The only change must be the insertion at scalar zero.
- Repeat across a deliberately rejected presentation via the matched headless stage probes. The old click and editor must still route until the retry installs.

Stop on significant divergence. Otherwise run public controls, matched stage probes and native checks, update the audit and commit this group separately.

## Results

[Public headless regressions](../test/emerge_skia/input_boundaries_test.exs) distinguish mouse return from touch and pan suppression. In a fitting port the mouse click survives; in a genuinely overflowing port a scroll is reported instead. A later autofocus mount wins, not an attribute edit. After Home and Backspace the only change is `éb` → `Xéb`. The matched stage gate rejects a new autofocus pair before installation: the old field and card still route, then the first new field wins on retry. No production change.

Default native 821 passed / 8 ignored; CPU-only 794 / 7. Public input controls 34 passed. Headless stage suite plus these cases 62 passed; the three new cases also passed six consecutive seed-42 runs.
