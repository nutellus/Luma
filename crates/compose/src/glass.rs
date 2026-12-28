//! A piece of glass: backdrop, tint, rim, shadow and content that all follow one shape.
//!
//! The shape is five numbers in one property set. Springs run on those numbers inside the
//! compositor, and everything else is an expression of them, so no part can lag behind another.
use crate::effect::Effect;
use crate::gfx::Gfx;
use crate::Bitmap;
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::optics::{Optics, Wallpaper};
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{IReference, PropertyValue, TimeSpan};
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub fn ui_color(c: Color) -> windows::UI::Color {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    windows::UI::Color { A: q(c.a), R: q(c.r), G: q(c.g), B: q(c.b) }
}
pub fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}
pub fn span(d: Duration) -> TimeSpan {
    TimeSpan { Duration: (d.as_nanos() / 100) as i64 }
}

/// How the glass is made; shared by all pieces on one screen.
#[derive(Clone)]
pub enum Backdrop {
    /// What is behind the window, blurred live by the compositor.
    Live,
    /// The wallpaper, blurred once. Placed at the origin of the overlay.
    Wallpaper(CompositionBrush, Rc<Bitmap>),
    Solid,
}

/// One set of shaders and alpha ramps per monitor, independent of the width
/// of the bar. Windows owns the live input. No frame ever reaches the CPU.
struct Facet {
    brush: CompositionMaskBrush,
    offset: HSTRING,
    size: HSTRING,
}

impl Facet {
    fn build(gfx: &Rc<Gfx>, o: Optics, scale: f32) -> Result<Vec<Self>> {
        let Some(rail) = o.rail(scale) else { return Ok(Vec::new()) };
        let c = &gfx.compositor;
        let behind = c.CreateHostBackdropBrush()?;
        let mut out = Vec::with_capacity(4);
        let (pad, band, n) = (rail.pad, rail.band, rail.extent());
        for (horizontal, far) in [(true, false), (true, true), (false, false), (false, true)] {
            let src = CompositionEffectSourceParameter::Create(h!("scene"))?;
            let mut effect = Effect::refract(src.cast()?, rail.matrix(horizontal, far));
            if (o.saturation - 1.).abs() > 0.01 {
                effect = Effect::saturation(effect.cast()?, o.saturation);
            }
            let filtered = c.CreateEffectFactory(&effect)?.CreateBrush()?;
            filtered.SetSourceParameter(h!("scene"), &behind)?;
            let (w, h, bytes) = rail.mask(horizontal, far);
            let alpha = texture(gfx, w, h, &bytes)?;
            let brush = c.CreateMaskBrush()?;
            brush.SetSource(&filtered)?;
            brush.SetMask(&alpha)?;
            let (x, y) = ("g.px - g.w * g.ax", "g.py - g.h * g.ay");
            let (offset, size) = match (horizontal, far) {
                (true, false) => (format!("Vector3({x}, {y} - {pad}, 0)"), format!("Vector2(g.w, {n})")),
                (true, true) => (format!("Vector3({x}, {y} + g.h - {band}, 0)"), format!("Vector2(g.w, {n})")),
                (false, false) => (format!("Vector3({x} - {pad}, {y}, 0)"), format!("Vector2({n}, g.h)")),
                (false, true) => (format!("Vector3({x} + g.w - {band}, {y}, 0)"), format!("Vector2({n}, g.h)")),
            };
            out.push(Self { brush, offset: offset.into(), size: size.into() });
        }
        Ok(out)
    }
}
type ArcCache = Vec<(u32, Rc<Vec<Facet>>)>;
struct Lighting {
    arcs: RefCell<ArcCache>,
    trail: Option<SpringScalarNaturalMotionAnimation>,
    facets: Vec<Facet>,
    bevels: RefCell<Vec<(u32, CompositionNineGridBrush)>>,
    optics: Optics,
    dark: bool,
    scale: f32,
    glow: Option<CompositionSurfaceBrush>,
    gleam: Option<CompositionSurfaceBrush>,
}
impl Lighting {
    fn new(gfx: &Rc<Gfx>, o: Optics, scale: f32, dark: bool, live: bool) -> Result<Self> {
        let glow = if o.follow && o.highlights > 0. { Some(texture(gfx, 80, 80, &o.glow(80))?) } else { None };
        let gleam = if glow.is_some() { Some(texture(gfx, 256, 64, &o.gleam(256, 64))?) } else { None };
        // Preserve the native blur if a compositor refuses the transform graph.
        let facets = if live { Facet::build(gfx, o, scale).unwrap_or_default() } else { Vec::new() };
        let trail = if gleam.is_some() {
            let spring = gfx.compositor.CreateSpringScalarAnimation()?;
            spring.SetDampingRatio(0.98)?;
            spring.SetPeriod(span(Spring::new(57., 0.98).period()))?;
            Some(spring)
        } else {
            None
        };
        Ok(Self { trail, arcs: RefCell::new(Vec::new()), bevels: RefCell::new(Vec::new()), optics: o, scale, dark, glow, gleam, facets })
    }
    /// Four small patches, shared by every matching radius on this monitor.
    /// No bitmap scales with the width of the monitor. No desktop read-back.
    fn curves(&self, gfx: &Rc<Gfx>, radius: f32) -> Result<Rc<Vec<Facet>>> {
        let key = (radius * 8.).round() as u32;
        let mut cache = self.arcs.borrow_mut();
        if let Some((_, v)) = cache.iter().find(|p| p.0 == key) {
            return Ok(v.clone());
        }
        let mut items = Vec::with_capacity(4);
        if let Some(corner) = self.optics.corner(self.scale, key as f32 / 8.) {
            let c = &gfx.compositor;
            let source = c.CreateHostBackdropBrush()?;
            let n = corner.extent;
            let r = corner.radius;
            for (right, bottom) in [(false, false), (true, false), (false, true), (true, true)] {
                let pin = CompositionEffectSourceParameter::Create(h!("scene"))?;
                let mut fx = Effect::refract(pin.cast()?, corner.matrix(right, bottom));
                if (self.optics.saturation - 1.).abs() > 0.01 {
                    fx = Effect::saturation(fx.cast()?, self.optics.saturation);
                }
                let src = c.CreateEffectFactory(&fx)?.CreateBrush()?;
                src.SetSourceParameter(h!("scene"), &source)?;
                let mask = texture(gfx, n, n, &corner.mask(right, bottom))?;
                let brush = c.CreateMaskBrush()?;
                brush.SetMask(&mask)?;
                brush.SetSource(&src)?;
                let x = if right { format!("g.w - {r}") } else { format!("{r} - {n}") };
                let y = if bottom { format!("g.h - {r}") } else { format!("{r} - {n}") };
                let offset = format!("Vector3(g.px - g.w*g.ax + {x}, g.py - g.h*g.ay + {y}, 0)");
                items.push(Facet { brush, offset: offset.into(), size: format!("Vector2({n}, {n})").into() });
            }
        }
        let items = Rc::new(items);
        if cache.len() >= 8 {
            cache.remove(0);
        }
        cache.push((key, items.clone()));
        Ok(items)
    }
    /// Match the physical radius to 1/8 pixel instead of choosing one of eight
    /// fixed circles. Only the target needs a tile during a spring transition.
    fn bevel(&self, gfx: &Rc<Gfx>, radius: f32) -> Result<CompositionNineGridBrush> {
        let key = (radius.clamp(1., 256.) * 8.).round() as u32;
        let mut cache = self.bevels.borrow_mut();
        if let Some((_, tile)) = cache.iter().find(|p| p.0 == key) {
            return Ok(tile.clone());
        }
        let r = key as f32 / 8.;
        let inset = r.ceil();
        let n = 2 * inset as u32 + 2;
        let tile = gfx.compositor.CreateNineGridBrush()?;
        tile.SetInsets(inset)?;
        let px = self.optics.bevel(n, n, r, self.scale, self.dark);
        tile.SetSource(&texture(gfx, n, n, &px)?)?;
        if cache.len() >= 16 {
            cache.remove(0);
        }
        cache.push((key, tile.clone()));
        Ok(tile)
    }
}
fn texture(gfx: &Rc<Gfx>, w: u32, h: u32, px: &[u8]) -> Result<CompositionSurfaceBrush> {
    let layer = gfx.layer()?;
    layer.paint(w as f32, h as f32, 1., |p| p.raw(w, h, px))?;
    layer.stretch()?;
    layer.brush().SetBitmapInterpolationMode(CompositionBitmapInterpolationMode::Linear)?;
    Ok(layer.brush().clone())
}

struct Refractor {
    wall: Rc<Bitmap>,
    optics: Optics,
    scale: f32,
}

pub struct GlassStyle {
    pub section_fill: f32,
    optics: Optics,
    scale: f32,
    lighting: Option<Rc<Lighting>>,
    pub backdrop: Backdrop,
    pub shadow: CompositionNineGridBrush,
    pub shadow_reach: f32,
}

impl GlassStyle {
    pub fn new(gfx: &Rc<Gfx>, backdrop: Backdrop, scale: f32, strength: f32, optics: Optics, dark: bool) -> Result<GlassStyle> {
        let (reach, corner) = ((29.0 * scale).round(), (22.0 * scale).round());
        let inset = reach + corner;
        let n = (inset * 2.0) as u32 + 2;
        let px = shadow_pixels(n, reach, corner, strength);
        let layer = gfx.layer()?;
        layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
        layer.stretch()?;
        let nine = gfx.compositor.CreateNineGridBrush()?;
        nine.SetInsets(inset)?;
        nine.SetSource(layer.brush())?;
        let lighting = if optics.liquid && !matches!(backdrop, Backdrop::Solid) { Lighting::new(gfx, optics, scale, dark, matches!(backdrop, Backdrop::Live)).ok().map(Rc::new) } else { None };
        Ok(GlassStyle { section_fill: 1., backdrop, optics, scale, lighting, shadow: nine, shadow_reach: reach })
    }
}

fn shadow_pixels(n: u32, reach: f32, corner: f32, strength: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            // A wide soft fall-off plus a tight contact shadow.
            let soft = (1.0 - (d / reach + 0.12).clamp(0.0, 1.0)).powi(3) * 0.34;
            let tight = (1.0 - (d / (reach * 0.22)).clamp(0.0, 1.0)).powi(2) * 0.21;
            let a = ((soft + tight) * strength).clamp(0.0, 1.0);
            out.extend_from_slice(&[0, 0, 0, (a * 255.0).round() as u8]);
        }
    }
    out
}

/// Where a piece of glass is, in physical pixels of its overlay. `ax`/`ay` say which point of it
/// stays put while it grows: `(0.5, 1.0)` is the middle of the bottom edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

// One set per outer piece. Inner regions never allocate or sample a backdrop.
struct Finish {
    facets: RefCell<Option<ContainerVisual>>,
    caps: RefCell<Option<ContainerVisual>>,
    backdrop: SpriteVisual,
    bevel: SpriteVisual,
    glow: SpriteVisual,
    lens: SpriteVisual,
    rim: ShapeVisual,
    shadow: SpriteVisual,
}

pub struct Glass {
    finish: Option<Box<Finish>>,
    gfx: Rc<Gfx>,
    pub root: ContainerVisual,
    props: CompositionPropertySet,
    tint: SpriteVisual,
    glow_size: Cell<Option<(f32, f32, bool)>>,
    glow_at: Cell<Option<(f32, f32)>>,
    glowing: Cell<bool>,
    lighting: RefCell<Option<Rc<Lighting>>>,
    last_radius: Cell<f32>,
    on_base: Cell<bool>,
    source: RefCell<Option<Refractor>>,
    lens_due: Cell<Option<Instant>>,
    /// Clipped to the shape; its origin is the overlay's origin.
    pub content: ContainerVisual,
    /// Not clipped; its origin is the overlay's origin too.
    pub above: ContainerVisual,
    anchor: Cell<(f32, f32)>,
    values: RefCell<[Animated; 5]>,
    fold: Cell<Option<Rect>>,
    visible: Cell<bool>,
    pressed: Cell<bool>,
    lifted: Cell<f32>,
    fade_until: Cell<Option<Instant>>,
    /// Blurs what other glass of the same window shows underneath.
    frost: RefCell<Option<SpriteVisual>>,
}

const NAMES: [&HSTRING; 5] = [h!("px"), h!("py"), h!("w"), h!("h"), h!("r")];

impl Glass {
    pub fn new(gfx: &Rc<Gfx>, overlay: (f32, f32), section: bool) -> Result<Glass> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        for n in NAMES.iter().chain(&[h!("ax"), h!("ay")]) {
            props.InsertScalar(n, 0.0)?;
        }
        let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &props)?;
            Ok(x)
        };
        const POS: &str = "Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay)";
        let pos2 = expr(&HSTRING::from(POS))?;
        let pos3 = expr(&HSTRING::from("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?;
        let size = expr(h!("Vector2(g.w, g.h)"))?;
        let radius = expr(h!("Vector2(Min(g.r, Min(g.w,g.h) / 2), Min(g.r, Min(g.w,g.h) / 2))"))?;

        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.StartAnimation(h!("Offset"), &pos2)?;
        geo.StartAnimation(h!("Size"), &size)?;
        geo.StartAnimation(h!("CornerRadius"), &radius)?;

        let root = c.CreateContainerVisual()?;

        let body = c.CreateContainerVisual()?;
        body.SetBorderMode(CompositionBorderMode::Soft)?;
        body.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let content = c.CreateContainerVisual()?;
        let above = c.CreateContainerVisual()?;
        let tint = c.CreateSpriteVisual()?;
        let kids = root.Children()?;
        let attach = |v: &SpriteVisual| -> Result<()> {
            v.StartAnimation(h!("Offset"), &pos3)?;
            v.StartAnimation(h!("Size"), &size)?;
            body.Children()?.InsertAtTop(v)
        };
        let finish = if section {
            attach(&tint)?;
            kids.InsertAtTop(&body)?;
            None
        } else {
            let shadow = c.CreateSpriteVisual()?;
            let backdrop = c.CreateSpriteVisual()?;
            let (lens, bevel, glow) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
            lens.SetIsVisible(false)?;
            glow.SetOpacity(0.)?;
            for v in [&backdrop, &tint, &lens, &bevel] {
                attach(v)?;
            }
            body.Children()?.InsertAtTop(&glow)?;
            let rim = c.CreateShapeVisual()?;
            rim.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
            let line = c.CreateRoundedRectangleGeometry()?;
            line.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax + 0.5, g.py - g.h * g.ay + 0.5)"))?)?;
            line.StartAnimation(h!("Size"), &expr(h!("Vector2(Max(g.w - 1, 0), Max(g.h - 1, 0))"))?)?;
            line.StartAnimation(h!("CornerRadius"), &expr(h!("Vector2(Min(g.r, g.h / 2) - 0.5, Min(g.r, g.h / 2) - 0.5)"))?)?;
            let shape = c.CreateSpriteShapeWithGeometry(&line)?;
            shape.SetStrokeThickness(0.68)?;
            rim.Shapes()?.Append(&shape)?;

            kids.InsertAtTop(&shadow)?;
            kids.InsertAtTop(&body)?;
            kids.InsertAtTop(&rim)?;
            Some(Box::new(Finish { shadow, backdrop, lens, bevel, glow, rim, facets: RefCell::new(None), caps: RefCell::new(None) }))
        };
        body.Children()?.InsertAtTop(&content)?;
        kids.InsertAtTop(&above)?;
        root.SetIsVisible(false)?;
        Ok(Glass {
            finish,
            gfx: gfx.clone(),
            root,
            props,
            tint,
            glow_size: Cell::new(None),
            glow_at: Cell::new(None),
            glowing: Cell::new(false),
            lighting: RefCell::new(None),
            last_radius: Cell::new(-1.),
            on_base: Cell::new(false),
            source: RefCell::new(None),
            lens_due: Cell::new(None),
            content,
            above,
            anchor: Cell::new((0.0, 0.0)),
            values: RefCell::new([Animated::new(0.0); 5]),
            fold: Cell::new(None),
            visible: Cell::new(false),
            pressed: Cell::new(false),
            lifted: Cell::new(0.0),
            fade_until: Cell::new(None),
            frost: RefCell::new(None),
        })
    }

    /// For glass that lies on other glass. The live backdrop only knows what is behind the window, so
    /// without this the text underneath would shine through. Call it before `style`.
    pub fn over(&self) -> Result<()> {
        let Some(fx) = self.finish.as_ref() else { return Ok(()) };
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        fx.backdrop.Parent()?.Children()?.InsertAbove(&v, &fx.backdrop)?;
        self.frost.replace(Some(v));
        Ok(())
    }
    /// A formula in which `g` is the shape.
    fn expr(&self, e: &HSTRING) -> Result<ExpressionAnimation> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        Ok(x)
    }

    pub fn section(&self) -> bool {
        self.finish.is_none()
    }
    /// Only the four narrow margins are resampled. Their size/position
    /// expressions follow the same spring as the rounded clip in the parent.
    fn apply_facets(&self, fx: &Finish, lighting: Option<&Lighting>) -> Result<()> {
        fx.caps.take();
        if let Some(old) = fx.facets.take() {
            fx.backdrop.Parent()?.Children()?.Remove(&old)?;
        }
        let Some(l) = lighting.filter(|l| !l.facets.is_empty()) else { return Ok(()) };
        let group = self.gfx.compositor.CreateContainerVisual()?;
        for f in &l.facets {
            let v = self.gfx.compositor.CreateSpriteVisual()?;
            v.SetBrush(&f.brush)?;
            v.StartAnimation(h!("Offset"), &self.expr(&f.offset)?)?;
            v.StartAnimation(h!("Size"), &self.expr(&f.size)?)?;
            group.Children()?.InsertAtTop(&v)?;
        }
        fx.backdrop.Parent()?.Children()?.InsertAbove(&group, &self.tint)?;
        fx.facets.replace(Some(group));
        Ok(())
    }
    pub fn style(&self, s: &GlassStyle, p: &Palette) -> Result<()> {
        let c = &self.gfx.compositor;
        let Some(fx) = self.finish.as_ref() else {
            let paint = p.section();
            return self.tint.SetBrush(&c.CreateColorBrushWithColor(ui_color(paint.alpha(paint.a * s.section_fill)))?);
        };
        match &s.backdrop {
            Backdrop::Live => {
                if let Ok(behind) = c.CreateHostBackdropBrush() {
                    let filtered = || -> Result<CompositionEffectBrush> {
                        let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
                        let mut fx = Effect::saturation(src.cast::<IGraphicsEffectSource>()?, s.optics.saturation);
                        // HostBackdrop is already blurred. Leave the default path at one pass.
                        if s.optics.frost > 6 {
                            fx = Effect::blur(fx.cast()?, (s.optics.frost - 6) as f32 * s.scale * 0.85);
                        }
                        let brush = c.CreateEffectFactory(&fx)?.CreateBrush()?;
                        brush.SetSourceParameter(h!("behind"), &behind)?;
                        Ok(brush)
                    };
                    if let Ok(brush) = filtered() {
                        fx.backdrop.SetBrush(&brush)?
                    } else {
                        fx.backdrop.SetBrush(&behind)?
                    }
                } else {
                    fx.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?;
                }
            }
            Backdrop::Wallpaper(b, _) => fx.backdrop.SetBrush(b)?,
            Backdrop::Solid => fx.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?,
        }
        if let Some(f) = &*self.frost.borrow() {
            let live = matches!(s.backdrop, Backdrop::Live);
            if live {
                let src = CompositionEffectSourceParameter::Create(h!("below"))?;
                let brush = c.CreateEffectFactory(&Effect::blur(src.cast::<IGraphicsEffectSource>()?, s.shadow_reach * 0.6))?.CreateBrush()?;
                brush.SetSourceParameter(h!("below"), &c.CreateBackdropBrush()?)?;
                f.SetBrush(&brush)?;
            }
            f.SetIsVisible(live)?;
        }
        // The wallpaper is drawn as if the sprite were the whole screen.
        let expr = |e: &HSTRING| self.expr(e);
        if let Backdrop::Wallpaper(..) = s.backdrop {
            fx.backdrop.StopAnimation(h!("Offset"))?;
            fx.backdrop.StopAnimation(h!("Size"))?;
            fx.backdrop.SetOffset(Vector3::default())?;
            fx.backdrop.SetSize(fx.rim.Size()?)?;
        } else {
            fx.backdrop.StartAnimation(h!("Offset"), &expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            fx.backdrop.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h)"))?)?;
        }
        let _ = self.apply_facets(fx, s.lighting.as_deref());
        self.base_source(self.on_base.get())?;
        self.lighting.replace(s.lighting.clone());
        self.last_radius.set(-1.);
        self.rails(self.target().radius)?;
        self.glow_size.set(None);
        self.glowing.set(false);
        fade(&fx.glow, None, 0., Duration::ZERO, Duration::ZERO)?;
        self.sync_glow(self.target().rect.h)?;
        self.source.replace(match &s.backdrop {
            Backdrop::Wallpaper(_, wall) if s.optics.liquid && !s.optics.economy && s.optics.depth > 0. => Some(Refractor { wall: wall.clone(), optics: s.optics, scale: s.scale }),
            _ => None,
        });
        fx.lens.SetBrush(None::<&CompositionBrush>)?;
        self.defer_lens(false)?;
        let tint = c.CreateLinearGradientBrush()?;
        tint.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        tint.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        let mut optics = s.optics;
        optics.liquid = s.lighting.is_some();
        for (at, color) in optics.tint(p) {
            tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(color))?)?;
        }
        self.tint.SetBrush(&tint)?;

        fx.rim.SetIsVisible(!optics.liquid)?;
        let rim = c.CreateLinearGradientBrush()?;
        rim.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        let lit = s.lighting.is_some();
        rim.SetEndPoint(Vector2 { X: if lit { 0.28 } else { 0.0 }, Y: 1.0 })?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.rim))?)?;
        if lit {
            for (at, strength) in [(0.36, 0.42), (0.69, 0.16), (0.94, 0.55), (1., 0.9)] {
                rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(p.rim.alpha(p.rim.a * strength)))?)?;
            }
        } else {
            rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.rim.alpha(p.rim.a * 0.3)))?)?;
        }
        fx.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?.SetStrokeBrush(&rim)?;

        fx.shadow.SetBrush(&s.shadow)?;
        let r = s.shadow_reach;
        fx.shadow.StartAnimation(h!("Offset"), &expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax - {r}, g.py - g.h * g.ay - {r} + {}, 0)", (r * 0.18).round())))?)?;
        fx.shadow.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(g.w + {}, g.h + {})", r * 2.0, r * 2.0)))?)
    }

    fn caps(&self, fx: &Finish, l: &Lighting, r: f32) -> Result<()> {
        let owner = fx.facets.borrow();
        let Some(parent) = owner.as_ref() else { return Ok(()) };
        if let Some(old) = fx.caps.take() {
            parent.Children()?.Remove(&old)?;
        }
        if !l.optics.corners || r < 4. {
            return Ok(());
        }
        let patches = l.curves(&self.gfx, r)?;
        if patches.is_empty() {
            return Ok(());
        }
        let c = &self.gfx.compositor;
        let group = c.CreateContainerVisual()?;
        for patch in patches.iter() {
            let v = c.CreateSpriteVisual()?;
            v.SetBrush(&patch.brush)?;
            v.StartAnimation(h!("Offset"), &self.expr(&patch.offset)?)?;
            v.StartAnimation(h!("Size"), &self.expr(&patch.size)?)?;
            group.Children()?.InsertAtTop(&v)?;
        }
        parent.Children()?.InsertAtTop(&group)?;
        fx.caps.replace(Some(group));
        Ok(())
    }
    fn rails(&self, r: f32) -> Result<()> {
        let Some(fx) = self.finish.as_ref() else { return Ok(()) };
        if self.last_radius.replace(r) == r {
            return Ok(());
        }
        let style = self.lighting.borrow();
        if let Some(l) = style.as_ref().filter(|_| r > 0.) {
            // Optional curved sampling may be unavailable on older composition backends.
            let _ = self.caps(fx, l, r);
            if let Ok(tile) = l.bevel(&self.gfx, r) {
                return fx.bevel.SetBrush(&tile);
            }
            fx.rim.SetIsVisible(true)?;
        }
        fx.bevel.SetBrush(None::<&CompositionBrush>)
    }

    /// The filled lane below an ordinary maximized application is not the
    /// desktop. Let its own colour shine through instead of the wallpaper.
    pub fn on_base(&self, on: bool) -> Result<()> {
        if self.on_base.replace(on) != on {
            self.base_source(on)?;
            if !on {
                self.defer_lens(false)?;
            }
        }
        Ok(())
    }
    fn base_source(&self, on: bool) -> Result<()> {
        if let Some(fx) = self.finish.as_ref() {
            fx.backdrop.SetIsVisible(!on)?;
            fx.shadow.SetOpacity(if on { 0.22 } else { 1. })?;
            if on {
                fx.lens.SetIsVisible(false)?;
            }
            if let Some(g) = fx.facets.borrow().as_ref() {
                g.SetIsVisible(!on)?;
            }
        }
        Ok(())
    }

    fn sync_glow(&self, height: f32) -> Result<()> {
        let Some(fx) = self.finish.as_ref() else { return Ok(()) };
        let lighting = self.lighting.borrow();
        if let Some(l) = lighting.as_ref().filter(|l| l.glow.is_some()) {
            let edge = height > 0. && height <= 84. * l.scale;
            let (w, h, brush) = if edge { (height * 4., height, l.gleam.as_ref()) } else { (238. * l.scale, 104. * l.scale, l.glow.as_ref()) };
            if self.glow_size.get() != Some((w, h, edge)) {
                fx.glow.SetSize(Vector2 { X: w, Y: h })?;
                if let Some(brush) = brush {
                    fx.glow.SetBrush(brush)?;
                }
                self.glow_size.set(Some((w, h, edge)));
            }
        } else {
            fx.glow.SetBrush(None::<&CompositionBrush>)?;
        }
        Ok(())
    }

    pub fn light(&self, point: Option<(f32, f32)>) -> Result<()> {
        let Some(fx) = self.finish.as_ref() else { return Ok(()) };
        let Some((w, h, edge)) = self.glow_size.get() else { return Ok(()) };
        if let Some((x, y)) = point {
            let tx = x - w / 2.;
            let ty = if edge { self.target().rect.y } else { y - h / 2. };
            let last = self.glow_at.replace(Some((tx, ty)));
            let style = self.lighting.borrow();
            if let Some(spring) = style.as_ref().and_then(|l| l.trail.as_ref()).filter(|_| last.is_some_and(|p| p.1 == ty) && edge && self.glowing.get()) {
                if last != Some((tx, ty)) {
                    spring.SetFinalValue(&single(tx)?)?;
                    fx.glow.StartAnimation(h!("Offset.X"), spring)?;
                }
            } else {
                if edge {
                    fx.glow.StopAnimation(h!("Offset.X"))?;
                }
                fx.glow.SetOffset(Vector3 { X: tx, Y: ty, Z: 0. })?;
            }
        }
        let on = point.is_some();
        if self.glowing.replace(on) != on {
            fade(&fx.glow, None, if on { 1. } else { 0. }, Duration::from_millis(if on { 75 } else { 135 }), Duration::ZERO)?;
        }
        Ok(())
    }

    // One deadline per surface. Coalesce successive window moves without sampling frames.
    fn defer_lens(&self, animated: bool) -> Result<()> {
        let Some(fx) = self.finish.as_ref() else { return Ok(()) };
        if self.lens_due.get().is_none() {
            fx.lens.SetIsVisible(false)?;
        }
        self.lens_due.set(self.source.borrow().as_ref().map(|_| Instant::now() + Duration::from_millis(if animated { 172 } else { 36 })));
        Ok(())
    }
    fn update_lens(&self) -> Result<()> {
        let Some(fx) = self.finish.as_ref() else { return Ok(()) };
        if self.on_base.get() {
            return Ok(());
        }
        let source = self.source.borrow();
        let Some(src) = source.as_ref() else { return Ok(()) };
        let size = fx.rim.Size()?;
        let wallpaper = Wallpaper { bgra: &src.wall.bgra, size: (src.wall.w, src.wall.h), screen: (size.X, size.Y) };
        let target = self.target();
        if let Some((w, h, px)) = src.optics.lens(wallpaper, target.rect, target.radius, src.scale) {
            fx.lens.SetBrush(&texture(&self.gfx, w, h, &px)?)?;
            fx.lens.SetIsVisible(true)?;
            fade(&fx.lens, Some(0.), 1., if src.optics.follow { Duration::from_millis(86) } else { Duration::ZERO }, Duration::ZERO)?;
        }
        Ok(())
    }

    pub fn resize_overlay(&self, w: f32, h: f32) -> Result<()> {
        let s = Vector2 { X: w, Y: h };
        if let Some(fx) = self.finish.as_ref() {
            fx.rim.SetSize(s)?;
        }
        self.content.Parent()?.cast::<Visual>()?.SetSize(s)
    }

    /// Tie content of size `w`×`h` to the resting point: while the glass grows from its bottom
    /// edge the content stays on that edge and is only uncovered.
    pub fn pin(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax, g.py - {h} * g.ay, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    fn numbers(&self, s: Shape) -> [f32; 5] {
        let (ax, ay) = self.anchor.get();
        [s.rect.x + s.rect.w * ax, s.rect.y + s.rect.h * ay, s.rect.w, s.rect.h, s.radius]
    }

    /// Change the resting point without moving anything.
    pub fn set_anchor(&self, ax: f32, ay: f32) -> Result<()> {
        if self.anchor.get() == (ax, ay) {
            return Ok(());
        }
        let now = Instant::now();
        let shape = self.shape(now);
        self.anchor.set((ax, ay));
        self.props.InsertScalar(h!("ax"), ax)?;
        self.props.InsertScalar(h!("ay"), ay)?;
        self.move_to(shape, None)
    }

    /// Head for a shape. `None` jumps there.
    pub fn move_to(&self, s: Shape, spring: Option<Spring>) -> Result<()> {
        self.morph(s, spring, false)
    }
    fn morph(&self, s: Shape, spring: Option<Spring>, opening: bool) -> Result<()> {
        let now = Instant::now();
        self.rails(s.radius)?;
        if self.glow_size.get().is_some() && self.target().rect.h != s.rect.h {
            self.sync_glow(s.rect.h)?;
        }
        if self.source.borrow().is_some() && self.target() != s {
            self.defer_lens(spring.is_some())?;
        }
        let target = self.numbers(s);
        let mut vals = self.values.borrow_mut();
        for (i, a) in vals.iter_mut().enumerate() {
            if a.target() == target[i] && (spring.is_some() || a.settled(now)) {
                continue;
            }
            let curve = if opening && i == 2 { spring.map(Spring::wider) } else { spring };
            drive(&self.gfx.compositor, &self.props, NAMES[i], a, target[i], curve, now)?;
        }
        Ok(())
    }
    /// Where it is on screen right now.
    pub fn shape(&self, now: Instant) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].value(now));
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn target(&self) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].target());
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.borrow().iter().all(|v| v.settled(now))
    }
    pub fn visible(&self) -> bool {
        self.visible.get()
    }
    pub fn show(&self) -> Result<()> {
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, None, 1.0, Duration::ZERO, Duration::ZERO)?;
        scale(&self.root, None, 1.0, None, Duration::ZERO)
    }
    pub fn hide(&self) -> Result<()> {
        self.light(None)?;
        self.visible.set(false);
        self.fade_until.set(None);
        self.root.SetIsVisible(false)
    }
    /// Give way a little under the finger.
    pub fn press(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        scale(
            &self.root,
            None,
            if down {
                if self.section() {
                    0.977
                } else {
                    0.968
                }
            } else {
                1.0
            },
            on,
            Duration::ZERO,
        )
    }
    /// Rise towards the pointer by `dy` pixels; 0 to lie down again.
    pub fn lift(&self, dy: f32, on: Option<Spring>) -> Result<()> {
        if self.lifted.replace(dy) == dy {
            return Ok(());
        }
        go(&self.root, h!("Offset.Y"), None, dy, on, Duration::ZERO)
    }
    /// The point that stays while the glass grows, for expressions about it.
    pub(crate) fn rest(&self, v: &Visual) -> Result<()> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("Vector3(g.px, g.py, 0)"))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("CenterPoint"), &x)
    }
    pub fn anchor(&self) -> (f32, f32) {
        self.anchor.get()
    }
    /// Store the origin relative to the final bounds. If the user moves or
    /// resizes a sheet, its close animation stays attached to the new rect.
    pub fn unfold(&self, seed: Rect, on: Option<Spring>, time: Duration) -> Result<()> {
        let end = self.target();
        let r = end.rect;
        let interrupted = self.leaving();
        let rel = rect((seed.x - r.x) / r.w.max(1.), (seed.y - r.y) / r.h.max(1.), seed.w / r.w.max(1.), seed.h / r.h.max(1.));
        self.fold.set(Some(rel));
        if on.is_none() || time.is_zero() {
            if interrupted {
                fade(&self.content, None, 1., Duration::ZERO, Duration::ZERO)?;
                fade(&self.above, None, 1., Duration::ZERO, Duration::ZERO)?;
            }
            return self.show();
        }
        if interrupted {
            self.visible.set(true);
            self.fade_until.set(None);
        } else {
            self.show()?;
            self.move_to(Shape { rect: seed, radius: end.radius.min(seed.h.min(seed.w) * 0.5) }, None)?;
            self.morph(end, on, true)?;
        }
        let delay = if interrupted { Duration::ZERO } else { time.mul_f32(0.32) };
        for layer in [&self.content, &self.above] {
            let a = self.gfx.compositor.CreateScalarKeyFrameAnimation()?;
            if !interrupted {
                a.InsertKeyFrame(0., 0.)?;
                a.SetDelayTime(span(delay))?;
                a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
            }
            let curve = self.gfx.compositor.CreateCubicBezierEasingFunction(Vector2 { X: 0.28, Y: 0. }, Vector2 { X: 0.4, Y: 1. })?;
            a.InsertKeyFrameWithEasingFunction(1., 1., &curve)?;
            a.SetDuration(span(time.mul_f32(0.72)))?;
            layer.StartAnimation(h!("Opacity"), &a)?;
        }
        fade(&self.root, (!interrupted).then_some(0.16), 1., time.mul_f32(0.60), Duration::ZERO)
    }
    pub fn pop_out(&self, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.light(None)?;
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        let end = self.target();
        let r = end.rect;
        let u = self.fold.get().unwrap_or(rect(0.34, 0.12, 0.32, 0.76));
        let seed = rect(r.x + u.x * r.w, r.y + u.y * r.h, r.w * u.w, r.h * u.h);
        let spring = Spring::new(6.6 / time.as_secs_f32(), 1.);
        self.move_to(Shape { rect: seed, radius: end.radius.min(seed.h.min(seed.w) * 0.5) }, Some(spring))?;
        for layer in [&self.content, &self.above] {
            fade(layer, None, 0., time.mul_f32(0.35), Duration::ZERO)?;
        }
        fade(&self.root, None, 0., time, Duration::ZERO)
    }
    /// On its way out, but still to be seen.
    pub fn leaving(&self) -> bool {
        self.fade_until.get().is_some()
    }
    /// Finish a `pop_out`. Returns when to call again.
    pub fn tick(&self, now: Instant) -> Result<Option<Instant>> {
        if self.visible() {
            if let Some(t) = self.lens_due.get() {
                if now < t {
                    return Ok(Some(t));
                }
                self.lens_due.set(None);
                self.update_lens()?;
            }
        }
        match self.fade_until.get() {
            Some(t) if now >= t => self.hide().map(|_| None),
            other => Ok(other),
        }
    }
}

/// Run one number on a spring in the compositor, starting from where it is and how fast it moves.
pub fn drive(c: &Compositor, props: &CompositionPropertySet, name: &HSTRING, a: &mut Animated, target: f32, spring: Option<Spring>, now: Instant) -> Result<()> {
    let from = a.value(now);
    let v = a.go(now, target, spring);
    match spring {
        Some(s) if !a.settled(now) => {
            // The very same damped trajectory is used for hit geometry and
            // interruption. Submit it once, then let DWM interpolate at display Hz.
            let secs = s.settle(0.0005).clamp(0.08, 0.55);
            let steps = (secs * 108.).ceil().clamp(12., 36.) as u32;
            let x = c.CreateScalarKeyFrameAnimation()?;
            let linear = c.CreateLinearEasingFunction()?;
            x.InsertKeyFrame(0., from)?;
            for i in 1..steps {
                let t = i as f32 / steps as f32;
                x.InsertKeyFrameWithEasingFunction(t, s.sample(from, v, target, secs * t).0, &linear)?;
            }
            x.InsertKeyFrameWithEasingFunction(1., target, &linear)?;
            x.SetDuration(span(Duration::from_secs_f32(secs)))?;
            props.StartAnimation(name, &x)
        }
        _ => {
            props.InsertScalar(name, target)?;
            put(props, name, target)
        }
    }
}

pub fn fade(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    if time.is_zero() {
        v.SetOpacity(to)?;
        return put(&v, h!("Opacity"), to);
    }
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    let curve = if to == 0. { c.CreateCubicBezierEasingFunction(Vector2 { X: 0.36, Y: 0.0 }, Vector2 { X: 0.73, Y: 0.58 })? } else { ease(&c)? };
    a.InsertKeyFrameWithEasingFunction(1.0, to, &curve)?;
    a.SetDuration(span(time))?;
    if !delay.is_zero() {
        a.SetDelayTime(span(delay))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    v.StartAnimation(h!("Opacity"), &a)
}

/// Both sides of a visual's size, each animated on its own: other movements touch only one of them.
const SIDES: [&HSTRING; 2] = [h!("Scale.X"), h!("Scale.Y")];

pub fn zoom(v: &impl Interface, from: Option<f32>, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    SIDES.iter().try_for_each(|n| v.StartAnimation(n, &a))
}

/// Set one number of something that may be moving, at once. An animation surely takes the place of
/// the one before. A value set after stopping that one can get lost, because the compositor skips
/// what it believes to be there already and does not know where the animation has got to.
pub fn put(o: &impl Interface, name: &HSTRING, v: f32) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let a = o.Compositor()?.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, v)?;
    a.InsertKeyFrame(1.0, v)?;
    a.SetDuration(span(Duration::from_millis(1)))?;
    o.StartAnimation(name, &a)
}

/// Send one number of something to a value: on a spring that starts from where it is, as fast as it
/// moves, or from `from`; without a spring at once. It sets out `after` a while.
pub fn go(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    // A spring without a way to go would not even start, and leave everything as it is.
    let Some(s) = on.filter(|_| from != Some(to)) else {
        return put(&o, name, to);
    };
    let a = c.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(to)?)?;
    if let Some(f) = from {
        a.SetInitialValue(&single(f)?)?;
    }
    if !after.is_zero() {
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    o.StartAnimation(name, &a)
}
pub fn scale(v: &impl Interface, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    SIDES.iter().try_for_each(|n| go(v, n, from, to, on, after))
}

/// Quick start, long soft landing.
pub fn ease(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.16, Y: 1.0 }, Vector2 { X: 0.3, Y: 1.0 })
}
