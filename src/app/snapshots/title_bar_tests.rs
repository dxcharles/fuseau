//! Render the real widget tree with deterministic system-button exclusions.
//! Native buttons deliberately do not appear in these client-only snapshots.
use super::*;
use title_bar::{Insets, Layout};

pub(super) const WINDOWS: Insets = Insets {
    left: 0.,
    right: 153.,
    height: 30.,
    resize: 8.,
};
const MAC: Insets = Insets {
    left: 72.,
    right: 0.,
    height: 28.,
    resize: 0.,
};

#[test]
fn every_width_reserves_drag_and_caption_space() {
    for safe in [
        WINDOWS,
        MAC,
        Insets {
            right: 240.,
            height: 58.,
            ..WINDOWS
        },
    ] {
        for hide in [false, true] {
            for width in 340..=1920 {
                let bar = Layout::new(width as f32, safe, hide, false, false);
                assert!(bar.add >= 36. && bar.primary - bar.top >= 36.);
                let available = bar.actions_start() - bar.left;
                assert!((21.0..=32.0).contains(&bar.wordmark_size));
                assert!(bar.wordmark_size * 3. <= available, "{bar:?}");
                assert!(bar.panel_right() + 16. + (bar.width - 28.).min(388.) <= bar.width + 0.1);
                if bar.split {
                    assert!(bar.top >= safe.height);
                } else {
                    assert!(bar.left >= safe.left && bar.right >= safe.right);
                    assert!(available >= 64., "{bar:?}");
                    if bar.primary == 56. {
                        assert!(available >= 112. + 96., "{bar:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn title_focus_reveals_actions_and_yields_to_modals() {
    let mut app = scene();
    app.settings.auto_hide = true;
    app.title.lock().unwrap().insets = Some(WINDOWS);
    let start = app.last_frame;
    run_frames(&mut app, start, 5);
    let _ = app.update(Message::FocusTitle(false));
    assert!(app.title_focus == Some(title_bar::Action::Add));
    assert!(!app.menu_sliding());
    let _ = app.update(Message::Done);
    assert!(app.search.is_some());
    let _ = app.update(Message::FocusTitle(true));
    assert!(app.title_focus.is_none());
    let _ = app.update(Message::CloseSearch);
    let _ = app.update(Message::FocusTitle(true));
    let _ = app.update(Message::ActivateTitle);
    assert!(app.settings_open);
    assert!(app.title_focus.is_none());
}

#[test]
fn changing_the_preference_keeps_the_live_frame_until_restart() {
    let mut app = scene();
    app.title.lock().unwrap().insets = Some(WINDOWS);
    let _ = app.update(Message::SetTitleBar(TitleBar::System));
    assert_eq!(app.settings.title_bar, TitleBar::System);
    assert_eq!(app.startup_bar, TitleBar::Automatic);
    let _ = app.update(Message::ResetSettings);
    assert_eq!(app.settings.title_bar, TitleBar::Automatic);
    let _ = app.update(Message::Undo);
    assert_eq!(app.settings.title_bar, TitleBar::System);
    assert_eq!(app.title.lock().unwrap().insets, Some(WINDOWS));
}

/// The narrowest window that shows the second row. Its labels are measured
/// in the system font, so the width differs between desktops.
fn expanded_width(safe: Insets, opacity: bool) -> u32 {
    (1000..4000)
        .find(|&width| Layout::new(width as f32, safe, false, true, opacity).expanded)
        .unwrap()
}

fn click(
    app: &App,
    r: &mut iced::Renderer,
    width: f32,
    height: f32,
    x: f32,
    y: f32,
) -> Vec<Message> {
    let mut ui = UserInterface::build(
        app.view(),
        iced::Size::new(width, height),
        Default::default(),
        r,
    );
    let mut found = Vec::new();
    let _ = ui.update(
        &[
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ],
        mouse::Cursor::Available(iced::Point::new(x, y)),
        r,
        &mut iced_core::clipboard::Null,
        &mut found,
    );
    found
}

#[test]
fn actions_survive_native_buttons_and_menu_transitions() {
    let mut app = scene();
    let mut r = renderer();
    app.settings.full_menu = true;
    for safe in [
        WINDOWS,
        MAC,
        Insets {
            right: 240.,
            height: 58.,
            ..WINDOWS
        },
    ] {
        app.title.lock().unwrap().insets = Some(safe);
        for width in [
            340., 380., 420., 480., 570., 620., 760., 900., 1159., 1160., 1319., 1320., 1400.,
            1640., 1800., 1920.,
        ] {
            for see in [true, false] {
                app.see_through = see;
                app.gpu = see;
                let bar = Layout::new(width, safe, false, true, see);
                let y = (bar.top + bar.primary) * 0.5;
                let right = width - bar.right;
                let hit = |x, r: &mut _| click(&app, r, width, 600., x, y);
                assert!(
                    matches!(
                        hit(right - 18., &mut r).as_slice(),
                        [Message::ToggleSettings]
                    ),
                    "gear {bar:?}"
                );
                assert!(
                    matches!(
                        hit(right - 44. - bar.add / 2., &mut r).as_slice(),
                        [Message::OpenSearch(SearchMode::Add)]
                    ),
                    "add {bar:?}"
                );
                assert!(hit(10., &mut r).is_empty());
                assert!(hit(width - 4., &mut r).is_empty());
                assert_eq!(app.title.lock().unwrap().layout, Some(bar));
            }
        }
    }
}

#[test]
fn opacity_starts_below_the_last_visible_menu_row() {
    let mut app = scene();
    app.see_through = true;
    app.settings.opacity = MIN_OPACITY;
    app.title.lock().unwrap().insets = Some(WINDOWS);
    let desktop = Color::from_rgb8(255, 0, 255);
    let width = expanded_width(WINDOWS, true);
    let check = |app: &App, bottom: u32| {
        let image = render_on(app, width, 360, desktop);
        let sample = |y| image.pixel(5, y).unwrap();
        assert!(sample(0).red() < 50);
        for y in 1..bottom {
            assert_eq!(sample(y), sample(0), "header row {y}");
        }
        assert!(sample(bottom).red() > 150, "grid starts at {bottom}");
    };
    check(&app, 56);
    app.settings.full_menu = true;
    check(&app, 96);
    app.settings.auto_hide = true;
    check(&app, 84);
    let start = app.last_frame;
    run_frames(&mut app, start, 5);
    check(&app, 44);
}

#[test]
#[ignore = "needs a GPU"]
fn traced_header_leaves_only_the_native_button_area_clear() {
    let mut app = scene();
    app.gpu = true;
    app.see_through = true;
    app.settings.ray_traced = true;
    app.title.lock().unwrap().insets = Some(WINDOWS);
    let mut solid = None;
    for (opacity, full) in [(1., false), (0.5, false), (MIN_OPACITY, true)] {
        app.settings.opacity = opacity;
        app.settings.full_menu = full;
        let width = if full { 1400 } else { 900 };
        // A bright backing stands in for the OS buttons. The application
        // must not paint over them, even when set to fully opaque.
        let backing = container(space())
            .width(Fill)
            .height(Fill)
            .style(|_| container::Style {
                background: Some(Color::from_rgb8(255, 0, 255).into()),
                ..Default::default()
            });
        let Some(image) = render_gpu_view(&app, stack![backing, app.view()].into(), width, 520)
        else {
            return;
        };
        let native = image.pixel(width - 45, 16).unwrap();
        assert!(native.red() > 250 && native.blue() > 250 && native.green() < 5);
        let surface = image.pixel(350, 15).unwrap();
        assert_ne!(surface, native);
        assert_eq!(surface, *solid.get_or_insert(surface));
        assert_eq!(surface, image.pixel(width - 45, 44).unwrap());
        let bottom = if full { 96 } else { 56 };
        assert_eq!(surface, image.pixel(5, bottom - 1).unwrap());
        assert_eq!(surface == image.pixel(5, bottom).unwrap(), opacity == 1.);
    }
}

#[test]
fn auto_hide_preserves_the_grid_and_handles_caption_hover() {
    let mut app = scene();
    app.title.lock().unwrap().insets = Some(WINDOWS);
    app.settings.auto_hide = true;
    app.settings.full_menu = true;
    let start = app.last_frame;
    let at = run_frames(&mut app, start, 5);
    let hidden = render(&app, 1400, 600);
    let gear = iced::Point::new(1400. - 153. - 12. - 18., 26.);
    let click = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    assert!(messages(&app, gear, click.clone()).is_empty());
    app.title.lock().unwrap().caption_hover = true;
    for _ in 0..20 {
        app.slide_menu(at, Duration::from_millis(16));
    }
    assert!(matches!(
        messages(&app, gear, click).as_slice(),
        [Message::ToggleSettings]
    ));
    let shown = render(&app, 1400, 600);
    // The wordmark stays visible and stationary when the actions slide away.
    let logo = |image: &tiny_skia::Pixmap| {
        image
            .clone_rect(tiny_skia::IntRect::from_xywh(0, 0, 112, 44).unwrap())
            .unwrap()
    };
    let wordmark = logo(&hidden);
    assert!(wordmark.pixels().iter().any(|p| p.red() > 100));
    assert!(wordmark.data() == logo(&shown).data());
    let start = 1400 * 4 * 84;
    assert_ne!(&hidden.data()[..start], &shown.data()[..start]);
    assert!(hidden.data()[start..] == shown.data()[start..]);
    app.title.lock().unwrap().caption_hover = false;
    app.slide_menu(at, Duration::ZERO);
    assert!(!app.menu_sliding());
    app.title.lock().unwrap().reduced_motion = true;
    app.slide_menu(at + Duration::from_secs(2), Duration::ZERO);
    assert!(
        messages(
            &app,
            gear,
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
        )
        .is_empty()
    );
}

#[test]
fn integrated_views_at_minimum_height() {
    let mut app = scene();
    app.title.lock().unwrap().insets = Some(WINDOWS);
    let mut r = renderer();
    let _ = app.update(Message::Edit(2));
    let found = click(&app, &mut r, 340., 360., 170., 322.);
    assert!(
        found.iter().any(|x| matches!(x, Message::Done)),
        "{found:?}"
    );
    let _ = app.update(Message::OpenSearch(SearchMode::Home));
    let _ = render(&app, 340, 360);
    let _ = app.update(Message::CloseSearch);
    let _ = app.update(Message::Done);
    let _ = app.update(Message::ToggleSettings);
    let _ = render(&app, 340, 360);
    for safe in [MAC, WINDOWS] {
        let app = midnight_picker();
        app.title.lock().unwrap().insets = Some(safe);
        let _ = render(&app, 340, 360);
        let apply = click(&app, &mut r, 340., 360., 280., 324.);
        assert!(
            matches!(apply.as_slice(), [Message::ApplyCase]),
            "{safe:?}: {apply:?}"
        );
        let cancel = click(&app, &mut r, 340., 360., 63., 324.);
        assert!(
            matches!(cancel.as_slice(), [Message::CloseSearch]),
            "{safe:?}: {cancel:?}"
        );
    }
}

#[test]
fn second_row_ends_under_the_gear() {
    let mut app = scene();
    app.see_through = true;
    app.settings.full_menu = true;
    app.title.lock().unwrap().insets = Some(WINDOWS);
    let ink = |image: &tiny_skia::Pixmap, rows: std::ops::Range<u32>| {
        let ground = image.pixel(5, 50).unwrap();
        (0..image.width())
            .rev()
            .find(|&x| rows.clone().any(|y| image.pixel(x, y).unwrap() != ground))
            .unwrap()
    };
    let narrow = expanded_width(WINDOWS, true);
    let wide = render(&app, narrow + 400, 360);
    let gear = ink(&wide, 30..56) as i32;
    let row = ink(&wide, 60..92) as i32;
    assert!((gear - row).abs() <= 2, "gear {gear}, row {row}");
    // With no room to spare the row keeps its margins instead of clipping.
    let bar = Layout::new(narrow as f32, WINDOWS, false, true, true);
    assert!(bar.controls_right(true) >= 24.);
    assert!(ink(&render(&app, narrow, 360), 60..92) < narrow - 24);
}

#[test]
#[ignore = "write client-only design review images to target"]
fn review_headers() {
    let mut app = scene();
    for (name, width, height, safe) in [
        ("normal", 1400, 516, WINDOWS),
        ("narrow", 340, 360, WINDOWS),
        ("mac", 900, 510, MAC),
        ("full", 1400, 525, WINDOWS),
        ("settings", 900, 700, WINDOWS),
        ("editor", 340, 360, WINDOWS),
        ("picker", 340, 360, WINDOWS),
        ("search", 340, 360, WINDOWS),
    ] {
        if name == "picker" {
            app = midnight_picker();
        }
        if name == "search" {
            app = scene();
            let _ = app.update(Message::OpenSearch(SearchMode::Add));
            let _ = app.update(Message::Query("sea".into()));
        }
        app.title.lock().unwrap().insets = Some(safe);
        app.settings_open = name == "settings";
        app.settings.full_menu = name == "full";
        app.see_through = true;
        if name == "editor" {
            let _ = app.update(Message::Edit(1));
        }
        render(&app, width, height)
            .save_png(format!("target/header-{name}.png"))
            .unwrap();
    }
}
