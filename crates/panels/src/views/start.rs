//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const COLS: usize = 6;
const TILE: f32 = 92.0;
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;

/// What is pinned in Start: the user's choice, or else the taskbar's pins.
pub fn pinned(st: &State) -> Vec<String> {
    match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None => st.pins().to_vec(),
    }
}
/// The tab is deliberately session state. Opening Start always returns to Quick.
pub fn tabs(st: &State) -> Vec<StartTab> {
    let mut list = vec![StartTab::Quick];
    if st.cfg.search.all_apps {
        list.push(StartTab::Catalog);
    }
    if st.cfg.search.recent {
        list.push(StartTab::Recent);
    }
    list
}
pub fn next_tab(st: &State, back: bool) -> StartTab {
    let list = tabs(st);
    let at = list.iter().position(|tab| *tab == st.start_tab).unwrap_or_default();
    list[(at + if back { list.len() - 1 } else { 1 }) % list.len()]
}
fn title(tab: StartTab) -> &'static str {
    match tab {
        StartTab::Quick => tr("Quick access"),
        StartTab::Catalog => tr("All apps"),
        StartTab::Recent => tr("Recent"),
    }
}
const SELECTOR: f32 = 38.;
fn columns(width: f32) -> usize {
    ((width / 92.) as usize).clamp(1, COLS)
}
fn content_height(st: &State, width: f32) -> f32 {
    let cols = columns(width);
    match st.start_tab {
        StartTab::Quick => st.cfg.bar.start_pins.as_deref().unwrap_or_else(|| st.pins()).len().div_ceil(cols).max(1) as f32 * TILE,
        StartTab::Catalog => st.apps.len().div_ceil(cols).max(1) as f32 * TILE,
        StartTab::Recent => ((st.recent.len().min(6).div_ceil(2) as f32) * 50.).max(TILE),
    }
}
fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    let width = 640.0f32.min(ctx.w - 24.);
    let list = content_height(st, width - 2. * PAD).min(3.35 * TILE);
    let chrome = 2. * PAD + 48. + 12. + SELECTOR + 8. + 10. + 40.;
    (width, (chrome + list).min(ctx.h - 24.))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let top = a.cut_top(48.0);
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    a.cut_top(12.0);
    if searching(st) {
        return results(ui, a);
    }
    let mut foot = a.cut_bottom(40.0);
    a.cut_bottom(10.0);
    let opts = tabs(st).into_iter().map(|tab| (title(tab).into(), tab == st.start_tab, Act::StartTab(tab))).collect::<Vec<_>>();
    let row = a.cut_top(SELECTOR);
    if opts.len() > 1 {
        ui.segments(row, &opts);
    } else {
        ui.text(title(StartTab::Quick), row.inset(6., 0.), 14., 600, c.text);
    }
    a.cut_top(8.);
    ui.out.body = Some((a, content_height(st, a.w)));

    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    ui.p.fill(pic, 15.0, c.accent);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
    ui.center(&initial, pic, 13.5, 600, c.on_accent);
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in [
        // Behind a menu, so that no single click turns the computer off.
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
    ] {
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
}
fn tile(ui: &mut Ui, r: Rect, id: &str) {
    let name = ui.st.app_name(id);
    let q = r.inset(4.0, 3.0);
    let quick = ui.st.start_tab == StartTab::Quick;
    if quick && ui.st.pin_drag.as_ref().is_some_and(|p| p.id == id) {
        ui.p.fill(q, 16., ui.c.accent.alpha(0.23));
        ui.p.stroke(q, 16., 1.4, ui.c.accent.alpha(0.88));
    }
    let spot = ui.spot(q, &name, 16.0, Act::Launch(id.into()));
    spot.alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    if quick {
        spot.drag = Some(id.into());
    }
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0));
    ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}

/// Catalog tiles have a small, independent target in the top right. Later
/// spots win hit testing. Clicking the pin never launches the app.
fn pin(ui: &mut Ui, r: Rect, id: &str, on: bool) {
    let b = rect(r.right() - 27., r.y + 2., 26., 26.);
    let (x, y) = b.center_point();
    let c = ui.c;
    let hint = if on { tr("Unpin from Start") } else { tr("Pin to Start") };
    let label = format!("{} · {}", hint, ui.st.app_name(id));
    let s = ui.spot(b, &label, 12., Act::StartPin(id.to_owned(), !on));
    s.tip = Some(hint.into());
    ui.p.circle(x, y, 9., if on { c.accent } else { c.card });
    if on {
        ui.p.segment((x - 4., y), (x - 1., y + 3.), 1.6, c.on_accent);
        ui.p.segment((x - 1., y + 3.), (x + 4.5, y - 3.), 1.6, c.on_accent);
    } else {
        ui.p.segment((x - 4., y), (x + 4., y), 1.35, c.dim);
        ui.p.segment((x, y - 4.), (x, y + 4.), 1.35, c.dim);
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let cols = columns(a.w);
    match st.start_tab {
        StartTab::Quick => {
            let pins = st.pin_drag.as_ref().map(|d| d.order.clone()).unwrap_or_else(|| pinned(st));
            if pins.is_empty() {
                ui.center(tr("Pin your favourite apps here"), a.cut_top(38.), 14., 600, c.text);
                if st.cfg.search.all_apps {
                    ui.button(a.cut_top(38.).center(216., 34.), None, tr("Choose apps"), Kind::Primary, Act::StartTab(StartTab::Catalog));
                } else {
                    ui.center(tr("Right-click a search result to pin it"), a.cut_top(34.), 12., 400, c.dim);
                }
            }
            for row in pins.chunks(cols) {
                for (id, r) in row.iter().zip(a.cut_top(TILE).columns(cols, 0.)) {
                    tile(ui, r, id);
                }
            }
        }
        StartTab::Catalog => {
            if st.apps.is_empty() {
                ui.center(tr("No apps to show"), a.cut_top(TILE), 13., 400, c.dim);
            }
            let pins = st.cfg.bar.start_pins.as_deref().unwrap_or_else(|| st.pins());
            for row in st.apps.chunks(cols) {
                let row_area = a.cut_top(TILE);
                for (app, r) in row.iter().zip(row_area.columns(cols, 0.)) {
                    tile(ui, r, &app.id);
                    pin(ui, r, &app.id, pins.contains(&app.id));
                }
            }
        }
        StartTab::Recent => {
            if st.recent.is_empty() {
                ui.center(tr("No recent files"), a.cut_top(TILE), 13., 400, c.dim);
            }
            for row in st.recent[..st.recent.len().min(6)].chunks(2) {
                for ((name, path), mut r) in row.iter().zip(a.cut_top(50.).columns(2, 6.)) {
                    r = r.inset(2., 2.);
                    ui.spot(r, name, 12., Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
                    r.cut_left(8.);
                    ui.picture(&IconRef::File(path.clone()), r.cut_left(28.).center(26., 26.));
                    r.cut_left(10.);
                    ui.text(name, r, 12.5, 400, c.text);
                }
            }
        }
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    for (i, h) in st.results.iter().take(ROWS).enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}

#[test]
fn quick_access_is_separate_from_tab_visibility_and_taskbar_pins() {
    use smooth_platform::util::SystemLook;
    let mut st = State::new(Default::default(), SystemLook { dark: true, transparency: true, animations: false, h24: true, polish: false, accent: None });
    st.taskbar_pins = vec!["A".into(), "B".into()];
    assert_eq!(st.start_tab, StartTab::Quick);
    assert_eq!(pinned(&st), ["A", "B"]);
    st.cfg.bar.start_pins = Some(vec![]);
    assert!(pinned(&st).is_empty());
    assert_eq!(st.pins(), ["A", "B"]);
    st.cfg.search.all_apps = true;
    st.cfg.search.recent = true;
    assert_eq!(next_tab(&st, false), StartTab::Catalog);
    assert_eq!(next_tab(&st, true), StartTab::Recent);
    st.cfg.search.recent = false;
    assert_eq!(next_tab(&st, true), StartTab::Catalog);
    st.cfg.search.all_apps = false;
    assert_eq!(next_tab(&st, true), StartTab::Quick);
}
