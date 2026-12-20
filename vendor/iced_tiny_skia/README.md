# iced_tiny_skia 0.14.1, patched for Fuseau

This is the iced_tiny_skia 0.14.1 crate from crates.io, MIT licensed (see
LICENSE). Fuseau uses it through `[patch.crates-io]` in its Cargo.toml.

Fuseau draws a cached dial, date apertures and moving hands on separate
canvases. Replaying all the paths in each overlapping damage rectangle
can take longer than the 125 ms between beats.

- `layer.rs` shares primitive arrays with the previous frame and marks a live
  canvas dirty once, including the full width of its strokes.
- `tiles.rs` rasterizes visible canvases into premultiplied RGBA tiles.
  Reuse requires the same primitive allocation, physical bounds and transform.
  The renderer retains only the current slots, with a pixel budget of three
  times the viewport area. Excess groups use the original direct path.
- The calling thread and up to seven persistent workers paint independent
  tiles. `FUSEAU_CPU_THREADS` caps their combined count. Only the calling
  thread composites tiles into the window, in layer order. Text, images and
  controls stay on that thread.
- `engine.rs` limits solid background fills to the damaged area and shares
  clip masks between labels. Keep the damage clip even for paths just inside
  its edge. Antialiasing can otherwise leak a pixel of bezel over a panel.

Before updating or removing this patch, compare the release-mode
`cpu_grid_frame_times` benchmark and run `incremental_grid_matches_clean_frame`
from the Fuseau project. The latter exercises moving hands, panel overlap,
fractional scaling and dial invalidation.
