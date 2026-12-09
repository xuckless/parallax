// Ported from the owner's design (private): the Glassy page's hero (`more.ts` `hero`: the name cut from glass, a clean
// bar, a lens that follows the pointer and melts into the letters, the light following the lens) and its lens stage
// (`stages.ts` `lens` and `page`: a magnifying disc over a typeset page). Same names and numbers; the canvas drawing
// becomes GPUI elements.
//
// Dropped: the pulse on press (`glass.pulse`, `uGlow`, `uSpectrum`), the hero copy's link targets, reduced motion's
// `calm()` (the stage wanders always), the dev controls of other stages.

use std::path::PathBuf;
use std::sync::Arc;

use parallax::gpui::{
    AnyElement, BackdropMaterial, BackdropShape, Bounds, ClickEvent, Context, FontWeight, Hsla,
    MouseButton, MouseDownEvent, MouseMoveEvent, ObjectFit, Point, Render, SharedString, Window,
    canvas, div, hsla, img, point, prelude::*, px, rgb, size,
};

// Stage boxes, logical px (the owner's page is fluid; these are the harness's frames for it).
const HERO: Bounds<f32> = Bounds {
    origin: Point { x: 16., y: 16. },
    size: parallax::gpui::Size {
        width: 1040.,
        height: 560.,
    },
};
const LENS: Bounds<f32> = Bounds {
    origin: Point { x: 16., y: 592. },
    size: parallax::gpui::Size {
        width: 1040.,
        height: 452.,
    },
};
const SIDE_X: f32 = 1072.;

const ESSAY: &str = "Glass bends light because light slows down inside it. The amount of slowing is the refractive index: about 1.5 for window glass, which means light crosses it at two thirds of its speed in air. A ray that meets the surface head on carries straight through. A ray that meets it at an angle turns towards the perpendicular going in and away from it coming out. A lens is a surface whose angle changes steadily from the middle to the rim, so rays further from the centre turn more, and they all lean towards one point. Hold the lens closer to the page than that point and the page looks larger. Hold it further away and the page flips upside down. Blue light slows a little more than red, so each colour bends by a slightly different amount, and a bright edge seen through the rim of a lens splits into a faint fringe. ";

fn assets() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../drafts/glass-assets")
}

fn clamp(v: f32, a: f32, b: f32) -> f32 {
    v.max(a).min(b)
}

/// The owner's `pane()` defaults (engine.ts), with every material parameter set.
fn pane() -> BackdropMaterial {
    let mut m = BackdropMaterial::glass();
    m.bezel = 20.;
    m.curve = 1.06;
    m.depth = 14.;
    m.soft = 0.;
    m.ior = 1.5;
    m.dispersion = 0.015;
    m.gap = 0.;
    m.frost = 0.;
    m.milk = 0.;
    m.stain = 0.;
    m.saturation = 1.;
    m.luminosity = 0.;
    m.grain = 0.;
    m.edge = 0.;
    m.shine = 1.;
    m.opacity = 1.;
    m.tint = hsla(0., 0., 1., 1.);
    m.shadow = 0.22;
    m
}

/// The owner's `CLEAN` (more.ts) with the owner's 0 bezel: a flat sheet with a bright edge.
fn clean() -> BackdropMaterial {
    let mut m = pane();
    m.bezel = 0.;
    m.depth = 10.;
    m.frost = 14.;
    m.milk = 0.2;
    m.saturation = 1.35;
    m.shine = 0.8;
    m.shadow = 0.18;
    m.dispersion = 0.;
    m
}

/// Every glass on the page. Extend by adding a variant, its row in `TARGETS` and its rows in `TABLE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Word,
    Orb,
    Nav,
    Cta,
    Lens,
    Clean,
}

const TARGETS: [(Target, &str); 6] = [
    (Target::Word, "Word"),
    (Target::Orb, "Orb"),
    (Target::Nav, "Nav"),
    (Target::Cta, "CTA"),
    (Target::Lens, "Lens"),
    (Target::Clean, "Clean pane"),
];

fn derived(target: Target) -> BackdropMaterial {
    match target {
        Target::Word => {
            let mut m = pane();
            m.bezel = 9.;
            m.curve = 1.08;
            m.depth = 26.;
            m.frost = 1.5;
            m.milk = 0.06;
            m.dispersion = 0.02;
            m.shadow = 0.2;
            m
        }
        Target::Orb => {
            let mut m = pane();
            m.curve = 1.5;
            m.depth = 6.;
            m.dispersion = 0.004;
            m.shadow = 0.25;
            m
        }
        Target::Nav => {
            let mut m = clean();
            m.frost = 16.;
            m.milk = 0.24;
            m
        }
        Target::Cta => {
            let mut m = clean();
            m.frost = 12.;
            m
        }
        Target::Lens => {
            let mut m = pane();
            m.depth = 6.;
            m.shadow = 0.3;
            m.curve = 1. / LENS_CURVE;
            m.dispersion = 0.003;
            m
        }
        Target::Clean => clean(),
    }
}

// The lens stage's controls (`o` in stages.ts).
const LENS_CURVE: f32 = 0.5;
const LENS_DIST: f32 = 2.;

type Field = (&'static str, f32, fn(&mut BackdropMaterial) -> &mut f32);
/// The −/+ rows: (name, step, field). One row per material parameter.
const FIELDS: [Field; 17] = [
    ("bezel", 1., |m| &mut m.bezel),
    ("curve", 0.02, |m| &mut m.curve),
    ("depth", 1., |m| &mut m.depth),
    ("soft", 0.1, |m| &mut m.soft),
    ("ior", 0.02, |m| &mut m.ior),
    ("dispersion", 0.002, |m| &mut m.dispersion),
    ("gap", 4., |m| &mut m.gap),
    ("frost", 1., |m| &mut m.frost),
    ("milk", 0.02, |m| &mut m.milk),
    ("stain", 0.05, |m| &mut m.stain),
    ("saturation", 0.05, |m| &mut m.saturation),
    ("luminosity", 0.05, |m| &mut m.luminosity),
    ("grain", 0.01, |m| &mut m.grain),
    ("edge", 0.05, |m| &mut m.edge),
    ("shine", 0.05, |m| &mut m.shine),
    ("opacity", 0.05, |m| &mut m.opacity),
    ("shadow", 0.02, |m| &mut m.shadow),
];

/// The derivation table: (target, what, formula, reason). Shown with J or for the selected glass; a material row
/// whose live value differs from `derived` turns red. Add a row with every new number.
pub const TABLE: &[(&str, &str, &str, &str)] = &[
    (
        "all",
        "defaults",
        "bezel 20, curve 1.06, depth 14, ior 1.5, dispersion .015, shine 1, shadow .22",
        "The owner's design: engine.ts `pane()` defaults, every glass starts from them.",
    ),
    (
        "all",
        "bezel (clean)",
        "0",
        "Owner, 2026-12-04: zero bezel; clean glass is a flat sheet with a bright edge (the design's CLEAN uses 2).",
    ),
    (
        "all",
        "ior",
        "1.5",
        "Window glass (the design's essay: 'about 1.5 for window glass'); Snell at both faces.",
    ),
    (
        "all",
        "light",
        "lerp toward (orb − (W/2, 0.9H)) normalised, k = 1 − e^(−6·dt)",
        "The owner's hero: the light sits wherever the lens is, so every edge turns to face it.",
    ),
    (
        "all",
        "arrival",
        "size 0 → 1 from each glass's centre, critically damped, 0.4 s",
        "Owner's rule: morph, never teleport; the design's README: glass arrives, it does not fade.",
    ),
    (
        "Word",
        "material",
        "pane + bezel 9, curve 1.08, depth 26, frost 1.5, milk .06, dispersion .02, shadow .2",
        "The owner's hero: glass.shape(word(\"Glassy\"), …).",
    ),
    (
        "Word",
        "type",
        "600 weight, size = min(H·0.5, H·0.5 · 0.86W / width), centred at (W/2, H/2)",
        "The owner's `word()`: as large as fits, 86% of the width.",
    ),
    (
        "Word",
        "merge",
        "12",
        "The owner's hero: glass.merge = 12, so the orb melts into the letters.",
    ),
    (
        "Orb",
        "radius",
        "r = clamp(0.07·W, 40, 84); bezel = r; gap = 1.7·r",
        "The owner's hero layout: a whole-dome lens, held 1.7 radii above the page.",
    ),
    (
        "Orb",
        "material",
        "pane + curve 1.5, depth 6, dispersion .004, shadow .25",
        "The owner's hero orb.",
    ),
    (
        "Orb",
        "follow",
        "spring ω 9, ζ 0.8; wanders W(0.5 + 0.36 sin .33t), H(0.5 + 0.12 sin(.52t + 1)) until a pointer comes",
        "The owner's hero frame().",
    ),
    (
        "Nav",
        "box",
        "w = min(W − 24, 680), h = 46, centre (W/2, 41), capsule",
        "The owner's hero layout (18 + 23 from the top).",
    ),
    (
        "Nav",
        "material",
        "CLEAN + frost 16, milk .24 (bezel 0)",
        "The owner's hero nav.",
    ),
    (
        "Nav",
        "type",
        "Glassy 15/600, links 14, gap 22, padding 20, white",
        "The owner's glassy.css .gl-nav.",
    ),
    (
        "CTA",
        "box",
        "206 × 46, centre (W/2, H − 50), capsule",
        "The owner's hero layout.",
    ),
    (
        "CTA",
        "material",
        "CLEAN + frost 12 (bezel 0)",
        "The owner's hero CTA.",
    ),
    (
        "Lens",
        "radius",
        "r = clamp(0.12·W, 62, 132); bezel = r",
        "The owner's lens stage: the disc is all bezel.",
    ),
    (
        "Lens",
        "curve",
        "1 / o.curve = 2 (o.curve 0.5)",
        "The owner's lens control 'Curve'.",
    ),
    (
        "Lens",
        "gap",
        "o.dist · r = 2r (o.dist 2)",
        "The owner's lens control 'Distance'; magnification 1/(1 − d(n − 1)·o.curve).",
    ),
    (
        "Lens",
        "material",
        "pane + depth 6, shadow .3, dispersion .003",
        "The owner's lens stage.",
    ),
    (
        "Lens",
        "wander",
        "W(0.5 + 0.3 sin .31t), H(0.52 + 0.22 sin(.47t + 1)) until dragged",
        "The owner's lens frame().",
    ),
    (
        "Clean pane",
        "material",
        "CLEAN with bezel 0: depth 10, frost 14, milk .2, saturation 1.35, shine .8, shadow .18, dispersion 0",
        "The owner's CLEAN, the 0-bezel default asked for.",
    ),
    (
        "Clean pane",
        "box",
        "h = 2·46 = 92, w = 680/φ² = 260, capsule",
        "No source in the design: twice the nav's height, the nav's width over φ² (golden ratio).",
    ),
    (
        "page",
        "backdrop",
        "#ece6d8 paper, title 600 clamp(0.062W, 26, 64), 4 columns gutter 22, 9 px text on 12.5, photo cw × 1.1cw",
        "The owner's `page()`.",
    ),
    (
        "hero",
        "backdrop",
        "#8e9bb0 under the lake photo (cover), white ruler at H/2 + min(0.14W, 0.24H) + 18",
        "The owner's hero backdrop().",
    ),
    (
        "hero",
        "ruler",
        "a tick every 8 px: 18 tall each 10th, 12 each 5th, else 7",
        "The owner's `ruler()`.",
    ),
];

/// A spring the owner's way (stages.ts `spring`): sliced so it stays stable.
fn spring(x: &mut f32, v: &mut f32, to: f32, om: f32, dt: f32, zeta: f32) {
    let n = (om * dt / 0.4).ceil().max(1.) as usize;
    let h = dt / n as f32;
    for _ in 0..n {
        *v += ((to - *x) * om * om - 2. * zeta * om * *v) * h;
        *x += *v * h;
    }
}

/// The word's coverage at device size, laid out like the owner's `word("Glassy", 0.5, 0.5)`.
fn word_coverage(w: u32, h: u32, scale: f32) -> Option<Vec<u8>> {
    use ab_glyph::{Font as _, FontRef, PxScale, ScaleFont as _};
    let bytes = std::fs::read(assets().join("Geist-SemiBold.ttf")).ok()?;
    let font = FontRef::try_from_slice(&bytes).ok()?;
    let text = "Glassy";
    let (wf, hf) = (w as f32, h as f32);
    let width_at = |size: f32| {
        let f = font.as_scaled(PxScale::from(size));
        let mut x = 0.;
        let mut prev = None;
        for c in text.chars() {
            let g = f.glyph_id(c);
            if let Some(p) = prev {
                x += f.kern(p, g);
            }
            x += f.h_advance(g);
            prev = Some(g);
        }
        x
    };
    let mut size = hf * 0.5;
    size *= (wf * 0.86 / width_at(size).max(1.)).min(1.);
    let f = font.as_scaled(PxScale::from(size));
    // Canvas `middle`: the em box's middle on the centre line.
    let baseline = hf * 0.5 + (f.ascent() + f.descent()) / 2.;
    let mut x = (wf - width_at(size)) / 2.;
    let mut cov = vec![0u8; (w * h) as usize];
    let mut prev = None;
    for c in text.chars() {
        let id = f.glyph_id(c);
        if let Some(p) = prev {
            x += f.kern(p, id);
        }
        let glyph = id.with_scale_and_position(PxScale::from(size), ab_glyph::point(x, baseline));
        if let Some(outline) = font.outline_glyph(glyph) {
            let b = outline.px_bounds();
            outline.draw(|gx, gy, a| {
                let (px_, py_) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                if px_ >= 0 && py_ >= 0 && (px_ as u32) < w && (py_ as u32) < h {
                    let i = (py_ as u32 * w + px_ as u32) as usize;
                    cov[i] = cov[i].max((a.clamp(0., 1.) * 255.) as u8);
                }
            });
        }
        x += f.h_advance(id);
        prev = Some(id);
    }
    let _ = scale;
    Some(cov)
}

pub struct GlassPage {
    materials: [BackdropMaterial; 6],
    selected: Target,
    pub justify: bool,
    word: Option<Arc<BackdropShape>>,
    word_size: (u32, u32),
    started: web_time::Instant,
    last: f32,
    // Hero.
    seen: bool,
    target: (f32, f32),
    orb: (f32, f32),
    orb_v: (f32, f32),
    light: (f32, f32),
    // Lens and clean pane, stage-local px; `dragging` holds which and the grab offset.
    lens: (f32, f32),
    lens_touched: bool,
    clean_at: (f32, f32),
    dragging: Option<(Target, f32, f32)>,
    // Arrival: 0 → 1, every glass grows from its centre.
    arrive: (f32, f32),
}

impl GlassPage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let fonts = ["Geist-SemiBold.ttf", "Geist-Regular.ttf"]
            .iter()
            .filter_map(|f| std::fs::read(assets().join(f)).ok())
            .map(std::borrow::Cow::Owned)
            .collect::<Vec<_>>();
        if let Err(e) = window.text_system().add_fonts(fonts) {
            log::warn!("glass page: fonts: {e}");
        }
        let _ = cx;
        let (w, h) = (HERO.size.width, HERO.size.height);
        Self {
            materials: TARGETS.map(|(t, _)| derived(t)),
            selected: Target::Word,
            justify: false,
            word: None,
            word_size: (0, 0),
            started: web_time::Instant::now(),
            last: 0.,
            seen: false,
            target: (w * 0.7, h * 0.5),
            orb: (w * 0.7, h * 0.5),
            orb_v: (0., 0.),
            light: (-0.5, -0.86),
            lens: (LENS.size.width / 2., LENS.size.height / 2.),
            lens_touched: false,
            clean_at: (60. + 130., LENS.size.height - 60. - 46.),
            dragging: None,
            arrive: (0., 0.),
        }
    }

    /// Whether the word's shape is built.
    pub fn ready(&self) -> bool {
        self.word.is_some()
    }

    /// Restarts the arrival (the page was opened).
    pub fn arrive_again(&mut self) {
        self.arrive = (0., 0.);
    }

    fn material(&self, t: Target) -> BackdropMaterial {
        let i = TARGETS.iter().position(|(x, _)| *x == t).unwrap_or(0);
        self.materials[i]
    }

    fn ensure_word(&mut self, scale: f32, cx: &mut Context<Self>) {
        let size = (
            (HERO.size.width * scale) as u32,
            (HERO.size.height * scale) as u32,
        );
        if self.word_size == size {
            return;
        }
        self.word_size = size;
        cx.spawn(async move |this, cx| {
            let shape = cx
                .background_spawn(async move {
                    word_coverage(size.0, size.1, scale)
                        .map(|cov| Arc::new(BackdropShape::from_coverage(size.0, size.1, &cov)))
                })
                .await;
            let _ = this.update(cx, |page, cx| {
                page.word = shape;
                cx.notify();
            });
        })
        .detach();
    }

    fn step(&mut self) {
        let t = self.started.elapsed().as_secs_f32();
        let dt = (t - self.last).clamp(0., 0.05);
        self.last = t;
        let (w, h) = (HERO.size.width, HERO.size.height);
        if !self.seen {
            self.target = (
                w * (0.5 + 0.36 * (t * 0.33).sin()),
                h * (0.5 + 0.12 * (t * 0.52 + 1.).sin()),
            );
        }
        spring(
            &mut self.orb.0,
            &mut self.orb_v.0,
            self.target.0,
            9.,
            dt,
            0.8,
        );
        spring(
            &mut self.orb.1,
            &mut self.orb_v.1,
            self.target.1,
            9.,
            dt,
            0.8,
        );
        let (dx, dy) = (self.orb.0 - w / 2., self.orb.1 - h * 0.9);
        let d = dx.hypot(dy).max(1e-3);
        let k = 1. - (-dt * 6.).exp();
        self.light.0 += (dx / d - self.light.0) * k;
        self.light.1 += (dy / d - self.light.1) * k;
        if !self.lens_touched {
            self.lens = (
                LENS.size.width * (0.5 + 0.3 * (t * 0.31).sin()),
                LENS.size.height * (0.52 + 0.22 * (t * 0.47 + 1.).sin()),
            );
        }
        // Arrival: critically damped, 2% at 0.4 s (ω = 5.83 / 0.4).
        let (mut a, mut v) = self.arrive;
        spring(&mut a, &mut v, 1., 5.83 / 0.4, dt, 1.);
        self.arrive = (a, v);
    }

    fn lit(&self, t: Target) -> BackdropMaterial {
        let mut m = self.material(t);
        m.light_x = self.light.0;
        m.light_y = self.light.1;
        m
    }

    fn hero(&self, cx: &mut Context<Self>) -> AnyElement {
        let (w, h) = (HERO.size.width, HERO.size.height);
        let a = self.arrive.0.clamp(0., 1.2);
        // A glass at centre (cx, cy), size (gw, gh), grown by the arrival from its centre.
        let glass = |cxp: f32, cyp: f32, gw: f32, gh: f32, radius: f32, m: BackdropMaterial| {
            let (gw, gh) = (gw * a, gh * a);
            div()
                .absolute()
                .left(px(cxp - gw / 2.))
                .top(px(cyp - gh / 2.))
                .w(px(gw))
                .h(px(gh))
                .rounded(px(radius.min(gw.min(gh) / 2.)))
                .backdrop(m)
        };
        let nav_w = (w - 24.).min(680.);
        let r = clamp(w * 0.07, 40., 84.);
        let mut orb = self.lit(Target::Orb);
        orb.bezel = r;
        orb.gap = r * 1.7;
        let word = self.word.clone();
        let word_m = self.lit(Target::Word);
        let word_layer = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                if let Some(shape) = word.clone() {
                    let c = bounds.center();
                    let size = bounds.size.map(|s| s * a);
                    window.paint_backdrop_shape(
                        Bounds::new(point(c.x - size.width / 2., c.y - size.height / 2.), size),
                        word_m,
                        shape,
                    );
                }
            },
        )
        .absolute()
        .size_full();
        let ruler_y = h * 0.5 + (w * 0.14).min(h * 0.24) + 18.;
        let white = hsla(0., 0., 1., 1.);
        let links = ["Lens", "Stain", "Type", "Liquid", "Controls", "Morph"];
        div()
            .id("hero")
            .absolute()
            .left(px(HERO.origin.x))
            .top(px(HERO.origin.y))
            .w(px(w))
            .h(px(h))
            .overflow_hidden()
            .bg(rgb(0x8e9bb0))
            .on_mouse_move(cx.listener(|page, e: &MouseMoveEvent, _, cx| {
                let (x, y) = (
                    f32::from(e.position.x) - HERO.origin.x,
                    f32::from(e.position.y) - HERO.origin.y,
                );
                let inside = x >= 0. && y >= 0. && x <= HERO.size.width && y <= HERO.size.height;
                page.seen = inside;
                if inside {
                    page.target = (x, y);
                }
                cx.notify();
            }))
            .child(
                img(assets().join("alpine-lake.jpg"))
                    .absolute()
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
            .child(ruler(0., w, ruler_y, white))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom(px(92.))
                    .px(px(20.))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .max_w(px(18. * 30.))
                            .text_center()
                            .font_family("Geist")
                            .text_size(px(18.))
                            .line_height(px(18. * 1.45))
                            .text_color(white)
                            .child("Every kind of glass an interface can have, made from one material with different settings."),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .size_full()
                    .backdrop_group(px(12.))
                    .child(word_layer)
                    .child(glass(w / 2., 41., nav_w, 46., 999., self.lit(Target::Nav)))
                    .child(glass(w / 2., h - 50., 206., 46., 999., self.lit(Target::Cta)))
                    .child(glass(self.orb.0, self.orb.1, 2. * r, 2. * r, r, orb)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(w / 2. - nav_w / 2.))
                    .top(px(18.))
                    .w(px(nav_w))
                    .h(px(46.))
                    .px(px(20.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .font_family("Geist")
                    .text_size(px(14.))
                    .text_color(white)
                    .opacity(a.min(1.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).text_size(px(15.)).child("Glassy"))
                    .child(div().flex().gap(px(22.)).children(links.map(|l| div().child(l))))
                    .child(div().child("All ideas")),
            )
            .child(
                div()
                    .absolute()
                    .left(px(w / 2. - 103.))
                    .top(px(h - 50. - 23.))
                    .w(px(206.))
                    .h(px(46.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .font_family("Geist")
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(15.))
                    .text_color(white)
                    .opacity(a.min(1.))
                    .child("Pick something up"),
            )
            .into_any_element()
    }

    fn lens_stage(&self, cx: &mut Context<Self>) -> AnyElement {
        let (w, h) = (LENS.size.width, LENS.size.height);
        let a = self.arrive.0.clamp(0., 1.2);
        let ink = rgb(0x1b1a17);
        let m = 20f32.max(w * 0.045);
        let big = clamp(w * 0.062, 26., 64.).round();
        let top = m + big * 1.5;
        let cols = if w < 620. { 2 } else { 4 };
        let gut = 22.;
        let cw = (w - m * 2. - gut * (cols as f32 - 1.)) / cols as f32;
        let column = |c: usize| {
            let x = m + c as f32 * (cw + gut);
            let last = c == cols - 1;
            let ph = cw * 1.1;
            let y = if last {
                top + ph + 34. - 9.
            } else {
                top + 22. - 9.
            };
            let mut col = div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(cw))
                .h(px((h - m - y).max(0.)))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(6.))
                .font_family("Geist")
                .text_size(px(9.))
                .line_height(px(12.5))
                .text_color(ink);
            for _ in 0..6 {
                col = col.child(div().child(ESSAY));
            }
            let mut out = vec![col.into_any_element()];
            if last {
                out.push(
                    div()
                        .absolute()
                        .left(px(x))
                        .top(px(top + 12.))
                        .w(px(cw))
                        .h(px(ph))
                        .bg(rgb(0xb9b2a4))
                        .overflow_hidden()
                        .child(
                            img(assets().join("still-life.jpg"))
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                        )
                        .into_any_element(),
                );
            }
            out
        };
        let r = clamp(w * 0.12, 62., 132.);
        let mut lens = self.material(Target::Lens);
        lens.bezel = r;
        lens.gap = LENS_DIST * r;
        let clean_m = self.material(Target::Clean);
        let (cw_, ch_) = (
            680. / (std::f32::consts::GOLDEN_RATIO * std::f32::consts::GOLDEN_RATIO),
            92.,
        );
        div()
            .id("lens-stage")
            .absolute()
            .left(px(LENS.origin.x))
            .top(px(LENS.origin.y))
            .w(px(w))
            .h(px(h))
            .overflow_hidden()
            .bg(rgb(0xece6d8))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |page, e: &MouseDownEvent, _, cx| {
                    let (x, y) = (
                        f32::from(e.position.x) - LENS.origin.x,
                        f32::from(e.position.y) - LENS.origin.y,
                    );
                    let (lx, ly) = page.lens;
                    let (kx, ky) = page.clean_at;
                    page.dragging = if (x - lx).hypot(y - ly) <= r {
                        page.lens_touched = true;
                        Some((Target::Lens, lx - x, ly - y))
                    } else if (x - kx).abs() <= cw_ / 2. && (y - ky).abs() <= ch_ / 2. {
                        Some((Target::Clean, kx - x, ky - y))
                    } else {
                        None
                    };
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|page, e: &MouseMoveEvent, _, cx| {
                if let Some((which, ox, oy)) = page.dragging {
                    if !e.dragging() {
                        page.dragging = None;
                        return;
                    }
                    let p = (
                        f32::from(e.position.x) - LENS.origin.x + ox,
                        f32::from(e.position.y) - LENS.origin.y + oy,
                    );
                    match which {
                        Target::Clean => page.clean_at = p,
                        _ => page.lens = p,
                    }
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|page, _, _, _| page.dragging = None),
            )
            .child(
                div()
                    .absolute()
                    .left(px(m))
                    .top(px(m + big * 0.8 - big))
                    .font_family("Geist")
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(big))
                    .line_height(px(big * 1.2))
                    .text_color(ink)
                    .child("On looking closely"),
            )
            .child(ruler(m, w - m, top - 14., ink.into()))
            .children((0..cols).flat_map(column))
            .child(
                div()
                    .absolute()
                    .left(px(self.clean_at.0 - cw_ * a / 2.))
                    .top(px(self.clean_at.1 - ch_ * a / 2.))
                    .w(px(cw_ * a))
                    .h(px(ch_ * a))
                    .rounded(px(ch_ * a / 2.))
                    .backdrop(clean_m),
            )
            .child(
                div()
                    .absolute()
                    .left(px(self.lens.0 - r * a))
                    .top(px(self.lens.1 - r * a))
                    .w(px(2. * r * a))
                    .h(px(2. * r * a))
                    .rounded(px(r * a))
                    .backdrop(lens),
            )
            .into_any_element()
    }

    fn side(&self, cx: &mut Context<Self>) -> AnyElement {
        let text = hsla(0., 0., 0.92, 1.);
        let dim = hsla(0., 0., 0.62, 1.);
        let red = hsla(0., 0.8, 0.6, 1.);
        let button = |id: SharedString, label: String, on: bool| {
            div()
                .id(id)
                .px(px(6.))
                .py(px(2.))
                .rounded(px(4.))
                .text_size(px(12.))
                .text_color(text)
                .border_1()
                .border_color(if on {
                    hsla(0.58, 0.8, 0.6, 1.)
                } else {
                    hsla(0., 0., 0.35, 1.)
                })
                .child(label)
        };
        let targets = TARGETS.iter().map(|(t, name)| {
            let t = *t;
            button(
                format!("target-{name}").into(),
                name.to_string(),
                self.selected == t,
            )
            .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                page.selected = t;
                cx.notify();
            }))
        });
        let i = TARGETS
            .iter()
            .position(|(x, _)| *x == self.selected)
            .unwrap_or(0);
        let mut live = self.materials[i];
        let mut base = derived(self.selected);
        let rows = FIELDS.iter().enumerate().map(|(k, (name, step, field))| {
            let value = *field(&mut live);
            let want = *field(&mut base);
            let off = (value - want).abs() > 1e-4;
            let step = *step;
            let change = move |sign: f32| {
                move |page: &mut GlassPage,
                      _: &ClickEvent,
                      _: &mut Window,
                      cx: &mut Context<GlassPage>| {
                    let m = &mut page.materials[i];
                    let f = FIELDS[k].2(m);
                    *f = (*f + sign * step).max(0.);
                    cx.notify();
                }
            };
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(12.))
                .text_color(if off { red } else { text })
                .child(div().w(px(90.)).child(*name))
                .child(div().w(px(70.)).child(format!("{value:.3}")))
                .child(
                    button(format!("m-{k}").into(), "−".into(), false)
                        .on_click(cx.listener(change(-1.))),
                )
                .child(
                    button(format!("p-{k}").into(), "+".into(), false)
                        .on_click(cx.listener(change(1.))),
                )
                .child(div().text_color(dim).child(format!("derived {want:.3}")))
        });
        let name = TARGETS[i].1;
        let table = TABLE
            .iter()
            .filter(|(t, ..)| self.justify || *t == name || *t == "all")
            .map(|(t, what, formula, reason)| {
                div()
                    .py(px(3.))
                    .border_b_1()
                    .border_color(hsla(0., 0., 0.3, 1.))
                    .text_size(px(11.))
                    .text_color(text)
                    .child(format!("{t} · {what}: {formula}"))
                    .child(div().text_color(dim).child(*reason))
            });
        div()
            .id("glass-side")
            .absolute()
            .left(px(SIDE_X))
            .top(px(16.))
            .right(px(16.))
            .bottom(px(16.))
            .p(px(12.))
            .bg(hsla(0., 0., 0.12, 1.))
            .rounded(px(8.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .overflow_y_scroll()
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(text)
                    .child("Glass, ported from the owner's design (G: slider page, J: every derivation)"),
            )
            .child(
                div().flex().flex_wrap().gap(px(4.)).children(targets).child(
                    button("arrive".into(), "Arrive again".into(), false).on_click(cx.listener(
                        |page, _: &ClickEvent, _, cx| {
                            page.arrive_again();
                            cx.notify();
                        },
                    )),
                ),
            )
            .child(div().text_size(px(11.)).text_color(dim).child(format!(
                "{name}: −/+ every material parameter; red = off its derived value. Lens and clean pane drag."
            )))
            .children(rows)
            .child(div().mt(px(8.)).text_size(px(11.)).text_color(dim).child("DERIVATIONS"))
            .children(table)
            .into_any_element()
    }
}

/// The owner's `ruler()`: a tick every 8 px, 18 tall each 10th, 12 each 5th, else 7.
fn ruler(x0: f32, x1: f32, y: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let o = bounds.origin;
            let mut i = 0;
            let mut x = x0;
            while x <= x1 {
                let len = if i % 10 == 0 {
                    18.
                } else if i % 5 == 0 {
                    12.
                } else {
                    7.
                };
                window.paint_quad(parallax::gpui::fill(
                    Bounds::new(point(o.x + px(x), o.y + px(y)), size(px(1.), px(len))),
                    color,
                ));
                i += 1;
                x += 8.;
            }
        },
    )
    .absolute()
    .size_full()
}

impl Render for GlassPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_word(window.scale_factor(), cx);
        self.step();
        window.request_animation_frame();
        div()
            .size_full()
            .relative()
            .bg(hsla(0., 0., 0.07, 1.))
            .child(self.hero(cx))
            .child(self.lens_stage(cx))
            .child(self.side(cx))
    }
}
