//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::i18n::{plural, tr};
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

const NAV: f32 = 223.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 12.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Glass => (g::SUN, tr("Glass")),
        Page::Widgets => (g::STASH, tr("Widgets")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let rail = a.cut_left(NAV.min(a.w * 0.34));
    ui.p.fill(rail.inset(7., 7.), 22., if c.dark { smooth_core::color::Color::BLACK.alpha(0.13) } else { smooth_core::color::Color::WHITE.alpha(0.24) });
    let mut nav = rail.inset(15., 14.);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top, 17., 600, c.text);
    ui.right(concat!(env!("CARGO_PKG_VERSION_MAJOR"), ".", env!("CARGO_PKG_VERSION_MINOR")), top.inset(9., 0.), 12., 500, c.faint);
    nav.cut_top(5.0);
    let exit = nav.cut_bottom(36.0).inset(0., 2.);
    ui.button(exit, Some(g::SIGN_OUT), tr("Exit Luma"), Kind::Normal, Act::Quit).tip = Some(tr("Restore Windows taskbar").into());
    nav.cut_bottom(6.);
    let space = if nav.h >= 450. { 9. } else { 2. };
    let item = ((nav.h - space * 2.) / Page::ALL.len() as f32).min(41.);
    for n in 0..3 {
        for j in 0..=n {
            ui.p.circle(a.right() - 15. - 5. * j as f32, a.bottom() - 15. - 5. * (n - j) as f32, 1.25, c.faint);
        }
    }
    let cx = ui.p.area().cx();
    ui.p.fill(rect(cx - 20., 10., 40., 3.), 1.5, c.track);
    for x in Page::ALL {
        if matches!(x, Page::Home | Page::Ai) {
            nav.cut_top(space);
        }
        let r = nav.cut_top(item).inset(0., 1.);
        let on = x == p;
        let (_, name) = page(x);
        if on {
            ui.p.fill(r, 10., c.accent.alpha(if c.dark { 0.20 } else { 0.14 }));
            ui.out.ring = Some((rect(r.x + 3., r.cy() - 7., 3., 14.), 1.5));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(10., 0.);
        let sz = (r.h - 4.).clamp(15., 22.);
        let tile = q.cut_left(24.).center(sz, sz);
        super::symbols::category(ui.p, x, tile);
        q.cut_left(9.);
        ui.text(name, q, 13., if on { 600 } else { 400 }, c.text);
    }
    let mut a = a.inset(22., 16.);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    let centre = tr("Reset size and centre");
    ui.icon_button(head.cut_right(36.).center(32., 32.), g::WINDOW, centre, Act::Set(Rc::new(|cfg| cfg.general.settings = Default::default()))).tip = Some(format!("{centre} · Ctrl+0"));
    ui.text(page(p).1, head.inset(3., 0.), 21.0, 600, c.text);
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn range(&mut self, title: &str, value: f32, display: String, slide: Slide) {
        let w = (self.a.w * 0.42).clamp(110., 270.);
        if let Some(q) = self.row(title, "", w) {
            let t = rect(q.right() - w, q.cy() - 13., w - 57., 26.);
            self.ui.adjust(t, value, title, slide);
            self.ui.right(&display, rect(t.right() + 2., q.y, 55., q.h), 12., 600, self.ui.c.dim);
        }
    }
    fn section(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        // Measure the actual translated text in both the scroll and paint passes.
        let w = (self.a.w - 2. * ROW_PAD - ctl - 14.).max(1.);
        let measure = |s: &str, size| self.ui.p.shared().measure(s, size, 400, Some(w)).1.ceil();
        let title_h = measure(title, 13.5).max(20.);
        let sub_h = if sub.is_empty() { 0. } else { measure(sub, 12.).max(18.) };
        let height = if sub.is_empty() { title_h + 30. } else { title_h + sub_h + 24. };
        let r = self.a.cut_top(height).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let q = r.inset(ROW_PAD, 0.0);
        let top = q.cy() - (title_h + sub_h) * 0.5;
        let t = rect(q.x, top, w, title_h);
        if title_h > 20. {
            self.ui.para(title, t, 13.5, c.text);
        } else {
            self.ui.text(title, t, 13.5, 400, c.text);
        }
        if !sub.is_empty() {
            let subtitle = rect(q.x, t.bottom(), w, sub_h);
            if sub_h > 18. {
                self.ui.para(sub, subtitle, 12., c.dim);
            } else {
                self.ui.text(sub, subtitle, 12., 400, c.dim);
            }
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        // Lay buttons below the heading on narrow screens. Both the measuring
        // pass and the drawing pass must make the same wrapping decision.
        let cell = items.iter().map(|i| self.ui.p.measure(i.0, 12.5, 600)).fold(0., f32::max) + 17.;
        let inner = (self.a.w - 2. * ROW_PAD).max(1.);
        let need = cell * items.len() as f32 + 6.;
        let inline = need <= inner * 0.68;
        let columns = (((inner - 6.) / cell).floor() as usize).clamp(1, items.len());
        let next = if inline {
            let w = (need + 9.).min(inner * 0.68);
            let Some(q) = self.row(title, sub, w) else { return };
            rect(q.right() - w, q.cy() - 17., w, 34.)
        } else {
            let sub_h = if sub.is_empty() { 0. } else { self.ui.p.shared().measure(sub, 12., 400, Some(inner)).1.ceil().max(18.) };
            let t_h = self.ui.p.shared().measure(title, 13.5, 400, Some(inner)).1.ceil().max(20.);
            let r = self.a.cut_top(30. + sub_h + t_h + 38. * items.len().div_ceil(columns) as f32).inset(0., 3.);
            if self.dry {
                return;
            }
            self.ui.p.fill(r, ROW_RADIUS, self.ui.c.card);
            let mut t = r.inset(ROW_PAD, 10.);
            self.ui.para(title, t.cut_top(t_h), 13.5, self.ui.c.text);
            if sub_h > 0. {
                self.ui.para(sub, t.cut_top(sub_h), 12., self.ui.c.dim);
            }
            t.cut_top(6.);
            t.cut_top(34.)
        };
        let v: Vec<_> = items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect();
        let from = self.ui.out.spots.len();
        for (i, cells) in v.chunks(columns).enumerate() {
            self.ui.segments(next.offset(0., i as f32 * 38.), cells);
        }
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Keyboard => tr("Keyboard layout"),
        Island::Desktop => tr("Show desktop"),
        Island::Bin => tr("Recycle Bin"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
    }
}

fn rows(l: &mut List, p: Page) {
    use crate::request::{Fetch, AVAILABLE};
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.button(tr("Restore Windows taskbar"), if st.rescue { "Ctrl + Alt + F11" } else { tr("The shortcut is unavailable. Use the exit button.") }, tr("Exit Luma"), Act::Quit);
            l.note(tr("Move this window by its title. Drag an edge to resize it."));
            l.section(tr("Basics"));
            l.pick(tr("Language"), "", picks!(cfg.general.language, general.language; "Русский" => Lang::Ru, tr("Automatic") => Lang::Auto, "English" => Lang::En, "Polski" => Lang::Pl));
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides everything and lets go of the keyboard while a game is full screen"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
            if cfg.games.step_aside {
                l.toggle(tr("All fullscreen apps"), tr("Also pause for videos and unrecognised games"), cfg.games.any_fullscreen, |c| c.games.any_fullscreen ^= true);
            }
        }
        Page::Widgets => widget_panel(l, cfg),
        Page::Glass => glass_panel(l, st),
        Page::Look => {
            l.section(tr("Basic controls"));
            l.toggle(tr("Daily theme"), tr("Switch by local time"), cfg.look.schedule.enabled, |c| c.look.schedule.enabled ^= true);
            if cfg.look.schedule.enabled {
                schedule_card(l);
            } else {
                l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            }
            let material = if cfg.look.glass == Glass::Solid {
                tr("Solid")
            } else if cfg.look.liquid {
                "Liquid Glass"
            } else {
                tr("Frosted")
            };
            l.button(tr("Glass"), material, tr("Customise"), Act::Open(What::Settings(Page::Glass)));
            if !cfg.look.schedule.enabled {
                accent(l, None);
            }
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.section(tr("Appearance file"));
            l.button(tr("Export style"), tr("Colours, layout, glass and motion only"), tr("Save file"), Act::StyleFile(true));
            l.button(tr("Import style"), tr("Keeps pins, widgets and personal settings"), tr("Choose"), Act::StyleFile(false));
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations || cfg.look.force_motion {
                l.toggle(tr("Use Luma animations"), tr("Allow motion even when Windows animations are off"), cfg.look.force_motion, |c| c.look.force_motion ^= true);
            }
        }
        Page::Bar => {
            panel_style(l, cfg);
            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            if cfg.bar.all_screens {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            if !cfg.bar.unified {
                l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            }
            if cfg.games.step_aside {
                l.toggle(tr("Pause in full screen"), tr("Hide on all screens and pause background tasks"), cfg.games.any_fullscreen, |c| c.games.any_fullscreen ^= true);
            }
            l.section(tr("Islands"));
            l.toggle(tr("Keyboard layout"), tr("Click the language to switch layouts"), cfg.bar.order.contains(&Island::Keyboard), |c| c.bar.toggle_widget(Island::Keyboard));
            if cfg.bar.order.contains(&Island::Keyboard) {
                l.toggle(tr("Remember language by app"), tr("While the widget is visible. Cleared on exit."), cfg.bar.remember_layout, |c| c.bar.remember_layout ^= true);
            }
            l.toggle(tr("Show desktop"), tr("Click again to restore the windows"), cfg.bar.order.contains(&Island::Desktop), |c| c.bar.toggle_widget(Island::Desktop));
            l.toggle(tr("Recycle Bin"), tr("Open Recycle Bin in Explorer"), cfg.bar.order.contains(&Island::Bin), |c| c.bar.toggle_widget(Island::Bin));
            l.button(tr("Widgets"), tr("Widget order and visibility"), tr("Customise"), Act::Open(What::Settings(Page::Widgets)));
            l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            if cfg.bar.order.contains(&Island::Disk) {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
            l.section(tr("Apps"));
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            l.range(tr("App icon size"), (cfg.bar.icon_size - Bar::ICON_SIZE_MIN) / (Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN), format!("{} {}", cfg.bar.icon_size, tr("px")), Slide::IconSize);
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            if cfg.bar.magnify {
                l.range(tr("Dock zoom"), (cfg.bar.zoom - 0.1) / 0.42, format!("+{:.0}%", cfg.bar.zoom * 100.), Slide::Zoom);
            }
            l.toggle(tr("Launch animation"), "", cfg.bar.launch_motion, |c| c.bar.launch_motion ^= true);
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Start"));
            l.note(tr("Start opens Quick access. Use + in All apps to pin an app. Ctrl + Tab changes tabs."));
            l.note(tr("Drag pinned apps to change their order. Esc cancels the move."));
            l.toggle(tr("Recent files tab"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("All apps tab"), tr("Search still finds every app"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            l.toggle(
                tr("Offer login codes"),
                if cfg.home.notifications { tr("A code from a message is one click from the clipboard") } else { tr("Enable notifications in Home first") },
                cfg.alerts.codes,
                |c| c.alerts.codes ^= true,
            );
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section("T3 Code");
            l.pick(
                tr("Agents"),
                tr("The pill tells, a click opens the thread"),
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            l.toggle(tr("Show AI limits on the bar"), tr("When hidden, local limits refresh only on this page"), cfg.bar.order.contains(&Island::Ai), |c| c.bar.toggle_widget(Island::Ai));
            l.section(tr("Where the numbers come from"));
            let details = st.found.t3.map_or_else(
                || tr("Reads what it writes down on this PC").to_owned(),
                |n| plural(n as u64, "account with limits", "accounts with limits", ["konto z limitami", "konta z limitami", "kont z limitami"]),
            );
            l.toggle("T3 Code", &details, cfg.ai.t3, |c| c.ai.t3 ^= true);
            if st.claude_ready {
                l.button("Claude Code", tr("Connected: limits update while you use it"), tr("Disconnect"), Act::ClaudeSetup);
            } else {
                l.button("Claude Code", tr("Reads your limits from its status line, never your account"), tr("Connect"), Act::ClaudeSetup);
                l.note(tr("The previous status line is saved until you disconnect"));
            }
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits", ["konto z limitami", "konta z limitami", "kont z limitami"]),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            if AVAILABLE && cfg.ai.sources.iter().any(|s| s.starts_with("https://")) {
                l.button(tr("AI limits"), tr("Request configured HTTPS addresses"), tr("Download once"), Act::Fetch(Fetch::Limits));
            }
            l.field(tr("Something else"), if AVAILABLE { tr("A JSON file or an https:// address") } else { tr("Offline files") }, Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            if AVAILABLE {
                l.note(tr("Web requests are manual. The chosen provider sees the query and your IP address. No telemetry or automatic updates."));
            }
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    if AVAILABLE {
                        l.field(tr("Town"), "", Field::Town, tr("Search for a town"));
                        l.button("Open-Meteo", tr("Send town name to Open-Meteo"), tr("Find town"), Act::Fetch(Fetch::Town));
                    } else {
                        l.row(tr("Offline files"), "weather.json", 0.0);
                    }
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            if AVAILABLE && cfg.weather.town.is_some() {
                l.button(tr("Open-Meteo forecast"), tr("Send coordinates to Open-Meteo"), tr("Download once"), Act::Fetch(Fetch::Forecast));
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Read locally or download manually"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), if AVAILABLE { tr("Local .ics file or HTTPS address") } else { tr("Offline files") }, Field::Calendar, "C:\\…\\calendar.ics");
            if AVAILABLE && cfg.feeds.calendars.iter().any(|s| s.starts_with("https://")) {
                l.button(tr("Calendars"), tr("Request configured HTTPS addresses"), tr("Download once"), Act::Fetch(Fetch::Calendars));
            }
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
            if AVAILABLE && !cfg.feeds.github.is_empty() {
                l.button("GitHub", tr("Send public name to GitHub"), tr("Download once"), Act::Fetch(Fetch::Github));
            }
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("No tracking. Tasks, clipboard history and screen time stay on your PC."));
            l.toggle(tr("Remember what I copy"), tr("Skip items marked private by their source"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.toggle(tr("Save copied images and screenshots"), tr("With history enabled, save unencrypted PNG files for drag and drop"), cfg.feeds.clipboard_images, |c| {
                c.feeds.clipboard_images ^= true
            });
            l.note(tr("Text and lists use Windows data protection. Unmarked passwords may enter the history."));
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.button(tr("Clipboard history"), "", tr("Clear everything"), Act::WipeStash);
            l.section(tr("What goes online"));
            if AVAILABLE {
                l.note(tr("Web requests are manual. The chosen provider sees the query and your IP address. No telemetry or automatic updates."));
            }
            l.note(tr("No data leaves this device without your action. Web searches open in your browser."));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(smooth_core::APP);
            l.row(tr("Version"), env!("CARGO_PKG_VERSION"), 0.0);
            l.note(tr("Based on Smooth by fursonek. Updates are installed manually."));
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn schedule_card(l: &mut List) {
    use smooth_core::color::rgb;
    let st = l.ui.st;
    let s = &st.cfg.look.schedule;
    let minute = st.now.rem_euclid(86400) as f32 / 60.;
    let fmt = |t: u16| format!("{:02}:{:02}", t / 60, t % 60);
    let r = l.a.cut_top(119.).inset(0., 3.);
    if !l.dry {
        let ui = &mut l.ui;
        let c = ui.c;
        let temporary = st.temporary_theme();
        let dark = st.pal.dark;
        let mode = if dark { tr("Night mode") } else { tr("Day mode") };
        let until = format!("{} {}", tr("Until"), st.next_theme_time());
        let header = if temporary { tr("Temporary theme") } else { mode };
        let subtitle = if temporary { format!("{} · {}", mode, until) } else { until };
        let action = if temporary {
            tr("Resume schedule")
        } else if dark {
            tr("Try light")
        } else {
            tr("Try dark")
        };
        ui.p.fill(r, ROW_RADIUS, c.card);
        // Keep the subtle wash separate from the opaque timeline.
        ui.p.fill(r, ROW_RADIUS, c.accent.alpha(if dark { 0.085 } else { 0.055 }));
        let bar = r.inset(ROW_PAD + 2., 0.);
        let mut top = rect(bar.x, bar.y + 7., bar.w, 42.);
        let w = (ui.p.measure(action, 13., 600) + 25.).min(top.w * 0.47);
        let button = top.cut_right(w).center(w, 31.);
        top.cut_right(6.);
        if top.w > 166. {
            let dot = top.cut_left(33.).center(32., 32.);
            ui.p.circle(dot.cx(), dot.cy(), 16., c.accent.alpha(0.17));
            ui.p.icon(if dark { g::MOON } else { g::SUN }, dot, 16., c.accent);
            top.cut_left(10.);
        }
        ui.text(header, top.cut_top(23.), 14., 600, c.text);
        ui.text(&subtitle, top, 12., 400, c.dim);
        let a = ui.button(button, None, action, Kind::Normal, Act::FlipTimed);
        a.detail = format!("{header}, {subtitle}");
        a.tip = Some(tr("Quick settings switch the theme until the next boundary.").into());
        let y = r.y + 67.;
        let px = |min: f32| bar.x + bar.w * (min / 1440.);
        let night = st.accent_for(&s.night_accent).mix(rgb(0x151838), 0.50);
        let day = st.accent_for(&s.day_accent).mix(rgb(0xffffee), 0.42);
        let (a, b, base, centre) = if s.day < s.night { (s.day, s.night, night, day) } else { (s.night, s.day, day, night) };
        let x1 = px(a as f32);
        let x2 = px(b as f32);
        // All stops are strictly ordered even when a transition is at midnight.
        let width = (x2 - x1).min(16.) / 2.;
        let mut stops = Vec::with_capacity(6);
        for (x, col) in [(bar.x, if x1 == bar.x { centre } else { base }), (x1 - width, base), (x1 + width, centre), (x2 - width, centre), (x2 + width, base), (bar.right(), base)] {
            let u = ((x - bar.x) / bar.w).clamp(0., 1.);
            if stops.last().is_none_or(|(p, _)| *p < u) {
                stops.push((u, col));
            }
        }
        ui.p.fill_gradient(rect(bar.x, y - 6., bar.w, 12.), 6., &stops, true);
        for h in 0..=24 {
            let x = px(60. * h as f32);
            if h % 6 == 0 {
                let left = (x - 20.).clamp(bar.x, bar.right() - 40.);
                ui.center(&format!("{h:02}:00"), rect(left, y + 13., 40., 18.), 11., 400, c.dim);
            } else {
                ui.p.circle(x, y, 1., rgb(0xffffff).alpha(0.65));
            }
        }
        for min in [a, b] {
            ui.p.segment((px(min as f32), y - 9.), (px(min as f32), y + 9.), 1.4, c.text);
        }
        let now = px(minute);
        ui.p.circle(now, y, 8., rgb(0x161b30));
        ui.p.circle(now, y, 6., rgb(0xffffff));
        ui.p.circle(now, y, 3., c.accent);
    }
    for (day, label, t) in [(true, tr("Light from"), s.day), (false, tr("Dark from"), s.night)] {
        let w = (l.a.w * 0.59).clamp(196., 348.);
        if let Some(q) = l.row(label, "", w) {
            let mut slot = rect(q.right() - w, q.cy() - 16., w, 32.);
            let mut field = slot.cut_right(118.);
            l.ui.p.fill(field, 11., l.ui.c.well);
            let back = field.cut_left(31.);
            let next = field.cut_right(31.);
            slot.cut_right(18.);
            slot.cut_left(6.);
            l.ui.adjust(slot, t as f32 / 1425., label, Slide::TimeBoundary(day));
            if let Some(spot) = l.ui.out.spots.last_mut() {
                spot.detail = fmt(t);
            }
            l.ui.center(&fmt(t), field, 13., 600, l.ui.c.text);
            for (hit, glyph, later, title) in [(back, g::LEFT, false, tr("15 min earlier")), (next, g::RIGHT, true, tr("15 min later"))] {
                let tt = format!("{label} · {title}");
                let act = Act::Set(Rc::new(move |cfg| cfg.look.schedule.step(day, later)));
                let spot = l.ui.icon_button(hit, glyph, &tt, act);
                spot.tip = Some(title.into());
                spot.detail = fmt(t);
            }
        }
    }
    accent(l, Some(false));
    accent(l, Some(true));
    timed_tint(l);
    l.note(tr("Quick settings switch the theme until the next boundary."));
}

fn timed_tint(l: &mut List) {
    let look = &l.ui.st.cfg.look;
    if look.glass == Glass::Solid || !look.schedule.enabled {
        return;
    }
    let s = &look.schedule;
    l.toggle(tr("Separate glass tints"), "", s.split_tint, |cfg| cfg.look.schedule.split_tint ^= true);
    if s.split_tint {
        for (dark, label, tint) in [(false, tr("Day tint"), s.day_tint), (true, tr("Night tint"), s.night_tint)] {
            l.range(label, (f32::from(tint) - 30.) / 65., format!("{tint}%"), Slide::TimedTint(dark));
        }
    }
}

fn accent(l: &mut List, phase: Option<bool>) {
    let st = l.ui.st;
    let look = &st.cfg.look;
    let (label, cur, subtitle) = match phase {
        None => (tr("Accent"), look.accent.as_str(), tr("Automatic follows the wallpaper")),
        Some(dark) => (if dark { tr("Night accent") } else { tr("Day accent") }, look.schedule.accent(dark), ""),
    };
    // Give colour swatches their own line before a translated title
    // starts to break into single letters on a compact settings sheet.
    let q = if l.a.w < 474. {
        let w = l.a.w - ROW_PAD * 2.;
        let h = if subtitle.is_empty() { 0. } else { l.ui.p.shared().measure(subtitle, 12., 400, Some(w)).1.ceil().max(18.) };
        let card = l.a.cut_top(82. + h).inset(0., 3.);
        if l.dry {
            return;
        }
        l.ui.p.fill(card, ROW_RADIUS, l.ui.c.card);
        let mut area = card.inset(ROW_PAD, 9.);
        l.ui.text(label, area.cut_top(20.), 13.5, 400, l.ui.c.text);
        if h > 0. {
            l.ui.para(subtitle, area.cut_top(h), 12., l.ui.c.dim);
        }
        area
    } else {
        let Some(q) = l.row(label, subtitle, 321.) else {
            return;
        };
        q
    };
    let c = l.ui.c;
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let advance = if l.a.w < 474. { q.w / 10. } else { 31. };
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - advance / 2. - 13., q.cy() - 13.0, 26.0, 26.0);
        x -= advance;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let col = st.accent_for(hex);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        let spot = l.ui.spot(
            r,
            name,
            13.,
            Act::Set(Rc::new(move |c| match phase {
                None => c.look.accent = v.clone(),
                Some(true) => c.look.schedule.night_accent = v.clone(),
                Some(false) => c.look.schedule.day_accent = v.clone(),
            })),
        );
        spot.role = Role::Radio(*hex == cur);
        spot.detail = label.into();
    }
}

fn short_url(u: &str) -> String {
    let Some((host, _)) = smooth_core::sources::https_parts(u) else { return smooth_platform::util::file_stem(u) };
    format!("{host}/…")
}

fn widget_panel(l: &mut List, cfg: &Config) {
    let bar = &cfg.bar;
    let active = LayoutPreset::read(bar);
    l.section(tr("Panel layouts"));
    let row = l.a.cut_top(46.).inset(0., 3.);
    if !l.dry {
        let mut choices = vec![(tr("Minimal"), LayoutPreset::compact()), (tr("Standard"), LayoutPreset::read(&Bar::default())), (tr("Monitoring"), LayoutPreset::monitor())];
        if let Some(saved) = bar.saved_layout.clone() {
            choices.push((tr("My layout"), saved));
        }
        let options: Vec<_> = choices.into_iter().map(|(label, p)| (label.to_owned(), p == active, Act::Set(Rc::new(move |c| p.apply(&mut c.bar))))).collect();
        l.ui.segments(row, &options);
    }
    l.button(tr("My layout"), tr("Presets keep pins and permissions unchanged."), tr("Save layout"), Act::Set(Rc::new(|c| c.bar.saved_layout = Some(LayoutPreset::read(&c.bar)))));
    l.range(tr("Gap between islands"), (bar.gap - 2.) / 18., format!("{} {}", bar.gap, tr("px")), Slide::Gap);
    l.section(tr("Shown, from left to right"));
    for (n, &i) in bar.order.iter().enumerate() {
        let name = island_name(i);
        if let Some(mut q) = l.row(name, "", 155.) {
            let right = q.cut_right(84.);
            if i.fixed() {
                l.ui.right(tr("Required"), right, 11.5, 400, l.ui.c.dim);
            } else {
                l.ui.toggle(right, 0., 12., true, name, Act::Set(Rc::new(move |c| c.bar.toggle_widget(i))));
            }
            for (shift, gl, title, show) in [(1, g::RIGHT, tr("Move right"), n + 1 < bar.order.len()), (-1, g::LEFT, tr("Move left"), n > 0)] {
                let b = q.cut_right(34.).center(30., 30.);
                if show {
                    let label = format!("{name} · {title}");
                    l.ui.icon_button(b, gl, &label, Act::Set(Rc::new(move |c| c.bar.shift(i, shift)))).tip = Some(label.clone());
                }
            }
        }
    }
    if bar.order.len() < Island::ALL.len() {
        l.section(tr("Hidden widgets"));
    }
    for &i in Island::ALL.iter().filter(|i| !i.fixed() && !bar.order.contains(i)) {
        if i == Island::Tray && bar.tray_pins.is_empty() {
            l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
        } else {
            l.switch(island_name(i), "", false, Act::Set(Rc::new(move |c| c.bar.toggle_widget(i))));
        }
    }
    l.note(tr("Drag islands along the bar to arrange them."));
}
fn glass_panel(l: &mut List, st: &State) {
    let look = &st.cfg.look;
    let solid = look.glass == Glass::Solid;
    let material = |liquid: bool| -> Change {
        Rc::new(move |c| {
            if c.look.glass == Glass::Solid {
                c.look.glass = Glass::Live
            }
            c.look.liquid = liquid;
        })
    };
    l.pick(
        tr("Glass material"),
        "",
        &[("Liquid Glass", !solid && look.liquid, material(true)), (tr("Frosted"), !solid && !look.liquid, material(false)), (tr("Solid"), solid, Rc::new(|c| c.look.glass = Glass::Solid))],
    );
    if !solid && look.liquid {
        finishes(l);
        l.pick(tr("Optical quality"), "", picks!(look.quality,look.quality;tr("High")=>Quality::High,tr("Balanced")=>Quality::Balanced,tr("Eco")=>Quality::Economy));
    }
    strip_colors(l);
    if look.strip_color != "plain" {
        l.range(tr("Gradient strength"), look.strip_strength, format!("{:.0}%", 100. * look.strip_strength), Slide::StripStrength);
        l.button(tr("Two colours"), tr("Set the endpoints or reverse the gradient"), if st.edit_strip { tr("Collapse") } else { tr("Customise") }, Act::EditStrip);
        if st.edit_strip {
            l.field(tr("Start colour"), tr("Empty uses the accent"), Field::StripStart, "#A588FF");
            l.field(tr("End colour"), tr("Empty uses neighbouring hues"), Field::StripEnd, "#64CCFF");
            l.toggle(tr("Reverse direction"), "", look.reverse_strip, |c| c.look.reverse_strip ^= true);
        }
    }
    if !st.look.transparency {
        l.note(tr("Transparency effects are off in Windows."));
    }
    if !solid {
        l.pick(tr("Source"), "", picks!(look.glass,look.glass;tr("Live")=>Glass::Live,tr("Wallpaper")=>Glass::Wallpaper));
        if look.liquid {
            l.note(tr("Live bends the system backdrop. Wallpaper uses a local image."));
            l.range(tr("Glass intensity"), look.intensity, format!("{:.0}%", 100. * look.intensity), Slide::Intensity);
        }
        let percent = |v: f32| format!("{:.0}%", 100. * v);
        timed_tint(l);
        if !look.schedule.enabled || !look.schedule.split_tint {
            l.range(tr("Tint"), (look.tint - 0.3) / 0.65, percent(look.tint), Slide::Tint);
        }
        let low = if look.glass == Glass::Live { 6 } else { 1 };
        let frost = look.frost.max(low);
        l.range(tr("Frost"), (frost - low) as f32 / (15 - low) as f32, frost.to_string(), Slide::Frost);
        l.range(tr("Saturation"), (look.saturation - 0.5) / 1.5, percent(look.saturation), Slide::Saturation);
        if look.liquid {
            l.range(tr("Lens depth"), look.depth, percent(look.depth), Slide::Depth);
            l.range(tr("Light intensity"), look.highlights, percent(look.highlights), Slide::Highlights);
            l.toggle(tr("Edge colours"), "", look.chroma, |c| c.look.chroma ^= true);
            if look.quality != Quality::Economy {
                l.toggle(tr("Light follows pointer"), "", look.follow_light, |c| c.look.follow_light ^= true);
            } else {
                l.note(tr("Eco keeps the edge lighting and turns off refraction and pointer light."));
            }
        }
    }
    let row = l.a.cut_top(48.);
    if !l.dry {
        l.ui.button(
            row.center(198., 34.),
            Some(g::RESTART),
            tr("Reset glass"),
            Kind::Normal,
            Act::Set(Rc::new(|c| {
                let v = Look::default();
                let x = &mut c.look;
                x.glass = v.glass;
                x.liquid = v.liquid;
                x.intensity = v.intensity;
                x.tint = v.tint;
                x.saturation = v.saturation;
                x.depth = v.depth;
                x.highlights = v.highlights;
                x.chroma = v.chroma;
                x.follow_light = v.follow_light;
                x.frost = v.frost;
                x.quality = v.quality;
                x.strip_color.clear();
                x.strip_end.clear();
                x.strip_strength = v.strip_strength;
                x.reverse_strip = false;
            })),
        );
    }
}

fn panel_style(l: &mut List, cfg: &Config) {
    let b = &cfg.bar;
    let wide = l.a.w;
    let r = l.a.cut_top(98.).inset(0., 3.);
    if !l.dry {
        let options = [(tr("Unified"), Some(Frame::Classic)), (tr("Dock"), Some(Frame::Dock)), (tr("Tiles"), Some(Frame::Tiles)), (tr("Capsules"), None)];
        for (frame, (name, model)) in r.columns(4, 6.).into_iter().zip(options) {
            let ui = &mut l.ui;
            let c = ui.c;
            let on = model == b.unified.then_some(b.frame);
            ui.p.fill(frame, 15., if on { c.accent.alpha(if c.dark { 0.184 } else { 0.135 }) } else { c.card });
            if on {
                ui.p.stroke(frame, 15., 1.4, c.accent.alpha(0.82));
            }
            let demo = rect(frame.x, frame.y + 8., frame.w, 44.).center((frame.w - 14.).min(132.), 31.);
            if let Some(kind) = model {
                ui.p.fill(demo, kind.radius(demo.h), c.text.alpha(0.13));
                ui.p.stroke(demo, kind.radius(demo.h), 0.7, c.text.alpha(0.14));
            }
            let mut line = demo.inset(3., 3.);
            let gap = if model.is_some() { 2. } else { 4. };
            let left = line.cut_left((line.w - gap * 2.) * 0.25);
            line.cut_left(gap);
            let mid = line.cut_left((line.w - gap) * 0.43);
            line.cut_left(gap);
            let tiles = model == Some(Frame::Tiles);
            if model != Some(Frame::Dock) {
                for area in [left, mid, line] {
                    ui.p.fill(area, if tiles { 5. } else { 12. }, c.text.alpha(if model.is_none() { 0.18 } else { 0.115 }));
                }
            }
            ui.p.ring(left.cx(), left.cy(), 4.3, 1.6, 0.70, c.accent, c.track);
            ui.p.fill(mid.center((mid.w - 7.).min(19.), 3.8), 2., c.dim);
            let n = if line.w > 44. { 3 } else { 2 };
            for icon in line.center((line.w - 6.).min(33.), 8.).columns(n, 2.7) {
                ui.p.fill(icon.center(8., 8.), 2.5, c.text.alpha(0.73));
            }
            ui.center(name, rect(frame.x + 2., frame.bottom() - 37., frame.w - 4., 26.), if wide > 450. { 13. } else { 11.5 }, 600, if on { c.text } else { c.dim });
            let s = ui.spot(
                frame,
                name,
                15.,
                Act::Set(Rc::new(move |c| {
                    c.bar.unified = model.is_some();
                    if let Some(mode) = model {
                        c.bar.frame = mode;
                    }
                })),
            );
            s.role = Role::Radio(on);
            s.detail = tr("Show the bar").into();
        }
    }
    let current = Proportions::read(cfg);
    let r = l.a.cut_top(48.).inset(0., 5.);
    if !l.dry {
        let options = [(tr("Compact"), Proportions::COMPACT), (tr("Balanced"), Proportions::BALANCED), (tr("Spacious"), Proportions::SPACIOUS)]
            .map(|(name, t)| (name.into(), current == t, Act::Set(Rc::new(move |c| t.apply(c)))));
        l.ui.segments(r, &options);
    }
    l.pick(tr("Visibility"), "", picks!(cfg.bar.hide,bar.hide;tr("Keep visible")=>Hide::Never,tr("Auto-hide")=>Hide::Always,tr("Dodge windows")=>Hide::Covered));
    match b.hide {
        Hide::Never => {
            l.pick(
                tr("Windows"),
                "",
                &[
                    (
                        tr("System space"),
                        b.fits_windows(),
                        Rc::new(|c| {
                            c.bar.lock_margin(None);
                            c.bar.fit_windows = true;
                        }),
                    ),
                    (
                        tr("Overlay"),
                        !b.fits_windows() && !b.reserve_space,
                        Rc::new(|c| {
                            c.bar.lock_margin(None);
                            c.bar.fit_windows = false;
                        }),
                    ),
                    (
                        tr("Fixed space"),
                        b.reserve_space,
                        Rc::new(|c| {
                            let h = crate::layout::resting_strip(&c.bar).ceil() as u16;
                            c.bar.lock_margin(Some(h));
                        }),
                    ),
                ],
            );
            if b.reserve_space {
                l.note(tr("Windows reserves the chosen height once. This can move desktop icons."));
            } else if b.fits_windows() {
                l.note(tr("Uses the space below windows. If there is no room, move to the edge to reveal the bar."));
            } else {
                l.note(tr("The bar can cover page controls. Right-click to hide it briefly."));
            }
        }
        Hide::Always => l.note(tr("Point at the screen edge to reveal the bar.")),
        Hide::Covered => l.note(tr("Hide when a window overlaps the bar. Point at the edge to reveal it.")),
    }
    let value = |x: f32| format!("{x} {}", tr("px"));
    l.range(tr("Panel height"), (b.height - 48.) / 28., value(if b.unified { b.height } else { b.pill_height() }), Slide::Height);
    if b.unified {
        let max = ((b.height - 38.) / 2.).min(10.);
        l.range(tr("Inner padding"), (b.inset() - 3.) / (max - 3.), value(b.inset()), Slide::Padding);
    }
    l.range(tr("Section spacing"), (b.gap - 2.) / 18., value(b.gap), Slide::Gap);
    if cfg.look.liquid && cfg.look.glass != Glass::Solid {
        l.range(tr("Glass intensity"), cfg.look.intensity, format!("{:.0}%", 100. * cfg.look.intensity), Slide::Intensity);
    }
    l.button(tr("Glass and colour"), "", tr("Customise"), Act::Open(What::Settings(Page::Glass)));
}

/// The miniature uses the exact stops used by the compositor.
fn strip_colors(l: &mut List) {
    use smooth_core::color::Color;
    let st = l.ui.st;
    let cur = &st.cfg.look.strip_color;
    let editing = st.edit_strip;
    let choices = [("", tr("Accent")), ("#689eff", tr("Blue")), ("#ac80ff", tr("Violet")), ("#fa72ad", tr("Pink")), ("#ffa04f", tr("Amber")), ("#47d6be", tr("Mint")), ("plain", tr("No gradient"))];
    let Some(q) = l.row(tr("Gradient under windows"), tr("Only in the free space by the panel"), 220.) else { return };
    let c = l.ui.c;
    let sample = rect(q.right() - 215., q.cy() + 10., 209., 8.);
    l.ui.p.fill_gradient(sample, 4., &crate::layout::Lane::gradient(&st.pal, &st.cfg.look), true);
    for (i, (hex, name)) in choices.into_iter().enumerate() {
        let r = rect(sample.x - 2. + i as f32 * 31., q.cy() - 21., 27., 27.);
        let (x, y) = (r.cx(), r.cy());
        let on = hex == cur;
        let fill = Color::parse(hex).unwrap_or(if hex == "plain" { c.track } else { c.accent });
        l.ui.p.circle(x, y, 9.5, fill);
        if hex == "plain" {
            l.ui.p.segment((x - 5., y + 5.), (x + 5., y - 5.), 1.8, c.dim);
        } else if hex.is_empty() {
            l.ui.center("A", r, 11., 600, c.on_accent);
        }
        if on {
            l.ui.p.ring(x, y, 12., 1.7, 1., c.text, c.text);
        }
        l.ui.spot(
            r,
            name,
            13.,
            Act::Set(Rc::new(move |c| {
                c.look.strip_color = hex.to_owned();
                if !editing || hex == "plain" {
                    c.look.strip_end.clear();
                }
            })),
        )
        .role = Role::Radio(on);
    }
}

fn finishes(l: &mut List) {
    use smooth_core::color::rgb;
    let r = l.a.cut_top(92.).inset(0., 3.);
    if l.dry {
        return;
    }
    let ui = &mut l.ui;
    let c = ui.c;
    for (q, (label, value, a, b)) in r.columns(4, 6.).into_iter().zip([
        (tr("Crystal"), Recipe::Crystal, 0x528ae5, 0x58cbc5),
        (tr("Pearl"), Recipe::Pearl, 0xb08ed9, 0x83a8e8),
        (tr("Smoke"), Recipe::Smoke, 0x334052, 0x808196),
        (tr("Prism"), Recipe::Prism, 0x4a53d2, 0xf276ba),
    ]) {
        let on = value.matches(&ui.st.cfg.look);
        ui.p.fill(q, 14., if on { c.accent.alpha(0.18) } else { c.card });
        if on {
            ui.p.stroke(q, 14., 1.35, c.accent);
        }
        let sample = rect(q.x + 6., q.y + 6., q.w - 12., 43.);
        let mid = rgb(a).mix(rgb(b), 0.50);
        ui.p.fill_gradient(sample, 10., &[(0., rgb(a)), (0.5, mid), (1., rgb(b))], true);
        let bead = sample.center((sample.w - 14.).min(78.), 27.);
        let tone = match value {
            Recipe::Crystal => 0x85e2ef,
            Recipe::Pearl => 0xe3e1fa,
            Recipe::Smoke => 0x252535,
            Recipe::Prism => 0x9b69f1,
        };
        let paint = rgb(tone);
        ui.p.fill_gradient(bead, 13.5, &[(0., paint.mix(rgb(0xffffff), 0.55)), (0.20, paint), (0.73, paint.mix(rgb(a), 0.51)), (1., paint.mix(rgb(b), 0.42))], false);
        ui.p.stroke(bead, 13.5, 0.9, rgb(0xffffff).alpha(0.58));
        ui.p.segment((bead.x + 14., bead.y + 1.), (bead.cx(), bead.y + 1.), 1.2, rgb(0xffffff).alpha(0.68));
        ui.center(label, rect(q.x, q.bottom() - 32., q.w, 26.), if q.w > 110. { 13. } else { 11. }, 600, if on { c.text } else { c.dim });
        ui.spot(q, label, 14., Act::Set(Rc::new(move |c| value.apply(&mut c.look)))).role = Role::Radio(on);
    }
}
