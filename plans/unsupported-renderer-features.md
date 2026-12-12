# Per-viewport policy for unsupported renderer features

## Implemented boundary

`renderer.unsupported_features` is startup-only. Strict sessions (`:reject`,
the default) submit the authored tree without a projection walk. For retained
Wayland, DRM and binary headless, `:warn_and_skip` uses
[`EmergeSkia.FeatureProjection`](../lib/emerge_skia/feature_projection.ex)
before reconciliation on initial, sparse and routed submissions. It omits
whole unsupported animation policies, not arbitrary fields or controls. A
skipped change retains the authored target. The regular policy is considered
before its change partner and any entrance. The session deduplicates warnings
across callers. Valid but unavailable font registration can warn separately.

Both policies retain video, registered fonts, spacing, mouse listeners,
virtual keys and interaction styles. Invalid declarations, corrupt fonts,
encoding errors, quota failures and native rejections are not silently skipped
or retried. Raw EMRG is strict. No mismatched-library projection is supported.

## Historical verification


- `test/emerge_skia/unsupported_features_test.exs`: six headless tests cover isolated policies and concurrent warning claims, routed button callbacks before/after a patch, keyed identity, hidden ordinary/Nearby descendants, a blank root on first upload and replacement, and retention of pixels, route and revision after refusal. Negative controls include unknown/malformed attributes, invalid UTF-8, duplicate keys spanning skipped and visible occurrences, an out-of-range length, a multiline workspace exceeding the storage limit, missing/corrupt fonts and raw live/detached EMRG. Config tests reject an unknown mode, live policy change and opting in on PRIME.
- Sibling demo probe used this checkout's rebuilt NIF and Elixir code, the original `../emerge_demo` modules/assets and its three Solve apps, **without editing its sources**. `EmergeDemo.start_link(config: cfg)` with its real asset settings, binary headless 800×600, raster and `:warn_and_skip` presented the opening Todo frame (23 commands, 128 glyphs, 7 hits). Tab to the editor and commit `"compat"`: the actual `Todo.Create` controller's `title` changed from `""` to `"compat"`. Strict startup with the font still failed; at that historical checkpoint strict upload of the same declaration without that startup blocker rejected attribute 46 (supported since step 10). This is not qualification of every demo screen or of a physical Wayland seat. To try that demo on desktop, first select `{:emerge, path: "../emerge", override: true}` in its dependencies; opt its viewport's renderer into `:warn_and_skip` and rebuild the selected native dependency.
- `cargo test`: 440 passed, 4 ignored. `mix test --seed 17`: 990/1025 passed, 21 excluded; the 35 failing names match the pre-policy baseline. Strict-mode 256- and 20,000-row delivery controls both presented a frame. Library Clippy, changed-file strict Credo and format checks passed.
