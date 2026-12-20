//! A live preview stays visible while the controls scroll independently.
use super::*;
use iced::widget::column;

impl Watch {
    fn low_contrast(&self) -> bool {
        let dark = self.face == FaceKind::Nuit
            || self.dial_color.dark()
            || (self.dial_color == DialColor::Original
                && matches!(
                    self.face,
                    FaceKind::Aviateur | FaceKind::Plongeur | FaceKind::Octogone
                ));
        dark && (self.dark_hands() || self.lettering.dark())
    }

    pub(super) fn dark_hands(&self) -> bool {
        self.hands.dark()
            || (self.hands == Finish::Original
                && matches!(
                    self.face,
                    FaceKind::Email | FaceKind::Guilloche | FaceKind::Grande | FaceKind::Bauhaus
                ))
    }
}

impl App {
    fn watch_pickers<'a>(&self, w: &Watch, look: Look) -> iced::widget::Column<'a, Message> {
        let p = self.palette();
        let id = w.id;
        let compact = matches!(look, Look::OnWatch);
        let face = face_picker(p, Some(w.face), move |f| Message::SetWatchFace(id, f), look);
        let face: Element<'a, Message> = if compact {
            face.into()
        } else {
            column![
                text("Watch face")
                    .font(fonts::LABEL_ITALIC)
                    .size(21)
                    .color(p.label),
                face.width(Fill)
            ]
            .spacing(10)
            .into()
        };
        let pickers = column![
            face,
            case_swatches(p, Some(w.case), CaseTarget::Watch(id), look),
            swatches(
                p,
                "Hands",
                &with_custom(&Finish::ALL, Some(w.hands), Finish::Custom, |f| {
                    matches!(f, Finish::Custom(_))
                }),
                |f| (f.name(), f.metal()),
                Some(w.hands),
                move |f| match f {
                    Finish::Custom(_) => Message::OpenColorPicker(Part::Hands, id),
                    _ => Message::SetWatchHands(id, f),
                },
                look
            ),
            swatches(
                p,
                "Lettering",
                &with_custom(&Finish::LETTERING, Some(w.lettering), Finish::Custom, |f| {
                    matches!(f, Finish::Custom(_))
                }),
                |f| (f.name(), f.metal()),
                Some(w.lettering),
                move |f| match f {
                    Finish::Custom(_) => Message::OpenColorPicker(Part::Lettering, id),
                    _ => Message::SetWatchLettering(id, f),
                },
                look
            ),
        ]
        .spacing(if compact { 4 } else { 10 })
        .align_x(if compact { Right } else { iced::Left });
        // Offered on every face whose dial is not itself the design.
        let pickers = if w.face.dial_colors() {
            pickers.push(swatches(
                p,
                "Dial",
                &with_custom(
                    &DialColor::ALL,
                    Some(w.dial_color),
                    DialColor::Custom,
                    |d| matches!(d, DialColor::Custom(_)),
                ),
                |d| {
                    let metal = d.color().map(|c| Metal {
                        light: Color {
                            r: c.r + (1.0 - c.r) * 0.35,
                            g: c.g + (1.0 - c.g) * 0.35,
                            b: c.b + (1.0 - c.b) * 0.35,
                            a: 1.0,
                        },
                        mid: c,
                        dark: Color {
                            r: c.r * 0.6,
                            g: c.g * 0.6,
                            b: c.b * 0.6,
                            a: 1.0,
                        },
                        bezel: c,
                        polish: 1.0,
                    });
                    (d.name(), metal)
                },
                Some(w.dial_color),
                move |d| match d {
                    DialColor::Custom(_) => Message::OpenColorPicker(Part::Dial, id),
                    _ => Message::SetWatchDial(id, d),
                },
                look,
            ))
        } else {
            pickers
        };
        // Offered only on faces where the date window is optional.
        if w.face.optional_date() {
            pickers.push(switch(
                p,
                "Date window",
                w.date,
                Message::SetWatchDate(id, !w.date),
            ))
        } else {
            pickers
        }
    }

    pub(super) fn hover_controls<'a>(&self, w: &Watch, index: usize) -> Element<'a, Message> {
        let p = self.palette();
        let mut actions = row![chip(p, "Edit", Message::Edit(index))].spacing(4);
        if let Some(id) = w.id {
            if index > 1 {
                actions = actions.push(chip(p, "‹", Message::Move(id, -1)));
            }
            if index < self.watches.len() {
                actions = actions.push(chip(p, "›", Message::Move(id, 1)));
            }
            actions = actions.push(chip(p, "×", Message::Remove(id)));
        } else {
            actions = actions.push(chip(
                p,
                "Change city",
                Message::OpenSearch(SearchMode::Home),
            ));
            if self.settings.home.is_some() {
                actions = actions.push(chip(p, "Use system", Message::ResetHome));
            }
        }
        column![actions, self.watch_pickers(w, Look::OnWatch)]
            .spacing(4)
            .align_x(Right)
            .into()
    }
    pub(super) fn editor_view<'a>(
        &'a self,
        index: usize,
        size: iced::Size,
    ) -> Element<'a, Message> {
        let p = self.palette();
        let w = std::iter::once(&self.home)
            .chain(&self.watches)
            .nth(index)
            .unwrap_or(&self.home);
        let id = w.id;
        let wide = size.width >= 760.;
        let side = if wide {
            (size.width - 448.).min(size.height - 176.).min(500.)
        } else {
            (size.height * 0.35)
                .min(size.width - 44.)
                .min(290.)
                .min((size.height - 284.).max(80.))
        };
        let preview = self.watch_view(w, side, true);
        let pickers = self.watch_pickers(w, Look::Editor);
        let levels = column![]
            .spacing(8)
            .push(level_slider(p, "Case roughness", w.matte, move |v| {
                Message::SetWatchMatte(id, v)
            }))
            .push(level_slider(p, "Dial softness", w.subsurface, move |v| {
                Message::SetWatchSubsurface(id, v)
            }));
        let mut content = pickers;
        if w.low_contrast() {
            content = content.push(
                row![
                    text("Low contrast").size(13).color(p.label),
                    space::horizontal(),
                    chip(p, "Improve contrast", Message::ImproveContrast(id))
                ]
                .align_y(Center),
            );
        }
        content = content.push(levels).push(space().height(4));
        let mut actions = row![chip(
            p,
            "Change city",
            Message::OpenSearch(id.map_or(SearchMode::Home, SearchMode::Change))
        )]
        .spacing(6);
        if let Some(id) = id {
            if index > 1 {
                actions = actions.push(chip(p, "Earlier", Message::Move(id, -1)));
            }
            if index < self.watches.len() {
                actions = actions.push(chip(p, "Later", Message::Move(id, 1)));
            }
            content = content.push(actions).push(space().height(5)).push(chip(
                p,
                "Remove watch",
                Message::Remove(id),
            ));
        } else {
            if self.settings.home.is_some() {
                actions = actions.push(chip(p, "Use system", Message::ResetHome));
            }
            content = content.push(actions);
        }
        // Only the settings scroll. Keep the exit next to them at every size.
        let done = container(pill(p, "Done", "Enter", Message::Done))
            .center_x(Fill)
            .padding([if size.height < 500. { 6 } else { 14 }, 0]);
        let controls = container(column![
            scrollable(container(content).padding([16, 18]).width(Fill)).height(Fill),
            done,
        ])
        .width(if wide {
            374.
        } else {
            (size.width - 24.).min(440.)
        })
        .height(if wide {
            (size.height - 98.).min(612.)
        } else {
            (size.height - side - 138.).max(90.)
        })
        .style(move |_| container::Style {
            background: Some(p.panel.into()),
            border: Border {
                width: 1.,
                color: Color {
                    a: 0.35,
                    ..p.accent
                },
                radius: 14.0.into(),
            },
            ..Default::default()
        });
        let body: Element<'a, Message> = if wide {
            row![preview, controls].align_y(Center).spacing(32).into()
        } else {
            column![preview, controls].align_x(Center).spacing(8).into()
        };
        let nav = row![
            chip(p, "Previous", Message::StepEditor(-1)),
            text(format!("{} / {}", index + 1, self.watches.len() + 1))
                .size(13)
                .color(p.muted),
            chip(p, "Next", Message::StepEditor(1))
        ]
        .spacing(10)
        .align_y(Center);
        opaque(
            container(
                column![
                    container(nav).max_width(940).width(Fill),
                    container(body).center(Fill)
                ]
                .align_x(Center)
                .spacing(8),
            )
            .padding(if wide { 24 } else { 12 })
            .center(Fill)
            .style(move |_| container::Style {
                background: Some(p.background.into()),
                ..Default::default()
            }),
        )
    }
}
