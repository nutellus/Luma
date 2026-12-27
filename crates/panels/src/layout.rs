//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::layout::{fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

mod lane;
pub use lane::Lane;

pub const MARGIN: f32 = 8.0;
/// Distance from the screen edge to the outside of the frame.
pub fn margin(st: &State) -> f32 {
    if st.cfg.bar.unified {
        10.
    } else {
        MARGIN
    }
}
pub fn height(st: &State) -> f32 {
    bar::pill_height(st) + 2. * st.cfg.bar.inset()
}
pub fn strip(st: &State) -> f32 {
    resting_strip(&st.cfg.bar)
}
pub fn resting_strip(bar: &smooth_core::config::Bar) -> f32 {
    (if bar.unified { 10. } else { MARGIN }) + bar.pill_height() + 2. * bar.inset() + 5.
}
/// Both curves share a centre: R(h + 2p) - R(h) = p. A constant
/// offset from the semicircle avoids a kink when a tall bar is resized.
pub fn inner_radius(h: f32) -> f32 {
    dock_radius(h)
}
pub fn dock_radius(h: f32) -> f32 {
    (h * 0.5 - 2.8).max(0.)
}
/// Tight union including the common glass lip. Use resting positions for
/// this calculation, so a detached drag cannot stretch the frame offscreen.
pub fn frame(st: &State, placed: &[(Island, Rect)], only_pill: bool) -> Option<Rect> {
    let mut list = placed.iter().filter(|(k, _)| !only_pill || *k == Island::Pill).map(|p| p.1);
    let first = list.next()?;
    let (x, y, right, bottom) = list.fold((first.x, first.y, first.right(), first.bottom()), |(x, y, u, v), p| (x.min(p.x), y.min(p.y), u.max(p.right()), v.max(p.bottom())));
    let pad = st.cfg.bar.inset();
    Some(rect(x - pad, y - pad, right - x + 2. * pad, bottom - y + 2. * pad))
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let gap = st.cfg.bar.gap;
    let padding = st.cfg.bar.inset();
    let side = MARGIN + padding;
    let slot = st.cfg.bar.slot();
    let order = &st.cfg.bar.order;
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| i.kind != Island::Tray || i.w > 0.0);
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + gap).sum();
        let (least, room) = (10.0 + slot, ctx.w - side * 2.0 - others);
        ctx.apps = fit_apps(n, slot, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| (!matches!(i.kind, Island::Desktop | Island::Keyboard), far(i))).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    let mut placed = row(&items, ctx.w, gap);
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, gap, MARGIN);
    }
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let depth = margin(st) + padding + st.cfg.bar.pill_height() / 2.;
    let line = if bottom { ctx.h - depth } else { depth };
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { st.cfg.bar.pill_height() } else { st.cfg.bar.cell_height() };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ => st.cfg.bar.cell_height(),
        };
        // Keep the quieter sections centred when an alert needs two lines.
        if st.cfg.bar.unified && grown.is_none() {
            let mid = margin(st) + height(st) * 0.5;
            return (p.kind, rect(p.x, if bottom { ctx.h - mid - h * 0.5 } else { mid - h * 0.5 }, p.w, h));
        }
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let inset = margin(st) + height(st) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let boundary = margin(st) + height(st);
    let bottom = ctx.h - boundary;
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(bottom) - gap - s.1 } else { from.bottom().max(boundary) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    if if bottom { y > ctx.h - strip(st) } else { y < strip(st) } {
        return above(st, ctx, rect(x, if bottom { ctx.h - strip(st) } else { strip(st) }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn safe_area(st: &State, ctx: Ctx) -> Rect {
    let margin = 12.;
    let clear = strip(st) + 10.;
    let top = if st.cfg.bar.edge == Edge::Top { clear } else { margin };
    rect(margin, top, (ctx.w - 2. * margin).max(1.), (ctx.h - clear - margin).max(1.))
}
pub fn settings(st: &State, ctx: Ctx) -> Rect {
    st.cfg.general.settings.bounds(safe_area(st, ctx))
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - margin(&st) - height(&st) - 10.0);
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = Island::ALL.to_vec();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn frame_follows_the_visible_span_and_only_insets_unified_rows() {
        let (_, mut st) = screen(1440., 900.);
        let places = [(Island::Pill, rect(120., 10., 140., 44.)), (Island::Status, rect(20., 10., 96., 44.)), (Island::Apps, rect(264., 10., 60., 44.))];
        assert_eq!(frame(&st, &places, false), Some(rect(14., 4., 316., 56.)));
        assert_eq!(frame(&st, &places, true), Some(rect(114., 4., 152., 56.)));
        assert_eq!(frame(&st, &places[1..], true), None);
        st.cfg.bar.unified = false;
        assert_eq!(frame(&st, &places, false), Some(rect(20., 10., 304., 44.)));
        assert_eq!(frame(&st, &[], false), None);
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}

/// Resting aperture in DIPs. A popup opens toward the actual button even
/// when its final position was clamped against the left or right edge.
pub fn aperture(r: Rect, at: (f32, f32), anchor: (f32, f32), inline: bool) -> Rect {
    if inline {
        return rect(r.cx() - r.w * 0.16, r.y + r.h * 0.12, r.w * 0.32, r.h * 0.76);
    }
    if anchor == (0.5, 0.5) {
        return rect(r.x + r.w * 0.085, r.y + r.h * 0.135, r.w * 0.83, r.h * 0.80);
    }
    let w = (r.w * 0.32).clamp(34., 122.).min(r.w);
    let h = (r.h * 0.14).clamp(18., 52.).min(r.h);
    let x = r.x + (at.0 - r.x - w * anchor.0).clamp(0., (r.w - w).max(0.));
    let y = if anchor.0 == 0. {
        r.y + (at.1 - r.y).clamp(0., (r.h - h).max(0.))
    } else if anchor.1 == 1. {
        r.bottom() - h + 6.
    } else {
        r.y - 6.
    };
    rect(x, y, w, h)
}

#[test]
fn opening_tracks_the_button_at_both_screen_edges() {
    let r = rect(12., 60., 300., 250.);
    let left = aperture(r, (-2., 320.), (0.5, 1.), false);
    let right = aperture(r, (520., 40.), (0.5, 0.), false);
    assert_eq!(left.x, r.x);
    assert_eq!(right.right(), r.right());
    assert_eq!(left.bottom(), r.bottom() + 6.);
    assert_eq!(right.y, r.y - 6.);
    let tip = rect(8., 8., 27., 17.);
    let mini = aperture(tip, (0., 0.), (0., 0.), false);
    assert_eq!(mini, tip);
}
