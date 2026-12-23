// A GUI app: don't open a console window on Windows (no effect elsewhere).
#![windows_subsystem = "windows"]

mod app;
mod complications;
mod geo;
mod movement;
mod placement;
mod settings;
mod solar;
mod time;
mod transparency;
mod ui;
mod update;

use app::App;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    choose_renderer()?;
    // Read before the window exists; App::new reports a file it can't use.
    let opening = placement::opening(settings::Settings::load().ok().as_ref());
    let (min_width, min_height) = settings::MIN_WINDOW;
    let mut app = iced::application(App::new, App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .subscription(App::subscription)
        // App::view paints a solid header above the adjustable watch grid.
        .style(|_, theme| iced::theme::Style {
            background_color: iced::Color::TRANSPARENT,
            text_color: theme.palette().text,
        })
        .antialiasing(true)
        .scale_factor(App::scale_factor)
        .window(iced::window::Settings {
            size: opening.size,
            position: opening.position,
            maximized: opening.maximized,
            min_size: Some(iced::Size::new(min_width, min_height)),
            icon: window_icon(),
            transparent: true,
            platform_specific: platform_specific(),
            ..Default::default()
        });
    for font in ui::fonts::BUNDLED {
        app = app.font(font);
    }
    Ok(app.run()?)
}

/// On Linux, names the window `fuseau` (the X11 `WM_CLASS` and the Wayland
/// app id). Without a name the taskbar can't match the window to
/// `fuseau.desktop`, so it shows no app icon and offers no way to pin it.
#[cfg(target_os = "linux")]
fn platform_specific() -> iced::window::settings::PlatformSpecific {
    iced::window::settings::PlatformSpecific {
        application_id: "fuseau".into(),
        ..Default::default()
    }
}

/// On macOS the window's own background runs up behind a clear title bar,
/// leaving the three native buttons in place. The integrated menu reserves
/// their measured bounds. The system layout keeps a separate strip free.
#[cfg(target_os = "macos")]
fn platform_specific() -> iced::window::settings::PlatformSpecific {
    iced::window::settings::PlatformSpecific {
        title_hidden: true,
        titlebar_transparent: true,
        fullsize_content_view: true,
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn platform_specific() -> iced::window::settings::PlatformSpecific {
    Default::default()
}

/// Title-bar / taskbar icon (rendered by `cargo run --example make_icon`).
/// On Windows the executable also carries `assets/icon/fuseau.ico`.
fn window_icon() -> Option<iced::window::Icon> {
    const SIZE: u32 = 64;
    let rgba = include_bytes!("../assets/icon/fuseau-64.rgba");
    iced::window::icon::from_rgba(rgba.to_vec(), SIZE, SIZE).ok()
}

/// Draws on the CPU (iced's tiny-skia renderer) when there is no real GPU.
///
/// iced already falls back to tiny-skia when wgpu can't start at all, but on a
/// headless server or VM wgpu *does* start: it picks a software emulation of a
/// GPU (Mesa llvmpipe, lavapipe, SwiftShader, Microsoft Basic Render Driver).
/// That path renders slowly and unreliably, while tiny-skia is built for the
/// CPU. So pick tiny-skia whenever every adapter wgpu can see is a CPU one.
///
/// `ICED_BACKEND` overrides the check: `wgpu` forces the GPU renderer,
/// `tiny-skia` the CPU one.
fn choose_renderer() -> std::io::Result<()> {
    if std::env::var_os("ICED_BACKEND").is_some() {
        return Ok(());
    }
    let backends = wgpu::Backends::from_env().unwrap_or(wgpu::Backends::all());
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends,
        ..Default::default()
    });
    let has_gpu = instance
        .enumerate_adapters(backends)
        .iter()
        .any(|adapter| adapter.get_info().device_type != wgpu::DeviceType::Cpu);
    if has_gpu {
        return Ok(());
    }
    drop(instance);
    // Drivers can already have worker threads. Pass the preference only
    // to the new process. Its override check above prevents recursion.
    let mut cpu = std::process::Command::new(std::env::current_exe()?);
    cpu.args(std::env::args_os().skip(1))
        .env("ICED_BACKEND", "tiny-skia");
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(cpu.exec())
    }
    #[cfg(not(unix))]
    std::process::exit(cpu.status()?.code().unwrap_or(1))
}
