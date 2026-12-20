# iced_tiny_skia 0.14.1, patched for Fuseau

This is the iced_tiny_skia 0.14.1 crate from crates.io, MIT licensed (see
LICENSE). Fuseau uses it through `[patch.crates-io]` in its Cargo.toml.

The one change, in `src/engine.rs` (`draw_primitive`), clips every fill and
stroke to the area being redrawn. The original skipped the clip when a
path's bounds lay inside that area, but anti-aliasing reaches about a pixel
past those bounds. The CPU renderer only redraws what changed, so each
frame left a one-pixel line where a watch's bezel ring touched the edge of
the redrawn area, showing over the settings panel.

Drop this copy and the `[patch.crates-io]` entry once an iced release fixes it.
