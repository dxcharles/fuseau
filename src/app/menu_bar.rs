//! The row along the top of the window: the name, "Add city" and the gear.
//! It can hide itself, and then slides in over the watches while the
//! pointer is at the top edge of the window.
use super::*;
use iced::widget::pin;

/// Height of the row, for sliding it and telling whether the pointer is on it.
const HEIGHT: f32 = 78.0;
/// What a second line of sliders adds, where one line can't hold them.
const SECOND_LINE: f32 = 18.0;
/// The narrowest window whose row has room for the settings.
pub(super) const FULL: f32 = 1320.0;
/// A hidden row comes back when the pointer is this close to the top edge.
const EDGE: f32 = 20.0;
/// The row stays this long after the pointer leaves it.
const LINGER: Duration = Duration::from_secs(1);
/// …and this long when the app starts, so it is seen to be there.
const GREETING: Duration = Duration::from_secs(3);
/// Time to slide all the way in or out.
const SLIDE: Duration = Duration::from_millis(180);

/// Where a self-hiding row is, and whether it is wanted.
#[derive(Debug, Clone, Copy)]
pub(super) struct Reveal {
    /// The pointer is on the row, or at the edge that brings it back.
    over: bool,
    /// The left button is down: whatever it holds, a slider on the row or
    /// a watch beneath it, the row stays as it is.
    pressed: bool,
    /// One of the row's dropdowns is open, reaching below it.
    dropdown: bool,
    until: Instant,
    /// 0 hidden, 1 fully in view.
    slide: f32,
}

impl Reveal {
    /// In view, about to hide.
    pub(super) fn new(now: Instant) -> Self {
        Self {
            over: false,
            pressed: false,
            dropdown: false,
            until: now + GREETING,
            slide: 1.0,
        }
    }

    /// The pointer moved to `y`, or left the window (None). A `tall` row
    /// may have a second line.
    pub(super) fn pointer(&mut self, y: Option<f32>, tall: bool, now: Instant) {
        if self.pressed {
            return;
        }
        let depth = match (self.slide > 0.0, tall) {
            (false, _) => EDGE,
            (true, false) => HEIGHT,
            (true, true) => HEIGHT + SECOND_LINE,
        };
        let over = y.is_some_and(|y| y < depth);
        // Merely crossing the edge on the way to a watch earns no stay;
        // overshooting into the title bar does.
        if self.over && !over && (self.slide >= 1.0 || y.is_none()) {
            self.linger(now);
        }
        self.over = over;
    }

    pub(super) fn pressed(&mut self, down: bool) {
        self.pressed = down;
    }

    pub(super) fn dropdown(&mut self, open: bool, now: Instant) {
        self.dropdown = open;
        self.linger(now);
    }

    /// Stay a moment longer.
    fn linger(&mut self, now: Instant) {
        self.until = self.until.max(now + LINGER);
    }

    fn wanted(&self, now: Instant) -> bool {
        self.over || self.dropdown || now < self.until
    }

    fn step(&mut self, shown: bool, elapsed: Duration) {
        // The app may have slept since the last frame: start gently.
        let elapsed = elapsed.min(Duration::from_millis(32));
        let by = elapsed.as_secs_f32() / SLIDE.as_secs_f32();
        self.slide = (self.slide + if shown { by } else { -by }).clamp(0.0, 1.0);
    }
}

/// Pointer movement, followed only while the row hides itself. Taken from
/// the raw events: the watches underneath have their own use for them.
pub(super) fn on_pointer(event: Event, _: event::Status, _: window::Id) -> Option<Message> {
    match event {
        Event::Mouse(mouse::Event::CursorMoved { position })
        | Event::Touch(iced::touch::Event::FingerPressed { position, .. }) => {
            Some(Message::Pointer(Some(position.y)))
        }
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
            Some(Message::PointerDown)
        }
        Event::Mouse(mouse::Event::CursorLeft) => Some(Message::Pointer(None)),
        _ => None,
    }
}

impl App {
    /// The row should be in view.
    fn menu_wanted(&self, now: Instant) -> bool {
        !self.settings.auto_hide || self.settings_open || self.reveal.wanted(now)
    }

    /// The row is on its way in or out.
    pub(super) fn menu_sliding(&self) -> bool {
        let target = if self.menu_wanted(self.last_frame) {
            1.0
        } else {
            0.0
        };
        self.reveal.slide != target
    }

    pub(super) fn slide_menu(&mut self, at: Instant, elapsed: Duration) {
        let shown = self.menu_wanted(at);
        self.reveal.step(shown, elapsed);
    }

    /// The row as a layer over the watches, wherever it has slid to.
    pub(super) fn floating_menu(&self, width: f32) -> Element<'_, Message> {
        let slide = self.reveal.slide;
        if !self.settings.auto_hide || slide <= 0.0 {
            return space().into();
        }
        let eased = slide * slide * (3.0 - 2.0 * slide);
        // Solid, even on a see-through window: watches lie beneath it.
        let background = self.palette().background;
        let height = if self.second_line(width) {
            HEIGHT + SECOND_LINE
        } else {
            HEIGHT
        };
        pin(opaque(self.menu_row(Some(background.into()), width)))
            .width(Fill)
            .y((eased - 1.0) * height)
            .into()
    }

    /// The sliders go on a line of their own until the window is wide
    /// enough to hold everything in one.
    fn second_line(&self, width: f32) -> bool {
        self.settings.full_menu && (FULL..self.full_menu_width()).contains(&width)
    }

    pub(super) fn full_menu_width(&self) -> f32 {
        if self.see_through { 1800. } else { 1640. }
    }

    pub(super) fn menu_row(
        &self,
        background: Option<Background>,
        width: f32,
    ) -> Element<'_, Message> {
        let p = self.palette();
        let (search, settings) = if cfg!(target_os = "macos") {
            ("⌘K", "Settings  ⌘,")
        } else {
            ("Ctrl+K", "Settings  Ctrl+,")
        };
        let mut menu = row![
            text("Fuseau")
                .font(fonts::LABEL_ITALIC)
                .size(32)
                .color(p.label),
            space::horizontal(),
        ]
        .spacing(if self.settings.full_menu && width >= FULL {
            10
        } else {
            14
        })
        .align_y(Center)
        .padding(iced::Padding {
            top: 18.0,
            bottom: if self.second_line(width) { 6.0 } else { 18.0 },
            ..iced::Padding::from([0, if width < 380. { 12 } else { 36 }])
        });
        let name = |label| text(label).size(13).color(p.muted);
        let levels = |slider: f32| {
            let mut levels = row![
                name("Roughness"),
                self.matte_setting().width(slider),
                name("Softness"),
                self.subsurface_setting().width(slider),
            ]
            .spacing(10)
            .align_y(Center);
            if self.see_through {
                levels = levels
                    .push(name("Opacity"))
                    .push(self.opacity_setting().width(slider));
            }
            levels
        };
        // Keep the expanded preference when the window shrinks.
        if self.settings.full_menu && width >= FULL {
            menu = menu
                .push(name("Face for all"))
                .push(
                    self.face_setting()
                        .on_open(Message::MenuDropdown(true))
                        .on_close(Message::MenuDropdown(false)),
                )
                .push(name("Case for all"))
                .push(self.case_setting())
                .push(name("Size"))
                .push(self.size_setting());
            if !self.second_line(width) {
                menu = menu.push(levels(84.0));
            }
            menu = menu.push(name("Theme")).push(
                self.theme_setting()
                    .width(130)
                    .on_open(Message::MenuDropdown(true))
                    .on_close(Message::MenuDropdown(false)),
            );
        }
        let menu = menu
            .push(pill(
                p,
                "+  Add city",
                search,
                Message::OpenSearch(SearchMode::Add),
            ))
            .push(settings_panel::gear_button(p, settings, self.settings_open));
        let menu: Element<'_, Message> = if self.second_line(width) {
            iced::widget::column![
                menu,
                container(levels(150.0))
                    .align_right(Fill)
                    .center_y(SECOND_LINE + 12.0)
                    .padding(iced::Padding::from([0, 36]).bottom(12))
            ]
            .into()
        } else {
            menu.into()
        };
        container(menu)
            .width(Fill)
            .style(move |_| container::Style {
                background,
                ..Default::default()
            })
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(r: &mut Reveal, now: Instant) {
        for _ in 0..20 {
            r.step(r.wanted(now), Duration::from_millis(16));
        }
    }

    #[test]
    fn hides_and_comes_back_at_the_top_edge() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut r = Reveal::new(at(0));
        assert!(r.wanted(at(2900)));
        settle(&mut r, at(3000));
        assert_eq!(r.slide, 0.0);
        // Where the row would be is not enough while it is hidden…
        r.pointer(Some(50.0), false, at(4000));
        assert!(!r.wanted(at(4000)));
        // …the edge is, and then the whole row holds it.
        r.pointer(Some(5.0), false, at(5000));
        settle(&mut r, at(5000));
        assert_eq!(r.slide, 1.0);
        r.pointer(Some(50.0), false, at(9000));
        assert!(r.wanted(at(9000)));
        // It lingers once the pointer has gone.
        r.pointer(Some(300.0), false, at(10000));
        assert!(r.wanted(at(10900)));
        assert!(!r.wanted(at(11000)));
    }

    #[test]
    fn crossing_the_edge_earns_no_stay() {
        let t0 = Instant::now() + GREETING;
        let mut r = Reveal::new(t0 - GREETING);
        settle(&mut r, t0);
        r.pointer(Some(5.0), false, t0);
        r.step(true, Duration::from_millis(16));
        r.pointer(Some(200.0), false, t0);
        assert!(!r.wanted(t0));
        // Overshooting into the title bar does.
        r.pointer(Some(5.0), false, t0);
        r.pointer(None, false, t0);
        assert!(r.wanted(t0));
    }

    #[test]
    fn stays_while_one_of_its_controls_is_in_use() {
        let t0 = Instant::now() + GREETING;
        let later = t0 + Duration::from_secs(60);
        let mut r = Reveal::new(t0 - GREETING);
        // A slider dragged with the pointer straying below the row.
        r.pointer(Some(40.0), false, t0);
        r.pressed(true);
        r.pointer(Some(400.0), false, t0);
        assert!(r.wanted(later));
        r.pressed(false);
        r.pointer(Some(400.0), false, t0);
        assert!(!r.wanted(later));
        // An open dropdown.
        r.dropdown(true, t0);
        r.pointer(Some(200.0), false, t0);
        assert!(r.wanted(later));
        r.dropdown(false, t0);
        assert!(!r.wanted(later));
        // A watch carried up to the edge doesn't call the row.
        settle(&mut r, later);
        r.pointer(Some(200.0), false, later);
        r.pressed(true);
        r.pointer(Some(5.0), false, later);
        assert!(!r.wanted(later));
    }
}
