# Shared recording arenas

The [previous change](recording-capacity-bounds.md) reduced the number of logical slots. This one changes what a slot *is*. It does not reduce headroom, guess which elements will paint, change the wire/UI, or shorten a reader's lifetime.

## Result on the unchanged Showcase

| Median | Eager slots | Shared arenas |
|---|---:|---:|
| First Layout → Interaction click | 320.6 ms | **110.4 ms** |
| Repeat click | 68.2 ms | **67.8 ms** |
| Mount Layout | 286.5 ms | **168.5 ms** |
| Whole measured workload | 2.447 s | **1.993 s** |
| Process high-water RSS | 1,051.0 MiB | **336.4 MiB** |

Six alternating fresh VM pairs, reset verified outside the clock, click through observation of the matching edit's Wayland surface callback (not scanout). First click won 6/6; paired median **−65.0%**, range −69.0% to −63.3%. Repeat median reduced within each VM first: **no material warm change**. Process RSS includes the rest of the application. [Raw click pairs](recording-arenas/clicks.csv) · [RGB hashes](recording-arenas/pixels.csv).

Three separate diagnostic pairs agree on the cause. First-click writer prepare **197.9 → 20.4 ms**, including workspace provision **180.7 → 2.8 ms**, of which recording reserve **178.5 → 0.43 ms**. Retiring old Layout took **42.0 → 0.93 ms**. Producer **50.9 / 50.5 ms**, render/submit **8.0 / 7.3 ms**. These are separate medians, not an additive release trace. Mount and Interaction workspace grants stayed **392,985,657 / 804,139,049 B** and the overlapping peak stayed **1,197,124,706 B** on both arms. First-click document/media peaks **13,833,358 / 2,680,704 B** also matched. Repeats required no arena growth. [Stage times and charges](recording-arenas/profile.csv) · [old slot types](recording-arenas/stock.csv) · [new runs](recording-arenas/runs.csv).

Cold is still **60 ms over the 50 ms target** and warm is **18 ms over**. The first-click Elixir producer alone is now approximately the full target; neither provisioning nor GL draw is the next 60 ms opportunity.

## Representation

Before, each of the 1,169,625 slots for the first Interaction workspace required its own `Arc` allocation. Of those, 557,095 were `Vec` leaves or material byte buffers with another allocation for the payload. That's **at least 1,726,720 allocations** for the pool backing alone (from the type/slot ledger, not a whole-process allocation trace).

After, the exact same 1,169,625 slots fit in **36 typed runs** totaling 351,518,408 bytes of address space, plus one small `Arc` control allocation per bank: **72 allocations for this same backing**. This does not count unrelated layout, compiler, font, or BEAM allocations. The page tree still supports fragmented immutable records. Its forks and leaves now live *inside* the runs; there is no per-leaf `Vec`. Drawing headers, ordinal nodes, binding programs, fitted-image slots and material bytes use the same storage.

`tree/paint/pages/arena.rs` owns the allocation and synchronization. Admission checks aligned layout arithmetic and acquires the entire run before linking it. Unissued space is represented by a cursor; reserve and teardown don't initialize or visit a million empty slots. A writer takes a fresh or recycled slot and initializes its prefix. A reader holds an arena reference and a stable slot address, not a reference into a growable vector. Reads need no lock. Final release drops just the initialized values, outside the free-list lock (children can be in the same bank), then returns the slot. Partial initialization unwinds the same way. Growth appends a run; it never relocates a pinned record.

**Cost and lifetime trade-offs:** a surviving handle keeps its whole bank allocated. A pinned scene retains the workspace grant; don't infer the cost of maximum simultaneous readers from the RSS of a single tab visit. One growth needs a contiguous *virtual* allocation for that bank, not for the entire workspace. An allocation can fail; a refused growth cannot invalidate old handles. The grant keeps the earlier logical byte floor and covers even single-slot aligned runs. `malloc`/address space is not physical residency: on Linux unused pages need not be faulted in. Writing a newly exposed record still costs time even though it doesn't call the allocator.

## Validation

- Unit tests cover over-alignment, unissued space across multiple grows, failed growth with live pins, partial initialization on panic, recursive child release to the same bank, destruction before reader release, concurrent final readers and reuse. The real allocator gate reserves 8,192 × 128 `u32` items in two calls (control + run), writes all 1,048,576 while retaining all leaves with **zero allocations/reallocations/frees**, injects `ENOMEM` on growth, retries with one allocation, and verifies all pinned values. Reuse has zero calls; destroying the expanded bank frees three allocations.
- Wayland/OpenGL Rust release suites (ordinary and `bench-diagnostics`): **659 passed / five ignored** each. The 256- and 20,000-row fitting gates pass. With 20,000 rows, first prepare 7,776 B / 26 allocations; no reallocations; apply, publish, install, refresh/seal and fitting scroll stay allocation-free. Explicit 20k installed-listener lower-bound gate passed (8,086,717 B; not a whole-process memory estimate). Library Clippy `-D warnings` and Cargo format passed.
- The four low-level arena tests also ran against the production arena source in standalone Miri (strict provenance, including eight seeds, tree-borrows, and i686 strict provenance). This checks the tested lifetimes and layouts, not the whole Skia/NIF or a proof of all unsafe interleavings.
- No-scroll 4,097-node / ten-strike raster control, 16 alternating pairs: first frame **90.11 / 90.00 ms**, repeat **57.82 / 57.63 ms**; all 96 hashes matched. [Raster samples](recording-arenas/control.csv). Both arms refused 360 MiB Layout and accepted 400 and 450 MiB [under the same quota](recording-arenas/quota.csv).
- Full Mix on the final NIF: **1,235/1,251 passed**, 21 excluded. The [15 known baseline failures](workspace-provision/mix.csv) plus a 100 ms pointer-message timeout in `wrapped_row_fill_test.exs:380`; all 16 tests in that file passed when rerun separately. Not a green full CI run.

## Is the first-click win just delayed page faults?

A separate, unshipped candidate wrote a byte to **every 4 KiB OS page** (and the final byte) of each run at reserve time, including unused capacity. Three order-balanced fresh VM triples: eager baseline **323.1 ms**, ordinary arena **109.8 ms**, prefaulted arena **129.8 ms** first click. Prefaulting cost ~20 ms here; even prefaulted, the arena was ~193 ms faster than the eager objects. Corresponding median peak RSS was **1,031 / 334 / 830 MiB**. Avoiding first-touch of unused memory explains much of the RSS win, not most of the latency win. [Prefault samples](recording-arenas/prefault.csv). This is not a prediction of worst-case residency for a fully utilized workspace.

Reproduce the primary comparison using the [private-seat instructions](workspace-provision.md#reproduction), unchanged demo and 80% tree headroom. Baseline release NIF SHA-256 `f7593b5c920741a65a39c918977a577fdf5f2318a73deb270590bfe5b8851fb8`; new `6619d751dc4984a7aafa03ef5853d47077753090cbead38090a103e2648a8b18`. Six primary pairs ran after test builds, with separate instrumented VMs for the three diagnostic pairs. To collect the pool ledger, log slot count, width, allocation layout size and whether the bank is new at the successful `Arena::reserve` boundary in a disposable build. Neither diagnostic logging nor prefaulting is in production.
