use std::time::{Duration, Instant};

use iced::event::{self, Event};
use iced::keyboard::{self, Key, key::Named};
use iced::mouse;
use iced::widget::{
    button, canvas, column, container, hover, mouse_area, opaque, overlay, pick_list, row,
    scrollable, slider, space, stack, text, text_input, tooltip,
};
use iced::{
    Background, Border, Center, Color, Element, Fill, Right, Subscription, Task, Theme, Top, window,
};
use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::complications::{self, Calendar};
use crate::geo::{self, City, Hit};
use crate::movement::{Escapement, hand_angles};
use crate::settings::{MIN_OPACITY, Settings, WatchConfig, WatchSize};
use crate::time::{Reading, SmoothClock};
use crate::ui::face::{CaseMetal, Context, DialColor, FaceKind, Finish, Metal, WatchFace};
use crate::ui::fonts;
use crate::ui::theme::{Palette, ThemeKind};

mod menu_bar;
mod settings_panel;

const TOAST_DURATION: Duration = Duration::from_secs(8);
/// How long the pointer rests on a watch before its controls appear, so
/// they don't flash up while it merely passes over.
const HOVER_DELAY: Duration = Duration::from_millis(800);
/// Controls already showing survive the pointer leaving for this long:
/// a slip off the edge, or a trip into an open dropdown.
const HOVER_GRACE: Duration = Duration::from_secs(1);
/// Controls showing over a watch are put away once the pointer has sat
/// still on it, untouched, for this long.
const HOVER_IDLE: Duration = Duration::from_secs(5);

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
    /// South of the equator the moon waxes from the left.
    southern: bool,
    reading: Reading,
    /// Static dial geometry; cleared when what it shows changes.
    dial: canvas::Cache,
    dial_key: u64,
}

impl Watch {
    fn new(
        id: Option<u64>,
        title: String,
        tz: TimeZone,
        face: FaceKind,
        southern: bool,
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
            southern,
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

struct Search {
    mode: SearchMode,
    query: String,
    results: Vec<Hit>,
    selected: usize,
}

/// A watch being dragged to a new place in the grid.
struct Drag {
    id: u64,
    /// Order before the drag, restored if it is cancelled.
    original: Vec<u64>,
}

struct Toast {
    message: String,
    /// Position and config of a removed watch, for Undo.
    undo: Option<(usize, WatchConfig)>,
    until: Instant,
}

pub struct App {
    clock: SmoothClock,
    now: Timestamp,
    /// Days since new moon, shared by every watch.
    moon_age: f64,
    last_frame: Instant,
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
    hover: Option<Hover>,
    /// Built from the theme setting; kept so it isn't rebuilt every frame.
    theme: Theme,
    /// The renderer can show the desktop through the window. False until
    /// the window has opened and been asked.
    see_through: bool,
    settings_open: bool,
    /// The menu row, when it hides itself.
    reveal: menu_bar::Reveal,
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
    Move(u64, i32),
    /// Pointer pressed on a watch: pick it up.
    DragStart(u64),
    /// Pointer entered a watch (None: the home watch): its controls show
    /// once it has rested there, and a watch being dragged moves here.
    DragOver(Option<u64>),
    /// Pointer left a watch (None: the home watch).
    Leave(Option<u64>),
    /// Pointer moved over a watch (None: the home watch).
    Stir(Option<u64>),
    /// Left button released anywhere.
    DragEnd,
    ResetHome,
    SetGlobalFace(FaceKind),
    SetTheme(ThemeKind),
    /// One case metal for every watch.
    SetGlobalCase(CaseMetal),
    /// Set one watch's case metal (None: the home watch).
    SetWatchCase(Option<u64>, CaseMetal),
    /// Set the finish of one watch's hands (None: the home watch).
    SetWatchHands(Option<u64>, Finish),
    /// Set the finish of one watch's dial lettering (None: the home watch).
    SetWatchLettering(Option<u64>, Finish),
    /// Set one watch's dial colour (None: the home watch).
    SetWatchDial(Option<u64>, DialColor),
    /// Show or hide one watch's optional date window (None: the home watch).
    SetWatchDate(Option<u64>, bool),
    /// Set one watch's face (None: the home watch).
    SetWatchFace(Option<u64>, FaceKind),
    SetSize(WatchSize),
    /// The window has opened: find out whether it can be see-through.
    WindowOpened(window::Id),
    WindowResized(window::Id),
    SeeThrough(bool),
    /// Background opacity while the slider is dragged…
    SetOpacity(f32),
    /// …saved once it is let go.
    OpacityChosen,
    /// Open or close the settings panel.
    ToggleSettings,
    /// Let the menu row hide itself.
    SetAutoHide(bool),
    /// Show every setting in the menu row, or only the gear.
    SetFullMenu(bool),
    /// A dropdown in the menu row opened or closed.
    MenuDropdown(bool),
    /// Left button pressed anywhere (followed while the menu hides itself).
    PointerDown,
    /// Pointer height in the window, or None once it has left.
    Pointer(Option<f32>),
    Undo,
    DismissToast,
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
            hover: None,
            theme,
            see_through: false,
            settings_open: false,
            reveal: menu_bar::Reveal::new(Instant::now()),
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
        let southern = settings.home.as_ref().is_some_and(|c| c.lat < 0.0);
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
            ..Watch::new(None, title, tz, face, southern, now, local_tz)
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

    /// The controls over a watch were used: keep them up.
    fn touch(&mut self) {
        if let Some(h) = &mut self.hover {
            h.active = self.last_frame;
        }
    }

    /// Recreate on-screen watches from settings.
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
                    ..Watch::new(
                        Some(w.id),
                        title,
                        tz,
                        face,
                        w.city.lat < 0.0,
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

    /// How solid the window background is, MIN_OPACITY..=1. Always solid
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
        match message {
            Message::Frame(at) => {
                self.slide_menu(at, at.saturating_duration_since(self.last_frame));
                self.last_frame = at;
                self.now = self.clock.now(at);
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
                    w.reading = Reading::new(self.now, &w.tz, today);
                    let key = w.face.dial_key(&w.reading, self.moon_age, w.southern);
                    if w.dial_key != key {
                        w.dial_key = key;
                        w.dial.clear();
                    }
                }
                if self.toast.as_ref().is_some_and(|t| at >= t.until) {
                    self.toast = None;
                }
            }
            Message::OpenSearch(mode) => {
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
                if let Some(drag) = self.drag.take() {
                    self.reorder(&drag.original);
                } else if self.settings_open {
                    return self.update(Message::ToggleSettings);
                } else {
                    self.search = None;
                }
            }
            Message::DragStart(id) => {
                self.drag = Some(Drag {
                    id,
                    original: self.settings.watches.iter().map(|w| w.id).collect(),
                });
            }
            Message::Stir(id) => {
                let now = self.last_frame;
                match self.hover.as_mut().filter(|h| h.id == id) {
                    Some(h) => h.stir(now),
                    None => self.hover = Some(Hover::enter(self.hover, id, now)),
                }
            }
            Message::Leave(id) => {
                if let Some(h) = self.hover.as_mut().filter(|h| h.id == id) {
                    h.left = Some(self.last_frame);
                }
            }
            Message::DragOver(target) => {
                self.hover = Some(Hover::enter(self.hover, target, self.last_frame));
                if let Some(drag) = &self.drag {
                    let order: Vec<u64> = self.settings.watches.iter().map(|w| w.id).collect();
                    if let Some(order) = drag_order(&order, drag.id, target) {
                        self.reorder(&order);
                    }
                }
            }
            Message::DragEnd => {
                self.reveal.pressed(false);
                if let Some(drag) = self.drag.take() {
                    let now: Vec<u64> = self.settings.watches.iter().map(|w| w.id).collect();
                    if now != drag.original {
                        self.persist();
                    }
                }
            }
            Message::Query(q) => {
                if let Some(s) = &mut self.search {
                    s.results = geo::db().search(&q, SEARCH_RESULTS);
                    s.selected = 0;
                    s.query = q;
                }
            }
            Message::SearchMove(delta) => {
                if let Some(s) = &mut self.search
                    && !s.results.is_empty()
                {
                    let n = s.results.len() as i32;
                    s.selected = (s.selected as i32 + delta).rem_euclid(n) as usize;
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
            }
            Message::Remove(id) => {
                if let Some(idx) = self.settings.watches.iter().position(|w| w.id == id) {
                    let removed = self.settings.watches.remove(idx);
                    self.toast = Some(Toast {
                        message: format!("Removed {}", removed.city.name),
                        undo: Some((idx, removed)),
                        until: self.last_frame + TOAST_DURATION,
                    });
                    self.persist();
                    self.rebuild();
                }
            }
            Message::Undo => {
                if let Some(Toast {
                    undo: Some((idx, config)),
                    ..
                }) = self.toast.take()
                {
                    let idx = idx.min(self.settings.watches.len());
                    self.settings.watches.insert(idx, config);
                    self.persist();
                    self.rebuild();
                }
            }
            Message::Move(id, delta) => {
                let list = &mut self.settings.watches;
                if let Some(i) = list.iter().position(|w| w.id == id) {
                    let j = i as i32 + delta;
                    if (0..list.len() as i32).contains(&j) {
                        list.swap(i, j as usize);
                        self.persist();
                        self.rebuild();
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
            Message::SetGlobalCase(case) => {
                // "Match all", as for faces: overrides cleared. Rebuilding
                // the watches drops their cached dials.
                self.settings.case = case.id().into();
                self.settings.home_case = None;
                for w in &mut self.settings.watches {
                    w.case = None;
                }
                self.persist();
                self.rebuild();
            }
            Message::SetWatchCase(id, case) => {
                self.touch();
                let case = Some(case.id().to_string());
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
                self.touch();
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
                self.touch();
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
                self.touch();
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
                self.touch();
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
            Message::SetWatchFace(id, face) => {
                self.touch();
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
            Message::WindowOpened(id) => {
                return window::run(id, |window| {
                    let yes = crate::transparency::supported(window);
                    if yes {
                        crate::transparency::clear_backing(window);
                    }
                    yes
                })
                .map(Message::SeeThrough);
            }
            Message::WindowResized(id) => {
                if self.see_through {
                    return window::run(id, crate::transparency::clear_backing).discard();
                }
            }
            Message::SeeThrough(yes) => self.see_through = yes,
            Message::SetOpacity(opacity) => self.settings.opacity = opacity,
            Message::OpacityChosen => self.persist(),
            Message::ToggleSettings => {
                self.search = None;
                self.settings_open = !self.settings_open;
                self.reveal.dropdown(false, self.last_frame);
            }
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
            Message::SetFullMenu(on) => {
                self.settings.full_menu = on;
                self.persist();
            }
            Message::MenuDropdown(open) => self.reveal.dropdown(open, self.last_frame),
            Message::PointerDown => self.reveal.pressed(true),
            Message::Pointer(y) => self.reveal.pointer(y, self.last_frame),
            Message::DismissToast => self.toast = None,
        }
        Task::none()
    }

    fn pick(&mut self, mode: SearchMode, city: City) {
        match mode {
            SearchMode::Add => {
                let name = city.name.clone();
                self.settings.watches.push(WatchConfig {
                    id: self.settings.next_id(),
                    city,
                    label: None,
                    face: None,
                    case: None,
                    hands: None,
                    lettering: None,
                    dial: None,
                    date: false,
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
            window::resize_events().map(|(id, _)| Message::WindowResized(id)),
            event::listen_with(on_event),
            if self.settings.auto_hide {
                event::listen_with(menu_bar::on_pointer)
            } else {
                Subscription::none()
            },
        ])
    }

    pub fn view<'a>(&'a self) -> Element<'a, Message> {
        let p = self.palette();
        let opacity = self.opacity();
        let cards =
            std::iter::once(self.card(&self.home)).chain(self.watches.iter().map(|w| self.card(w)));
        let grid = row(cards).spacing(20).wrap();

        // A row that hides itself floats over the watches instead, so they
        // stay put as it comes and goes.
        let (header, top) = if self.settings.auto_hide {
            (space().into(), 20.0)
        } else {
            (self.menu_row(self.plate()), 4.0)
        };
        let padding = iced::Padding {
            top,
            right: 28.0,
            bottom: 4.0,
            left: 28.0,
        };
        let main = container(column![
            header,
            scrollable(container(grid).padding(padding).center_x(Fill)).height(Fill),
        ])
        .width(Fill)
        .height(Fill)
        .style(move |_| container::Style {
            background: Some(
                Color {
                    a: opacity,
                    ..p.background
                }
                .into(),
            ),
            ..Default::default()
        });

        // Every layer keeps its place in the stack, if only as an empty one:
        // iced tells them apart by position, and the search box would lose
        // the keyboard if a toast below it ran out.
        let toast = self.toast.as_ref().map(|t| self.toast_view(t));
        let settings = self.settings_open.then(|| self.settings_view());
        let search = self.search.as_ref().map(|s| self.search_view(s));
        let layer = |l: Option<Element<'a, Message>>| l.unwrap_or_else(|| space().into());
        stack![
            main,
            self.floating_menu(),
            layer(settings),
            layer(toast),
            layer(search),
        ]
        .into()
    }

    fn card<'a>(&'a self, w: &'a Watch) -> Element<'a, Message> {
        let p = self.palette();
        let r = &w.reading;
        let size = self.settings.size.pixels();
        let face = canvas(WatchFace {
            // One canvas drives the whole grid, including while scrolled.
            tick: w
                .id
                .is_none()
                .then(|| (self.next_frame(), Message::Frame as fn(Instant) -> Message)),
            kind: w.face,
            dial: &w.dial,
            ctx: self.context(w),
        })
        .width(size)
        .height(size);

        let plate = self.plate();
        // The city name is a button: it opens the search to choose another
        // city (and so time zone) for this watch. A button takes the press,
        // so it doesn't pick the watch up.
        let change = Message::OpenSearch(match w.id {
            Some(id) => SearchMode::Change(id),
            None => SearchMode::Home,
        });
        let title = button(text(&w.title).size(26).font(fonts::LABEL_ITALIC))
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
                text(format!(
                    "{:02}:{:02}  ·  {}  ·  {}",
                    r.hour,
                    r.minute,
                    day_word(r.day_delta),
                    r.utc_label()
                ))
                .size(13)
                .color(p.muted),
            ]
            .spacing(6)
            .align_x(Center),
        )
        .padding([4, 14])
        .style(move |_| container::Style {
            background: plate,
            border: Border {
                radius: 12.0.into(),
                ..Border::default()
            },
            ..Default::default()
        });
        let base = column![face, caption].spacing(2).align_x(Center);

        // Controls appear while the pointer is over the watch.
        let id = w.id;
        // Stacked, so they fit over the smallest watch.
        let pickers = column![
            face_picker(
                p,
                Some(w.face),
                move |f| Message::SetWatchFace(id, f),
                Look::OnWatch
            ),
            swatches(
                p,
                "Case",
                &CaseMetal::ALL,
                |c| (c.name(), c.metal()),
                Some(w.case),
                move |c| Message::SetWatchCase(id, c),
                Look::OnWatch
            ),
            swatches(
                p,
                "Hands",
                &Finish::ALL,
                |f| (f.name(), f.metal()),
                Some(w.hands),
                move |f| Message::SetWatchHands(id, f),
                Look::OnWatch
            ),
            swatches(
                p,
                "Lettering",
                &Finish::LETTERING,
                |f| (f.name(), f.metal()),
                Some(w.lettering),
                move |f| Message::SetWatchLettering(id, f),
                Look::OnWatch
            ),
        ]
        .spacing(4)
        .align_x(Right);
        // Offered on every face whose dial is not itself the design.
        let pickers = if w.face.dial_colors() {
            pickers.push(swatches(
                p,
                "Dial",
                &DialColor::ALL,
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
                    });
                    (d.name(), metal)
                },
                Some(w.dial_color),
                move |d| Message::SetWatchDial(id, d),
                Look::OnWatch,
            ))
        } else {
            pickers
        };
        // Offered only on faces where the date window is optional.
        let pickers = if w.face.optional_date() {
            pickers.push(switch(
                p,
                "Date",
                w.date,
                Message::SetWatchDate(id, !w.date),
            ))
        } else {
            pickers
        };
        let chips = match w.id {
            Some(id) => row![
                chip(p, "‹", Message::Move(id, -1)),
                chip(p, "›", Message::Move(id, 1)),
                chip(p, "✕", Message::Remove(id)),
            ],
            None => {
                let r = row![chip(
                    p,
                    "Change city",
                    Message::OpenSearch(SearchMode::Home)
                )];
                if self.settings.home.is_some() {
                    r.push(chip(p, "Use system", Message::ResetHome))
                } else {
                    r
                }
            }
        }
        .spacing(4);
        let controls: Element<'a, Message> =
            column![chips, pickers].spacing(4).align_x(Right).into();
        let dragging = self.drag.as_ref().map(|d| d.id);
        let lifted = dragging.is_some() && dragging == w.id;
        // The watch being carried is outlined where it will land.
        let base = container(base).padding(8).style(move |_| container::Style {
            background: lifted.then(|| {
                Color {
                    a: 0.10,
                    ..p.accent
                }
                .into()
            }),
            border: Border {
                radius: 18.0.into(),
                width: if lifted { 1.5 } else { 0.0 },
                color: Color { a: 0.7, ..p.accent },
            },
            ..Default::default()
        });

        // Press to pick a watch up; entering another while carrying moves it
        // there. The home watch stays first and can't be picked up.
        let mut area = mouse_area(base)
            .on_enter(Message::DragOver(w.id))
            .on_move(move |_| Message::Stir(id))
            .on_exit(Message::Leave(w.id));
        area = match (w.id, dragging) {
            (_, Some(_)) => area.interaction(mouse::Interaction::Grabbing),
            (Some(id), None) => area
                .on_press(Message::DragStart(id))
                .interaction(mouse::Interaction::Grab),
            (None, None) => area,
        };

        // Hide the controls while dragging so they don't flicker across.
        if dragging.is_some() {
            return area.into();
        }
        // …until the pointer has rested on this watch, and once it idles.
        let rested = self
            .hover
            .is_some_and(|h| h.id == w.id && h.shown(self.last_frame));
        let top: Element<'a, Message> = if rested {
            container(controls)
                .width(Fill)
                .align_x(Right)
                .align_y(Top)
                .into()
        } else {
            space::horizontal().into()
        };
        hover(area, top)
    }

    /// The tourbillon runs continuously, as does a reserve hand while its
    /// watch is wound and a date disc snapping over at midnight. Ordinary hands settle about 30 ms into each 125 ms
    /// beat, then the canvas can sleep.
    fn next_frame(&self) -> Instant {
        if self.menu_sliding() {
            return self.last_frame;
        }
        if std::iter::once(&self.home)
            .chain(&self.watches)
            .any(|w| w.face == FaceKind::Grande)
        {
            return self.last_frame;
        }
        if std::iter::once(&self.home).chain(&self.watches).any(|w| {
            let r = &w.reading;
            complications::date_snapping(r.hour, r.minute, r.seconds)
                || match w.face {
                    FaceKind::Aviateur => {
                        complications::eight_day_winding(r.date, r.hour, r.minute, r.seconds)
                    }
                    FaceKind::Quantieme => {
                        complications::daily_winding(r.hour, r.minute, r.seconds)
                            || complications::outsize_date_stepping(
                                r.date, r.hour, r.minute, r.seconds,
                            )
                    }
                    _ => false,
                }
        }) {
            return self.last_frame;
        }
        self.last_frame + self.escapement.rest_delay(self.home.reading.seconds)
    }

    /// Everything a face needs to draw watch `w` now.
    fn context<'a>(&'a self, w: &'a Watch) -> Context<'a> {
        let r = &w.reading;
        let esc = &self.escapement;
        Context {
            case: w.case.metal(),
            hands: w.hands,
            lettering: w.lettering,
            dial: w.dial_color,
            date: w.date,
            reading: r,
            angles: hand_angles(r.hour, r.minute, r.seconds, esc),
            calendar: Calendar::new(r.date),
            moon_age: self.moon_age,
            southern: w.southern,
            escapement: esc,
        }
    }

    fn search_view<'a>(&'a self, s: &'a Search) -> Element<'a, Message> {
        let p = self.palette();
        let title = match s.mode {
            SearchMode::Add => "Add a city",
            SearchMode::Home => "Choose your home city",
            SearchMode::Change(_) => "Change this watch's city",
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
                            .font(fonts::LABEL_ITALIC)
                            .size(21)
                            .color(p.label),
                        text(hit.city.subtitle()).size(12).color(p.muted),
                    ]
                    .spacing(2),
                    space::horizontal(),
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
            "↑ ↓ to choose · Enter to add · Esc to close"
        };

        let panel = container(
            column![
                text(title)
                    .font(fonts::LABEL_ITALIC)
                    .size(26)
                    .color(p.label),
                input,
                results,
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
                    .padding([90, 0])
                    .style(move |_| container::Style {
                        background: Some(p.scrim.into()),
                        ..Default::default()
                    }),
            )
            .on_press(Message::CloseSearch),
        )
    }

    fn toast_view<'a>(&'a self, toast: &'a Toast) -> Element<'a, Message> {
        let p = self.palette();
        let mut content = row![text(&toast.message).size(15).color(p.label)]
            .spacing(16)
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
        .align_y(iced::Bottom)
        .padding(28)
        .into()
    }
}

/// The watch order after carrying `id` onto `target` (None: the pinned home
/// watch, i.e. the front). The carried watch takes the target's place and
/// the ones in between shift over. None if nothing changes.
fn drag_order(order: &[u64], id: u64, target: Option<u64>) -> Option<Vec<u64>> {
    let from = order.iter().position(|&w| w == id)?;
    let to = match target {
        None => 0,
        Some(t) => order.iter().position(|&w| w == t)?,
    };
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

/// Keyboard shortcuts. Uses the raw event stream because a focused text
/// input captures Escape and Enter.
fn on_event(event: Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    if let Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) = event {
        return Some(Message::DragEnd);
    }
    let Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event else {
        return None;
    };
    match key.as_ref() {
        Key::Character("k") if modifiers.command() => Some(Message::OpenSearch(SearchMode::Add)),
        Key::Character(",") if modifiers.command() => Some(Message::ToggleSettings),
        Key::Named(Named::Escape) => Some(Message::CloseSearch),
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
    .style(move |_, status| button::Style {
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
    })
    .into()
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

/// Where a control sits: in the settings panel, or floating over a watch.
#[derive(Debug, Clone, Copy)]
enum Look {
    Panel,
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

/// A labelled on/off switch on a plate, to sit over a watch with the
/// swatch rows.
fn switch<'a>(p: Palette, label: &'a str, on: bool, on_press: Message) -> Element<'a, Message> {
    button(
        row![text(label).size(11).color(p.muted), switch_track(p, on)]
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

/// A watch's finish from its stored id; unknown or absent keeps the
/// face's own.
fn finish(id: Option<&str>) -> Finish {
    id.and_then(Finish::from_id).unwrap_or_default()
}

/// A watch's dial colour from its stored id; unknown or absent keeps the
/// face's own.
fn dial_color(id: Option<&str>) -> DialColor {
    id.and_then(DialColor::from_id).unwrap_or_default()
}

/// As `finish`, among those offered for lettering.
fn lettering(id: Option<&str>) -> Finish {
    let finish = finish(id);
    if Finish::LETTERING.contains(&finish) {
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
        Look::Panel => 18.0,
        Look::OnWatch => 15.0,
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
        let dot = button(text(""))
            .on_press(on_select(c))
            .width(size)
            .height(size)
            .padding(0)
            .style(move |_, status| button::Style {
                background: Some(fill.unwrap_or(Color::TRANSPARENT.into())),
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
        // Labelled, on a nearly solid plate, to stay legible over any dial.
        Look::OnWatch => container(
            row![text(label).size(11).color(p.muted), dots]
                .spacing(6)
                .align_y(Center),
        )
        .padding([2, 10])
        .style(move |_| container::Style {
            background: Some(Color { a: 0.88, ..p.chip }.into()),
            border: Border {
                radius: 14.0.into(),
                width: 1.0,
                color: Color { a: 0.5, ..p.accent },
            },
            ..Default::default()
        })
        .into(),
    }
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
            Look::Panel => 13,
            Look::OnWatch => 12,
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
                    // Nearly solid, to stay legible over any dial.
                    Look::OnWatch => Color {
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

    #[test]
    fn dragging_forward_and_back() {
        let order = [1, 2, 3, 4];
        assert_eq!(drag_order(&order, 1, Some(3)), Some(vec![2, 3, 1, 4]));
        assert_eq!(drag_order(&order, 4, Some(2)), Some(vec![1, 4, 2, 3]));
        // Onto the home watch: to the front.
        assert_eq!(drag_order(&order, 3, None), Some(vec![3, 1, 2, 4]));
    }

    #[test]
    fn no_change_cases() {
        let order = [1, 2, 3];
        assert_eq!(drag_order(&order, 2, Some(2)), None);
        assert_eq!(drag_order(&order, 1, None), None);
        assert_eq!(drag_order(&order, 9, Some(1)), None); // removed meanwhile
        assert_eq!(drag_order(&order, 1, Some(9)), None);
    }

    #[test]
    fn controls_wait_for_the_pointer_to_rest() {
        use super::{Duration, Hover, Instant};
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let h = Hover::enter(None, Some(1), at(0));
        assert!(!h.ready(at(700)));
        assert!(h.ready(at(800)));
        // Passing on to another watch starts its own wait.
        let other = Hover::enter(Some(h), Some(2), at(900));
        assert!(!other.ready(at(1000)));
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
        assert!(!h.shown(at(6700)));
        assert!(h.shown(at(6800)));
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

    /// Hovering back over the slot it came from undoes the move.
    #[test]
    fn hovering_back_restores() {
        let start = [1, 2, 3, 4];
        let over = drag_order(&start, 2, Some(4)).unwrap(); // [1, 3, 4, 2]
        assert_eq!(drag_order(&over, 2, Some(3)), Some(start.to_vec()));
    }
}

#[cfg(test)]
mod snapshots;
