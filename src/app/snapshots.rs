//! Headless renders use the same view and bundled fonts as the desktop app.
use super::*;
use iced_core::renderer::Headless;
use iced_runtime::UserInterface;
use std::path::Path;

fn scene() -> App {
    let cities = [
        ("Seattle", "America/Los_Angeles", FaceKind::Email),
        ("Paris", "Europe/Paris", FaceKind::Guilloche),
        ("Chennai", "Asia/Kolkata", FaceKind::Grande),
        ("Kyoto", "Asia/Tokyo", FaceKind::Nuit),
        ("Vienna", "Europe/Vienna", FaceKind::Quantieme),
        ("Berlin", "Europe/Berlin", FaceKind::Bauhaus),
        ("Lisbon", "Europe/Lisbon", FaceKind::Octogone),
        ("Geneva", "Europe/Zurich", FaceKind::Opaline),
        ("London", "Europe/London", FaceKind::Aviateur),
        ("Sydney", "Australia/Sydney", FaceKind::Plongeur),
    ];
    let mut settings = Settings::first_run();
    settings.home = Some(crate::settings::find_city(cities[0].0, cities[0].1));
    settings.home_face = Some(cities[0].2.id().into());
    settings.watches = cities[1..]
        .iter()
        .enumerate()
        .map(|(i, &(name, tz, face))| WatchConfig {
            id: i as u64 + 1,
            city: crate::settings::find_city(name, tz),
            face: Some(face.id().into()),
            label: None,
            case: None,
            hands: None,
            lettering: None,
            dial: None,
            date: false,
        })
        .collect();
    App::from_settings(
        SmoothClock::new(),
        "2026-05-18T17:09:37Z".parse().unwrap(),
        TimeZone::get(cities[0].1).unwrap(),
        settings,
        false,
    )
}

fn renderer() -> iced::Renderer {
    let renderer = iced::futures::executor::block_on(iced::Renderer::new(
        iced::Font::DEFAULT,
        iced::Pixels(16.0),
        Some("tiny-skia"),
    ))
    .unwrap();
    {
        let mut system = iced_graphics::text::font_system().write().unwrap();
        for bytes in fonts::BUNDLED {
            system.load_font(std::borrow::Cow::Borrowed(bytes));
        }
    }
    renderer
}

fn render(app: &App, width: u32, height: u32) -> tiny_skia::Pixmap {
    let mut renderer = renderer();
    let mut ui = UserInterface::build(
        app.view(),
        iced::Size::new(width as f32, height as f32),
        Default::default(),
        &mut renderer,
    );
    ui.draw(
        &mut renderer,
        &app.theme(),
        &Default::default(),
        mouse::Cursor::Unavailable,
    );
    let pixels = renderer.screenshot(
        iced::Size::new(width, height),
        1.0,
        app.palette().background,
    );
    tiny_skia::Pixmap::from_vec(pixels, tiny_skia::IntSize::from_wh(width, height).unwrap())
        .unwrap()
}

#[test]
fn watch_gallery() {
    let app = scene();
    let image = render(&app, 1800, 890);
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/gallery.png");
    if std::env::var_os("FUSEAU_UPDATE_SNAPSHOTS").as_deref() == Some(std::ffi::OsStr::new("1")) {
        image.save_png(&path).unwrap();
        let mut closeup = scene();
        closeup.settings.theme = "ivory".into();
        closeup.theme = App::theme_kind(&closeup.settings).iced_theme();
        closeup.settings.size = WatchSize::Large;
        closeup.watches.truncate(2);
        render(&closeup, 1500, 640)
            .save_png(path.with_file_name("detail.png"))
            .unwrap();
        // Three faces in other dial colours, one with other hands.
        let mut dials = scene();
        dials.settings.size = WatchSize::Large;
        dials.settings.watches.truncate(2);
        dials.settings.home_face = Some(FaceKind::Opaline.id().into());
        dials.settings.home_dial = Some("salmon".into());
        let looks = [
            (FaceKind::Guilloche, "black", Some("rose-gold")),
            (FaceKind::Bauhaus, "champagne", None),
        ];
        for (w, (face, dial, hands)) in dials.settings.watches.iter_mut().zip(looks) {
            w.face = Some(face.id().into());
            w.dial = Some(dial.into());
            w.hands = hands.map(Into::into);
            w.date = true;
        }
        dials.rebuild();
        render(&dials, 1500, 640)
            .save_png(path.with_file_name("dials.png"))
            .unwrap();
        return;
    }
    let baseline = tiny_skia::Pixmap::load_png(path).unwrap();
    assert_eq!(
        (image.width(), image.height()),
        (baseline.width(), baseline.height())
    );
    // Compare each dial independently, excluding OS-specific UI text.
    for row in 0..2 {
        for col in 0..5 {
            let mut error: u64 = 0;
            for y in 104 + row * 403..374 + row * 403 {
                let start = (y * 1800 + 93 + col * 336) * 4;
                let range = start..start + 270 * 4;
                error += image.data()[range.clone()]
                    .iter()
                    .zip(&baseline.data()[range])
                    .map(|(a, b)| a.abs_diff(*b) as u64)
                    .sum::<u64>();
            }
            let mean = error as f64 / (270.0 * 270.0 * 3.0);
            assert!(mean < 5.0, "dial ({row}, {col}) mean RGB error {mean}");
        }
    }
}

#[test]
fn changing_a_city_keeps_the_watch() {
    let mut app = scene();
    let before = app.settings.watches[1].clone();
    app.settings.watches[1].label = Some("Old name".into());
    let tokyo = crate::settings::find_city("Tokyo", "Asia/Tokyo");
    app.pick(SearchMode::Change(before.id), tokyo.clone());
    let after = &app.settings.watches[1];
    assert_eq!(after.city, tokyo);
    assert_eq!(
        (after.id, &after.face, &after.label),
        (before.id, &before.face, &None)
    );
    assert_eq!(app.watches[1].title, "Tokyo");
    assert_eq!(app.settings.watches.len(), 9);
}

#[test]
fn day_labels_and_read_only_edits() {
    assert_eq!(day_word(2), "In 2 days");
    assert_eq!(day_word(-2), "2 days ago");
    let mut app = scene();
    app.read_only = true;
    let _ = app.update(Message::SetSize(WatchSize::Small));
    assert!(app.toast.unwrap().message.contains("temporary"));
}

#[test]
fn one_tick_per_redraw_then_sleep_between_beats() {
    use iced_core::window::RedrawRequest;
    use iced_runtime::user_interface::State;

    let mut renderer = renderer();
    let mut app = scene();
    let mut redraw = |app: &App, at| {
        let mut ui = UserInterface::build(
            app.view(),
            iced::Size::new(1400.0, 900.0),
            Default::default(),
            &mut renderer,
        );
        let mut messages = Vec::new();
        let (state, _) = ui.update(
            &[Event::Window(window::Event::RedrawRequested(at))],
            mouse::Cursor::Unavailable,
            &mut renderer,
            &mut iced_core::clipboard::Null,
            &mut messages,
        );
        let State::Updated { redraw_request, .. } = state else {
            panic!("stale UI")
        };
        (messages, redraw_request)
    };
    let at = app.last_frame + Duration::from_millis(16);
    let (mut messages, _) = redraw(&app, at);
    assert!(matches!(messages.as_slice(), [Message::Frame(t)] if *t == at));
    let _ = app.update(messages.pop().unwrap());
    let (messages, request) = redraw(&app, at);
    assert!(messages.is_empty());
    assert_eq!(request, RedrawRequest::NextFrame);
    app.watches.clear();
    app.home.reading.seconds = 0.05;
    let (messages, request) = redraw(&app, at);
    assert!(messages.is_empty());
    assert_eq!(request, RedrawRequest::At(at + Duration::from_millis(75)));
    assert_eq!(redraw(&app, at + Duration::from_millis(76)).0.len(), 1);
}

/// Generate an animated PNG from the actual escapement and drawing routines.
#[test]
#[ignore = "writes the README animation"]
fn render_tourbillon() {
    const SIDE: u32 = 420;
    const FPS: u16 = 24;
    let mut app = scene();
    let mut renderer = renderer();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/tourbillon.png");
    let file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let mut encoder = png::Encoder::new(file, SIDE * 2, SIDE);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_animated(2 * FPS as u32, 0).unwrap();
    encoder.set_frame_delay(1, FPS).unwrap();
    encoder.set_compression(png::Compression::Default);
    let mut writer = encoder.write_header().unwrap();
    let mut previous = Vec::new();
    for n in 0..2 * FPS {
        app.watches[1].reading.seconds = 7.0 + n as f64 / FPS as f64;
        let watch = &app.watches[1];
        let dial = WatchFace::<()> {
            kind: watch.face,
            tick: None,
            dial: &watch.dial,
            ctx: app.context(watch),
        };
        let side = SIDE as f32;
        let view = row![
            canvas(dial).width(side).height(side),
            canvas(crate::ui::Loupe(app.context(watch)))
                .width(side)
                .height(side),
        ];
        let mut ui = UserInterface::build(
            view,
            iced::Size::new(side * 2.0, side),
            Default::default(),
            &mut renderer,
        );
        ui.draw(
            &mut renderer,
            &app.theme(),
            &Default::default(),
            mouse::Cursor::Unavailable,
        );
        let pixels = renderer.screenshot(
            iced::Size::new(SIDE * 2, SIDE),
            1.0,
            app.palette().background,
        );
        if previous.is_empty() {
            writer.write_image_data(&pixels).unwrap();
        } else {
            // Encode only changed pixels over the previous frame.
            let mut delta = pixels.clone();
            for (next, old) in delta
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(previous.as_chunks::<4>().0)
            {
                if next == old {
                    next.fill(0);
                }
            }
            writer.set_blend_op(png::BlendOp::Over).unwrap();
            writer.write_image_data(&delta).unwrap();
        }
        previous = pixels;
    }
    writer.finish().unwrap();
}
