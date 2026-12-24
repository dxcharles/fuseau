//! Headless renders use the same view and bundled fonts as the desktop app.
use super::*;
use iced_core::renderer::Headless;
use iced_runtime::UserInterface;
use std::path::Path;

mod performance;
mod smoothing;
mod title_bar_tests;

pub(super) fn scene() -> App {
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
            roulette: false,
            matte: None,
            subsurface: None,
            hand_weight: None,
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
    load_fonts();
    renderer
}

fn load_fonts() {
    let mut system = iced_graphics::text::font_system().write().unwrap();
    for bytes in fonts::BUNDLED {
        system.load_font(std::borrow::Cow::Borrowed(bytes));
    }
}

fn render(app: &App, width: u32, height: u32) -> tiny_skia::Pixmap {
    render_on(app, width, height, app.palette().background)
}

fn render_on(app: &App, width: u32, height: u32, background: Color) -> tiny_skia::Pixmap {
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
    let pixels = renderer.screenshot(iced::Size::new(width, height), 1.0, background);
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
    // The tourbillon in the scene is paced, not drawn at every refresh.
    assert!(app.frame_due > at);
    assert_eq!(request, RedrawRequest::At(app.frame_due));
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

/// The foot of the panel leads to Fuseau's releases, and to a newer release
/// once one is known. Turning the check off forgets it.
#[test]
fn the_settings_link_to_github_and_a_newer_release() {
    let pages = |app: &App| {
        let mut pages = Vec::new();
        // Text heights differ between systems: look down the columns the
        // link and the button are in.
        for x in [1088., 1100., 1320.] {
            for y in 150..225 {
                let at = iced::Point::new(x, y as f32 * 4.);
                let click = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
                for message in messages(app, at, click) {
                    if let Message::Open(page) = message
                        && !pages.contains(&page)
                    {
                        pages.push(page);
                    }
                }
            }
        }
        pages
    };
    let mut app = scene();
    let _ = app.update(Message::ToggleSettings);
    assert_eq!(pages(&app), [crate::update::RELEASES]);
    // Tests never ask the network, however long they run.
    let start = app.last_frame;
    run_frames(&mut app, start, 1);
    assert_eq!((app.update, app.update_due), (None, None));
    let newer = crate::update::Version::current().next();
    let newer = crate::update::Answer::Newer(newer);
    let _ = app.update(Message::Released(newer));
    // On Linux the panel has one more setting, and the notice pushes its
    // foot out of this window: look for the notice alone.
    assert!(pages(&app).contains(&crate::update::LATEST));
    if std::env::var_os("FUSEAU_UPDATE_SNAPSHOTS").as_deref() == Some(std::ffi::OsStr::new("1")) {
        render(&app, 1400, 900)
            .save_png("target/settings-update.png")
            .unwrap();
    }
    let _ = app.update(Message::SetCheckUpdates(false));
    assert_eq!(
        (app.update, pages(&app)),
        (None, vec![crate::update::RELEASES])
    );
    // An answer already on its way is dropped too.
    let _ = app.update(Message::Released(newer));
    assert_eq!(app.update, None);
    let _ = app.update(Message::ResetSettings);
    assert!(app.settings.check_updates);
}

/// Check now asks at once, daily check or not, and says what came of it
/// until the settings are next opened.
#[test]
fn check_now_reports_what_it_finds() {
    use crate::update::Answer;
    let mut app = scene();
    let _ = app.update(Message::ToggleSettings);
    // The button is in the panel, left of the switch.
    let click = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    let found = (1100..1340).step_by(6).any(|x| {
        (150..225).any(|y| {
            let at = iced::Point::new(x as f32, y as f32 * 4.);
            messages(&app, at, click.clone())
                .iter()
                .any(|m| matches!(m, Message::CheckNow))
        })
    });
    assert!(found);
    let _ = app.update(Message::SetCheckUpdates(false));
    let _ = app.update(Message::CheckNow);
    assert_eq!(app.asked, Asked::Asking);
    // The day until the next daily check starts over.
    assert!(app.update_due.is_some());
    let _ = app.update(Message::Released(Answer::Silent));
    assert_eq!((app.asked, app.update), (Asked::Silent, None));
    let _ = app.update(Message::CheckNow);
    let _ = app.update(Message::Released(Answer::Current));
    assert_eq!((app.asked, app.update), (Asked::Current, None));
    // Unasked, with the daily check off, an answer changes nothing.
    let newer = crate::update::Version::current().next();
    let _ = app.update(Message::Released(Answer::Newer(newer)));
    assert_eq!((app.asked, app.update), (Asked::Current, None));
    let _ = app.update(Message::CheckNow);
    let _ = app.update(Message::Released(Answer::Newer(newer)));
    assert_eq!((app.asked, app.update), (Asked::Not, Some(newer)));
    // No answer leaves the release already found; a later one withdraws it.
    let _ = app.update(Message::CheckNow);
    let _ = app.update(Message::Released(Answer::Silent));
    assert_eq!((app.asked, app.update), (Asked::Silent, Some(newer)));
    // Closing the settings puts the report away, but not a check under way.
    let _ = app.update(Message::ToggleSettings);
    assert_eq!((app.asked, app.update), (Asked::Not, Some(newer)));
    let _ = app.update(Message::CheckNow);
    let _ = app.update(Message::ToggleSettings);
    assert_eq!(app.asked, Asked::Asking);
    let _ = app.update(Message::Released(Answer::Current));
    assert_eq!((app.asked, app.update), (Asked::Current, None));
}

#[test]
fn gear_lighting_slider_only_changes_ray_traced_light() {
    let mut app = scene();
    app.gpu = true;
    app.see_through = true;
    let _ = app.update(Message::SetWatchMatte(None, 0.8));
    let _ = app.update(Message::SetWatchSubsurface(Some(1), 0.3));
    let _ = app.update(Message::ToggleSettings);
    // Text heights differ between systems, so look down the sliders'
    // column for the row instead of trusting one pixel.
    let slider = |app: &App| {
        (100..200)
            .map(|y| {
                messages(
                    app,
                    iced::Point::new(1301., y as f32 * 4.),
                    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                )
            })
            .find(|found| {
                found
                    .iter()
                    .any(|m| matches!(m, Message::SetLightingSoftness(_)))
            })
            .unwrap_or_default()
    };
    assert!(slider(&app).is_empty());
    let _ = app.update(Message::SetRayTraced(true));
    assert_eq!(app.context(&app.home).lighting().softness, 0.5);
    let clicked = slider(&app);
    assert!(
        matches!(
            clicked.as_slice(),
            [Message::SetLightingSoftness(_), Message::LookChosen]
        ),
        "{clicked:?}"
    );
    for message in clicked {
        let _ = app.update(message);
    }
    let amount = app.settings.lighting_softness;
    assert!((amount - 0.75).abs() < 0.02, "slider value {amount}");
    let _ = app.update(Message::SetRoom(traced::Room::Cyclorama));
    assert_eq!(app.context(&app.home).lighting().softness, amount);
    assert_eq!(app.context(&app.watches[0]).lighting().softness, amount);
    assert_eq!(app.settings.home_matte, Some(0.8));
    assert_eq!(app.settings.watches[0].subsurface, Some(0.3));
    let _ = app.update(Message::SetRayTraced(false));
    assert_eq!(
        app.context(&app.home).lighting(),
        traced::Lighting::default()
    );
    assert_eq!(app.settings.lighting_softness, amount);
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
    // Hand thickness follows the same rules.
    let _ = app.update(Message::SetHandWeight(0.5));
    let _ = app.update(Message::SetWatchHandWeight(id, 0.2));
    app.rebuild();
    assert_eq!(app.context(&app.watches[2]).hand_weight, 0.2);
    assert_eq!(app.context(&app.home).hand_weight, 0.5);
    let _ = app.update(Message::SetHandWeight(0.7));
    assert_eq!(app.context(&app.watches[2]).hand_weight, 0.7);
    assert_eq!(app.settings.watches[2].hand_weight, None);
    // A hand-edited file may hold anything.
    app.settings.hand_weight = 9.0;
    app.settings.home_hand_weight = Some(f32::NAN);
    app.settings.matte = f32::NAN;
    app.settings.lighting_softness = f32::NAN;
    app.settings.home_subsurface = Some(7.0);
    app.rebuild();
    let ctx = app.context(&app.home);
    assert_eq!((ctx.matte, ctx.subsurface), (0.0, 1.0));
    assert_eq!(ctx.lighting.softness, 0.0);
    assert_eq!(ctx.hand_weight, 0.0);
    assert_eq!(app.context(&app.watches[0]).hand_weight, MAX_HAND_WEIGHT);
}

/// Pixels that differ between two renders, within one rectangle.
fn changed(a: &tiny_skia::Pixmap, b: &tiny_skia::Pixmap, x: u32, y: u32, w: u32, h: u32) -> usize {
    (y..y + h)
        .flat_map(|y| (x..x + w).map(move |x| (x, y)))
        .filter(|&(x, y)| a.pixel(x, y) != b.pixel(x, y))
        .count()
}

/// At 0% the hands are as designed, to the pixel. Above it every face in
/// the gallery draws bolder hands, and nothing but its hands.
#[test]
fn hand_thickness_changes_only_the_hands_of_every_face() {
    let mut app = scene();
    let designed = render(&app, 1800, 890);
    let _ = app.update(Message::SetHandWeight(0.0));
    assert_eq!(
        changed(&designed, &render(&app, 1800, 890), 0, 0, 1800, 890),
        0
    );
    let _ = app.update(Message::SetHandWeight(MAX_HAND_WEIGHT));
    let bold = render(&app, 1800, 890);
    for row in 0..2 {
        for col in 0..5 {
            let n = changed(&designed, &bold, 93 + col * 336, 104 + row * 403, 270, 270);
            // A dial is some 73,000 pixels.
            assert!((40..6000).contains(&n), "dial ({row}, {col}): {n} pixels");
        }
    }
}

/// Where the window comes to rest, and how large, is kept for the next
/// launch.
#[test]
fn a_moved_or_resized_window_is_remembered() {
    let mut app = scene();
    let kept = |app: &App| (app.settings.window, app.settings.corner());
    assert_eq!(kept(&app), (None, None));
    let id = window::Id::unique();
    // The events of a drag only say that there is something to look at…
    let _ = app.update(Message::WindowMoved(id, false));
    let _ = app.update(Message::WindowMoved(id, true));
    assert_eq!(kept(&app), (None, None));
    // …once it has paused, and not again until the next one.
    let due = app.window_save.unwrap();
    let _ = app.update(Message::Frame(due - Duration::from_millis(1)));
    assert!(app.window_save.is_some());
    let _ = app.update(Message::Frame(due));
    assert!(app.window_save.is_none());
    // What the window then says of itself is what is kept.
    let seen = crate::placement::Seen {
        corner: Some((4100.0, 120.0)),
        size: (1000.0, 700.0),
        scale: 1.25,
        maximized: false,
        away: false,
    };
    let _ = app.update(Message::WindowSeen(seen));
    let corner = crate::settings::Corner {
        x: 4100.0,
        y: 120.0,
        scale: 1.25,
    };
    assert_eq!(kept(&app), (Some((1000.0, 700.0)), Some(corner)));
    // Minimized, Windows parks it off the desktop: nothing to remember.
    let _ = app.update(Message::WindowSeen(crate::placement::Seen {
        corner: Some((-32000.0, -32000.0)),
        size: (0.0, 0.0),
        away: true,
        ..seen
    }));
    assert_eq!(kept(&app), (Some((1000.0, 700.0)), Some(corner)));
}

/// Astronomique's seconds needle tapers to a third of a pixel at the
/// small size. The slider makes it paint more of the dial.
#[test]
fn hand_thickness_shows_the_astronomique_seconds_needle() {
    let mut app = astronomical_scene();
    app.settings.size = WatchSize::Small;
    let designed = render(&app, 900, 400);
    let _ = app.update(Message::SetWatchHandWeight(None, MAX_HAND_WEIGHT));
    let bold = render(&app, 900, 400);
    assert!(changed(&designed, &bold, 0, 0, 300, 400) > 40);
    // The other two watches keep their own level.
    assert_eq!(changed(&designed, &bold, 300, 0, 600, 400), 0);
}

/// Monday 1 January 2029 releases both retrograde hands, the month
/// disc and the leap-year disc together. Check the change at small size.
#[test]
fn grande_midnight_returns_both_hands_and_reseats_the_calendar() {
    let mut app = scene();
    app.home.face = FaceKind::Grande;
    app.settings.size = WatchSize::Small;
    app.watches.clear();
    let mut renderer = renderer();
    let mut frames = Vec::new();
    let mut keys = Vec::new();
    let size = iced::Size::new(230.0, 230.0);
    for elapsed in [0.0, 0.115, 0.3799, 0.38] {
        let rd = &mut app.home.reading;
        rd.date = jiff::civil::date(2029, 1, 1);
        rd.hour = 0;
        rd.minute = 0;
        rd.seconds = elapsed;
        let key = FaceKind::Grande.dial_key(rd, app.moon_age, false);
        if keys.last() != Some(&key) {
            app.home.dial.clear();
        }
        keys.push(key);
        let mut ui = UserInterface::build(
            app.face_view(&app.home, 230.0, false, None),
            size,
            Default::default(),
            &mut renderer,
        );
        ui.draw(
            &mut renderer,
            &app.theme(),
            &Default::default(),
            mouse::Cursor::Unavailable,
        );
        frames.push(renderer.screenshot(iced::Size::new(230, 230), 1.0, app.palette().background));
    }
    assert_eq!(keys[0], keys[1]);
    assert_eq!(keys[1], keys[2]);
    assert_ne!(keys[2], keys[3]);
    // Each hand and each aperture must move during the stroke. When
    // the dial goes back into the cache, neither hand should jump.
    for x in [75, 155] {
        let diff = |a: usize, b: usize, top: usize, height: usize| {
            (top..top + height)
                .map(|y| {
                    let left = (y * 230 + x - 9) * 4;
                    frames[a][left..left + 72]
                        .iter()
                        .zip(&frames[b][left..left + 72])
                        .map(|(a, b)| a.abs_diff(*b) as usize)
                        .sum::<usize>()
                })
                .sum::<usize>()
        };
        assert!(diff(0, 1, 105, 19) > 300);
        assert!(diff(0, 1, 126, 7) > 300);
        assert!(diff(2, 3, 105, 19) < 150);
    }
}

/// Renders with the GPU renderer, which the ray-traced watches need; None
/// where there is none.
fn render_on_gpu(app: &App, width: u32, height: u32) -> Option<tiny_skia::Pixmap> {
    render_gpu_view(app, app.view(), width, height)
}

fn gpu_renderer() -> Option<iced::Renderer> {
    let renderer = iced::futures::executor::block_on(iced::Renderer::new(
        iced::Font::DEFAULT,
        iced::Pixels(16.0),
        Some("wgpu"),
    ))?;
    load_fonts();
    Some(renderer)
}

fn render_gpu_view<'a>(
    app: &'a App,
    view: Element<'a, Message>,
    width: u32,
    height: u32,
) -> Option<tiny_skia::Pixmap> {
    let mut renderer = gpu_renderer()?;
    let mut ui = UserInterface::build(
        view,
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

fn astronomical_scene() -> App {
    let mut settings = scene().settings;
    settings.home_face = Some(FaceKind::Astronomique.id().into());
    settings
        .watches
        .retain(|w| matches!(w.city.name.as_str(), "Chennai" | "Sydney"));
    for w in &mut settings.watches {
        w.face = settings.home_face.clone();
    }
    settings.watches[0].case = Some("platinum".into());
    settings.watches[1].case = Some("rose-gold".into());
    App::from_settings(
        SmoothClock::new(),
        "2026-12-20T18:08:36Z".parse().unwrap(),
        TimeZone::get("America/Los_Angeles").unwrap(),
        settings,
        false,
    )
}

#[test]
#[ignore = "needs a GPU"]
fn traced_astronomique() {
    let mut app = astronomical_scene();
    app.gpu = true;
    app.settings.ray_traced = true;
    let view = row![
        app.watch_view(&app.home, 500.0, false),
        app.watch_view(&app.watches[0], 500.0, false),
        app.watch_view(&app.watches[1], 500.0, false)
    ];
    let Some(image) = render_gpu_view(&app, view.into(), 1500, 590) else {
        return;
    };
    if std::env::var_os("FUSEAU_UPDATE_SNAPSHOTS").as_deref() == Some(std::ffi::OsStr::new("1")) {
        image
            .save_png(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/astronomique.png"))
            .unwrap();
    }
    // 06:00 is before sunrise in Seattle but after it in Sydney.
    let morning = |x| image.pixel(x, 250).unwrap();
    assert!(morning(87).blue() > morning(87).red());
    assert!(morning(1087).red() > morning(1087).blue());
}

#[test]
fn astronomique_follows_city_and_zone_selection() {
    let mut app = astronomical_scene();
    let seattle = app.home.solar_day().unwrap().minutes;
    let chennai = app.watches[0].solar_day().unwrap().minutes;
    let sydney = app.watches[1].solar_day().unwrap().minutes;
    assert!(seattle < chennai && chennai < sydney);
    assert!(app.watches[1].southern);
    assert_eq!(app.watches[1].reading.date.day(), 21);
    assert_eq!(
        FaceKind::from_id("astronomique"),
        Some(FaceKind::Astronomique)
    );
    app.settings.size = WatchSize::Small;
    let _ = render(&app, 1000, 480);
    let _ = app.update(Message::ResetHome);
    assert!(app.home.solar_day().is_none());
    let _ = app.update(Message::Edit(0));
    let _ = render(&app, 360, 490);
    app.settings.home = Some(crate::settings::find_city("Chennai", "Asia/Kolkata"));
    app.rebuild();
    assert_eq!(app.home.solar_day().unwrap().minutes, chennai);
    let _ = app.update(Message::SetWatchFace(None, FaceKind::Email));
    assert!(app.home.solar_day().is_none());
    let _ = app.update(Message::SetWatchFace(None, FaceKind::Astronomique));
    assert_eq!(app.home.solar_day().unwrap().minutes, chennai);
}

/// The room reaches the dial through the crystal, even where the
/// underlying dial is opaque canvas geometry.
#[test]
#[ignore = "needs a GPU"]
fn traced_grande_finishes() {
    let mut app = scene();
    app.gpu = true;
    app.settings.ray_traced = true;
    app.moon_age = 14.25;
    app.home.face = FaceKind::Grande;
    app.home.lettering = Finish::Custom([0x34, 0x0c, 0x1e]);
    let second = &mut app.watches[0];
    second.face = FaceKind::Grande;
    second.case = CaseMetal::MidnightBlue;
    second.dial_color = DialColor::Custom([0x12, 0x25, 0x41]);
    second.hands = Finish::Gold;
    second.lettering = Finish::Gold;
    second.reading.hour = 10;
    second.reading.minute = 9;
    second.reading.seconds = 12.0;
    let render_pair = |app: &App| {
        let view = row![
            app.face_view(&app.home, 640.0, false, None),
            app.face_view(&app.watches[0], 640.0, false, None)
        ];
        render_gpu_view(app, view.into(), 1280, 640)
    };
    let Some(studio) = render_pair(&app) else {
        return;
    };
    app.settings.room = traced::Room::Octabox.id().into();
    let mapped = render_pair(&app).unwrap();
    if std::env::var_os("FUSEAU_UPDATE_SNAPSHOTS").as_deref() == Some(std::ffi::OsStr::new("1")) {
        studio
            .save_png(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/grande.png"))
            .unwrap();
    }
    // Look inside a calendar, away from the case and moving hands.
    let differs = |x: u32, y: u32| {
        (x..x + 40).any(|xx| (y..y + 28).any(|yy| studio.pixel(xx, yy) != mapped.pixel(xx, yy)))
    };
    assert!(differs(181, 280) || differs(396, 280));
    assert!(differs(825, 280) || differs(1036, 280));
}

/// Compare the same polished bezel at three diffusion levels. Each view
/// needs its own watch ID so the renderer keeps its uniforms separate.
#[test]
#[ignore = "needs a GPU"]
fn traced_lighting_softens_reflections() {
    let mut views = [0.0, 0.5, 1.0].map(|softness| {
        let mut app = scene();
        app.gpu = true;
        app.settings.ray_traced = true;
        let _ = app.update(Message::SetLightingSoftness(softness));
        app
    });
    for (id, app) in views.iter_mut().enumerate() {
        app.home.id = Some(id as u64);
    }
    for room in traced::Room::ALL {
        for app in &mut views {
            let _ = app.update(Message::SetRoom(room));
        }
        let row = iced::widget::row(
            views
                .iter()
                .map(|app| app.face_view(&app.home, 360., false, None)),
        );
        let Some(image) = render_gpu_view(&views[0], row.into(), 1080, 360) else {
            return;
        };
        if room == traced::Room::Cyclorama
            && std::env::var_os("FUSEAU_UPDATE_SNAPSHOTS").as_deref()
                == Some(std::ffi::OsStr::new("1"))
        {
            image
                .save_png(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/soften-lighting.png"))
                .unwrap();
        }
        // Average the range of light across the two polished steps.
        let contrast = |x: f32| {
            let mut total = 0u32;
            for i in 0..360 {
                let (sin, cos) = (i as f32).to_radians().sin_cos();
                let mut lo = 255u8;
                let mut hi = 0u8;
                for r in 147..165 {
                    let p = image
                        .pixel((x + r as f32 * sin) as u32, (180. + r as f32 * cos) as u32)
                        .unwrap()
                        .green();
                    lo = lo.min(p);
                    hi = hi.max(p);
                }
                total += u32::from(hi - lo);
            }
            total / 360
        };
        let [start, middle, end] = [180., 540., 900.].map(contrast);
        assert!(
            start > middle && middle > end && end > 10,
            "{room}: {start} {middle} {end}"
        );
    }
}

/// Cyclorama has a bright strip light that can turn a cut edge into a
/// row of white flashes and wash out the diver's markings.
#[test]
#[ignore = "needs a GPU"]
fn traced_cyclorama_bezels() {
    let mut app = scene();
    app.gpu = true;
    app.settings.ray_traced = true;
    app.settings.room = traced::Room::Cyclorama.id().into();
    app.home.face = FaceKind::Plongeur;
    app.home.reading.hour = 6;
    app.home.reading.minute = 37;
    app.home.reading.seconds = 16.;
    let second = &mut app.watches[0];
    second.face = FaceKind::Guilloche;
    second.case = CaseMetal::Platinum;
    second.date = true;
    second.reading.hour = 11;
    second.reading.minute = 38;
    second.reading.seconds = 24.;
    let view = row![
        app.face_view(&app.home, 440., false, None),
        app.face_view(&app.watches[0], 440., false, None)
    ];
    let Some(image) = render_gpu_view(&app, view.into(), 880, 440) else {
        return;
    };
    let sample = |x: f32, angle: f32, r: f32| {
        let (sin, cos) = angle.to_radians().sin_cos();
        image
            .pixel((x + r * sin) as u32, (220. - r * cos) as u32)
            .unwrap()
            .green()
    };
    // Sample the bare ceramic between the 45- and 50-minute graduations.
    // The brightest part must stay well below the grey of the numerals.
    for radius in 154..180 {
        assert!(sample(220., -75., radius as f32) < 125);
    }
    // Sweep the two grip bands, avoiding their polished borders.
    for x in [220., 660.] {
        let peak = (0..720)
            .map(|i| sample(x, i as f32 * 0.5, 202.))
            .max()
            .unwrap();
        assert!(peak < 225, "blown-out edge at {x}: {peak}");
    }
    if std::env::var_os("FUSEAU_UPDATE_SNAPSHOTS").as_deref() == Some(std::ffi::OsStr::new("1")) {
        image
            .save_png(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/cyclorama.png"))
            .unwrap();
    }
}

/// Render the same four types of crown as the software path, with the
/// same canvas dimensions for their dials, shader and floating date discs.
#[test]
#[ignore = "needs a GPU"]
fn traced_winding_crowns() {
    let mut app = scene();
    app.gpu = true;
    app.settings.ray_traced = true;
    let _ = app.update(Message::SetWindingCrowns(true));
    for w in std::iter::once(&mut app.home).chain(&mut app.watches) {
        w.reading.hour = 10;
        w.reading.minute = 9;
    }
    let view = row![
        app.face_view(&app.home, 460., false, None),
        app.face_view(&app.watches[7], 460., false, None),
        app.face_view(&app.watches[8], 460., false, None),
        app.face_view(&app.watches[5], 460., false, None)
    ];
    let Some(image) = render_gpu_view(&app, view.into(), 1840, 460) else {
        return;
    };
    if std::env::var_os("FUSEAU_UPDATE_SNAPSHOTS").as_deref() == Some(std::ffi::OsStr::new("1")) {
        image
            .save_png(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/crowns.png"))
            .unwrap();
    }
    for x in [0, 460, 920, 1380] {
        // A highlight outside the case, with room before the tile boundary.
        assert!((216..244).any(|y| image.pixel(x + 450, y).unwrap().red() > 100));
        assert_eq!(image.pixel(x + 459, 230), image.pixel(x, 0));
    }
}

#[test]
fn crown_toggle_redraws_both_cases_and_keeps_octogone_aligned() {
    let mut app = scene();
    app.settings.watches.truncate(1);
    app.settings.watches[0].face = Some(FaceKind::Octogone.id().into());
    app.rebuild();
    let before = render(&app, 740, 480);
    let _ = app.update(Message::SetWindingCrowns(true));
    let after = render(&app, 740, 480);
    assert!(app.settings.winding_crowns);
    let mut changed = [false; 2];
    for (old, new) in before
        .data()
        .as_chunks::<{ 740 * 4 }>()
        .0
        .iter()
        .zip(after.data().as_chunks::<{ 740 * 4 }>().0)
    {
        // The round case scales down. Octogone keeps its dial, date and
        // bezel in the same place and only grows at the right-hand flat.
        changed[0] |= old[..370 * 4] != new[..370 * 4];
        assert_eq!(old[370 * 4..670 * 4], new[370 * 4..670 * 4]);
        changed[1] |= old[670 * 4..] != new[670 * 4..];
    }
    assert_eq!(changed, [true, true]);
    let _ = app.update(Message::ResetSettings);
    assert!(!app.settings.winding_crowns);
    let _ = app.update(Message::Undo);
    assert!(app.settings.winding_crowns);
    let _ = app.update(Message::SetWindingCrowns(false));
    let _ = app.update(Message::DismissToast);
    assert!(render(&app, 740, 480).data() == before.data());
}

/// The watch keeps its identity under the two lighting paths.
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
    let _ = app.update(Message::SetLightingSoftness(0.35));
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
    let _ = app.update(Message::Move(Some(1), 1));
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

/// The home watch is carried, stepped and kept in place like any other.
#[test]
fn the_home_watch_moves_within_the_grid() {
    let mut app = scene();
    let shown = |app: &App| app.shown().map(|(_, w)| w.id).collect::<Vec<_>>();
    assert_eq!(shown(&app)[..3], [None, Some(1), Some(2)]);
    // A press on it picks it up, as on any watch.
    let press = messages(
        &app,
        iced::Point::new(200., 240.),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
    );
    assert!(press.iter().any(|m| matches!(m, Message::DragStart(None))));
    // Carried onto the third watch, it takes that place.
    let _ = app.update(Message::DragStart(None));
    let _ = app.update(Message::DragOver(Some(2)));
    assert_eq!(shown(&app)[..4], [Some(1), Some(2), None, Some(3)]);
    // Escape puts it back; a release keeps it.
    let _ = app.update(Message::CancelDrag);
    assert_eq!((shown(&app)[0], app.settings.home_slot), (None, 0));
    let _ = app.update(Message::DragStart(None));
    let _ = app.update(Message::DragOver(Some(2)));
    let _ = app.update(Message::DragEnd);
    assert_eq!((app.settings.home_slot, app.editing), (2, None));
    // Another watch carried onto it takes its place.
    let _ = app.update(Message::DragStart(Some(5)));
    let _ = app.update(Message::DragOver(None));
    let _ = app.update(Message::DragEnd);
    assert_eq!(shown(&app)[..4], [Some(1), Some(2), Some(5), None]);
    // The chips step it one place at a time, and stop at the ends.
    let _ = app.update(Message::Move(None, -1));
    assert_eq!(shown(&app)[..4], [Some(1), Some(2), None, Some(5)]);
    for _ in 0..20 {
        let _ = app.update(Message::Move(None, 1));
    }
    assert_eq!(shown(&app).last(), Some(&None));
    assert_eq!(app.settings.home_slot, app.watches.len());
    for _ in 0..8 {
        let _ = app.update(Message::Move(None, -1));
    }
    assert_eq!(shown(&app)[..3], [Some(1), None, Some(2)]);
    // It keeps its neighbours when a watch before it goes, and Undo puts
    // both back where they were.
    let _ = app.update(Message::Remove(1));
    assert_eq!(shown(&app)[..2], [None, Some(2)]);
    let _ = app.update(Message::Undo);
    assert_eq!(shown(&app)[..3], [Some(1), None, Some(2)]);
    // With the pointer on none, the editor opens on the first watch shown.
    // It steps in the grid's order.
    app.hover = None;
    let _ = app.update(Message::EditCurrent);
    assert_eq!(app.editing, Some(1));
    let _ = app.update(Message::StepEditor(1));
    assert_eq!(app.editing, Some(0));
    let _ = app.update(Message::StepEditor(1));
    assert_eq!(app.editing, Some(2));
    let _ = app.update(Message::Done);
    // The place survives a rebuild, a reset of the shared settings and
    // the file; a file that says too much puts it last.
    let _ = app.update(Message::ResetSettings);
    assert_eq!(shown(&app)[..2], [Some(1), None]);
    let saved: Settings = ron::from_str(&ron::to_string(&app.settings).unwrap()).unwrap();
    assert_eq!(saved.home_slot, 1);
    app.settings.home_slot = 99;
    app.rebuild();
    assert_eq!(shown(&app).last(), Some(&None));
    let _ = render(&app, 1400, 900);
}

/// A watch in hand follows the pointer over a grid whose places show, and
/// the grid scrolls when it is held near the top or the bottom.
#[test]
fn a_carried_watch_follows_the_pointer_over_the_grid() {
    let mut app = scene();
    let _ = render(&app, 1800, 890);
    let frames = |app: &mut App, count: u32| {
        for _ in 0..count {
            let at = app.last_frame + Duration::from_millis(16);
            let _ = app.update(Message::Frame(at));
        }
    };
    // Pressed, it is not yet in hand: nothing shows.
    let _ = app.update(Message::DragStart(Some(2)));
    frames(&mut app, 3);
    assert!(app.carried().is_none() && app.slots == 0.0 && !app.slots_moving());
    // Carried off, the places come into view over a few frames, and each
    // of them is drawn as soon as it is due.
    let _ = app.update(Message::DragOver(Some(6)));
    assert_eq!(app.carried().and_then(|w| w.id), Some(2));
    assert!(app.slots_moving());
    assert_eq!(app.next_frame(), app.frame_due);
    frames(&mut app, 3);
    assert!(app.slots > 0.0 && app.slots < 1.0);
    frames(&mut app, 12);
    assert!(app.slots == 1.0 && !app.slots_moving());
    // The pointer is followed across the window, by mouse or by finger.
    let at = iced::Point::new(700., 520.);
    let moved = on_drag(
        Event::Mouse(mouse::Event::CursorMoved { position: at }),
        event::Status::Ignored,
        window::Id::unique(),
    );
    assert!(matches!(moved, Some(Message::DragAt(p)) if p == at));
    let finger = on_drag(
        Event::Touch(iced::touch::Event::FingerMoved {
            id: iced::touch::Finger(1),
            position: at,
        }),
        event::Status::Ignored,
        window::Id::unique(),
    );
    assert!(matches!(finger, Some(Message::DragAt(_))));
    let _ = app.update(moved.unwrap());
    // The watch drawn under the pointer leaves it to the grid beneath:
    // the place the pointer comes over still hears of it.
    let over = messages(
        &app,
        iced::Point::new(900., 240.),
        Event::Mouse(mouse::Event::CursorMoved {
            position: iced::Point::new(900., 240.),
        }),
    );
    assert!(over.iter().any(|m| matches!(m, Message::DragOver(Some(_)))));
    // The places show only as far as they have come into view.
    let carried = render(&app, 1800, 890);
    app.slots = 0.0;
    assert!(changed(&carried, &render(&app, 1800, 890), 0, 60, 1800, 830) > 5000);
    app.slots = 1.0;
    // In the middle of the grid it stays put; near an edge it scrolls,
    // faster the nearer, and that keeps the frames coming.
    assert_eq!(app.edge_scroll(), 0.0);
    let _ = app.update(Message::DragAt(iced::Point::new(700., 880.)));
    let slow = app.edge_scroll();
    let _ = app.update(Message::DragAt(iced::Point::new(700., 889.)));
    assert!(slow > 0.0 && app.edge_scroll() > slow);
    assert_eq!(app.next_frame(), app.frame_due);
    let _ = app.update(Message::DragAt(iced::Point::new(700., 90.)));
    assert!(app.edge_scroll() < 0.0);
    // Put down, the watch is where it was carried and the places go.
    let _ = app.update(Message::DragAt(at));
    let _ = app.update(Message::DragEnd);
    assert!(app.carried().is_none() && app.slots_moving());
    assert_eq!(app.edge_scroll(), 0.0);
    frames(&mut app, 20);
    assert!(app.slots == 0.0 && !app.slots_moving());
    assert_eq!(app.watches[5].id, Some(2));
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

/// Every message a click somewhere on the open editor's panel produces,
/// from the bottom up: the face list at its top would open over the rest.
fn editor_clicks(app: &App) -> Vec<Message> {
    let mut renderer = renderer();
    let mut ui = UserInterface::build(
        app.view(),
        iced::Size::new(1400.0, 900.0),
        Default::default(),
        &mut renderer,
    );
    let mut found = Vec::new();
    for y in (20..150).rev() {
        for x in 86..140 {
            let at = iced::Point::new(x as f32 * 10., y as f32 * 6.);
            let _ = ui.update(
                &[
                    Event::Mouse(mouse::Event::CursorMoved { position: at }),
                    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                ],
                mouse::Cursor::Available(at),
                &mut renderer,
                &mut iced_core::clipboard::Null,
                &mut found,
            );
        }
    }
    found
}

/// One watch alone, as the software renderer draws it.
fn face_pixels(app: &App, w: &Watch) -> Vec<u8> {
    const SIDE: u32 = 440;
    let mut renderer = renderer();
    let mut ui = UserInterface::build(
        app.face_view(w, SIDE as f32, false, None),
        iced::Size::new(SIDE as f32, SIDE as f32),
        Default::default(),
        &mut renderer,
    );
    ui.draw(
        &mut renderer,
        &app.theme(),
        &Default::default(),
        mouse::Cursor::Unavailable,
    );
    renderer.screenshot(iced::Size::new(SIDE, SIDE), 1.0, app.palette().background)
}

/// The editor offers a roulette date where the face shows the date on one
/// disc. The disc then turns white, with red figures on even days alone.
#[test]
fn roulette_date_is_offered_and_printed_on_a_single_disc() {
    let count = |pixels: &[u8], wanted: fn(&[u8]) -> bool| {
        pixels.chunks(4).filter(|p| wanted(p)).count() as i64
    };
    let red: fn(&[u8]) -> bool = |p| p[0] > 150 && p[1] < 110 && p[2] < 110;
    let white: fn(&[u8]) -> bool = |p| p[0] > 244 && p[1] > 244 && p[2] > 240;
    let offered = |app: &App| {
        editor_clicks(app)
            .into_iter()
            .find(|m| matches!(m, Message::SetWatchRoulette(..)))
    };
    let mut app = scene();
    let at = app
        .watches
        .iter()
        .position(|w| w.face == FaceKind::Octogone)
        .unwrap();
    let id = app.watches[at].id;
    assert_eq!(app.watches[at].reading.date.day(), 18);
    let _ = app.update(Message::Edit(at + 1));
    // As designed the disc is the dial's blue, with nothing red or white.
    let matched = face_pixels(&app, &app.watches[at]);
    let switch = offered(&app).expect("a roulette switch in the editor");
    assert!(matches!(switch, Message::SetWatchRoulette(found, true) if found == id));
    let _ = app.update(switch);
    assert!(app.settings.watches[at].roulette && app.context(&app.watches[at]).roulette);
    assert!(matches!(
        offered(&app),
        Some(Message::SetWatchRoulette(_, false))
    ));
    let even = face_pixels(&app, &app.watches[at]);
    assert!(count(&even, white) > count(&matched, white) + 300);
    assert!(count(&even, red) > count(&matched, red) + 20);
    app.watches[at].reading.date = jiff::civil::date(2026, 5, 19);
    let odd = face_pixels(&app, &app.watches[at]);
    assert_eq!(count(&odd, red), count(&matched, red));
    assert!(count(&odd, white) > count(&matched, white) + 300);
    // The choice stays with the watch, unused on the Quantième's two discs.
    let _ = app.update(Message::SetWatchFace(id, FaceKind::Quantieme));
    assert!(app.settings.watches[at].roulette && !app.context(&app.watches[at]).roulette);
    assert!(offered(&app).is_none());
    // Guilloché offers it with its date window, and not without.
    let _ = app.update(Message::SetWatchFace(id, FaceKind::Guilloche));
    assert!(offered(&app).is_none());
    let _ = app.update(Message::SetWatchDate(id, true));
    assert!(offered(&app).is_some());
}

/// The app as the runtime drives it: each event goes through the view built
/// from the state the last one left, then to the global listener, and the
/// messages are applied before the next event.
struct Session {
    app: App,
    cache: iced_runtime::user_interface::Cache,
    renderer: iced::Renderer,
    cursor: mouse::Cursor,
}

impl Session {
    fn new(app: App) -> Self {
        Self {
            app,
            cache: Default::default(),
            renderer: renderer(),
            cursor: mouse::Cursor::Unavailable,
        }
    }

    fn send(&mut self, event: Event) {
        if let Event::Mouse(mouse::Event::CursorMoved { position }) = event {
            self.cursor = mouse::Cursor::Available(position);
        }
        let mut ui = UserInterface::build(
            self.app.view(),
            iced::Size::new(1400.0, 900.0),
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        let (_, statuses) = ui.update(
            std::slice::from_ref(&event),
            self.cursor,
            &mut self.renderer,
            &mut iced_core::clipboard::Null,
            &mut messages,
        );
        self.cache = ui.into_cache();
        messages.extend(on_event(event, statuses[0], window::Id::unique()));
        for message in messages {
            let _ = self.app.update(message);
        }
    }

    fn move_to(&mut self, x: f32, y: f32) {
        self.send(Event::Mouse(mouse::Event::CursorMoved {
            position: iced::Point::new(x, y),
        }));
    }

    /// The pointer arrives on a watch and presses it.
    fn press_at(&mut self, x: f32, y: f32) {
        self.move_to(x - 2.0, y);
        self.move_to(x, y);
        self.send(Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        )));
    }

    /// Carries what is pressed along a straight line, as a hand does: in
    /// small steps.
    fn drag_to(&mut self, x: f32, y: f32) {
        let from = self.cursor.position().unwrap();
        let steps = (from.distance(iced::Point::new(x, y)) / 20.0)
            .ceil()
            .max(1.0) as u32;
        for step in 1..=steps {
            let t = step as f32 / steps as f32;
            self.move_to(from.x + (x - from.x) * t, from.y + (y - from.y) * t);
        }
    }

    fn release(&mut self) {
        self.send(Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        )));
    }

    fn order(&self) -> Vec<u64> {
        self.app
            .watches
            .iter()
            .filter_map(|w| w.id)
            .take(3)
            .collect()
    }
}

/// The first row of the grid, 1400 wide: the home watch and two others.
const ROW: f32 = 260.0;
const HOME_AT: f32 = 190.0;
const FIRST_AT: f32 = 532.0;
const SECOND_AT: f32 = 868.0;

/// A press released where it landed is a click, and opens the editor only
/// then. One that moves is a drag: the watch is in hand at once, and
/// letting go never opens the editor.
#[test]
fn a_still_press_edits_and_a_moving_one_carries_the_watch() {
    let pressed = |x: f32| {
        let mut s = Session::new(scene());
        s.press_at(x, ROW);
        s
    };
    for (x, index) in [(HOME_AT, 0), (FIRST_AT, 1), (SECOND_AT, 2)] {
        let mut s = pressed(x);
        assert_eq!(s.app.editing, None, "pressed at {x}");
        s.release();
        assert_eq!(s.app.editing, Some(index), "clicked at {x}");
    }
    // A finger pressing on a trackpad slips a little: still a click.
    let mut s = pressed(FIRST_AT);
    s.move_to(FIRST_AT + 3.0, ROW + 2.0);
    assert!(s.app.drag.as_ref().is_some_and(|d| !d.lifted));
    s.release();
    assert_eq!(s.app.editing, Some(1));
    // Further, and the watch is carried before it has reached another.
    // Set down where it was, nothing moves and nothing opens.
    let mut s = pressed(FIRST_AT);
    s.move_to(FIRST_AT + 12.0, ROW + 4.0);
    assert!(s.app.drag.as_ref().is_some_and(|d| d.lifted));
    s.release();
    assert!(s.app.drag.is_none());
    assert_eq!((s.app.editing, s.order()), (None, vec![1, 2, 3]));
    // Carried onto a neighbour it takes that place, in either direction.
    for (from, to, order) in [
        (FIRST_AT, SECOND_AT, [2, 1, 3]),
        (SECOND_AT, FIRST_AT, [2, 1, 3]),
        (SECOND_AT, HOME_AT, [2, 1, 3]),
    ] {
        let mut s = pressed(from);
        s.drag_to(to, ROW + 6.0);
        s.release();
        assert_eq!((s.app.editing, s.order()), (None, order.to_vec()));
        assert_eq!(s.app.settings.watches[0].id, order[0], "saved");
    }
    // The home watch stays first. Dragging it moves and opens nothing.
    let mut s = pressed(HOME_AT);
    s.drag_to(SECOND_AT, ROW);
    s.release();
    assert_eq!((s.app.editing, s.order()), (None, vec![1, 2, 3]));
    // Let go between two watches, the one in hand stays where it got to.
    let mut s = pressed(FIRST_AT);
    s.drag_to(SECOND_AT, ROW);
    s.drag_to(SECOND_AT, 30.0);
    s.release();
    assert_eq!((s.app.editing, s.order()), (None, vec![2, 1, 3]));
}

/// A change of settings before the app is shown.
type Setup = fn(&mut App);

/// Dragging works the same whatever is laid over or under the watches.
#[test]
fn watches_are_carried_under_every_layout() {
    let layouts: [(&str, Setup); 5] = [
        ("ray traced", |app| {
            app.gpu = true;
            app.settings.ray_traced = true;
        }),
        ("hover menu", |app| app.settings.hover_menu = true),
        ("integrated title bar", |app| {
            app.gpu = true;
            app.title.lock().unwrap().insets = Some(title_bar_tests::WINDOWS);
        }),
        ("hidden menu", |app| app.settings.auto_hide = true),
        ("winding crowns", |app| app.settings.winding_crowns = true),
    ];
    for (name, set) in layouts {
        let mut app = scene();
        set(&mut app);
        app.rebuild();
        let mut s = Session::new(app);
        // The pointer rests on the watch until its controls show, then
        // the watch is pressed below them.
        s.move_to(FIRST_AT - 2.0, ROW + 40.0);
        let start = s.app.last_frame;
        for n in 1..=100 {
            let _ = s
                .app
                .update(Message::Frame(start + Duration::from_millis(n * 16)));
        }
        s.press_at(FIRST_AT, ROW + 40.0);
        assert!(s.app.drag.is_some(), "{name}: nothing picked up");
        s.drag_to(SECOND_AT, ROW + 40.0);
        s.release();
        assert_eq!((s.app.editing, s.order()), (None, vec![2, 1, 3]), "{name}");
        // And a click still edits.
        s.press_at(SECOND_AT, ROW + 40.0);
        s.release();
        assert_eq!(s.app.editing, Some(2), "{name}");
    }
}
