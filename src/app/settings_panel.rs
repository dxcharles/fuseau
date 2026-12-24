//! The settings that apply to every watch or to the window, in a panel
//! under the gear. Nothing is dimmed behind it: changes show at once.
use super::*;
use iced::widget::{
    canvas::{Frame, Geometry, LineJoin, Path, Stroke},
    column,
};
use iced::{Point, Rectangle, Renderer};

impl App {
    /// Show the effective face, including individual choices.
    pub(super) fn face_setting(
        &self,
    ) -> pick_list::PickList<'_, FaceKind, &'static [FaceKind], FaceKind, Message> {
        let mixed = self.watches.iter().any(|w| w.face != self.home.face);
        face_picker(
            self.palette(),
            (!mixed).then_some(self.home.face),
            Message::SetGlobalFace,
            Look::Panel,
        )
        .placeholder("Mixed")
        .width(190)
    }

    /// Ring a dot only when all watches use the same case option.
    pub(super) fn case_setting(&self) -> Element<'_, Message> {
        let mixed = self.watches.iter().any(|w| w.case != self.home.case);
        case_swatches(
            self.palette(),
            (!mixed).then_some(self.home.case),
            CaseTarget::All,
            Look::Panel,
        )
    }

    pub(super) fn size_setting(&self) -> Element<'_, Message> {
        let p = self.palette();
        row(WatchSize::ALL
            .into_iter()
            .map(|s| toggle(p, s.label(), s == self.settings.size, Message::SetSize(s))))
        .spacing(4)
        .into()
    }

    pub(super) fn theme_setting(
        &self,
    ) -> pick_list::PickList<'_, ThemeKind, &'static [ThemeKind], ThemeKind, Message> {
        styled_pick_list(
            self.palette(),
            &ThemeKind::ALL[..],
            Some(Self::theme_kind(&self.settings)),
            Message::SetTheme,
            Look::Panel,
        )
        .width(190)
    }

    pub(super) fn opacity_setting(&self) -> slider::Slider<'_, f32, Message> {
        slider(MIN_OPACITY..=1.0, self.opacity(), Message::SetOpacity)
            .on_release(Message::OpacityChosen)
            .step(0.01_f32)
            .width(190)
    }

    pub(super) fn matte_setting(&self) -> slider::Slider<'_, f32, Message> {
        slider(0.0..=1.0, self.home.matte, Message::SetMatte)
            .on_release(Message::LookChosen)
            .step(0.01_f32)
            .width(190)
    }

    pub(super) fn subsurface_setting(&self) -> slider::Slider<'_, f32, Message> {
        slider(0.0..=1.0, self.home.subsurface, Message::SetSubsurface)
            .on_release(Message::LookChosen)
            .step(0.01_f32)
            .width(190)
    }

    fn hand_weight_setting(&self) -> slider::Slider<'_, f32, Message> {
        slider(
            0.0..=MAX_HAND_WEIGHT,
            self.home.hand_weight,
            Message::SetHandWeight,
        )
        .on_release(Message::LookChosen)
        .step(0.01_f32)
        .width(190)
    }

    pub(super) fn settings_view(
        &self,
        bounds: iced::Size,
        bar: Option<title_bar::Layout>,
    ) -> Element<'_, Message> {
        let p = self.palette();
        let mut content = column![
            heading(p, "All watches"),
            text(format!(
                "Each change below replaces that setting on all {} watches. You can undo the last change.",
                self.watches.len() + 1
            ))
            .size(12)
            .color(p.muted),
            setting(p, "Face", self.face_setting()),
            setting(
                p,
                if self.watches.iter().any(|w| w.case != self.home.case) {
                    if bounds.width < 390. { "Case\nMixed" } else { "Case · Mixed" }
                } else {
                    "Case"
                },
                self.case_setting()
            ),
            level_setting(
                p,
                "Case roughness",
                self.home.matte,
                self.watches.iter().any(|w| w.matte != self.home.matte),
                self.matte_setting()
            ),
            level_setting(
                p,
                "Dial softness",
                self.home.subsurface,
                self.watches
                    .iter()
                    .any(|w| w.subsurface != self.home.subsurface),
                self.subsurface_setting()
            ),
            level_setting(
                p,
                "Hand thickness",
                self.home.hand_weight,
                self.watches
                    .iter()
                    .any(|w| w.hand_weight != self.home.hand_weight),
                self.hand_weight_setting()
            ),
            setting(p, "Size", self.size_setting()),
            space().height(6),
            heading(p, "Window"),
            setting(p, "Theme", self.theme_setting()),
        ]
        .spacing(12);
        // Offered only where the renderer can actually show the desktop.
        if self.see_through {
            content = content.push(level_setting(
                p,
                "Opacity",
                self.opacity(),
                false,
                self.opacity_setting(),
            ));
        }
        let switch = |on: bool, message: fn(bool) -> Message| {
            button(switch_track(p, on))
                .on_press(message(!on))
                .padding([4, 0])
                .style(|_, _| button::Style::default())
        };
        content = content.push(setting(
            p,
            "Winding crowns",
            switch(self.settings.winding_crowns, Message::SetWindingCrowns),
        ));
        // Offered only where there is a GPU to trace with.
        if self.gpu {
            content = content.push(setting(
                p,
                "Ray-traced lighting",
                switch(self.settings.ray_traced, Message::SetRayTraced),
            ));
            if self.settings.ray_traced {
                content = content.push(setting(
                    p,
                    "Environment",
                    styled_pick_list(
                        p,
                        &traced::Room::ALL[..],
                        Some(self.room()),
                        Message::SetRoom,
                        Look::Panel,
                    )
                    .width(190),
                ));
                let softness = level(self.settings.lighting_softness);
                content = content.push(level_setting(
                    p,
                    "Soften lighting",
                    softness,
                    false,
                    slider(0.0..=1.0, softness, Message::SetLightingSoftness)
                        .on_release(Message::LookChosen)
                        .step(0.01_f32),
                ));
            }
        }
        // Three stops. Fewer frames cost less CPU and battery.
        let rate = self.frame_rate();
        let stop = FRAME_RATES.iter().position(|r| *r == rate).unwrap_or(1) as u8;
        content = content.push(
            row![
                column![
                    text("Frame rate cap").size(13).color(p.label),
                    text(format!("{rate} fps")).size(12).color(p.muted)
                ],
                space::horizontal(),
                slider(0..=2, stop, |stop: u8| {
                    Message::SetFrameRate(FRAME_RATES[usize::from(stop.min(2))])
                })
                .width(164)
            ]
            .align_y(Center),
        );
        let content = content
            .push(setting(
                p,
                "Watch hover menu",
                switch(self.settings.hover_menu, Message::SetHoverMenu),
            ))
            .push(setting(
                p,
                "Full menu bar",
                switch(self.settings.full_menu, Message::SetFullMenu),
            ))
            .push(setting(
                p,
                "Auto-hide menu",
                switch(self.settings.auto_hide, Message::SetAutoHide),
            ));
        let modes: &'static [_] = if cfg!(target_os = "macos") {
            &[TitleBar::Automatic, TitleBar::Integrated, TitleBar::System]
        } else {
            &[TitleBar::Automatic, TitleBar::System]
        };
        let status = if self.force_system {
            "System title bar forced at startup."
        } else if self.settings.title_bar != self.startup_bar {
            if self.read_only {
                "Settings are read-only. The title bar won't change."
            } else if bar.is_some() {
                "Integrated now. Restart Fuseau to apply."
            } else {
                "System now. Restart Fuseau to apply."
            }
        } else if bar.is_some() {
            "Using the integrated title bar."
        } else if self.startup_bar == TitleBar::Integrated {
            "Using the system title bar on this desktop."
        } else if cfg!(windows) && self.startup_bar == TitleBar::Automatic && !self.see_through {
            "System title bar. Integration needs GPU transparency."
        } else {
            "Using the system title bar."
        };
        // Above the title bar: its status line belongs right under it.
        let content = if cfg!(target_os = "linux") {
            content.push(setting(
                p,
                "Interface size",
                styled_pick_list(
                    p,
                    &SCALES[..],
                    Some(self.scale()),
                    Message::SetScale,
                    Look::Panel,
                )
                .width(164),
            ))
        } else {
            content
        };
        let content = content
            .push(setting(
                p,
                "Title bar",
                styled_pick_list(
                    p,
                    modes,
                    Some(self.settings.title_bar),
                    Message::SetTitleBar,
                    Look::Panel,
                )
                .width(164),
            ))
            .push(text(status).size(12).color(p.muted));
        let content = if self.settings.full_menu
            && bar.map_or(bounds.width < menu_bar::FULL, |bar| !bar.expanded)
        {
            content.push(
                text("Widen the window to show the controls in the menu.")
                    .size(12)
                    .color(p.muted),
            )
        } else {
            content
        };
        let content = content.push(setting(
            p,
            "Check for updates",
            row![
                chip(p, "Check now", Message::CheckNow),
                switch(self.settings.check_updates, Message::SetCheckUpdates),
            ]
            .spacing(10)
            .align_y(Center),
        ));
        // What a check found, when there is something to say.
        let content = match (self.asked, self.update) {
            (Asked::Asking, _) => content.push(text("Checking…").size(13).color(p.muted)),
            (_, Some(update)) => content.push(
                row![
                    text(format!("Fuseau {update} is available"))
                        .size(13)
                        .color(p.label),
                    space::horizontal(),
                    chip(p, "Download", Message::Open(update::LATEST)),
                ]
                .align_y(Center),
            ),
            (Asked::Current, None) => {
                content.push(text("Fuseau is up to date").size(13).color(p.label))
            }
            (Asked::Silent, None) => content.push(
                text("No answer from GitHub. Try again later.")
                    .size(13)
                    .color(p.muted),
            ),
            (Asked::Not, None) => content,
        };
        // Last, and apart: it undoes everything above at once.
        let content = content.push(space().height(6)).push(
            row![
                // The version a release is tagged with.
                text(concat!("Fuseau ", env!("CARGO_PKG_VERSION")))
                    .size(12)
                    .color(p.muted),
                text("·").size(12).color(p.muted),
                link(p, "GitHub", update::RELEASES),
                space::horizontal(),
                chip(p, "Reset shared settings", Message::ResetSettings),
            ]
            .spacing(6)
            .align_y(Center),
        );
        let panel = container(scrollable(container(content).padding([18, 22])))
            .clip(true)
            .width(388)
            .style(move |_| container::Style {
                background: Some(p.panel.into()),
                border: Border {
                    radius: 14.0.into(),
                    width: 1.0,
                    color: Color {
                        a: 0.35,
                        ..p.accent
                    },
                },
                ..Default::default()
            });

        // A click anywhere else closes; the panel itself swallows clicks.
        opaque(
            mouse_area(
                container(opaque(panel))
                    .width(Fill)
                    .height(Fill)
                    .align_x(Right)
                    .padding(iced::Padding {
                        top: bar.map_or(70., |bar| bar.total() + 4.),
                        right: bar.map_or_else(
                            || if bounds.width < 450. { 12. } else { 36. },
                            |bar| bar.panel_right(),
                        ),
                        bottom: 16.0,
                        left: 16.0,
                    }),
            )
            .on_press(Message::ToggleSettings),
        )
    }
}

fn level_setting<'a>(
    p: Palette,
    name: &'a str,
    value: f32,
    mixed: bool,
    slider: slider::Slider<'a, f32, Message>,
) -> Element<'a, Message> {
    let label = if mixed {
        "Mixed".to_owned()
    } else {
        format!("{:.0}%", value * 100.)
    };
    row![
        column![
            text(name).size(13).color(p.label),
            text(label).size(12).color(p.muted)
        ],
        space::horizontal(),
        slider.width(164)
    ]
    .align_y(Center)
    .into()
}

fn heading(p: Palette, label: &str) -> Element<'_, Message> {
    text(label)
        .font(fonts::LABEL_ITALIC)
        .size(20)
        .color(p.label)
        .into()
}

/// A setting's name on the left, its control on the right.
fn setting<'a>(
    p: Palette,
    label: &'a str,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![
        text(label).size(13).color(p.muted),
        space::horizontal(),
        control.into(),
    ]
    .align_y(Center)
    .into()
}

/// A word that opens a page in the browser.
fn link<'a>(p: Palette, label: &'a str, url: &'static str) -> Element<'a, Message> {
    button(text(label).size(12))
        .on_press(Message::Open(url))
        .padding(0)
        .style(move |_, status| button::Style {
            text_color: if matches!(status, button::Status::Hovered) {
                p.label
            } else {
                p.accent
            },
            ..button::Style::default()
        })
        .into()
}

pub(super) fn gear_button<'a>(
    p: Palette,
    hint: &'a str,
    open: bool,
    focused: bool,
) -> Element<'a, Message> {
    let gear = button(canvas(Gear(p.label)).width(20).height(20))
        .on_press(Message::ToggleSettings)
        .padding(8)
        .style(move |_, status| button::Style {
            background: Some(
                Color {
                    a: if open || matches!(status, button::Status::Hovered) {
                        0.30
                    } else {
                        0.0
                    },
                    ..p.accent
                }
                .into(),
            ),
            border: Border {
                radius: 18.0.into(),
                width: if focused { 2. } else { 0. },
                color: p.label,
            },
            ..button::Style::default()
        });
    let hint = container(text(hint).size(12).color(p.label))
        .padding([3, 8])
        .style(move |_| container::Style {
            background: Some(p.panel.into()),
            border: Border {
                radius: 8.0.into(),
                width: 1.0,
                color: Color { a: 0.4, ..p.accent },
            },
            ..Default::default()
        });
    tooltip(gear, hint, tooltip::Position::Bottom).into()
}

/// The icon, drawn like everything else: no bundled font has a gear.
struct Gear(Color);

impl canvas::Program<Message> for Gear {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        const TEETH: usize = 8;
        let mut frame = Frame::new(renderer, bounds.size());
        let c = frame.center();
        let r = bounds.width.min(bounds.height) / 2.0 - 1.0;
        let pitch = std::f32::consts::TAU / TEETH as f32;
        let at = |radius: f32, angle: f32| {
            Point::new(c.x + radius * angle.sin(), c.y - radius * angle.cos())
        };
        let outline = Path::new(|b| {
            for i in 0..TEETH {
                let a = i as f32 * pitch;
                let root = at(r * 0.74, a - pitch * 0.30);
                if i == 0 {
                    b.move_to(root);
                } else {
                    b.line_to(root);
                }
                b.line_to(at(r, a - pitch * 0.17));
                b.line_to(at(r, a + pitch * 0.17));
                b.line_to(at(r * 0.74, a + pitch * 0.30));
            }
            b.close();
        });
        let stroke = Stroke::default()
            .with_color(self.0)
            .with_width(1.4)
            .with_line_join(LineJoin::Round);
        frame.stroke(&outline, stroke);
        frame.stroke(&Path::circle(c, r * 0.32), stroke);
        vec![frame.into_geometry()]
    }
}
