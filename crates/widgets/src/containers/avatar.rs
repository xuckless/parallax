// After the owner's .ur-avatar (a round portrait, initials on a quiet fill) and gpui-base's avatar, calmer: the
// initials are centred on their cap height (the optical centre of capitals), and a picture fades in over the same
// disc, clipped to its circle.

//! The generic avatar: a circle with initials optically centred, or a picture clipped to the circle.

use gpui::{
    App, Entity, ImageSource, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, img, px,
};

use super::kit::*;
use crate::ActiveTheme as _;
use crate::sizing::step;

/// The avatar's sizes: every field derives from [`Base`] ([`AvatarMetrics::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AvatarMetrics {
    /// The base numbers.
    pub base: Base,
    /// The diameter: 20u = 40 at a 44 px target, the same share of a smaller one.
    pub d: f32,
    /// The initials' font size: even(d / φ²) = 16.
    pub font: f32,
    /// The capitals' height as a share of the font size (SF 0.705, Inter 0.727: 0.7).
    pub cap_ratio: f32,
}

impl AvatarMetrics {
    /// Every size from `b`.
    pub const fn derive(b: Base) -> Self {
        let d = step(20., b.u, b.target);
        Self {
            base: b,
            d,
            font: even_const(d / (b.phi * b.phi)),
            cap_ratio: 0.7,
        }
    }

    /// The owner's design, derived from [`Base::DEFAULT`].
    pub const DESIGN: Self = Self::derive(Base::DEFAULT);

    /// The capitals' height, px: even, so its box centres on a whole pixel.
    pub fn cap(&self) -> f32 {
        even_const(self.font * self.cap_ratio)
    }
}

impl Default for AvatarMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The avatar's feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AvatarTuning {
    /// The picture's fade spring (ω², 2ζω): ζ = 1, 0.3 s.
    pub fade: (f32, f32),
}

impl AvatarTuning {
    /// The feel from `m`.
    pub fn derive(m: &AvatarMetrics) -> Self {
        Self {
            fade: m.base.settle(),
        }
    }
}

impl Default for AvatarTuning {
    fn default() -> Self {
        Self::derive(&AvatarMetrics::DESIGN)
    }
}

/// The avatar's defaults in the theme (`theme.parts.containers.avatar`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct AvatarTokens {
    /// Sizes.
    pub metrics: AvatarMetrics,
    /// The feel.
    pub tuning: AvatarTuning,
}

/// The avatar's geometry table.
pub fn geometry(m: &AvatarMetrics, t: &AvatarTuning) -> Vec<Rule> {
    let rows = vec![
        rule(
            "base",
            "u (grid unit)",
            m.base.u,
            "u = 2",
            "Pixel grid: an even unit.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "disc",
            "diameter",
            m.d,
            "d = 20u",
            "Material and HIG avatars are 40; the 44 px row target holds it with 2 px to spare each side, and a smaller row's target the same share.",
            When::Always,
            Measure::Width("disc"),
        ),
        rule(
            "disc",
            "height",
            m.d,
            "h = d",
            "A circle: width = height, even, so its centre is a whole pixel.",
            When::Always,
            Measure::Height("disc"),
        ),
        rule(
            "disc",
            "radius",
            m.d / 2.,
            "r = d / 2",
            "A real circle (owner's Avoid #1 allows a true capsule); no squircle (Avoid #16).",
            When::Always,
            Measure::Radius("disc"),
        ),
        rule(
            "initials",
            "font size",
            m.font,
            "even(d / φ²) = even(15.3)",
            "Golden ratio below the diameter; even.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "initials",
            "cap height",
            m.cap(),
            "even(font · 0.7) = 12",
            "Centred on the capitals, not the line box: SF 0.705, Inter 0.727.",
            When::Always,
            Measure::Height("initials"),
        ),
        rule(
            "initials",
            "centred (y)",
            0.,
            "initials_cy − disc_cy = 0",
            "Optical centring: the cap-height box shares the disc's centre line.",
            When::Always,
            Measure::Distance(("disc", Side::CentreY), ("initials", Side::CentreY)),
        ),
        rule(
            "initials",
            "centred (x)",
            0.,
            "initials_cx − disc_cx = 0",
            "The text's advance box shares the disc's centre.",
            When::Always,
            Measure::Distance(("disc", Side::CentreX), ("initials", Side::CentreX)),
        ),
        rule(
            "motion",
            "picture fade ω², 2ζω",
            t.fade.0,
            "ζ = 1, t = 0.3 s",
            "The picture fades in over the disc: the same geometry, so a plain crossfade (Encouraged #18 asks blur only for states that share none). A picture never pops in.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "colour",
            "initials on disc",
            m.base.contrast,
            "higher of background/foreground on secondary",
            "WCAG 1.4.3 asks 4.5:1 for text; the higher-contrast role of the two is used.",
            When::Spec,
            Measure::None,
        ),
    ];
    tolerate(rows)
}

/// The avatar's motion: the picture's fade.
#[derive(Clone, Debug, PartialEq)]
pub struct AvatarModel {
    /// The feel.
    pub tuning: AvatarTuning,
    /// The clock time reached.
    pub time: f64,
    /// Whether the picture shows.
    pub picture: bool,
    /// 0 initials, 1 picture.
    pub shown: SpringState,
}

impl AvatarModel {
    /// Initials only, at time `t`.
    pub fn new(t: f64) -> Self {
        Self {
            tuning: AvatarTuning::default(),
            time: t,
            picture: false,
            shown: SpringState { x: 0., v: 0. },
        }
    }
}

impl Motion for AvatarModel {
    type Own = bool;
    fn time(&self) -> f64 {
        self.time
    }
    fn set_time(&mut self, t: f64) {
        self.time = t;
    }
    fn step(&mut self, dt: f32) {
        let (k, c) = self.tuning.fade;
        spring_step(&mut self.shown, f32::from(u8::from(self.picture)), k, c, dt);
    }
    fn input(&mut self, input: Act<bool>) {
        match input {
            Act::Own(on) => self.picture = on,
            Act::Ptr(_) => {}
        }
    }
    fn moving(&self) -> bool {
        !(self.shown.v == 0. && self.shown.x == f32::from(u8::from(self.picture)))
    }
    fn held(&self) -> bool {
        false
    }
}

/// The avatar's parts: the disc and the capitals' box, whole device pixels.
pub fn avatar_parts(origin: (f32, f32), scale: f32, m: &AvatarMetrics, text_w: f32) -> Vec<Part> {
    let (x, y) = (dev(origin.0 * scale), dev(origin.1 * scale));
    let d = even(m.d * scale);
    let (cx, cy) = (x + d / 2., y + d / 2.);
    let (tw, cap) = (even(text_w * scale), even(m.cap() * scale));
    vec![
        Part {
            name: "disc",
            bounds: rect(x, y, d, d),
            opacity: 1.,
        },
        Part {
            name: "initials",
            bounds: rect(cx - tw / 2., cy - cap / 2., tw, cap),
            opacity: 1.,
        },
    ]
}

/// The generic avatar element.
#[derive(IntoElement)]
pub struct ElasticAvatar {
    state: Entity<ContainerState<AvatarModel>>,
    name: SharedString,
    src: Option<ImageSource>,
    metrics: Option<AvatarMetrics>,
    tuning: Option<AvatarTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticAvatar {
    /// An avatar of `name` over `state`.
    pub fn new(state: &Entity<ContainerState<AvatarModel>>, name: impl Into<SharedString>) -> Self {
        Self {
            state: state.clone(),
            name: name.into(),
            src: None,
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }
    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, m: AvatarMetrics) -> Self {
        self.metrics = Some(m);
        self
    }
    /// The picture; it fades in over the initials once the app sends `true` (when its image has loaded).
    pub fn src(mut self, src: impl Into<ImageSource>) -> Self {
        self.src = Some(src.into());
        self
    }
    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, t: AvatarTuning) -> Self {
        self.tuning = Some(t);
        self
    }
    /// Debug hook: every drawn part each paint, device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticAvatar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.containers.avatar;
        let m = self.metrics.unwrap_or(tokens.metrics);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, cx| {
            crate::slider::elastic::advance(
                &mut s.clock,
                &mut s.model,
                cx,
                |m, t| m.advance_to(t),
                |m| m.moving(),
            );
            s.model.tuning = tuning;
        });
        let shown = state.read(cx).model.shown.x;
        let c = cx.theme().colors;
        let font = elastic_font(window, cx);
        let initials: SharedString = crate::avatar::initials(&self.name).into();
        let dis = state.read(cx).disabled;
        let disc = if dis { c.muted } else { c.secondary };
        let ink = if dis {
            c.muted_foreground
        } else {
            ink_on(&c, disc)
        };
        let line = shape(window, &initials, m.font, ink, &font);
        let text_w = f32::from(line.width);
        let (across, cap) = match cx.theme().parts.centre_ink {
            true => {
                let id = window.text_system().resolve_font(&font);
                let lean = crate::centre::lean(&initials, id, px(m.font), window);
                // The part's height is even in device pixels; the letters' own is what stands on the line.
                (
                    f32::from(lean),
                    Some(crate::feedback::cap_height(window, cx, m.font)),
                )
            }
            false => (0., None),
        };
        let hook = self.on_parts;
        let picture = self.src.map(|src| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .rounded_full()
                .overflow_hidden()
                .opacity(shown)
                .child(img(src).size_full())
        });
        div()
            .id(("elastic-avatar", state.entity_id()))
            .role(Role::Image)
            .aria_disabled(dis)
            .aria_label(self.name)
            .relative()
            .size(px(m.d))
            // It hugs its circle: siblings never squeeze it into an oval.
            .flex_none()
            .child(canvas_surface(
                &state,
                hook,
                move |_, bounds, s, window, cx| {
                    let parts = avatar_parts(
                        (f32::from(bounds.origin.x), f32::from(bounds.origin.y)),
                        s,
                        &m,
                        text_w,
                    );
                    fill_part(window, &parts[0].bounds, m.d / 2. * s, s, disc);
                    let b = &parts[1].bounds;
                    let centre = (
                        (b.origin.x + b.size.width / 2.) / s + across,
                        (b.origin.y + b.size.height / 2.) / s,
                    );
                    let cap = cap.unwrap_or(b.size.height / s);
                    paint_cap_centred(window, cx, &line, centre, cap, m.font * 1.25);
                    parts
                },
            ))
            .children(picture)
    }
}
