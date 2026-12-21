//! The custom top edge and the GPU resize workaround share one subclass.
//! Win32 runs a nested message loop during a drag. Never wait for iced here.
use crate::app::title_bar::{Frame, Insets, Layout};
use crate::ui::theme::Palette;
use iced::window::Window;
use std::{
    cell::Cell,
    ptr::{null, null_mut},
    rc::Rc,
};
use wgpu::rwh::RawWindowHandle;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{
        Dwm::*,
        Gdi::{
            BLACK_BRUSH, BeginPaint, EndPaint, FillRect, GetStockObject, GetUpdateRect, HDC,
            InvalidateRect, PAINTSTRUCT, ScreenToClient,
        },
    },
    UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        Controls::MARGINS,
        HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
        Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

struct Native {
    frame: Frame,
    gpu: bool,
    transparent: bool,
    sizing: Cell<bool>,
    integrated: Cell<bool>,
    maximized: Cell<bool>,
    scale: Cell<f32>,
    caption: Cell<i32>,
    tracking: Cell<bool>,
}

pub fn install(
    window: &dyn Window,
    transparent: bool,
    frame: Frame,
    integrate: bool,
    palette: Palette,
) {
    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    // SAFETY: window::run supplies a live handle on its owning thread.
    // An opaque swap chain would cover DWM's controls with a black rectangle.
    unsafe {
        attach(
            handle.hwnd.get() as HWND,
            true,
            transparent,
            frame,
            integrate && transparent,
            palette,
        )
    }
}

unsafe fn attach(
    hwnd: HWND,
    gpu: bool,
    transparent: bool,
    frame: Frame,
    integrate: bool,
    palette: Palette,
) {
    let state = Rc::new(Native {
        frame,
        gpu,
        transparent,
        sizing: Cell::new(false),
        integrated: Cell::new(false),
        maximized: Cell::new(false),
        scale: Cell::new(1.),
        caption: Cell::new(0),
        tracking: Cell::new(false),
    });
    // One strong reference belongs to the subclass until WM_NCDESTROY.
    unsafe {
        let raw = Rc::into_raw(state.clone());
        if SetWindowSubclass(hwnd, Some(resize), 0, raw as usize) == 0 {
            drop(Rc::from_raw(raw));
            return;
        }
        if integrate && state.measure(hwnd) {
            state.integrated.set(true);
            if !extend(hwnd, state.caption.get()) || !reframe(hwnd) || !state.measure(hwnd) {
                state.restore(hwnd);
            } else {
                set_palette(hwnd, palette);
            }
        } else if let Ok(mut shared) = state.frame.try_lock() {
            shared.insets = None;
        }
        if transparent {
            InvalidateRect(hwnd, null(), 0);
        }
    }
}

unsafe fn reframe(hwnd: HWND) -> bool {
    unsafe {
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        ) != 0
    }
}

unsafe fn extend(hwnd: HWND, height: i32) -> bool {
    // A margin shorter than the buttons can leave their hit targets active
    // while Windows omits the glyphs. Cover the entire standard caption.
    let margins = MARGINS {
        cyTopHeight: height,
        ..Default::default()
    };
    unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) >= 0 }
}

pub fn theme(window: &dyn Window, palette: Palette) {
    if let Ok(handle) = window.window_handle()
        && let RawWindowHandle::Win32(handle) = handle.as_raw()
    {
        unsafe { set_palette(handle.hwnd.get() as HWND, palette) };
    }
}

unsafe fn set_palette(hwnd: HWND, palette: Palette) {
    let rgb = |color: iced::Color| {
        let [r, g, b, _] = color.into_rgba8();
        u32::from_le_bytes([r, g, b, 0])
    };
    for (key, value) in [
        (DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(palette.dark)),
        (DWMWA_CAPTION_COLOR, rgb(palette.background)),
        (DWMWA_TEXT_COLOR, rgb(palette.label)),
    ] {
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                key as u32,
                (&raw const value).cast(),
                size_of::<u32>() as u32,
            );
        }
    }
}

impl Native {
    unsafe fn restore(&self, hwnd: HWND) {
        self.integrated.set(false);
        if let Ok(mut state) = self.frame.try_lock() {
            state.insets = None;
            state.caption_hover = false;
            state.layout = None;
        }
        unsafe {
            DwmExtendFrameIntoClientArea(hwnd, &MARGINS::default());
            reframe(hwnd);
        }
    }

    // Query only when the frame changes, never on a paint or pointer move.
    unsafe fn measure(&self, hwnd: HWND) -> bool {
        unsafe {
            let mut buttons = RECT::default();
            let mut outer = RECT::default();
            let mut hc = HIGHCONTRASTW {
                cbSize: size_of::<HIGHCONTRASTW>() as u32,
                ..Default::default()
            };
            let mut animate = 1i32;
            let dpi = GetDpiForWindow(hwnd);
            let scale = dpi as f32 / 96.;
            if dpi == 0
                || GetWindowRect(hwnd, &mut outer) == 0
                || SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, (&raw mut hc).cast(), 0)
                    == 0
                || hc.dwFlags & HCF_HIGHCONTRASTON != 0
                || DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_CAPTION_BUTTON_BOUNDS as u32,
                    (&raw mut buttons).cast(),
                    size_of::<RECT>() as u32,
                ) < 0
                || buttons.right <= buttons.left
                || buttons.bottom <= buttons.top
            {
                return false;
            }
            let right = (outer.right - outer.left - buttons.left) as f32 / scale;
            let height = (buttons.bottom - buttons.top) as f32 / scale;
            if !(60.0..=320.0).contains(&right) || !(12.0..=100.0).contains(&height) {
                return false;
            }
            let maximized = IsZoomed(hwnd) != 0;
            let resize = if maximized {
                0.
            } else {
                (GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi)
                    + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)) as f32
                    / scale
            };
            SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut animate).cast(), 0);
            self.scale.set(scale);
            self.caption
                .set(((height + 2.).max(32.) * scale).ceil() as i32);
            self.maximized.set(maximized);
            let Ok(mut state) = self.frame.try_lock() else {
                return false;
            };
            let insets = Insets {
                left: 0.,
                right,
                height,
                resize,
            };
            if state.insets != Some(insets) {
                state.layout = None;
            }
            state.insets = Some(insets);
            state.reduced_motion = animate == 0;
            true
        }
    }

    unsafe fn hit(&self, hwnd: HWND, l: LPARAM) -> Option<LRESULT> {
        let mut point = POINT {
            x: l as i16 as i32,
            y: (l >> 16) as i16 as i32,
        };
        let mut rect = RECT::default();
        unsafe {
            if ScreenToClient(hwnd, &mut point) == 0 || GetClientRect(hwnd, &mut rect) == 0 {
                return None;
            }
        }
        if point.y >= rect.bottom {
            return None;
        }
        let scale = self.scale.get();
        let state = self.frame.try_lock().ok()?;
        let hit = client_hit(
            state.insets?,
            state.layout,
            rect.right as f32 / scale,
            point.x as f32 / scale,
            point.y as f32 / scale,
        )?;
        Some(hit as LRESULT)
    }

    unsafe fn hover(&self, hwnd: HWND, over: bool) {
        if over && !self.tracking.get() {
            let mut event = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_NONCLIENT | TME_LEAVE,
                hwndTrack: hwnd,
                ..Default::default()
            };
            if unsafe { TrackMouseEvent(&mut event) } == 0 {
                return;
            }
        }
        if self.tracking.replace(over) != over
            && let Ok(mut state) = self.frame.try_lock()
        {
            state.caption_hover = over;
        }
    }
}

fn client_hit(safe: Insets, layout: Option<Layout>, width: f32, x: f32, y: f32) -> Option<u32> {
    // The system still owns the sides, lower edge and outside corners.
    if x < 0. || x >= width || y < 0. {
        return None;
    }
    if y < safe.resize {
        return Some(if x < safe.resize {
            HTTOPLEFT
        } else if x >= width - safe.resize {
            HTTOPRIGHT
        } else {
            HTTOP
        });
    }
    if let Some(map) = layout
        && (map.width - width).abs() <= 1.
        && x < map.drag_end().min(width - safe.right)
        && y < map.drag_height()
    {
        return Some(HTCAPTION);
    }
    Some(HTCLIENT)
}

/// Black GDI pixels have zero alpha. The supplied DC must be valid for
/// painting the exposed area of the backing bitmap.
unsafe fn clear_backing(dc: HDC, exposed: &RECT) {
    unsafe { FillRect(dc, exposed, GetStockObject(BLACK_BRUSH)) };
}

unsafe extern "system" fn resize(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    // Hold a temporary reference across reentrant calls (including destruction).
    // All Rc operations occur on the owning thread, no borrow spans a Win32 call.
    unsafe {
        let raw = data as *const Native;
        Rc::increment_strong_count(raw);
        let state = Rc::from_raw(raw);
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(resize), id);
            drop(Rc::from_raw(raw));
            return DefSubclassProc(hwnd, msg, w, l);
        }
        if state.integrated.get() {
            match msg {
                WM_NCCALCSIZE if w != 0 => {
                    let params = l as *mut NCCALCSIZE_PARAMS;
                    let top = (*params).rgrc[0].top;
                    let left = (*params).rgrc[0].left;
                    // Let winit/Windows calculate the other three edges. When
                    // maximized the invisible resize frame lies off screen.
                    DefSubclassProc(hwnd, msg, w, l);
                    let rect = &mut (*params).rgrc[0];
                    rect.top = top
                        + if IsZoomed(hwnd) != 0 {
                            rect.left - left
                        } else {
                            0
                        };
                    return 0;
                }
                WM_NCHITTEST | WM_NCMOUSEMOVE | WM_NCMOUSELEAVE => {
                    if msg != WM_NCHITTEST {
                        // The side and lower borders are not the caption: leaving
                        // the window across one must not call the hidden menu.
                        let caption = msg == WM_NCMOUSEMOVE
                            && !matches!(
                                w as u32,
                                HTLEFT | HTRIGHT | HTBOTTOM | HTBOTTOMLEFT | HTBOTTOMRIGHT
                            );
                        state.hover(hwnd, caption);
                    }
                    let mut result = 0;
                    let handled = DwmDefWindowProc(hwnd, msg, w, l, &mut result) != 0;
                    if msg == WM_NCHITTEST
                        && let Some(hit) = state.hit(hwnd, l)
                    {
                        // DWM can report Close even on the very first pixel
                        // of a restored window. Never turn a corner drag into
                        // a click on Close. Maximized frames have no resize band.
                        if !handled || matches!(hit as u32, HTTOP | HTTOPLEFT | HTTOPRIGHT) {
                            return hit;
                        }
                    }
                    if handled {
                        return result;
                    }
                }
                WM_DPICHANGED | WM_SETTINGCHANGE | WM_THEMECHANGED | WM_DWMCOMPOSITIONCHANGED => {
                    let result = DefSubclassProc(hwnd, msg, w, l);
                    if IsWindow(hwnd) != 0
                        && IsIconic(hwnd) == 0
                        && (!state.measure(hwnd) || !extend(hwnd, state.caption.get()))
                    {
                        state.restore(hwnd);
                    }
                    return result;
                }
                WM_SIZE
                    if w != SIZE_MINIMIZED as usize
                        && (IsZoomed(hwnd) != 0) != state.maximized.get() =>
                {
                    if !state.measure(hwnd) {
                        state.restore(hwnd);
                    }
                }
                WM_CANCELMODE | WM_KILLFOCUS => state.hover(hwnd, false),
                _ => {}
            }
        }
        if !state.gpu {
            return DefSubclassProc(hwnd, msg, w, l);
        }
        let sizing = state.sizing.get();
        match msg {
            WM_SIZING => state.sizing.set(true),
            WM_SIZE if w != SIZE_MINIMIZED as usize => {
                // A GPU surface can change size without an update region.
                // Windows coalesces these invalidations until the next paint.
                InvalidateRect(hwnd, null(), 0);
            }
            WM_PAINT if sizing || state.transparent => {
                if GetUpdateRect(hwnd, null_mut(), 0) == 0 {
                    // Skip animation-only paints during an interactive resize.
                    if sizing {
                        return 0;
                    }
                } else if state.transparent {
                    // Clear the backing before winit presents the GPU frame.
                    let mut paint = PAINTSTRUCT::default();
                    let dc = BeginPaint(hwnd, &mut paint);
                    if !dc.is_null() {
                        clear_backing(dc, &paint.rcPaint);
                        EndPaint(hwnd, &paint);
                    }
                }
            }
            WM_EXITSIZEMOVE | WM_CANCELMODE | WM_CAPTURECHANGED if sizing => {
                state.sizing.set(false);
                // Unconditionally rearm animation on release or cancellation,
                // even if the last animation-only request was skipped.
                InvalidateRect(hwnd, null(), 0);
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_map_never_steals_actions_and_corners_survive_scaling() {
        let safe = Insets {
            right: 153.,
            resize: 8.,
            height: 30.,
            left: 0.,
        };
        let layout = Layout::new(900., safe, false, false, true);
        for scale in [1., 1.25, 1.5, 2.] {
            let at = |x: f32, y: f32| {
                client_hit(
                    safe,
                    Some(layout),
                    900.,
                    (x * scale).round() / scale,
                    (y * scale).round() / scale,
                )
            };
            assert_eq!(at(1., 1.), Some(HTTOPLEFT));
            assert_eq!(at(899., 1.), Some(HTTOPRIGHT));
            assert_eq!(at(300., 4.), Some(HTTOP));
            assert_eq!(at(300., 18.), Some(HTCAPTION));
            assert_eq!(at(layout.actions_start(), 18.), Some(HTCLIENT));
            assert_eq!(at(300., layout.primary), Some(HTCLIENT));
            assert_eq!(at(-1., 20.), None);
        }
        assert_eq!(
            client_hit(safe, Some(layout), 740., 230., 20.),
            Some(HTCLIENT)
        );
        assert_eq!(client_hit(safe, None, 900., 230., 20.), Some(HTCLIENT));
    }

    #[test]
    #[ignore = "requires a Windows desktop with DWM composition"]
    fn native_caption_and_resize() {
        // STATIC passes hits through to its parent. A top-level winit
        // window instead delegates non-client hit testing to DefWindowProc.
        unsafe extern "system" fn desktop(
            hwnd: HWND,
            msg: u32,
            w: WPARAM,
            l: LPARAM,
            _: usize,
            _: usize,
        ) -> LRESULT {
            unsafe {
                if msg == WM_NCHITTEST {
                    DefWindowProcW(hwnd, msg, w, l)
                } else {
                    DefSubclassProc(hwnd, msg, w, l)
                }
            }
        }
        for (gpu, transparent) in [(true, false), (true, true), (false, false)] {
            unsafe {
                let hwnd = CreateWindowExW(
                    WS_EX_NOACTIVATE,
                    windows_sys::w!("STATIC"),
                    windows_sys::w!("Fuseau"),
                    WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                    -5000,
                    -5000,
                    1000,
                    600,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null(),
                );
                assert!(!hwnd.is_null());
                assert_ne!(SetWindowSubclass(hwnd, Some(desktop), 1, 0), 0);
                let frame = Frame::default();
                attach(
                    hwnd,
                    gpu,
                    transparent,
                    frame.clone(),
                    true,
                    crate::ui::theme::ThemeKind::Graphite.palette(),
                );
                let safe = frame
                    .lock()
                    .unwrap()
                    .insets
                    .expect("DWM did not provide caption bounds");
                let scale = GetDpiForWindow(hwnd) as f32 / 96.;
                let mut rect = RECT::default();
                GetClientRect(hwnd, &mut rect);
                let layout = Layout::new(rect.right as f32 / scale, safe, false, false, true);
                frame.lock().unwrap().layout = Some(layout);
                let mut origin = POINT::default();
                windows_sys::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut origin);
                let hit = |x: f32, y: f32| {
                    let x = origin.x + (x * scale) as i32;
                    let y = origin.y + (y * scale) as i32;
                    SendMessageW(hwnd, WM_NCHITTEST, 0, ((y << 16) | (x & 0xffff)) as LPARAM) as u32
                };
                let buttons = [110., 68., 19.].map(|x| hit(layout.width - x, 16.));
                eprintln!("{safe:?}, {layout:?}, {buttons:?}");
                assert_eq!(buttons, [HTMINBUTTON, HTMAXBUTTON, HTCLOSE]);
                assert_eq!(hit(1., 1.), HTTOPLEFT);
                assert_eq!(hit(135., 23.), HTCAPTION);
                assert_eq!(hit(layout.actions_start() + 20., 23.), HTCLIENT);
                assert_eq!(hit(layout.width - layout.right - 18., 23.), HTCLIENT);
                let width = layout.width;
                let height = rect.bottom as f32 / scale;
                for (x, y, expected) in [
                    (300., 1., HTTOP),
                    (width - 1., 1., HTTOPRIGHT),
                    (-3., 200., HTLEFT),
                    (width + 3., 200., HTRIGHT),
                    (-3., height + 3., HTBOTTOMLEFT),
                    (300., height + 3., HTBOTTOM),
                    (width + 3., height + 3., HTBOTTOMRIGHT),
                ] {
                    assert_eq!(hit(x, y), expected, "at {x},{y}");
                }
                // Exercise the actual subclass across changes of grid width.
                for i in 0..20 {
                    let mut rect = RECT::default();
                    GetWindowRect(hwnd, &mut rect);
                    SendMessageW(hwnd, WM_SIZING, 1 + i % 8, (&raw mut rect) as LPARAM);
                    let width = [420, 1024, 1440, 740][i % 4];
                    assert_ne!(
                        SetWindowPos(
                            hwnd,
                            null_mut(),
                            0,
                            0,
                            width,
                            550,
                            SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER
                        ),
                        0
                    );
                    let end = [WM_CANCELMODE, WM_EXITSIZEMOVE, WM_CAPTURECHANGED][i % 3];
                    ValidateRect(hwnd, null());
                    SendMessageW(hwnd, end, 0, 0);
                    if gpu {
                        assert_ne!(GetUpdateRect(hwnd, null_mut(), 0), 0);
                    }
                    assert_eq!(hit(100., 22.), HTCLIENT, "stale hit map");
                    GetClientRect(hwnd, &mut rect);
                    let bar =
                        Layout::new(rect.right as f32 / scale, safe, false, false, transparent);
                    frame.lock().unwrap().layout = Some(bar);
                    assert_eq!(hit(50., 22.), HTCAPTION);
                    assert_eq!(hit(bar.width - bar.right - 18., 22.), HTCLIENT);
                }
                DestroyWindow(hwnd);
            }
        }
    }
    use windows_sys::Win32::Graphics::Gdi::{
        CreateBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetPixel, SelectObject,
        ValidateRect, WHITE_BRUSH,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, SendMessageW, WS_POPUP,
    };

    #[test]
    fn clear_reaches_the_last_row_and_column() {
        // A memory DC allows this to run on a Windows CI worker without a monitor.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            assert!(!dc.is_null());
            let bitmap = CreateBitmap(64, 48, 1, 32, null());
            let old = SelectObject(dc, bitmap);
            assert!(!old.is_null());
            let area = RECT {
                left: 0,
                top: 0,
                right: 64,
                bottom: 48,
            };
            FillRect(dc, &area, GetStockObject(WHITE_BRUSH));
            let before = GetPixel(dc, 63, 47);
            clear_backing(dc, &RECT { left: 60, ..area });
            clear_backing(dc, &RECT { top: 44, ..area });
            let samples = [(63, 0), (0, 47), (63, 47), (59, 43)].map(|(x, y)| GetPixel(dc, x, y));
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
            assert_eq!(before, 0xffffff);
            assert_eq!(samples, [0, 0, 0, 0xffffff]);
        }
    }

    #[test]
    fn ending_or_cancelling_a_drag_reenables_animation() {
        // Stand in for winit. Return a marker when an animation paint reaches it.
        unsafe extern "system" fn renderer(
            hwnd: HWND,
            msg: u32,
            w: WPARAM,
            l: LPARAM,
            _: usize,
            _: usize,
        ) -> LRESULT {
            if msg == WM_PAINT {
                return 42;
            }
            unsafe { DefSubclassProc(hwnd, msg, w, l) }
        }

        // A hidden native window exercises the actual subclass on its owning thread.
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                null(),
                WS_POPUP,
                0,
                0,
                100,
                100,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!hwnd.is_null());
            assert_ne!(SetWindowSubclass(hwnd, Some(renderer), 0, 0), 0);
            attach(
                hwnd,
                true,
                true,
                Frame::default(),
                false,
                crate::ui::theme::ThemeKind::Graphite.palette(),
            );
            let animation = || {
                ValidateRect(hwnd, null());
                SendMessageW(hwnd, WM_PAINT, 0, 0)
            };
            assert_eq!(animation(), 42);
            for end in [WM_EXITSIZEMOVE, WM_CAPTURECHANGED, WM_CANCELMODE] {
                let mut bounds = RECT {
                    right: 200,
                    bottom: 100,
                    ..Default::default()
                };
                SendMessageW(hwnd, WM_SIZING, 2, (&raw mut bounds) as LPARAM);
                assert_eq!(animation(), 0);
                SendMessageW(hwnd, end, 0, 0);
                assert_eq!(animation(), 42);
            }
            RemoveWindowSubclass(hwnd, Some(renderer), 0);
            DestroyWindow(hwnd);
        }
    }
}
