// Ported from the owner's design: the Overlap rule of alive-overlap.ts (the body moves first, the details settle a beat
// later, a change mid-flight retargets from the current value) and morph.tsx's one-skeleton icons (menu ↔ back),
// applied to a collapsing top app bar. The owner's design has no app bar; every number is derived. Added: fixed-step
// clock, whole-pixel edges, keyboard, focus ring.

//! The generic app bar: a large title that collapses into a small one as the content scrolls. The bar's height
//! follows the scroll offset directly; the title, a beat later (Overlap), travels along an arc to its small place.
//! The navigation icon morphs menu ↔ back on one skeleton.

use parallax_motion::touch_physics::SpringState;

use crate::overlays::{
    Curve, Frame, Hit, IconSpec, Input, Key, Measure, Motion, OverlayBase, Piece, Rule, Side, Tone,
    Tween, When, at_rest, follow, grown, lerp, row, spring_for,
};
use crate::sizing::step;
use crate::slider::elastic::even_const;

/// Sizes, logical px; every default derives from [`OverlayBase`] ([`AppBarMetrics::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppBarMetrics {
    /// The base numbers.
    pub base: OverlayBase,
    /// Widget width: 300.
    pub frame_w: f32,
    /// The collapsed bar's height: T + 2·pad = 56 (Material's small bar).
    pub small_h: f32,
    /// The expanded bar's height: the small bar, the large title's row and the space below it = 106.
    pub large_h: f32,
    /// Inset of the icons from the edge: 3u = 6.
    pub pad: f32,
    /// Icon box: 12u = 24.
    pub icon: f32,
    /// The collapsed title's font: font + 2u = 18.
    pub small_font: f32,
    /// The expanded title's font: even(small·φ) = 30.
    pub large_font: f32,
    /// The expanded title's left inset: 8u = 16.
    pub large_x: f32,
    /// The expanded title's space below: 4u = 8.
    pub large_below: f32,
    /// Content row height: T = 44; gap 4u = 8; radius 4u = 8.
    pub content_h: f32,
    /// Focus ring width: u.
    pub ring_w: f32,
}

impl AppBarMetrics {
    /// Every size from `b`.
    pub const fn derive(b: OverlayBase) -> Self {
        let pad = step(3., b.u, b.target);
        let small_h = b.target + 2. * pad;
        let small_font = b.font + 2. * b.u;
        let large_font = even_const(small_font * b.phi);
        let large_below = step(4., b.u, b.target);
        Self {
            base: b,
            frame_w: 300.,
            small_h,
            large_h: small_h + even_const(large_font * b.line) + large_below,
            pad,
            icon: step(12., b.u, b.target),
            small_font,
            large_font,
            large_x: step(8., b.u, b.target),
            large_below,
            content_h: b.target,
            ring_w: b.u,
        }
    }

    /// The owner's design.
    pub const DESIGN: Self = Self::derive(OverlayBase::DEFAULT);

    /// How far the content scrolls before the bar is collapsed: large − small = 50.
    pub fn range(&self) -> f32 {
        self.large_h - self.small_h
    }

    /// The room the title has at its large size, so that it also fits between the icons once it is small.
    pub(crate) fn title_room(&self) -> f32 {
        let beside = 4. * self.pad + 3. * self.base.target;
        let small = (self.frame_w - beside) * self.large_font / self.small_font;
        small.min(self.frame_w - 2. * self.large_x).max(0.)
    }

    /// A title row: even(font·√2).
    pub const fn row_of(&self, font: f32) -> f32 {
        even_const(font * self.base.line)
    }

    /// The widget's box: bar, gap, three content rows.
    pub fn frame(&self) -> (f32, f32) {
        let g = 4. * self.base.u;
        (self.frame_w, self.large_h + g + 3. * (self.content_h + g))
    }
}

impl Default for AppBarMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppBarTuning {
    /// The title's follow spring (ω², 2ω), critically damped, settling in the detail time (a beat behind the bar).
    pub detail: (f32, f32),
    /// The icon morph time, s.
    pub morph: f32,
}

impl AppBarTuning {
    /// The feel from `m`.
    pub fn derive(m: &AppBarMetrics) -> Self {
        Self {
            detail: spring_for(1., m.base.detail_in),
            morph: m.base.surface_in,
        }
    }
}

/// `theme.parts.app_bar`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppBarTokens {
    /// Sizes.
    pub metrics: AppBarMetrics,
    /// The feel.
    pub tuning: AppBarTuning,
}

impl Default for AppBarTokens {
    fn default() -> Self {
        Self {
            metrics: AppBarMetrics::DESIGN,
            tuning: AppBarTuning::derive(&AppBarMetrics::DESIGN),
        }
    }
}

/// The app bar's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppBarModel {
    /// Sizes.
    pub metrics: AppBarMetrics,
    /// Feel.
    pub tuning: AppBarTuning,
    /// The content's scroll offset, px.
    pub scroll: f32,
    /// How far the title has followed the bar: 0 expanded, 1 collapsed.
    pub detail: SpringState,
    /// The navigation icon: 0 menu, 1 back.
    pub back: Tween,
    /// Keyboard focus: 0 navigation, 1 search, 2 more.
    pub focus: usize,
}

impl AppBarModel {
    /// At rest, with the nav icon as a back arrow (`back`) or a menu.
    pub fn new(back: bool) -> Self {
        let t = AppBarTokens::default();
        Self {
            metrics: t.metrics,
            tuning: t.tuning,
            scroll: 0.,
            detail: SpringState { x: 0., v: 0. },
            back: Tween::rest(f32::from(u8::from(back))),
            focus: 0,
        }
    }

    /// The bar's fold: 0 expanded, 1 collapsed.
    pub fn fold(&self) -> f32 {
        (self.scroll / self.metrics.range()).clamp(0., 1.)
    }

    fn toggle_back(&mut self, now: f64, back: bool) {
        self.back.go(
            now,
            f32::from(u8::from(back)),
            0.,
            self.tuning.morph,
            Curve::Io,
        );
    }
}

impl Motion for AppBarModel {
    fn apply(&mut self, now: f64, input: Input) {
        match input {
            Input::Scroll(y) => self.scroll = y.max(0.),
            Input::Open(back) => self.toggle_back(now, back),
            Input::Pick(0) => self.toggle_back(now, self.back.to < 0.5),
            Input::Key(Key::Next) => self.focus = (self.focus + 1).min(2),
            Input::Key(Key::Prev) => self.focus = self.focus.saturating_sub(1),
            Input::Key(Key::Activate) => self.apply(now, Input::Pick(self.focus)),
            Input::Key(Key::First) => self.focus = 0,
            Input::Key(Key::Last) => self.focus = 2,
            Input::Pick(_)
            | Input::Hover(_)
            | Input::Key(Key::Escape | Key::TabNext | Key::TabPrev)
            | Input::Press(_)
            | Input::Move(_)
            | Input::Release => {}
        }
    }

    fn step(&mut self, _now: f64, dt: f32) {
        let fold = self.fold();
        follow(&mut self.detail, fold, self.tuning.detail, dt);
    }

    fn moving(&self, now: f64) -> bool {
        !at_rest(&self.detail, self.fold()) || !self.back.done(now)
    }

    fn open(&self) -> bool {
        self.back.to > 0.5
    }

    fn parts(&self, now: f64, f: &Frame) -> Vec<Piece> {
        let m = &self.metrics;
        let s = f.scale;
        let g = 4. * m.base.u;
        let h = lerp(m.large_h, m.small_h, self.fold());
        let d = self.detail.x.clamp(0., 1.);
        let c = m.small_h / 2.;
        let (sr, lr) = (m.row_of(m.small_font), m.row_of(m.large_font));
        let font = lerp(m.large_font, m.small_font, d);
        let (x_small, x_large) = (m.pad + m.base.target + m.pad, m.large_x);
        // The title travels along an arc: x eases out while y runs linear.
        let x = lerp(x_large, x_small, 1. - (1. - d) * (1. - d));
        let cy = lerp(m.large_h - m.large_below - lr / 2., c, d);
        let title = f.content.title.clone();
        let mut out = Vec::new();
        for i in 0..3 {
            let top = h + g + i as f32 * (m.content_h + g);
            out.push(Piece::fill(
                "content",
                f.rect(g * 2., top, m.frame_w - 4. * g, m.content_h),
                g * s,
                Tone::Track,
                1.,
            ));
        }
        out.push(Piece::fill(
            "bar",
            f.rect(0., 0., m.frame_w, h),
            0.,
            Tone::Surface,
            1.,
        ));
        let nav = f.about(m.pad + m.base.target / 2., c, m.base.target, m.base.target);
        let search = f.about(
            m.frame_w - m.pad - m.base.target * 1.5,
            c,
            m.base.target,
            m.base.target,
        );
        let more = f.about(
            m.frame_w - m.pad - m.base.target / 2.,
            c,
            m.base.target,
            m.base.target,
        );
        out.push(Piece::key(
            [nav, search, more][self.focus.min(2)],
            m.base.target * s / 2.,
            Tone::Surface,
            f.ring,
        ));
        for (name, b, i) in [
            ("nav", nav, 0),
            ("action-1", search, 1),
            ("action-2", more, 2),
        ] {
            out.push(Piece::area(name, b, 1.).hit(Hit::Item(i)));
        }
        let glyph_at = |cx: f32| f.about(cx, c, m.icon, m.icon);
        out.push(Piece::icon(
            "nav-icon",
            glyph_at(m.pad + m.base.target / 2.),
            IconSpec::Morph("menu", "arrow-left", self.back.at(now).clamp(0., 1.)),
            Tone::Text,
            1.,
        ));
        out.push(Piece::icon(
            "search-icon",
            glyph_at(m.frame_w - m.pad - m.base.target * 1.5),
            IconSpec::Name("search"),
            Tone::Text,
            1.,
        ));
        out.push(Piece::icon(
            "more-icon",
            glyph_at(m.frame_w - m.pad - m.base.target / 2.),
            IconSpec::Name("more-horizontal"),
            Tone::Text,
            1.,
        ));
        out.push(Piece::text(
            "title",
            f.line(x, cy, &title, font, lerp(lr, sr, d)),
            &title,
            font,
            Tone::Text,
            1.,
        ));
        let ring = f.len(2. * m.base.u + m.ring_w);
        let target = [nav, search, more][self.focus.min(2)];
        out.push(Piece::ring(
            grown(&target, ring),
            m.base.target * s / 2. + ring,
            f.ring,
        ));
        out
    }

    fn rules(&self) -> Vec<Rule> {
        let m = &self.metrics;
        let b = &m.base;
        vec![
            row(
                "base",
                "u (grid unit)",
                b.u,
                "u = 2",
                "Pixel grid: an even unit.",
                When::Spec,
                Measure::None,
            ),
            row(
                "base",
                "target",
                b.target,
                "T = 44",
                "Fitts: navigation and actions are 44 × 44.",
                When::Spec,
                Measure::None,
            ),
            row(
                "bar",
                "collapsed height",
                m.small_h,
                "T + 2·pad = 56",
                "A target plus equal space above and below (Material's 56).",
                When::Spec,
                Measure::None,
            ),
            row(
                "bar",
                "expanded height",
                m.large_h,
                "small + title row + 4u = 106",
                "The icons' row, the title's own row and one space under it: no empty band over the title.",
                When::Spec,
                Measure::None,
            ),
            row(
                "bar",
                "width",
                m.frame_w,
                "frame = 300",
                "The bar spans the screen.",
                When::Always,
                Measure::Width("bar"),
            ),
            row(
                "nav",
                "nav target",
                b.target,
                "T",
                "Fitts.",
                When::Always,
                Measure::Width("nav"),
            ),
            row(
                "nav",
                "nav inset",
                m.pad,
                "3u = 6",
                "Equal to the space above and below the target in the small bar.",
                When::Always,
                Measure::Distance(("bar", Side::Left), ("nav", Side::Left)),
            ),
            row(
                "nav",
                "centred in the small bar",
                m.small_h / 2.,
                "small_h / 2 = 28",
                "Icons stay on the top row while the title collapses.",
                When::Always,
                Measure::None,
            ),
            row(
                "action-2",
                "action inset",
                m.pad,
                "3u = 6",
                "Mirrors the nav inset.",
                When::Always,
                Measure::Distance(("action-2", Side::Right), ("bar", Side::Right)),
            ),
            row(
                "title",
                "collapsed font",
                m.small_font,
                "font + 2u = 18",
                "Two grid units over the body; Material's 22 title-large would crowd the icons at 300.",
                When::Spec,
                Measure::None,
            ),
            row(
                "title",
                "expanded font",
                m.large_font,
                "even(small·φ) = 30",
                "Golden ratio over the small title.",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "bar follows scroll",
                1.,
                "bar height = lerp(106, 56, scroll/50)",
                "Follow the finger: the body is direct.",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "title lag",
                m.base.detail_in,
                "critically damped, .24 s",
                "Overlap: the title settles a beat after the bar (owner's 30–120 ms staggers).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "title path",
                0.,
                "x eases out, y linear",
                "Encouraged #7: move along arcs.",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "icon morph",
                m.base.surface_in,
                ".2 s ease in-out",
                "Menu ↔ back on one skeleton of three strokes (owner: morph icons).",
                When::Spec,
                Measure::None,
            ),
        ]
    }
}
