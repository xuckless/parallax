// Ported from the owner's design: overlays.css surface presence (200 ms ease-out in, 160 ms ease-in out, the details
// arriving 40 ms later and 30 ms apart: Overlap) and morph.tsx's one-skeleton icons (+ ↔ ×), applied to a bottom app
// bar that hides when the content scrolls down and returns when it scrolls up. The owner's design has no bottom app
// bar; every number is derived. Added: fixed-step clock, whole-pixel edges, keyboard, focus ring.

//! The generic bottom app bar: four icon buttons and a floating action button on a bar that slides away on scroll
//! down and back on scroll up (the bar moves first, its icons settle a beat later). The action button's + morphs
//! into × when pressed.

use crate::overlays::{
    Curve, Frame, Hit, IconSpec, Input, Key, Lift, Measure, Motion, OverlayBase, Piece, Presence,
    PresenceTuning, Rule, Side, Tone, Tween, When, grown, lerp, moved, row,
};
use crate::sizing::step;

const ICONS: [IconSpec; 4] = [
    IconSpec::Name("home"),
    IconSpec::Name("search"),
    IconSpec::Name("bookmark"),
    IconSpec::Name("user"),
];

/// Sizes, logical px; every default derives from [`OverlayBase`] ([`BottomAppBarMetrics::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BottomAppBarMetrics {
    /// The base numbers.
    pub base: OverlayBase,
    /// Widget width: 300.
    pub frame_w: f32,
    /// Widget height: 140.
    pub frame_h: f32,
    /// Bar height: action button + 2 · 2u = 64 (Material's docked toolbar).
    pub bar_h: f32,
    /// Icon buttons: 4.
    pub items: usize,
    /// Left inset of the first icon: 4u = 8.
    pub pad: f32,
    /// Icon box: 12u = 24.
    pub icon: f32,
    /// Action button size: T + 6u = 56 (Material's FAB).
    pub fab: f32,
    /// Action button radius: 8u = 16 (Material's 16).
    pub fab_r: f32,
    /// Scroll distance before the bar reacts: 4u = 8.
    pub slop: f32,
    /// Focus ring width: u.
    pub ring_w: f32,
}

impl BottomAppBarMetrics {
    /// Every size from `b`.
    pub const fn derive(b: OverlayBase) -> Self {
        let fab = b.target + step(6., b.u, b.target);
        Self {
            base: b,
            frame_w: 300.,
            frame_h: 140.,
            bar_h: fab + 2. * step(2., b.u, b.target),
            items: 4,
            pad: step(4., b.u, b.target),
            icon: step(12., b.u, b.target),
            fab,
            fab_r: step(8., b.u, b.target),
            slop: 4. * b.u,
            ring_w: b.u,
        }
    }

    /// The owner's design.
    pub const DESIGN: Self = Self::derive(OverlayBase::DEFAULT);

    /// The action button's inset from the bar's top and bottom: (bar − fab)/2 = 4.
    pub fn fab_inset(&self) -> f32 {
        (self.bar_h - self.fab) / 2.
    }

    /// The widget's box.
    pub fn frame(&self) -> (f32, f32) {
        (self.frame_w, self.frame_h)
    }
}

impl Default for BottomAppBarMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BottomAppBarTuning {
    /// The bar and its icons.
    pub presence: PresenceTuning,
    /// The action button's morph, s.
    pub morph: f32,
}

impl BottomAppBarTuning {
    /// The feel from `m`.
    pub const fn derive(m: &BottomAppBarMetrics) -> Self {
        Self {
            presence: PresenceTuning::surface(&m.base),
            morph: m.base.surface_in,
        }
    }
}

/// `theme.parts.bottom_app_bar`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BottomAppBarTokens {
    /// Sizes.
    pub metrics: BottomAppBarMetrics,
    /// The feel.
    pub tuning: BottomAppBarTuning,
}

impl Default for BottomAppBarTokens {
    fn default() -> Self {
        Self {
            metrics: BottomAppBarMetrics::DESIGN,
            tuning: BottomAppBarTuning::derive(&BottomAppBarMetrics::DESIGN),
        }
    }
}

/// The bottom app bar's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BottomAppBarModel {
    /// Sizes.
    pub metrics: BottomAppBarMetrics,
    /// Feel.
    pub tuning: BottomAppBarTuning,
    /// Shown or hidden, and the progress.
    pub presence: Presence,
    /// The scroll offset the last reaction was made at.
    pub last: f32,
    /// The action button: 0 plus, 1 cross.
    pub fab: Tween,
    /// Keyboard focus: 0..items icons, items the action button.
    pub focus: usize,
}

impl BottomAppBarModel {
    /// At rest, shown or hidden.
    pub fn new(shown: bool) -> Self {
        let t = BottomAppBarTokens::default();
        Self {
            metrics: t.metrics,
            tuning: t.tuning,
            presence: Presence::new(shown),
            last: 0.,
            fab: Tween::rest(0.),
            focus: 0,
        }
    }
}

impl Motion for BottomAppBarModel {
    fn apply(&mut self, now: f64, input: Input) {
        let n = self.metrics.items;
        match input {
            Input::Open(shown) => self.presence.set(now, shown, &self.tuning.presence),
            Input::Scroll(y) if y > self.last + self.metrics.slop => {
                self.last = y;
                self.presence.set(now, false, &self.tuning.presence);
            }
            Input::Scroll(y) if y < self.last - self.metrics.slop => {
                self.last = y;
                self.presence.set(now, true, &self.tuning.presence);
            }
            Input::Pick(i) if i == n => {
                let to = if self.fab.to < 0.5 { 1. } else { 0. };
                self.fab.go(now, to, 0., self.tuning.morph, Curve::Io);
            }
            Input::Key(Key::Next) => self.focus = (self.focus + 1).min(n),
            Input::Key(Key::Prev) => self.focus = self.focus.saturating_sub(1),
            Input::Key(Key::First) => self.focus = 0,
            Input::Key(Key::Last) => self.focus = n,
            Input::Key(Key::Activate) => self.apply(now, Input::Pick(self.focus)),
            Input::Scroll(_)
            | Input::Pick(_)
            | Input::Hover(_)
            | Input::Key(Key::Escape | Key::TabNext | Key::TabPrev)
            | Input::Press(_)
            | Input::Move(_)
            | Input::Release => {}
        }
    }

    fn moving(&self, now: f64) -> bool {
        self.presence.moving(now) || !self.fab.done(now)
    }

    fn open(&self) -> bool {
        self.presence.open
    }

    fn parts(&self, now: f64, f: &Frame) -> Vec<Piece> {
        let m = &self.metrics;
        let s = f.scale;
        let e = self.presence.e(now);
        let bar_top = m.frame_h - m.bar_h;
        let slide = f.len(m.bar_h * (1. - e));
        let bar = moved(&f.rect(0., bar_top, m.frame_w, m.bar_h), 0., slide);
        let c = bar_top + m.bar_h / 2.;
        let rise = |r: f32| f.len(2. * m.base.u * (1. - r));
        let mut out = vec![Piece::fill("bar", bar, 0., Tone::Surface, 1.)];
        let mut rings = Vec::new();
        for i in 0..m.items {
            let r = self.presence.row(i, now);
            let cx = m.pad + m.base.target * (i as f32 + 0.5);
            let hit = moved(&f.about(cx, c, m.base.target, m.base.target), 0., slide);
            let keyed = f.ring && self.focus == i;
            out.push(Piece::key(
                hit,
                m.base.target * s / 2.,
                Tone::Surface,
                keyed,
            ));
            out.push(Piece::area("button", hit, 1.).hit(Hit::Item(i)));
            let icon = moved(&f.about(cx, c, m.icon, m.icon), 0., slide - rise(r));
            out.push(Piece::icon(
                "icon",
                icon,
                ICONS[i % ICONS.len()],
                Tone::Text,
                r,
            ));
            rings.push(hit);
        }
        let shown_y = bar_top + m.fab_inset();
        let hidden_y = m.frame_h - m.fab - 4. * m.base.u * 2.;
        let fab_y = lerp(hidden_y, shown_y, e);
        let fab_cx = m.frame_w - m.pad - m.fab / 2.;
        let fab = f.about(fab_cx, fab_y + m.fab / 2., m.fab, m.fab);
        out.push(
            Piece::fill("fab", fab, m.fab_r * s, Tone::Primary, 1.)
                .hit(Hit::Item(m.items))
                .lift(Lift::Md),
        );
        let fab_icon = IconSpec::Morph("plus", "x", self.fab.at(now).clamp(0., 1.));
        out.push(Piece::icon(
            "fab-icon",
            f.about(fab_cx, fab_y + m.fab / 2., m.icon, m.icon),
            fab_icon,
            Tone::OnPrimary,
            1.,
        ));
        rings.push(fab);
        let ring = f.len(2. * m.base.u + m.ring_w);
        let target = rings[self.focus.min(m.items)];
        let radius = if self.focus >= m.items {
            m.fab_r * s
        } else {
            m.base.target * s / 2.
        };
        out.push(Piece::ring(grown(&target, ring), radius + ring, f.ring));
        out
    }

    fn rules(&self) -> Vec<Rule> {
        let m = &self.metrics;
        let t = &self.tuning.presence;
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
                "Fitts: icon buttons are 44 × 44.",
                When::Spec,
                Measure::None,
            ),
            row(
                "bar",
                "bar height",
                m.bar_h,
                "fab + 2·2u = 64",
                "The action button and one small space around it (Material's docked toolbar is 64).",
                When::RestAtMax,
                Measure::Height("bar"),
            ),
            row(
                "bar",
                "bar width",
                m.frame_w,
                "frame = 300",
                "Spans the screen.",
                When::RestAtMax,
                Measure::Width("bar"),
            ),
            row(
                "button",
                "button size",
                b.target,
                "T",
                "Fitts.",
                When::Always,
                Measure::Width("button"),
            ),
            row(
                "fab",
                "action size",
                m.fab,
                "T + 6u = 56",
                "Material's 56 dp FAB: a target plus 6 px each side.",
                When::Always,
                Measure::Width("fab"),
            ),
            row(
                "fab",
                "inset above",
                m.fab_inset(),
                "(bar − fab)/2 = 4",
                "Centred in the bar: equal inset above and below.",
                When::RestAtMax,
                Measure::Distance(("bar", Side::Top), ("fab", Side::Top)),
            ),
            row(
                "fab",
                "inset below",
                m.fab_inset(),
                "(bar − fab)/2 = 4",
                "Equal inset.",
                When::RestAtMax,
                Measure::Distance(("fab", Side::Bottom), ("bar", Side::Bottom)),
            ),
            row(
                "fab",
                "inset right",
                m.pad,
                "4u = 8",
                "As the first icon's on the other side.",
                When::Always,
                Measure::Distance(("fab", Side::Right), ("bar", Side::Right)),
            ),
            row(
                "fab",
                "radius",
                m.fab_r,
                "8u = 16",
                "Material's FAB radius.",
                When::Spec,
                Measure::None,
            ),
            row(
                "fab",
                "elevation",
                0.,
                "theme.shadow.md",
                "The action button floats over the bar (theme `md`, Material's FAB level 3).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "enter",
                t.enter,
                ".2 s ease-out",
                "Encouraged #1 (the owner's surface .2 s).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "exit",
                t.exit,
                "enter × .8",
                "Exits about 20% faster.",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "icon stagger",
                t.stagger,
                "40 ms + 30 ms · icon",
                "Overlap: the bar moves first, its icons settle a beat later.",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "scroll slop",
                m.slop,
                "4u = 8 px",
                "Flutter's touch slop order of magnitude: small jitters do not hide the bar.",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "action morph",
                m.base.surface_in,
                ".2 s",
                "+ ↔ × on one skeleton (owner: morph icons).",
                When::Spec,
                Measure::None,
            ),
        ]
    }
}
