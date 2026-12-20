# Fuseau

A mechanical world clock for Windows, macOS and Linux, written in Rust with iced. Each dial is drawn in code. The seconds hand ticks eight times a second, with a small recoil as the escapement settles.

Fuseau is a personal homage to *haute horlogerie*.

I **vibe-coded Fuseau with Claude** as a personal experiment in AI-generated software. I described how the watches should look and move, and Claude wrote the original code. I later used OpenAI Codex to review the code, fix bugs, build the case color picker and update the documentation.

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

Each release from v0.1.39 on carries a build attestation. To check that a download was built from this repository by its release workflow, install the [GitHub CLI](https://cli.github.com) and run

```sh
gh attestation verify <downloaded file> --repo dxcharles/fuseau
```

To build from source instead, install a current stable Rust toolchain with Cargo. Windows builds use the MSVC toolchain and Windows SDK. On macOS install the Xcode Command Line Tools. On Ubuntu install `build-essential pkg-config libxkbcommon-dev libwayland-dev libx11-dev`.

From the repository root, run

```sh
cargo run --locked --release
```

The first build downloads dependencies. City search and timekeeping run offline. You can also unpack a portable build and launch the executable directly. Keep the accompanying notices with the app.

## Set up your clocks

- Press **Ctrl+K** or **⌘K** to search 34,274 cities. Try `Madras`, `Kathmandu` or `Europe/Paris`. Arrow keys and Enter select a result.
- A new installation starts with eight different watches. Existing collections keep their cities, order and individual finishes.
- The first watch follows the system time zone. Click its city to choose a home city. Open its editor and choose **Use system** to go back. Day labels compare with the computer’s local date.
- Click any city name to replace that city while keeping its watch. Search scrolls to the keyboard selection. Newly added watches are brought into view and briefly outlined.
- Drag a watch onto another to reorder it. Escape cancels the drag. The editor also offers **Remove watch**. Rest the pointer on a watch for a moment to show **Edit** and, on every watch but the first, **×** to remove it. After removal, choose **Undo** to restore the watch.

### Customize one watch

- Click a dial or its **Edit** button to open a live preview. Use **Ctrl+E** or **⌘E** to edit the watch under the pointer or the first watch. The Left and Right arrows switch watches. Press **Enter** or **Escape**, or click **Done** at the bottom of the controls, to return to the grid. Preset changes save as you go.
- Choose the face, case, hands, lettering and dial beside the preview. On narrow windows the controls scroll below the watch. Guilloché offers an optional date window. On a dark dial, **Improve contrast** can lighten hard-to-read hands or lettering.
- Under **Case**, choose **Midnight Blue** or click the multicolor **+** for a custom finish. Pick a hue on the strip, then drag right for more saturation or up for more brightness. You can also enter a six-digit sRGB hex value such as `#192E52`. **Apply** saves the preview. **Cancel** or Escape discards it. **Hands**, **Lettering** and **Dial** each end in the same **+**, for any color on that watch. Custom lettering is printed exactly as chosen.
- For quick edits, open the gear and turn on **Window → Watch hover menu**. This option is off by default. Rest the pointer on a watch to change its face and finishes, or click **Edit** for the full editor.

![Midnight Blue on the Émail watch in the custom case color picker](docs/case-picker.png)

### Customize all watches and the window

- Click the gear or press **Ctrl+,** or **⌘,** for shared settings. **Face**, **Case**, **Case roughness** and **Dial softness** each replace the corresponding choice on every watch. **Mixed** indicates differing values. **Undo** restores the previous choices for that setting. **Reset shared settings** leaves your collection and individual customizations intact.
- In the shared **Case** picker, the first watch previews the color. **Apply to all** replaces every watch's case, including individual overrides. **Undo** restores the previous cases.
- Increase **Case roughness** to go from polished to matte. **Dial softness** simulates light scattering beneath the surface. With GPU rendering, turn on **Ray-traced lighting** and use **Environment** to select the studio or one of five photographed rooms reflected in the metal.
- Choose from three sizes and six themes. Opacity is available on supported renderers. **Full menu bar** puts the shared controls along the top of windows at least 1320 pixels wide, with the roughness, softness and opacity sliders on a second line until there is room for one. You can always find them under the gear.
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

All ten faces support custom cases, hands and lettering. Nine offer alternate dial colors, including any custom one. Nuit keeps its starry dial.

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

The tests render all ten faces with the software renderer. On a machine with a GPU, run `cargo test --locked traced -- --ignored` to check ray-traced rendering, the case preview and narrow windows.

To regenerate screenshots, set `FUSEAU_UPDATE_SNAPSHOTS=1` only for the command you need. Inspect the images and rerun the tests with the variable unset.

| Command | Files replaced in `docs/` |
| --- | --- |
| `cargo test --locked watch_gallery` | `gallery.png`, `detail.png`, `dials.png` |
| `cargo test --locked midnight_case_preview` | `case-picker.png` |

Use `FUSEAU_CONFIG_DIR` to isolate manual previews and `FUSEAU_START` to start at a chosen RFC 3339 instant.

To render the two-second animation from the same Rust drawing code, run `cargo test --locked render_tourbillon -- --ignored`. The animation contains 48 frames and is stored as an animated PNG.

See the [release guide](docs/release.md) for instructions on packaging and testing your own build.

## Credits and license

Fuseau’s code is available under either [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE). City data is adapted from [GeoNames](https://www.geonames.org/) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Cormorant Garamond and Fuseau Dial are distributed under the [SIL OFL 1.1](assets/fonts/OFL.txt). See [third-party notices](THIRD_PARTY_NOTICES.md).
