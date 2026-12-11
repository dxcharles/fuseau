//! Window colour themes: the colours around the watches (background,
//! panels, text, controls). The watches themselves keep their own metals
//! and dials.

use iced::{Color, Theme};

const fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Colours of the window chrome.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub background: Color,
    /// Search panel, toasts, dropdown menus.
    pub panel: Color,
    /// City names and primary text.
    pub label: Color,
    /// Secondary text.
    pub muted: Color,
    /// Borders, highlights, active controls.
    pub accent: Color,
    /// Base of the small controls floating over a watch.
    pub chip: Color,
    /// Backdrop dimming behind the search panel.
    pub scrim: Color,
    pub dark: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeKind {
    /// Warm brown, rose-gold accents.
    Espresso,
    /// Neutral charcoal, steel accents.
    Graphite,
    /// Deep navy, blued-steel accents.
    Midnight,
    /// Dark green, patina accents.
    Verdigris,
    /// Warm off-white, light.
    Ivory,
    /// Cool white, light.
    Porcelain,
}

impl ThemeKind {
    pub const ALL: [ThemeKind; 6] = [
        ThemeKind::Graphite,
        ThemeKind::Espresso,
        ThemeKind::Midnight,
        ThemeKind::Verdigris,
        ThemeKind::Ivory,
        ThemeKind::Porcelain,
    ];

    /// Stable id stored in settings.
    pub fn id(self) -> &'static str {
        match self {
            ThemeKind::Espresso => "espresso",
            ThemeKind::Graphite => "graphite",
            ThemeKind::Midnight => "midnight",
            ThemeKind::Verdigris => "verdigris",
            ThemeKind::Ivory => "ivory",
            ThemeKind::Porcelain => "porcelain",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            ThemeKind::Espresso => "Espresso",
            ThemeKind::Graphite => "Graphite",
            ThemeKind::Midnight => "Midnight",
            ThemeKind::Verdigris => "Verdigris",
            ThemeKind::Ivory => "Ivory",
            ThemeKind::Porcelain => "Porcelain",
        }
    }

    pub fn palette(self) -> Palette {
        let dark_scrim = Color::from_rgba8(0, 0, 0, 0.55);
        match self {
            ThemeKind::Espresso => Palette {
                background: rgb(0x171412),
                panel: rgb(0x241F1B),
                label: rgb(0xEEE4D3),
                muted: rgb(0x9A8F80),
                accent: rgb(0xD69D7A),
                chip: rgb(0x100D0B),
                scrim: dark_scrim,
                dark: true,
            },
            ThemeKind::Graphite => Palette {
                background: rgb(0x161718),
                panel: rgb(0x232527),
                label: rgb(0xE8E9EB),
                muted: rgb(0x8E9196),
                accent: rgb(0xA9B2BE),
                chip: rgb(0x0E0F10),
                scrim: dark_scrim,
                dark: true,
            },
            ThemeKind::Midnight => Palette {
                background: rgb(0x0D1220),
                panel: rgb(0x172036),
                label: rgb(0xE3E8F4),
                muted: rgb(0x8590AA),
                accent: rgb(0x7C9CE0),
                chip: rgb(0x090D18),
                scrim: dark_scrim,
                dark: true,
            },
            ThemeKind::Verdigris => Palette {
                background: rgb(0x0F1714),
                panel: rgb(0x1A2520),
                label: rgb(0xE2ECE6),
                muted: rgb(0x86998F),
                accent: rgb(0x6FB39A),
                chip: rgb(0x0A110E),
                scrim: dark_scrim,
                dark: true,
            },
            ThemeKind::Ivory => Palette {
                background: rgb(0xF1EDE5),
                panel: rgb(0xFBF9F5),
                label: rgb(0x2A2622),
                muted: rgb(0x655E55),
                accent: rgb(0x9A6444),
                chip: rgb(0xFBF9F5),
                scrim: Color::from_rgba8(0x20, 0x1A, 0x14, 0.35),
                dark: false,
            },
            ThemeKind::Porcelain => Palette {
                background: rgb(0xECEFF3),
                panel: rgb(0xFFFFFF),
                label: rgb(0x1F2329),
                muted: rgb(0x5A616B),
                accent: rgb(0x3D5A8A),
                chip: rgb(0xFFFFFF),
                scrim: Color::from_rgba8(0x10, 0x18, 0x28, 0.35),
                dark: false,
            },
        }
    }

    /// The iced theme, so built-in widgets (text input, scrollbar) match.
    pub fn iced_theme(self) -> Theme {
        let p = self.palette();
        let base = if p.dark {
            iced::theme::Palette::DARK
        } else {
            iced::theme::Palette::LIGHT
        };
        Theme::custom(
            self.name(),
            iced::theme::Palette {
                background: p.panel,
                text: p.label,
                primary: p.accent,
                ..base
            },
        )
    }
}

/// Shown in the theme dropdown.
impl std::fmt::Display for ThemeKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        for t in ThemeKind::ALL {
            assert_eq!(ThemeKind::from_id(t.id()), Some(t));
        }
    }

    /// Text must stay readable on every background (WCAG AA, 4.5:1).
    #[test]
    fn text_contrast() {
        fn lum(c: Color) -> f32 {
            let f = |v: f32| {
                if v <= 0.040_45 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
        }
        fn contrast(a: Color, b: Color) -> f32 {
            let (x, y) = (lum(a), lum(b));
            (x.max(y) + 0.05) / (x.min(y) + 0.05)
        }
        for t in ThemeKind::ALL {
            let p = t.palette();
            for bg in [p.background, p.panel] {
                assert!(contrast(p.label, bg) >= 4.5, "{t} label");
                assert!(contrast(p.muted, bg) >= 4.5, "{t} muted");
            }
        }
    }
}
