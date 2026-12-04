# Drawing banks after viewport admission

**Latest:** [Normal-limit public delivery and separate listener status](base-workspace-ledger.md#normal-limit-delivery-with-funded-base-stores). The figures below are historical.

**Recording is no longer the blocker for the 20k upload.** On the same public v11 wire, recording fell from **1,884,387,016 to 4,529,666 bytes of workspace credit**. The unchanged base charge, **1,484,223,392 bytes**, exceeds the normal 512 MiB single-transaction allowance by itself. Neither the public delivery gate nor the combined listener gate passes.

## What the smaller banks cover

`paint/draw_demand.rs` admits a plain, vertical root scroll Column of start-aligned, positive fixed-height clipped Rows with ordinary Text/Empty leaves. Fills and text rules are allowed; no transformed planes, material effects, image bleed, nested ports, escaping children, or descendant hit programs. This is a conservative fast path, not a new layout primitive. The size threshold selects a cache policy; it proves nothing about the number of visible items.

* Admission uses minimum advance, maximum row extent, consuming scale, cursor error, and the lesser of display and authored height bounds. Include outward rounding at **both** ends. Intersect the actual draw selection with that same interval; never derive demand from what frame one happened to emit. Without a pitch or aperture bound, allow the full row count. Unsupported topologies retain the existing exhaustive pricing.
* Multiply reachable rows by the heaviest row's occurrence count and glyph count, bounded by document totals. A text shell can emit a fill, glyph run and two rules; a split row needs its fill and child call. Use the midpoint path depth for each selected ordinal, plus descendant order nodes. No off-screen draw halo. The flat builder funds the root fill, call and up to two chrome commands; glyphs go in the local compiler, not in every flat reader.
* `Pages::reserve` and `charge` use the same record and item bounds: up to one partial leaf per nonempty record plus the full leaves and forks. There are five live readers, one mutable version and a replacement; nodes also fund path copying. Price compiler scratch separately from immutable programs. Old scenes keep their own banks. At a live whole-order/window transition, provision a **fresh** workspace; on detached patching keep paying full price if the old workspace has exhaustive capacity. Display growth funds the delta **before** layout or publication. No global limit changes.

On the exact 20k wire the raw bound is **24 records, 96 commands, 120 glyphs, 146 ordinal nodes, four intervals in one program**, with local compiler space for four commands and 15 glyphs. This includes eight candidate draw rows; it does not reuse the seven-listener bound. Precomputed reader and replacement capacities, including 80% tree headroom:

| Physical bank | 256 reserved | 20k reserved | 20k first / full sweep peak |
|---|---:|---:|---:|
| Command leaves / forks | 609 / 301 | 609 / 301 | 18 / 54 leaves; 0 forks |
| Glyph-ID leaves / forks | 343 / 35 | 350 / 42 | 12 / 36 leaves; 0 forks |
| Point leaves / forks | 343 / 35 | 350 / 42 | 12 / 36 leaves; 0 forks |
| Drawing headers | 308 | 308 | 18 / 54 |
| Ordinal nodes | 1,416 | 2,104 | 31 / 114 |

Same 176 px steps, far end and return, initial scene pinned; each stop checked the expected attachment. 256 had the same peak command/glyph/header issuance, 82 peak ordinal nodes. Reservation grows with the longest label and order depth, not proportionally with off-screen rows. At the 20k first frame, idle command/ID/point **payload** was 321,504 / 21,632 / 86,528 bytes; the entire header and node arrays were 88,704 / 538,624 object bytes, excluding allocation overhead. Compare the [tagged first-frame ledger](clickable-rows-memory.md#v11-installed-profile-disposable-raised-limit-build) and [ownership-only sweep](measure-pool-pilot.md). Other banks, indices and full-order traversal scratch still exist. The subtree summary adds 16 bytes to the staged edit and mount (240 and 360 bytes respectively); at 108,002 edit slots that alone adds 1,728,032 bytes of staged capacity. These are not listener allocations.

## Public results vs installed diagnostics

* **Normal quotas:** 256 delivered (+12.06 MiB peak over renderer start); 20k refused (`live transaction exceeds storage limit`, +352.87 MiB). Refusal happens before constructing the new workspace. Do not compare this RSS to a successful frame.
* **Disposable workspace-limit increase only:** both 20k public runs delivered, at **662.20 / 658.96 MiB RSS** (+528.26 / +516.84 MiB over start), vs **2,436.04 / 2,467.80 MiB** at the tag. Keeping the caller's accepted state alive: 686.94 MiB both before and after GC; 20,000 routes and 50,018,408 sharing-aware term bytes. These RSS readings are process-wide; the reduction includes the preceding measure pilot.
* **Native times:** 21 fresh release processes per population, same wire, census excluded. Accept/install median and refresh/seal p50/p95: 256 **35.59 ms, 1.65/2.34 ms**; 20k **131.62 ms, 159.37/179.69 ms**. Saved tag medians: 54.15/2.03 ms and 815.64/178.26 ms respectively. These runs are not interleaved with the tag and not public time-to-frame percentiles.
* **Listener gate:** still fails after checking identity and coordinates. Installed Rust floor alone **23,340,768 bytes** vs a strict **20,971,520-byte combined** budget. Do not credit draw savings against this target.

Reproduce the exact wire and the normal public/control runs using the [pilot commands](measure-pool-pilot.md#reproduction-and-gates). `ROWS_WIRE=... cargo test price_clickable_rows_wire -- --ignored --nocapture` checks raw demand without a workspace. For installed 20k probes use the [disposable-copy instructions](clickable-rows-memory.md#v11-installed-profile-disposable-raised-limit-build), **change only the workspace ceiling**, retain the 10 GiB process limit and 120 s timeout. Run `profile_retained_measurements` with `ROWS_SWEEP=1`, `installed_listener_budget_lower_bound` (expected failure), and the public run with `ROWS_EXPECT=frame`; discard the copy. Regression tests exercise both ingresses, disjoint pins, long tail edits, fractional advances, reorder/return, raster comparison, a warmed exhaustive transition, display growth/refusal and the allocation interposer.

**Next:** itemize the base workspace (addressable keys versus live payloads, duplicate headroom, flat builders, layers and replacement overlap) against real physical capacity before changing its charge. Independently reduce and remeasure hit-only composition and topology backing.

Validation: `cargo test` 398 passed, three ignored; exact-wire pricing, Clippy (`-D warnings`), formatting and `git diff --check` passed. Two full Mix runs with seed 17: first matched the 39 baseline failures by name; second also timed out on a 100 ms `assert_receive` in `EmergeSkia.BoundedFillTest` (40 failures). Its eight tests passed on an isolated rerun. A second normal 20k run again refused (+340.59 MiB peak).

Follow-up: [physical base workspace allocation ledger](base-workspace-ledger.md).
