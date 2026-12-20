//! Can the window be see-through?
//!
//! The opacity setting needs a drawing surface with per-pixel alpha, and
//! whether there is one depends on the renderer iced ends up with. This
//! answers the question for a window that is already open, so the control
//! is only offered where it works:
//!
//! * tiny-skia (the CPU renderer) — no: its surfaces carry no alpha.
//! * wgpu on Metal — yes, always.
//! * wgpu on Vulkan — up to the driver and the compositor: ask the surface.
//! * wgpu on DirectX 12 or OpenGL — no: opaque surfaces only.

use iced::window::Window;

/// Whether iced draws with the GPU. `main::choose_renderer` has already
/// named tiny-skia in ICED_BACKEND where there is no real GPU; with none
/// named, iced starts with wgpu.
pub fn gpu() -> bool {
    std::env::var("ICED_BACKEND").map_or(true, |named| {
        named.split(',').find(|b| !b.is_empty()) == Some("wgpu")
    })
}

/// Whether a translucent background would show what is behind `window`.
pub fn supported(window: &dyn Window) -> bool {
    // iced tries the renderers named in ICED_BACKEND in order; with none
    // named it starts with wgpu. `main::choose_renderer` names tiny-skia
    // when there is no real GPU.
    if let Ok(named) = std::env::var("ICED_BACKEND")
        && named.split(',').find(|b| !b.is_empty()) != Some("wgpu")
    {
        return false;
    }

    // The adapter iced_wgpu picks: same backends, same preference.
    let backends = wgpu::Backends::from_env().unwrap_or(wgpu::Backends::all());
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends,
        ..Default::default()
    });
    let options = wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::from_env()
            .unwrap_or(wgpu::PowerPreference::HighPerformance),
        compatible_surface: None,
        force_fallback_adapter: false,
    };
    let Ok(adapter) = iced::futures::executor::block_on(instance.request_adapter(&options)) else {
        return false;
    };
    let chosen = adapter.get_info();
    match chosen.backend {
        wgpu::Backend::Metal => true,
        wgpu::Backend::Vulkan => vulkan_has_alpha(window, &chosen),
        _ => false,
    }
}

/// Asks a Vulkan surface on `window` which alpha modes it offers.
///
/// Uses an instance with Vulkan alone: making a surface on an instance with
/// every backend would also set up the others (OpenGL changes the window's
/// pixel format). A second Vulkan surface on a window is harmless as long
/// as no swapchain is made for it, and none is.
fn vulkan_has_alpha(window: &dyn Window, chosen: &wgpu::AdapterInfo) -> bool {
    let (Ok(display), Ok(handle)) = (window.display_handle(), window.window_handle()) else {
        return false;
    };
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..Default::default()
    });
    // SAFETY: the handles belong to `window`, which outlives this function,
    // and the surface is dropped before it returns.
    let surface = unsafe {
        instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: display.as_raw(),
            raw_window_handle: handle.as_raw(),
        })
    };
    let Ok(surface) = surface else {
        return false;
    };
    instance
        .enumerate_adapters(wgpu::Backends::VULKAN)
        .iter()
        .find(|adapter| {
            let info = adapter.get_info();
            (info.vendor, info.device, &info.name) == (chosen.vendor, chosen.device, &chosen.name)
        })
        .is_some_and(|adapter| {
            surface
                .get_capabilities(adapter)
                .alpha_modes
                .iter()
                .any(|mode| {
                    matches!(
                        mode,
                        wgpu::CompositeAlphaMode::PreMultiplied
                            | wgpu::CompositeAlphaMode::PostMultiplied
                    )
                })
        })
}

#[cfg(windows)]
pub mod windows;
