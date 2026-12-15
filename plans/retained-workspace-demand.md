# Retained workspace demand

Separate from [render caching][cache]. Reduce actual reservations and their
credits together. Keep the 512 MiB default, 80% spare headroom, five pinned
readers, editor limits, and input from the last successful installation.
[Interaction][why] is a measurement, not an eligibility rule.

## Work

1. Measure the live writer before and after. Separate cold admission, one
   sparse edit in small and large documents, and large publication batches.
   Use the same release probe, CPU and exclusive performance lock. Inspect
   regressions above 5% and report absolute times. Keep allocation gates.
2. During the existing paragraph word delta, count only spans that can emit
   hits. Cover a wrapper and its Text, closed moves, removal, split behind
   content and departing branches. Size both hit records and hit masks.
3. Count possible draw commands by contribution. Retain the glyph, fund
   inherited rules when present, and reserve wrapper decorations only where
   possible. Be conservative for sampled, interactive and exiting content.
4. Separate the common short multiline payload from long values. Preserve
   maximum simultaneous edits, wrap, selection, IME, rules and old readers.
   Do not allocate on input, presentation or replay to grow an editor.
5. Check native tests, allocator gates, Elixir, and all Showcase mounts with
   the default renderer configuration. Compare the same 4K changed frames.

## Cost rules

No per-frame reservation sweep, new per-element maps, per-word scans or
new queue. Use existing declaration bounds and fixed-size totals. Charge
headroom once. Count an edit against its old and new parent even if only
one end of the edge occurs in the patch. Provision on growth, not every
update. Reader lifetime bounds, not first-frame usage, determine capacity.

[cache]: retained-render-cache.md
[why]: checkpoints/performance/interaction-workspace.md
