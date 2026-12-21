//! A draft stays local to the dialog until Apply. Use the same case and
//! watch renderers for the preview, including the current roughness.
use super::*;
use iced::widget::{
    Action,
    canvas::{Frame, Geometry, Path, Stroke, gradient},
    column,
};
use iced::{Point, Rectangle, Renderer, Size, touch};

#[derive(Debug, Clone, Copy)]
pub enum CaseTarget {
    All,
    Watch(Option<u64>),
}

impl CaseTarget {
    pub(super) fn choose(self, case: CaseMetal) -> Message {
        match self {
            Self::All => Message::SetGlobalCase(case),
            Self::Watch(id) => Message::SetWatchCase(id, case),
        }
    }

    pub(super) fn includes(self, id: Option<u64>) -> bool {
        match self {
            Self::All => true,
            Self::Watch(target) => target == id,
        }
    }
}

/// What the dialog is choosing a colour for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Case,
    Hands,
    Lettering,
    Dial,
}

impl Part {
    fn title(self) -> &'static str {
        match self {
            Self::Case => "Case color",
            Self::Hands => "Hands color",
            Self::Lettering => "Lettering color",
            Self::Dial => "Dial color",
        }
    }
}

/// The options of a row of dots, with a last one for a custom colour: the
/// chosen one, if a custom colour is chosen.
pub(super) fn with_custom<T: Copy>(
    options: &[T],
    selected: Option<T>,
    custom: fn([u8; 3]) -> T,
    is_custom: fn(T) -> bool,
) -> Vec<T> {
    let mut options = options.to_vec();
    options.push(selected.filter(|&s| is_custom(s)).unwrap_or(custom([0; 3])));
    options
}

pub(super) fn case_swatches<'a>(
    p: Palette,
    selected: Option<CaseMetal>,
    target: CaseTarget,
    look: Look,
) -> Element<'a, Message> {
    let mut options = CaseMetal::ALL.to_vec();
    options.push(match selected {
        Some(case @ CaseMetal::Custom(_)) => case,
        _ => CaseMetal::Custom([0; 3]),
    });
    swatches(
        p,
        "Case",
        &options,
        |c| (c.name(), c.metal()),
        selected,
        move |case| match case {
            CaseMetal::Custom(_) => Message::OpenCasePicker(target),
            _ => target.choose(case),
        },
        look,
    )
}

// Keep hue separate from the stored sRGB value, so crossing grey or black
// while dragging doesn't send the hue handle back to red.
#[derive(Clone, Copy)]
struct Hsv {
    h: f32,
    s: f32,
    v: f32,
}

impl Hsv {
    fn from_color(Color { r, g, b, .. }: Color, last_hue: f32) -> Self {
        let v = r.max(g).max(b);
        let d = v - r.min(g).min(b);
        let h = if d == 0. {
            last_hue
        } else if v == r {
            ((g - b) / d).rem_euclid(6.) / 6.
        } else if v == g {
            ((b - r) / d + 2.) / 6.
        } else {
            ((r - g) / d + 4.) / 6.
        };
        Self {
            h,
            s: if v == 0. { 0. } else { d / v },
            v,
        }
    }

    fn color(self) -> Color {
        let channel = |offset: f32| {
            let k = (offset + self.h * 6.) % 6.;
            self.v * (1. - self.s * k.min(4. - k).clamp(0., 1.))
        };
        Color::from_rgb(channel(5.), channel(3.), channel(1.))
    }
}

pub(super) struct CasePicker {
    pub(super) target: CaseTarget,
    pub(super) part: Part,
    pub(super) dial: canvas::Cache,
    hsv: Hsv,
    hex: String,
}

impl CasePicker {
    pub(super) fn new(target: CaseTarget, part: Part, color: Color) -> Self {
        Self {
            target,
            part,
            dial: canvas::Cache::new(),
            hsv: Hsv::from_color(color, 0.),
            hex: color.to_string().to_uppercase(),
        }
    }

    /// The colour typed in the hex field, if it is one.
    pub(super) fn valid(&self) -> Option<[u8; 3]> {
        let hex = self.hex.trim();
        if hex.starts_with('#') {
            crate::ui::face::parse_hex(hex)
        } else {
            crate::ui::face::parse_hex(&format!("#{hex}"))
        }
    }

    /// The colour under the handles.
    pub(super) fn preview(&self) -> [u8; 3] {
        let [r, g, b, _] = self.hsv.color().into_rgba8();
        [r, g, b]
    }

    #[cfg(test)]
    pub(super) fn preview_case(&self) -> CaseMetal {
        CaseMetal::Custom(self.preview())
    }

    /// The message that gives the watch, or all of them, this colour.
    pub(super) fn choose(&self, rgb: [u8; 3]) -> Message {
        let id = match self.target {
            CaseTarget::Watch(id) => id,
            CaseTarget::All => None,
        };
        match self.part {
            Part::Case => self.target.choose(CaseMetal::Custom(rgb)),
            Part::Hands => Message::SetWatchHands(id, Finish::Custom(rgb)),
            Part::Lettering => Message::SetWatchLettering(id, Finish::Custom(rgb)),
            Part::Dial => Message::SetWatchDial(id, DialColor::Custom(rgb)),
        }
    }

    /// The watch's look with the colour under the handles tried on.
    pub(super) fn try_on(&self, ctx: &mut Context<'_>) {
        let rgb = self.preview();
        match self.part {
            Part::Case => ctx.case = CaseMetal::Custom(rgb).metal(),
            Part::Hands => ctx.hands = Finish::Custom(rgb),
            Part::Lettering => ctx.lettering = Finish::Custom(rgb),
            Part::Dial => ctx.dial = DialColor::Custom(rgb),
        }
    }

    pub(super) fn change(&mut self, message: Message) {
        self.dial.clear();
        match message {
            Message::PickHue(h) => self.hsv.h = h,
            Message::PickTone(s, v) => {
                self.hsv.s = s;
                self.hsv.v = v;
            }
            Message::CaseHex(hex) => {
                self.hex = hex;
                if let Some([r, g, b]) = self.valid() {
                    self.hsv = Hsv::from_color(Color::from_rgb8(r, g, b), self.hsv.h);
                }
                return;
            }
            _ => return,
        }
        self.hex = crate::ui::face::hex_id(self.preview());
    }
}

impl App {
    pub(super) fn picker_watch(&self, target: CaseTarget) -> &Watch {
        std::iter::once(&self.home)
            .chain(&self.watches)
            .find(|w| target.includes(w.id))
            .unwrap_or(&self.home)
    }

    pub(super) fn case_dialog<'a>(
        &'a self,
        picker: &'a CasePicker,
        size: Size,
    ) -> Element<'a, Message> {
        let p = self.palette();
        let watch = self.picker_watch(picker.target);
        let wide = size.width >= 660.;
        let compact = size.height < if wide { 390. } else { 560. };
        let side = if wide {
            (size.width - 400.).min(size.height - 76.).min(410.)
        } else {
            (size.height - if compact { 252. } else { 348. }).clamp(50., 270.)
        };
        let preview = self.face_view(watch, side, false, Some(picker));
        let valid = picker.valid().is_some();
        let all = matches!(picker.target, CaseTarget::All);
        let title = if all { "All watches" } else { &watch.title };
        let input = text_input("#RRGGBB", &picker.hex)
            .font(iced::Font::MONOSPACE)
            .size(15)
            .width(108)
            .padding(7)
            .on_input(Message::CaseHex)
            .on_submit(Message::ApplyCase)
            .style(move |_, status| text_input::Style {
                background: p.background.into(),
                border: Border {
                    radius: 7.0.into(),
                    width: 1.,
                    color: Color {
                        a: if matches!(status, text_input::Status::Focused { .. }) {
                            1.
                        } else {
                            0.45
                        },
                        ..p.accent
                    },
                },
                value: p.label,
                icon: p.label,
                placeholder: p.muted,
                selection: Color { a: 0.4, ..p.accent },
            });
        let apply = button(text(if all { "Apply to all" } else { "Apply" }).size(14))
            .padding([6, 14])
            .on_press_maybe(valid.then_some(Message::ApplyCase))
            .style(move |_, status| button::Style {
                background: Some(
                    Color {
                        a: match status {
                            button::Status::Hovered => 0.48,
                            button::Status::Disabled => 0.08,
                            _ => 0.3,
                        },
                        ..p.accent
                    }
                    .into(),
                ),
                text_color: if valid { p.label } else { p.muted },
                border: Border {
                    radius: 18.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });
        let hsv = picker.hsv;
        let swatch = container(space())
            .width(30)
            .height(30)
            .style(move |_| container::Style {
                background: Some(hsv.color().into()),
                border: Border {
                    radius: 15.0.into(),
                    width: 1.,
                    color: p.muted,
                },
                ..Default::default()
            });
        let controls = column![
            row![
                text(picker.part.title())
                    .size(23)
                    .font(fonts::LABEL_ITALIC)
                    .color(p.label),
                space::horizontal(),
                text(title)
                    .size(13)
                    .color(p.muted)
                    .wrapping(text::Wrapping::None)
            ]
            .align_y(Center),
            canvas(Field::Tone(hsv))
                .width(Fill)
                .height(if compact { 74. } else { 156. }),
            canvas(Field::Hue(hsv.h)).width(Fill).height(22),
            row![
                swatch,
                input,
                text(if valid { "sRGB" } else { "Use #RRGGBB" })
                    .size(12)
                    .color(p.muted)
            ]
            .spacing(10)
            .align_y(Center),
            row![
                chip(p, "Cancel", Message::CloseSearch),
                space::horizontal(),
                apply
            ]
            .align_y(Center)
        ]
        .spacing(if compact { 6 } else { 12 })
        .width(if wide {
            310.
        } else {
            (size.width - 56.).min(324.)
        });
        let body: Element<'a, Message> = if wide {
            row![preview, controls].spacing(24).align_y(Center).into()
        } else if size.height < 302. {
            // On a tall system caption, keep the actions in view even when
            // the live swatch is the only preview that fits.
            controls.into()
        } else {
            column![preview, controls].spacing(8).align_x(Center).into()
        };
        let dialog = container(body)
            .padding(if compact { 10 } else { 18 })
            .style(move |_| container::Style {
                background: Some(p.panel.into()),
                border: Border {
                    radius: 16.0.into(),
                    width: 1.,
                    color: Color {
                        a: 0.35,
                        ..p.accent
                    },
                },
                ..Default::default()
            });
        opaque(
            mouse_area(
                container(opaque(dialog))
                    .center(Fill)
                    .style(move |_| container::Style {
                        background: Some(p.scrim.into()),
                        ..Default::default()
                    }),
            )
            .on_press(Message::CloseSearch),
        )
    }
}

pub(super) fn spectrum() -> iced::gradient::Linear {
    let mut gradient = iced::gradient::Linear::new(iced::Radians(std::f32::consts::FRAC_PI_2));
    for i in 0..=6 {
        let h = i as f32 / 6.;
        gradient = gradient.add_stop(h, Hsv { h, s: 1., v: 1. }.color());
    }
    gradient
}

enum Field {
    Hue(f32),
    Tone(Hsv),
}

#[derive(Default)]
enum Dragging {
    #[default]
    Idle,
    Mouse,
    Finger(touch::Finger),
}

impl canvas::Program<Message> for Field {
    type State = Dragging;

    fn update(
        &self,
        state: &mut Dragging,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        let position = match *event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if cursor.is_over(bounds) =>
            {
                *state = Dragging::Mouse;
                cursor.position()?
            }
            Event::Mouse(mouse::Event::CursorMoved { position })
                if matches!(state, Dragging::Mouse) =>
            {
                position
            }
            Event::Touch(touch::Event::FingerPressed { id, position })
                if bounds.contains(position) =>
            {
                *state = Dragging::Finger(id);
                position
            }
            Event::Touch(touch::Event::FingerMoved { id, position }) if matches!(state, Dragging::Finger(f) if *f == id) => {
                position
            }
            Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. })
            | Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Window(window::Event::Unfocused) => {
                *state = Dragging::Idle;
                return None;
            }
            _ => return None,
        };
        let x = ((position.x - bounds.x) / bounds.width).clamp(0., 1.);
        let y = ((position.y - bounds.y) / bounds.height).clamp(0., 1.);
        Some(
            Action::publish(match self {
                Self::Hue(_) => Message::PickHue(x),
                Self::Tone(_) => Message::PickTone(x, 1. - y),
            })
            .and_capture(),
        )
    }

    fn mouse_interaction(
        &self,
        state: &Dragging,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if cursor.is_over(bounds) || !matches!(state, Dragging::Idle) {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _: &Dragging,
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let horizontal = gradient::Linear::new(Point::ORIGIN, Point::new(w, 0.));
        let center = match *self {
            Self::Tone(hsv) => {
                // Anchor intermediate values too. The GPU renderer eases
                // between gradient stops, while saturation is linear in x.
                let mut saturation = horizontal;
                let mut shade = gradient::Linear::new(Point::ORIGIN, Point::new(0., h));
                for i in 0..=7 {
                    let t = i as f32 / 7.;
                    saturation = saturation.add_stop(
                        t,
                        Hsv {
                            h: hsv.h,
                            s: t,
                            v: 1.,
                        }
                        .color(),
                    );
                    shade = shade.add_stop(
                        t,
                        Color {
                            a: t,
                            ..Color::BLACK
                        },
                    );
                }
                frame.fill_rectangle(Point::ORIGIN, bounds.size(), saturation);
                frame.fill_rectangle(Point::ORIGIN, bounds.size(), shade);
                Point::new(hsv.s * w, (1. - hsv.v) * h)
            }
            Self::Hue(hue) => {
                let mut gradient = horizontal;
                for stop in spectrum().stops.into_iter().flatten() {
                    gradient = gradient.add_stop(stop.offset, stop.color);
                }
                frame.fill_rectangle(Point::ORIGIN, bounds.size(), gradient);
                Point::new(hue * w, h * 0.5)
            }
        };
        let ring = Path::circle(center, 6.);
        for (width, color) in [(4., Color::BLACK), (2., Color::WHITE)] {
            frame.stroke(&ring, Stroke::default().with_width(width).with_color(color));
        }
        vec![frame.into_geometry()]
    }
}
