//! Offline fixtures for --render only. No shell, desktop or external assets.
use super::*;

pub(super) fn landscape(w: u32, h: u32, light: bool) -> Rc<Bitmap> {
    let mut px = Vec::with_capacity((4 * w * h) as usize);
    let ramp = |t: f32| {
        let v = t.clamp(0., 1.);
        v * v * (3. - 2. * v)
    };
    let pair = |a, b| rgb(if light { b } else { a });
    for y in 0..h {
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let y = if h * 3 < w { 0.6 + 0.38 * v } else { v };
            let t = 0.25 + 0.2 * (u * 5. + 0.7).cos() + 0.26 * u;
            let d = y - t;
            let mut c = pair(0x0d3081, 0x6da4ef).mix(pair(0x7371ec, 0xdbddff), ramp(u + 0.12 * y));
            c = c.mix(pair(0xff9d94, 0xffccb9), ramp(1.04 - (u - 0.93).hypot(y - 0.23) * 1.6));
            c = c.mix(pair(0x789afa, 0xfef5e5), ramp(1. + d * 4.) * 0.68);
            let line = pair(0x331e77, 0x92b7ff).mix(pair(0xff766e, 0xffb299), ramp(u * 1.35));
            c = c.mix(line, ramp(0.5 + 70. * d));
            let d = y - (0.60 + 0.35 * (u * 4.4 - 0.70).cos() - 0.15 * u);
            c = c.mix(pair(0xd171e9, 0xffebfb), ramp(1. - d.abs() * 7.) * 0.82);
            let ocean = pair(0x071847, 0x537de5).mix(pair(0x286cf1, 0x9fe0ff), ramp(0.07 + u * 1.65)).mix(pair(0x24165e, 0x8977ea), ramp(d * 1.75));
            c = c.mix(ocean, ramp(0.5 + 54. * d));
            let d = y - (0.65 + 0.38 * (u * 4.9 - 2.67).cos() + 0.07 * u);
            c = c.mix(pair(0x54f1f8, 0xfffdff), ramp(1. - d.abs() * 4.) * (1. - ramp(u * 1.5)) * 0.88);
            let blue = pair(0x085fc7, 0x74cfff).mix(pair(0x25135b, 0x5d84ec), ramp(u * 1.5));
            let bottom = blue.mix(pair(0x762d91, 0xf7a4be), ramp((u - 0.65) * 2.8));
            c = c.mix(bottom, ramp(0.5 + d * 60.));
            c = c.mix(pair(0x071336, 0xafdeff), ramp(d * 1.4) * 0.77);
            if h * 3 < w {
                // A high-frequency fold and a dark one cross the rim of the
                // bar. Both are part of the background, including in flat mode.
                let a = v - 0.48 - 0.45 * (u * 11.8 - 0.8).cos();
                let b = a - 0.12 - 0.14 * (u * 10.).sin();
                c = c.mix(pair(0x161441, 0x5987dc), ramp(0.45 + 5.0 * a) * 0.46);
                c = c.mix(pair(0x42caff, 0xabfeff).mix(pair(0xff97bc, 0xfffbde), ramp(u)), ramp(1. - a.abs() * 7.) * 0.86);
                c = c.mix(pair(0x5953e0, 0xffc7fd), ramp(1. - b.abs() * 4.) * 0.60);
            }
            px.extend([(255. * c.b) as u8, (255. * c.g) as u8, (255. * c.r) as u8, 255]);
        }
    }
    Bitmap::new(w, h, px)
}

/// Sample shortcuts. Normal launches use the actual icons from the shell.
pub(super) fn samples(gfx: &Rasterizer, st: &State) -> Result<()> {
    let white = Color::WHITE;
    for (n, app) in st.apps.iter().enumerate() {
        let px = gfx.offscreen(96, 96, 3., |p| {
            let tile = |a, b| p.fill_gradient(rect(1., 1., 30., 30.), 7.8, &[(0., rgb(a)), (1., rgb(b))], false);
            let line = |x, y, l, t, c| p.segment((x, y), (l, t), 2.1, c);
            match n {
                0 => {
                    p.fill(rect(1., 4., 14., 14.), 3.6, rgb(0xffae19));
                    p.fill_gradient(rect(1., 7., 30., 21.), 3.5, &[(0., rgb(0xffbc28)), (1., rgb(0xff9812))], false);
                    p.fill(rect(3., 10., 26., 10.), 2., white);
                    p.fill_gradient(rect(1., 12., 30., 16.), 3., &[(0., rgb(0xffec8d)), (1., rgb(0xffc044))], false);
                    p.fill(rect(10., 22., 12., 3.), 1.4, rgb(0xd1891f));
                }
                1 => {
                    tile(0x8be2f9, 0x2380dd);
                    p.fill(rect(6., 6., 20., 21.), 2.5, white);
                    for i in [9., 16., 23.] {
                        line(i, 4., i, 8., rgb(0x304774));
                    }
                    for i in [13., 17.5, 22.] {
                        line(10., i, if i == 22. { 16. } else { 22. }, i, rgb(0x86bbdb));
                    }
                }
                2 => {
                    tile(0x97a3ba, 0x354664);
                    p.fill(rect(6., 5., 20., 6.), 1.6, rgb(0xe4f6ff));
                    for x in [9., 16., 23.] {
                        for y in [16., 23.] {
                            p.circle(x, y, 2.7, if x == 23. { rgb(0xffae32) } else { white });
                        }
                    }
                }
                3 => {
                    tile(0xffffff, 0xe9e8ff);
                    for (i, col) in [0xf45262, 0xff8319, 0xffcf45, 0x44c793, 0x18b7e1, 0x6773fd, 0x9256de, 0xef4e99].into_iter().enumerate() {
                        let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                        p.circle(16. + s * 7.7, 16. - c * 7.7, 4.35, rgb(col).alpha(0.87));
                    }
                }
                4 => {
                    tile(0x42495d, 0x11151e);
                    line(7., 10., 13., 16., white);
                    line(13., 16., 7., 22., white);
                    line(16., 22., 24., 22., rgb(0x61e8d1));
                }
                5 => {
                    tile(0x2adccc, 0x3063fd);
                    p.arc(16., 16., 10.4, 1.7, 0., 1., white);
                    line(10., 22., 22., 10., white);
                    p.circle(16., 16., 2.8, white);
                    p.circle(22., 10., 2., rgb(0xffb38a));
                }
                6 => {
                    tile(0xffde5d, 0xff9d00);
                    for y in [10., 16., 22.] {
                        line(8., y, 23., y, white);
                    }
                }
                _ => {
                    tile(0x9eaccb, 0x586783);
                    p.arc(16., 16., 8., 3., 0., 1., white);
                    p.circle(16., 16., 3., white);
                }
            }
        })?;
        st.icons.borrow_mut().insert(app.id.clone(), Some(Bitmap::new(96, 96, px)));
    }
    Ok(())
}

/// Lower portion of a fictitious full-width web page. No web view or network.
pub(super) fn browser(gfx: &Rasterizer, w: f32, h: f32, light: bool) -> Result<Rc<Bitmap>> {
    use smooth_compose::{Align, TextStyle};
    let scene = landscape(w as u32, h as u32, light);
    let bytes = gfx.offscreen(w as u32, h as u32, 1., |p| {
        let ink = if light { rgb(0x1d2541) } else { rgb(0xfafaff) };
        let text = |s, x, y, sz, weight, col| p.text(s, rect(x, y, 660., sz * 1.6), TextStyle { size: sz, weight, align: Align::Left, color: col, wrap: false });
        p.fill(p.area(), 0., if light { rgb(0xf8f8fd) } else { rgb(0x0d1020) });
        text("Студия цвета", 64., 21., 19., 650, ink);
        text("Коллекции       Палитры       Избранное", 1015., 24., 15., 500, ink.alpha(0.79));
        p.fill(rect(0., 75., w, 1.), 0., ink.alpha(0.14));
        text("Оттенки заката", 64., 94., 32., 650, ink);
        text("Декабрь    /    06", 1254., 113., 14., 500, ink.alpha(0.72));
        p.image(&scene, rect(64., 174., 820., 345.), 23., 1.);
        for (i, (a, b, title)) in [(0xd176a0, 0xe39c7c, "Коралл"), (0x4c62b4, 0x252544, "Сумерки"), (0x6ab8dc, 0x4f50ac, "Озеро")].iter().enumerate() {
            let x = 905. + i as f32 * 162.;
            p.fill_gradient(rect(x, 174., 147., 345.), 22., &[(0., rgb(*a)), (1., rgb(*b))], false);
            text(title, x + 16., 190., 15., 650, Color::WHITE);
        }
    })?;
    Ok(Bitmap::new(w as u32, h as u32, bytes))
}

/// Relative aperture and opacity for --render motion. The end keyframe
/// is followed by 0.64 seconds of rest. Opacity is a reference approximation.
pub(super) fn phase(ms: u32) -> (f32, f32, f32) {
    let m = smooth_motion::Motion::default();
    let t = ms as f32 / 1000.;
    if ms < 900 {
        let q = (t / (m.popover().as_secs_f32() * 0.6)).min(1.);
        let s = m.unfold().unwrap();
        (s.sample(0., 0., 1., t).0, s.wider().sample(0., 0., 1., t).0, 1. - 0.84 * (1. - q).powi(3))
    } else {
        let d = m.close().as_secs_f32();
        let k = ((t - 0.9) / d).clamp(0., 1.);
        let f = smooth_motion::Spring::new(6.6 / d, 1.).sample(1., 0., 0., k * d).0;
        (f, f, 1. - k * k)
    }
}

/// Fixed composer at the end of a synthetic page, in the same position as
/// many chat and document editors. The fixture never reads browser content.
pub(super) fn chat(gfx: &Rasterizer, w: f32, h: f32, free: f32, bottom: bool, light: bool) -> Result<Rc<Bitmap>> {
    use smooth_compose::{Align, TextStyle};
    let top = if bottom { 0. } else { free };
    let end = if bottom { h - free } else { h };
    let bytes = gfx.offscreen(w as u32, h as u32, 1., |p| {
        let ink = if light { rgb(0x12131a) } else { rgb(0xfafafa) };
        let text = |s, x, y, sz, weight, col| p.text(s, rect(x, y, 900., sz * 1.6), TextStyle { size: sz, weight, align: Align::Left, color: col, wrap: false });
        p.fill(p.area(), 0., if light { rgb(0xffffff) } else { rgb(0x09090b) });
        let x = (w - 904.) / 2.;
        let right = w - x;
        text("Маршрут на выходные", x, top + 22., 21., 600, ink);
        text("Утром можно пройти по набережной, а после обеда заглянуть в музей.", x, top + 63., 17., 400, ink.alpha(0.89));
        text("До смотровой площадки оттуда около двадцати минут пешком.", x, top + 95., 17., 400, ink.alpha(0.89));
        let y = end - 135.;
        let box_ = rect(x, y, 904., 116.);
        p.fill(box_, 28., if light { rgb(0xf4f5f8) } else { rgb(0x1d1d20) });
        p.stroke(box_, 28., 1., ink.alpha(0.09));
        text("Добавь остановку у маяка", x + 22., y + 15., 17., 400, ink);
        let cy = y + 84.;
        let line = |a, b| p.segment(a, b, 1.8, ink);
        line((x + 22., cy), (x + 40., cy));
        line((x + 31., cy - 9.), (x + 31., cy + 9.));
        text("Прикрепить файл", x + 54., cy - 11., 14., 500, ink.alpha(0.72));
        let ax = right - 35.;
        p.fill(rect(ax - 20., cy - 20., 40., 40.), 20., rgb(0x774dcc));
        for pt in [(ax, cy + 10.), (ax - 8., cy - 1.), (ax + 8., cy - 1.)] {
            p.segment((ax, cy - 9.), pt, 2., Color::WHITE);
        }
    })?;
    Ok(Bitmap::new(w as u32, h as u32, bytes))
}
