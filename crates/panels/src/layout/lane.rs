//! Window placement, in physical pixels until the final layout pass. Never
//! resize another process or request an AppBar in the default mode.
use super::*;
use smooth_core::color::{Color, Palette};
use smooth_platform::util::Monitor;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lane {
    pub pixels: i32,
    pub fill: bool,
    pub dodge: bool,
}
impl Lane {
    /// Measure from the uncompressed row. Measuring from the last compact
    /// frame instead would make a maximized window trigger a resize loop.
    pub fn measure(m: &Monitor, span: (i32, i32), bottom: bool, depth: i32, work: i32, scale: f32, windows: impl Iterator<Item = (i32, i32, i32, i32)>) -> Self {
        let min = (42. * scale).ceil() as i32;
        let mut closest = m.h;
        let mut wide = false;
        for (x, y, r, b) in windows {
            if x >= span.1 || r <= span.0 || y >= m.y + m.h || b <= m.y {
                continue;
            }
            let gap = if bottom { m.y + m.h - b } else { y - m.y };
            closest = closest.min(gap);
            if work >= min && (gap - work).abs() <= 2 && x <= m.x + 2 && r >= m.x + m.w - 2 {
                wide = true;
            }
        }
        let clear = closest.min(work);
        if closest >= depth && !wide {
            return Self::default();
        }
        if clear >= min && work <= (130. * scale).ceil() as i32 && closest >= work - 2 {
            Self { pixels: clear, fill: wide, dodge: false }
        } else {
            Self { dodge: closest < depth, ..Self::default() }
        }
    }
    /// Preserve text metrics. The dock surrenders its outside margin first,
    /// then surplus padding, and only then some of the cell height.
    fn limits(self, st: &State, scale: f32) -> (f32, f32, f32) {
        let size = self.pixels as f32 / scale;
        let outer = (size - 4.).max(38.).min(height(st));
        let pad = st.cfg.bar.inset().min(((outer - 38.) / 2.).max(0.));
        (size, outer, pad)
    }
    pub fn arrange(self, st: &State, ctx: Ctx, scale: f32, row: &mut [(Island, Rect)]) {
        if self.pixels == 0 {
            return;
        }
        let (size, outer, pad) = self.limits(st, scale);
        let bottom = st.cfg.bar.edge == Edge::Bottom;
        let center = if bottom { ctx.h - size / 2. } else { size / 2. };
        for (k, r) in row {
            // A transient notification can still grow away from the screen edge.
            let toast = *k == Island::Pill && st.pill() == crate::state::Pill::Toast;
            let fit = r.h.min(outer - 2. * pad);
            if !toast {
                r.h = fit;
            }
            r.y = center - fit / 2. - if bottom { r.h - fit } else { 0. };
        }
    }
    pub fn frame(self, st: &State, scale: f32, row: &[(Island, Rect)], alone: bool) -> Option<Rect> {
        let mut r = super::frame(st, row, alone)?;
        if self.pixels > 0 {
            let pad = self.limits(st, scale).2;
            let trim = st.cfg.bar.inset() - pad;
            r = r.inset(trim, trim);
        }
        Some(r)
    }
    /// A static, opaque gradient. Keep the middle quiet under the controls,
    /// shift the hue gently toward opposite ends of the free edge.
    #[cfg(test)]
    fn stops(p: &Palette, choice: &str) -> [(f32, Color); 9] {
        Self::gradient(p, &smooth_core::config::Look { strip_color: choice.to_owned(), ..Default::default() })
    }
    pub fn gradient(p: &Palette, look: &smooth_core::config::Look) -> [(f32, Color); 9] {
        let choice = look.strip_color.as_str();
        let other = Color::parse(&look.strip_end);
        let color = Color::parse(choice).unwrap_or(p.accent);
        let (h, s, l) = color.hsl();
        let k = if choice == "plain" {
            0.
        } else if p.dark {
            1.
        } else {
            0.56
        };
        let k = k * look.strip_strength / 0.72;
        let tone = |angle: f32, weight: f32| {
            let tint = if let Some(end) = other {
                let t = ((angle + 20.) / 40.).clamp(0., 1.);
                color.mix(end, t * t * (3. - 2. * t))
            } else {
                Color::from_hsl(h + angle, s.min(0.87), l.clamp(0.48, 0.68))
            };
            let blend = |weight| p.solid.mix(tint, k * weight).alpha(1.);
            let mixed = blend(weight);
            if mixed.contrast(p.text) >= 4.5 {
                mixed
            } else {
                let (mut lo, mut hi) = (0., weight);
                for _ in 0..6 {
                    let m = (lo + hi) * 0.5;
                    if blend(m).contrast(p.text) >= 4.5 {
                        lo = m
                    } else {
                        hi = m
                    }
                }
                blend(lo)
            }
        };
        let mut stops = [
            (0., tone(-37., 0.255)),
            (0.092, tone(-25., 0.45)),
            (0.235, tone(-9., 0.31)),
            (0.36, tone(0., 0.20)),
            (0.5, tone(0., 0.12)),
            (0.64, tone(0., 0.20)),
            (0.765, tone(10., 0.31)),
            (0.908, tone(25., 0.45)),
            (1., tone(37., 0.255)),
        ];
        if look.reverse_strip {
            for i in 0..4 {
                let a = stops[i].1;
                stops[i].1 = stops[8 - i].1;
                stops[8 - i].1 = a;
            }
        }
        stops
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn screen() -> Monitor {
        Monitor { id: 1, name: String::new(), x: -1676, y: 80, w: 1676, h: 1032, scale: 1., primary: false }
    }
    #[test]
    fn outer_and_inner_corners_share_a_center() {
        for h in 48..=76 {
            for p in 3..=10 {
                let height = h as f32;
                let padding = (p as f32).min((height - 38.) / 2.);
                let outside = dock_radius(height);
                let inside = inner_radius(height - 2. * padding);
                assert!((outside - inside - padding).abs() < 0.0001);
            }
        }
    }
    #[test]
    fn browser_restores_its_bottom_controls() {
        let m = screen();
        let measure = |gap| Lane::measure(&m, (-1462, -342), true, 86, 48, 1., [(-1676, 80, 0, 1112 - gap)].into_iter());
        assert_eq!(measure(48), Lane { pixels: 48, fill: true, dodge: false });
        assert_eq!(measure(0), Lane { dodge: true, ..Default::default() });
        assert_eq!(measure(65), Lane { pixels: 48, ..Default::default() });
        assert_eq!(measure(155), Lane::default());
        let none = Lane::measure(&m, (-1462, -342), true, 86, 48, 1., [(0, 100, 1500, 1112), (-149, 80, 0, 1112)].into_iter());
        assert_eq!(none, Lane::default());
    }
    #[test]
    fn occupied_edge_dodges_even_if_shell_reports_free_space() {
        let m = screen();
        for top in [true, false] {
            let frame = if top { (-1676, 128, 0, 1112) } else { (-1676, 80, 0, 1064) };
            let plan = |work, items: Vec<_>| Lane::measure(&m, (-1462, -342), !top, 88, work, 1., items.into_iter());
            assert!(plan(48, vec![frame]).fill);
            assert!(plan(0, vec![frame]).dodge);
            assert!(plan(48, vec![frame, (-1000, 80, -600, 1112)]).dodge);
            assert!(!plan(48, vec![]).fill);
        }
    }
}

#[test]
fn free_edge_is_opaque_and_legible_in_both_themes() {
    for dark in [true, false] {
        let p = Palette::new(dark, Color::parse("#9375ff").unwrap(), 0.55);
        let stops = Lane::stops(&p, "");
        assert!(stops.windows(2).all(|s| s[0].0 < s[1].0));
        assert_eq!(stops, Lane::stops(&p, "invalid"));
        assert_ne!(stops[1].1, stops[7].1);
        assert!(Lane::stops(&p, "plain").iter().all(|(_, c)| *c == p.solid.alpha(1.)));
        for choice in ["", "#47d6be", "#ffff00", "#ffffff", "#000000", "#e765b2"] {
            for (_, c) in Lane::stops(&p, choice) {
                assert!(c.a == 1. && c.contrast(p.text) > 4.5);
            }
        }
    }
}

#[test]
fn two_tone_strip_swaps_stops_without_changing_geometry() {
    let p = Palette::new(true, Color::WHITE, 0.64);
    let mut look = smooth_core::config::Look { strip_color: "#ff5757".into(), strip_end: "#00eeff".into(), strip_strength: 1., ..Default::default() };
    let forward = Lane::gradient(&p, &look);
    look.reverse_strip = true;
    let back = Lane::gradient(&p, &look);
    assert_ne!(forward[1].1, forward[7].1);
    for i in 0..9 {
        assert_eq!(forward[i].0, back[i].0);
        assert_eq!(forward[i].1, back[8 - i].1);
        assert!(back[i].1.contrast(p.text) >= 4.5);
    }
}
