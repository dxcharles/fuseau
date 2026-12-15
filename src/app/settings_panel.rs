//! The settings that apply to every watch or to the window, in a panel
//! under the gear. Nothing is dimmed behind it: changes show at once.
use super::*;
use iced::widget::{
    canvas::{Frame, Geometry, LineJoin, Path, Stroke},
    column,
};
use iced::{Point, Rectangle, Renderer};

impl App {
    /// One face for every watch; "Mixed" while some watch has its own.
    pub(super) fn face_setting(
        &self,
    ) -> pick_list::PickList<'_, FaceKind, &'static [FaceKind], FaceKind, Message> {
        let mixed = self.settings.home_face.is_some()
            || self.settings.watches.iter().any(|w| w.face.is_some());
        face_picker(
            self.palette(),
            (!mixed).then(|| Self::global_face(&self.settings)),
            Message::SetGlobalFace,
            Look::Panel,
        )
        .placeholder("Mixed")
        .width(190)
    }

    /// One case for every watch; no dot is ringed while some watch has its
    /// own.
    pub(super) fn case_setting(&self) -> Element<'_, Message> {
        let mixed = self.settings.home_case.is_some()
            || self.settings.watches.iter().any(|w| w.case.is_some());
        swatches(
            self.palette(),
            "Case",
            &CaseMetal::ALL,
            |c| (c.name(), c.metal()),
            (!mixed).then(|| Self::global_case(&self.settings)),
            Message::SetGlobalCase,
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

    pub(super) fn settings_view(&self) -> Element<'_, Message> {
        let p = self.palette();
        let mut content = column![
            heading(p, "All watches"),
            setting(p, "Face", self.face_setting()),
            setting(p, "Case", self.case_setting()),
            setting(p, "Size", self.size_setting()),
            space().height(6),
            heading(p, "Window"),
            setting(p, "Theme", self.theme_setting()),
        ]
        .spacing(12);
        // Offered only where the renderer can actually show the desktop.
        if self.see_through {
            content = content.push(setting(p, "Opacity", self.opacity_setting()));
        }
        let switch = |on: bool, message: fn(bool) -> Message| {
            button(switch_track(p, on))
                .on_press(message(!on))
                .padding([4, 0])
                .style(|_, _| button::Style::default())
        };
        let content = content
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
        let panel = container(scrollable(container(content).padding([18, 22])))
            .width(370)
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
                        top: 70.0,
                        right: 36.0,
                        bottom: 16.0,
                        left: 16.0,
                    }),
            )
            .on_press(Message::ToggleSettings),
        )
    }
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

pub(super) fn gear_button<'a>(p: Palette, hint: &'a str, open: bool) -> Element<'a, Message> {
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
                ..Border::default()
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
