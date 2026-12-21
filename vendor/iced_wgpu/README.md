# iced_wgpu 0.14.0, patched for Fuseau

This is the iced_wgpu 0.14.0 crate from crates.io, MIT licensed (see
LICENSE). Fuseau uses it through `[patch.crates-io]` in its Cargo.toml.

iced draws canvas shapes as meshes with 4× multisampling and offers no other
choice. An edge then takes one of five levels in each pixel it crosses, and a
stroke thinner than a pixel breaks into beads. At desktop size on a 96 dpi
display that shows on hands, chapter rings and scales.

- `triangle/msaa.rs` draws meshes into multisampled targets of twice the
  window's resolution on each axis: sixteen samples to a pixel. It does so on
  a discrete GPU, at a display scale below 1.75, for a window of up to four
  million pixels (2560 × 1440 fits) whose targets the device can hold.
  The scale is the window's, times Fuseau's own interface size on Linux.
  Otherwise meshes are multisampled as before. `FUSEAU_SUPERSAMPLE=1` turns
  supersampling off. `2` or `3` asks for that factor on any GPU, display and
  window, as far as the device's largest texture allows.
- `shader/blit.wgsl` averages the block of texels under each pixel of the
  window instead of sampling one, and only within the layer's bounds. The
  average is taken of the colours as stored, like the multisample resolve.
- The targets are sized in steps of 64 window pixels and replaced by
  smaller ones once a window has shrunk to half their area: every pass clears
  and resolves all of them. The multisampled one is discarded after the
  resolve. Supersampled, they take 80 bytes per window pixel instead of 20,
  about 110 MB for a 1400 × 900 window.
- `triangle.rs` scales each mesh's scissor rectangle to the targets.
  `engine.rs` tells the mesh pipeline what kind of device it runs on.

Text and shader primitives do not pass through these targets. Fuseau's
ray-traced cases take eight rays a pixel in their own shader.

The targets are shared by every window of a renderer. Fuseau has one.

Before updating or removing this patch, run `cargo test -p iced_wgpu` for the
choice of factor and target size. From the Fuseau project, on a discrete GPU,
run `cargo test --locked supersamples -- --ignored`, the `traced` and
`shared_layers` tests the same way, and the release-mode
`gpu_grid_frame_times` benchmark with and without `FUSEAU_SUPERSAMPLE=1`.
