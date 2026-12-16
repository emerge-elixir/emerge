# Native tiled Vulkan PRIME delivery

Pause subtree policy work. First narrow the [linear corruption][linear],
then replace the assumption that all PRIME consumers require linear images.

1. Reproduce on the linear path, compare pitch, image contents, draw modes
   and driver options. Do not trade pixel correctness for a faster export.
2. The consumer supplies explicit AB24 DRM modifiers at startup. A PID or
   a FourCC alone is not evidence of tiled support. Unknown consumers keep
   linear. Prefer a shared nonzero single-plane modifier even if zero comes
   first. Use zero only if accepted. Never reinterpret tiled rows as linear.
3. Enumerate Vulkan exportable modifiers for the actual extent, usage and
   memory-plane count. Pin one layout for the session, verify every image,
   propagate its modifier, pitch and offset into both descriptor and stream
   format. Draw directly on tiled targets, with no composition reservation.
   Keep the verified composition path for linear Vulkan. Preserve leases,
   queue ownership, sync files and per-export accounting.
4. Advertise only import layouts proven by sampling a real exported crop on
   the receiving GPU. Retain exact recipe checks, including on cross-device
   and unsupported layouts. Staged CPU import remains linear only.
5. Test consumer negotiation, unsupported and linear-only cases, odd sizes,
   repeated changed-frame exports, pixel identity after fence handoff, held
   leases, memory and timing. Keep cache admission disabled.

[linear]: checkpoints/performance/vulkan-prime-composition.md
