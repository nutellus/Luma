//! Draws any view into a file, without touching the screen: `smooth --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
mod scene;
use crate::state::*;
use crate::ui::*;
use crate::{layout, views};
use smooth_compose::{Bitmap, Gfx, Painter, Rasterizer};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::{Agents, Config, Island};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Sky, Town, Weather};
use smooth_core::ics::Event;
use smooth_core::removal::{Entry, Remove};
use smooth_core::stash::{Picture, Sort, StashKind};
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::{Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// `what out.png [light] [pl] [scale=1.5] [wall=picture.jpg] [accent=#rrggbb]`; with an accent the
/// picture is used as it is, so that several views can be put back into one scene.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let has = |f: &str| args.iter().any(|a| a == f);
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        smooth_core::i18n::set_language(if has("pl") {
            smooth_core::config::Lang::Pl
        } else if has("en") {
            smooth_core::config::Lang::En
        } else {
            smooth_core::config::Lang::Ru
        });
        let gfx = Rasterizer::new()?;
        let scale = val("scale").and_then(|s| s.parse::<f32>().ok()).filter(|n| (0.25..=4.0).contains(n)).unwrap_or(1.0);
        let mut st = demo(!has("light"), val("wall"), val("accent").and_then(Color::parse));
        let name = args.first().map_or("bar", |s| s.as_str());
        use smooth_core::config::{Edge, Hide, LayoutPreset, Proportions};
        if matches!(name, "bar" | "highlight" | "desktop" | "browser" | "chat" | "motion") {
            st.code = None;
            st.tasks.truncate(6);
        }
        if has("idle") {
            st.track = None;
        }
        if has("capsules") {
            st.cfg.bar.unified = false;
        }
        if has("minimal") {
            LayoutPreset::compact().apply(&mut st.cfg.bar);
        }
        if has("monitor") {
            LayoutPreset::monitor().apply(&mut st.cfg.bar);
        }
        if has("dense") {
            Proportions::COMPACT.apply(&mut st.cfg);
        }
        if has("spacious") {
            Proportions::SPACIOUS.apply(&mut st.cfg);
        }
        if has("overlay") {
            st.cfg.bar.fit_windows = false;
        }
        if has("fixed") {
            st.cfg.bar.lock_margin(Some(layout::resting_strip(&st.cfg.bar).ceil() as u16));
        }
        if has("auto") {
            st.cfg.bar.hide = Hide::Always;
        }
        if has("smart") {
            st.cfg.bar.hide = Hide::Covered;
        }
        if has("top") {
            st.cfg.bar.edge = Edge::Top;
        }
        use smooth_core::config::{Frame, Quality, Recipe};
        if has("dock") {
            st.cfg.bar.frame = Frame::Dock;
        }
        if has("tiles") {
            st.cfg.bar.frame = Frame::Tiles;
        }
        if has("eco") {
            st.cfg.look.quality = Quality::Economy;
        }
        if has("balanced") {
            st.cfg.look.quality = Quality::Balanced;
        }
        for (flag, recipe) in [("prism", Recipe::Prism), ("crystal", Recipe::Crystal), ("pearl", Recipe::Pearl), ("smoke", Recipe::Smoke)] {
            if has(flag) {
                recipe.apply(&mut st.cfg.look);
            }
        }
        st.pal = Palette::new(st.pal.dark, st.accent, st.cfg.look.tint);
        if let Some(t) = val("local").and_then(|v| v.parse::<u16>().ok()).filter(|v| *v < 1440) {
            st.cfg.look.schedule.enabled = true;
            let plan = &mut st.cfg.look.schedule;
            if has("reverse-day") {
                std::mem::swap(&mut plan.day, &mut plan.night);
            }
            st.now = st.now.div_euclid(86400) * 86400 + i64::from(t) * 60;
            if has("flip") {
                st.flipped_period = Some(plan.period(st.now).0);
            }
            let dark = plan.dark(st.now, st.flipped_period);
            st.pal = Palette::new(dark, Color::parse(plan.accent(dark)).unwrap_or(st.accent), st.cfg.look.tint);
        }
        if has("duo") {
            st.cfg.look.strip_end = "#17d8eb".into();
        }
        if has("reverse") {
            st.cfg.look.reverse_strip = true;
        }
        if has("tools") {
            for id in [Island::Keyboard, Island::Desktop] {
                if !st.cfg.bar.order.contains(&id) {
                    st.cfg.bar.order.push(id);
                }
            }
        }
        if has("bin") && !st.cfg.bar.order.contains(&Island::Bin) {
            st.cfg.bar.order.push(Island::Bin);
        }
        if has("remember") {
            st.cfg.bar.remember_layout = true;
        }
        st.demo_pointer = val("hover").and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite());
        if let Some(q) = val("zoom").and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite()) {
            st.cfg.bar.zoom = q.clamp(0.1, 0.52)
        }
        if has("drag") {
            let pins = views::start::pinned(&st);
            if pins.len() > 3 {
                let mut d = PinDrag::new(pins[0].clone(), pins.clone());
                d.over(&pins[3]);
                st.pin_drag = Some(d);
            }
        }
        if has("en-layout") {
            st.keyboard.code = "EN".into();
            st.keyboard.name = "English".into();
        }
        st.cfg.look.strip_color = match val("strip").unwrap_or_default() {
            "violet" => "#ac80ff",
            "mint" => "#47d6be",
            "pink" => "#fa72ad",
            "blue" => "#689eff",
            "amber" => "#ffa04f",
            other => other,
        }
        .into();
        if has("duo") {
            st.edit_strip = true;
            st.drafts.insert(Field::StripStart, TextBox::new(&st.cfg.look.strip_color));
            st.drafts.insert(Field::StripEnd, TextBox::new(&st.cfg.look.strip_end));
        }
        if has("flat") {
            st.cfg.look.liquid = false;
        }
        if has("compact") {
            st.cfg.general.settings.width = 680.;
            st.cfg.general.settings.height = 440.;
        }
        if has("saved") {
            st.cfg.bar.saved_layout = Some(smooth_core::config::LayoutPreset::compact());
        }
        if has("wallpaper") {
            st.cfg.look.glass = smooth_core::config::Glass::Wallpaper;
        }
        if name == "layers" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            let names: Vec<_> = args[2.min(args.len())..].iter().filter(|a| *a != "light" && *a != "pl" && !a.contains('=')).collect();
            // Sharp enough to be seen from up close.
            crate::icons::SIZE.store(256, std::sync::atomic::Ordering::Relaxed);
            let picture = |f: &str| val(f).and_then(|p| os::image::load(p, 512).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            let mut icons = std::collections::HashMap::from([("Notes".to_string(), picture("icon"))]);
            icons.insert(format!("{}{}", crate::icons::FACE, val("face").unwrap_or("")), picture("face"));
            let staged = || {
                let mut st = demo(!has("light"), None, val("accent").and_then(Color::parse));
                st.notes[0].face = val("face").map(|f| smooth_core::toast::Face { path: f.into(), round: true });
                if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
                    let tint = smooth_core::color::accent(&p.rgba());
                    st.cover = Some((Arc::new(p.clone()), Bitmap::new(p.w, p.h, p.bgra), tint));
                }
                st
            };
            return layers(&gfx, staged, icons, &dir, &names, scale);
        }
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            std::process::exit(2);
        };
        scene::samples(&gfx, &st)?;
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            let (w, h, px) = paint(&gfx, &st, &list, scale, name, val("ms").and_then(|v| v.parse().ok()).unwrap_or(300))?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = crate::icons::load(&k).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        Ok(())
    }
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    Some(vec![match name {
        "bar" | "highlight" | "browser" | "chat" | "motion" => return Some(vec![]),
        "desktop" => What::Settings(Page::Bar),
        "bar-menu" => What::Menu(Menu::Bar),
        "home" => What::Home,
        "month" => {
            st.month = true;
            st.tab = Tab::Todo;
            What::Home
        }
        "notes" => {
            st.cfg.home.notifications = true;
            st.tab = Tab::Notes;
            What::Home
        }
        "start" | "start-all" | "start-recent" | "start-empty" => {
            st.field = Some(Field::Search);
            st.start_tab = match name {
                "start-all" => StartTab::Catalog,
                "start-recent" => StartTab::Recent,
                _ => StartTab::Quick,
            };
            if name == "start-empty" {
                st.cfg.bar.start_pins = Some(vec![]);
            }
            What::Start
        }
        "search" => {
            st.drafts.insert(Field::Search, TextBox::new("no"));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, "no");
            What::Start
        }
        "code" => What::Code,
        "clips" | "clips-pictures" | "clips-search" | "clips-empty" | "shot" | "pill-shot" => {
            st.cfg.feeds.clipboard = true;
            st.cfg.feeds.clipboard_images = true;
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
            st.selected = st.newest();
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    (st.track, st.code) = (None, None);
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "about" => What::Settings(Page::About),
        "newer" => What::Home,
        "switcher" => What::Switcher,
        "windows" => What::Windows("Notes".into()),
        "media-preview" | "media-paused" => {
            let id = "MSEdge";
            st.players.push(os::media::Player { key: 1, app: id.into(), playing: name == "media-preview", can_play_pause: true, can_prev: true, can_next: true });
            st.owner.insert(401, id.into());
            st.wins.push(os::wins::Win { hwnd: 401, title: "Northern Lights – The Quiet Hours".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: true, monitor: 1 });
            What::Windows(id.into())
        }
        "carried" => What::Carried(61),
        "quick" => What::Quick(Quick::Main),
        "tray-quick" | "tray-pins" | "tray-bar" => {
            for (id, label) in [
                ("Microsoft.Windows.Explorer", "Explorer"),
                (r"C:\Windows\System32\notepad.exe", "Notepad"),
                (r"C:\Windows\System32\Taskmgr.exe", "Task Manager"),
                ("MSEdge", "Microsoft Edge"),
                (r"C:\Windows\System32\SnippingTool.exe", "Snipping Tool"),
                (r"C:\Windows\System32\mstsc.exe", "Remote Desktop"),
            ] {
                let Some(p) = crate::icons::load(id) else { continue };
                let i = st.tray.len();
                st.icons.borrow_mut().insert(format!("tray:{i}"), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
                let mut icon = os::tray::Icon::default();
                icon.tip = label.into();
                icon.pin_key = id.into();
                icon.image = Some(Arc::new(p));
                st.tray.push(icon);
                if matches!(i, 0 | 2 | 3) {
                    st.cfg.bar.toggle_tray_pin(id);
                }
            }
            match name {
                "tray-bar" => {
                    st.cfg.bar.order.retain(|i| !matches!(i, Island::Wallpaper | Island::Github | Island::Ai));
                    st.tasks.retain(|t| matches!(t.id.as_str(), "Microsoft.Windows.Explorer" | "MSEdge" | "Notes"));
                    st.code = None;
                    return Some(vec![]);
                }
                "tray-quick" => What::Quick(Quick::Main),
                _ => What::Quick(Quick::Tray),
            }
        }
        "wifi" => What::Quick(Quick::Wifi),
        "bluetooth" => What::Quick(Quick::Bluetooth),
        "mixer" | "mixer-empty" => {
            st.mixer = true;
            if name == "mixer-empty" {
                st.sound.sessions.clear();
            }
            What::Quick(Quick::Main)
        }
        "sound" => What::Quick(Quick::Sound),
        "power" => What::Quick(Quick::Power),
        "weather" => What::Weather,
        "menu" => What::Menu(Menu::App("Notes".into())),
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "tip" => What::Tip("Visual Studio Code".into()),
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        _ => match name.split_once('-') {
            Some(("settings", p)) => What::Settings(page(p)?),
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("pill", mode)) => {
                if mode != "music" {
                    st.track = None;
                }
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "toast" => st.toast = st.notes.first().map(|n| Toast { note: n.clone(), until: soon, to: To::Sender }),
                    "agent" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Question)]),
                    "agents" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Working), agent("Release notes", Phase::Working)]),
                    "code" => {}
                    "volume" => st.volume_until = Some(soon),
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                st.cfg.alerts.agents = Agents::All;
                if mode != "code" {
                    st.code = None;
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }])
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text(
            sample(
                "The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.",
                "Касса открывается в восемь. Возьмите синюю папку и оба комплекта ключей.\n\nКатер отходит от второго причала.",
            )
            .into(),
        ),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

/// The parts of views, each in a file of its own and without the glass, for putting them together elsewhere.
/// `layers.json` says where everything goes. A view can have a value: `pill-volume:0.4`, `search:timer 10`.
fn layers(gfx: &Rasterizer, demo: impl Fn() -> State, mut icons: std::collections::HashMap<String, Option<Rc<Bitmap>>>, dir: &std::path::Path, names: &[&String], scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let sh = &gfx.shared;
    let four = |r: Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut all = serde_json::Map::new();
    for (n, full) in names.iter().enumerate() {
        let (name, value) = full.split_once(':').unwrap_or((full, ""));
        let mut st = demo();
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            continue;
        };
        let number = value.parse::<f32>().ok().filter(|n| n.is_finite() && (0.0..=86400.).contains(n));
        match (name, number) {
            ("pill-volume", Some(v)) => st.sound.volume = v,
            ("pill-timer", Some(v)) => st.timer = Some(Timer { total: 600, ends: Instant::now(), paused: None, focus: false }).map(|t| Timer { ends: t.ends + Duration::from_secs_f32(v), ..t }),
            ("switcher", Some(v)) => {
                st.selected = v as usize;
                st.switch.truncate(6);
            }
            ("search", _) if !value.is_empty() => {
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.results = crate::search::results(&st, value);
                st.selected = 0;
            }
            _ => {}
        }
        let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let whole = list.is_empty();
        let parts: Vec<(What, Rect)> = if whole {
            layout::islands(&st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r)).collect()
        } else {
            let s = views::size(&st, sh, ctx, &list[0]);
            vec![(list[0].clone(), rect(0.0, 0.0, s.0, s.1))]
        };
        for (what, r) in parts {
            let key = match &what {
                What::Island(i) if whole => format!("{full}/{}", format!("{i:?}").to_lowercase()),
                _ => full.to_string(),
            };
            let file = |k: &str| format!("{n}{}{k}.png", if whole { key.rsplit('/').next().unwrap_or("") } else { "" });
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                st.icons.borrow_mut().extend(icons.clone());
                let (w, h) = ((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale, |p| {
                    p.inner(rect(0.0, 0.0, r.w, r.h), |p| {
                        let mut ui = Ui::new(p, &st, ctx);
                        views::draw(&mut ui, &what);
                        out = ui.out;
                    });
                    if let Some((a, h)) = out.body {
                        p.clip(a);
                        p.inner(rect(a.x, a.y, a.w, h), |p| views::body(&mut Ui::new(p, &st, ctx), &what));
                        p.unclip();
                    }
                })?;
                os::image::save_png(&dir.join(file("")), &Pixels { w, h, bgra })?;
                for k in st.wanted.borrow_mut().drain() {
                    icons.entry(k.clone()).or_insert_with(|| crate::icons::load(&k).map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                }
            }
            let mut sprites = vec![];
            for (i, s) in out.sprites.iter().enumerate() {
                let (w, h) = ((s.r.w * scale * 1.5).ceil() as u32, (s.r.h * scale * 1.5).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale * 1.5, |p| draw_sprite(p, &st.pal, &s.draw, p.area()))?;
                let name = file(&format!("-{i}"));
                os::image::save_png(&dir.join(&name), &Pixels { w, h, bgra })?;
                sprites.push(serde_json::json!({ "key": s.key, "at": four(s.r), "file": name }));
            }
            let view = serde_json::json!({
                "file": file(""), "at": four(r), "radius": views::radius(&what, r.h), "sprites": sprites,
                "ring": out.ring.map(|(r, q)| serde_json::json!([r.x, r.y, r.w, r.h, q])),
                "wave": out.wave.map(|(r, c)| serde_json::json!({ "at": four(r), "colour": hex(c) })),
                "caret": out.caret.map(four),
                "windows": out.thumbs.iter().map(|(h, r)| serde_json::json!({ "id": h, "at": four(*r) })).collect::<Vec<_>>(),
                "spots": out.spots.iter().map(|s| serde_json::json!({ "name": s.label, "at": four(s.r) })).collect::<Vec<_>>(),
            });
            all.insert(key, view);
        }
        let p = &st.pal;
        all.insert("palette".into(), serde_json::json!({ "accent": hex(p.accent), "text": hex(p.text), "dim": hex(p.dim), "rim": hex(p.rim), "top": hex(p.tint.0), "bottom": hex(p.tint.1) }));
    }
    let _ = std::fs::write(dir.join("layers.json"), serde_json::Value::Object(all).to_string());
    Ok(())
}

fn agent(title: &str, phase: Phase) -> Agent {
    Agent { id: title.into(), title: title.into(), project: "Notes".into(), run: String::new(), phase }
}

fn glass(p: &mut Painter, st: &State, r: Rect, radius: f32, backdrop: &Bitmap, source: &Bitmap, on_base: bool) {
    for i in (1..=14).rev() {
        let g = i as f32 * 1.45;
        p.fill(
            rect(r.x - g, r.y - g + 5.0, r.w + 2.0 * g, r.h + 2.0 * g),
            radius + g,
            Color::BLACK.alpha(if on_base {
                0.004
            } else if st.pal.dark {
                0.018
            } else {
                0.007
            }),
        );
    }
    let optics = st.cfg.look.optics(false);
    if !on_base {
        p.image_region(backdrop, p.area(), r, radius, 1.);
    }
    // The D2D compatibility backend can add straight RGB on translucent
    // gradient stops, clipping white. Use the same five stops premultiplied.
    let stops = optics.tint(&st.pal);
    let w = (96. * r.w / r.h).ceil().clamp(2., 3072.) as u32;
    let mut px = Vec::with_capacity(w as usize * 96 * 4);
    for y in 0..96 {
        let t = (y as f32 + 0.5) / 96.;
        let hi = stops.partition_point(|(v, _)| *v < t);
        let (lo, a) = stops[hi - 1];
        let (end, b) = stops[hi];
        let c = a.mix(b, (t - lo) / (end - lo));
        let byte = |v: f32| (255. * v * c.a).round() as u8;
        let row = [byte(c.b), byte(c.g), byte(c.r), byte(1.)];
        for _ in 0..w {
            px.extend(row);
        }
    }
    p.image(&Bitmap::new(w, 96, px), r, radius, 1.);
    let wallpaper = st.cfg.look.glass == smooth_core::config::Glass::Wallpaper;
    let b = if wallpaper { source } else { backdrop };
    let wall = smooth_core::optics::Wallpaper { size: (b.w, b.h), bgra: &b.bgra, screen: p.size };
    let area = rect(r.x * p.scale, r.y * p.scale, r.w * p.scale, r.h * p.scale);
    let wall = smooth_core::optics::Wallpaper { screen: (p.size.0 * p.scale, p.size.1 * p.scale), ..wall };
    let lens = if on_base {
        None
    } else if wallpaper {
        optics.lens(wall, area, radius * p.scale, p.scale)
    } else {
        optics.live_preview(wall, area, radius * p.scale, p.scale)
    };
    if let Some((w, h, bytes)) = lens {
        p.image(&Bitmap::new(w, h, bytes), r, radius, 1.);
    }

    if optics.liquid {
        let (w, h) = ((r.w * p.scale).ceil() as u32, (r.h * p.scale).ceil() as u32);
        let tile = optics.bevel(w, h, radius * p.scale, p.scale, st.pal.dark);
        p.image(&Bitmap::new(w, h, tile), r, 0., 1.);
    }
    if !optics.liquid {
        p.stroke(r, radius, 1., st.pal.rim.alpha(st.pal.rim.a * 0.62));
    }
}

/// One view the way the compositor would show it.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect) -> Out {
    let mut out = Out::default();
    p.inner(r, |p| {
        let mut ui = Ui::new(p, st, ctx);
        views::draw(&mut ui, w);
        out = ui.out;
        if let Some((r, q)) = out.ring {
            if q <= 1.5 {
                p.fill(r, q, st.pal.accent);
            } else {
                p.stroke(r, q, 2.0, st.pal.accent);
            }
        }
        for s in &out.sprites {
            let mut r = s.r;
            if let Some(ptr) = st.demo_pointer.filter(|_| s.magnify) {
                let reach = st.cfg.bar.slot() * 2.2;
                let dx = r.cx() - ptr;
                let t = (1. - dx.abs() / reach).max(0.);
                let q = st.cfg.bar.zoom * t * t * (3. - 2. * t);
                r.x += ((dx * 0.46).clamp(-reach * 0.25, reach * 0.25) - r.w * 0.5) * q;
                if st.cfg.bar.edge == smooth_core::config::Edge::Bottom {
                    r.y -= r.h * q;
                }
                r.w *= 1. + q;
                r.h *= 1. + q;
            }
            draw_sprite(p, &st.pal, &s.draw, r);
        }
        if let Some((r, c)) = out.wave {
            for i in 0..5 {
                let h = r.h * [0.45, 0.8, 1.0, 0.6, 0.3][i];
                p.fill(rect(r.x + i as f32 * 5.6, r.cy() - h / 2.0, 3.4, h), 1.7, c);
            }
        }
        if let Some((r, t, s)) = &out.marquee {
            p.text(t, *r, *s);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, st.pal.accent);
        }
        // The offscreen diagnostic cannot ask DWM for a live preview.
        for (h, r) in &out.thumbs {
            let colors = if st.pal.dark { (0x2b3350, 0x10131f) } else { (0xf1f6ff, 0xd1d9e8) };
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(colors.0)), (1.0, rgb(colors.1))], false);
            if let Some(app) = st.owner.get(h) {
                let size = 48f32.min(r.w).min(r.h);
                Ui::new(p, st, ctx).picture(&IconRef::App(app.clone()), r.center(size, size));
            }
        }
        if let Some((r, h)) = out.body {
            p.clip(r);
            p.inner(rect(r.x, r.y, r.w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                views::body(&mut ui, w);
                let o = ui.out;
                if let Some((r, q)) = o.ring {
                    if q <= 1.5 {
                        p.fill(r, q, st.pal.accent);
                    } else {
                        p.stroke(r, q, 2.0, st.pal.accent);
                    }
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, st.pal.accent);
                }
            });
            p.unclip();
        }
    });
    out
}
fn paint(gfx: &Rasterizer, st: &State, list: &[What], scale: f32, name: &str, ms: u32) -> Result<(u32, u32, Vec<u8>)> {
    let desktop = matches!(name, "desktop" | "browser" | "chat" | "motion");
    let sh = &gfx.shared;
    let mut ctx = Ctx { apps: 10, monitor: 1, w: 1440., h: 900. };
    if name == "chat" {
        ctx.h = 356.;
    }
    if name == "browser" {
        ctx.h = 396.;
    }
    if name == "motion" {
        ctx.h = 590.;
        ctx.w = 1216.;
    }
    let (w, h) = match list.first() {
        _ if desktop => (ctx.w, ctx.h),
        None => (ctx.w, 142.),
        Some(x) => {
            let s = views::size(st, sh, ctx, x);
            (s.0 + 80., s.1 + 80.)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let mut lane = layout::Lane::default();
    let mut free = 0.;
    if matches!(name, "chat" | "browser") && (st.cfg.bar.keep_native() || st.cfg.bar.reservation().is_some()) {
        free = st.cfg.bar.reservation().map_or(48., |v| v as f32);
        let width = pw as i32;
        let height = ph as i32;
        let gap = (free * scale).round() as i32;
        let monitor = os::util::Monitor { id: 1, name: String::new(), x: 0, y: 0, w: width, h: height, scale, primary: true };
        let bottom = st.cfg.bar.edge == smooth_core::config::Edge::Bottom;
        let frame = if bottom { (0, 0, width, height - gap) } else { (0, gap, width, height) };
        lane = layout::Lane::measure(&monitor, (20, width - 20), bottom, (layout::resting_strip(&st.cfg.bar) * scale).ceil() as i32, gap, scale, [frame].into_iter());
    }
    let background = if name == "chat" {
        scene::chat(gfx, w, h, free, st.cfg.bar.edge == smooth_core::config::Edge::Bottom, !st.pal.dark)?
    } else if name == "browser" {
        scene::browser(gfx, w, h, !st.pal.dark)?
    } else {
        st.wallpaper.clone().unwrap_or_else(|| scene::landscape(w as u32, h as u32, !st.pal.dark))
    };
    let bg = Pixels { w: background.w, h: background.h, bgra: background.bgra.clone() };
    let mut blurred = bg.shrink((bg.w / 3).max(1), (bg.h / 3).max(1));
    let optics = st.cfg.look.optics(false);
    blurred.blur(optics.frost as usize);
    optics.saturate(&mut blurred.bgra);
    let backdrop = Bitmap::new(blurred.w, blurred.h, blurred.bgra);
    let px = gfx.offscreen(pw, ph, scale, |p| {
        p.image(&background, p.area(), 0., 1.);
        if desktop || list.is_empty() {
            let mut row = layout::islands(st, sh, &mut ctx, None);
            if lane.fill {
                let band = lane.pixels as f32 / scale;
                let y = if st.cfg.bar.edge == smooth_core::config::Edge::Bottom { h - band } else { 0. };
                p.fill_gradient(rect(0., y, w, band), 0., &layout::Lane::gradient(&st.pal, &st.cfg.look), true);
            }
            lane.arrange(st, ctx, scale, &mut row);
            if !desktop {
                if let Some(r) = layout::frame(st, &row, false) {
                    for (_, q) in &mut row {
                        *q = q.offset(0., h / 2. - r.cy());
                    }
                }
            }
            if st.cfg.bar.unified {
                if let Some(r) = lane.frame(st, scale, &row, false) {
                    glass(p, st, r, st.cfg.bar.frame.radius(r.h), &backdrop, &background, lane.fill);
                    if name == "highlight" {
                        let px = st.cfg.look.optics(true).gleam(256, 64);
                        if !px.is_empty() {
                            p.image(&Bitmap::new(256, 64, px), rect(r.cx() - 2. * r.h, r.y, 4. * r.h, r.h), 0., 1.);
                        }
                    }
                }
            }
            for (i, r) in row {
                let what = What::Island(i);
                if st.cfg.bar.unified {
                    let section = st.pal.section();
                    p.fill(r, st.cfg.bar.frame.radius(r.h), section.alpha(section.a * st.cfg.bar.frame.fill()));
                } else {
                    glass(p, st, r, views::radius(&what, r.h), &backdrop, &background, lane.fill);
                }
                view(p, st, ctx, &what, r);
            }
        }
        if let Some(x) = list.first() {
            let r = if desktop { layout::settings(st, ctx) } else { rect(40., 40., w - 80., h - 80.) };
            glass(p, st, r, views::radius(x, r.h), &backdrop, &background, false);
            view(p, st, ctx, x, r);
        }
    })?;
    if name == "motion" && ms < 1055 {
        // Diagnostic rasterization. DWM's spring and mask are unavailable on
        // headless systems, so sample the real motion curve and layout here.
        let row = layout::islands(st, sh, &mut ctx, None);
        if let Some((_, button)) = row.iter().find(|(i, _)| *i == Island::Status) {
            let item = What::Quick(Quick::Main);
            let end = layout::popover(st, ctx, *button, views::size(st, sh, ctx, &item));
            let bottom = st.cfg.bar.edge == smooth_core::config::Edge::Bottom;
            let anchor = if bottom { 1. } else { 0. };
            let seed = layout::aperture(end, (button.cx(), button.cy()), (0.5, anchor), false);
            let (f, fx, alpha) = scene::phase(ms);
            let lerp = |a: f32, b: f32| a + (b - a) * f;
            let width = seed.w + (end.w - seed.w) * fx;
            let r = rect(lerp(seed.cx(), end.cx()) - 0.5 * width, lerp(seed.y, end.y), width, lerp(seed.h, end.h));
            let page = rect(r.cx() - end.w / 2., r.y + (r.h - end.h) * anchor, end.w, end.h);
            let base = Bitmap::new(pw, ph, px);
            let ink = Bitmap::new(
                pw,
                ph,
                gfx.offscreen(pw, ph, scale, |p| {
                    view(p, st, ctx, &item, page);
                })?,
            );
            let u = if ms < 900 { (ms as f32 - 36.8) / 82.8 } else { 1. - (ms as f32 - 900.) / 54.25 }.clamp(0., 1.);
            let pixels = gfx.offscreen(pw, ph, scale, |p| {
                p.image(&base, p.area(), 0., 1.);
                let radius = views::radius(&item, end.h).min(r.h / 2.);
                glass(p, st, r, radius, &backdrop, &background, false);
                p.image_region(&ink, p.area(), r, radius, u * u * (3. - 2. * u));
            })?;
            let frame = Bitmap::new(pw, ph, pixels);
            let pixels = gfx.offscreen(pw, ph, scale, |p| {
                p.image(&base, p.area(), 0., 1.);
                p.image(&frame, p.area(), 0., alpha);
            })?;
            return Ok((pw, ph, pixels));
        }
    }
    Ok((pw, ph, px))
}

fn sample(en: &'static str, ru: &'static str) -> &'static str {
    if smooth_core::i18n::russian() {
        ru
    } else {
        en
    }
}

/// A made-up day, so that every view has something to show.
fn demo(dark: bool, wall: Option<&str>, accent: Option<Color>) -> State {
    let mut cfg = Config::default();

    cfg.general.name = if smooth_core::i18n::russian() { "Ада" } else { "Ada" }.into();
    cfg.weather.town = Some(Town { name: sample("Kraków", "Краков").into(), region: sample("Małopolskie, Polska", "Польша").into(), lat: 50.0, lon: 20.0 });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true, polish: false, accent: None });
    st.keyboard.code = "RU".into();
    st.keyboard.name = "Русский".into();
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.user = sample("Ada Nowak", "Ада Новак").into();
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 480 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
    }
    if let Some(mut p) = picture {
        match accent {
            Some(a) => {
                st.accent = a;
                st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            }
            None => {
                st.accent = smooth_core::color::accent(&p.rgba()).unwrap_or(st.accent);
                p.blur(9);
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    st.pal = Palette::new(dark, st.accent, st.cfg.look.tint);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", sample("Explorer", "Проводник"), ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", sample("Notepad", "Блокнот"), ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", sample("Calculator", "Калькулятор"), ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", sample("Terminal", "Терминал"), ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", sample("Notes", "Заметки"), ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", sample("Settings", "Параметры"), ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => sample("Pictures", "Изображения"),
                21 => sample("Calculator", "Калькулятор"),
                41 => "cargo build",
                42 => "~/projects",
                61 => sample("Packing list", "Список вещей"),
                62 => sample("Recipes", "Рецепты"),
                _ => sample("Ideas for the garden", "Идеи для сада"),
            };
            st.wins.push(os::wins::Win { hwnd: *w, title: title.into(), aumid: t.id.clone(), exe: String::new(), pid: 1, minimized: w % 4 == 3, monitor: 1 });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let (x, y) = (x as f32, y as f32);
            let mut c = rgb(0x592c72).mix(rgb(0xffac66), (y / 52.).min(1.));
            if (x - 61.).hypot(y - 36.) < 16. {
                c = rgb(0xffedb5);
            }
            for (height, phase, col) in [(56., 0., 0xb85962), (67., 1.4, 0x793559), (78., 4.7, 0x3c2147)] {
                if y > height + 10. * (phase + x / 21.).sin() + 2. * (x / 4.).cos() {
                    c = rgb(col);
                }
            }
            cover.extend([(255. * c.b) as u8, (255. * c.g) as u8, (255. * c.r) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let tint = smooth_core::color::accent(&cover.rgba());
    st.cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), tint));
    st.track = Some(os::media::Track {
        app: "MSEdge".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        sources: 2,
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        device: "a".into(),
        devices: vec![dev("a", sample("Headphones", "Наушники"), true), dev("b", sample("Desk speakers", "Колонки"), false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |n: &str, connected, battery| os::net::Bluetooth { name: n.into(), connected, battery };
    st.net = os::net::Net {
        online: true,
        name: "Lighthouse".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        bluetooth: Some(true),
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        failed: Some("Harbour Guest".into()),
        devices: vec![bt(sample("Headphones", "Наушники"), true, Some(80)), bt(sample("Keyboard", "Клавиатура"), false, None)],
    };
    st.wifi_ask = Some("Library".into());
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    st.mode = Some(os::power::Mode::Balanced);
    st.plans = vec![
        os::power::Plan { id: 1, name: sample("Balanced", "Баланс").into(), active: true },
        os::power::Plan { id: 2, name: sample("High performance", "Высокая производительность").into(), active: false },
    ];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total, busy| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB, busy };
    st.stats =
        os::stats::Stats {
            cpu: 0.41, mem_used: 27 * GB, mem_total: 32 * GB, disks: vec![disk('C', "", 296, 953, 0.23), disk('D', sample("Games", "Игры"), 120, 1862, 0.04)], down: 1.4e6, up: 9.2e4
        };
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    st.top = [("explorer", 0.12, 900), ("notepad", 0.06, 420), ("regedit", 0.02, 300), ("write", 0.01, 210), ("hh", 0.01, 120), ("splwow64", 0.0, 80)]
        .iter()
        .map(|p| os::stats::Process { exe: format!(r"C:\Windows\{}.exe", p.0), cpu: p.1, memory: p.2 << 20 })
        .collect();
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        at: utc - ago,
        face: None,
        link: None,
    };
    st.notes = vec![
        note(1, sample("Mail", "Почта"), "MSEdge", sample("Olek Kowal", "Олег"), sample("Are we still on for tomorrow? I can bring the prints.", "Встречаемся завтра? Могу принести фотографии."), 240),
        note(
            2,
            sample("Calendar", "Календарь"),
            "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App",
            sample("Design review", "Обсуждение макета"),
            sample("Starts in 15 minutes in the small room", "Через 15 минут в малом зале"),
            3000,
        ),
    ];
    st.code = Some(Code { digits: "482913".into(), from: sample("Messages", "Сообщения").into(), copied: false, until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text(sample("Meet at the north entrance, 13:00", "Встречаемся у входа в 13:00").into())),
        (5, StashKind::Text("#7DA8F9".into())),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [(sample("Send the invoice", "Отправить счёт"), false), (sample("Water the plants", "Полить цветы"), false), (sample("Book train tickets", "Купить билеты на поезд"), true)]
        .iter()
        .map(|t| Todo { text: t.0.into(), done: t.1, day })
        .collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false };
    st.events = vec![
        ev(sample("Design review", "Обсуждение макета"), sample("Small room", "Малый зал"), 0, 990, 45),
        ev(sample("Dinner with Ola", "Ужин с Олей"), "", 0, 1140, 90),
        ev(sample("Dentist", "Стоматолог"), "", 2, 600, 30),
        ev(sample("Release day", "Выпуск проекта"), "", 4, 540, 60),
    ];
    st.own = vec![OwnEvent { title: sample("Call the bank", "Позвонить в банк").into(), start: day.at(17 * 60 + 30) }];
    st.weather = Some(Weather {
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        hours: (0..24).map(|i| (((16 + i) % 24) as u8, 17.0 - i as f32 * 0.4, if i % 5 == 3 { Sky::Rain } else { Sky::Partly }, i as f32 * 7.0 % 60.0)).collect(),
        days: (0..7).map(|i| (day.add(i), 6.0 + i as f32, 15.0 + (i % 3) as f32 * 2.0, [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3])).collect(),
    });
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: utc + left, length };
    let plan = |id: &str, name: &str, maker: &str, windows, ago| Plan { id: id.into(), name: name.into(), maker: maker.into(), windows, seen: utc - ago, spare: 0 };
    st.accounts = vec![
        plan("claude", "Claude", "Claude", vec![win("", 58.0, 7200, 18000), win("", 34.0, 4 * 86400, 7 * 86400)], 0),
        plan("codex", "Codex", "Codex", vec![win("", 81.0, 9000, 18000), win("", 61.0, 2 * 86400, 7 * 86400)], 4000),
    ];
    st.found = crate::jobs::Found { t3: Some(2), own: vec![] };
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    st.recent = vec![("notepad.exe".into(), r"C:\Windows\notepad.exe".into()), ("win.ini".into(), r"C:\Windows\win.ini".into())];

    st.towns = vec![];
    st
}

/// Exercise the real DirectWrite sizing and placement code without a D3D
/// device, a visible window, saved settings or access to the user's files.
pub fn check_layout() -> Result<usize> {
    use smooth_core::config::Edge;
    use windows::core::Error;
    use windows::Win32::Foundation::E_FAIL;
    let sh = Gfx::fonts()?;
    let metrics = sh.measure("Привет, Windows 11", 16., 400, None);
    if metrics.0 < 60. || metrics.1 < 10. {
        return Err(Error::new(E_FAIL, format!("DirectWrite не смог измерить текст {metrics:?}")));
    }
    let mut cases = 0;
    for dark in [true, false] {
        let mut st = demo(dark, None, None);
        let initial = smooth_core::config::LayoutPreset::read(&st.cfg.bar);
        let mut tools = initial.clone();
        tools.order.push(Island::Desktop);
        for edge in [Edge::Top, Edge::Bottom] {
            st.cfg.bar.edge = edge;
            for (w, h) in [(1024., 680.), (1280., 720.), (1366., 768.), (1920., 1080.), (2560., 1440.)] {
                let mut ctx = Ctx { apps: 10, monitor: 1, w, h };
                initial.apply(&mut st.cfg.bar);
                let bars = layout::islands(&st, &sh, &mut ctx, None);
                let inside = |r: Rect| r.w > 0. && r.h > 0. && r.x >= -0.01 && r.y >= -0.01 && r.right() <= w + 0.01 && r.bottom() <= h + 0.01;
                if bars.iter().any(|(_, r)| !inside(*r)) || bars.windows(2).any(|p| p[0].1.right() > p[1].1.x + 0.01) {
                    return Err(Error::new(E_FAIL, format!("Ошибка размещения панели при {w} × {h}, {bars:?}")));
                }
                let pill = bars.iter().find(|p| p.0 == Island::Pill).ok_or_else(|| Error::new(E_FAIL, "Нет центральной панели"))?.1;
                cases += 1;
                let pages = Page::ALL.into_iter().map(What::Settings);
                let quick = [Quick::Main, Quick::Sound, Quick::Tray, Quick::Power, Quick::Bluetooth, Quick::Wifi].into_iter().map(What::Quick);
                let others = [What::Start, What::Home, What::Clips, What::Switcher, What::Weather, What::Welcome(0)];
                for view in pages.chain(quick).chain(others) {
                    let s = views::size(&st, &sh, ctx, &view);
                    if !s.0.is_finite() || !s.1.is_finite() || s.0 <= 0. || s.1 <= 0. || s.0 > w || s.1 > h || !inside(layout::popover(&st, ctx, pill, s)) {
                        return Err(Error::new(E_FAIL, format!("Ошибка размещения {view:?}, {s:?} при {w} × {h}")));
                    }
                    cases += 1;
                }
                for scale in [1., 1.25, 1.5, 2.] {
                    let display = Ctx { w: w / scale, h: h / scale, ..ctx };
                    let area = layout::safe_area(&st, display);
                    for (x, y, width, height) in [(0., 0., 680., 440.), (0.5, 0.5, 880., 620.), (1., 1., 1600., 1400.)] {
                        st.cfg.general.settings = smooth_core::desk::Placement { x, y, width, height };
                        let r = layout::settings(&st, display);
                        if !r.w.is_finite() || r.w <= 0. || r.h <= 0. || r.x < area.x || r.y < area.y || r.right() > area.right() + 0.01 || r.bottom() > area.bottom() + 0.01 {
                            return Err(Error::new(E_FAIL, format!("Настройки вне рабочей области при {scale}×")));
                        }
                        cases += 1;
                    }
                    st.cfg.general.settings = Default::default();
                }
                use smooth_core::config::{LayoutPreset, Proportions};
                let normal = st.cfg.clone();
                for unified in [true, false] {
                    st.cfg.bar.unified = unified;
                    for style in [
                        Proportions::COMPACT,
                        Proportions::BALANCED,
                        Proportions::SPACIOUS,
                        Proportions { height: 48., padding: 10., gap: 20., ..Proportions::BALANCED },
                        Proportions { height: 76., padding: 10., gap: 2., ..Proportions::SPACIOUS },
                    ] {
                        style.apply(&mut st.cfg);
                        for preset in [LayoutPreset::compact(), initial.clone(), LayoutPreset::monitor(), tools.clone()] {
                            preset.apply(&mut st.cfg.bar);
                            for gap in [2., 8., 20.] {
                                st.cfg.bar.gap = gap;
                                let row = layout::islands(&st, &sh, &mut ctx, None);
                                if row.iter().any(|(_, r)| !inside(*r))
                                    || row.windows(2).any(|p| p[0].1.right() + gap > p[1].1.x + 1.01)
                                    || [Island::Status, Island::Pill, Island::Apps].iter().any(|fixed| !row.iter().any(|(i, _)| i == fixed))
                                {
                                    return Err(Error::new(E_FAIL, format!("Ошибка набора виджетов при {w} × {h}, {row:?}")));
                                }
                                let frame = layout::frame(&st, &row, false).ok_or_else(|| Error::new(E_FAIL, "Пустая панель"))?;
                                let inset = st.cfg.bar.inset();
                                let near = |a: f32, b: f32| (a - b).abs() < 0.01;
                                if !inside(frame)
                                    || !near(frame.h, layout::height(&st))
                                    || !near(if edge == Edge::Bottom { h - frame.bottom() } else { frame.y }, layout::margin(&st))
                                    || row.iter().any(|(_, r)| {
                                        r.x < frame.x + inset - 0.01 || r.right() > frame.right() - inset + 0.01 || r.y < frame.y + inset - 0.01 || r.bottom() > frame.bottom() - inset + 0.01
                                    })
                                {
                                    return Err(Error::new(E_FAIL, format!("Рамка {frame:?} для {style:?}, {w} × {h}, {row:?}")));
                                }
                                cases += 1;
                                // Use the very same layout as the monitor overlay. Check
                                // the painted pixels as well as the DIP rectangles.
                                for scale in [1., 1.25, 1.5, 1.75, 2.] {
                                    for band in [48., 71.] {
                                        let pixels = (band * scale) as i32;
                                        let lane = layout::Lane { pixels, fill: true, dodge: false };
                                        let mut compact = row.clone();
                                        lane.arrange(&st, ctx, scale, &mut compact);
                                        let f = lane.frame(&st, scale, &compact, false).unwrap();
                                        let legal = |r: Rect| {
                                            let px = crate::surface::px(r, scale);
                                            let lower = (ctx.h * scale).round();
                                            (if edge == Edge::Bottom { px.y >= lower - pixels as f32 && px.bottom() <= lower } else { px.bottom() <= pixels as f32 && px.y >= 0. }) && r.h >= 37.99
                                        };
                                        let centred = !unified
                                            || compact.iter().all(|(_, r)| {
                                                let arc = layout::dock_radius(f.h) - layout::inner_radius(r.h);
                                                near(f.cy(), r.cy()) && near(r.y - f.y, arc) && r.x >= f.x + arc - 0.01 && r.right() <= f.right() - arc + 0.01
                                            });
                                        if !centred || !legal(f) || compact.iter().any(|(_, r)| !legal(*r)) {
                                            return Err(Error::new(E_FAIL, format!("Наложение панели {f:?} на окно при масштабе {scale}, {pixels} пкс")));
                                        }
                                        cases += 1;
                                    }
                                }
                            }
                        }
                    }
                }
                st.cfg = normal;
            }
        }
    }
    Ok(cases)
}
