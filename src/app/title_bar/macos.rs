//! AppKit owns the standard buttons, including zoom and full-screen behavior.
use super::{Frame, Insets};
use iced::window::Window;
use objc2_app_kit::{NSView, NSWindowButton, NSWindowStyleMask, NSWorkspace};
use wgpu::rwh::RawWindowHandle;

pub(crate) fn measure(window: &dyn Window, frame: &Frame) {
    let workspace = NSWorkspace::sharedWorkspace();
    let insets = if workspace.accessibilityDisplayShouldIncreaseContrast() {
        None
    } else {
        bounds(window)
    };
    let reduced_motion = workspace.accessibilityDisplayShouldReduceMotion();
    let mut state = frame.lock().unwrap();
    state.insets = insets;
    state.reduced_motion = reduced_motion;
}

fn bounds(window: &dyn Window) -> Option<Insets> {
    let handle = window.window_handle().ok()?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return None;
    };
    // SAFETY: window::run is on the main thread and the borrowed view is
    // valid for this callback only. No AppKit objects escape it.
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    let native = view.window()?;
    if native.styleMask().contains(NSWindowStyleMask::FullScreen) {
        // The system toolbar can slide down over full-screen content.
        return None;
    }
    let mut right = 0_f64;
    let mut bottom = (view.bounds().size.height - native.contentLayoutRect().size.height).max(0.);
    for kind in [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ] {
        let button = native.standardWindowButton(kind)?;
        if button.isHidden() {
            return None;
        }
        let rect = view.convertRect_fromView(button.bounds(), Some(&button));
        let edge = rect.origin.x + rect.size.width;
        let depth = if view.isFlipped() {
            rect.origin.y + rect.size.height
        } else {
            view.bounds().size.height - rect.origin.y
        };
        if !edge.is_finite() || !depth.is_finite() || edge <= 0. || depth <= 0. {
            return None;
        }
        right = right.max(edge);
        bottom = bottom.max(depth);
    }
    if right > view.bounds().size.width / 2. || bottom > 88. {
        return None;
    }
    Some(Insets {
        left: right.ceil() as f32,
        height: bottom.ceil() as f32,
        ..Insets::default()
    })
}
