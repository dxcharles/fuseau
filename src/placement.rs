//! Where the window opens: where it was last left, as long as that place is
//! still on a monitor.
//!
//! A remembered place goes wrong in three ways. The monitor it was on is
//! gone, or smaller than it was. The desktop mixes monitors of different
//! scales, and the toolkit turns a logical position into device pixels by
//! the scale of whichever monitor the window happens to be created on. Or
//! the window was maximized or minimized, and the size and corner it had
//! then are not ones to open at.

use iced::window::Position;
use iced::{Point, Size};

use crate::settings::{Corner, DEFAULT_WINDOW, Monitor, Settings};

/// How the window stands, as it reports itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    /// Its top left corner, in the system's logical pixels on its monitor;
    /// None where the system keeps that to itself, as Wayland does.
    pub corner: Option<(f32, f32)>,
    /// The width and height to ask for to open it this large, in the same
    /// pixels.
    pub size: (f32, f32),
    /// Device pixels to a logical one on its monitor.
    pub scale: f32,
    pub maximized: bool,
    /// Minimized, full screen or hidden: not a way to open the next time.
    pub away: bool,
}

/// Keeps `seen` for the next launch, with the `monitors` it was seen on.
/// True if that changed the settings.
pub fn record(settings: &mut Settings, seen: Seen, monitors: Vec<Monitor>) -> bool {
    let (w, h) = seen.size;
    if seen.away || ![w, h, seen.scale].iter().all(|v| v.is_finite() && *v > 0.0) {
        return false;
    }
    let kept = |s: &Settings| (s.window, s.window_corner, s.window_maximized);
    let (before, rearranged) = (kept(settings), settings.window_monitors != monitors);
    settings.window_monitors = monitors;
    let corner = seen
        .corner
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .map(|(x, y)| Corner {
            x,
            y,
            scale: seen.scale,
        });
    if !seen.maximized {
        settings.window_maximized = false;
        settings.window = Some(seen.size);
        settings.window_corner = corner;
    } else {
        // The size and corner stay those the window goes back to. Windows
        // moves that rectangle along when a window is maximized on another
        // monitor. Follow it: a window opens maximized on the monitor its
        // corner is on.
        settings.window_maximized = true;
        if let Some(filled) = corner {
            let (back_w, back_h) = settings.window_size();
            let here = settings.corner().is_some_and(|c| {
                let x = (c.x + back_w / 2.) * c.scale;
                let y = (c.y + back_h / 2.) * c.scale;
                let (left, top) = (filled.x * filled.scale, filled.y * filled.scale);
                (left..left + w * filled.scale).contains(&x)
                    && (top..top + h * filled.scale).contains(&y)
            });
            if !here {
                settings.window_corner = Some(Corner {
                    x: filled.x + ((w - back_w) / 2.).max(0.),
                    y: filled.y + ((h - back_h) / 2.).max(0.),
                    scale: filled.scale,
                });
            }
        }
    }
    rearranged || before != kept(settings)
}

/// The monitors there are now, for `record`. Only Windows says.
pub fn monitors() -> Vec<Monitor> {
    #[cfg(all(windows, not(test)))]
    {
        desktop::signature(&windows::screens())
    }
    #[cfg(not(all(windows, not(test))))]
    {
        Vec::new()
    }
}

/// Fitting a remembered place to the monitors there are now. Windows is
/// where this is needed and where the monitors can be asked for before a
/// window is open: macOS looks after its own windows (see `bring_back`),
/// and Linux leaves a window's place to the window manager.
#[cfg(any(windows, test))]
mod desktop {
    use crate::settings::{Corner, MIN_WINDOW, Monitor};

    /// A rectangle on the desktop.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Rect {
        pub x: f32,
        pub y: f32,
        pub w: f32,
        pub h: f32,
    }

    impl Rect {
        /// The area the two share.
        fn overlap(self, other: Rect) -> f32 {
            let w = (self.x + self.w).min(other.x + other.w) - self.x.max(other.x);
            let h = (self.y + self.h).min(other.y + other.h) - self.y.max(other.y);
            w.max(0.) * h.max(0.)
        }

        /// How far apart the two are: nothing if they touch.
        fn gap(self, other: Rect) -> f32 {
            let x = (other.x - self.x - self.w).max(self.x - other.x - other.w);
            let y = (other.y - self.y - self.h).max(self.y - other.y - other.h);
            x.max(0.).hypot(y.max(0.))
        }
    }

    /// A monitor, in device pixels.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Screen {
        pub bounds: Rect,
        /// The part of it that the taskbar leaves free.
        pub work: Rect,
        /// Device pixels to a logical one.
        pub scale: f32,
    }

    /// What tells one arrangement of monitors from another.
    pub fn signature(screens: &[Screen]) -> Vec<Monitor> {
        let dpi = |screen: &Screen| (screen.scale * 96.).round() as u32;
        let mut monitors: Vec<Monitor> = screens
            .iter()
            .map(|s| {
                (
                    s.bounds.x as i32,
                    s.bounds.y as i32,
                    s.bounds.w as i32,
                    s.bounds.h as i32,
                    dpi(s),
                )
            })
            .collect();
        monitors.sort_unstable();
        monitors
    }

    /// How far a window may reach past the desktop and still count as on
    /// it, in logical pixels. Windows gives a window an unseen border to
    /// resize it by, so one resting against the edge of a screen reaches
    /// past it.
    const EDGE: f32 = 12.;
    /// The most a title bar and borders add to the size inside them, in
    /// logical pixels.
    const FRAME: (f32, f32) = (16., 40.);

    /// Where a window `size` logical pixels large, last at `corner`, may
    /// open on `screens`: its corner in device pixels, and its size in
    /// logical ones. None without a screen to go by.
    ///
    /// It opens where it was if all of it is on the desktop. So it does if
    /// some of it is and the monitors are `unchanged` since it was seen
    /// there: it was left hanging off an edge, or across two monitors of
    /// different heights. Otherwise the monitor it was on is gone or has
    /// shrunk, and it goes onto the one that holds most of it, or the
    /// nearest: moved no further than it takes to be whole there, and made
    /// smaller if that monitor is.
    pub fn fit(
        corner: Corner,
        size: (f32, f32),
        screens: &[Screen],
        unchanged: bool,
    ) -> Option<((f32, f32), (f32, f32))> {
        let at = (corner.x * corner.scale, corner.y * corner.scale);
        let was = Rect {
            x: at.0,
            y: at.1,
            w: size.0 * corner.scale,
            h: size.1 * corner.scale,
        };
        let most =
            |a: &&Screen, b: &&Screen| was.overlap(a.bounds).total_cmp(&was.overlap(b.bounds));
        let nearest = |a: &&Screen, b: &&Screen| was.gap(a.bounds).total_cmp(&was.gap(b.bounds));
        let on = screens
            .iter()
            .max_by(most)
            .filter(|screen| was.overlap(screen.bounds) > 0.);
        if unchanged && on.is_some() {
            return Some((at, size));
        }
        let home = on.or_else(|| screens.iter().min_by(nearest))?;
        let scale = home.scale;
        let (w, h) = (size.0 * scale, size.1 * scale);
        let slack = EDGE * scale;
        let core = Rect {
            x: at.0 + slack,
            y: at.1 + slack,
            w: (w - 2. * slack).max(1.),
            h: (h - 2. * slack).max(1.),
        };
        let shown: f32 = screens.iter().map(|s| core.overlap(s.bounds)).sum();
        if shown >= core.w * core.h - 0.5 {
            return Some((at, size));
        }
        let (work, frame) = (home.work, (FRAME.0 * scale, FRAME.1 * scale));
        let w = w.min(work.w - frame.0).max(MIN_WINDOW.0 * scale);
        let h = h.min(work.h - frame.1).max(MIN_WINDOW.1 * scale);
        let x = at.0.min(work.x + work.w - frame.0 - w).max(work.x);
        let y = at.1.min(work.y + work.h - frame.1 - h).max(work.y);
        Some(((x.round(), y.round()), (w / scale, h / scale)))
    }
}

/// Whether a window that was maximized is opened as it was before, and
/// maximized once it is open. Windows shows a window that is created
/// maximized for a moment, long before there is anything to draw in it.
pub const MAXIMIZE_ONCE_OPEN: bool = cfg!(windows);

/// How to open the window.
#[derive(Debug, Clone, Copy)]
pub struct Opening {
    pub size: Size,
    pub position: Position,
    pub maximized: bool,
}

/// Opens the window as `settings` last saw it; without any, at the default
/// size, where the system puts it.
pub fn opening(settings: Option<&Settings>) -> Opening {
    let Some(settings) = settings else {
        return Opening {
            size: Size::new(DEFAULT_WINDOW.0, DEFAULT_WINDOW.1),
            position: Position::Default,
            maximized: false,
        };
    };
    #[allow(unused_mut)]
    let (mut size, mut position) = (settings.window_size(), Position::Default);
    if let Some(corner) = settings.corner() {
        // The toolkit takes this for logical pixels on the monitor the
        // window is created on. That is the place it was at on macOS, whose
        // desktop is laid out in them, and on X11, with one scale for all.
        position = Position::Specific(Point::new(corner.x, corner.y));
        #[cfg(windows)]
        {
            let screens = windows::screens();
            let unchanged = settings.window_monitors == desktop::signature(&screens);
            if let (Some((at, fitted)), Some(primary)) = (
                desktop::fit(corner, size, &screens, unchanged),
                screens.first(),
            ) {
                size = fitted;
                position = windows::device(at, primary.scale);
            }
        }
    }
    // The toolkit multiplies a window's size by the interface scale. The
    // saved size already counts it.
    let scale = settings.scale_factor();
    Opening {
        size: Size::new(size.0 / scale, size.1 / scale),
        position,
        maximized: settings.window_maximized && !MAXIMIZE_ONCE_OPEN,
    }
}

#[cfg(windows)]
pub use windows::asked;

#[cfg(windows)]
mod windows {
    use std::ptr::{null, null_mut};
    use std::sync::OnceLock;

    use iced::window::{Position, Window};
    use iced::{Point, Size};
    use wgpu::rwh::RawWindowHandle;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
    };
    use windows_sys::Win32::UI::HiDpi::{
        AdjustWindowRectExForDpi, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor,
        GetDpiForWindow, MDT_EFFECTIVE_DPI, SetThreadDpiAwarenessContext,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GWL_STYLE, GetWindowLongW, GetWindowRect, MONITORINFOF_PRIMARY,
    };
    use windows_sys::core::BOOL;

    use super::desktop::{Rect, Screen};

    /// The monitors, the primary one first. None if Windows won't say.
    ///
    /// The process only learns of each monitor's own scale once the toolkit
    /// starts. Until then Windows answers in pixels scaled for the primary
    /// one, unless the thread asking says that it knows better. A thread
    /// that has said so keeps to it whatever the process is told later, so
    /// one is started for the question and ends with it.
    pub fn screens() -> Vec<Screen> {
        let found = std::thread::spawn(|| {
            let mut found: Vec<(bool, Screen)> = Vec::new();
            // SAFETY: `each` is handed `found`, which outlives the call,
            // and nothing else touches it meanwhile.
            unsafe {
                if SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)
                    .is_null()
                {
                    return found;
                }
                let list = &mut found as *mut Vec<(bool, Screen)>;
                EnumDisplayMonitors(null_mut(), null(), Some(each), list as LPARAM);
            }
            found
        })
        .join();
        let mut found = found.unwrap_or_default();
        found.sort_by_key(|(primary, _)| !primary);
        if !found.first().is_some_and(|(primary, _)| *primary) {
            return Vec::new();
        }
        found.into_iter().map(|(_, screen)| screen).collect()
    }

    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, found: LPARAM) -> BOOL {
        let rect = |r: RECT| Rect {
            x: r.left as f32,
            y: r.top as f32,
            w: (r.right - r.left) as f32,
            h: (r.bottom - r.top) as f32,
        };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (mut dpi, mut dpi_y) = (0, 0);
        // SAFETY: `found` is the list in `screens`. The other two write to
        // the locals above.
        unsafe {
            if GetMonitorInfoW(monitor, &mut info) != 0
                && GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y) >= 0
                && dpi > 0
            {
                (*(found as *mut Vec<(bool, Screen)>)).push((
                    info.dwFlags & MONITORINFOF_PRIMARY != 0,
                    Screen {
                        bounds: rect(info.rcMonitor),
                        work: rect(info.rcWork),
                        scale: dpi as f32 / 96.,
                    },
                ));
            }
        }
        1
    }

    /// The size to ask for to open a window as large as this one is now,
    /// in logical pixels: its size inside the frame Windows gives it.
    ///
    /// That is the size it has inside, until the integrated title bar
    /// takes the caption into the window. A window opened at the size it
    /// has inside after that would be a caption taller every time.
    pub fn asked(window: &dyn Window) -> Option<(f32, f32)> {
        let handle = window.window_handle().ok()?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return None;
        };
        let hwnd = handle.hwnd.get() as HWND;
        let (mut outer, mut frame) = (RECT::default(), RECT::default());
        // SAFETY: window::run supplies a live handle on its owning thread,
        // and the calls write to the locals above.
        let dpi = unsafe {
            let dpi = GetDpiForWindow(hwnd);
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            let extended = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if dpi == 0
                || GetWindowRect(hwnd, &mut outer) == 0
                || AdjustWindowRectExForDpi(&mut frame, style, 0, extended, dpi) == 0
            {
                return None;
            }
            dpi
        };
        let w = outer.right - outer.left - (frame.right - frame.left);
        let h = outer.bottom - outer.top - (frame.bottom - frame.top);
        let scale = dpi as f32 / 96.;
        (w > 0 && h > 0).then(|| (w as f32 / scale, h as f32 / scale))
    }

    /// A position at `at`, in device pixels, whatever the scale of the
    /// monitor the window is created on: the toolkit works this kind of
    /// position out from the primary monitor, whose corner is the origin
    /// of the desktop.
    pub fn device(at: (f32, f32), primary: f32) -> Position {
        static AT: OnceLock<Point> = OnceLock::new();
        fn at_primary(_window: Size, _monitor: Size) -> Point {
            AT.get().copied().unwrap_or(Point::ORIGIN)
        }
        let _ = AT.set(Point::new(at.0 / primary, at.1 / primary));
        Position::SpecificWith(at_primary)
    }
}

/// Brings a window that is on no screen back to the middle of the main
/// one. AppKit keeps a title bar from opening above the top of a screen,
/// but leaves a window where the display it was on has been unplugged.
#[cfg(target_os = "macos")]
pub fn bring_back(window: &dyn iced::window::Window) {
    use objc2_app_kit::NSView;
    use wgpu::rwh::RawWindowHandle;

    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return;
    };
    // SAFETY: window::run is on the main thread and the borrowed view is
    // valid for this callback only. No AppKit objects escape it.
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    if let Some(native) = view.window()
        && native.screen().is_none()
    {
        native.center();
    }
}

#[cfg(test)]
mod tests {
    use super::desktop::{Rect, Screen, fit, signature};
    use super::*;

    fn screen(x: f32, y: f32, w: f32, h: f32, scale: f32) -> Screen {
        let bounds = Rect { x, y, w, h };
        // A taskbar 48 logical pixels high along the bottom.
        let work = Rect {
            h: h - 48. * scale,
            ..bounds
        };
        Screen {
            bounds,
            work,
            scale,
        }
    }

    fn corner(x: f32, y: f32, scale: f32) -> Corner {
        Corner { x, y, scale }
    }

    fn normal(x: f32, y: f32, w: f32, h: f32) -> Seen {
        Seen {
            corner: Some((x, y)),
            size: (w, h),
            scale: 1.,
            maximized: false,
            away: false,
        }
    }

    /// A 4K monitor with a smaller one to its right, their tops level.
    fn desk() -> [Screen; 2] {
        [
            screen(0., 0., 3840., 2160., 1.),
            screen(3840., 0., 2560., 1600., 1.),
        ]
    }

    #[test]
    fn a_window_at_rest_is_recorded_once() {
        let mut s = Settings::first_run();
        let monitors = signature(&desk());
        assert_eq!(
            monitors,
            [(0, 0, 3840, 2160, 96), (3840, 0, 2560, 1600, 96)]
        );
        assert!(record(
            &mut s,
            normal(4100., 120., 900., 620.),
            monitors.clone()
        ));
        assert_eq!(s.window, Some((900., 620.)));
        assert_eq!(s.corner(), Some(corner(4100., 120., 1.)));
        assert!(!s.window_maximized);
        assert_eq!(s.window_monitors, monitors);
        assert!(!record(
            &mut s,
            normal(4100., 120., 900., 620.),
            monitors.clone()
        ));
        // A monitor is unplugged under a window that stays put.
        assert!(record(
            &mut s,
            normal(4100., 120., 900., 620.),
            monitors[..1].to_vec()
        ));
        assert_eq!(s.window_monitors, [(0, 0, 3840, 2160, 96)]);
    }

    #[test]
    fn a_window_out_of_sight_or_without_sense_is_not_recorded() {
        let mut s = Settings::first_run();
        let monitors = signature(&desk());
        record(&mut s, normal(100., 120., 900., 620.), monitors.clone());
        let kept = s.clone();
        // Windows parks a minimized window far off the desktop.
        let minimized = Seen {
            away: true,
            ..normal(-32000., -32000., 144., 620.)
        };
        assert!(!record(&mut s, minimized, Vec::new()));
        assert!(!record(&mut s, normal(0., 0., 0., 620.), Vec::new()));
        assert!(!record(&mut s, normal(0., 0., f32::NAN, 620.), Vec::new()));
        let unscaled = Seen {
            scale: 0.,
            ..normal(0., 0., 900., 620.)
        };
        assert!(!record(&mut s, unscaled, Vec::new()));
        assert_eq!(s, kept);
        // Wayland tells the size and keeps the place to itself.
        let unplaced = Seen {
            corner: None,
            ..normal(0., 0., 800., 600.)
        };
        assert!(record(&mut s, unplaced, Vec::new()));
        assert_eq!((s.window, s.corner()), (Some((800., 600.)), None));
    }

    #[test]
    fn a_maximized_window_keeps_the_place_it_goes_back_to() {
        let mut s = Settings::first_run();
        record(&mut s, normal(4100., 120., 900., 620.), Vec::new());
        // Maximized on the monitor it is on: eight pixels past each edge.
        let filled = Seen {
            maximized: true,
            ..normal(3832., -8., 2560., 1577.)
        };
        assert!(record(&mut s, filled, Vec::new()));
        assert!(s.window_maximized);
        assert_eq!(s.window, Some((900., 620.)));
        assert_eq!(s.corner(), Some(corner(4100., 120., 1.)));
        assert!(!record(&mut s, filled, Vec::new()));
        // Dragged to the top of the other monitor: it goes back to there.
        let moved = Seen {
            maximized: true,
            ..normal(-8., -8., 3840., 2089.)
        };
        assert!(record(&mut s, moved, Vec::new()));
        assert_eq!(s.window, Some((900., 620.)));
        assert_eq!(s.corner(), Some(corner(1462., 726.5, 1.)));
        // Restored, it is recorded where it lands.
        assert!(record(&mut s, normal(1462., 726., 900., 620.), Vec::new()));
        assert!(!s.window_maximized);
    }

    #[test]
    fn a_window_on_the_desktop_opens_where_it_was() {
        let desk = desk();
        // On either monitor, and across the two.
        for (x, y) in [(100., 20.), (4100., 120.), (3400., 500.), (5450., 900.)] {
            for unchanged in [true, false] {
                assert_eq!(
                    fit(corner(x, y, 1.), (900., 620.), &desk, unchanged),
                    Some(((x, y), (900., 620.))),
                    "{x}, {y}"
                );
            }
        }
        // Monitors to the left of the primary one and above it.
        let around = [
            screen(0., 0., 1920., 1080., 1.),
            screen(-2560., -200., 2560., 1440., 1.),
            screen(0., -1080., 1920., 1080., 1.),
        ];
        for (x, y) in [(-2000., 300.), (300., -900.), (-400., 100.)] {
            assert_eq!(
                fit(corner(x, y, 1.), (900., 620.), &around, false),
                Some(((x, y), (900., 620.))),
                "{x}, {y}"
            );
        }
    }

    #[test]
    fn a_window_snapped_to_an_edge_stays_snapped() {
        // The left half of the 4K monitor, with the border nobody sees.
        let half = fit(corner(-7., 0., 1.), (1920., 2081.), &desk(), false);
        assert_eq!(half, Some(((-7., 0.), (1920., 2081.))));
    }

    #[test]
    fn a_window_left_hanging_off_the_desktop_stays_there_while_the_monitors_do() {
        let desk = desk();
        // A tall window across the two monitors: its right half reaches
        // below the shorter one, where there is no screen.
        let across = (corner(3400., 20., 1.), (934., 2079.));
        assert_eq!(
            fit(across.0, across.1, &desk, true),
            Some(((3400., 20.), (934., 2079.)))
        );
        // Half off the right edge, and all but a strip off the bottom.
        for (x, y) in [(5900., 400.), (1000., 2100.)] {
            assert_eq!(
                fit(corner(x, y, 1.), (900., 620.), &desk, true),
                Some(((x, y), (900., 620.))),
                "{x}, {y}"
            );
        }
        // With other monitors than it was left on, it is brought back
        // whole onto the one holding most of it.
        let (at, size) = fit(across.0, across.1, &desk, false).unwrap();
        assert_eq!((at, size), ((2890., 0.), (934., 2072.)));
        // Nobody left a window where there is no screen at all.
        let (at, _) = fit(corner(9000., 400., 1.), (900., 620.), &desk, true).unwrap();
        assert_eq!(at, (5484., 400.));
    }

    #[test]
    fn a_window_whose_monitor_is_gone_moves_to_the_nearest() {
        let alone = [desk()[0]];
        // It was on the monitor to the right.
        let (at, size) = fit(corner(4100., 120., 1.), (900., 620.), &alone, false).unwrap();
        assert_eq!((at, size), ((2924., 120.), (900., 620.)));
        // Above a desktop that is no longer there.
        let (at, _) = fit(corner(300., -900., 1.), (900., 620.), &alone, false).unwrap();
        assert_eq!(at, (300., 0.));
        // A place no desktop has: the nearest corner of the nearest monitor.
        let (at, _) = fit(corner(90000., 90000., 1.), (900., 620.), &desk(), false).unwrap();
        assert_eq!(at, (5484., 892.));
        assert_eq!(fit(corner(100., 20., 1.), (900., 620.), &[], true), None);
    }

    #[test]
    fn a_window_too_large_for_its_monitor_is_made_to_fit() {
        // Tall on a 4K monitor, then opened on a laptop.
        let laptop = [screen(0., 0., 1920., 1080., 1.)];
        let (at, size) = fit(corner(2200., 30., 1.), (934., 2079.), &laptop, false).unwrap();
        assert_eq!((at, size), ((970., 0.), (934., 992.)));
        // In the gap below the shorter of two monitors.
        let (at, size) = fit(corner(3400., 1500., 1.), (900., 620.), &desk(), false).unwrap();
        assert_eq!((at, size), ((2924., 1452.), (900., 620.)));
    }

    #[test]
    fn monitors_of_different_scales_are_told_apart() {
        // A laptop panel at 200% with a monitor at 100% to its right.
        let mixed = [
            screen(0., 0., 2880., 1800., 2.),
            screen(2880., 0., 1920., 1080., 1.),
        ];
        assert_eq!(
            signature(&mixed),
            [(0, 0, 2880, 1800, 192), (2880, 0, 1920, 1080, 96)]
        );
        // Device pixels are the logical ones times the scale they were
        // seen at, not the scale of the primary monitor.
        let on_monitor = fit(corner(3000., 100., 1.), (900., 620.), &mixed, false);
        assert_eq!(on_monitor, Some(((3000., 100.), (900., 620.))));
        let on_panel = fit(corner(200., 100., 2.), (900., 620.), &mixed, false);
        assert_eq!(on_panel, Some(((400., 200.), (900., 620.))));
        // The monitor is unplugged: the window is twice the pixels on the
        // panel, and is fitted as that.
        let (at, size) = fit(corner(3000., 100., 1.), (900., 620.), &mixed[..1], false).unwrap();
        assert_eq!((at, size), ((1048., 100.), (900., 620.)));
        // The panel is small for it at 300%.
        let dense = [screen(0., 0., 2880., 1800., 3.)];
        let (at, size) = fit(corner(3000., 100., 1.), (900., 620.), &dense, false).unwrap();
        assert_eq!((at, size), ((132., 0.), (900., 512.)));
    }

    #[test]
    fn the_window_opens_as_the_settings_last_saw_it() {
        let default = Size::new(DEFAULT_WINDOW.0, DEFAULT_WINDOW.1);
        let first = opening(None);
        assert_eq!(first.size, default);
        assert!(matches!(first.position, Position::Default) && !first.maximized);
        let mut s = Settings::first_run();
        let fresh = opening(Some(&s));
        assert_eq!(fresh.size, default);
        assert!(matches!(fresh.position, Position::Default) && !fresh.maximized);
        // The interface scale is the toolkit's to apply.
        s.window = Some((900., 600.));
        s.scale = crate::settings::Scale(150);
        s.window_maximized = true;
        let scaled = opening(Some(&s));
        let by = if cfg!(target_os = "linux") { 1.5 } else { 1. };
        assert_eq!(scaled.size, Size::new(900. / by, 600. / by));
        assert_eq!(scaled.maximized, !MAXIMIZE_ONCE_OPEN);
    }
}
