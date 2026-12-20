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
            matte: None,
            subsurface: None,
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

/// The messages one event produces with the pointer at `at`.
fn messages(app: &App, at: iced::Point, event: Event) -> Vec<Message> {
    let mut renderer = renderer();
    let mut ui = UserInterface::build(
        app.view(),
        iced::Size::new(1400.0, 900.0),
        Default::default(),
        &mut renderer,
    );
    let mut messages = Vec::new();
    let mut send = |event, messages: &mut Vec<Message>| {
        let _ = ui.update(
            &[event],
            mouse::Cursor::Available(at),
            &mut renderer,
            &mut iced_core::clipboard::Null,
            messages,
        );
    };
    if matches!(event, Event::Mouse(mouse::Event::ButtonReleased(_))) {
        let press = mouse::Event::ButtonPressed(mouse::Button::Left);
        send(Event::Mouse(press), &mut messages);
    }
    send(event, &mut messages);
    messages
}

fn run_frames(app: &mut App, from: Instant, seconds: u64) -> Instant {
    for n in 1..=seconds * 60 {
        let _ = app.update(Message::Frame(from + Duration::from_millis(n * 1000 / 60)));
    }
    from + Duration::from_secs(seconds)
}

#[test]
fn the_gear_opens_the_settings() {
    let click = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    let gear = iced::Point::new(1400.0 - 36.0 - 18.0, 39.0);
    let mut app = scene();
    let opened = messages(&app, gear, click.clone());
    assert!(matches!(opened.as_slice(), [Message::ToggleSettings]));
    let _ = app.update(Message::ToggleSettings);
    // Inside the panel nothing closes it; on a watch, the click only closes.
    assert!(messages(&app, iced::Point::new(1010.0, 90.0), click.clone()).is_empty());
    let outside = messages(&app, iced::Point::new(168.0, 250.0), click);
    assert!(matches!(outside.as_slice(), [Message::ToggleSettings]));
    let _ = app.update(Message::CloseSearch);
    assert!(!app.settings_open);
}

#[test]
fn a_hiding_menu_leaves_the_watches_in_place() {
    let mut app = scene();
    app.settings.auto_hide = true;
    let start = app.last_frame;
    let hidden_at = run_frames(&mut app, start, 5);
    assert!(!app.menu_sliding());
    // Nothing to click where the row was…
    let click = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    let gear = iced::Point::new(1400.0 - 36.0 - 18.0, 39.0);
    let found = messages(&app, gear, click.clone());
    assert!(!found.iter().any(|m| matches!(m, Message::ToggleSettings)));
    let hidden = render(&app, 1400, 900);
    // …until the pointer reaches the edge. Same instant: same hands.
    let _ = app.update(Message::Pointer(Some(3.0)));
    for _ in 0..20 {
        app.slide_menu(hidden_at, Duration::from_millis(16));
    }
    let found = messages(&app, gear, click);
    assert!(matches!(found.as_slice(), [Message::ToggleSettings]));
    let shown = render(&app, 1400, 900);
    let row = 80 * 1400 * 4;
    assert!(hidden.data()[..row] != shown.data()[..row]);
    assert!(hidden.data()[row..] == shown.data()[row..]);
}

#[test]
fn search_keeps_the_keyboard_when_a_toast_runs_out() {
    use iced_core::widget::operation::{Outcome, focusable};
    let mut renderer = renderer();
    let mut app = scene();
    app.warn_read_only();
    let _ = app.update(Message::OpenSearch(SearchMode::Add));
    let size = iced::Size::new(1400.0, 900.0);
    let mut ui = UserInterface::build(app.view(), size, Default::default(), &mut renderer);
    ui.operate(&renderer, &mut focusable::focus::<()>(search_input_id()));
    let cache = ui.into_cache();
    app.toast = None;
    let mut ui = UserInterface::build(app.view(), size, cache, &mut renderer);
    let mut count = focusable::count();
    ui.operate(
        &renderer,
        &mut iced_core::widget::operation::black_box(&mut count),
    );
    let Outcome::Some(count) = iced_core::widget::Operation::finish(&count) else {
        panic!("no outcome")
    };
    assert!(count.focused.is_some());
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

#[test]
fn look_sliders_redraw_the_dials_and_tolerate_bad_files() {
    let mut app = scene();
    let _ = render(&app, 700, 500);
    let _ = app.update(Message::SetMatte(0.6));
    let _ = app.update(Message::SetSubsurface(0.4));
    let ctx = app.context(&app.home);
    assert_eq!((ctx.matte, ctx.subsurface), (0.6, 0.4));
    // One watch takes its own levels; the rest keep the shared ones…
    let id = app.watches[2].id;
    let _ = app.update(Message::SetWatchMatte(id, 0.1));
    let _ = app.update(Message::SetWatchSubsurface(None, 0.9));
    assert_eq!(app.context(&app.watches[2]).matte, 0.1);
    assert_eq!(app.context(&app.watches[1]).matte, 0.6);
    assert_eq!(app.context(&app.home).subsurface, 0.9);
    // …and keeps them when the watches are rebuilt…
    app.rebuild();
    assert_eq!(app.context(&app.watches[2]).matte, 0.1);
    assert_eq!(app.context(&app.home).subsurface, 0.9);
    // …until the shared slider matches them all again.
    let _ = app.update(Message::SetMatte(0.3));
    assert_eq!(app.context(&app.watches[2]).matte, 0.3);
    assert_eq!(app.settings.watches[2].matte, None);
    // A hand-edited file may hold anything.
    app.settings.matte = f32::NAN;
    app.settings.home_subsurface = Some(7.0);
    app.rebuild();
    let ctx = app.context(&app.home);
    assert_eq!((ctx.matte, ctx.subsurface), (0.0, 1.0));
}

/// Renders with the GPU renderer, which the ray-traced watches need; None
/// where there is none.
fn render_on_gpu(app: &App, width: u32, height: u32) -> Option<tiny_skia::Pixmap> {
    let mut renderer = iced::futures::executor::block_on(iced::Renderer::new(
        iced::Font::DEFAULT,
        iced::Pixels(16.0),
        Some("wgpu"),
    ))?;
    {
        let mut system = iced_graphics::text::font_system().write().unwrap();
        for bytes in fonts::BUNDLED {
            system.load_font(std::borrow::Cow::Borrowed(bytes));
        }
    }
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
}

/// Ray tracing replaces the case and the dial's ground, and only those.
#[test]
#[ignore = "needs a GPU"]
fn ray_traced_watches_render_on_a_gpu() {
    let mut app = scene();
    app.gpu = true;
    let Some(vector) = render_on_gpu(&app, 1800, 890) else {
        return;
    };
    let _ = app.update(Message::SetRayTraced(true));
    let traced = render_on_gpu(&app, 1800, 890).unwrap();
    // Mean difference over one watch's square, by row and column.
    let differs = |row: usize, col: usize| {
        let mut error: u64 = 0;
        for y in 104 + row * 403..374 + row * 403 {
            let start = (y * 1800 + 93 + col * 336) * 4;
            let range = start..start + 270 * 4;
            error += vector.data()[range.clone()]
                .iter()
                .zip(&traced.data()[range])
                .map(|(a, b)| a.abs_diff(*b) as u64)
                .sum::<u64>();
        }
        error as f64 / (270.0 * 270.0 * 3.0)
    };
    assert!(differs(0, 0) > 1.0, "Émail is traced");
    assert!(differs(0, 0) < 30.0, "and still the same watch");
    assert!(differs(1, 1) > 1.0, "Octogone's bezel is traced");
    assert!(differs(1, 4) > 1.0, "and so is Plongeur's");
    assert!(differs(1, 1) < 30.0 && differs(1, 4) < 30.0);
    // A photographed room is another look again.
    let _ = app.update(Message::SetRoom(traced::Room::Octabox));
    let mapped = render_on_gpu(&app, 1800, 890).unwrap();
    assert!(mapped.data() != traced.data());
}

/// Without a GPU the setting does nothing: the faces draw their own cases.
#[test]
fn ray_tracing_needs_a_gpu() {
    let mut app = scene();
    assert!(!app.gpu);
    let before = render(&app, 1800, 890);
    let _ = app.update(Message::SetRayTraced(true));
    assert!(!app.context(&app.home).traced);
    assert!(app.traced_scene(&app.home).is_none());
    assert!(before.data() == render(&app, 1800, 890).data());
    // With one, the round faces hand over their cases.
    app.gpu = true;
    assert!(app.context(&app.home).traced);
    assert!(app.traced_scene(&app.home).is_some());
    assert_eq!(app.room(), traced::Room::Studio);
    let _ = app.update(Message::SetRoom(traced::Room::Octabox));
    assert_eq!(app.settings.room, "octabox");
    let octogone = app.watches.iter().find(|w| w.face == FaceKind::Octogone);
    assert!(app.traced_scene(octogone.unwrap()).is_some());
}

#[test]
fn a_reset_can_be_undone() {
    let mut app = scene();
    let _ = app.update(Message::SetTheme(ThemeKind::Ivory));
    let _ = app.update(Message::SetMatte(0.9));
    let _ = app.update(Message::SetWatchCase(app.watches[0].id, CaseMetal::Gold));
    let before = app.settings.clone();
    let _ = app.update(Message::ResetSettings);
    assert_eq!(app.settings.theme, "graphite");
    assert_eq!(app.context(&app.watches[1]).matte, 0.4);
    // The clocks, and the look each was given on its own, stay.
    assert_eq!(app.settings.watches, before.watches);
    assert_eq!(app.watches[0].case, CaseMetal::Gold);
    assert_eq!(app.toast.as_ref().unwrap().message, "Settings reset");
    let _ = app.update(Message::Undo);
    assert!(app.settings == before);
    assert_eq!(app.context(&app.watches[1]).matte, 0.9);
}

#[test]
fn essential_actions_survive_expanded_menu_resizes() {
    let mut app = scene();
    app.settings.full_menu = true;
    let mut renderer = renderer();
    for opacity in [false, true] {
        app.see_through = opacity;
        for width in [340., 900., 1200., 1320., 1400., 1640., 1800., 1920.] {
            let mut ui = UserInterface::build(
                app.view(),
                iced::Size::new(width, 600.),
                Default::default(),
                &mut renderer,
            );
            let right = width - if width < 380. { 12. } else { 36. };
            for (x, gear) in [(right - 18., true), (right - 110., false)] {
                let mut messages = Vec::new();
                let _ = ui.update(
                    &[
                        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                    ],
                    mouse::Cursor::Available(iced::Point::new(x, 39.)),
                    &mut renderer,
                    &mut iced_core::clipboard::Null,
                    &mut messages,
                );
                assert!(
                    messages.iter().any(|m| if gear {
                        matches!(m, Message::ToggleSettings)
                    } else {
                        matches!(m, Message::OpenSearch(SearchMode::Add))
                    }),
                    "width {width}, opacity {opacity}, gear {gear}, {messages:?}"
                );
            }
        }
    }
}

#[test]
fn arrow_wrap_scrolls_the_eighth_result_into_view() {
    use iced::futures::{StreamExt, executor::block_on};
    let mut app = scene();
    let _ = app.update(Message::OpenSearch(SearchMode::Change(1)));
    let _ = app.update(Message::Query("San".into()));
    let task = app.update(Message::SearchMove(-1));
    let mut stream = iced_runtime::task::into_stream(task).unwrap();
    let Some(iced_runtime::Action::Widget(mut scroll)) = block_on(stream.next()) else {
        panic!("no scroll")
    };
    let mut renderer = renderer();
    let mut ui = UserInterface::build(
        app.view(),
        iced::Size::new(820., 600.),
        Default::default(),
        &mut renderer,
    );
    ui.operate(&renderer, scroll.as_mut());
    let mut messages = Vec::new();
    let _ = ui.update(
        &[
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ],
        mouse::Cursor::Available(iced::Point::new(315., 438.)),
        &mut renderer,
        &mut iced_core::clipboard::Null,
        &mut messages,
    );
    assert!(
        matches!(messages.as_slice(), [Message::Pick(7)]),
        "{messages:?}"
    );
    drop(ui);
    let _ = app.update(Message::SearchSubmit);
    assert_eq!(app.watches[0].title, "San Diego");
}

#[test]
fn undo_preserves_later_edits_and_restores_one_slider_gesture() {
    let mut app = scene();
    let _ = app.update(Message::SetTheme(ThemeKind::Ivory));
    let _ = app.update(Message::ResetSettings);
    let _ = app.update(Message::SetWatchCase(Some(1), CaseMetal::Gold));
    let _ = app.update(Message::Undo);
    assert_eq!(app.settings.theme, "ivory");
    assert_eq!(app.watches[0].case, CaseMetal::Gold);
    let _ = app.update(Message::SetWatchMatte(Some(2), 0.8));
    let _ = app.update(Message::SetMatte(0.1));
    let _ = app.update(Message::SetMatte(0.2));
    let _ = app.update(Message::LookChosen);
    let _ = app.update(Message::SetWatchMatte(Some(1), 0.6));
    let _ = app.update(Message::Undo);
    assert_eq!(app.home.matte, 0.4);
    assert_eq!(app.watches[0].matte, 0.6);
    assert_eq!(app.watches[1].matte, 0.8);
    let _ = app.update(Message::SetGlobalFace(FaceKind::Nuit));
    let _ = app.update(Message::SetWatchFace(Some(2), FaceKind::Bauhaus));
    let _ = app.update(Message::Undo);
    assert_eq!(app.watches[0].face, FaceKind::Guilloche);
    assert_eq!(app.watches[1].face, FaceKind::Bauhaus);
}

#[test]
fn case_picker_edits_only_the_target_and_can_cancel() {
    let mut app = scene();
    let _ = app.update(Message::SetWatchCase(Some(1), CaseMetal::MidnightBlue));
    let _ = app.update(Message::Edit(1));
    let before = app.settings.clone();
    let open = Message::OpenCasePicker(CaseTarget::Watch(Some(1)));
    let _ = app.update(open.clone());
    assert_eq!(
        app.case_picker.as_ref().unwrap().preview_case().id(),
        "#192E52"
    );
    let _ = app.update(Message::PickHue(0.5));
    let _ = app.update(Message::PickTone(1., 1.));
    let _ = app.update(Message::StepEditor(1));
    assert_eq!(app.editing, Some(1));
    assert_eq!(
        app.case_picker.as_ref().unwrap().preview_case().id(),
        "#00FFFF"
    );
    assert_eq!(app.context(&app.home).case, None);
    assert_eq!(app.settings, before);
    let _ = app.update(Message::CloseSearch);
    assert_eq!(app.editing, Some(1));
    assert_eq!(app.settings, before);
    assert_eq!(
        app.context(&app.watches[0]).case,
        CaseMetal::MidnightBlue.metal()
    );
    let _ = app.update(open);
    let _ = app.update(Message::CaseHex("#bad".into()));
    let _ = app.update(Message::ApplyCase);
    assert!(app.case_picker.is_some());
    assert_eq!(app.settings, before);
    let _ = app.update(Message::CaseHex("ace012".into()));
    let _ = app.update(Message::ApplyCase);
    assert_eq!(app.settings.watches[0].case.as_deref(), Some("#ACE012"));
    assert!(app.case_picker.is_none());
    let _ = app.update(Message::Done);
    let _ = app.update(Message::SetHoverMenu(true));
    let saved = app.settings.clone();
    let _ = app.update(Message::OpenCasePicker(CaseTarget::All));
    let _ = app.update(Message::CaseHex("#0C2266".into()));
    let _ = app.update(Message::ApplyCase);
    assert_eq!(app.settings.case, "#0C2266");
    assert!(app.watches.iter().all(|w| w.case == app.home.case));
    let _ = app.update(Message::Undo);
    assert_eq!(app.settings, saved);
    assert_eq!(
        ron::from_str::<Settings>(&ron::to_string(&saved).unwrap()).unwrap(),
        saved
    );
}

#[test]
fn hover_menu_opens_picker_and_modal_owns_the_clicks() {
    let mut app = scene();
    let click = |app: &App, x, y| {
        messages(
            app,
            iced::Point::new(x, y),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        )
    };
    let _ = app.update(Message::SetSize(WatchSize::Small));
    let _ = app.update(Message::SetHoverMenu(true));
    let _ = app.update(Message::DragOver(None));
    app.last_frame += HOVER_DELAY;
    // The "+" ends the row of case dots. Where that is depends on how the
    // system's fonts set the caption and the chips, so look for it: from
    // below, to reach it before the face list, which would open over it.
    let open = {
        let mut renderer = renderer();
        let mut ui = UserInterface::build(
            app.view(),
            iced::Size::new(1400.0, 900.0),
            Default::default(),
            &mut renderer,
        );
        let points = (20..90)
            .rev()
            .flat_map(|y| (5..175).map(move |x| iced::Point::new(x as f32 * 4., y as f32 * 4.)));
        let mut found = Vec::new();
        for at in points {
            let mut messages = Vec::new();
            let _ = ui.update(
                &[
                    Event::Mouse(mouse::Event::CursorMoved { position: at }),
                    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                ],
                mouse::Cursor::Available(at),
                &mut renderer,
                &mut iced_core::clipboard::Null,
                &mut messages,
            );
            messages.retain(|m| matches!(m, Message::OpenCasePicker(CaseTarget::Watch(None))));
            if !messages.is_empty() {
                found = messages;
                break;
            }
        }
        found
    };
    assert!(
        open.iter()
            .any(|m| matches!(m, Message::OpenCasePicker(CaseTarget::Watch(None)))),
        "{open:?}"
    );
    for m in open {
        let _ = app.update(m);
    }
    for (x, y) in [(915., 511.), (995., 390.), (1040., 594.)] {
        let events = click(&app, x, y);
        assert!(
            matches!(
                events.as_slice(),
                [Message::PickHue(_) | Message::PickTone(_, _) | Message::ApplyCase]
            ),
            "{events:?}"
        );
        for m in events {
            let _ = app.update(m);
        }
    }
    assert!(matches!(app.home.case, CaseMetal::Custom(_)));
    assert!(app.editing.is_none());
    assert_eq!(app.watches[0].case, CaseMetal::Original);
}

fn midnight_picker() -> App {
    let mut app = scene();
    let _ = app.update(Message::SetTheme(ThemeKind::Ivory));
    let _ = app.update(Message::SetWatchCase(None, CaseMetal::MidnightBlue));
    let _ = app.update(Message::Edit(0));
    let _ = app.update(Message::OpenCasePicker(CaseTarget::Watch(None)));
    app
}

#[test]
fn midnight_case_preview() {
    let mut app = midnight_picker();
    let blue = render(&app, 900, 510);
    if std::env::var_os("FUSEAU_UPDATE_SNAPSHOTS").as_deref() == Some(std::ffi::OsStr::new("1")) {
        blue.save_png(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/case-picker.png"))
            .unwrap();
    }
    let _ = app.update(Message::CaseHex("#BF4508".into()));
    let orange = render(&app, 900, 510);
    let cool = blue.pixel(458, 255).unwrap();
    let warm = orange.pixel(458, 255).unwrap();
    assert!(cool.blue() > cool.red() && warm.red() > warm.blue());
    assert_eq!(blue.pixel(283, 160), orange.pixel(283, 160));
    let _ = render(&app, 340, 360);
}

#[test]
#[ignore = "needs a GPU"]
fn traced_case_picker_previews_the_finish() {
    let mut app = midnight_picker();
    app.gpu = true;
    app.settings.ray_traced = true;
    let Some(blue) = render_on_gpu(&app, 900, 510) else {
        return;
    };
    let _ = app.update(Message::CaseHex("#BF4508".into()));
    let orange = render_on_gpu(&app, 900, 510).unwrap();
    // The right edge of the preview case. The watch behind the dialog
    // must keep its own shader uniforms until the user commits the color.
    let cool = blue.pixel(458, 255).unwrap();
    let warm = orange.pixel(458, 255).unwrap();
    assert!(cool.blue() > cool.red() && warm.red() > warm.blue());
    assert_eq!(app.home.case, CaseMetal::MidnightBlue);
}

#[test]
fn enter_finishes_only_the_editor() {
    let enter = |status, repeat| {
        on_event(
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::Enter),
                modified_key: Key::Named(Named::Enter),
                physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Enter),
                location: keyboard::Location::Standard,
                modifiers: keyboard::Modifiers::empty(),
                text: None,
                repeat,
            }),
            status,
            window::Id::unique(),
        )
    };
    assert!(enter(event::Status::Captured, false).is_none());
    assert!(enter(event::Status::Ignored, true).is_none());
    let done = enter(event::Status::Ignored, false).unwrap();
    assert!(matches!(done, Message::Done));
    let mut app = midnight_picker();
    let _ = app.update(done.clone());
    assert_eq!(app.editing, Some(0));
    let _ = app.update(Message::ApplyCase);
    let _ = app.update(Message::OpenSearch(SearchMode::Home));
    let _ = app.update(done.clone());
    assert_eq!(app.editing, Some(0));
    let _ = app.update(Message::CloseSearch);
    let _ = app.update(done);
    assert!(app.editing.is_none());
}

#[test]
fn editor_done_stays_visible_below_scrolling_controls() {
    let mut app = scene();
    let _ = app.update(Message::Edit(2));
    let mut renderer = renderer();
    for (width, height, x, y) in [
        (1234, 845, 883., 713.),
        (340, 360, 170., 322.),
        (380, 600, 190., 554.),
    ] {
        let mut ui = UserInterface::build(
            app.view(),
            iced::Size::new(width as f32, height as f32),
            Default::default(),
            &mut renderer,
        );
        let mut messages = Vec::new();
        let _ = ui.update(
            &[Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Lines { x: 0., y: -12. },
            })],
            mouse::Cursor::Available(iced::Point::new(x, y - 80.)),
            &mut renderer,
            &mut iced_core::clipboard::Null,
            &mut messages,
        );
        let _ = ui.update(
            &[
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            ],
            mouse::Cursor::Available(iced::Point::new(x, y)),
            &mut renderer,
            &mut iced_core::clipboard::Null,
            &mut messages,
        );
        assert!(
            messages.iter().any(|m| matches!(m, Message::Done)),
            "{width}x{height}: {messages:?}"
        );
    }
}

#[test]
fn editor_follows_reorder_and_escape_closes_one_layer() {
    let mut app = scene();
    let _ = app.update(Message::EditCurrent);
    let _ = app.update(Message::StepEditor(1));
    let _ = app.update(Message::Move(1, 1));
    assert_eq!(app.editing, Some(2));
    let _ = app.update(Message::OpenSearch(SearchMode::Change(1)));
    let _ = app.update(Message::CloseSearch);
    assert_eq!(app.editing, Some(2));
    let _ = app.update(Message::SetWatchDial(Some(1), DialColor::Black));
    let _ = app.update(Message::ImproveContrast(Some(1)));
    assert_eq!(app.watches[1].hands, Finish::Gold);
    let _ = render(&app, 380, 600);
    let _ = render(&app, 1024, 740);
    let _ = app.update(Message::CloseSearch);
    assert_eq!(app.editing, None);
}

#[test]
fn touch_release_and_cancel_end_drags() {
    use iced::touch;
    let mut app = scene();
    let position = iced::Point::new(532., 240.);
    let id = touch::Finger(1);
    for end in [
        touch::Event::FingerLost { id, position },
        touch::Event::FingerLifted { id, position },
    ] {
        for event in messages(
            &app,
            position,
            Event::Touch(touch::Event::FingerPressed { id, position }),
        ) {
            let _ = app.update(event);
        }
        assert!(app.drag.is_some());
        let _ = app.update(Message::DragOver(Some(2)));
        let _ = app.update(
            on_event(
                Event::Touch(end),
                event::Status::Ignored,
                window::Id::unique(),
            )
            .unwrap(),
        );
        assert!(app.drag.is_none());
        assert_eq!(
            app.watches[0].id,
            Some(if matches!(end, touch::Event::FingerLost { .. }) {
                1
            } else {
                2
            })
        );
    }
}

#[test]
fn fallback_draws_a_complete_case_despite_a_gpu_preference() {
    let mut app = scene();
    let original = render(&app, 380, 600);
    app.gpu = true;
    let _ = app.update(Message::SetRayTraced(true));
    assert!(original.data() == render(&app, 380, 600).data());
}

#[test]
#[ignore = "needs a GPU"]
fn narrow_traced_case_stays_round() {
    let mut app = scene();
    app.gpu = true;
    app.settings.ray_traced = true;
    app.settings.size = WatchSize::Large;
    let Some(image) = render_on_gpu(&app, 380, 620) else {
        return;
    };
    // The bronze case is warmer than the background. Measure its bounds
    // through the centre of the first watch, above the caption.
    let bronze = |x, y| {
        let pixel = image.pixel(x, y).unwrap();
        pixel.red().saturating_sub(pixel.blue()) > 18
    };
    let xs: Vec<_> = (0..380).filter(|&x| bronze(x, 239)).collect();
    let ys: Vec<_> = (85..400).filter(|&y| bronze(190, y)).collect();
    let width = xs.last().unwrap() - xs.first().unwrap();
    let height = ys.last().unwrap() - ys.first().unwrap();
    assert!(
        width > 260 && width.abs_diff(height) <= 3,
        "{width} by {height}"
    );
}

#[test]
fn hands_lettering_and_dial_take_custom_colours() {
    let mut app = scene();
    let _ = app.update(Message::Edit(1));
    for (part, hex) in [
        (Part::Hands, "#D2691E"),
        (Part::Lettering, "#F0E0A0"),
        (Part::Dial, "#0B4A45"),
    ] {
        let _ = app.update(Message::OpenColorPicker(part, Some(1)));
        // Escape leaves the watch as it was.
        let _ = app.update(Message::PickHue(0.9));
        let _ = app.update(Message::CloseSearch);
        assert!(app.case_picker.is_none());
        let _ = app.update(Message::OpenColorPicker(part, Some(1)));
        let _ = app.update(Message::CaseHex(hex.into()));
        let _ = app.update(Message::ApplyCase);
        assert!(app.case_picker.is_none() && app.editing == Some(1));
    }
    let w = &app.watches[0];
    assert_eq!(w.hands, Finish::Custom([0xD2, 0x69, 0x1E]));
    assert_eq!(w.lettering, Finish::Custom([0xF0, 0xE0, 0xA0]));
    assert_eq!(w.dial_color, DialColor::Custom([0x0B, 0x4A, 0x45]));
    assert_eq!(w.case, CaseMetal::Original);
    // Only that watch, and it is what the settings file keeps.
    assert_eq!(app.watches[1].hands, Finish::Original);
    assert_eq!(app.settings.watches[0].dial.as_deref(), Some("#0B4A45"));
    let again = App::from_settings(
        SmoothClock::new(),
        "2026-05-18T17:09:37Z".parse().unwrap(),
        TimeZone::get("America/Los_Angeles").unwrap(),
        app.settings.clone(),
        false,
    );
    assert_eq!(
        again.watches[0].lettering,
        Finish::Custom([0xF0, 0xE0, 0xA0])
    );
    // Reopening starts from the colour it has.
    let _ = app.update(Message::OpenColorPicker(Part::Dial, Some(1)));
    assert_eq!(
        app.case_picker.as_ref().unwrap().preview(),
        [0x0B, 0x4A, 0x45]
    );
}
