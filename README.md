# Fuseau

A mechanical world clock for Windows, macOS and Linux, written in Rust with iced. Each dial is drawn in code. The seconds hand ticks eight times a second, with a small recoil as the escapement settles.

Fuseau is a personal homage to *haute horlogerie*.

I **vibe-coded Fuseau with Claude** as a personal experiment in AI-generated software. I described how the watches should look and move, and Claude wrote the original code. I later used OpenAI Codex to review the code, fix bugs, and prepare the documentation.

**Project status** — I may update Fuseau occasionally, but I’m not developing it actively. Feel free to fork it and modify it on your own.

![Ten Fuseau watches showing local times from Seattle to Sydney](docs/gallery.png)

## Inside the Grande Complication

The opening at six o’clock shows a flying tourbillon. In the enlarged view, follow the gold balance as it swings four times a second. The cage carrying it makes one revolution a minute.

![Two seconds of the Grande Complication movement, with a synchronized close-up of the balance and escapement](docs/tourbillon.png)

## Try it

Download a build for Windows, macOS (Apple Silicon) or Linux from the [Releases page](https://github.com/dxcharles/fuseau/releases).

The builds are unsigned, so macOS may say that Fuseau is damaged or can’t be verified. If you trust the download, drag Fuseau to Applications, then run

```sh
xattr -dr com.apple.quarantine /Applications/Fuseau.app
```

If the disk image itself won’t open, run `xattr -d com.apple.quarantine` on the downloaded `.dmg` first.

To build from source instead, install a current stable Rust toolchain with Cargo. Windows builds use the MSVC toolchain and Windows SDK. On macOS install the Xcode Command Line Tools. On Ubuntu install `build-essential pkg-config libxkbcommon-dev libwayland-dev libx11-dev`.

From the repository root, run

```sh
cargo run --locked --release
```

The first build downloads dependencies. City search and timekeeping run offline. You can also unpack a portable build and launch the executable directly. Keep the accompanying notices with the app.

## Set up your clocks

- Press **Ctrl+K** or **⌘K** to search 34,274 cities. Try `Madras`, `Kathmandu` or `Europe/Paris`. Arrow keys and Enter select a result.
- The first watch follows the system time zone. Hover over it to choose a home city or switch back to **Use system**. Day labels always compare with the computer’s local date.
- Click a watch’s city name to give it another city and time zone. The watch keeps its place and its look.
- Drag a watch to reorder it. Escape cancels a drag. After removing a watch, choose **Undo** to restore it.
- Rest the pointer on a watch to set its face, case metal, dial colour, and the finish of its hands and lettering. Dials come in white, silver, champagne, salmon or black; the lettering turns pale or dark to suit. Hands can be blued steel, black, gold or rose gold. The controls appear after a moment and put themselves away when left idle. Guilloché also offers a date window.
- Click the gear, or press **Ctrl+,** or **⌘,**, for the settings. **Face** and **Case** there apply to every watch and clear the corresponding individual choices. Choose one of three sizes and six window themes. The opacity slider appears when the renderer reports transparency support.
- Turn on **Full menu bar** in the settings to have the same controls along the top of the window.
- Turn on **Auto-hide menu** in the settings to leave only the watches. Move the pointer to the top edge of the window to bring the menu back.

## The collection

![Émail, Guilloché and Grande Complication in the Ivory theme](docs/detail.png)

| Face | Details |
| --- | --- |
| Émail | Enamel dial, blued hands and date window |
| Guilloché | Engine-turned centre, Roman numerals, small seconds and an optional date |
| Grande Complication | Perpetual calendar, moon phase and one-minute tourbillon |
| Nuit | Starry blue dial and leaf hands |
| Quantième | Oversized date and simulated power reserve |
| Bauhaus | Fine numerals and small seconds |
| Octogone | Eight-sided bezel and textured blue dial |
| Opaline | Applied markers and faceted gold hands |
| Aviateur | Luminous numerals, date and an eight-day reserve |
| Plongeur | Minute bezel and luminous markers |

Each watch can also take another dial colour and other hands.

![Opaline with a salmon dial, Guilloché in black with rose-gold hands and a date, and Bauhaus in champagne](docs/dials.png)

## Settings and limitations

Preferences live in `settings.ron` in the platform configuration directory. If Fuseau cannot read the file, it leaves it intact and changes are temporary. Close the app, back up the file, then correct or rename it before restarting.

| Platform | Directory |
| --- | --- |
| Windows | `%APPDATA%\Fuseau\config` |
| macOS | `~/Library/Application Support/Fuseau` |
| Linux | `$XDG_CONFIG_HOME/fuseau` or `~/.config/fuseau` |

The moon phase and power reserves are simulations. The reserves are wound by hand at 08:00, the Aviateur only once its eight days have run out. Date discs creep through the late evening and snap over at midnight; the Quantième’s outsize date jumps in an instant. Its tens window is empty before the 10th, and after a month shorter than 31 days it steps through the missing days in the first seconds after midnight. Daytime runs from 06:00 to 18:00 local time. Changes to the system zone are checked about once a minute while running. Graphics support varies by driver and compositor. Try `ICED_BACKEND=tiny-skia` for software rendering. It uses a solid background.

## Running the tests and rendering the gallery

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
```

The tests render all ten faces with the software renderer. To deliberately replace the three screenshots, set `FUSEAU_UPDATE_SNAPSHOTS=1` for one run of `cargo test --locked watch_gallery`. Inspect the images and rerun without the variable. Use `FUSEAU_CONFIG_DIR` to isolate manual previews and `FUSEAU_START` to start at a chosen RFC 3339 instant.

To render the two-second animation from the same Rust drawing code, run `cargo test --locked render_tourbillon -- --ignored`. The animation contains 48 frames and is stored as an animated PNG.

See the [release guide](docs/release.md) for instructions on packaging and testing your own build.

## Credits and license

Fuseau’s code is available under either [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE). City data is adapted from [GeoNames](https://www.geonames.org/) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Cormorant Garamond and Fuseau Dial are distributed under the [SIL OFL 1.1](assets/fonts/OFL.txt). See [third-party notices](THIRD_PARTY_NOTICES.md).
