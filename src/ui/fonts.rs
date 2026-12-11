//! Bundled fonts, so dials render identically on macOS, Linux and Windows.
//! Cormorant Garamond — SIL Open Font License 1.1 (assets/fonts/OFL.txt).
//! "Fuseau Dial" is derived from it with lining figures as the default
//! (see tools/make_dial_font.py).
//!
//! Static cuts are used on purpose: cosmic-text only renders a variable font
//! at its default instance and silently falls back to a system font for any
//! other requested weight.

use iced::Font;
use iced::font::{Family, Style, Weight};

/// Font files to register with the application at startup.
pub const BUNDLED: [&[u8]; 3] = [
    include_bytes!("../../assets/fonts/FuseauDial-SemiBoldItalic.ttf"),
    include_bytes!("../../assets/fonts/FuseauDial-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/CormorantGaramond-MediumItalic.ttf"),
];

const DIAL: Family = Family::Name("Fuseau Dial");
const TEXT: Family = Family::Name("Cormorant Garamond");

/// Classical italic numerals and the dial wordmark.
pub const DIAL_ITALIC: Font = Font {
    family: DIAL,
    style: Style::Italic,
    weight: Weight::Semibold,
    ..Font::DEFAULT
};

/// Small print and the date disc.
pub const DIAL_ROMAN: Font = Font {
    family: DIAL,
    weight: Weight::Semibold,
    ..Font::DEFAULT
};

/// City names under each watch.
pub const LABEL_ITALIC: Font = Font {
    family: TEXT,
    style: Style::Italic,
    weight: Weight::Medium,
    ..Font::DEFAULT
};
