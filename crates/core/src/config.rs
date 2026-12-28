//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(Frame { Classic, Dock, Tiles });
choice!(Quality { High, Balanced, Economy });
choice!(Recipe { Crystal, Pearl, Smoke, Prism });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Lang { Ru, Auto, En, Pl });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    Keyboard,
    Desktop,
    Bin,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::Keyboard,
        Island::Desktop,
        Island::Bin,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub language: Lang,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    pub settings: crate::desk::Placement,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub schedule: Schedule,
    pub glass: Glass,
    pub liquid: bool,
    pub intensity: f32,
    pub depth: f32,
    pub highlights: f32,
    pub chroma: bool,
    pub follow_light: bool,
    pub frost: u8,
    pub saturation: f32,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    /// Empty follows the app accent, "plain" turns off the gradient.
    pub strip_color: String,
    pub strip_end: String,
    pub strip_strength: f32,
    pub reverse_strip: bool,
    pub quality: Quality,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub force_motion: bool,
    pub marquee: bool,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub unified: bool,
    pub frame: Frame,
    pub zoom: f32,
    pub launch_motion: bool,
    pub remember_layout: bool,
    pub height: f32,
    pub padding: f32,
    pub order: Vec<Island>,
    pub widget_version: u8,
    pub gap: f32,
    pub saved_layout: Option<LayoutPreset>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// 0.9: reuse the shell's existing lane. No extra AppBar is requested.
    pub fit_windows: bool,
    /// Snapshot in DIPs, set only by an explicit opt-in. Never follow the widget height.
    pub fixed_reserve: u16,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Offer a separate catalog tab. The search always sees every app.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub any_fullscreen: bool,
    pub exes: Vec<String>,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
    pub clipboard_images: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: Lang::Ru,
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            settings: Default::default(),
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            schedule: Schedule::default(),
            glass: Glass::Live,
            liquid: true,
            intensity: 0.70,
            depth: 0.56,
            highlights: 0.52,
            chroma: true,
            follow_light: true,
            frost: 6,
            saturation: 1.22,
            tint: 0.62,
            accent: String::new(),
            strip_color: String::new(),
            strip_end: String::new(),
            strip_strength: 0.72,
            reverse_strip: false,
            quality: Quality::High,
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            force_motion: false,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Keyboard, Status, Pill, Apps],
            widget_version: 1,
            unified: true,
            frame: Frame::Classic,
            zoom: 0.32,
            launch_motion: true,
            remember_layout: false,
            height: 56.,
            padding: 6.,
            gap: 5.,
            saved_layout: None,
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: false,
            fit_windows: true,
            fixed_reserve: 0,
            icon_size: 28.0,
            magnify: true,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: false, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, codes: false, seconds: 6, agents: Agents::Off, shots: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, any_fullscreen: true, exes: vec![] }
    }
}
impl Default for Ai {
    fn default() -> Self {
        Self { t3: false, codex: false, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
        };
        // The original 0.5 order implicitly enabled AI. Preserve intentional
        // layouts, data sources and every explicit 0.6 choice, including re-enabling it.
        use Island::*;
        if t.get("bar").and_then(|b| b.get("gap")).is_none() && c.bar.order == [Disk, Memory, Cpu, Status, Pill, Apps, Ai] {
            c.bar.order.pop();
        }
        // The layout indicator is new in 1.0. Only migrate the old standard
        // row; keep custom orders and saved presets exactly as chosen.
        if t.get("bar").and_then(|b| b.get("widget_version")).is_none() && c.bar.order == [Disk, Memory, Cpu, Status, Pill, Apps] {
            c.bar.toggle_widget(Keyboard);
        }
        c.repair();
        c
    }
    pub fn repair(&mut self) {
        let bounded = |v: f32, min: f32, max: f32, d: f32| if v.is_finite() { v.clamp(min, max) } else { d };
        self.general.settings = self.general.settings.clean();
        self.look.schedule.repair();
        self.bar.widget_version = 1;
        self.bar.zoom = bounded(self.bar.zoom, 0.10, 0.52, 0.32);
        self.look.strip_strength = bounded(self.look.strip_strength, 0., 1., 0.72);
        if Color::parse(&self.look.strip_end).is_none() {
            self.look.strip_end.clear();
        }
        if self.look.strip_end.len() > 8 {
            self.look.strip_end.clear();
        }
        if self.look.strip_color.len() > 8 {
            self.look.strip_color.clear();
        }
        if !matches!(self.look.strip_color.as_str(), "" | "plain") && Color::parse(&self.look.strip_color).is_none() {
            self.look.strip_color.clear();
        }
        // Old profiles used reserve_space=true by default. Importing it as a new
        // AppBar would shrink Explorer's icon grid on the first run after upgrade.
        if !(40..=128).contains(&self.bar.fixed_reserve) || !self.bar.reserve_space {
            self.bar.fixed_reserve = 0;
            self.bar.reserve_space = false;
        }
        self.bar.height = bounded(self.bar.height, 48., 76., 56.).round();
        self.bar.padding = bounded(self.bar.padding, 3., 10., 6.).round();
        self.look.intensity = bounded(self.look.intensity, 0., 1., 0.70);
        self.bar.gap = bounded(self.bar.gap, 2., 20., 8.).round();
        self.look.depth = bounded(self.look.depth, 0., 1., 0.62);
        self.look.highlights = bounded(self.look.highlights, 0., 1., 0.66);
        self.look.saturation = bounded(self.look.saturation, 0.5, 2., 1.45);
        self.look.frost = self.look.frost.clamp(1, 15);
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}

/// A preset can only change the visual layout. It never grants access to a
/// feed or modifies the user's pins, keyboard shortcuts or privacy choices.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayoutPreset {
    pub order: Vec<Island>,
    pub gap: f32,
    pub icon_size: f32,
    pub magnify: bool,
}
impl LayoutPreset {
    pub fn read(bar: &Bar) -> Self {
        Self { order: bar.order.clone(), gap: bar.gap, icon_size: bar.icon_size, magnify: bar.magnify }
    }
    pub fn apply(&self, bar: &mut Bar) {
        bar.order.clone_from(&self.order);
        bar.gap = self.gap;
        bar.icon_size = self.icon_size;
        bar.magnify = self.magnify;
    }
    pub fn compact() -> Self {
        Self { order: vec![Island::Status, Island::Pill, Island::Apps], gap: 5., icon_size: 23., magnify: false }
    }
    pub fn monitor() -> Self {
        use Island::*;
        Self { order: vec![Network, Disk, Memory, Cpu, Status, Pill, Apps], gap: 7., icon_size: 26., magnify: true }
    }
}
impl Bar {
    pub fn toggle_widget(&mut self, widget: Island) {
        if widget.fixed() {
            return;
        }
        if self.order.contains(&widget) {
            self.order.retain(|i| *i != widget);
        } else if matches!(widget, Island::Network | Island::Disk | Island::Memory | Island::Cpu | Island::ScreenTime | Island::Tray | Island::Keyboard) {
            let i = self.order.iter().position(|v| *v == Island::Status).unwrap_or_default();
            self.order.insert(i, widget);
        } else {
            self.order.push(widget)
        }
    }
    pub fn shift(&mut self, widget: Island, delta: isize) {
        let Some(i) = self.order.iter().position(|x| *x == widget) else { return };
        if let Some(j) = i.checked_add_signed(delta).filter(|j| *j < self.order.len()) {
            self.order.swap(i, j)
        }
    }
}
#[cfg(test)]
mod upgrade {
    use super::*;
    #[test]
    fn migrate_once_preserving_preferences() {
        let mut c = Config::parse(
            r#"[bar]
order=["disk","memory","cpu","status","pill","apps","ai"]
icon_size=32
[general]
welcomed=true
[look]
glass="wallpaper""#,
        );
        assert!(c.general.welcomed);
        assert_eq!(c.look.glass, Glass::Wallpaper);
        assert_eq!(c.bar.icon_size, 32.);
        assert!(!c.bar.order.contains(&Island::Ai));
        assert!(!Config::default().bar.order.contains(&Island::Ai));
        c.bar.toggle_widget(Island::Ai);
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(c, saved);
        assert!(saved.bar.order.contains(&Island::Ai));
        assert!(Config::parse("[bar]\norder=['ai','apps','pill','status']").bar.order.contains(&Island::Ai));
    }
    #[test]
    fn presets_keep_pins_and_permissions() {
        let mut c = Config::default();
        c.bar.pins = Some(vec!["Calculator".into()]);
        let mut prefs = LayoutPreset::read(&c.bar);
        prefs.order.push(Island::Github);
        prefs.apply(&mut c.bar);
        c.bar.saved_layout = Some(prefs.clone());
        LayoutPreset::compact().apply(&mut c.bar);
        c.bar.toggle_widget(Island::Pill);
        c.bar.shift(Island::Status, -1);
        assert_eq!(LayoutPreset::read(&c.bar), LayoutPreset::compact());
        let mut b = Config::parse(&toml::to_string_pretty(&c).unwrap()).bar;
        b.saved_layout.clone().unwrap().apply(&mut b);
        assert_eq!(LayoutPreset::read(&b), prefs);
        assert_eq!(b.pins, c.bar.pins);
        assert_eq!(c.feeds, Feeds::default());
        assert_eq!(c.ai, Ai::default());
    }
}

impl Look {
    /// The manual tint stays untouched when scheduled tints are activated.
    pub fn tint_for(&self, dark: bool) -> f32 {
        if self.schedule.enabled && self.schedule.split_tint {
            f32::from(if dark { self.schedule.night_tint } else { self.schedule.day_tint }) / 100.
        } else {
            self.tint
        }
    }

    pub fn optics(&self, animations: bool) -> crate::optics::Optics {
        crate::optics::Optics {
            liquid: self.liquid && self.intensity > 0. && self.glass != Glass::Solid,
            economy: self.quality == Quality::Economy,
            corners: self.quality == Quality::High,
            depth: self.depth * self.intensity,
            highlights: self.highlights * self.intensity,
            chroma: self.chroma,
            follow: animations && self.follow_light && self.quality != Quality::Economy,
            frost: self.frost,
            saturation: if self.liquid { 1. + (self.saturation - 1.) * self.intensity } else { self.saturation },
        }
    }
}

impl Bar {
    /// An old preference for expanding capsules is kept when switching layouts.
    pub fn floating(&self) -> bool {
        self.unified || self.floating_panels
    }
    pub fn inset(&self) -> f32 {
        if self.unified {
            self.padding.min((self.height - 38.) / 2.)
        } else {
            0.
        }
    }
    pub fn cell_height(&self) -> f32 {
        if self.unified {
            self.height - 2. * self.inset()
        } else {
            (self.height - 16.).max(38.)
        }
    }
    pub fn pill_height(&self) -> f32 {
        if self.unified {
            self.cell_height()
        } else {
            (self.height - 10.).max(42.)
        }
    }
    pub fn slot(&self) -> f32 {
        if self.unified {
            (self.icon_size + 15.).clamp(38., 47.)
        } else {
            42.
        }
    }
}

/// Dimensions are independent from the set of visible widgets and data sources.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Proportions {
    pub height: f32,
    pub padding: f32,
    pub gap: f32,
    pub icon: f32,
    pub intensity: f32,
}
impl Proportions {
    pub const BALANCED: Self = Self { height: 56., padding: 6., gap: 5., icon: 28., intensity: 0.70 };
    pub const COMPACT: Self = Self { height: 48., padding: 4., gap: 3., icon: 24., intensity: 0.50 };
    pub const SPACIOUS: Self = Self { height: 66., padding: 8., gap: 7., icon: 32., intensity: 0.78 };
    pub fn apply(self, c: &mut Config) {
        let b = &mut c.bar;
        (b.height, b.padding, b.gap, b.icon_size) = (self.height, self.padding, self.gap, self.icon);
        c.look.intensity = self.intensity;
    }
    pub fn read(c: &Config) -> Self {
        let b = &c.bar;
        Self { height: b.height, padding: b.padding, gap: b.gap, icon: b.icon_size, intensity: c.look.intensity }
    }
}
#[cfg(test)]
mod presentation_tests {
    use super::*;
    #[test]
    fn old_profile_opens_without_overwriting_choices() {
        let text = r#"[bar]
edge='top'
order=['apps','ai','pill','status']
gap=9
icon_size=31
floating_panels=false
hide="covered"
pins=['editor']
[bar.saved_layout]
order=['status','pill','apps']
gap=5
icon_size=23
magnify=false
[look]
tint=0.73
glass="wallpaper"
[games]
any_fullscreen=false"#;
        let mut c = Config::parse(text);
        assert!(c.bar.unified && c.bar.floating());
        assert_eq!(c.bar.hide, Hide::Covered);
        assert_eq!(c.bar.order[1], Island::Ai);
        assert_eq!(c.bar.saved_layout, Some(LayoutPreset::compact()));
        assert!(!c.games.any_fullscreen);
        assert_eq!((c.bar.edge, c.bar.gap, c.bar.icon_size, c.look.glass, c.look.tint), (Edge::Top, 9., 31., Glass::Wallpaper, 0.73));
        c.bar.unified = false;
        assert!(!c.bar.floating());
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn presets_preserve_data_and_fit_controls() {
        let mut c = Config::default();
        assert_eq!(Proportions::read(&c), Proportions::BALANCED);
        let before = c.clone();
        for p in [Proportions::BALANCED, Proportions::COMPACT, Proportions::SPACIOUS] {
            p.apply(&mut c);
            c.repair();
            assert_eq!(Proportions::read(&c), p);
            assert!(c.bar.cell_height() >= 38.);
            assert_eq!(c.bar.order, before.bar.order);
            assert_eq!(c.feeds, before.feeds);
            assert_eq!(c.general, before.general);
        }
        let c = Config::parse("[bar]\nheight=12\npadding=100\n[look]\nintensity=nan");
        assert_eq!((c.bar.height, c.bar.inset(), c.look.intensity), (48., 5., 0.70));
    }
}

impl Bar {
    pub fn fits_windows(&self) -> bool {
        self.hide == Hide::Never && self.fit_windows && !self.reserve_space
    }
    pub fn keep_native(&self) -> bool {
        self.fits_windows() && self.edge == Edge::Bottom
    }
    pub fn lock_margin(&mut self, height: Option<u16>) {
        self.fixed_reserve = height.map_or(0, |h| h.clamp(40, 128));
        self.reserve_space = height.is_some();
    }
    pub fn reservation(&self) -> Option<u16> {
        (self.hide == Hide::Never && self.reserve_space && self.fixed_reserve != 0).then_some(self.fixed_reserve)
    }
}
#[cfg(test)]
mod area_tests {
    use super::*;
    #[test]
    fn no_new_work_area_when_importing_a_legacy_profile() {
        for flag in [true, false] {
            let mut cfg = Config::parse(&format!("[bar]\nreserve_space={flag}\nheight=76\ngap=9\nhide='never'\npins=['browser']"));
            assert!(cfg.bar.reservation().is_none());
            assert_eq!(cfg.bar.pins.as_ref().unwrap(), &["browser"]);
            assert_eq!(cfg.bar.height, 76.);
            for unified in [false, true] {
                cfg.bar.unified = unified;
                for style in [Proportions::COMPACT, Proportions::BALANCED, Proportions::SPACIOUS] {
                    style.apply(&mut cfg);
                    cfg.repair();
                    assert_eq!(cfg.bar.reservation(), None);
                }
            }
        }
        assert_eq!(Bar::default().reservation(), None);
    }
    #[test]
    fn an_explicit_reservation_is_constant_across_height_and_layout_changes() {
        let mut cfg = Config::default();
        cfg.bar.lock_margin(Some(71));
        for h in 48..=76 {
            cfg.bar.height = h as f32;
            cfg.bar.unified = h % 2 == 0;
            cfg.repair();
            assert_eq!(cfg.bar.reservation(), Some(71));
        }
        cfg = Config::parse(&toml::to_string(&cfg).unwrap());
        assert_eq!(cfg.bar.reservation(), Some(71));
        cfg.bar.hide = Hide::Covered;
        assert_eq!(cfg.bar.reservation(), None);
        cfg.bar.hide = Hide::Never;
        assert_eq!(cfg.bar.reservation(), Some(71));
        cfg.bar.lock_margin(None);
        assert_eq!(cfg.bar.reservation(), None);
    }
}

#[test]
fn upgrade_preserves_explicit_placement_choices() {
    for hide in ["never", "covered", "always"] {
        let c = Config::parse(&format!("[bar]\nhide='{hide}'\nreserve_space=false\nfixed_reserve=0\nheight=66"));
        assert_eq!(c.bar.fits_windows(), hide == "never");
        assert_eq!(c.bar.reservation(), None);
        assert_eq!(c.bar.height, 66.);
    }
    let mut c = Config::parse("[bar]\nreserve_space=true\nfixed_reserve=72");
    assert_eq!(c.bar.reservation(), Some(72));
    assert!(!c.bar.keep_native());
    c.bar.lock_margin(None);
    c.bar.fit_windows = false;
    assert!(!Config::parse(&toml::to_string(&c).unwrap()).bar.fits_windows());
}

#[cfg(test)]
mod tool_tests {
    use super::*;
    #[test]
    fn layout_upgrade_runs_only_once() {
        use Island::*;
        let mut c = Config::parse("[bar]\norder=['disk','memory','cpu','status','pill','apps']\nstart_pins=['a']\n[look]\naccent='#ef984a'");
        assert_eq!(c.bar.order, Bar::default().order);
        assert!(c.bar.order.contains(&Keyboard) && !c.bar.order.contains(&Desktop));
        c.bar.toggle_widget(Keyboard);
        let fresh = Config::parse(&toml::to_string(&c).unwrap());
        assert_eq!(fresh, c);
        c.bar.toggle_widget(Desktop);
        c.look.strip_color = "#ffaacc".into();
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()), c);
        assert_eq!(c.bar.order.last(), Some(&Desktop));
        c.bar.toggle_widget(Desktop);
        assert_eq!(c.bar, fresh.bar);
    }
    #[test]
    fn keep_custom_orders_and_validate_the_strip_color() {
        let c = Config::parse("[bar]\norder=['status','apps','pill']\n[look]\nstrip_color='broken'");
        assert_eq!(c.bar.order, [Island::Status, Island::Apps, Island::Pill]);
        assert!(c.look.strip_color.is_empty());
        assert_eq!(Config::parse("[look]\nstrip_color='plain'").look.strip_color, "plain");
    }
}

impl Frame {
    pub fn radius(self, h: f32) -> f32 {
        match self {
            Self::Classic => (h * 0.5 - 2.8).max(0.),
            Self::Dock => h * 0.5,
            Self::Tiles => (h * 0.29).min(18.),
        }
    }
    pub fn fill(self) -> f32 {
        match self {
            Self::Classic => 1.,
            Self::Dock => 0.,
            Self::Tiles => 1.65,
        }
    }
}

impl Recipe {
    fn values(self) -> (f32, f32, f32, f32, f32, u8, bool) {
        match self {
            Self::Crystal => (0.91, 0.74, 0.68, 0.53, 1.30, 6, false),
            Self::Pearl => (0.78, 0.53, 0.72, 0.70, 0.83, 10, false),
            Self::Smoke => (0.7, 0.64, 0.45, 0.86, 0.72, 8, false),
            Self::Prism => (1., 0.88, 0.76, 0.55, 1.55, 6, true),
        }
    }
    pub fn apply(self, l: &mut Look) {
        l.liquid = true;
        if l.glass == Glass::Solid {
            l.glass = Glass::Live;
        }
        (l.intensity, l.depth, l.highlights, l.tint, l.saturation, l.frost, l.chroma) = self.values();
    }
    pub fn matches(self, l: &Look) -> bool {
        l.liquid && l.glass != Glass::Solid && (l.intensity, l.depth, l.highlights, l.tint, l.saturation, l.frost, l.chroma) == self.values()
    }
}

/// Transfer only visual parameters. No file paths, text fields, URLs,
/// pinned items, hotkeys, system integration or sensor permissions.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Appearance {
    luma_style: u8,
    theme: Theme,
    glass: Glass,
    liquid: bool,
    quality: Quality,
    intensity: f32,
    depth: f32,
    highlights: f32,
    chroma: bool,
    follow_light: bool,
    frost: u8,
    saturation: f32,
    tint: f32,
    accent: String,
    strip_color: String,
    strip_end: String,
    strip_strength: f32,
    reverse_strip: bool,
    style: MotionStyle,
    speed: MotionSpeed,
    unified: bool,
    frame: Frame,
    height: f32,
    padding: f32,
    gap: f32,
    icon_size: f32,
    magnify: bool,
    zoom: f32,
    launch_motion: bool,
}
impl Appearance {
    pub fn export(c: &Config) -> Option<String> {
        let (l, b) = (&c.look, &c.bar);
        let s = Self {
            luma_style: 1,
            theme: l.theme,
            glass: l.glass,
            liquid: l.liquid,
            quality: l.quality,
            intensity: l.intensity,
            depth: l.depth,
            highlights: l.highlights,
            chroma: l.chroma,
            follow_light: l.follow_light,
            frost: l.frost,
            saturation: l.saturation,
            tint: l.tint,
            accent: l.accent.clone(),
            strip_color: l.strip_color.clone(),
            strip_end: l.strip_end.clone(),
            strip_strength: l.strip_strength,
            reverse_strip: l.reverse_strip,
            style: l.style,
            speed: l.speed,
            unified: b.unified,
            frame: b.frame,
            height: b.height,
            padding: b.padding,
            gap: b.gap,
            icon_size: b.icon_size,
            magnify: b.magnify,
            zoom: b.zoom,
            launch_motion: b.launch_motion,
        };
        toml::to_string_pretty(&s).ok()
    }
    pub fn parse(text: &str) -> Option<Self> {
        if text.len() > 8192 {
            return None;
        }
        let s: Self = toml::from_str(text).ok()?;
        let color = |v: &str| v.is_empty() || (v.len() <= 7 && Color::parse(v).is_some());
        if s.luma_style != 1 || !(color(&s.accent) || s.accent == "windows") || !(color(&s.strip_color) || s.strip_color == "plain") || !color(&s.strip_end) {
            return None;
        }
        let mut c = Config::default();
        s.apply(&mut c);
        let wanted = Self::export(&c)?;
        c.repair();
        (wanted == Self::export(&c)?).then_some(s)
    }
    pub fn apply(&self, c: &mut Config) {
        let (l, b) = (&mut c.look, &mut c.bar);
        (l.theme, l.glass, l.liquid, l.quality) = (self.theme, self.glass, self.liquid, self.quality);
        (l.intensity, l.depth, l.highlights, l.chroma, l.follow_light) = (self.intensity, self.depth, self.highlights, self.chroma, self.follow_light);
        (l.frost, l.saturation, l.tint, l.accent) = (self.frost, self.saturation, self.tint, self.accent.clone());
        (l.strip_color, l.strip_end, l.strip_strength, l.reverse_strip) = (self.strip_color.clone(), self.strip_end.clone(), self.strip_strength, self.reverse_strip);
        (l.style, l.speed) = (self.style, self.speed);
        (b.unified, b.frame, b.height, b.padding, b.gap, b.icon_size) = (self.unified, self.frame, self.height, self.padding, self.gap, self.icon_size);
        (b.magnify, b.zoom, b.launch_motion) = (self.magnify, self.zoom, self.launch_motion);
    }
}
#[cfg(test)]
mod designs {
    use super::*;
    #[test]
    fn styles_never_export_or_overwrite_private_fields() {
        let mut config = Config::default();
        config.bar.start_pins = Some(vec!["private-name".into()]);
        config.general.name = "private-name".into();
        config.feeds.github = "private-name".into();
        config.bar.frame = Frame::Dock;
        config.look.strip_end = "#11ffee".into();
        config.look.font = "private-name".into();
        for r in Recipe::ALL {
            r.apply(&mut config.look);
            let text = Appearance::export(&config).unwrap();
            assert!(!text.contains("private-name"));
            let mut other = Config::default();
            other.general.win_key = false;
            other.bar.remember_layout = true;
            Appearance::parse(&text).unwrap().apply(&mut other);
            assert!(r.matches(&other.look));
            assert_eq!(other.bar.frame, Frame::Dock);
            assert!(other.bar.start_pins.is_none() && other.bar.remember_layout && !other.general.win_key);
            assert!(Appearance::parse(&(text.clone() + "win_key = true\n")).is_none());
            assert!(Appearance::parse(&text.replace("luma_style = 1", "luma_style = 2")).is_none());
            assert!(Appearance::parse(&text.replace("zoom = 0.32", "zoom = nan")).is_none());
        }
    }
    #[test]
    fn accepts_old_glass_preserves_capsules_and_bounds_bad_inputs() {
        let c = Config::parse("[bar]\nunified=false\nzoom=nan\n[look]\nstrip_strength=5.0\nstrip_end='nope'");
        assert!(!c.bar.unified && !c.bar.remember_layout && c.bar.zoom == 0.32 && c.look.strip_strength == 1. && c.look.strip_end.is_empty());
        for quality in Quality::ALL {
            let l = Look { quality: *quality, ..Look::default() };
            assert_eq!(l.optics(true).follow, *quality != Quality::Economy);
            assert_eq!(l.optics(false).corners, *quality == Quality::High);
        }
    }
}

/// Wall-clock time in local minutes. No geolocation, UTC offset or wake-up timer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Schedule {
    pub enabled: bool,
    pub day: u16,
    pub night: u16,
    pub day_accent: String,
    pub night_accent: String,
    pub split_tint: bool,
    pub day_tint: u8,
    pub night_tint: u8,
}
impl Default for Schedule {
    fn default() -> Self {
        Self { enabled: false, day: 480, night: 1200, day_accent: "#7aa2f7".into(), night_accent: "#a78bfa".into(), split_tint: false, day_tint: 55, night_tint: 72 }
    }
}
impl Schedule {
    fn repair(&mut self) {
        if self.day >= 1440 || self.night >= 1440 || self.day == self.night {
            (self.day, self.night) = (480, 1200);
        }
        self.day_tint = self.day_tint.clamp(30, 95);
        self.night_tint = self.night_tint.clamp(30, 95);
        for accent in [&mut self.day_accent, &mut self.night_accent] {
            if accent != "windows" && (accent.len() > 7 || Color::parse(accent).is_none()) {
                accent.clear();
            }
        }
    }
    pub fn change(&mut self, day: bool, v: f32) {
        let t = (v.clamp(0., 1.) * 95.).round() as u16 * 15;
        if day && t != self.night {
            self.day = t;
        }
        if !day && t != self.day {
            self.night = t;
        }
    }
    /// Keyboard and stepper changes wrap at midnight. Skip the other
    /// handle so that neither can get stuck with an empty interval.
    pub fn step(&mut self, day: bool, later: bool) {
        let (time, other) = if day { (&mut self.day, self.night) } else { (&mut self.night, self.day) };
        let next = |v: u16| (v + if later { 15 } else { 1425 }) % 1440;
        *time = next(*time);
        if *time == other {
            *time = next(*time);
        }
    }

    pub fn override_at(&self, local: i64, flipped: Option<i64>) -> bool {
        self.enabled && flipped == Some(self.period(local).0)
    }

    pub fn toggle_override(&self, local: i64, flipped: Option<i64>) -> Option<i64> {
        (self.enabled && !self.override_at(local, flipped)).then(|| self.period(local).0)
    }

    /// Return the local start and end of the current interval. In a reversed
    /// schedule, the light interval spans midnight. Skipped minutes are fine.
    pub fn period(&self, local: i64) -> (i64, i64, bool) {
        let at = |m: u16| {
            let boundary = i64::from(m) * 60;
            local - (local - boundary).rem_euclid(86400)
        };
        let (a, b) = (at(self.day), at(self.night));
        (a.max(b), a.min(b) + 86400, b > a)
    }
    pub fn dark(&self, local: i64, flipped: Option<i64>) -> bool {
        let (start, _, dark) = self.period(local);
        dark ^ (flipped == Some(start))
    }
    pub fn accent(&self, dark: bool) -> &str {
        if dark {
            &self.night_accent
        } else {
            &self.day_accent
        }
    }
}
#[cfg(test)]
mod schedule_tests {
    use super::*;
    #[test]
    fn exact_boundary_and_one_off_override() {
        let s = Schedule::default();
        assert!(!s.enabled);
        let (day, night) = (8 * 3600, 20 * 3600);
        for base in [-86400, 0, 86400] {
            let d = base + day;
            let n = base + night;
            assert_eq!(s.period(d - 1), (n - 86400, d, true));
            assert_eq!(s.period(d), (d, n, false));
            assert_eq!(s.period(n), (n, d + 86400, true));
            let flip = Some(s.period(d + 60).0);
            assert!(s.dark(n - 1, flip));
            assert!(!s.dark(d + 86400 + 60, flip));
            assert!(!s.dark(n + 1, Some(n)));
            assert!(!s.dark(d + 86400, None));
        }
    }
    #[test]
    fn overnight_interval_and_bad_configuration() {
        let mut s = Schedule { day: 22 * 60, night: 6 * 60, ..Schedule::default() };
        for m in 0..1440 {
            let t = m * 60;
            let (start, end, dark) = s.period(t);
            assert!(start <= t && t < end);
            assert_eq!(dark, (360..1320).contains(&m));
        }
        s.change(false, 88. / 95.);
        assert_eq!(s.night, 360);
        s.change(true, 1.);
        assert_eq!(s.day, 1425);
        let c = Config::parse("[look.schedule]\nenabled=true\nday=65000\nnight=8\nday_accent='http://invalid'");
        let q = &c.look.schedule;
        assert!(q.enabled && q.day == 480 && q.night == 1200 && q.day_accent.is_empty());
        assert_eq!(&Config::parse(&toml::to_string(&c).unwrap()).look.schedule, q);
        let text = Appearance::export(&c).unwrap();
        assert!(!text.contains("schedule") && !text.contains("night_accent"));
    }
}

#[cfg(test)]
mod daily_theme_tests {
    use super::*;
    #[test]
    fn stable_profiles_and_style_files_preserve_user_choices() {
        let mut cfg = Config::parse("[look]\ntheme='dark'\ntint=0.46\naccent='#123456'\n[bar]\nframe='dock'");
        assert_eq!(cfg.look.schedule, Schedule::default());
        assert_eq!(cfg.look.theme, Theme::Dark);
        assert_eq!(cfg.bar.frame, Frame::Dock);
        assert_eq!(cfg.look.tint_for(false), 0.46);
        cfg.look.schedule.enabled = true;
        cfg.look.schedule.split_tint = true;
        cfg.look.schedule.day_tint = 44;
        cfg.look.schedule.night_tint = 88;
        cfg.look.schedule.day = 0;
        let old = cfg.look.schedule.clone();
        let style = Appearance::export(&cfg).unwrap();
        assert!(!style.contains("day_tint") && !style.contains("schedule"));
        let serialized = toml::to_string(&cfg).unwrap();
        let mut other = Config::parse(&serialized);
        Appearance::parse(&Appearance::export(&Config::default()).unwrap()).unwrap().apply(&mut other);
        assert_eq!(other.look.schedule, old);
        assert_eq!(other.look.tint_for(false), 0.44);
        assert_eq!(other.look.tint_for(true), 0.88);
        cfg.look.schedule.enabled = false;
        assert_eq!(cfg.look.tint_for(true), 0.46);
        assert_eq!(cfg.look.accent, "#123456");
    }

    #[test]
    fn scheduled_tints_are_bounded_and_opt_in() {
        let c = Config::parse("[look.schedule]\nenabled=true\nday_tint=0\nnight_tint=255");
        assert_eq!((c.look.schedule.day_tint, c.look.schedule.night_tint), (30, 95));
        assert_eq!(c.look.tint_for(false), c.look.tint_for(true));
        let preview = Config::parse("[look.schedule]\nenabled=true\nday=1200\nnight=420\nnight_accent='windows'");
        assert!(preview.look.schedule.enabled);
        assert_eq!(preview.look.schedule.night_accent, "windows");
        assert_eq!(preview.look.tint_for(true), Look::default().tint);
    }

    #[test]
    fn every_quarter_hour_is_reachable_without_a_collision() {
        for day in [true, false] {
            for later in [true, false] {
                let mut s = Schedule { day: 0, night: 1425, ..Default::default() };
                let original = s.clone();
                let mut visited = std::collections::BTreeSet::new();
                for _ in 0..95 {
                    s.step(day, later);
                    assert_ne!(s.day, s.night);
                    assert!(visited.insert((s.day, s.night)));
                }
                assert_eq!(s, original);
            }
        }
    }

    #[test]
    fn a_temporary_theme_is_cancelled_by_a_second_click_or_a_skipped_boundary() {
        let mut s = Schedule::default();
        assert_eq!(s.toggle_override(0, None), None);
        s.enabled = true;
        let at = 23 * 3600;
        let stamp = s.toggle_override(at, None);
        assert!(s.override_at(at, stamp));
        assert_eq!(s.toggle_override(at + 60, stamp), None);
        assert!(s.override_at(86400 + 60, stamp));
        assert!(!s.override_at(at + 86400, stamp));
        assert!(!s.override_at(at - 86400, stamp));
        assert!(s.dark(at + 86400, stamp));
        assert!(!s.dark(at, stamp));
    }
}
