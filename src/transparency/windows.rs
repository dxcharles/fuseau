//! Windows runs its own message loop while a border is being dragged.
//! Handle the backing bitmap and the final repaint on the window thread,
//! without sending a round trip through iced for each intermediate size.

use iced::window::Window;
use std::ptr::{null, null_mut};
use wgpu::rwh::RawWindowHandle;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{
        BLACK_BRUSH, BeginPaint, EndPaint, FillRect, GetStockObject, GetUpdateRect, HDC,
        InvalidateRect, PAINTSTRUCT,
    },
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            SIZE_MINIMIZED, WM_CANCELMODE, WM_CAPTURECHANGED, WM_EXITSIZEMOVE, WM_NCDESTROY,
            WM_PAINT, WM_SIZE, WM_SIZING,
        },
    },
};

// Per-window flags in the subclass's reference data. No borrowed pointers.
const TRANSPARENT: usize = 1;
const SIZING: usize = 2;

pub fn install(window: &dyn Window, transparent: bool) {
    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let hwnd = handle.hwnd.get() as HWND;
    // SAFETY: window::run supplies a live handle on its owning thread.
    // The callback is static and detaches when the window is destroyed.
    unsafe {
        if SetWindowSubclass(hwnd, Some(resize), 0, usize::from(transparent)) != 0 && transparent {
            InvalidateRect(hwnd, null(), 0);
        }
    }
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
    flags: usize,
) -> LRESULT {
    let sizing = flags & SIZING != 0;
    // SAFETY: Windows calls this on the owning thread with a live HWND.
    // Each BeginPaint is paired with EndPaint before forwarding the
    // message. The stock brush belongs to the system.
    unsafe {
        match msg {
            WM_SIZING if !sizing => {
                SetWindowSubclass(hwnd, Some(resize), id, flags | SIZING);
            }
            WM_SIZE if w != SIZE_MINIMIZED as usize => {
                // A GPU surface can change size without an update region.
                // Windows coalesces these invalidations until the next paint.
                InvalidateRect(hwnd, null(), 0);
            }
            WM_PAINT if sizing || flags & TRANSPARENT != 0 => {
                if GetUpdateRect(hwnd, null_mut(), 0) == 0 {
                    // Skip animation-only paints during an interactive resize.
                    if sizing {
                        return 0;
                    }
                } else if flags & TRANSPARENT != 0 {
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
                SetWindowSubclass(hwnd, Some(resize), id, flags & !SIZING);
                // Unconditionally rearm animation on release or cancellation,
                // even if the last animation-only request was skipped.
                InvalidateRect(hwnd, null(), 0);
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(hwnd, Some(resize), id);
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
            assert_ne!(SetWindowSubclass(hwnd, Some(resize), 0, TRANSPARENT), 0);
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
