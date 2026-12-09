# Single-allocation typed recording pools

Incremental change over [the shared recording arenas](recording-arenas.md), not over the old `Arc`-per-slot implementation. `pages/arena.rs` places the pool control after the initial run with checked `Layout::extend`. A nonempty pool now costs **one allocator call**, not two. On the first Interaction workspace this is **36 instead of 72** calls for the same recording-bank backing. It is not a single allocation for the whole renderer. Unused slots need no initialization. Each explicit growth adds one aligned run and never moves a pinned record; a refused first reserve leaves the pool empty and retryable. Quota policy and slot counts are unchanged.

Each occupied slot now owns one bank lifetime share. Cloning an immutable handle increments only the slot count, and a non-final drop decrements only that count. Last release drops the payload, returns the slot under the mutex, then releases the bank share after unlocking. The writer also owns one share, so reads remain valid across growth and writer destruction. No bank-global atomic is touched by copies of independent handles.

## Release comparison

Six alternating fresh VM pairs, unchanged Wayland Layout → Interaction click to matching changed-frame callback; resets verified off the clock. [Primary samples](single-allocation-pools/clicks.csv) · [matched RGB hashes](single-allocation-pools/pixels.csv).

| Median | Separate control | Combined allocation |
|---|---:|---:|
| First full click | 108.0 ms | 108.3 ms |
| Repeat | 69.0 ms | 69.0 ms |
| Mount Layout | 167.2 ms | 168.6 ms |
| Whole workload | 1.988 s | 1.986 s |
| Process peak RSS | 339.3 MiB | 333.3 MiB |

**No measurable full-click win** (paired first median −0.16%, range −7.1% to +2.4%). The benefit is the allocation and ownership contract, not another 65% reduction; the earlier shared-arena change already removed nearly all setup time. Both arms accepted the 450 MiB Layout check. Baseline release NIF SHA-256 `6619d751dc4984a7aafa03ef5853d47077753090cbead38090a103e2648a8b18`, candidate `ea8906aaff3a69f585214f9cc8cd6932187182676e31ad5e4253b84d2f78eedc`.

## Gates

- Interposed allocator: inject failure on the **first** allocation, retry in exactly one allocation, populate 8,192 slots × 128 `u32` values (1,048,576 items) without a malloc, realloc or free. Fail and retry growth with every reader pinned; one successful growth allocation. No calls for reading, copying, releasing, reuse or dropping the writer while pinned. Final reader release frees precisely the two runs.
- Direct test of bank lifetime counts, concurrent writer and slot release, mixed old/new runs, partial initialization on panic, over-alignment and recursive drops. The five arena tests passed standalone Miri (strict provenance with eight seeds, tree-borrows, and 32-bit i686 strict provenance).
- The 256-row and 20,000-row fitting edit gates pass. On 20k rows, first prepare was 7,776 B / 26 allocations, zero reallocations; apply, publish, install, refresh/seal remain allocation-free.
- Normal and `bench-diagnostics` Rust release suites: **660 passed, five ignored** each. Library Clippy (`-D warnings`) and Cargo format passed. Full Mix: **1,231/1,251 passed**, 21 excluded: the [15 known baseline failures](workspace-provision/mix.csv) plus five 100 ms receive timeouts in `bounded_fill`, `wrapped_row_fill` and `single_line_edit`. All 28 tests in those three files passed on a serial rerun. Not a green full CI run.

## Isolated handle-copy cost

To distinguish reference-count traffic from full-click time, a disposable optimized Rust harness built the before and after arena sources against the same minimal crate. Each worker held a different slot in the same bank (`usize`, width 64, so slot counters don't share cache lines). Workers synchronized at a barrier, then each ran 500,000 `drop(black_box((*pin).clone()))` operations. Elapsed time is the slowest worker divided by iterations per worker, **not** click latency. Six alternating process pairs, pinned to cores 4–7. Median single-worker clone+drop **35.9 → 18.4 ns**; with four simultaneous workers on different slots **168.5 → 18.4 ns** per worker operation. Copies of the *same* slot still share its counter. [Samples](single-allocation-pools/handle-copies.csv).
