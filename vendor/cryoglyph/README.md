# cryoglyph 0.1.0, patched for Fuseau

This is the cryoglyph 0.1.0 crate from crates.io, licensed MIT, Apache 2.0
or Zlib (see the LICENSE files). iced_wgpu draws text with it. Fuseau uses
it through `[patch.crates-io]` in its Cargo.toml.

The only change is in Cargo.toml: lru is required at 0.18.2 or later within
0.18, where cryoglyph 0.1.0 asks for 0.16. lru before 0.18.2 is reported
unsound in RUSTSEC-2026-0253, and no release of cryoglyph asks for a later
one. The sources are as published. The examples and benches are left out,
with the dependencies only they need.

cryoglyph keeps its glyph cache in an `LruCache` (`src/text_atlas.rs`, and
`get_or_insert` in `src/text_render.rs`).

Remove this patch once a cryoglyph that iced_wgpu accepts requires a fixed
lru. Before updating or removing it, run `cargo audit` and Fuseau's tests,
which draw text through this crate on the GPU in the `-- --ignored` set.
