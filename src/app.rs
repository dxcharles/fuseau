use std::time::{Duration, Instant};

use iced::event::{self, Event};
use iced::keyboard::{self, Key, key::Named};
use iced::mouse;
use iced::widget::{
    button, canvas, column, container, hover, mouse_area, opaque, overlay, pick_list, row,
    scrollable, shader, slider, space, stack, text, text_input, tooltip,
};
use iced::{
    Background, Border, Center, Color, Element, Fill, Right, Subscription, Task, Theme, Top, window,
};
use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::complications::{self, Calendar};
use crate::geo::{self, City, Hit};
use crate::movement::{Escapement, hand_angles};
use crate::placement;
use crate::settings::{
    FRAME_RATES, MAX_HAND_WEIGHT, MIN_OPACITY, SCALES, Scale, Settings, TitleBar, WatchConfig,
    WatchSize,
};
use crate::solar::{Daylight, Site};
use crate::time::{Reading, SmoothClock};
use crate::ui::face::{CaseMetal, Context, DialColor, FaceKind, Finish, Metal, WatchFace};
use crate::ui::fonts;
use crate::ui::passes;
use crate::ui::theme::{Palette, ThemeKind};
use crate::ui::traced;
use crate::update;

mod case_picker;
use case_picker::{CasePicker, CaseTarget, Part, case_swatches, with_custom};
mod editor;
mod menu_bar;
mod settings_panel;
pub(crate) mod title_bar;

const TOAST_DURATION: Duration = Duration::from_secs(8);
/// How long the pointer rests on a watch before its controls appear, so
/// they don't flash up while it merely passes over.
const HOVER_DELAY: Duration = Duration::from_millis(1200);
/// A drag sends a stream of places and sizes: save where it ends.
const WINDOW_SAVE_DELAY: Duration = Duration::from_millis(500);
/// Controls already showing survive the pointer leaving for this long:
/// a slip off the edge, or a trip into an open dropdown.
const HOVER_GRACE: Duration = Duration::from_secs(1);
/// Controls showing over a watch are put away once the pointer has sat
/// still on it, untouched, for this long.
const HOVER_IDLE: Duration = Duration::from_secs(5);
/// How often a running Fuseau asks whether a newer release is out.
const UPDATE_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// The watch the pointer is resting on (or last rested on).
#[derive(Debug, Clone, Copy)]
struct Hover {
    /// None: the home watch.
    id: Option<u64>,
    since: Instant,
    /// When the pointer last moved over the watch or used its controls.
    active: Instant,
    /// When the pointer left, if it has.
    left: Option<Instant>,
}

impl Hover {
    /// The pointer has rested long enough for the controls to show.
    fn ready(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= HOVER_DELAY
    }

    /// The pointer rested, and has moved or used the controls recently.
    fn attended(&self, now: Instant) -> bool {
        self.ready(now) && now.saturating_duration_since(self.active) < HOVER_IDLE
    }

    /// The controls are up. They stay while the pointer is away in one of
    /// their dropdowns, which counts as using them.
    fn shown(&self, now: Instant) -> bool {
        self.ready(now) && (self.left.is_some() || self.attended(now))
    }

    /// The pointer moved over the watch, or used its controls. Controls
    /// put away for idleness come back after a fresh wait.
    fn stir(&mut self, now: Instant) {
        if self.ready(now) && !self.attended(now) {
            self.since = now;
        }
        self.active = now;
    }

    /// The pointer entered watch `id`: carry on if it only just left the
    /// same watch with its controls showing, else start the wait afresh.
    fn enter(hover: Option<Hover>, id: Option<u64>, now: Instant) -> Hover {
        match hover {
            Some(h)
                if h.id == id
                    && h.left.is_none_or(|left| {
                        h.attended(left) && now.saturating_duration_since(left) < HOVER_GRACE
                    }) =>
            {
                Hover {
                    active: now,
                    left: None,
                    ..h
                }
            }
            _ => Hover {
                id,
                since: now,
                active: now,
                left: None,
            },
        }
    }
}
const SEARCH_RESULTS: usize = 8;

fn search_input_id() -> iced::widget::Id {
    iced::widget::Id::new("city-search")
}

/// A watch on screen: what it shows plus its cached dial.
struct Watch {
    /// None for the home watch, which cannot be removed.
    id: Option<u64>,
    title: String,
    tz: TimeZone,
    face: FaceKind,
    case: CaseMetal,
    hands: Finish,
    lettering: Finish,
    dial_color: DialColor,
    /// Show the date window where the face makes it optional.
    date: bool,
    /// Print the date as a roulette disc, where the face has a single one.
    roulette: bool,
    /// How matte the case is, 0..=1.
    matte: f32,
    /// How far light scatters beneath the dial, 0..=1.
    subsurface: f32,
    /// How much thicker than designed the hands are, 0..=1.
    hand_weight: f32,
    /// South of the equator the moon waxes from the left.
    southern: bool,
    site: Option<Site>,
    daylight: std::cell::OnceCell<Option<Daylight>>,
    reading: Reading,
    /// Static dial geometry; cleared when what it shows changes.
    dial: canvas::Cache,
    dial_key: u64,
}

impl Watch {
    // Resolve this once per city and civil date, even with the editor
    // and a custom colour preview rendering the same watch.
    fn solar_day(&self) -> Option<&Daylight> {
        if self.face != FaceKind::Astronomique {
            return None;
        }
        let site = self.site?;
        self.daylight
            .get_or_init(|| Daylight::on(self.reading.date, &self.tz, site))
            .as_ref()
    }

    fn new(
        id: Option<u64>,
        title: String,
        tz: TimeZone,
        face: FaceKind,
        city: Option<&City>,
        now: Timestamp,
        local: &TimeZone,
    ) -> Self {
        let reading = Reading::new(now, &tz, local_date(now, local));
        Self {
            id,
            title,
            tz,
            face,
            case: CaseMetal::Original,
            hands: Finish::Original,
            lettering: Finish::Original,
            dial_color: DialColor::Original,
            date: false,
            roulette: false,
            matte: 0.0,
            subsurface: 0.0,
            hand_weight: 0.0,
            southern: city.is_some_and(|city| city.lat < 0.0),
            site: city.and_then(Site::from_city),
            daylight: std::cell::OnceCell::new(),
            reading,
            dial: canvas::Cache::new(),
            dial_key: u64::MAX,
        }
    }
}

fn local_date(now: Timestamp, local: &TimeZone) -> jiff::civil::Date {
    now.to_zoned_datetime(local.clone()).date()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchMode {
    /// Add a new watch.
    Add,
    /// Choose the city the home watch is named after.
    Home,
    /// Choose another city for the watch with this id.
    Change(u64),
}

// Equal-height rows make this independent of the window height. The
// selected row lands at the same fraction of the viewport as of the list.
fn reveal_result(search: &Search) -> Task<Message> {
    let last = search.results.len().saturating_sub(1).max(1);
    iced::widget::operation::snap_to(
        "city-results",
        scrollable::RelativeOffset {
            x: 0.0,
            y: search.selected as f32 / last as f32,
        },
    )
}

struct Search {
    mode: SearchMode,
    query: String,
    results: Vec<Hit>,
    selected: usize,
}

/// A press on a watch. Released where it landed, it is a click and opens
/// the editor. Once the pointer has moved it is a drag, which carries the
/// watch to a new place in the grid.
struct Drag {
    /// None: the home watch.
    id: Option<u64>,
    /// Order before the drag, restored if it is cancelled.
    original: Vec<Option<u64>>,
    /// Where on the watch the press landed, once the pointer has told.
    origin: Option<iced::Point>,
    /// The pointer has moved too far for a click: the watch is in hand.
    lifted: bool,
    /// Where the pointer is in the window, to draw the watch in hand there.
    at: Option<iced::Point>,
}

/// How long the grid's places take to show once a watch is picked up, and
/// to go once it is put down.
const SLOTS_IN: Duration = Duration::from_millis(120);
const SLOTS_OUT: Duration = Duration::from_millis(200);
/// The watch in hand is drawn this much smaller than the ones in the grid.
const IN_HAND: f32 = 0.82;
/// Carrying a watch this close to the top or bottom of the grid scrolls it,
/// at up to this many pixels a second.
const SCROLL_EDGE: f32 = 56.0;
const SCROLL_SPEED: f32 = 900.0;

/// How far the pointer may slip between press and release for a click
/// still to be one. A finger pressing on a trackpad rarely holds still.
const DRAG_SLOP: f32 = 6.0;

/// What a toast's Undo puts back.
enum Undo {
    /// A removed watch, at its position.
    /// A removed watch: where it was, and where the home watch was then.
    Watch(usize, Box<WatchConfig>, usize),
    /// The settings as they were before a reset.
    Settings(Box<Settings>),
    Shared(SharedField, Box<Settings>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SharedField {
    Face,
    Case,
    Matte,
    Softness,
    HandWeight,
}

impl SharedField {
    /// Restore just this field. A later explicit choice on an individual
    /// watch wins, and the user may have reordered or renamed watches.
    fn restore(self, settings: &mut Settings, before: Settings) {
        macro_rules! restore {
            ($key:ident, $home:ident) => {{
                settings.$key = before.$key;
                if settings.$home.is_none() {
                    settings.$home = before.$home;
                }
                for w in &mut settings.watches {
                    if w.$key.is_none()
                        && let Some(old) = before.watches.iter().find(|old| old.id == w.id)
                    {
                        w.$key = old.$key.clone();
                    }
                }
            }};
        }
        match self {
            Self::Face => restore!(face, home_face),
            Self::Case => restore!(case, home_case),
            Self::Matte => restore!(matte, home_matte),
            Self::Softness => restore!(subsurface, home_subsurface),
            Self::HandWeight => restore!(hand_weight, home_hand_weight),
        }
    }
}

struct Toast {
    message: String,
    /// What Undo puts back.
    undo: Option<Undo>,
    until: Instant,
}

pub struct App {
    clock: SmoothClock,
    now: Timestamp,
    /// Days since new moon, shared by every watch.
    moon_age: f64,
    last_frame: Instant,
    window: Option<window::Id>,
    title: title_bar::Frame,
    /// Keyboard focus within the integrated row, independent of pointer hover.
    title_focus: Option<title_bar::Action>,
    startup_bar: TitleBar,
    force_system: bool,
    /// The earliest the next frame may be drawn, under the frame-rate cap.
    frame_due: Instant,
    /// When to look where the window has got to and save that: once it
    /// has stopped moving and resizing.
    window_save: Option<Instant>,
    zone_checked: Instant,
    local_tz: TimeZone,
    escapement: Escapement,
    settings: Settings,
    read_only: bool,
    home: Watch,
    watches: Vec<Watch>,
    search: Option<Search>,
    toast: Option<Toast>,
    drag: Option<Drag>,
    /// How far the grid's places have come into view while a watch is
    /// carried, 0..=1.
    slots: f32,
    /// The window's size as last laid out, to scroll a drag near its edge.
    laid_out: std::cell::Cell<iced::Size>,
    /// Index zero represents home. Move operations follow the edited watch.
    editing: Option<usize>,
    case_picker: Option<CasePicker>,
    preview: canvas::Cache,
    added: Option<(u64, Instant)>,
    pending_level: Option<(SharedField, Box<Settings>)>,
    hover: Option<Hover>,
    /// Where the pointer last was on a watch (None: the home watch).
    pointer: Option<(Option<u64>, iced::Point)>,
    /// Built from the theme setting; kept so it isn't rebuilt every frame.
    theme: Theme,
    /// The renderer can show the desktop through the window. False until
    /// the window has opened and been asked.
    see_through: bool,
    /// iced draws with the GPU, so the ray-traced renderer can run.
    gpu: bool,
    settings_open: bool,
    /// The menu row, when it hides itself.
    reveal: menu_bar::Reveal,
    /// A release newer than this program, once GitHub has told of one.
    update: Option<update::Version>,
    /// When to ask again; None asks at the next frame.
    update_due: Option<Instant>,
    /// How the check the user asked for in the settings stands.
    asked: Asked,
}

/// A check for a newer release that the user asked for. The daily one
/// says nothing unless it finds a release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Asked {
    /// Not since the settings were opened.
    #[default]
    Not,
    /// The answer is on its way.
    Asking,
    /// This is the latest release.
    Current,
    /// GitHub gave no answer.
    Silent,
}

#[derive(Debug, Clone)]
pub enum Message {
    Frame(Instant),
    OpenSearch(SearchMode),
    CloseSearch,
    Query(String),
    SearchMove(i32),
    SearchSubmit,
    Pick(usize),
    Remove(u64),
    Move(Option<u64>, i32),
    /// Pointer pressed on a watch (None: the home watch). It becomes a
    /// drag if the pointer moves, and is a click otherwise.
    DragStart(Option<u64>),
    /// Pointer entered a watch (None: the home watch): its controls show
    /// once it has rested there, and a watch being dragged moves here.
    DragOver(Option<u64>),
    /// Pointer left a watch (None: the home watch).
    Leave(Option<u64>),
    /// Pointer moved over a watch (None: the home watch), to this point of
    /// its card.
    Stir(Option<u64>, iced::Point),
    /// Left button released anywhere.
    DragEnd,
    CancelDrag,
    /// Where in the window the pointer is, while a watch is pressed.
    DragAt(iced::Point),
    Edit(usize),
    EditCurrent,
    Done,
    StepEditor(i32),
    ImproveContrast(Option<u64>),
    ResetHome,
    SetGlobalFace(FaceKind),
    SetTheme(ThemeKind),
    /// One case metal for every watch.
    SetGlobalCase(CaseMetal),
    /// Set one watch's case metal (None: the home watch).
    SetWatchCase(Option<u64>, CaseMetal),
    OpenCasePicker(CaseTarget),
    /// The same dialog, for one watch's hands, lettering or dial.
    OpenColorPicker(Part, Option<u64>),
    PickHue(f32),
    PickTone(f32, f32),
    CaseHex(String),
    ApplyCase,
    /// Set the finish of one watch's hands (None: the home watch).
    SetWatchHands(Option<u64>, Finish),
    /// Set the finish of one watch's dial lettering (None: the home watch).
    SetWatchLettering(Option<u64>, Finish),
    /// Set one watch's dial colour (None: the home watch).
    SetWatchDial(Option<u64>, DialColor),
    /// Show or hide one watch's optional date window (None: the home watch).
    SetWatchDate(Option<u64>, bool),
    /// Print one watch's date as a roulette disc, or as the face has it.
    SetWatchRoulette(Option<u64>, bool),
    /// Set one watch's face (None: the home watch).
    SetWatchFace(Option<u64>, FaceKind),
    SetSize(WatchSize),
    /// The window has opened: find out whether it can be see-through.
    WindowOpened(window::Id),
    #[cfg(target_os = "macos")]
    WindowMetrics(window::Id),
    /// The window was moved, or resized if the flag is set.
    WindowMoved(window::Id, bool),
    /// How the window stands, now that it has come to rest.
    WindowSeen(placement::Seen),
    SeeThrough(bool),
    /// Background opacity while the slider is dragged…
    SetOpacity(f32),
    /// …saved once it is let go.
    OpacityChosen,
    /// Light scattered beneath the dials while the slider is dragged…
    SetSubsurface(f32),
    /// How matte the cases are while the slider is dragged…
    SetMatte(f32),
    /// How much thicker the hands are while the slider is dragged…
    SetHandWeight(f32),
    /// Extra diffusion for the ray-traced environment while dragged…
    SetLightingSoftness(f32),
    /// One watch's own levels (None: the home watch) while dragged…
    SetWatchMatte(Option<u64>, f32),
    SetWatchSubsurface(Option<u64>, f32),
    SetWatchHandWeight(Option<u64>, f32),
    /// …any of them saved once it is let go.
    LookChosen,
    /// Open or close the settings panel.
    ToggleSettings,
    /// Light the cases and dials by ray tracing.
    SetRayTraced(bool),
    /// Put every shared setting back to its default; the clocks stay.
    ResetSettings,
    /// The room the ray-traced cases mirror.
    SetRoom(traced::Room),
    /// Let the menu row hide itself.
    SetAutoHide(bool),
    /// Show every setting in the menu row, or only the gear.
    SetFullMenu(bool),
    SetTitleBar(TitleBar),
    MoveWindow(window::Id),
    FocusTitle(bool),
    ActivateTitle,
    SetHoverMenu(bool),
    SetFrameRate(u32),
    SetScale(Scale),
    SetWindingCrowns(bool),
    /// A dropdown in the menu row opened or closed.
    MenuDropdown(bool),
    /// Left button pressed anywhere (followed while the menu hides itself).
    PointerDown,
    /// Pointer height in the window, or None once it has left.
    Pointer(Option<f32>),
    Undo,
    DismissToast,
    /// Look for newer releases, or stop looking.
    SetCheckUpdates(bool),
    /// Look for a newer release now, whether or not Fuseau looks daily.
    CheckNow,
    /// What GitHub said of the latest release.
    Released(update::Answer),
    /// Show one of Fuseau's own pages in the browser.
    Open(&'static str),
}

impl App {
    pub fn new() -> Self {
        let mut clock = SmoothClock::new();
        let now = clock.now(Instant::now());
        let local_tz = TimeZone::system();
        let (settings, read_only) = match Settings::load() {
            Ok(settings) => (settings, false),
            Err(e) => {
                eprintln!("Cannot load settings: {e}");
                (Settings::first_run(), true)
            }
        };
        Self::from_settings(clock, now, local_tz, settings, read_only)
    }

    fn from_settings(
        clock: SmoothClock,
        now: Timestamp,
        local_tz: TimeZone,
        settings: Settings,
        read_only: bool,
    ) -> Self {
        let home = Self::make_home(&settings, &local_tz, now);
        let theme = Self::theme_kind(&settings).iced_theme();
        let mut app = Self {
            clock,
            now,
            moon_age: complications::moon_age_days(now),
            last_frame: Instant::now(),
            window: None,
            title: title_bar::Frame::default(),
            title_focus: None,
            startup_bar: settings.title_bar,
            force_system: std::env::var_os("FUSEAU_SYSTEM_TITLEBAR").as_deref()
                == Some(std::ffi::OsStr::new("1")),
            frame_due: Instant::now(),
            window_save: None,
            zone_checked: Instant::now(),
            home,
            local_tz,
            escapement: Escapement::default(),
            settings,
            read_only,
            watches: Vec::new(),
            search: None,
            toast: None,
            drag: None,
            slots: 0.0,
            laid_out: std::cell::Cell::new(iced::Size::ZERO),
            editing: None,
            case_picker: None,
            preview: canvas::Cache::new(),
            added: None,
            pending_level: None,
            hover: None,
            pointer: None,
            theme,
            see_through: false,
            // Headless tests draw on the CPU.
            gpu: cfg!(not(test)) && crate::transparency::gpu(),
            settings_open: false,
            reveal: menu_bar::Reveal::new(Instant::now()),
            update: None,
            update_due: None,
            asked: Asked::Not,
        };
        app.rebuild();
        if read_only {
            app.warn_read_only();
        }
        app
    }

    /// The first watch. It follows the system zone; if a home city in that
    /// zone is set (e.g. Seattle for America/Los_Angeles) it carries that
    /// name. A home city in another zone means "I live there", so the watch
    /// shows that city's time.
    fn make_home(settings: &Settings, local_tz: &TimeZone, now: Timestamp) -> Watch {
        let face = settings
            .home_face
            .as_deref()
            .and_then(FaceKind::from_id)
            .unwrap_or_else(|| Self::global_face(settings));
        let system = local_tz.iana_name();
        let (title, tz) = match &settings.home {
            Some(city) if Some(city.tz.as_str()) == system => {
                (format!("{} · Local", city.name), local_tz.clone())
            }
            Some(city) => match city.time_zone() {
                Some(tz) => (format!("{} · Home", city.name), tz),
                None => (format!("{} · Home", city.name), local_tz.clone()),
            },
            None => {
                let name = system
                    .map(|n| n.rsplit('/').next().unwrap_or(n).replace('_', " "))
                    .unwrap_or_else(|| "Local".into());
                (format!("{name} · Local"), local_tz.clone())
            }
        };
        let case = Self::resolve_case(settings, settings.home_case.as_deref());
        Watch {
            case,
            hands: finish(settings.home_hands.as_deref()),
            lettering: lettering(settings.home_lettering.as_deref()),
            dial_color: dial_color(settings.home_dial.as_deref()),
            date: settings.home_date,
            roulette: settings.home_roulette,
            matte: level(settings.home_matte.unwrap_or(settings.matte)),
            subsurface: level(settings.home_subsurface.unwrap_or(settings.subsurface)),
            hand_weight: hand_level(settings.home_hand_weight.unwrap_or(settings.hand_weight)),
            ..Watch::new(None, title, tz, face, settings.home.as_ref(), now, local_tz)
        }
    }

    /// A watch's case metal: its own override, else the global one.
    fn resolve_case(settings: &Settings, own: Option<&str>) -> CaseMetal {
        own.and_then(CaseMetal::from_id)
            .unwrap_or_else(|| Self::global_case(settings))
    }

    fn global_case(settings: &Settings) -> CaseMetal {
        CaseMetal::from_id(&settings.case).unwrap_or(CaseMetal::Original)
    }

    fn global_face(settings: &Settings) -> FaceKind {
        FaceKind::from_id(&settings.face).unwrap_or(FaceKind::Email)
    }

    fn shared_undo(&mut self, field: SharedField, before: Box<Settings>) {
        let name = match field {
            SharedField::Case => "Case",
            SharedField::Face => "Face",
            SharedField::Matte => "Case roughness",
            SharedField::Softness => "Dial softness",
            SharedField::HandWeight => "Hand thickness",
        };
        self.toast = Some(Toast {
            message: format!("{name} applied to all watches"),
            undo: Some(Undo::Shared(field, before)),
            until: self.last_frame + TOAST_DURATION,
        });
    }

    fn start_level(&mut self, field: SharedField) {
        if self
            .pending_level
            .as_ref()
            .is_none_or(|(current, _)| *current != field)
        {
            self.pending_level = Some((field, Box::new(self.settings.clone())));
        }
    }

    fn cancel_drag(&mut self) {
        self.reveal.pressed(false);
        if let Some(drag) = self.drag.take() {
            self.set_order(&drag.original);
        }
    }

    /// The watch in hand, once the pointer has carried it off.
    fn carried(&self) -> Option<&Watch> {
        let drag = self.drag.as_ref().filter(|d| d.lifted)?;
        std::iter::once(&self.home)
            .chain(&self.watches)
            .find(|w| w.id == drag.id)
    }

    /// Whether the grid's places are still coming into view or going.
    fn slots_moving(&self) -> bool {
        self.slots != if self.carried().is_some() { 1.0 } else { 0.0 }
    }

    /// Where a carried watch is in the window, and how fast that scrolls
    /// the grid: pixels a second, downwards if positive.
    fn edge_scroll(&self) -> f32 {
        let Some(at) = self.drag.as_ref().filter(|d| d.lifted).and_then(|d| d.at) else {
            return 0.0;
        };
        let height = self.laid_out.get().height;
        let top = {
            let state = self.title.lock().unwrap();
            state.layout.map_or(state.menu_height, |bar| bar.total())
        };
        let near = |edge: f32| (1.0 - edge / SCROLL_EDGE).clamp(0.0, 1.0);
        (near(height - at.y) - near(at.y - top)) * SCROLL_SPEED
    }

    /// One frame of carrying a watch: the grid's places come into view or
    /// go, and the grid scrolls while the watch is held near its edge.
    fn carry(&mut self, elapsed: Duration) -> Task<Message> {
        let shown = self.carried().is_some();
        if self.title.lock().unwrap().reduced_motion {
            self.slots = if shown { 1.0 } else { 0.0 };
        } else {
            // The app may have slept since the last frame: start gently.
            let elapsed = elapsed.min(Duration::from_millis(32)).as_secs_f32();
            let by = elapsed / if shown { SLOTS_IN } else { SLOTS_OUT }.as_secs_f32();
            self.slots = (self.slots + if shown { by } else { -by }).clamp(0.0, 1.0);
        }
        let speed = self.edge_scroll();
        if speed == 0.0 {
            return Task::none();
        }
        let y = speed * elapsed.min(Duration::from_millis(50)).as_secs_f32();
        iced::widget::operation::scroll_by(
            "watches",
            iced::widget::scrollable::AbsoluteOffset { x: 0.0, y },
        )
    }

    /// The grid's order: each watch's id, and None for the home watch.
    fn order(&self) -> Vec<Option<u64>> {
        let mut order: Vec<_> = self.settings.watches.iter().map(|w| Some(w.id)).collect();
        order.insert(self.settings.home_slot.min(order.len()), None);
        order
    }

    /// Puts the grid in `order`, without rebuilding the watches.
    fn set_order(&mut self, order: &[Option<u64>]) {
        let ids: Vec<u64> = order.iter().flatten().copied().collect();
        self.reorder(&ids);
        self.settings.home_slot = order.iter().position(Option::is_none).unwrap_or(0);
    }

    /// The watches as the grid shows them, each with the index the editor
    /// knows it by: 0 for the home watch, then the others in their order.
    fn shown(&self) -> std::vec::IntoIter<(usize, &Watch)> {
        // A watch whose zone can't be read is in the settings but not here.
        let slot = self.settings.home_slot.min(self.settings.watches.len());
        let before = &self.settings.watches[..slot];
        let slot = self
            .watches
            .iter()
            .filter(|w| before.iter().any(|b| Some(b.id) == w.id))
            .count();
        let mut shown: Vec<_> = (1..).zip(&self.watches).collect();
        shown.insert(slot, (0, &self.home));
        shown.into_iter()
    }

    fn rebuild(&mut self) {
        self.home = Self::make_home(&self.settings, &self.local_tz, self.now);
        self.watches = self
            .settings
            .watches
            .iter()
            .filter_map(|w| {
                let tz = w.city.time_zone()?;
                let title = w.label.clone().unwrap_or_else(|| w.city.name.clone());
                let face = w
                    .face
                    .as_deref()
                    .and_then(FaceKind::from_id)
                    .unwrap_or_else(|| Self::global_face(&self.settings));
                Some(Watch {
                    case: Self::resolve_case(&self.settings, w.case.as_deref()),
                    hands: finish(w.hands.as_deref()),
                    lettering: lettering(w.lettering.as_deref()),
                    dial_color: dial_color(w.dial.as_deref()),
                    date: w.date,
                    roulette: w.roulette,
                    matte: level(w.matte.unwrap_or(self.settings.matte)),
                    subsurface: level(w.subsurface.unwrap_or(self.settings.subsurface)),
                    hand_weight: hand_level(w.hand_weight.unwrap_or(self.settings.hand_weight)),
                    ..Watch::new(
                        Some(w.id),
                        title,
                        tz,
                        face,
                        Some(&w.city),
                        self.now,
                        &self.local_tz,
                    )
                })
            })
            .collect();
    }

    /// Puts the watches in the order of `ids`, without rebuilding them
    /// (their cached dials stay valid).
    fn reorder(&mut self, ids: &[u64]) {
        let rank = |id: u64| ids.iter().position(|&i| i == id).unwrap_or(usize::MAX);
        self.settings.watches.sort_by_key(|w| rank(w.id));
        self.watches.sort_by_key(|w| w.id.map_or(usize::MAX, rank));
    }

    fn warn_read_only(&mut self) {
        self.toast = Some(Toast {
            message: "Cannot read settings.ron. Changes are temporary. Check the file and restart."
                .into(),
            undo: None,
            until: self.last_frame + TOAST_DURATION,
        });
    }

    fn persist(&mut self) {
        if self.read_only {
            self.warn_read_only();
            return;
        }
        // The UI tests simulate edits concurrently. Only Settings tests
        // exercise disk I/O, using their own temporary files.
        if cfg!(test) {
            return;
        }
        if let Err(e) = self.settings.save() {
            self.toast = Some(Toast {
                message: format!("Couldn't save settings: {e}"),
                undo: None,
                until: self.last_frame + TOAST_DURATION,
            });
        }
    }

    pub fn title(&self) -> String {
        "Fuseau".into()
    }

    pub fn theme(&self) -> Theme {
        self.theme.clone()
    }

    fn theme_kind(settings: &Settings) -> ThemeKind {
        ThemeKind::from_id(&settings.theme).unwrap_or(ThemeKind::Graphite)
    }

    /// How solid the watch grid background is, MIN_OPACITY..=1. Always solid
    /// where the renderer can't show what is behind the window: there a
    /// translucent background would only come out darker.
    fn opacity(&self) -> f32 {
        // A hand-edited settings file may hold anything.
        if !self.see_through {
            1.0
        } else if self.settings.opacity.is_finite() {
            self.settings.opacity.clamp(MIN_OPACITY, 1.0)
        } else {
            1.0
        }
    }

    /// The ray-traced renderer is chosen, and can run.
    /// The frame-rate cap: the nearest rate on offer to the saved one.
    fn frame_rate(&self) -> u32 {
        let saved = self.settings.frame_rate;
        FRAME_RATES
            .into_iter()
            .min_by_key(|rate| rate.abs_diff(saved))
            .unwrap_or(60)
    }

    /// The size on offer nearest the saved one.
    fn scale(&self) -> Scale {
        self.settings.interface_scale()
    }

    /// What to multiply the system's scale by.
    pub fn scale_factor(&self) -> f32 {
        self.settings.scale_factor()
    }

    /// Asks the window where it is, how large and in what state. Each
    /// answer is the window's own at that moment, where the events of a
    /// drag across monitors can pair a place with the wrong scale.
    fn look(&self, id: window::Id) -> Task<Message> {
        let interface = self.scale_factor();
        window_state(id)
            .then(move |(away, maximized)| window_seen(id, interface, away, maximized))
            .map(Message::WindowSeen)
    }

    /// Ask whether a newer release is out, when one day has gone by since
    /// the last time. The answer waits on the network, so on a thread of
    /// its own. Tests never ask.
    fn check_release(&mut self, at: Instant) -> Task<Message> {
        if !self.settings.check_updates || cfg!(test) || self.update_due.is_some_and(|due| at < due)
        {
            return Task::none();
        }
        self.ask_release(at)
    }

    /// Ask now, and again a day from now.
    fn ask_release(&mut self, at: Instant) -> Task<Message> {
        self.update_due = Some(at + UPDATE_INTERVAL);
        if cfg!(test) {
            return Task::none();
        }
        let (answer, found) = iced::futures::channel::oneshot::channel();
        std::thread::spawn(move || answer.send(update::ask()));
        Task::future(async { found.await.unwrap_or(update::Answer::Silent) }).map(Message::Released)
    }

    /// The least time between two frames.
    fn frame(&self) -> Duration {
        Duration::from_secs(1) / self.frame_rate()
    }

    fn ray_traced(&self) -> bool {
        self.gpu && self.settings.ray_traced
    }

    /// The settings were replaced wholesale: save them, and bring the
    /// window and the watches into line.
    fn apply_settings(&mut self) {
        self.theme = Self::theme_kind(&self.settings).iced_theme();
        self.reveal = menu_bar::Reveal::new(self.last_frame);
        self.persist();
        self.rebuild();
    }

    /// The room the ray-traced cases mirror.
    fn room(&self) -> traced::Room {
        traced::Room::from_id(&self.settings.room).unwrap_or_default()
    }

    /// What the ray-traced renderer draws beneath watch `w`'s canvas;
    /// None while the faces draw their own cases and dials.
    fn traced_scene(&self, w: &Watch) -> Option<traced::Scene> {
        self.ray_traced().then(|| {
            let ctx = self.context(w);
            traced::Scene::new(
                w.id,
                w.face.ground(&ctx),
                ctx.design,
                w.subsurface,
                ctx.lighting(),
            )
        })
    }

    /// The watch on screen with this id (None: the home watch).
    fn watch_mut(&mut self, id: Option<u64>) -> Option<&mut Watch> {
        match id {
            None => Some(&mut self.home),
            Some(_) => self.watches.iter_mut().find(|w| w.id == id),
        }
    }

    /// Backing for text on a see-through window, so it stays readable
    /// whatever lies behind: the background colour, nearly solid. None
    /// while the window is opaque.
    fn plate(&self) -> Option<Background> {
        let opacity = self.opacity();
        (opacity < 1.0).then(|| {
            Color {
                a: 0.8 + 0.2 * opacity,
                ..self.palette().background
            }
            .into()
        })
    }

    fn palette(&self) -> Palette {
        Self::theme_kind(&self.settings).palette()
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        #[cfg(windows)]
        let before = self.theme.palette().background;
        if self.title_focus.is_some() {
            match message {
                Message::Done | Message::ActivateTitle => {
                    if let Some(action) = self.title_focus.take() {
                        return self.update(match action {
                            title_bar::Action::Add => Message::OpenSearch(SearchMode::Add),
                            title_bar::Action::Settings => Message::ToggleSettings,
                        });
                    }
                }
                Message::Frame(_)
                | Message::Pointer(_)
                | Message::DragAt(_)
                | Message::FocusTitle(_)
                | Message::WindowMoved(..)
                | Message::WindowSeen(_) => {}
                _ => self.title_focus = None,
            }
        }
        // Keep application shortcuts (especially arrow keys in the hex field)
        // from changing the watch underneath the dialog.
        if self.case_picker.is_some() {
            match message {
                Message::CloseSearch => {
                    self.case_picker = None;
                    return Task::none();
                }
                Message::StepEditor(_)
                | Message::EditCurrent
                | Message::OpenSearch(_)
                | Message::ToggleSettings => return Task::none(),
                _ => {}
            }
        }
        // The editor's larger canvas has a separate cache from the grid.
        if self.editing.is_some()
            && self.case_picker.is_none()
            && !matches!(
                message,
                Message::Frame(_)
                    | Message::Pointer(_)
                    | Message::PointerDown
                    | Message::DragEnd
                    | Message::Stir(..)
                    | Message::Leave(_)
                    | Message::DragOver(_)
                    | Message::DragAt(_)
                    | Message::WindowSeen(_)
            )
        {
            self.preview.clear();
        }
        // A reset Undo is valid across edits to individual watches. A
        // subsequent shared change takes precedence over the old reset.
        if matches!(
            message,
            Message::SetTheme(_)
                | Message::SetRoom(_)
                | Message::SetLightingSoftness(_)
                | Message::SetSize(_)
                | Message::SetRayTraced(_)
                | Message::SetOpacity(_)
                | Message::SetFullMenu(_)
                | Message::SetTitleBar(_)
                | Message::SetHoverMenu(_)
                | Message::SetFrameRate(_)
                | Message::SetScale(_)
                | Message::SetWindingCrowns(_)
                | Message::SetCheckUpdates(_)
        ) && matches!(
            self.toast.as_ref().and_then(|t| t.undo.as_ref()),
            Some(Undo::Settings(_))
        ) {
            self.toast = None;
        }
        match message {
            Message::Frame(at) => {
                let elapsed = at.saturating_duration_since(self.last_frame);
                self.slide_menu(at, elapsed);
                self.last_frame = at;
                // Keep to a steady timeline, so that the delay in waking
                // for each frame does not add up; start afresh when late.
                let frame = self.frame();
                let due = self.frame_due + frame;
                self.frame_due = if due > at {
                    due.min(at + frame)
                } else {
                    at + frame
                };
                self.now = self.clock.now(at);
                let look = self.window_save.is_some_and(|due| at >= due);
                if look {
                    self.window_save = None;
                }
                if at.saturating_duration_since(self.zone_checked) >= Duration::from_secs(60) {
                    self.zone_checked = at;
                    let zone = TimeZone::system();
                    if zone != self.local_tz {
                        self.local_tz = zone;
                        self.rebuild();
                    }
                }
                let today = local_date(self.now, &self.local_tz);
                self.moon_age = complications::moon_age_days(self.now);
                for w in std::iter::once(&mut self.home).chain(&mut self.watches) {
                    let reading = Reading::new(self.now, &w.tz, today);
                    if reading.date != w.reading.date {
                        w.daylight.take();
                    }
                    w.reading = reading;
                    let key = w.face.dial_key(&w.reading, self.moon_age, w.southern);
                    if w.dial_key != key {
                        w.dial_key = key;
                        self.preview.clear();
                        if let Some(picker) = &self.case_picker {
                            picker.dial.clear();
                        }
                        w.dial.clear();
                    }
                }
                if self.added.is_some_and(|(_, until)| at >= until) {
                    self.added = None;
                }
                if self.toast.as_ref().is_some_and(|t| at >= t.until) {
                    self.toast = None;
                }
                let scroll = self.carry(elapsed);
                let check = self.check_release(at);
                if look && let Some(id) = self.window {
                    return Task::batch([self.look(id), check, scroll]);
                }
                return Task::batch([check, scroll]);
            }
            Message::EditCurrent => {
                if self.search.is_none() && !self.settings_open && self.editing.is_none() {
                    // The watch under the pointer, or the first in the grid.
                    let index = match self.hover.filter(|h| h.left.is_none()) {
                        Some(h) => self.shown().find(|(_, w)| w.id == h.id),
                        None => None,
                    }
                    .or_else(|| self.shown().next())
                    .map_or(0, |(index, _)| index);
                    return self.update(Message::Edit(index));
                }
            }
            Message::Edit(index) => {
                self.preview.clear();
                self.reveal.dropdown(false, self.last_frame);
                self.cancel_drag();
                self.hover = None;
                self.editing = Some(index.min(self.watches.len()));
            }
            Message::StepEditor(delta) => {
                if let Some(index) = self.editing
                    && self.search.is_none()
                {
                    // Through the grid's order, which the home watch is in.
                    let shown: Vec<usize> = self.shown().map(|(index, _)| index).collect();
                    let at = shown.iter().position(|&i| i == index).unwrap_or(0) as i32;
                    let next = (at + delta).rem_euclid(shown.len() as i32) as usize;
                    self.editing = Some(shown[next]);
                }
            }
            Message::Done => {
                if self.search.is_none() && self.case_picker.is_none() {
                    self.editing = None;
                }
            }
            Message::ImproveContrast(id) => {
                if let Some(w) = self.watch_mut(id) {
                    let fix_hands = w.dark_hands();
                    if w.lettering.dark() {
                        let _ = self.update(Message::SetWatchLettering(id, Finish::Original));
                    }
                    if fix_hands {
                        return self.update(Message::SetWatchHands(id, Finish::Gold));
                    }
                }
            }
            Message::OpenSearch(mode) => {
                self.cancel_drag();
                if mode == SearchMode::Add {
                    self.editing = None;
                }
                self.settings_open = false;
                self.reveal.dropdown(false, self.last_frame);
                self.search = Some(Search {
                    mode,
                    query: String::new(),
                    results: Vec::new(),
                    selected: 0,
                });
                return iced::widget::operation::focus(search_input_id());
            }
            Message::CloseSearch => {
                // Esc cancels a drag first, then closes the search or the
                // settings; only one of those is ever open.
                if self.drag.is_some() {
                    self.cancel_drag();
                } else if self.search.is_some() {
                    self.search = None;
                } else if self.settings_open {
                    return self.update(Message::ToggleSettings);
                } else {
                    self.editing = None;
                }
            }
            Message::CancelDrag => {
                self.cancel_drag();
                if self.pending_level.is_some() {
                    return self.update(Message::LookChosen);
                }
            }
            Message::DragStart(id) => {
                self.drag = Some(Drag {
                    id,
                    origin: self
                        .pointer
                        .filter(|(over, _)| *over == id)
                        .map(|(_, at)| at),
                    lifted: false,
                    original: self.order(),
                    at: None,
                });
                // The watch in hand is drawn from the editor's cache.
                self.preview.clear();
            }
            Message::Stir(id, at) => {
                self.pointer = Some((id, at));
                if let Some(drag) = self.drag.as_mut().filter(|d| d.id == id) {
                    match drag.origin {
                        Some(origin) => drag.lifted |= origin.distance(at) > DRAG_SLOP,
                        None => drag.origin = Some(at),
                    }
                }
                let now = self.last_frame;
                match self.hover.as_mut().filter(|h| h.id == id) {
                    Some(h) => h.stir(now),
                    None => self.hover = Some(Hover::enter(self.hover, id, now)),
                }
            }
            Message::Leave(id) => {
                self.pointer = None;
                // Off the watch that was pressed: it is being carried.
                if let Some(drag) = self.drag.as_mut().filter(|d| d.id == id) {
                    drag.lifted = true;
                }
                if let Some(h) = self.hover.as_mut().filter(|h| h.id == id) {
                    h.left = Some(self.last_frame);
                }
            }
            Message::DragOver(target) => {
                self.hover = Some(Hover::enter(self.hover, target, self.last_frame));
                if let Some(drag) = self.drag.as_mut().filter(|d| d.id != target) {
                    drag.lifted = true;
                    let id = drag.id;
                    if let Some(order) = drag_order(&self.order(), id, target) {
                        self.set_order(&order);
                    }
                }
            }
            Message::DragAt(at) => {
                if let Some(drag) = &mut self.drag {
                    drag.at = Some(at);
                }
            }
            Message::DragEnd => {
                self.reveal.pressed(false);
                if let Some(drag) = self.drag.take() {
                    if self.order() != drag.original {
                        self.persist();
                    } else if !drag.lifted
                        && self
                            .hover
                            .is_some_and(|h| h.left.is_none() && h.id == drag.id)
                    {
                        // Pressed and released in place: a click.
                        let index = match drag.id {
                            None => Some(0),
                            id => self.watches.iter().position(|w| w.id == id).map(|i| i + 1),
                        };
                        if let Some(index) = index {
                            return self.update(Message::Edit(index));
                        }
                    }
                }
            }
            Message::Query(q) => {
                if let Some(s) = &mut self.search {
                    s.results = geo::db().search(&q, SEARCH_RESULTS);
                    s.selected = 0;
                    s.query = q;
                    return reveal_result(s);
                }
            }
            Message::SearchMove(delta) => {
                if let Some(s) = &mut self.search
                    && !s.results.is_empty()
                {
                    let n = s.results.len() as i32;
                    s.selected = (s.selected as i32 + delta).rem_euclid(n) as usize;
                    return reveal_result(s);
                }
            }
            Message::SearchSubmit => {
                if let Some(s) = &self.search
                    && !s.results.is_empty()
                {
                    return self.update(Message::Pick(s.selected));
                }
            }
            Message::Pick(i) => {
                let Some(search) = self.search.take() else {
                    return Task::none();
                };
                let Some(hit) = search.results.into_iter().nth(i) else {
                    return Task::none();
                };
                self.pick(search.mode, hit.city);
                if search.mode == SearchMode::Add {
                    return iced::widget::operation::snap_to_end("watches");
                }
            }
            Message::Remove(id) => {
                self.editing = None;
                if let Some(idx) = self.settings.watches.iter().position(|w| w.id == id) {
                    let removed = self.settings.watches.remove(idx);
                    // The home watch keeps its neighbours.
                    let slot = self.settings.home_slot;
                    if idx < slot {
                        self.settings.home_slot = slot - 1;
                    }
                    self.toast = Some(Toast {
                        message: format!("Removed {}", removed.city.name),
                        undo: Some(Undo::Watch(idx, Box::new(removed), slot)),
                        until: self.last_frame + TOAST_DURATION,
                    });
                    self.persist();
                    self.rebuild();
                }
            }
            Message::Undo => match self.toast.take().and_then(|toast| toast.undo) {
                Some(Undo::Watch(idx, config, slot)) => {
                    let idx = idx.min(self.settings.watches.len());
                    self.settings.watches.insert(idx, *config);
                    self.settings.home_slot = slot.min(self.settings.watches.len());
                    self.persist();
                    self.rebuild();
                }
                Some(Undo::Settings(before)) => {
                    self.settings.replace_shared(*before);
                    self.apply_settings();
                }
                Some(Undo::Shared(field, before)) => {
                    field.restore(&mut self.settings, *before);
                    self.apply_settings();
                }
                None => {}
            },
            Message::Move(id, delta) => {
                let mut order = self.order();
                if let Some(i) = order.iter().position(|&w| w == id) {
                    let j = i as i32 + delta;
                    if (0..order.len() as i32).contains(&j) {
                        order.swap(i, j as usize);
                        self.set_order(&order);
                        self.persist();
                        self.rebuild();
                        if self.editing.is_some() {
                            self.editing = match id {
                                None => Some(0),
                                id => self.watches.iter().position(|w| w.id == id).map(|i| i + 1),
                            };
                        }
                    }
                }
            }
            Message::ResetHome => {
                self.settings.home = None;
                self.persist();
                self.rebuild();
            }
            Message::SetGlobalFace(face) => {
                // Choosing closes the dropdown without another word.
                self.reveal.dropdown(false, self.last_frame);
                // "Match all": one face everywhere, overrides cleared.
                self.shared_undo(SharedField::Face, Box::new(self.settings.clone()));
                self.settings.face = face.id().into();
                self.settings.home_face = None;
                for w in &mut self.settings.watches {
                    w.face = None;
                }
                self.persist();
                self.rebuild();
            }
            Message::SetTheme(theme) => {
                // Choosing closes the dropdown without another word.
                self.reveal.dropdown(false, self.last_frame);
                self.settings.theme = theme.id().into();
                self.theme = theme.iced_theme();
                self.persist();
            }
            Message::OpenCasePicker(target) => {
                self.cancel_drag();
                self.hover = None;
                let watch = self.picker_watch(target);
                let color = watch.face.ground(&self.context(watch)).case.mid;
                self.case_picker = Some(CasePicker::new(target, Part::Case, color));
            }
            Message::OpenColorPicker(part, id) => {
                self.cancel_drag();
                self.hover = None;
                let target = CaseTarget::Watch(id);
                let watch = self.picker_watch(target);
                // Start from the colour it has, where that is known.
                let finish = |f: Finish, or: Color| f.metal().map_or(or, |m| m.mid);
                let color = match part {
                    Part::Case => watch.face.ground(&self.context(watch)).case.mid,
                    Part::Hands => finish(watch.hands, Color::from_rgb8(0x2A, 0x4B, 0x8D)),
                    Part::Lettering => finish(watch.lettering, Color::from_rgb8(0x8D, 0x2A, 0x2A)),
                    Part::Dial => watch
                        .dial_color
                        .color()
                        .unwrap_or(Color::from_rgb8(0x1F, 0x4E, 0x46)),
                };
                self.case_picker = Some(CasePicker::new(target, part, color));
            }
            Message::PickHue(_) | Message::PickTone(_, _) | Message::CaseHex(_) => {
                if let Some(picker) = &mut self.case_picker {
                    picker.change(message);
                }
            }
            Message::ApplyCase => {
                if let Some(picker) = &self.case_picker
                    && let Some(rgb) = picker.valid()
                {
                    let action = picker.choose(rgb);
                    self.case_picker = None;
                    return self.update(action);
                }
            }
            Message::SetGlobalCase(case) => {
                // "Match all", as for faces: overrides cleared. Rebuilding
                // the watches drops their cached dials.
                self.shared_undo(SharedField::Case, Box::new(self.settings.clone()));
                self.settings.case = case.id();
                self.settings.home_case = None;
                for w in &mut self.settings.watches {
                    w.case = None;
                }
                self.persist();
                self.rebuild();
            }
            Message::SetWatchCase(id, case) => {
                let case = Some(case.id());
                match id {
                    None => self.settings.home_case = case,
                    Some(id) => {
                        if let Some(w) = self.settings.watches.iter_mut().find(|w| w.id == id) {
                            w.case = case;
                        }
                    }
                }
                self.persist();
                self.rebuild();
            }
            Message::SetWatchHands(id, hands) => {
                let hands = Some(hands.id().to_string());
                match id {
                    None => self.settings.home_hands = hands,
                    Some(id) => {
                        if let Some(w) = self.settings.watches.iter_mut().find(|w| w.id == id) {
                            w.hands = hands;
                        }
                    }
                }
                self.persist();
                self.rebuild();
            }
            Message::SetWatchLettering(id, lettering) => {
                let lettering = Some(lettering.id().to_string());
                match id {
                    None => self.settings.home_lettering = lettering,
                    Some(id) => {
                        if let Some(w) = self.settings.watches.iter_mut().find(|w| w.id == id) {
                            w.lettering = lettering;
                        }
                    }
                }
                self.persist();
                self.rebuild();
            }
            Message::SetWatchDial(id, dial) => {
                let dial = Some(dial.id().to_string());
                match id {
                    None => self.settings.home_dial = dial,
                    Some(id) => {
                        if let Some(w) = self.settings.watches.iter_mut().find(|w| w.id == id) {
                            w.dial = dial;
                        }
                    }
                }
                self.persist();
                self.rebuild();
            }
            Message::SetWatchDate(id, date) => {
                match id {
                    None => self.settings.home_date = date,
                    Some(id) => {
                        if let Some(w) = self.settings.watches.iter_mut().find(|w| w.id == id) {
                            w.date = date;
                        }
                    }
                }
                self.persist();
                self.rebuild();
            }
            Message::SetWatchRoulette(id, roulette) => {
                match id {
                    None => self.settings.home_roulette = roulette,
                    Some(id) => {
                        if let Some(w) = self.settings.watches.iter_mut().find(|w| w.id == id) {
                            w.roulette = roulette;
                        }
                    }
                }
                self.persist();
                self.rebuild();
            }
            Message::SetWatchFace(id, face) => {
                let face = Some(face.id().to_string());
                match id {
                    None => self.settings.home_face = face,
                    Some(id) => {
                        if let Some(w) = self.settings.watches.iter_mut().find(|w| w.id == id) {
                            w.face = face;
                        }
                    }
                }
                self.persist();
                self.rebuild();
            }
            Message::SetSize(size) => {
                self.settings.size = size;
                self.persist();
            }
            Message::WindowMoved(id, resized) => {
                // The events give the frame's place and size while it is
                // maximized or minimized too. Ask the window itself, once
                // it is still.
                self.window_save = Some(self.last_frame + WINDOW_SAVE_DELAY);
                #[cfg(target_os = "macos")]
                if resized {
                    return self.update(Message::WindowMetrics(id));
                }
                #[cfg(not(target_os = "macos"))]
                let _ = (id, resized);
            }
            Message::WindowSeen(seen) => {
                // Quietly: nobody asked for this save.
                let changed = placement::record(&mut self.settings, seen, placement::monitors());
                if changed && !self.read_only && !cfg!(test) {
                    let _ = self.settings.save();
                }
            }
            #[cfg(target_os = "macos")]
            Message::WindowMetrics(id) => {
                if self.integrate() && self.window == Some(id) {
                    let frame = self.title.clone();
                    return window::run(id, move |w| title_bar::macos::measure(w, &frame))
                        .discard();
                }
            }
            Message::WindowOpened(id) => {
                self.window = Some(id);
                #[cfg(any(windows, target_os = "macos"))]
                let (frame, integrate) = (self.title.clone(), self.integrate());
                #[cfg(windows)]
                let palette = self.palette();
                // First, so that the window isn't seen at the size it
                // goes back to for as long as the questions below take.
                let maximize = if placement::MAXIMIZE_ONCE_OPEN && self.settings.window_maximized {
                    window::maximize(id, true)
                } else {
                    Task::none()
                };
                let see_through = window::run(id, move |window| {
                    let yes = crate::transparency::supported(window);
                    #[cfg(windows)]
                    if crate::transparency::gpu() {
                        crate::transparency::windows::install(
                            window, yes, frame, integrate, palette,
                        );
                    }
                    #[cfg(target_os = "macos")]
                    {
                        placement::bring_back(window);
                        if integrate {
                            title_bar::macos::measure(window, &frame);
                        }
                    }
                    yes
                })
                .map(Message::SeeThrough);
                return maximize.chain(see_through);
            }
            Message::SeeThrough(yes) => self.see_through = yes,
            Message::SetOpacity(opacity) => self.settings.opacity = opacity,
            Message::OpacityChosen => self.persist(),
            // "Match all", as for cases: the watches' own levels go.
            Message::SetSubsurface(to) => {
                let to = level(to);
                self.start_level(SharedField::Softness);
                self.settings.subsurface = to;
                self.settings.home_subsurface = None;
                for w in &mut self.settings.watches {
                    w.subsurface = None;
                }
                for w in std::iter::once(&mut self.home).chain(&mut self.watches) {
                    w.subsurface = to;
                    w.dial.clear();
                }
            }
            Message::SetMatte(to) => {
                let to = level(to);
                self.start_level(SharedField::Matte);
                self.settings.matte = to;
                self.settings.home_matte = None;
                for w in &mut self.settings.watches {
                    w.matte = None;
                }
                for w in std::iter::once(&mut self.home).chain(&mut self.watches) {
                    w.matte = to;
                    w.dial.clear();
                }
            }
            // Grande's calendar pointers rest in the cached dial.
            Message::SetHandWeight(to) => {
                let to = hand_level(to);
                self.start_level(SharedField::HandWeight);
                self.settings.hand_weight = to;
                self.settings.home_hand_weight = None;
                for w in &mut self.settings.watches {
                    w.hand_weight = None;
                }
                for w in std::iter::once(&mut self.home).chain(&mut self.watches) {
                    w.hand_weight = to;
                    w.dial.clear();
                }
            }
            Message::SetWatchHandWeight(id, to) => {
                let to = hand_level(to);
                match id {
                    None => self.settings.home_hand_weight = Some(to),
                    Some(id) => {
                        if let Some(w) = self.settings.watches.iter_mut().find(|w| w.id == id) {
                            w.hand_weight = Some(to);
                        }
                    }
                }
                if let Some(w) = self.watch_mut(id) {
                    w.hand_weight = to;
                    w.dial.clear();
                }
            }
            // Dragged: the one dial is redrawn, and nothing rebuilt.
            Message::SetWatchMatte(id, to) => {
                let to = level(to);
                match id {
                    None => self.settings.home_matte = Some(to),
                    Some(id) => {
                        if let Some(w) = self.settings.watches.iter_mut().find(|w| w.id == id) {
                            w.matte = Some(to);
                        }
                    }
                }
                if let Some(w) = self.watch_mut(id) {
                    w.matte = to;
                    w.dial.clear();
                }
            }
            Message::SetWatchSubsurface(id, to) => {
                let to = level(to);
                match id {
                    None => self.settings.home_subsurface = Some(to),
                    Some(id) => {
                        if let Some(w) = self.settings.watches.iter_mut().find(|w| w.id == id) {
                            w.subsurface = Some(to);
                        }
                    }
                }
                if let Some(w) = self.watch_mut(id) {
                    w.subsurface = to;
                    w.dial.clear();
                }
            }
            Message::LookChosen => {
                if let Some((field, before)) = self.pending_level.take() {
                    self.shared_undo(field, before);
                }
                self.persist();
            }
            Message::ToggleSettings => {
                self.cancel_drag();
                self.editing = None;
                self.search = None;
                self.settings_open = !self.settings_open;
                // What a check found is news once, not a standing claim.
                if self.asked != Asked::Asking {
                    self.asked = Asked::Not;
                }
                self.reveal.dropdown(false, self.last_frame);
            }
            Message::SetRayTraced(on) | Message::SetWindingCrowns(on) => {
                if matches!(message, Message::SetRayTraced(_)) {
                    self.settings.ray_traced = on;
                } else {
                    self.settings.winding_crowns = on;
                }
                self.preview.clear();
                if let Some(picker) = &self.case_picker {
                    picker.dial.clear();
                }
                self.persist();
                // Each cached dial holds, or leaves out, its own case.
                for w in std::iter::once(&self.home).chain(&self.watches) {
                    w.dial.clear();
                }
            }
            Message::ResetSettings => {
                self.pending_level = None;
                let before = Box::new(self.settings.clone());
                self.settings.reset_shared();
                self.toast = Some(Toast {
                    message: "Settings reset".into(),
                    undo: Some(Undo::Settings(before)),
                    until: self.last_frame + TOAST_DURATION,
                });
                self.apply_settings();
            }
            Message::SetRoom(room) => {
                self.settings.room = room.id().into();
                self.persist();
            }
            Message::SetLightingSoftness(to) => self.settings.lighting_softness = level(to),
            Message::SetAutoHide(on) => {
                self.settings.auto_hide = on;
                self.reveal = menu_bar::Reveal::new(self.last_frame);
                self.toast = on.then(|| Toast {
                    message: "Move the pointer to the top edge to bring the menu back.".into(),
                    undo: None,
                    until: self.last_frame + TOAST_DURATION,
                });
                self.persist();
            }
            Message::SetHoverMenu(on) => {
                self.settings.hover_menu = on;
                self.hover = None;
                self.persist();
            }
            Message::SetFrameRate(rate) => {
                self.settings.frame_rate = rate;
                self.persist();
            }
            Message::SetScale(scale) => {
                self.settings.scale = scale;
                self.persist();
            }
            Message::SetFullMenu(on) => {
                self.settings.full_menu = on;
                self.persist();
            }
            Message::SetTitleBar(mode) => {
                self.settings.title_bar = mode;
                self.persist();
            }
            Message::MoveWindow(id) => return window::drag(id),
            Message::FocusTitle(backward) => {
                if self.title.lock().unwrap().insets.is_some()
                    && self.editing.is_none()
                    && self.search.is_none()
                    && !self.settings_open
                    && self.case_picker.is_none()
                    && self.drag.is_none()
                {
                    use title_bar::Action::{Add, Settings};
                    self.title_focus = Some(match self.title_focus {
                        Some(Add) => Settings,
                        Some(Settings) => Add,
                        None if backward => Settings,
                        None => Add,
                    });
                    self.reveal.show();
                }
            }
            Message::ActivateTitle => {}
            Message::MenuDropdown(open) => self.reveal.dropdown(open, self.last_frame),
            Message::PointerDown => self.reveal.pressed(true),
            Message::Pointer(y) => self.menu_pointer(y),
            Message::DismissToast => self.toast = None,
            Message::SetCheckUpdates(on) => {
                self.settings.check_updates = on;
                // Off forgets what was found; on asks at the next frame.
                self.update = None;
                self.update_due = None;
                self.asked = Asked::Not;
                self.persist();
            }
            Message::CheckNow => {
                if self.asked != Asked::Asking {
                    self.asked = Asked::Asking;
                    return self.ask_release(self.last_frame);
                }
            }
            Message::Released(answer) => {
                let asked = self.asked == Asked::Asking;
                // An answer can come back after the check was turned off.
                if asked || self.settings.check_updates {
                    match answer {
                        update::Answer::Newer(update) => {
                            self.update = Some(update);
                            if asked {
                                self.asked = Asked::Not;
                            }
                        }
                        update::Answer::Current => {
                            self.update = None;
                            if asked {
                                self.asked = Asked::Current;
                            }
                        }
                        // The daily check keeps quiet, and keeps what an
                        // earlier one found.
                        update::Answer::Silent => {
                            if asked {
                                self.asked = Asked::Silent;
                            }
                        }
                    }
                }
            }
            Message::Open(url) => {
                if !cfg!(test) {
                    update::open(url);
                }
            }
        }
        #[cfg(windows)]
        if let Some(id) = self.window
            && self.theme.palette().background != before
            && self.title.lock().unwrap().insets.is_some()
        {
            let palette = self.palette();
            return window::run(id, move |window| {
                crate::transparency::windows::theme(window, palette)
            })
            .discard();
        }
        Task::none()
    }

    fn pick(&mut self, mode: SearchMode, city: City) {
        match mode {
            SearchMode::Add => {
                let name = city.name.clone();
                let id = self.settings.next_id();
                self.added = Some((id, self.last_frame + Duration::from_secs(3)));
                self.settings.watches.push(WatchConfig {
                    id,
                    city,
                    label: None,
                    face: None,
                    case: None,
                    hands: None,
                    lettering: None,
                    dial: None,
                    date: false,
                    roulette: false,
                    matte: None,
                    subsurface: None,
                    hand_weight: None,
                });
                self.toast = Some(Toast {
                    message: format!("Added {name}"),
                    undo: None,
                    until: self.last_frame + Duration::from_secs(3),
                });
            }
            SearchMode::Home => self.settings.home = Some(city),
            SearchMode::Change(id) => {
                // The watch keeps its place, face and finishes; a name the
                // user gave the old city no longer applies.
                if let Some(w) = self.settings.watches.iter_mut().find(|w| w.id == id) {
                    w.city = city;
                    w.label = None;
                }
            }
        }
        self.persist();
        self.rebuild();
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            window::open_events().map(Message::WindowOpened),
            event::listen_with(on_event),
            if self.settings.auto_hide {
                event::listen_with(menu_bar::on_pointer)
            } else {
                Subscription::none()
            },
            // The watches know the pointer only while it is on them: one
            // in hand follows it everywhere.
            if self.drag.is_some() {
                event::listen_with(on_drag)
            } else {
                Subscription::none()
            },
        ])
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn integrate(&self) -> bool {
        !self.force_system
            && match self.startup_bar {
                TitleBar::System => false,
                TitleBar::Automatic => cfg!(windows),
                TitleBar::Integrated => true,
            }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let content = iced::widget::responsive(|bounds| self.layout(bounds));
        if !cfg!(target_os = "macos")
            || self.window.is_none()
            || self.title.lock().unwrap().insets.is_some()
        {
            return content.into();
        }
        let background = self.palette().background;
        let title_bar = container(space())
            .width(Fill)
            .height(28.)
            .style(move |_| container::background(background));
        column![title_bar, content].into()
    }

    fn layout<'a>(&'a self, bounds: iced::Size) -> Element<'a, Message> {
        self.laid_out.set(bounds);
        let p = self.palette();
        let grid_background = Color {
            a: self.opacity(),
            ..p.background
        };
        // Reserve the grid padding, card padding and scrollbar before
        // handing the canvas and the shader the same square.
        let side = self
            .settings
            .size
            .pixels()
            .min((bounds.width - 82.).max(1.));
        let cards = self.shown().map(|(i, w)| self.card(w, i, side));
        let grid = row(cards).spacing(20).wrap();

        // A row that hides itself floats over the watches instead, so they
        // stay put as it comes and goes.
        let (bar, safe) = {
            let mut state = self.title.lock().unwrap();
            let layout = state.insets.map(|safe| {
                title_bar::Layout::new(
                    bounds.width,
                    safe,
                    self.settings.auto_hide,
                    self.settings.full_menu,
                    self.see_through,
                )
            });
            if state.layout != layout {
                state.layout = layout;
            }
            state.menu_height = self.legacy_height(bounds.width);
            (layout, state.insets.unwrap_or_default())
        };
        let modal = self.editing.is_some() || self.search.is_some() || self.case_picker.is_some();
        // Match the native caption all the way to the bottom of the menu.
        // DWM draws its buttons under the GPU surface, so leave their area clear.
        let solid = move |_: &Theme| container::background(p.background);
        let caption_height = if self.gpu && safe.right > 0. {
            safe.height
        } else {
            0.
        };
        let (header, top, menu) = if let Some(bar) = bar {
            let reserved = if self.settings.auto_hide {
                bar.primary
            } else {
                bar.total()
            };
            let controls = self.integrated_menu(bar, modal);
            if !self.settings.auto_hide && caption_height == 0. {
                // A stationary toolbar can share the grid's parent layer.
                // Avoid compositing an overlay on every software frame.
                (
                    container(controls).height(reserved).style(solid).into(),
                    4.,
                    space().into(),
                )
            } else {
                (
                    container(space())
                        .width(Fill)
                        .height(reserved - caption_height)
                        .style(solid)
                        .into(),
                    4.,
                    controls,
                )
            }
        } else if self.settings.auto_hide {
            (space().into(), 20.0, self.floating_menu(bounds.width))
        } else {
            (self.menu_row(bounds.width), 4.0, space().into())
        };
        let padding = iced::Padding {
            top,
            right: 28.0,
            bottom: 4.0,
            left: 28.0,
        };
        let watches = scrollable(passes::grid(
            self.ray_traced(),
            container(grid).padding(padding).center_x(Fill),
        ))
        .id("watches")
        .height(Fill);
        let body = container(watches).width(Fill).height(Fill);
        // The grid's background lies under the header too. The header's
        // height is rarely a whole number of pixels, and two backgrounds
        // meeting part-way through a row leave it not quite covered: a
        // seam, in which the CPU renderer kept whatever scrolled past.
        let main = container(column![header, body])
            .width(Fill)
            .height(Fill)
            .style(move |_| container::background(grid_background));
        let main: Element<'a, Message> = if caption_height > 0. {
            column![
                container(space())
                    .width((bounds.width - safe.right).max(0.))
                    .height(caption_height)
                    .style(solid),
                main
            ]
            .width(Fill)
            .height(Fill)
            .into()
        } else {
            main.into()
        };

        // Every layer keeps its place in the stack, if only as an empty one:
        // iced tells them apart by position, and the search box would lose
        // the keyboard if a toast below it ran out.
        let inset = bar.map_or(0., |bar| bar.primary);
        let usable = iced::Size::new(bounds.width, (bounds.height - inset).max(1.));
        let toast = self.toast.as_ref().map(|t| self.toast_view(t, usable));
        let settings = self.settings_open.then(|| self.settings_view(bounds, bar));
        let search = self.search.as_ref().map(|s| self.search_view(s, usable));
        let layer = |l: Option<Element<'a, Message>>| match l {
            Some(content) if inset > 0. => container(content)
                .width(Fill)
                .height(Fill)
                .padding(iced::Padding::default().top(inset))
                .into(),
            Some(content) => content,
            None => space().into(),
        };
        // The watch in hand, under the pointer and over the grid. It takes
        // no part in the pointer's dealings with the watches beneath.
        let in_hand: Element<'a, Message> = match (self.carried(), self.drag.as_ref()) {
            (Some(w), Some(Drag { at: Some(at), .. })) => {
                let size = side * IN_HAND;
                iced::widget::pin(self.in_hand_view(w, size))
                    .x(at.x - size / 2.0)
                    .y(at.y - size / 2.0)
                    .into()
            }
            _ => space().into(),
        };
        stack![
            main,
            menu,
            in_hand,
            layer(self.editing.map(|index| self.editor_view(index, usable))),
            settings.unwrap_or_else(|| space().into()),
            layer(toast),
            layer(search),
            layer(
                self.case_picker
                    .as_ref()
                    .map(|picker| self.case_dialog(picker, usable))
            ),
        ]
        .into()
    }

    fn face_view<'a>(
        &'a self,
        w: &'a Watch,
        size: f32,
        preview: bool,
        picker: Option<&'a CasePicker>,
    ) -> Element<'a, Message> {
        let mut ctx = self.context(w);
        let (dial, scene) = if let Some(picker) = picker {
            picker.try_on(&mut ctx);
            let scene = ctx.traced.then(|| {
                traced::Scene::new(
                    w.id,
                    w.face.ground(&ctx),
                    ctx.design,
                    w.subsurface,
                    ctx.lighting(),
                )
                .preview()
            });
            (&picker.dial, scene)
        } else {
            (
                if preview { &self.preview } else { &w.dial },
                self.traced_scene(w),
            )
        };
        let face = canvas(WatchFace {
            // One canvas drives the whole grid, including while scrolled.
            tick: (if self.case_picker.is_some() {
                picker.is_some()
            } else if self.editing.is_some() {
                preview
            } else {
                w.id.is_none()
            })
            .then(|| (self.next_frame(), Message::Frame as fn(Instant) -> Message)),
            kind: w.face,
            dial,
            ctx,
        })
        .width(size)
        .height(size);
        // Ray-traced, the case and the dial's ground lie beneath the canvas.
        match scene {
            Some(scene) => passes::face(
                shader(scene).width(size).height(size),
                face,
                shader(scene.crystal()).width(size).height(size),
            ),
            None => passes::canvas(face),
        }
    }

    /// The watch in hand: the dial and its case alone, drawn whole on the
    /// canvas whatever lights the grid, and never the one that keeps time
    /// for the others.
    fn in_hand_view<'a>(&'a self, w: &'a Watch, size: f32) -> Element<'a, Message> {
        canvas(WatchFace {
            tick: None::<(Instant, fn(Instant) -> Message)>,
            kind: w.face,
            dial: &self.preview,
            ctx: Context {
                traced: false,
                ..self.context(w)
            },
        })
        .width(size)
        .height(size)
        .into()
    }

    fn watch_view<'a>(&'a self, w: &'a Watch, size: f32, preview: bool) -> Element<'a, Message> {
        let p = self.palette();
        let r = &w.reading;
        let face = self.face_view(w, size, preview, None);
        let plate = if preview { None } else { self.plate() };
        // The city name is a button: it opens the search to choose another
        // city (and so time zone) for this watch. A button takes the press,
        // so it doesn't pick the watch up.
        let change = Message::OpenSearch(match w.id {
            Some(id) => SearchMode::Change(id),
            None => SearchMode::Home,
        });
        let title = button(
            text(&w.title)
                .size(26)
                .font(fonts::LABEL_ITALIC)
                .align_x(Center),
        )
        .on_press(change)
        .padding(0)
        .style(move |_, status| button::Style {
            background: None,
            text_color: if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                p.accent
            } else {
                p.label
            },
            ..button::Style::default()
        });
        let caption = container(
            column![
                title,
                row![
                    text(format!("{:02}:{:02}", r.hour, r.minute))
                        .size(17)
                        .font(iced::Font::MONOSPACE)
                        .color(p.label),
                    text(day_word(r.day_delta))
                        .size(13)
                        .color(if r.day_delta == 0 { p.muted } else { p.label }),
                    text(r.utc_label()).size(13).color(p.muted)
                ]
                .spacing(9)
                .align_y(Center),
            ]
            .spacing(2)
            .align_x(Center),
        )
        .padding([4, 14])
        .max_width(size.max(225.))
        .style(move |_| container::Style {
            background: plate,
            border: Border {
                radius: 12.0.into(),
                ..Border::default()
            },
            ..Default::default()
        });
        column![face, passes::only(passes::GROUND, caption)]
            .spacing(2)
            .align_x(Center)
            .into()
    }

    fn card<'a>(&'a self, w: &'a Watch, index: usize, side: f32) -> Element<'a, Message> {
        let p = self.palette();
        let id = w.id;
        let base = self.watch_view(w, side, false);
        // A press is only a drag once the pointer has moved.
        let carried = self.drag.as_ref().filter(|d| d.lifted).map(|d| d.id);
        let lifted = carried == Some(id) || self.added.is_some_and(|(id, _)| Some(id) == w.id);
        // While a watch is carried every place in the grid shows, faintly,
        // and the one it will land in is outlined.
        let slots = self.slots;
        let base = container(base).padding(8).style(move |_| {
            let ground = passes::drawing(passes::GROUND);
            container::Style {
                background: (lifted && ground).then(|| {
                    Color {
                        a: 0.10,
                        ..p.accent
                    }
                    .into()
                }),
                border: Border {
                    radius: 18.0.into(),
                    width: match (ground, lifted) {
                        (true, true) => 1.5,
                        (true, false) if slots > 0.0 => 1.0,
                        _ => 0.0,
                    },
                    color: Color {
                        a: if lifted { 0.7 } else { 0.22 * slots },
                        ..p.accent
                    },
                },
                ..Default::default()
            }
        });
        // The watch in hand has left its place: what stays there is dim.
        let in_hand = carried == Some(id);
        let base: Element<'a, Message> = if in_hand {
            let veil = Color {
                a: 0.62 * slots,
                ..p.background
            };
            stack![
                base,
                passes::only(
                    passes::OVER,
                    // Square, and just inside the outline's round corners:
                    // the CPU renderer fills a plain rectangle far faster.
                    container(
                        container(space())
                            .width(Fill)
                            .height(Fill)
                            .style(move |_| container::background(veil))
                    )
                    .padding(6)
                )
            ]
            .into()
        } else {
            base.into()
        };

        // Press and move to pick a watch up; entering another while carrying
        // moves it there. Press and release in place to edit it.
        let mut area = mouse_area(base)
            .on_enter(Message::DragOver(w.id))
            .on_move(move |at| Message::Stir(id, at))
            .on_exit(Message::Leave(w.id));
        area = match carried {
            Some(_) => area.interaction(mouse::Interaction::Grabbing),
            None => area
                .on_press(Message::DragStart(id))
                .interaction(mouse::Interaction::Grab),
        };

        // Hide the controls while dragging so they don't flicker across.
        if carried.is_some() {
            return area.into();
        }
        // …until the pointer has rested on this watch, and once it idles.
        let rested = self
            .hover
            .is_some_and(|h| h.id == w.id && h.shown(self.last_frame));
        let top: Element<'a, Message> = if rested {
            let controls = if self.settings.hover_menu {
                self.hover_controls(w, index)
            } else {
                let mut actions = row![chip(p, "Edit", Message::Edit(index))].spacing(4);
                if let Some(id) = id {
                    actions = actions.push(chip(p, "×", Message::Remove(id)));
                }
                actions.into()
            };
            container(controls)
                .width(Fill)
                .align_x(Right)
                .align_y(Top)
                .into()
        } else {
            space::horizontal().into()
        };
        hover(area, passes::only(passes::OVER, top))
    }

    /// The tourbillon runs continuously, as does a reserve hand while its
    /// watch is wound and a date disc snapping over at midnight. Ordinary
    /// hands settle about 30 ms into each 125 ms beat, then the canvas can
    /// sleep. No frame comes sooner than the frame-rate cap allows,
    /// however fast the display refreshes.
    fn next_frame(&self) -> Instant {
        if self.editing.is_none() && self.menu_sliding() {
            return self.frame_due;
        }
        if self.slots_moving() || self.edge_scroll() != 0.0 {
            return self.frame_due;
        }
        let mut visible = std::iter::once(&self.home)
            .chain(&self.watches)
            .enumerate()
            .filter(|(i, _)| self.editing.is_none_or(|index| index == *i))
            .map(|(_, w)| w);
        if visible.any(|w| w.face.animating(&w.reading)) {
            return self.frame_due;
        }
        let rest = self.escapement.rest_delay(self.home.reading.seconds);
        (self.last_frame + rest).max(self.frame_due)
    }

    /// Everything a face needs to draw watch `w` now.
    fn context<'a>(&'a self, w: &'a Watch) -> Context<'a> {
        let r = &w.reading;
        let esc = &self.escapement;
        Context {
            design: w.face.design(self.settings.winding_crowns),
            case: w.case.metal(),
            hands: w.hands,
            lettering: w.lettering,
            dial: w.dial_color,
            matte: w.matte,
            subsurface: w.subsurface,
            hand_weight: w.hand_weight,
            traced: self.ray_traced(),
            lighting: traced::Lighting {
                room: self.room(),
                softness: level(self.settings.lighting_softness),
            },
            date: w.date,
            // Kept with the watch, and used where its face has such a disc.
            roulette: w.roulette && w.face.roulette_date(w.date),
            now: self.now,
            reading: r,
            angles: hand_angles(r.hour, r.minute, r.seconds, esc),
            calendar: Calendar::new(r.date),
            moon_age: self.moon_age,
            southern: w.southern,
            daylight: w.solar_day(),
            escapement: esc,
        }
    }

    fn search_view<'a>(&'a self, s: &'a Search, bounds: iced::Size) -> Element<'a, Message> {
        let p = self.palette();
        let title = match s.mode {
            SearchMode::Add => "Add a city".to_owned(),
            SearchMode::Home => "Choose your home city".to_owned(),
            SearchMode::Change(id) => self
                .watches
                .iter()
                .find(|w| w.id == Some(id))
                .map_or_else(|| "Change city".into(), |w| format!("Replace {}", w.title)),
        };
        let input = text_input("City, region, country or time zone…", &s.query)
            .id(search_input_id())
            .on_input(Message::Query)
            .on_submit(Message::SearchSubmit)
            .size(20)
            .padding(12);

        let today = local_date(self.now, &self.local_tz);
        let results = column(s.results.iter().enumerate().map(|(i, hit)| {
            let reading = hit
                .city
                .time_zone()
                .map(|tz| Reading::new(self.now, &tz, today));
            let (time, offset) = reading
                .map(|r| {
                    (
                        format!("{:02}:{:02}", r.hour, r.minute),
                        format!("{}  ·  {}", day_word(r.day_delta), r.utc_label()),
                    )
                })
                .unwrap_or_default();
            let selected = i == s.selected;
            button(
                row![
                    column![
                        text(&hit.city.name)
                            .wrapping(text::Wrapping::None)
                            .font(fonts::LABEL_ITALIC)
                            .size(21)
                            .color(p.label),
                        text(hit.city.subtitle())
                            .wrapping(text::Wrapping::None)
                            .size(12)
                            .color(p.muted),
                    ]
                    .spacing(2)
                    .width(Fill),
                    space().width(6),
                    column![
                        text(time).size(17).color(p.label),
                        text(offset).size(11).color(p.muted),
                    ]
                    .align_x(Right)
                    .spacing(2),
                ]
                .align_y(Center),
            )
            .on_press(Message::Pick(i))
            .height(62)
            .width(Fill)
            .padding([8, 12])
            .style(move |_, status| {
                let hot = selected || matches!(status, button::Status::Hovered);
                button::Style {
                    background: hot.then(|| Background::from(Color { a: 0.07, ..p.label })),
                    text_color: p.label,
                    border: Border {
                        radius: 8.0.into(),
                        width: if selected { 1.0 } else { 0.0 },
                        color: Color { a: 0.5, ..p.accent },
                    },
                    ..button::Style::default()
                }
            })
            .into()
        }))
        .spacing(2);

        let hint = if s.query.trim().is_empty() {
            "Try “Kyoto”, “Portland, Maine”, “Madras”, “Europe/Paris” or “IST”."
        } else if s.results.is_empty() {
            "No matches in the offline database."
        } else {
            match s.mode {
                SearchMode::Add => "↑ ↓ to choose · Enter to add · Esc to close",
                SearchMode::Change(_) => "↑ ↓ to choose · Enter to replace · Esc to close",
                SearchMode::Home => "↑ ↓ to choose · Enter to set home · Esc to close",
            }
        };

        let panel = container(
            column![
                text(title)
                    .wrapping(text::Wrapping::None)
                    .font(fonts::LABEL_ITALIC)
                    .size(26)
                    .color(p.label),
                input,
                scrollable(container(results).padding(iced::Padding {
                    right: 12.,
                    ..Default::default()
                }))
                .id("city-results")
                .height(
                    (s.results.len() as f32 * 64.)
                        .min(((bounds.height - 232.) / 64.).floor().max(1.) * 64.)
                ),
                text(hint).size(12).color(p.muted),
            ]
            .spacing(12),
        )
        .width(600)
        .padding(22)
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

        // Clicking the dimmed backdrop closes; the panel itself swallows clicks.
        opaque(
            mouse_area(
                container(opaque(panel))
                    .width(Fill)
                    .height(Fill)
                    .center_x(Fill)
                    .padding([if bounds.height >= 880. { 80. } else { 16. }, 8.])
                    .style(move |_| container::Style {
                        background: Some(p.scrim.into()),
                        ..Default::default()
                    }),
            )
            .on_press(Message::CloseSearch),
        )
    }

    fn toast_view<'a>(&'a self, toast: &'a Toast, bounds: iced::Size) -> Element<'a, Message> {
        let p = self.palette();
        let narrow = bounds.width < 520.;
        let label = text(&toast.message)
            .size(if narrow { 13 } else { 15 })
            .color(p.label);
        let mut content = row![if narrow { label.width(Fill) } else { label }]
            .spacing(if narrow { 6 } else { 16 })
            .align_y(Center);
        if toast.undo.is_some() {
            content = content.push(chip(p, "Undo", Message::Undo));
        }
        content = content.push(chip(p, "✕", Message::DismissToast));
        container(opaque(container(content).padding([10, 18]).style(
            move |_| container::Style {
                background: Some(p.panel.into()),
                border: Border {
                    radius: 22.0.into(),
                    width: 1.0,
                    color: Color {
                        a: 0.35,
                        ..p.accent
                    },
                },
                ..Default::default()
            },
        )))
        .width(Fill)
        .height(Fill)
        .align_x(Center)
        .align_y(
            if (self.settings_open && bounds.width < 1100.)
                || (self.editing.is_some() && bounds.width < 760.)
            {
                Top
            } else {
                iced::Bottom
            },
        )
        .padding(if bounds.width < 1100. { 10 } else { 28 })
        .into()
    }
}

/// The grid's order after carrying `id` onto `target` (None: the home
/// watch, either way). The carried watch takes the target's place and the
/// ones in between shift over. None if nothing changes.
fn drag_order(
    order: &[Option<u64>],
    id: Option<u64>,
    target: Option<u64>,
) -> Option<Vec<Option<u64>>> {
    let from = order.iter().position(|&w| w == id)?;
    let to = order.iter().position(|&w| w == target)?;
    if from == to {
        return None;
    }
    let mut order = order.to_vec();
    let carried = order.remove(from);
    order.insert(to, carried);
    Some(order)
}

fn day_word(delta: i32) -> &'static str {
    match delta {
        0 => "Today",
        1 => "Tomorrow",
        -1 => "Yesterday",
        2 => "In 2 days",
        -2 => "2 days ago",
        _ => "",
    }
}

/// Whether the window is out of sight (minimized, full screen or hidden),
/// and whether it is maximized.
fn window_state(id: window::Id) -> Task<(bool, bool)> {
    window::mode(id).then(move |mode| {
        window::is_minimized(id).then(move |minimized| {
            let away = minimized == Some(true) || mode != window::Mode::Windowed;
            // macOS has no maximized state: a zoomed window is one of a
            // certain size.
            window::is_maximized(id)
                .map(move |maximized| (away, maximized && !cfg!(target_os = "macos")))
        })
    })
}

/// Adds to that state the scale of the window's monitor, its corner and
/// the size to ask for to open it as large again. `interface` is the scale
/// the app adds to the system's.
fn window_seen(
    id: window::Id,
    #[cfg_attr(windows, allow(unused_variables))] interface: f32,
    away: bool,
    maximized: bool,
) -> Task<placement::Seen> {
    window::scale_factor(id).then(move |scale| {
        window::position(id).then(move |corner| {
            // The integrated title bar makes a window larger inside than
            // it was asked for: Windows is asked what it would take.
            #[cfg(windows)]
            let size = window::run(id, placement::asked);
            #[cfg(not(windows))]
            let size = window::size(id)
                .map(move |size| Some((size.width * interface, size.height * interface)));
            size.map(move |size| placement::Seen {
                corner: corner.map(|at| (at.x, at.y)),
                // No size, nothing to keep.
                size: size.unwrap_or_default(),
                scale,
                maximized,
                away,
            })
        })
    })
}

/// Where the pointer or the finger is, while a watch is pressed.
fn on_drag(event: Event, _: event::Status, _: window::Id) -> Option<Message> {
    match event {
        Event::Mouse(mouse::Event::CursorMoved { position })
        | Event::Touch(
            iced::touch::Event::FingerPressed { position, .. }
            | iced::touch::Event::FingerMoved { position, .. },
        ) => Some(Message::DragAt(position)),
        _ => None,
    }
}

/// Listen for Escape even in a focused input. Let inputs handle Enter first.
fn on_event(event: Event, status: event::Status, window: window::Id) -> Option<Message> {
    match event {
        Event::Window(window::Event::Resized(_)) => {
            return Some(Message::WindowMoved(window, true));
        }
        Event::Window(window::Event::Moved(_)) => {
            return Some(Message::WindowMoved(window, false));
        }
        #[cfg(target_os = "macos")]
        Event::Window(window::Event::Rescaled(_) | window::Event::Focused) => {
            return Some(Message::WindowMetrics(window));
        }
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
        | Event::Touch(iced::touch::Event::FingerLifted { .. }) => return Some(Message::DragEnd),
        Event::Touch(iced::touch::Event::FingerLost { .. })
        | Event::Window(window::Event::Unfocused) => return Some(Message::CancelDrag),
        _ => {}
    }
    let Event::Keyboard(keyboard::Event::KeyPressed {
        key,
        modifiers,
        repeat,
        ..
    }) = event
    else {
        return None;
    };
    match key.as_ref() {
        Key::Named(Named::Tab | Named::F6)
            if status == event::Status::Ignored
                && !modifiers.command()
                && !modifiers.alt()
                && !repeat =>
        {
            Some(Message::FocusTitle(modifiers.shift()))
        }
        Key::Named(Named::Space)
            if status == event::Status::Ignored && modifiers.is_empty() && !repeat =>
        {
            Some(Message::ActivateTitle)
        }
        Key::Character("e") if modifiers.command() => Some(Message::EditCurrent),
        Key::Named(Named::ArrowLeft) => Some(Message::StepEditor(-1)),
        Key::Named(Named::ArrowRight) => Some(Message::StepEditor(1)),
        Key::Character("k") if modifiers.command() => Some(Message::OpenSearch(SearchMode::Add)),
        Key::Character(",") if modifiers.command() => Some(Message::ToggleSettings),
        Key::Named(Named::Escape) => Some(Message::CloseSearch),
        Key::Named(Named::Enter)
            if status == event::Status::Ignored && modifiers.is_empty() && !repeat =>
        {
            Some(Message::Done)
        }
        Key::Named(Named::ArrowDown) => Some(Message::SearchMove(1)),
        Key::Named(Named::ArrowUp) => Some(Message::SearchMove(-1)),
        _ => None,
    }
}

/// Primary rounded button, with its keyboard shortcut as a quiet hint.
fn pill<'a>(p: Palette, label: &'a str, hint: &'a str, on_press: Message) -> Element<'a, Message> {
    button(
        row![text(label).size(15), text(hint).size(12).color(p.muted)]
            .spacing(10)
            .align_y(Center),
    )
    .on_press(on_press)
    .padding([8, 16])
    .style(move |_, status| pill_style(p, status))
    .into()
}

fn pill_style(p: Palette, status: button::Status) -> button::Style {
    button::Style {
        background: Some(
            Color {
                a: if matches!(status, button::Status::Hovered) {
                    0.30
                } else {
                    0.18
                },
                ..p.accent
            }
            .into(),
        ),
        text_color: p.label,
        border: Border {
            radius: 18.0.into(),
            width: 1.0,
            color: Color { a: 0.6, ..p.accent },
        },
        ..button::Style::default()
    }
}

/// Small translucent control.
fn chip(p: Palette, label: &str, on_press: Message) -> Element<'_, Message> {
    button(text(label).size(13))
        .on_press(on_press)
        .padding([4, 10])
        .style(move |_, status| button::Style {
            background: Some(
                Color {
                    a: if matches!(status, button::Status::Hovered) {
                        0.95
                    } else {
                        0.75
                    },
                    ..p.chip
                }
                .into(),
            ),
            text_color: p.label,
            border: Border {
                radius: 12.0.into(),
                width: 1.0,
                color: Color { a: 0.4, ..p.accent },
            },
            ..button::Style::default()
        })
        .into()
}

/// Segmented-control button.
fn toggle(p: Palette, label: &str, active: bool, on_press: Message) -> Element<'_, Message> {
    button(text(label).size(13))
        .on_press(on_press)
        .padding([5, 12])
        .style(move |_, status| button::Style {
            background: Some(
                Color {
                    a: if active {
                        0.35
                    } else if matches!(status, button::Status::Hovered) {
                        0.15
                    } else {
                        0.0
                    },
                    ..p.accent
                }
                .into(),
            ),
            text_color: if active { p.label } else { p.muted },
            border: Border {
                radius: 14.0.into(),
                width: 1.0,
                color: Color {
                    a: if active { 0.7 } else { 0.3 },
                    ..p.accent
                },
            },
            ..button::Style::default()
        })
        .into()
}

/// Where a control sits: in the shared settings panel or watch editor.
#[derive(Debug, Clone, Copy)]
enum Look {
    Panel,
    Editor,
    OnWatch,
}

/// The moving part of an on/off switch.
fn switch_track<'a>(p: Palette, on: bool) -> Element<'a, Message> {
    let knob = container(text(""))
        .width(10)
        .height(10)
        .style(move |_| container::Style {
            background: Some(if on { p.label } else { p.muted }.into()),
            border: Border {
                radius: 5.0.into(),
                ..Border::default()
            },
            ..Default::default()
        });
    container(knob)
        .width(26)
        .height(14)
        .padding(2)
        .align_x(if on { Right } else { iced::Left })
        .style(move |_| container::Style {
            background: Some(
                Color {
                    a: if on { 0.75 } else { 0.15 },
                    ..p.accent
                }
                .into(),
            ),
            border: Border {
                radius: 7.0.into(),
                width: 1.0,
                color: Color { a: 0.6, ..p.accent },
            },
            ..Default::default()
        })
        .into()
}

/// Optional features in the watch editor.
fn switch<'a>(p: Palette, label: &'a str, on: bool, on_press: Message) -> Element<'a, Message> {
    button(
        row![text(label).size(13).color(p.label), switch_track(p, on)]
            .spacing(6)
            .align_y(Center),
    )
    .on_press(on_press)
    .padding([4, 10])
    .style(move |_, status| button::Style {
        background: Some(
            Color {
                a: if matches!(status, button::Status::Hovered) {
                    0.97
                } else {
                    0.88
                },
                ..p.chip
            }
            .into(),
        ),
        border: Border {
            radius: 14.0.into(),
            width: 1.0,
            color: Color { a: 0.5, ..p.accent },
        },
        ..button::Style::default()
    })
    .into()
}

/// A stored 0..=1 setting. A hand-edited settings file may hold anything.
fn level(stored: f32) -> f32 {
    if stored.is_finite() {
        stored.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// A watch's finish from its stored id; unknown or absent keeps the
/// face's own.
fn finish(id: Option<&str>) -> Finish {
    id.and_then(Finish::from_id).unwrap_or_default()
}

/// A stored hand thickness, which runs past 100%.
fn hand_level(stored: f32) -> f32 {
    if stored.is_finite() {
        stored.clamp(0.0, MAX_HAND_WEIGHT)
    } else {
        0.0
    }
}

/// A watch's dial colour from its stored id; unknown or absent keeps the
/// face's own.
fn dial_color(id: Option<&str>) -> DialColor {
    id.and_then(DialColor::from_id).unwrap_or_default()
}

/// As `finish`, among those offered for lettering.
fn lettering(id: Option<&str>) -> Finish {
    let finish = finish(id);
    if Finish::LETTERING.contains(&finish) || matches!(finish, Finish::Custom(_)) {
        finish
    } else {
        Finish::Original
    }
}

/// One dot per option; a click picks it. The chosen one is ringed.
/// `show` gives an option's name and metal; the option that leaves the
/// face as designed has no metal and is the hollow dot.
fn swatches<'a, T: Copy + PartialEq>(
    p: Palette,
    label: &'a str,
    options: &[T],
    show: impl Fn(T) -> (&'static str, Option<Metal>),
    selected: Option<T>,
    on_select: impl Fn(T) -> Message,
    look: Look,
) -> Element<'a, Message> {
    let size = match look {
        Look::Panel => 18.,
        Look::Editor => 24.,
        Look::OnWatch => 15.,
    };
    let dots = row(options.iter().map(|&c| {
        let (name, metal) = show(c);
        // Lit from the top left, like the watches.
        let fill: Option<iced::Background> = metal.map(|m| {
            iced::gradient::Linear::new(iced::Radians(3.0 * std::f32::consts::FRAC_PI_4))
                .add_stop(0.0, m.light)
                .add_stop(0.45, m.mid)
                .add_stop(1.0, m.dark)
                .into()
        });
        let chosen = selected == Some(c);
        let action = on_select(c);
        let custom = matches!(
            action,
            Message::OpenCasePicker(_) | Message::OpenColorPicker(..)
        );
        let fill = if custom && !chosen {
            Some(case_picker::spectrum().into())
        } else {
            fill
        };
        let dot = button(
            text(if custom { "+" } else { "" })
                .size(size * 0.75)
                .width(Fill)
                .height(Fill)
                .align_x(Center)
                .align_y(Center),
        )
        .on_press(action)
        .width(size)
        .height(size)
        .padding(0)
        .style(move |_, status| button::Style {
            background: Some(fill.unwrap_or(Color::TRANSPARENT.into())),
            text_color: if chosen && metal.is_some_and(|m| !m.blackened()) {
                Color::BLACK
            } else {
                Color::WHITE
            },
            border: Border {
                radius: (size / 2.0).into(),
                width: if matches!(status, button::Status::Hovered) {
                    2.0
                } else {
                    1.0
                },
                color: Color {
                    a: if fill.is_some() { 0.6 } else { 0.9 },
                    ..p.accent
                },
            },
            ..button::Style::default()
        });
        let ringed = container(dot).padding(3).style(move |_| container::Style {
            border: Border {
                radius: (size / 2.0 + 3.0).into(),
                width: 1.5,
                color: if chosen { p.label } else { Color::TRANSPARENT },
            },
            ..Default::default()
        });
        let name = container(text(name).size(12).color(p.label))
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
        tooltip(ringed, name, tooltip::Position::Bottom).into()
    }))
    .spacing(2)
    .align_y(Center);
    match look {
        Look::Panel => dots.into(),
        Look::OnWatch => container(
            row![text(label).size(11).color(p.muted), dots]
                .spacing(6)
                .align_y(Center),
        )
        .padding([2, 9])
        .style(move |_| container::Style {
            background: Some(Color { a: 0.92, ..p.chip }.into()),
            border: Border {
                radius: 14.0.into(),
                width: 1.0,
                color: Color { a: 0.5, ..p.accent },
            },
            ..Default::default()
        })
        .into(),
        Look::Editor => {
            let name = selected.map(|v| show(v).0).unwrap_or("Mixed");
            column![
                row![
                    text(label).size(13).color(p.label),
                    space::horizontal(),
                    text(name).size(13).color(p.muted)
                ],
                dots
            ]
            .spacing(2)
            .into()
        }
    }
}

/// A slider from 0 to `most`, where 1 is shown as 100%.
fn level_slider<'a>(
    p: Palette,
    label: &'a str,
    value: f32,
    most: f32,
    on_change: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    column![
        row![
            text(label).size(13).color(p.label),
            space::horizontal(),
            text(format!("{:.0}%", value * 100.))
                .size(13)
                .color(p.muted)
        ],
        slider(0.0..=most, value, on_change)
            .on_release(Message::LookChosen)
            .step(0.01_f32)
            .width(Fill)
    ]
    .spacing(2)
    .into()
}

/// Dropdown of every face.
fn face_picker<'a>(
    p: Palette,
    selected: Option<FaceKind>,
    on_select: impl Fn(FaceKind) -> Message + 'a,
    look: Look,
) -> pick_list::PickList<'a, FaceKind, &'static [FaceKind], FaceKind, Message> {
    styled_pick_list(p, &FaceKind::ALL[..], selected, on_select, look)
}

/// A dropdown in the window's theme.
fn styled_pick_list<'a, T>(
    p: Palette,
    options: &'static [T],
    selected: Option<T>,
    on_select: impl Fn(T) -> Message + 'a,
    look: Look,
) -> pick_list::PickList<'a, T, &'static [T], T, Message>
where
    T: ToString + PartialEq + Clone + 'a,
{
    pick_list(options, selected, on_select)
        .text_size(match look {
            Look::Panel | Look::OnWatch => 13,
            Look::Editor => 14,
        })
        .padding([5, 12])
        .style(move |_, status| pick_list::Style {
            text_color: p.label,
            placeholder_color: p.muted,
            handle_color: p.accent,
            background: {
                let hot = matches!(
                    status,
                    pick_list::Status::Hovered | pick_list::Status::Opened { .. }
                );
                match look {
                    Look::Panel => Color {
                        a: if hot { 0.22 } else { 0.10 },
                        ..p.accent
                    },
                    // A darker inset in the watch editor.
                    Look::Editor | Look::OnWatch => Color {
                        a: if hot { 0.97 } else { 0.88 },
                        ..p.chip
                    },
                }
                .into()
            },
            border: Border {
                radius: 14.0.into(),
                width: 1.0,
                color: Color { a: 0.5, ..p.accent },
            },
        })
        .menu_style(move |_| overlay::menu::Style {
            background: p.panel.into(),
            border: Border {
                radius: 8.0.into(),
                width: 1.0,
                color: Color { a: 0.4, ..p.accent },
            },
            text_color: p.label,
            selected_text_color: p.label,
            selected_background: Color {
                a: 0.35,
                ..p.accent
            }
            .into(),
            shadow: iced::Shadow::default(),
        })
}

#[cfg(test)]
mod tests {
    use super::drag_order;

    /// The home watch (None) first, then watches 1 to `n`.
    fn grid(n: u64) -> Vec<Option<u64>> {
        std::iter::once(None).chain((1..=n).map(Some)).collect()
    }

    #[test]
    fn dragging_forward_and_back() {
        let order = grid(4);
        let moved = |id, target| drag_order(&order, id, target).unwrap();
        assert_eq!(
            moved(Some(1), Some(3)),
            [None, Some(2), Some(3), Some(1), Some(4)]
        );
        assert_eq!(
            moved(Some(4), Some(2)),
            [None, Some(1), Some(4), Some(2), Some(3)]
        );
        // Onto the home watch: it takes that place, and the home watch
        // moves over like any other.
        assert_eq!(
            moved(Some(3), None),
            [Some(3), None, Some(1), Some(2), Some(4)]
        );
        // The home watch is carried like any other.
        assert_eq!(
            moved(None, Some(2)),
            [Some(1), Some(2), None, Some(3), Some(4)]
        );
    }

    #[test]
    fn no_change_cases() {
        let order = grid(3);
        assert_eq!(drag_order(&order, Some(2), Some(2)), None);
        assert_eq!(drag_order(&order, None, None), None);
        assert_eq!(drag_order(&order, Some(9), Some(1)), None); // removed meanwhile
        assert_eq!(drag_order(&order, Some(1), Some(9)), None);
    }

    #[test]
    fn controls_wait_for_the_pointer_to_rest() {
        use super::{Duration, Hover, Instant};
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let h = Hover::enter(None, Some(1), at(0));
        assert!(!h.ready(at(1100)));
        assert!(h.ready(at(1200)));
        // Passing on to another watch starts its own wait.
        let other = Hover::enter(Some(h), Some(2), at(1300));
        assert!(!other.ready(at(1400)));
        // A brief slip off a watch whose controls were showing keeps them…
        let left = Hover {
            left: Some(at(2000)),
            ..h
        };
        assert!(Hover::enter(Some(left), Some(1), at(2500)).ready(at(2500)));
        // …a longer absence, or leaving before they showed, starts again.
        assert!(!Hover::enter(Some(left), Some(1), at(3100)).ready(at(3100)));
        let early = Hover {
            left: Some(at(300)),
            ..h
        };
        assert!(!Hover::enter(Some(early), Some(1), at(400)).ready(at(900)));
    }

    #[test]
    fn idle_controls_are_put_away() {
        use super::{Duration, Hover, Instant};
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut h = Hover::enter(None, None, at(0));
        assert!(h.shown(at(4900)));
        assert!(!h.shown(at(5000)));
        // Moving the pointer brings them back after a fresh wait…
        h.stir(at(6000));
        assert!(!h.shown(at(7100)));
        assert!(h.shown(at(7200)));
        // …and moving while they show keeps them up.
        h.stir(at(10000));
        assert!(h.shown(at(14900)));
        // A dropdown holds the pointer away without putting them away.
        h.left = Some(at(11000));
        assert!(h.shown(at(20000)));
        // Idle controls don't earn the grace of a quick return.
        let gone = Hover {
            left: Some(at(16000)),
            ..h
        };
        assert!(!Hover::enter(Some(gone), None, at(16500)).shown(at(16500)));
    }

    /// A tourbillon in view is drawn no faster than the cap, even where
    /// the display would take a frame more often.
    #[test]
    fn frames_keep_to_the_cap() {
        use super::{Duration, Instant, Message};
        let mut app = super::snapshots::scene();
        assert_eq!(app.frame(), Duration::from_secs(1) / 60);
        let frame = app.frame();
        let t0 = Instant::now() + Duration::from_secs(1);
        let _ = app.update(Message::Frame(t0));
        assert_eq!(app.next_frame(), t0 + frame);
        // A frame that wakes a little late does not put off the next.
        let _ = app.update(Message::Frame(t0 + frame + Duration::from_millis(2)));
        assert_eq!(app.next_frame(), t0 + 2 * frame);
        // After a stall the timeline starts afresh.
        let late = t0 + Duration::from_secs(3);
        let _ = app.update(Message::Frame(late));
        assert_eq!(app.next_frame(), late + frame);
        // The cap is the user's to set; a stray saved value snaps to one.
        let _ = app.update(Message::SetFrameRate(30));
        let at = late + Duration::from_secs(1);
        let _ = app.update(Message::Frame(at));
        assert_eq!(app.next_frame(), at + Duration::from_secs(1) / 30);
        // Without a tourbillon the canvas sleeps from beat to beat, and
        // a hand settling after its beat is held to the cap as well.
        app.watches.retain(|w| w.face != super::FaceKind::Grande);
        let mut rest = |seconds| {
            app.home.reading.hour = 12;
            app.home.reading.seconds = seconds;
            for w in &mut app.watches {
                w.reading = app.home.reading.clone();
            }
            app.next_frame()
        };
        assert_eq!(rest(30.05), at + Duration::from_millis(75));
        assert_eq!(rest(30.01), at + Duration::from_secs(1) / 30);
        app.settings.frame_rate = 100;
        assert_eq!(app.frame_rate(), 120);
        app.settings.scale = super::Scale(70);
        assert_eq!(app.scale(), super::Scale(67));
        app.settings.scale = super::Scale(0);
        assert_eq!(app.scale(), super::Scale(50));
    }

    /// Hovering back over the slot it came from undoes the move.
    #[test]
    fn hovering_back_restores() {
        let start = grid(4);
        let over = drag_order(&start, Some(2), Some(4)).unwrap(); // [home, 1, 3, 4, 2]
        assert_eq!(drag_order(&over, Some(2), Some(3)), Some(start));
    }
}

#[cfg(test)]
mod snapshots;
