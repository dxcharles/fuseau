# Fuseau

A mechanical world clock for Windows, macOS and Linux, written in Rust with iced. Each dial is drawn in code. The seconds hand ticks eight times a second, with a small recoil as the escapement settles.

Fuseau is a personal homage to *haute horlogerie*.

I **vibe-coded Fuseau with Claude and OpenAI Codex** as a personal experiment in AI-generated software. I described how the watches should look and move. Claude wrote the original code. OpenAI Codex contributed to the controls, rendering, complications, tests and documentation. See [Contributors](CONTRIBUTORS.md).

**Project status** — I may update Fuseau occasionally, but I’m not developing it actively. Feel free to fork it and modify it on your own. Pull requests are welcome, but a reply may take a while: see [Contributing](CONTRIBUTING.md).

![Ten Fuseau watches showing local times from Seattle to Sydney](docs/gallery.png)

## Astronomique

Click a watch and choose **Astronomique** under **Watch face**. The hands tell local time on the inner twelve-hour dial. On the outer scale, the gold sun moves clockwise from midnight at the bottom, through noon at the top, and back. The champagne arc spans daylight, and blue marks the night. The two small gold pointers mark sunrise and sunset where the colors meet. Read their tips against the 24-hour scale. Each small division represents 15 minutes.

![Astronomique at the same instant in Seattle, Chennai and Sydney, showing three different daylight arcs](docs/astronomique.png)

The silver moon at twelve shows the current phase, mirrored in the southern hemisphere. A small gold bead marks progress through the lunar cycle.

The subdial at six shows the **equation of time**, the difference between apparent and mean solar time. Each tick is one minute. Gold means the Sun is ahead and blue means it is behind. The scale runs from −15 to +17 minutes. A reading of +5 means a sundial would show 12:05 at local mean solar noon. All cities share this reading at a given instant. On small watches the subdial keeps just the end numerals, zero and the minute marks.

Open the editor to read local sunrise and sunset to the minute, daylight duration, moon illumination and the signed solar offset. A dash means an event does not occur that day. For midnight sun and polar night the whole ring takes the corresponding color.

Fuseau computes the solar offset offline from the [US Naval Observatory solar coordinates](https://aa.usno.navy.mil/faq/sun_approx). Sunrise and sunset also use the selected city's coordinates, date, time zone and a [standard horizon](https://gml.noaa.gov/grad/solcalc/calcdetails.html). Local terrain and weather can shift observed times.

**Without city coordinates, the daylight arc and sunrise and sunset pointers are hidden.** This happens when you select a time zone such as UTC on its own. An ivory diamond replaces the moving sun, and the equation of time still works. Use **Change city** to select a city with known coordinates and restore the daylight display.

## Inside the Grande Complication

The silver dial pairs a circular-brushed hour ring with a *grain d'orge* centre. The engraved pattern comes from two sets of crossing waves. Above it, a gold moon turns against a midnight-blue sky.

![Grande Complication rendered in Studio light with silver and burgundy on the left and Midnight Blue and gold on the right](docs/grande.png)

At local midnight the two calendar hands advance and settle. On Monday the weekday hand sweeps back to the start of its scale. On the first of each month the date hand returns from the last day of the previous month, including February 29 in leap years. The month and leap-year windows turn when their readings change.

The opening at six o’clock shows a flying tourbillon. In the enlarged view, follow the gold balance as it swings four times a second. The cage carrying it makes one revolution a minute.

![Two seconds of the Grande Complication movement, with a synchronized close-up of the balance and escapement](docs/tourbillon.png)

## Try it

Download a build for Windows, macOS (Apple Silicon) or Linux from the [Releases page](https://github.com/dxcharles/fuseau/releases).

From v0.1.48 on, `fuseau.exe` in the Windows build is code-signed. From v0.1.49 on, the macOS disk image is signed and notarized by Apple: open it and drag Fuseau to Applications. Earlier macOS builds are unsigned, so macOS may say that Fuseau is damaged or can’t be verified. If you trust such a download, drag Fuseau to Applications, then run

```sh
xattr -dr com.apple.quarantine /Applications/Fuseau.app
```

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
- The watch marked **Local** follows the system time zone. It starts first in the grid. Click its city to choose a home city. Open its editor and choose **Use system** to go back. Day labels compare with the computer’s local date.
- Click any city name to replace that city while keeping its watch. Search scrolls to the keyboard selection. Newly added watches are brought into view and briefly outlined.
- Drag a watch onto another to reorder it, the Local watch included. It lifts as soon as the pointer moves and follows it, while every place in the grid is outlined and the one it will land in is dimmed. Hold it near the top or bottom of the grid to scroll. Escape cancels the drag. The editor also offers **Remove watch**. Rest the pointer on a watch for a moment to show **Edit** and, on every watch but the Local one, **×** to remove it. After removal, choose **Undo** to restore the watch.

### Customize one watch

- Click a dial or its **Edit** button to open a live preview. Use **Ctrl+E** or **⌘E** to edit the watch under the pointer or the first watch. The Left and Right arrows switch watches. Press **Enter** or **Escape**, or click **Done** at the bottom of the controls, to return to the grid. Preset changes save as you go.
- Choose the face, case, hands, lettering and dial beside the preview. On narrow windows the controls scroll below the watch. Guilloché offers an optional date window. Faces that show the date on a single disc offer **Roulette date**, a white disc with the even days in red. On a dark dial, **Improve contrast** can lighten hard-to-read hands or lettering.
- Under **Case**, choose **Midnight Blue** or click the multicolor **+** for a custom finish. Pick a hue on the strip, then drag right for more saturation or up for more brightness. You can also enter a six-digit sRGB hex value such as `#192E52`. **Apply** saves the preview. **Cancel** or Escape discards it. **Hands**, **Lettering** and **Dial** each end in the same **+**, for any color on that watch. Custom lettering is printed exactly as chosen.
- Below the pickers, **Case roughness**, **Dial softness** and **Hand thickness** set that watch's own levels. Raise **Hand thickness** where a thin seconds hand is hard to see, as on Astronomique at the small size.
- For quick edits, open the gear and turn on **Window → Watch hover menu**. This option is off by default. Rest the pointer on a watch to change its face, finishes and hand thickness, or click **Edit** for the full editor.

![Midnight Blue on the Émail watch in the custom case color picker](docs/case-picker.png)

### Customize all watches and the window

- Click the gear or press **Ctrl+,** or **⌘,** for shared settings. **Face**, **Case**, **Case roughness**, **Dial softness** and **Hand thickness** each replace the corresponding choice on every watch. **Mixed** indicates differing values. **Undo** restores the previous choices for that setting. **Reset shared settings** leaves your collection and individual customizations intact.
- In the shared **Case** picker, the first watch previews the color. **Apply to all** replaces every watch's case, including individual overrides. **Undo** restores the previous cases.
- Under **Window**, turn on **Winding crowns** to show a crown at three o’clock on all eleven watches. This is off by default. Round cases scale down to fit the crown inside each tile. Octogone’s hexagonal crown fits against the flat side of the case without changing the dial size.
- Increase **Case roughness** to go from polished to matte. **Dial softness** simulates light scattering beneath the surface. **Hand thickness** makes the hands bolder, the fine seconds hands most of all. It runs from 0%, the hands as designed, to 200%. All eleven watches have a simulated sapphire crystal with a subtle blue-violet edge. With GPU rendering, turn on **Ray-traced lighting** and use **Environment** to choose the studio or one of five photographed rooms. The room appears in the case and crystal and lights the engraved Grande dial, its cage and the open-tipped hands on Grande, Émail and Guilloché. Software rendering uses fixed studio lighting.
- Under **Environment**, drag **Soften lighting** to broaden reflections and soften shadows across the collection. The default is **50%**. At 0% each room keeps its own lighting, including Cyclorama’s diffused strip light. The slider updates live and saves one value for all rooms when you release it. Each watch keeps its own finish. [Compare Émail in Cyclorama at 0%, 50% and 100%](docs/soften-lighting.png).
- Choose from three sizes and six themes. On supported renderers, **Opacity** adjusts the watch grid background. The title and every visible menu row stay at 100% opacity in the selected theme. **Full menu bar** adds the shared controls when they fit. In an integrated window they occupy their own row. In the system layout they appear from 1320 logical pixels wide, with sliders on a second line until there is room for one. All controls remain available under the gear.
- Drag **Frame rate cap** to 30, 60 or 120 fps. The default is **60**. A lower cap uses less CPU and battery. A higher one shows the tourbillon and each beat's recoil more smoothly, up to the display's refresh rate.
- Fuseau reopens its window where you left it: the same place and size on the same monitor, maximized if it was. If that monitor has since been unplugged or is now smaller, the window opens whole on the nearest one instead. On Wayland the compositor places every window, so only the size and the maximized state are kept.
- At the foot of the settings, **GitHub** opens Fuseau’s releases page. Once a day Fuseau asks GitHub which release is the latest, and the settings offer **Download** when it is newer than yours. The request says nothing about you or your watches, and it is the only one Fuseau makes. It uses the system’s `curl`, and without one no release is announced. Turn off **Check for updates** to stop asking. **Check now** asks at once, with the daily check on or off, and says whether Fuseau is up to date.
- Turn on **Auto-hide menu** to hide the app controls. Move the pointer to the top edge to bring them back. In the integrated layout, the Fuseau name and window buttons stay visible. Drag the name to move the window.

### Window title bar

Open **Settings → Window → Title bar** and restart Fuseau after changing the selection. **Automatic** combines the Fuseau name, Add city and Settings into [one header on supported Windows desktops](docs/windows-title-bar.png). Drag the name or the empty space to move the window. At narrow widths, **+** opens city search. Tab or F6 moves focus between the two app actions. Enter or Space activates the focused action. Escape clears focus.

- **Windows** uses the integrated layout with a transparent GPU surface and available native caption controls. Opacity can remain at 100%. DirectX 12, software rendering and high contrast keep the system frame.
- **macOS** keeps a separate, theme-colored title strip by default. Select **Integrated** to try placing the toolbar alongside the native traffic lights. Full screen, increased contrast and unavailable button measurements retain the separate strip.
- **Linux** retains the desktop frame on both X11 and Wayland.

Choose **System** to restore the separate title area. If you cannot reach Settings, launch once with `FUSEAU_SYSTEM_TITLEBAR=1` to force the system layout without overwriting your preference.

## The collection

![Émail, Guilloché and Grande Complication in the Ivory theme](docs/detail.png)

| Face | Dial | Case |
| --- | --- | --- |
| Émail | Enamel, blued hands and a date window | Two rounded polished steps |
| Guilloché | Engine-turned centre, Roman numerals, small seconds and optional date | Slim polished bezel and a fine coin edge |
| Grande Complication | Retrograde perpetual calendar, moon and one-minute tourbillon | Double-stepped bezel and a satin shoulder |
| Astronomique | Daylight ring, sunrise and sunset pointers, moon and equation of time | Concave bezel and polished rims |
| Nuit | Starry blue dial and leaf hands | Slim white-gold rim with a concave inner face |
| Quantième | Oversized date and simulated power reserve | Brushed middle case with sharply polished bevels |
| Bauhaus | Fine numerals and small seconds | Narrow flat steel rim |
| Octogone | Textured blue dial | Brushed octagonal bezel, polished chamfers and optional hexagonal crown |
| Opaline | Applied markers and faceted gold hands | Gently convex polished bezel |
| Aviateur | Luminous numerals, date and an eight-day reserve | Satin steel, smooth polished bevel and optional fluted conical crown |
| Plongeur | Minute bezel and luminous markers | Dark ceramic insert, 40 shallow scallops and optional guarded crown |

![Optional winding crowns on Émail, Aviateur, Plongeur and Octogone](docs/crowns.png)

![Plongeur in steel and Guilloché in platinum under Cyclorama lighting](docs/cyclorama.png)

On Plongeur, the outer grip sits beyond a thin polished rim. The 60-minute scale is engraved on the ceramic insert. Guilloché carries its finer coin edge on the side of the case, leaving a smooth frame around the dial.

All eleven faces support custom cases, hands and lettering. Ten offer alternate dial colors, including any custom one. Nuit keeps its starry dial.

Date discs follow the watch. Émail, Guilloché and Quantième keep a light disc whatever the dial, as do the month and leap-year windows of the Grande Complication. The disc is a paler shade of a light dial. Against a dark dial it is ivory beside gold and silvered beside steel. Its figures are black, or a deep shade of the chosen lettering. Octogone, Plongeur and Aviateur have a disc in the color of the dial, printed like the rest of it. **Roulette date** is available on Émail, Guilloché, Octogone, Plongeur and Aviateur.

![Opaline with a salmon dial, Guilloché in black with rose-gold hands and a date, and Bauhaus in champagne](docs/dials.png)

## Settings and limitations

Preferences live in `settings.ron` in the platform configuration directory. If Fuseau cannot read the file, it leaves it intact and changes are temporary. Close the app, back up the file, then correct or rename it before restarting.

| Platform | Directory |
| --- | --- |
| Windows | `%APPDATA%\Fuseau\config` |
| macOS | `~/Library/Application Support/Fuseau` |
| Linux | `$XDG_CONFIG_HOME/fuseau` or `~/.config/fuseau` |

The moon phase and power reserves are simulations. The reserves are wound by hand at 08:00, the Aviateur only once its eight days have run out. Date discs creep through the late evening and snap over at midnight; the Quantième’s outsize date jumps in an instant. Its tens window is empty before the 10th, and after a month shorter than 31 days it steps through the missing days in the first seconds after midnight. The simple day/night indicators use 06:00 to 18:00 local time. Astronomique uses the calculated daylight period. Changes to the system zone are checked about once a minute while running. Graphics support varies by driver and compositor. Try `ICED_BACKEND=tiny-skia` for software rendering. It uses a solid background.

### GPU rendering

On a discrete GPU, Fuseau draws dials and hands at twice the window's resolution and averages the result. Edges are smoother, and fine rings and seconds hands stay unbroken at small sizes. The ray-traced cases already take eight rays per pixel. Displays scaled to 175% or more keep the standard 4× multisampling, as do integrated GPUs and windows larger than about four million pixels. A 2560 × 1440 window fits.

Supersampling uses about 85 MB more graphics memory for a 1400 × 900 window. Run `FUSEAU_SUPERSAMPLE=2 fuseau` to try it on an integrated GPU, or `FUSEAU_SUPERSAMPLE=1 fuseau` to turn it off.

### CPU rendering

The software renderer reuses painted dials and draws the moving parts in parallel. It automatically uses up to eight CPU threads, including the main thread, subject to available parallelism. The watches still beat eight times per second. To limit CPU use on a shared Linux desktop, for example, run `ICED_BACKEND=tiny-skia FUSEAU_CPU_THREADS=4 fuseau`. Set the limit to `1` to compare single-threaded rendering. This setting has no effect on GPU rendering.

## Running the tests and rendering the gallery

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
```

The tests render all eleven faces with the software renderer. On a machine with a GPU, run `cargo test --locked traced -- --ignored` to check ray-traced rendering, the case preview and narrow windows. On a discrete GPU, `cargo test --locked supersamples -- --ignored` checks the smoother edges.

For frame timings, run `cargo test --release --locked cpu_grid_frame_times -- --ignored --nocapture`. Use `gpu_grid_frame_times` to measure standard GPU rendering and ray-traced Cyclorama. Both tests report the median and 95th percentile over 40 frames of a ten-watch grid at 1× and 2× display scale. They exclude startup, window presentation and remote desktop latency.

To regenerate screenshots, set `FUSEAU_UPDATE_SNAPSHOTS=1` only for the command you need. Inspect the images and rerun the tests with the variable unset.

| Command | Files replaced in `docs/` |
| --- | --- |
| `cargo test --locked watch_gallery` | `gallery.png`, `detail.png`, `dials.png` |
| `cargo test --locked midnight_case_preview` | `case-picker.png` |
| `cargo test --locked traced_grande_finishes -- --ignored` (GPU) | `grande.png` |
| `cargo test --locked traced_astronomique -- --ignored` (GPU) | `astronomique.png` |
| `cargo test --locked traced_cyclorama_bezels -- --ignored` (GPU) | `cyclorama.png` |
| `cargo test --locked traced_lighting_softens_reflections -- --ignored` (GPU) | `soften-lighting.png` |
| `cargo test --locked traced_winding_crowns -- --ignored` (GPU) | `crowns.png` |

Use `FUSEAU_CONFIG_DIR` to isolate manual previews and `FUSEAU_START` to start at a chosen RFC 3339 instant.

To render the two-second animation from the same Rust drawing code, run `cargo test --locked render_tourbillon -- --ignored`. The animation contains 48 frames and is stored as an animated PNG.

See the [release guide](docs/release.md) for instructions on packaging and testing your own build.

## Credits and license

Fuseau’s code is available under either [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE). City data is adapted from [GeoNames](https://www.geonames.org/) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Cormorant Garamond and Fuseau Dial are distributed under the [SIL OFL 1.1](assets/fonts/OFL.txt). See [third-party notices](THIRD_PARTY_NOTICES.md).
