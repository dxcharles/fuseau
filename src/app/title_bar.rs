//! Shared by iced layout and the native window's hit testing. All coordinates
//! here are logical client coordinates. Only the native adapter converts DPI.
use iced::advanced::text::{Paragraph, Renderer, Text};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Action {
    Add,
    Settings,
}

/// The labels are shaped by the same renderer and font as the controls.
/// Only measure once. No font work on a resize or a paint.
fn controls_width(opacity: bool) -> f32 {
    static WIDTHS: std::sync::OnceLock<[f32; 2]> = std::sync::OnceLock::new();
    let widths = WIDTHS.get_or_init(|| {
        let label = |content: &str| {
            <iced::Renderer as Renderer>::Paragraph::with_text(Text {
                content,
                bounds: iced::Size::new(f32::INFINITY, f32::INFINITY),
                size: iced::Pixels(13.),
                line_height: Default::default(),
                font: iced::Font::DEFAULT,
                align_x: Default::default(),
                align_y: iced::alignment::Vertical::Center,
                shaping: Default::default(),
                wrapping: iced::advanced::text::Wrapping::None,
            })
            .min_width()
            .ceil()
        };
        // Face and theme selectors, 24 px swatches spaced by 2,
        // three padded size buttons, two sliders and gaps between groups.
        let swatches = (super::CaseMetal::ALL.len() + 1) as f32 * 26. - 2.;
        let names = [
            "Face for all",
            "Case for all",
            "Size",
            "S",
            "M",
            "L",
            "Roughness",
            "Softness",
            "Theme",
        ]
        .into_iter()
        .map(label)
        .sum::<f32>();
        let basic = 190.
            + 130.
            + swatches
            + 3. * 24.
            + 8.
            + 2. * Layout::SLIDER
            + names
            + 8. * 10.
            + 3. * 10.
            + 2. * 24.;
        [basic, basic + 20. + label("Opacity") + Layout::SLIDER]
    });
    widths[usize::from(opacity)]
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Insets {
    pub left: f32,
    pub right: f32,
    pub height: f32,
    pub resize: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Layout {
    pub width: f32,
    pub left: f32,
    pub right: f32,
    pub add: f32,
    pub wordmark_size: f32,
    pub top: f32,
    pub primary: f32,
    pub expanded: bool,
    pub split: bool,
}

impl Layout {
    pub const SECOND: f32 = 40.;
    pub const GEAR: f32 = 36.;
    pub const GAP: f32 = 8.;
    pub const PILL: f32 = 156.;
    pub const SHORT: f32 = 104.;
    pub const ICON: f32 = 36.;
    pub const SLIDER: f32 = 68.;

    pub fn new(width: f32, safe: Insets, hide: bool, full: bool, opacity: bool) -> Self {
        // Reserve the largest ink box of the bundled 32 px wordmark plus a gap.
        let brand = 96.;
        let fixed = Self::GAP + Self::GEAR;
        let edge = |inset: f32| if inset > 0. { inset + 16. } else { 24. };
        let regular = width - edge(safe.left) - edge(safe.right);
        let compact = hide || regular < brand + 112. + Self::PILL + fixed;
        let margin = |inset| if compact { inset + 12. } else { edge(inset) };
        let (mut left, mut right) = (margin(safe.left), margin(safe.right));
        let space = width - left - right - fixed - if compact { 64. } else { 112. };
        let split = space < Self::ICON;
        let add = if split {
            // A very large system caption gets a whole row of its own.
            left = 12.;
            right = 12.;
            Self::PILL
        } else if space >= brand + Self::PILL {
            Self::PILL
        } else if space >= brand + Self::SHORT {
            Self::SHORT
        } else {
            Self::ICON
        };
        // The wordmark itself is draggable. Fit it into that space even at
        // minimum width, keeping the same size when the actions slide away.
        let available = width - left - right - fixed - add;
        let wordmark_size = (32. * available / brand).floor().clamp(1., 32.);
        let top = if split {
            safe.height.max(36.)
        } else {
            safe.resize
        };
        let primary = if split {
            top + 44.
        } else {
            safe.height
                .max(if compact { 44. } else { 56. })
                .max(top + Self::GEAR)
        };
        let expanded = full && width >= controls_width(opacity);
        Self {
            width,
            left,
            right,
            add,
            wordmark_size,
            top,
            primary,
            expanded,
            split,
        }
    }

    pub fn total(self) -> f32 {
        self.primary + if self.expanded { Self::SECOND } else { 0. }
    }

    pub fn actions_start(self) -> f32 {
        self.width - self.right - Self::GEAR - Self::GAP - self.add
    }

    pub fn drag_end(self) -> f32 {
        if self.split {
            self.width
        } else {
            self.actions_start() - 4.
        }
    }

    pub fn drag_height(self) -> f32 {
        if self.split { self.top } else { self.primary }
    }

    /// Right padding that ends the second row under the gear's glyph, which
    /// sits 8 inside its button. Give way when the row needs the full width.
    pub fn controls_right(self, opacity: bool) -> f32 {
        (self.right + 8.)
            .min(self.width - controls_width(opacity) + 24.)
            .max(24.)
    }

    pub fn panel_right(self) -> f32 {
        self.right.min((self.width - 388. - 16.).max(12.))
    }
}

/// Shared only with the owning window. No renderer, widget references or
/// borrowed pointers cross the native message boundary.
#[derive(Debug, Default)]
pub(crate) struct State {
    pub insets: Option<Insets>,
    pub layout: Option<Layout>,
    pub menu_height: f32,
    pub caption_hover: bool,
    pub reduced_motion: bool,
}

pub(crate) type Frame = Arc<Mutex<State>>;

#[cfg(target_os = "macos")]
pub(super) mod macos;
