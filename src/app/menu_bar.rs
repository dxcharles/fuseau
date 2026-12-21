//! The row along the top of the window: the name, "Add city" and the gear.
//! It can hide itself, and then slides in over the watches while the
//! pointer is at the top edge of the window.
use super::*;
use iced::widget::{column, pin};
use title_bar::Layout;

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
    caption: bool,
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
            caption: false,
            dropdown: false,
            until: now + GREETING,
            slide: 1.0,
        }
    }

    /// The trigger and visible depths come from the last actual layout.
    fn pointer(&mut self, y: Option<f32>, trigger: f32, visible: f32, now: Instant) {
        if self.pressed {
            return;
        }
        let depth = if self.slide > 0.0 { visible } else { trigger };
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

    pub(super) fn show(&mut self) {
        self.slide = 1.;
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
        self.over || self.caption || self.dropdown || now < self.until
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
    pub(super) fn menu_pointer(&mut self, y: Option<f32>) {
        let state = self.title.lock().unwrap();
        let (trigger, visible) = state.layout.map_or_else(
            || (EDGE, state.menu_height.max(HEIGHT)),
            |bar| (bar.primary, bar.total()),
        );
        let inset = if cfg!(target_os = "macos") && self.window.is_some() && state.insets.is_none()
        {
            28.
        } else {
            0.
        };
        self.reveal
            .pointer(y.map(|y| y - inset), trigger, visible, self.last_frame);
    }

    pub(super) fn legacy_height(&self, width: f32) -> f32 {
        HEIGHT
            + if self.second_line(width) {
                SECOND_LINE
            } else {
                0.
            }
    }

    /// The row should be in view.
    fn menu_wanted(&self, now: Instant) -> bool {
        !self.settings.auto_hide
            || self.settings_open
            || self.title_focus.is_some()
            || self.reveal.wanted(now)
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
        if !self.settings.auto_hide && self.reveal.slide == 1. {
            return;
        }
        let state = self.title.lock().unwrap();
        if !self.reveal.pressed && self.reveal.caption != state.caption_hover {
            self.reveal.caption = state.caption_hover;
            if !state.caption_hover {
                self.reveal.linger(at);
            }
        }
        let shown = self.menu_wanted(at);
        if state.reduced_motion {
            self.reveal.slide = if shown { 1. } else { 0. };
        } else {
            self.reveal.step(shown, elapsed);
        }
    }

    /// The row as a layer over the watches, wherever it has slid to.
    pub(super) fn floating_menu(&self, width: f32) -> Element<'_, Message> {
        let slide = self.reveal.slide;
        if !self.settings.auto_hide || slide <= 0.0 {
            return space().into();
        }
        let eased = slide * slide * (3.0 - 2.0 * slide);
        let height = self.legacy_height(width);
        pin(opaque(self.menu_row(width)))
            .width(Fill)
            .y((eased - 1.0) * height)
            .into()
    }

    /// Never animate the grid's origin. Only the controls move within the
    /// reserved band. The full row floats over the grid in auto-hide mode.
    pub(super) fn integrated_menu(&self, bar: Layout, modal: bool) -> Element<'_, Message> {
        let p = self.palette();
        let slide = if self.settings.auto_hide {
            self.reveal.slide
        } else {
            1.
        };
        let height = bar.primary - bar.top;
        let name = text("Fuseau")
            .font(fonts::LABEL_ITALIC)
            .size(bar.wordmark_size)
            .line_height(1.)
            .color(p.label);
        let mut primary = row![name, space::horizontal()]
            .align_y(Center)
            .height(height)
            .width(Fill)
            .padding(iced::Padding {
                left: bar.left,
                right: bar.right,
                ..Default::default()
            });
        if !modal && slide > 0. {
            let (hint, gear, tip) = if cfg!(target_os = "macos") {
                ("⌘K", "Settings  ⌘,", "Add city  ⌘K")
            } else {
                ("Ctrl+K", "Settings  Ctrl+,", "Add city  Ctrl+K")
            };
            let label = if bar.add == Layout::ICON {
                "+"
            } else {
                "+  Add city"
            };
            let mut content = row![text(label).size(if bar.add == Layout::ICON { 21 } else { 15 })]
                .align_y(Center)
                .spacing(10);
            if bar.add == Layout::PILL {
                content = content.push(text(hint).size(12).color(p.muted));
            }
            let focus = self.title_focus;
            let add = button(container(content).center(iced::Length::Fill))
                .padding(0)
                .width(bar.add)
                .height(Layout::GEAR)
                .style(move |_, status| {
                    let mut style = pill_style(p, status);
                    if focus == Some(title_bar::Action::Add) {
                        style.border.width = 2.;
                        style.border.color = p.label;
                    }
                    style
                })
                .on_press(Message::OpenSearch(SearchMode::Add));
            let add: Element<'_, Message> = if bar.add == Layout::PILL {
                add.into()
            } else {
                tooltip(add, text(tip).size(13), tooltip::Position::Bottom).into()
            };
            let gear = settings_panel::gear_button(
                p,
                gear,
                self.settings_open,
                focus == Some(title_bar::Action::Settings),
            );
            let actions = row![add, gear]
                .spacing(Layout::GAP)
                .align_y(Center)
                .height(height);
            primary = if slide == 1. {
                primary.push(actions)
            } else {
                let eased = slide * slide * (3. - 2. * slide);
                primary.push(
                    container(
                        pin(actions)
                            .width(bar.add + Layout::GAP + Layout::GEAR)
                            .height(height)
                            .y((eased - 1.) * height),
                    )
                    .clip(true),
                )
            };
        }
        let controls = column![space().height(bar.top), primary];
        // Windows returns HTCAPTION from the shared map. AppKit handles the
        // standard title strip. Forward presses on the remaining blank area.
        let band: Element<'_, Message> = if cfg!(target_os = "macos")
            && let Some(id) = self.window
        {
            stack![
                container(controls).width(Fill).height(bar.primary),
                mouse_area(space().width(bar.drag_end()).height(bar.drag_height()))
                    .on_press(Message::MoveWindow(id)),
            ]
            .into()
        } else {
            controls.into()
        };
        let mut header = column![band].width(Fill);
        if bar.expanded && !modal && slide == 1. {
            let floating = self.settings.auto_hide;
            let row =
                self.shared_controls(row![].spacing(10).align_y(Center), Some(Layout::SLIDER));
            header = header.push(opaque(
                container(row)
                    .align_right(Fill)
                    .center_y(Layout::SECOND)
                    .padding(iced::Padding::default().right(bar.controls_right(self.see_through)))
                    .style(move |_| container::Style {
                        background: floating.then_some(p.background.into()),
                        ..Default::default()
                    }),
            ));
        }
        header.into()
    }

    /// The sliders go on a line of their own until the window is wide
    /// enough to hold everything in one.
    fn second_line(&self, width: f32) -> bool {
        self.settings.full_menu && (FULL..self.full_menu_width()).contains(&width)
    }

    pub(super) fn full_menu_width(&self) -> f32 {
        if self.see_through { 1800. } else { 1640. }
    }

    fn menu_levels(&self, slider: f32) -> iced::widget::Row<'_, Message> {
        let p = self.palette();
        let name = |label| text(label).size(13).color(p.muted);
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
    }

    fn shared_controls<'a>(
        &'a self,
        mut menu: iced::widget::Row<'a, Message>,
        levels: Option<f32>,
    ) -> iced::widget::Row<'a, Message> {
        let p = self.palette();
        let name = |label| text(label).size(13).color(p.muted);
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
        if let Some(slider) = levels {
            menu = menu.push(self.menu_levels(slider));
        }
        menu = menu.push(name("Theme")).push(
            self.theme_setting()
                .width(130)
                .on_open(Message::MenuDropdown(true))
                .on_close(Message::MenuDropdown(false)),
        );

        menu
    }

    pub(super) fn menu_row(&self, width: f32) -> Element<'_, Message> {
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
        if self.settings.full_menu && width >= FULL {
            menu = self.shared_controls(menu, (!self.second_line(width)).then_some(84.));
        }
        let menu = menu
            .push(pill(
                p,
                "+  Add city",
                search,
                Message::OpenSearch(SearchMode::Add),
            ))
            .push(settings_panel::gear_button(
                p,
                settings,
                self.settings_open,
                false,
            ));
        let menu: Element<'_, Message> = if self.second_line(width) {
            iced::widget::column![
                menu,
                container(self.menu_levels(150.0))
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
            .style(move |_| container::background(p.background))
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
        r.pointer(Some(50.0), EDGE, HEIGHT, at(4000));
        assert!(!r.wanted(at(4000)));
        // …the edge is, and then the whole row holds it.
        r.pointer(Some(5.0), EDGE, HEIGHT, at(5000));
        settle(&mut r, at(5000));
        assert_eq!(r.slide, 1.0);
        r.pointer(Some(50.0), EDGE, HEIGHT, at(9000));
        assert!(r.wanted(at(9000)));
        // It lingers once the pointer has gone.
        r.pointer(Some(300.0), EDGE, HEIGHT, at(10000));
        assert!(r.wanted(at(10900)));
        assert!(!r.wanted(at(11000)));
    }

    #[test]
    fn crossing_the_edge_earns_no_stay() {
        let t0 = Instant::now() + GREETING;
        let mut r = Reveal::new(t0 - GREETING);
        settle(&mut r, t0);
        r.pointer(Some(5.0), EDGE, HEIGHT, t0);
        r.step(true, Duration::from_millis(16));
        r.pointer(Some(200.0), EDGE, HEIGHT, t0);
        assert!(!r.wanted(t0));
        // Overshooting into the title bar does.
        r.pointer(Some(5.0), EDGE, HEIGHT, t0);
        r.pointer(None, EDGE, HEIGHT, t0);
        assert!(r.wanted(t0));
    }

    #[test]
    fn stays_while_one_of_its_controls_is_in_use() {
        let t0 = Instant::now() + GREETING;
        let later = t0 + Duration::from_secs(60);
        let mut r = Reveal::new(t0 - GREETING);
        // A slider dragged with the pointer straying below the row.
        r.pointer(Some(40.0), EDGE, HEIGHT, t0);
        r.pressed(true);
        r.pointer(Some(400.0), EDGE, HEIGHT, t0);
        assert!(r.wanted(later));
        r.pressed(false);
        r.pointer(Some(400.0), EDGE, HEIGHT, t0);
        assert!(!r.wanted(later));
        // An open dropdown.
        r.dropdown(true, t0);
        r.pointer(Some(200.0), EDGE, HEIGHT, t0);
        assert!(r.wanted(later));
        r.dropdown(false, t0);
        assert!(!r.wanted(later));
        // A watch carried up to the edge doesn't call the row.
        settle(&mut r, later);
        r.pointer(Some(200.0), EDGE, HEIGHT, later);
        r.pressed(true);
        r.pointer(Some(5.0), EDGE, HEIGHT, later);
        assert!(!r.wanted(later));
    }
}
