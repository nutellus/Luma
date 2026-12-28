//! CPU preparation of small, reusable glass textures. No window capture or frame loop.
use crate::{
    color::{Color, Palette},
    Rect,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Optics {
    pub corners: bool,
    pub economy: bool,
    pub liquid: bool,
    pub depth: f32,
    pub highlights: f32,
    pub chroma: bool,
    pub follow: bool,
    pub frost: u8,
    pub saturation: f32,
}

pub struct Wallpaper<'a> {
    pub bgra: &'a [u8],
    pub size: (u32, u32),
    pub screen: (f32, f32),
}

// Signed distance inside a rounded box and outward unit normal, relative to centre.
fn edge(x: f32, y: f32, w: f32, h: f32, r: f32) -> (f32, f32, f32) {
    let (a, b) = (x.abs() - w * 0.5 + r, y.abs() - h * 0.5 + r);
    if a > 0. && b > 0. {
        let d = (a * a + b * b).sqrt();
        return (r - d, x.signum() * a / d, y.signum() * b / d);
    }
    if a > b {
        (r - a, x.signum(), 0.)
    } else {
        (r - b, 0., y.signum())
    }
}
fn pixel(b: f32, g: f32, r: f32, a: f32) -> [u8; 4] {
    let alpha = 255. * a.clamp(0., 1.);
    let c = |v: f32| (alpha * v.clamp(0., 1.)).round() as u8;
    [c(b), c(g), c(r), alpha.round() as u8]
}
/// One-dimensional optical cross section shared by the GPU brush and
/// offline diagnostics. A short overscan samples *outside* the silhouette.
#[derive(Clone, Copy, Debug)]
pub struct Rail {
    pub band: f32,
    pub pad: f32,
    pub travel: f32,
    gain: f32,
}
impl Rail {
    pub fn extent(self) -> f32 {
        self.pad + self.band
    }
    pub fn alpha(self, inside: f32) -> f32 {
        let t = (1. - inside / self.band).clamp(0., 1.);
        self.gain * t * t * (3. - 2. * t) * (0.62 + 0.38 * t)
    }
    /// Inverse of u(d) = d - travel * (1 - d / band) on the normal.
    /// The far strip uses reflected local coordinates.
    pub fn matrix(self, horizontal: bool, far: bool) -> [f32; 6] {
        let k = self.band / (self.band + self.travel);
        let b = if far { 0. } else { self.extent() * (1. - k) };
        if horizontal {
            [1., 0., 0., k, 0., b]
        } else {
            [k, 0., 0., 1., b, 0.]
        }
    }
    pub fn mask(self, horizontal: bool, far: bool) -> (u32, u32, Vec<u8>) {
        let n = 96u32;
        let mut bytes = Vec::with_capacity((4 * n) as usize);
        for i in 0..n {
            let j = if far { n - 1 - i } else { i };
            let d = self.extent() * (j as f32 + 0.5) / n as f32 - self.pad;
            bytes.extend(pixel(1., 1., 1., self.alpha(d)));
        }
        if horizontal {
            (1, n, bytes)
        } else {
            (n, 1, bytes)
        }
    }
}
impl Optics {
    pub fn rail(&self, scale: f32) -> Option<Rail> {
        if self.economy || !self.liquid || self.depth <= 0. || !scale.is_finite() || scale <= 0. {
            return None;
        }
        let travel = scale * self.depth * 48.;
        Some(Rail { band: scale * (8.5 + 6. * self.depth), pad: travel.ceil() + scale, travel, gain: 0.90 * (self.depth * 3.2).min(1.) })
    }
    /// Three transitions in the body of the glass, a sky reflection at the
    /// upper lip and a softer return along the lower edge. This replaces the old
    /// two stops in the *same* compositor brush.
    pub fn tint(&self, palette: &Palette) -> [(f32, Color); 5] {
        let (a, b) = palette.tint;
        // A neutral body for text, with a much narrower reflection at the horizon.
        // Leave the entire tint range accessible but compress its very clear end.
        let guard = |c: Color| {
            let alpha = if palette.dark { 0.647 + (c.a - 0.62) * if c.a < 0.62 { 0.04 } else { 0.73 } } else { 0.592 + (c.a - 0.764) * if c.a < 0.764 { 0.24 } else { 1.39 } };
            c.alpha(alpha.clamp(0.55, 0.98))
        };
        let (top, base) = (guard(a), guard(b));
        let mix = |t: f32| top.mix(base, t);
        let sun = if self.liquid { self.highlights } else { 0. };
        let lip = |c: Color, k: f32| c.mix(Color::WHITE, k * sun).alpha(c.a);
        [(0., lip(top, 0.080)), (0.14, lip(mix(0.14), 0.018)), (0.44, mix(0.44)), (0.88, mix(0.88)), (1., lip(base, 0.041))]
    }
    /// Coverage and directional light are integrated *together* in physical
    /// pixels. Premultiply before filtering so the outside of an arc cannot
    /// contribute a black/white halo. Only the optical lip needs 16 samples.
    pub fn bevel(&self, w: u32, h: u32, r: f32, scale: f32, dark: bool) -> Vec<u8> {
        let mut out = vec![0; w as usize * h as usize * 4];
        if !self.liquid || scale <= 0. || !scale.is_finite() {
            return out;
        }
        let (w, h) = (w as f32, h as f32);
        let radius = r.min(w.min(h) * 0.5);
        let width = (6. + 8. * self.depth).min(radius / scale).max(0.001);
        let fall = |d: f32| {
            let a = (1. - d.abs()).max(0.);
            a * a * (3. - 2. * a)
        };
        let shade = |d: f32, nx: f32, ny: f32| {
            let d = d / scale;
            if d < 0. || d > width {
                return [0.; 4];
            }
            // A rounded shoulder under two broad light sources. The tangent at
            // the silhouette is vertical and rolls smoothly into the flat face.
            let t = (1. - d / width).clamp(0., 1.);
            let slope = t * t * (3. - 2. * t);
            let nz = (1. - slope * slope).max(0.).sqrt();
            let fresnel = (1. - nz).powi(3);
            let sun = -0.52 * nx - 0.854 * ny;
            let key = (sun * slope * 0.962 + nz * 0.273).clamp(0., 1.).powi(12);
            let fill = (-sun * slope * 0.92 + nz * 0.392).clamp(0., 1.).powi(15);
            let turn = 2. * (nx * ny).abs();
            let line = fall((d - 0.59) / 0.88);
            let fold = fall((d - 1.6 - 1.7 * self.depth) / 1.85);
            let focus = fall((d - 2.9 - 3.5 * self.depth) / (1.65 + 0.9 * self.depth));
            let sunlit = 0.15 + 0.85 * sun.abs().powi(4);
            let body = self.depth * if dark { 0.25 } else { 0.31 };
            let shade = body * (fold * (1. - 0.68 * key) + 0.30 * t * t + 0.20 * fresnel) * (1. - line * 0.65);
            let light = self.highlights;
            let white = line * (0.082 + 0.065 * sunlit + light * (0.22 + 0.62 * sunlit)) + light * (0.12 * fresnel + key * 0.36 + fill * 0.24 + focus * turn * (0.11 + 0.11 * sunlit));
            // An offset return on the inside, never another continuous rim.
            let prism = if self.chroma { light * self.depth * (focus * (0.045 + 0.31 * turn) + fold * turn * 0.13) } else { 0. };
            let cool = (0.5 + 0.39 * nx - 0.33 * ny + 0.55 * (focus - fold)).clamp(0., 1.);
            let sum = white + shade + prism;
            let norm = 1. / sum.max(1.);
            [
                (white + prism * (0.20 + 0.80 * cool) + shade * 0.19) * norm,
                (white + prism * (0.65 + 0.18 * cool) + shade * 0.08) * norm,
                (white + prism * (1. - 0.73 * cool) + shade * 0.045) * norm,
                sum.min(1.),
            ]
        };
        for (i, p) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = ((i % w as usize) as f32 + 0.5 - w * 0.5, (i / w as usize) as f32 + 0.5 - h * 0.5);
            let (d, nx, ny) = edge(x, y, w, h, radius);
            if d < -0.71 || d > width * scale + 0.71 {
                continue;
            }
            let col = if d < (3.2 * scale + 0.71) {
                // Refine only silhouettes cutting through a pixel. Flat rails
                // still use the standard grid. This texture is cached per radius.
                let n = if d.abs() <= 0.71 && nx * ny != 0. && self.corners && !self.economy { 8 } else { 4 };
                let inv = 1. / n as f32;
                let mut sum = [0.; 4];
                for iy in 0..n {
                    let sy = (iy as f32 + 0.5) * inv - 0.5;
                    for ix in 0..n {
                        let sx = (ix as f32 + 0.5) * inv - 0.5;
                        let (u, a, b) = edge(x + sx, y + sy, w, h, radius);
                        let sample = shade(u, a, b);
                        for j in 0..4 {
                            sum[j] += sample[j];
                        }
                    }
                }
                sum.map(|v| v * inv * inv)
            } else {
                shade(d, nx, ny)
            };
            *p = col.map(|v| (v * 255.).round() as u8);
        }
        out
    }
    /// A pair of narrow, unequal reflections on the near and far edge.
    /// Generated once per material. The pointer only translates the texture.
    pub fn gleam(&self, w: u32, h: u32) -> Vec<u8> {
        if !self.liquid || !self.follow || self.highlights <= 0. {
            return vec![];
        }
        let mut out = Vec::with_capacity(w as usize * h as usize * 4);
        let spot = |x: f32| (1. - x * x).max(0.).powi(3);
        for j in 0..h {
            let y = (j as f32 + 0.5) / h as f32;
            let near = 0.96 * spot((y - 0.020) * 24.) + 0.24 * spot(y * 4.8);
            let far = 0.55 * spot((y - 0.973) * 18.) + 0.15 * spot((y - 1.) * 4.);
            for i in 0..w {
                let x = (2. * i as f32 + 1.) / w as f32 - 1.;
                let a = near * spot(1.21 * x) + far * spot((x - 0.14) * 1.48) + 0.062 * spot(x) + 0.17 * spot((x + 0.17 - 0.31 * y) * 2.65) * spot((y - 0.085) * 8.);
                out.extend_from_slice(&pixel(1., 0.982, 0.967, a * self.highlights));
            }
        }
        out
    }

    /// Small low-frequency falloff. The pointer only changes a visual offset.
    pub fn glow(&self, n: u32) -> Vec<u8> {
        let mut out = Vec::with_capacity(n as usize * n as usize * 4);
        for j in 0..n {
            for i in 0..n {
                let x = (2. * i as f32 + 1.) / n as f32 - 1.;
                let y = (2. * j as f32 + 1.) / n as f32 - 1.;
                let a = (1. - x * x - y * y).max(0.).powi(3) * self.highlights * 0.155;
                out.extend_from_slice(&pixel(1., 0.975, 0.94, a));
            }
        }
        out
    }
    pub fn saturate(&self, pixels: &mut [u8]) {
        for px in pixels.as_chunks_mut::<4>().0 {
            let grey = 0.0722 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.2126 * px[2] as f32;
            let cap = px[3] as f32;
            for c in &mut px[..3] {
                *c = (grey + (*c as f32 - grey) * self.saturation).clamp(0., cap).round() as u8;
            }
        }
    }

    /// Bend rays at an elliptical bevel, using the ratio between air and glass.
    /// The slope tends to zero at the flat interior. No displacement under text.
    fn travel(&self, d: f32, band: f32, scale: f32) -> f32 {
        let t = (1. - d / band).clamp(0., 1.);
        let sin_i = t * (1.29 - 0.295 * t);
        let sin_r = sin_i / 1.49;
        let cos_i = (1. - sin_i * sin_i).sqrt();
        let cos_r = (1. - sin_r * sin_r).sqrt();
        let slope = (sin_i * cos_r - cos_i * sin_r) / (cos_i * cos_r + sin_i * sin_r);
        slope * self.depth * scale * 49.
    }
    pub fn lens(&self, wall: Wallpaper<'_>, area: Rect, radius: f32, scale: f32) -> Option<(u32, u32, Vec<u8>)> {
        self.trace(wall, area, radius, scale, false)
    }
    /// CPU reference of the four affine edge strips, used only by --render.
    pub fn live_preview(&self, wall: Wallpaper<'_>, area: Rect, radius: f32, scale: f32) -> Option<(u32, u32, Vec<u8>)> {
        self.trace(wall, area, radius, scale, true)
    }
    fn trace(&self, wall: Wallpaper<'_>, area: Rect, radius: f32, scale: f32, live: bool) -> Option<(u32, u32, Vec<u8>)> {
        let rail = self.rail(scale)?;
        let (sw, sh) = wall.screen;
        let (iw, ih) = wall.size;
        if !self.liquid || self.depth <= 0. || area.w < 2. || area.h < 2. || sw < 1. || sh < 1. || iw == 0 || ih == 0 || (iw as usize).checked_mul(ih as usize)?.checked_mul(4)? != wall.bgra.len() {
            return None;
        }
        // Preserve the actual pixel pitch even for a long bar at 200% DPI.
        // Bound storage for a settings sheet without stretching its aspect.
        let k = (1_327_104. / (area.w * area.h)).sqrt().min(1.).min(4096. / area.w.max(area.h));
        let w = (area.w * k).ceil().max(2.) as u32;
        let h = (area.h * k).ceil().max(2.) as u32;
        let (dx, dy) = (area.w / w as f32, area.h / h as f32);
        let mut pixels = vec![0; (w * h * 4) as usize];
        let r = radius.min(area.h.min(area.w) * 0.5);
        let band = rail.band.min(r);
        let corner = self.corner(scale, r);
        if band < 1. {
            return None;
        }
        let sample = |x: f32, y: f32, c: usize| {
            let x = (x * iw as f32 / sw - 0.5).clamp(0., (iw - 1) as f32);
            let y = (y * ih as f32 / sh - 0.5).clamp(0., (ih - 1) as f32);
            let (x0, y0) = (x as u32, y as u32);
            let read = |a: u32, b: u32| wall.bgra[4 * (b as usize * iw as usize + a as usize) + c] as f32;
            let line = |b| read(x0, b) * (1. - x.fract()) + read((x0 + 1).min(iw - 1), b) * x.fract();
            (line(y0) * (1. - y.fract()) + line((y0 + 1).min(ih - 1)) * y.fract()) / 255.
        };
        for j in 0..h {
            let y = (j as f32 + 0.5) * dy;
            let side = if y >= band && y < area.h - band { (r / dx).ceil() as u32 } else { w };
            for i in (0..side.min(w)).chain((w.saturating_sub(side)).max(side)..w) {
                let x = (i as f32 + 0.5) * dx;
                let (d, nx, ny) = edge(x - area.w * 0.5, y - area.h * 0.5, area.w, area.h, r);
                if d >= band || d < -dx.max(dy) {
                    continue;
                }
                let k = 4 * (j * w + i) as usize;
                if live {
                    let u = x.min(area.w - x);
                    let v = y.min(area.h - y);
                    let ax = rail.alpha(u);
                    let ay = rail.alpha(v);
                    let base = ax + ay * (1. - ax);
                    let bx = rail.travel * (1. - u / rail.band).max(0.) * (x - area.w / 2.).signum();
                    let by = rail.travel * (1. - v / rail.band).max(0.) * (y - area.h / 2.).signum();
                    let cap = corner.map_or(0., |m| m.opacity(u, v));
                    let a = cap + base * (1. - cap);
                    if a < 0.001 {
                        continue;
                    }
                    let at = |c| {
                        let edge = sample(area.x + x + bx, area.y + y, c) * ax + sample(area.x + x, area.y + y + by, c) * ay * (1. - ax);
                        let arc = if let Some(m) = corner.filter(|_| cap > 0.) {
                            let sx = (x - area.w / 2.).signum() * (r - u) * m.gain;
                            let sy = (y - area.h / 2.).signum() * (r - v) * m.gain;
                            sample(area.x + x + sx, area.y + y + sy, c)
                        } else {
                            0.
                        };
                        (edge * (1. - cap) + arc * cap) / a
                    };
                    pixels[k..k + 4].copy_from_slice(&pixel(at(0), at(1), at(2), a));
                } else {
                    let bend = self.travel(d, band, scale);
                    let channel = |c: usize| {
                        let offset = bend + if self.chroma { (1. - c as f32) * (bend * 0.058).min(1.55 * scale) } else { 0. };
                        sample(area.x + x + nx * offset, area.y + y + ny * offset, c)
                    };
                    let a = rail.alpha(d) * 1.03 * (0.5 + d / dx.max(dy)).clamp(0., 1.);
                    pixels[k..k + 4].copy_from_slice(&pixel(channel(0), channel(1), channel(2), a));
                }
            }
        }
        Some((w, h, pixels))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rect;
    fn liquid() -> Optics {
        Optics { corners: true, economy: false, liquid: true, depth: 0.8, highlights: 0.8, chroma: true, follow: true, frost: 6, saturation: 1.45 }
    }
    #[test]
    fn primary_text_keeps_contrast_in_the_body() {
        use crate::color::rgb;
        let blend = |a: Color, b: Color| a.mix(b, b.a).alpha(1.);
        for strength in [0.30, 0.62, 0.95] {
            for dark in [false, true] {
                for wall in [Color::WHITE, Color::BLACK, rgb(0xff174b), rgb(0x00ffaf), rgb(0x065fff), rgb(0xfff400)] {
                    let pal = Palette::new(dark, wall, strength);
                    for (_, tint) in &liquid().tint(&pal)[1..4] {
                        let color = blend(blend(wall, *tint), pal.section());
                        assert!(pal.text.contrast(color) >= 4.5, "{color:?} on {wall:?}");
                    }
                }
            }
        }
    }
    #[test]
    fn rail_masks_and_gpu_transform_match_the_reference() {
        for scale in [0.75, 1., 1.5, 2., 3.] {
            for depth in [0.05, 0.42, 1.] {
                let o = Optics { depth, ..liquid() };
                let rail = o.rail(scale).unwrap();
                for horizontal in [false, true] {
                    let (_, _, a) = rail.mask(horizontal, false);
                    let (_, _, b) = rail.mask(horizontal, true);
                    assert!(a.as_chunks::<4>().0.iter().eq(b.as_chunks::<4>().0.iter().rev()));
                    for far in [false, true] {
                        let m = rail.matrix(horizontal, far);
                        let (k, b) = if horizontal { (m[3], m[5]) } else { (m[0], m[4]) };
                        for d in [0., rail.band / 3., rail.band] {
                            let z = if far { rail.band - d } else { rail.pad + d };
                            let src = (z - b) / k;
                            assert!(src >= -0.01 && src <= rail.extent() + 0.01);
                            let delta = rail.travel * (1. - d / rail.band);
                            assert!(((src - z).abs() - delta).abs() < 0.001);
                        }
                    }
                }
                assert_eq!(rail.alpha(rail.band), 0.);
                assert!(o.travel(0., rail.band, scale) > o.travel(rail.band * 0.5, rail.band, scale));
                assert_eq!(o.travel(rail.band, rail.band, scale), 0.);
            }
        }
        assert!(Optics { depth: 0., ..liquid() }.rail(1.).is_none());
    }
    #[test]
    fn curved_edge_matches_a_supersampled_reference() {
        for scale in [1.0_f32, 1.25, 1.5, 1.75, 2.] {
            let r = 0.45 * 56. * scale;
            let n = 2 * r.ceil() as usize + 2;
            let make = |k: usize| liquid().bevel((n * k) as u32, (n * k) as u32, r * k as f32, scale * k as f32, true);
            let low = make(1);
            let high = make(4);
            let mut max = 0.;
            let mut sum = 0.;
            let mut count = 0;
            let mut fractional = 0;
            let size = n as f32;
            for y in 0..n {
                for x in 0..n {
                    let dist = edge(x as f32 + 0.5 - size * 0.5, y as f32 + 0.5 - size * 0.5, size, size, r).0;
                    if dist.abs() > 1.1 {
                        continue;
                    }
                    let mut reference = 0.;
                    for dy in 0..4 {
                        for dx in 0..4 {
                            reference += high[4 * ((4 * y + dy) * 4 * n + 4 * x + dx) + 3] as f32 / 16.;
                        }
                    }
                    let a = low[4 * (y * n + x) + 3] as f32;
                    if dist < 0. && a > 0. {
                        fractional += 1;
                    }
                    let error = (a - reference).abs();
                    max = error.max(max);
                    sum += error;
                    count += 1;
                }
            }
            let mean = sum / count as f32;
            println!("Scale {scale}, samples {count}, alpha mean error {mean:.3}/255, max {max:.2}/255");
            assert!(fractional > 5 && mean < 3. && max < 16.);
        }
    }
    #[test]
    fn long_dock_preserves_pixel_pitch() {
        let wall = Wallpaper { bgra: &[75, 115, 255, 255], size: (1, 1), screen: (3840., 2160.) };
        let (w, h, bytes) = liquid().lens(wall, rect(512., 2000., 2550., 112.), 51., 2.).unwrap();
        assert_eq!((w, h), (2550, 112));
        assert_eq!(bytes[((h / 2 * w + w / 2) * 4 + 3) as usize], 0);
    }
    #[test]
    fn reflection_tracks_both_edges_and_respects_reduced_motion() {
        let mut o = liquid();
        let tile = o.gleam(256, 64);
        assert!(tile.as_chunks::<4>().0.iter().all(|p| p[..3].iter().all(|v| *v <= p[3])));
        let at = |x: usize, y: usize| tile[(y * 256 + x) * 4 + 3];
        assert!(at(128, 1) > at(128, 62) && at(128, 62) > at(128, 32));
        assert_eq!(at(0, 0), 0);
        o.follow = false;
        assert!(o.gleam(256, 64).is_empty());
    }
    #[test]
    fn small_tiles_are_premultiplied() {
        for n in [1, 2, 7, 32, 45, 63, 128] {
            for buf in [liquid().glow(n), liquid().bevel(n, n, 22., 1., true)] {
                assert_eq!(buf.len(), (n * n * 4) as usize);
                assert!(buf.as_chunks::<4>().0.iter().all(|p| p[..3].iter().all(|c| *c <= p[3])));
            }
        }
    }
    #[test]
    fn edges_refract_but_text_area_stays_clear() {
        let src: Vec<u8> = (0..128).flat_map(|x| [x * 2, x * 2, x * 2, 255]).collect();
        let image = || Wallpaper { bgra: &src, size: (128, 1), screen: (128., 64.) };
        let area = rect(32., 8., 64., 48.);
        let (w, h, p) = liquid().lens(image(), area, 20., 1.).unwrap();
        let middle = (h / 2 * w * 4) as usize;
        assert!(p[middle + 3] > 155 && p[middle] < 55 && p[middle] < p[middle + 2]);
        assert_eq!(p[middle + (w * 2) as usize + 3], 0);
        let mut flat = liquid();
        flat.depth = 0.;
        assert!(flat.lens(image(), area, 20., 1.).is_none());
        assert!(liquid().lens(image(), rect(-82., -55., 12., 80.), 22., 2.).is_some());
        assert!(liquid().lens(Wallpaper { size: (0, 0), ..image() }, area, 20., 1.).is_none());
    }
    #[test]
    fn flat_has_no_bevel_and_greys_are_preserved() {
        let mut o = liquid();
        o.liquid = false;
        assert!(o.bevel(52, 52, 22., 1., false).iter().all(|v| *v == 0));
        let mut c = [84, 84, 84, 255, 90, 8, 90, 90];
        o.saturate(&mut c);
        assert_eq!(&c[..4], &[84, 84, 84, 255]);
        assert!(c[4..].iter().all(|v| *v <= 90));
    }
}

/// Independent of the dock length. The affine transform is centred on
/// the centre of curvature. A radial mask fades into each straight rail.
#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub radius: f32,
    pub extent: u32,
    pub gain: f32,
    rail: Rail,
}
impl Optics {
    pub fn corner(&self, scale: f32, radius: f32) -> Option<Corner> {
        if !self.corners || !radius.is_finite() || !(4.0..=192.).contains(&radius) {
            return None;
        }
        let mut rail = self.rail(scale)?;
        rail.band = rail.band.min(radius * 0.82);
        let gain = (rail.travel / radius).min(1.45);
        Some(Corner { radius, extent: (radius * (1. + gain)).ceil() as u32 + 1, gain, rail })
    }
}
impl Corner {
    pub fn opacity(self, x: f32, y: f32) -> f32 {
        let (u, v) = (self.radius - x, self.radius - y);
        if u <= 0. || v <= 0. {
            return 0.;
        }
        let q = u.hypot(v);
        let z = (u.min(v) * 4.5 / q).min(1.);
        z * z * (3. - 2. * z) * self.rail.alpha(self.radius - q)
    }
    pub fn matrix(self, right: bool, bottom: bool) -> [f32; 6] {
        let k = 1. / (1. + self.gain);
        let offset = |far| if far { 0. } else { self.extent as f32 * (1. - k) };
        [k, 0., 0., k, offset(right), offset(bottom)]
    }
    pub fn mask(self, right: bool, bottom: bool) -> Vec<u8> {
        let n = self.extent;
        let mut a = vec![0; (4 * n * n) as usize];
        let axis = |v: u32, far| self.radius - (if far { v } else { n - 1 - v }) as f32 - 0.5;
        for (i, p) in a.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let alpha = self.opacity(axis(i as u32 % n, right), axis(i as u32 / n, bottom));
            *p = pixel(1., 1., 1., alpha);
        }
        a
    }
}
#[cfg(test)]
mod corner_tests {
    use super::*;
    fn material() -> Optics {
        Optics { liquid: true, corners: true, economy: false, depth: 0.72, highlights: 0.66, chroma: true, follow: true, frost: 6, saturation: 1.27 }
    }
    #[test]
    fn corner_matches_inverted_gpu_mapping_at_all_dpi() {
        for dpi in [0.75, 1., 1.25, 1.5, 1.75, 2., 3.] {
            let c = material().corner(dpi, 26. * dpi).unwrap();
            let n = c.extent as f32;
            for x in [false, true] {
                for y in [false, true] {
                    let m = c.matrix(x, y);
                    for (far, b) in [(x, m[4]), (y, m[5])] {
                        let p = if far { c.radius * 0.707 } else { n - c.radius * 0.707 };
                        let src = (p - b) / m[0];
                        assert!((0.0..n).contains(&src));
                        assert!(((p - src).abs() - 0.707 * c.radius * c.gain).abs() < 0.001);
                    }
                }
            }
            assert_eq!(c.opacity(c.radius, 0.), 0.);
            assert!(c.opacity(0.30 * c.radius, 0.30 * c.radius) > 0.8);
            let a = c.mask(false, true);
            let b = c.mask(true, false);
            assert!(a.as_chunks::<4>().0.iter().eq(b.as_chunks::<4>().0.iter().rev()));
        }
    }
    #[test]
    fn cheaper_modes_skip_gpu_passes() {
        let mut o = material();
        o.corners = false;
        assert!(o.corner(1., 20.).is_none() && o.rail(1.).is_some());
        o.economy = true;
        assert!(o.rail(1.).is_none());
    }
}
