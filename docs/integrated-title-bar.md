# An integrated title bar for Fuseau

**Design and implementation plan · Based on 0.1.43 (`3b36d85`)**

The first implementation enables integration automatically on Windows when the graphics surface supports per-pixel transparency and native controls are available. [See a Windows capture](windows-title-bar.png). The native button area stays clear of app painting because an opaque swap chain can obscure the controls. macOS offers an explicit **Integrated** trial until desktop validation. Linux keeps desktop decorations. The [release checks](release.md#native-smoke-test) cover the remaining desktop scenarios.

[Open the layout preview](title-bar-preview.html) in a browser from this checkout. Compare the current and proposed headers, switch desktops, and try the minimum width. The preview uses the bundled typeface and [gallery](gallery.png). Window buttons and watch faces are illustrative.

## Recommended design

Give the watches more space by combining the window title and Fuseau’s main actions in a single header **56 logical pixels high**. Keep the italic name at the leading edge, a generous central area for moving the window, then **+ Add city** and the gear. Reserve the native window controls at their customary edge. The watch grid, its spacing, and the size chosen by the user stay the same.

Use the solid theme background for the title and every visible menu row. The opacity slider affects the grid below the header. Keep the native outline, corners, button feedback and inactive state. Use the existing Cormorant Garamond Medium Italic (`LABEL_ITALIC`) at 32, scaling it down in narrow windows. Keep the window title “Fuseau” for task switching, accessibility and window lists.

**Start with Windows and macOS.** Prototype Windows first because resize reliability and Snap are the biggest risks. On macOS, build on the transparent title bar already in 0.1.43. Keep Linux on its desktop frame until an integrated path passes the same usability tests. Each platform can ship independently.

### What changes on screen

| Situation | Today | Proposed behavior |
| --- | --- | --- |
| Windows, normal menu | System caption above the 78 px app row | Native buttons at upper right. Gear finishes 12–16 px before their reserved area. One continuous 56 px row. |
| macOS, normal menu | 28 px reserved above the 78 px row | Native traffic lights on the left, then 16 px of space before the name. Align the app controls to one baseline. |
| Linux, initial release | Desktop decorations and the app row | Keep this arrangement, including desktop button placement and window menu. |
| Full menu bar | Width-dependent one- or two-line layout | In integrated mode put shared controls in a dedicated 40 px row below the main one when they fit. The main row always has room to drag. |
| Auto-hide menu | The app row floats over the watches | Keep the name and native buttons on a slim, solid strip. Reveal app actions in place. Any extra row floats over the grid. |

At the same outer height, the normal macOS layout recovers about **50 logical pixels** (28 + 78 − 56). On Windows it saves approximately **22 plus the reclaimed caption height**, subject to the actual frame. The two-row full menu uses about 96 px even on very wide windows. This costs 18 px versus the widest existing app row in exchange for a predictable place to drag. Measure the real bounds before treating these targets as final.

## Layout contract

All sizes below are logical units. Use real button bounds, border thickness, text metrics and display scale. Never infer a safe region solely from a platform name or screenshot.

| Mode | Desired geometry | How it adapts |
| --- | --- | --- |
| Regular | 56 high, 24 outer padding where there are no frame controls, 36 high action targets, 112 minimum clear drag width | Show the name, full Add city pill, shortcut hint and gear. Keep the top resize edge clear. |
| Compact | 44 high or the native minimum, 12 padding, 36 × 36 action targets with 8 between them, 64 minimum drag width including the name | Remove the shortcut hint, then shorten Add city to a plus and scale the name to fit. Supply tooltips and accessible names. |
| Very narrow | 340 × 360 remains supported | If even compact controls conflict with the native frame, put the actions on a row below the caption. Keep the window movable and closable. |
| Expanded | Extra 40 high when requested and the measured group fits | Keep Face for all, Case for all, Size, Roughness, Softness, optional Opacity and Theme together. Otherwise keep them in Settings and remember the preference. |

For example, at 340 wide with a sample 138-wide Windows button group, 12 left padding, two 36-wide actions, an 8 gap and 12 clearance leave **98** for dragging. Production must measure the actual group. Derive the fit test from the space left after native exclusions, required gaps and the minimum drag width. Never shrink native buttons or scale watch artwork to make a header fit.

### Behavior people should be able to rely on

- **Move and resize.** Empty header space and the noninteractive wordmark move the window. Double-click, right-click, restore by dragging, snapping and resizing follow desktop preferences. A press originating on a control, watch, slider or popover stays with that action until release or cancellation, even after crossing the header.
- **Auto-hide.** Reserve a constant compact band (target 44) while enabled. Retain the existing 3 s greeting, 1 s linger and 180 ms transition. Hover at the top or focus an action to reveal. On touch, a tap on the empty band reveals without consuming a resize gesture. Keep the menu open while pressed, focused, or using a dropdown or Settings. The grid and scroll position stay fixed through the animation. The visible native controls are the tradeoff for a reliably movable window.
- **Overlays.** Align Settings with the gear’s trailing edge and clamp the panel to the usable area. Start search, editor and color picker below the native controls. Keep a move region and the window buttons available, block underlying app actions during modal editing, and keep Done, Apply and Cancel reachable by scrolling short panels. Preserve the current editor’s Enter behavior and search/hex input priority.
- **Keyboard and accessibility.** Preserve Ctrl/⌘+K for search, Ctrl/⌘+comma for Settings, Ctrl/⌘+E for editing, the editor arrow keys, Escape, system close and window-menu shortcuts. Reveal before transferring focus to a hidden action. Keep a visible focus indicator, logical tab order, meaningful names for icons and native accessibility for caption buttons. Check inactive, high contrast, reduced motion and enlarged text. Skip sliding when reduced motion is active.

## Implementation sequence

### 1 · Capture the baseline and validate the native frame

Record the startup and minimum window, auto-hide, expanded menu, editor and Settings on 0.1.43. Record window bounds, first visible dial center, scroll offset and frame times before changing code. Use a disposable `FUSEAU_CONFIG_DIR`.

Build a Windows-only experiment in a normal resizable window. Confirm DWM can keep native caption buttons, suppress the duplicate caption text, extend the app surface, and retain Snap, corners and the system menu across opaque and alpha-capable surfaces. Test a top-corner resize immediately. **Stop the experiment and keep the standard frame on any failing configuration.** Avoid starting with an undecorated window or a second set of drawn buttons.

### 2 · Make geometry a single source of truth

- In a proposed `src/app/title_bar.rs`, model the actual frame mode, button and resize exclusions, scale, focus, maximized/full-screen state and usable bounds. A pure layout function takes those metrics plus preferences, text widths and menu state. Return header and content bounds, action rectangles, safe drag rectangles, gear anchor, reveal area and optional second row. Unit-test it with synthetic frames on every OS.
- In [app.rs](../src/app.rs), let the responsive layout see the whole client area. Replace the independent `title_inset` spacer only in integrated mode. Keep the fallback path. Use the same geometry in `App::new` and headless `from_settings` tests, which currently miss the macOS inset. Paint the title and menu in the solid theme color, leaving the native button area clear on Windows. Paint the grid background once at `self.opacity()`. Floating controls over watches keep an opaque backing for legibility.
- In [menu_bar.rs](../src/app/menu_bar.rs), split essential actions from shared controls. Replace the integrated mode’s hard-coded 78/96 heights and 1320/1640/1800 width decisions with measured fit. Use the row actually rendered for reveal and pointer handling. Avoid using `full_menu` alone as a proxy for height.
- In [settings_panel.rs](../src/app/settings_panel.rs), replace the fixed 70 top offset and right padding with the returned anchor. Use the same fit result for the “Widen the window” hint. Pass usable bounds to search, [editor](../src/app/editor.rs) and [case picker](../src/app/case_picker.rs). Keep the stack’s layer order and empty slots, the `watches` scroll ID and [grid rendering passes](../src/ui/passes.rs) intact.
- Refresh metrics on window creation, DPI, size, monitor, frame state and relevant preference changes. Publish an owned, per-window hit map to the window thread only when changed. For stale geometry, defer to native sizing and client input until current bounds arrive. Never wait for an iced update during native hit testing.

**Exit check.** Render regular, compact, expanded, hidden and modal layouts with simulated left and right button clusters. Verify every app target is outside the native and drag regions.

### 3 · Integrate Windows without disturbing live resize

1. Keep [main.rs](../src/main.rs) resizable with the current 1400 × 900 start size and 340 × 360 minimum. Add only the required Windows-specific DWM and DPI bindings in [Cargo.toml](../Cargo.toml). Coordinate frame setup with `WindowOpened` and `window::run` on the owning thread.
2. Extend the existing [Windows subclass](../src/transparency/windows.rs) through one message dispatcher. It is currently installed only for GPU rendering. Separate frame handling from GPU paint and transparency flags so software rendering keeps its existing paint path. Keep owned state per HWND, safe across nested messages, and remove it on `WM_NCDESTROY`.
3. Limit non-client changes to the tested top extension. Recompute frame margins and maximized work area after `WM_NCCALCSIZE`, DPI, theme and composition changes as appropriate. Convert signed screen coordinates to client coordinates once. Check mixed scales and monitors left of the primary display.
4. Give `DwmDefWindowProc` first chance at caption messages. Preserve system edges and corners when resizable. Return `HTCLIENT` for app controls and modal exclusions and `HTCAPTION` only for confirmed drag areas. Forward unhandled messages via `DefSubclassProc`. Keep native maximize hover, Win+Z and Alt+Space. Deliver non-client pointer enter/leave to auto-hide as coalesced state changes, since a caption is outside normal iced mouse tracking.
5. Preserve `WM_SIZING`, `WM_SIZE`, exposed-pixel clearing in `WM_PAINT`, and repaint recovery on release, cancellation and capture loss. Do no synchronous rendering, surface recreation, or round trips to the app inside hit testing. Roll back margins and frame changes if setup fails.

**Exit check.** Desktop buttons and all eight resize directions work at normal and fractional scaling. Repeated dragging and cancellation leave no white edge, stuck cursor or frozen second hands.

### 4 · Adapt to macOS and Linux

**macOS.** Retain `title_hidden`, `titlebar_transparent` and `fullsize_content_view`. On the main thread, read the standard buttons’ frames, convert them into content coordinates and use the content layout rectangle to check top clearance. Reserve their union plus spacing. Leave traffic-light position, zoom, double-click preference, full screen and animation to AppKit. Test actual click delivery to the gear and Add city in the extended area. If bounds or input are unreliable, keep the 0.1.43 inset. Re-evaluate on full-screen entry and exit and backing-scale changes.

**Linux.** Retain `application_id = "fuseau"` and the existing window-manager frame on both X11 and Wayland for the first release. For a later opt-in experiment, establish who owns decorations before drawing any controls. Use compositor-supported move and resize requests from the initiating input event. Verify button order, window menu, tiling, shadows and accessible actions on KDE and GNOME, plus X11 over xrdp. If ownership or any essential action is uncertain, stay with system decorations.

### 5 · Roll out one desktop at a time

Add **Settings → Window → Title bar** with **Automatic** and **System** in [settings.rs](../src/settings.rs). Automatic uses integration only for validated combinations and otherwise keeps the existing layout. System selects the pre-integration layout, including the macOS inset. Use a backward-compatible default for old preferences. Show the effective mode and whether restart is required. Read the preference before constructing the window where necessary. Test Reset shared settings, Undo and read-only settings. Provide a startup override such as `FUSEAU_SYSTEM_TITLEBAR=1` for recovery without opening the gear.

Keep the experiment off by default until its native checks pass. Update the [README](../README.md), gallery and [release checklist](release.md) only when the corresponding behavior ships. Roll back a platform by changing its Automatic eligibility, leaving watch settings untouched.

## Verification and release criteria

| Test | Required outcome |
| --- | --- |
| Geometry | At 340 × 360, 380, 760, 900, 1320, 1400, 1640, 1800 and 1920 wide, and either side of every measured transition, no overlaps or clipped targets. Try oversized native buttons, both opacity capabilities and all six themes. |
| Input | Check actual action centers and boundaries using iced events, plus independent expected rectangles. Add city and gear each fire once. Dragging from sliders, search, the hex field or a watch never moves the window. No clicks reach the grid through a popup. |
| Layering | Reveal or hide over a scrolled grid without moving any dial. Keep keyboard focus when a toast expires. Open Settings, editor, search and picker at minimum height. Verify keyboard-only access, tooltip labels and touch behavior. |
| Windows regression | At 100%, 125%, 150% and 200%, run 20 border/corner drags across column changes on the regular grid. Alternate release and Escape, then test capture loss, maximize/restore, Snap and monitor changes. Repeat on software, opaque GPU and supported translucent GPU. Check the last row and column during and after resizing. The gear must respond immediately and motion must resume without another click. |
| Other desktops | Check macOS Retina, native full screen, traffic-light hover and zoom. Verify Linux X11, Wayland and xrdp keep working title controls, taskbar grouping and smooth hands. Cover minimize/restore, sleep/wake and keyboard close everywhere. |
| Rendering | Compare like-for-like 0.1.43 and candidate builds on the same hardware, renderer, theme and grid. Measure three warmed runs at 1× and 2×. Investigate a repeatable median or p95 increase over 5%. Confirm no extra steady-state animation timer or watch-lighting recomputation on header hover. |

Extend [app snapshots](../src/app/snapshots.rs), especially `essential_actions_survive_expanded_menu_resizes` (currently assumes y = 39), `a_hiding_menu_leaves_the_watches_in_place`, keyboard focus and editor tests. Preserve `clear_reaches_the_last_row_and_column` and `ending_or_cancelling_a_drag_reenables_animation`. Add a native hit-test table, cancellation and stale-metrics tests. Run the existing [performance checks](../src/app/snapshots/performance.rs) and exercise the real desktop separately, since frame timings exclude presentation and remote latency.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo test --locked traced -- --ignored
cargo test --release --locked cpu_grid_frame_times -- --ignored --nocapture
cargo test --release --locked gpu_grid_frame_times -- --ignored --nocapture
```

Run GPU checks on a machine with a working adapter and confirm the tests actually rendered. Use the ordinary software test suite and a separate `ICED_BACKEND=tiny-skia` desktop run on Linux. Review before/after screenshots at identical outer sizes and approve visual changes before refreshing references.

## Engineering references

- [Microsoft · Custom window frames with DWM](https://learn.microsoft.com/en-us/windows/win32/dwm/customframe) and [Snap layouts](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-snap-layout-menu)
- [Apple · Content layout rectangle](https://developer.apple.com/documentation/appkit/nswindow/contentlayoutrect) and [standard window buttons](https://developer.apple.com/documentation/appkit/nswindow/standardwindowbutton%28_%3A%29)
- [iced 0.14 · Window operations](https://docs.rs/iced/0.14.0/iced/window/index.html) and [Wayland · Decoration negotiation](https://wayland.app/protocols/xdg-decoration-unstable-v1)
