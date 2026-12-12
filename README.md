# Fuseau

A mechanical world clock for Windows, macOS and Linux, written in Rust with iced. Each dial is drawn in code. The seconds hand ticks eight times a second, with a small recoil as the escapement settles.

![Ten Fuseau watches showing local times from Seattle to Sydney](docs/gallery.png)

## Inside the Grande Complication

The opening at six o’clock shows a flying tourbillon. In the enlarged view, follow the gold balance as it swings four times a second. The cage carrying it makes one revolution a minute.

![Two seconds of the Grande Complication movement, with a synchronized close-up of the balance and escapement](docs/tourbillon.png)

## Try it

Install a current stable Rust toolchain with Cargo. Windows builds use the MSVC toolchain and Windows SDK. On macOS install the Xcode Command Line Tools. On Ubuntu install `build-essential pkg-config libxkbcommon-dev libwayland-dev libx11-dev`.

From the repository root, run

```sh
cargo run --locked --release
```

The first build downloads dependencies. City search and timekeeping run offline. You can also unpack a portable build and launch the executable directly. Keep the accompanying notices with the app.

## Set up your clocks

- Press **Ctrl+K** or **⌘K** to search 34,274 cities. Try `Madras`, `Kathmandu` or `Europe/Paris`. Arrow keys and Enter select a result.
- The first watch follows the system time zone. Hover over it to choose a home city or switch back to **Use system**. Day labels always compare with the computer’s local date.
- Drag a watch to reorder it. Escape cancels a drag. After removing a watch, choose **Undo** to restore it.
- Hover over a watch to set its face or metal. **Face for all** and **Case for all** clear the corresponding individual choices.
- Choose one of six window themes and three sizes. The opacity slider appears when the renderer reports transparency support.

## The collection

![Émail, Guilloché and Grande Complication in the Ivory theme](docs/detail.png)

| Face | Details |
| --- | --- |
| Émail | Enamel dial, blued hands and date window |
| Guilloché | Engine-turned centre, Roman numerals and small seconds |
| Grande Complication | Perpetual calendar, moon phase and one-minute tourbillon |
| Nuit | Starry blue dial and leaf hands |
| Quantième | Oversized date and simulated power reserve |
| Bauhaus | Fine numerals and small seconds |
| Octogone | Eight-sided bezel and textured blue dial |
| Opaline | Applied markers and faceted gold hands |
| Aviateur | Luminous numerals and an eight-day reserve |
| Plongeur | Minute bezel and luminous markers |

## Settings and limitations

Preferences live in `settings.ron` in the platform configuration directory. If Fuseau cannot read the file, it leaves it intact and changes are temporary. Close the app, back up the file, then correct or rename it before restarting.

| Platform | Directory |
| --- | --- |
| Windows | `%APPDATA%\Fuseau\config` |
| macOS | `~/Library/Application Support/Fuseau` |
| Linux | `$XDG_CONFIG_HOME/fuseau` or `~/.config/fuseau` |

The moon phase and power reserves are simulations. Daytime runs from 06:00 to 18:00 local time. Changes to the system zone are checked about once a minute while running. Graphics support varies by driver and compositor. Try `ICED_BACKEND=tiny-skia` for software rendering. It uses a solid background.

## Development

Fuseau is an experimental personal project built with AI coding agents under human direction. The original implementation was generated with Claude. Maintenance is best effort. Reports are most useful with an OS version, renderer and steps to reproduce.

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
```

The tests render all ten faces with the software renderer. To deliberately replace the two screenshots, set `FUSEAU_UPDATE_SNAPSHOTS=1` for one run of `cargo test --locked watch_gallery`. Inspect both images and rerun without the variable. Use `FUSEAU_CONFIG_DIR` to isolate manual previews and `FUSEAU_START` to start at a chosen RFC 3339 instant.

To render the two-second animation from the same Rust drawing code, run `cargo test --locked render_tourbillon -- --ignored`. The animation contains 48 frames and is stored as an animated PNG.

## Roadmap

- Verify desktop behavior on macOS and Linux, including sleep, wake and display scaling.
- Refine the face picker with live previews and measure battery use during animation.
- Provide signed installers after platform verification.

See the [release guide](docs/release.md) for packages, signing and platform checks. The [design plan](PLAN.md) includes future work.

## Credits and license

Fuseau’s code is available under either [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE). City data is adapted from [GeoNames](https://www.geonames.org/) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Cormorant Garamond and Fuseau Dial are distributed under the [SIL OFL 1.1](assets/fonts/OFL.txt). See [third-party notices](THIRD_PARTY_NOTICES.md).
