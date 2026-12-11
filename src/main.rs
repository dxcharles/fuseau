// A GUI app: don't open a console window on Windows (no effect elsewhere).
#![windows_subsystem = "windows"]

mod app;
mod complications;
mod geo;
mod movement;
mod settings;
mod time;
mod ui;

use app::App;

fn main() -> iced::Result {
    let mut app = iced::application(App::new, App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .subscription(App::subscription)
        .antialiasing(true)
        .window(iced::window::Settings {
            size: iced::Size::new(1400.0, 900.0),
            icon: window_icon(),
            ..Default::default()
        });
    for font in ui::fonts::BUNDLED {
        app = app.font(font);
    }
    app.run()
}

/// Title-bar / taskbar icon (rendered by `cargo run --example make_icon`).
/// On Windows the executable also carries `assets/icon/fuseau.ico`.
fn window_icon() -> Option<iced::window::Icon> {
    const SIZE: u32 = 64;
    let rgba = include_bytes!("../assets/icon/fuseau-64.rgba");
    iced::window::icon::from_rgba(rgba.to_vec(), SIZE, SIZE).ok()
}
