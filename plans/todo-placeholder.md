# Priority 1 — Todo placeholder behind an editor (T1127)

**Implemented as public regressions.** `main` put italic “What needs to be done?” behind a transparent ordinary TextInput on a white 260×64 host. The current demo puts the input in `Nearby.in_front` instead. Exercise both arrangements with `Nearby.behind_content` and the real headless dispatcher. Keep the editor occurrence stable across updates.

1. Compare installed empty pixels with a cold detached drawing. Count actual dark text pixels in the original sample area (>40), not just equality. Give the placeholder a competing click listener.
2. Click the ink and prove the editor focuses and accepts text. Verify placeholder ink while focused, then echo a single typed character through the viewport and remove the placeholder as the application does. Check a blank area beyond the character/caret. Backspace, echo the empty value and verify the same placeholder returns.
3. Scroll completely away and back. Check the installed away frame and recovered text, then type again to verify editor authority. Use delivered pixels and messages, not sleeps. Stop on significant divergence. Otherwise repeat the live tests, run the full native and Mix suites and update the historical audit follow-up before committing.

## Results

[Two live tests](../test/emerge_skia/todo_placeholder_test.exs) use a narrower hint region than the historical sample (x=48..229, y=18..49) to exclude the caret and typed character. Both see more than 40 dark pixels and click an actual one. The editor focuses, the competing listener stays silent, and the typed X produces ink while the hint region turns entirely white. Clearing restores that region byte-for-byte. The fully blue away frame separates the two visible states; typing Y after the return verifies focus survived. No renderer change.

Both variants passed six consecutive runs each at seeds 17 and 42. The ordinary and `Nearby.in_front` cases use the same headless input and output path; a native test with synthetic hit tables is not needed.

Final priority-one verification: default native 821 passed / 8 ignored; CPU-only 794 / 7; headless stage isolation 59 passed; full `mix test --seed 17` 1,400 passed / 48 excluded. The audit inventory still verifies all 1,187 historical IDs and 626 reference definitions.
