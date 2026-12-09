# Reduce worst-case recording capacity

Start from the adaptive-bank implementation, not the original 32-item banks. Preserve logical admission, pinned generations, rollback, fitting-edit no-allocation gates and lock-free replay. No sizing by observed visibility.

1. Derive tight bounds for typed binary pages across all partitions into nonempty records; validate against enumerated small partitions and actually issued slots.
2. Inline a binding trie tip (an already reference-counted program) into the parent link or root. Reserve only branching nodes, using the same proven generation overlap and the maximum number of keys per side. Exercise empty, singleton, sparse high keys, replacement, cross-frame sharing and simultaneous pins.
   Bound the hit-side directory by the existing subtree summary of possible input producers and ancestors, not passive drawing-only nodes. Keep the old bound when the summary does not cover the resident envelope; track this capacity independently so adding listeners can require a grant.
3. Compare actual reserved slots, charged bytes, mount, first and repeated clicks, pixel hashes and peak RSS against the immediately preceding renderer. Run Rust, the 20k pinned-reader gate and Elixir tests. Report the remaining gap, not just the improvement.

Results: [qualified implementation and measurements](checkpoints/performance/recording-capacity-bounds.md).
