// Ported from the owner's design: overlays.css surface presence (200 ms ease-out in, 160 ms ease-in out, details 40 ms
// later and 30 ms apart: Overlap) and the shared selection ring of `Cards` (one shape glides between choices), applied
// to a floating toolbar. The owner's design has no toolbar; every number is derived. Added: fixed-step clock,
// whole-pixel edges, keyboard, focus ring.

//! The generic floating toolbar: a capsule of tools that rises into place; one circle travels and stretches to the
//! selected tool.

use crate::overlays::{
    Content, Frame, Hit, IconSpec, Input, Key, Lift, Measure, Motion, OverlayBase, Piece, Presence,
    PresenceTuning, Rule, Side, Tone, Travel, When, Words, grown, hold, moved, overlap, row,
};
use crate::sizing::step;

const ICONS: [IconSpec; 4] = [
    IconSpec::Name("bold"),
    IconSpec::Name("italic"),
    IconSpec::Name("link"),
    IconSpec::Name("more-horizontal"),
];

/// Sizes, logical px; every default derives from [`OverlayBase`] ([`ToolbarMetrics::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarMetrics {
    /// The base numbers.
    pub base: OverlayBase,
    /// Widget width: 300.
    pub frame_w: f32,
    /// Widget height: 140.
    pub frame_h: f32,
    /// Tools: 4.
    pub items: usize,
    /// The capsule's padding: 3u = 6.
    pub pad: f32,
    /// Least trigger width: T = 44; its words make it wider.
    pub trigger_w: f32,
    /// Gap capsule to the frame's bottom: 4u = 8.
    pub below: f32,
    /// How far the capsule rises: 10u = 20.
    pub rise: f32,
    /// Icon box: 12u = 24.
    pub icon: f32,
    /// Focus ring width: u.
    pub ring_w: f32,
}

impl ToolbarMetrics {
    /// Every size from `b`.
    pub const fn derive(b: OverlayBase) -> Self {
        Self {
            base: b,
            frame_w: 300.,
            frame_h: 140.,
            items: 4,
            pad: step(3., b.u, b.target),
            trigger_w: b.target,
            below: step(4., b.u, b.target),
            rise: 10. * b.u,
            icon: step(12., b.u, b.target),
            ring_w: b.u,
        }
    }

    /// The owner's design.
    pub const DESIGN: Self = Self::derive(OverlayBase::DEFAULT);

    /// Capsule height: T + 2·pad = 56.
    pub fn bar_h(&self) -> f32 {
        self.base.target + 2. * self.pad
    }

    /// Capsule width: items·T + 2·pad = 188.
    pub fn bar_w(&self) -> f32 {
        self.items as f32 * self.base.target + 2. * self.pad
    }

    /// The trigger's width for `c`'s words.
    pub(crate) fn fitted(self, c: &Content, words: Words) -> Self {
        let b = &self.base;
        Self {
            trigger_w: hold([&c.action], b.font, b.label_pad(), self.trigger_w, words),
            ..self
        }
    }

    /// The widget's box.
    pub fn frame(&self) -> (f32, f32) {
        (self.frame_w, self.frame_h)
    }
}

impl Default for ToolbarMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarTuning {
    /// How the capsule and its tools come and go.
    pub presence: PresenceTuning,
}

impl ToolbarTuning {
    /// The feel from `m`.
    pub const fn derive(m: &ToolbarMetrics) -> Self {
        Self {
            presence: PresenceTuning::surface(&m.base),
        }
    }
}

/// `theme.parts.floating_toolbar`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarTokens {
    /// Sizes.
    pub metrics: ToolbarMetrics,
    /// The feel.
    pub tuning: ToolbarTuning,
}

impl Default for ToolbarTokens {
    fn default() -> Self {
        Self {
            metrics: ToolbarMetrics::DESIGN,
            tuning: ToolbarTuning::derive(&ToolbarMetrics::DESIGN),
        }
    }
}

/// Where keyboard focus is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// On the trigger.
    Trigger,
    /// On tool `i`.
    Tool(usize),
}

/// The toolbar's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarModel {
    /// Sizes.
    pub metrics: ToolbarMetrics,
    /// Feel.
    pub tuning: ToolbarTuning,
    /// Shown or hidden, and the progress.
    pub presence: Presence,
    /// The selected tool.
    pub selected: usize,
    /// The circle's edges, px from the capsule's left.
    pub ind: Travel,
    /// Keyboard focus.
    pub focus: Focus,
}

impl ToolbarModel {
    /// At rest, shown or hidden.
    pub fn new(shown: bool) -> Self {
        let t = ToolbarTokens::default();
        let (a, b) = Self::span(&t.metrics, 0);
        Self {
            metrics: t.metrics,
            tuning: t.tuning,
            presence: Presence::new(shown),
            selected: 0,
            ind: Travel::at(a, b),
            focus: Focus::Trigger,
        }
    }

    fn span(m: &ToolbarMetrics, i: usize) -> (f32, f32) {
        let a = m.pad + i as f32 * m.base.target;
        (a, a + m.base.target)
    }

    fn select(&mut self, now: f64, i: usize) {
        let i = i.min(self.metrics.items - 1);
        self.focus = Focus::Tool(i);
        if i != self.selected {
            self.selected = i;
            let (a, b) = Self::span(&self.metrics, i);
            self.ind.go(now, a, b, &self.metrics.base);
        }
    }
}

impl Motion for ToolbarModel {
    fn apply(&mut self, now: f64, input: Input) {
        let n = self.metrics.items;
        let shown = self.presence.open;
        match (input, self.focus) {
            (Input::Open(o), _) => {
                self.presence.set(now, o, &self.tuning.presence);
                self.focus = if o {
                    Focus::Tool(self.selected)
                } else {
                    Focus::Trigger
                };
            }
            (Input::Pick(i), _) => self.select(now, i),
            (Input::Key(Key::Escape), _) => self.apply(now, Input::Open(false)),
            (Input::Key(Key::Activate), Focus::Trigger) => self.apply(now, Input::Open(!shown)),
            (Input::Key(Key::Activate), Focus::Tool(i)) => self.select(now, i),
            (Input::Key(Key::Next), Focus::Tool(i)) => self.focus = Focus::Tool((i + 1).min(n - 1)),
            (Input::Key(Key::Prev), Focus::Tool(i)) => {
                self.focus = Focus::Tool(i.saturating_sub(1))
            }
            (Input::Key(Key::First), Focus::Tool(_)) => self.focus = Focus::Tool(0),
            (Input::Key(Key::Last), Focus::Tool(_)) => self.focus = Focus::Tool(n - 1),
            (Input::Key(Key::Next | Key::Prev | Key::First | Key::Last), Focus::Trigger)
            | (Input::Key(Key::TabNext | Key::TabPrev), _)
            | (
                Input::Hover(_)
                | Input::Scroll(_)
                | Input::Press(_)
                | Input::Move(_)
                | Input::Release,
                _,
            ) => {}
        }
    }

    fn moving(&self, now: f64) -> bool {
        self.presence.moving(now) || self.ind.moving(now)
    }

    fn open(&self) -> bool {
        self.presence.open
    }

    fn chosen(&self) -> usize {
        self.selected
    }

    fn settle(&mut self) {
        self.ind.settle(Self::span(&self.metrics, self.selected));
    }

    fn parts(&self, now: f64, f: &Frame) -> Vec<Piece> {
        let m = &self.metrics;
        let s = f.scale;
        let e = self.presence.e(now);
        let size = m.base.font;
        let rh = m.base.row();
        let t = m.base.target;
        let tx = (m.frame_w - m.trigger_w) / 2.;
        let trigger = f.rect(tx, 0., m.trigger_w, t);
        let lift = f.len(m.rise * (1. - e));
        let (bl, bt) = (
            (m.frame_w - m.bar_w()) / 2.,
            m.frame_h - m.below - m.bar_h(),
        );
        let bar = moved(&f.rect(bl, bt, m.bar_w(), m.bar_h()), 0., lift);
        let (a, b) = self.ind.edges(now);
        let cy = bt + m.bar_h() / 2.;
        let ind = moved(&f.rect(bl + a, bt + m.pad, b - a, t), 0., lift);
        let action = f.content.action.clone();
        let mut out = vec![
            Piece::fill("trigger", trigger, 6. * m.base.u * s, Tone::Secondary, 1.)
                .hit(Hit::Trigger),
            Piece::text(
                "trigger-label",
                f.centred(tx + m.trigger_w / 2., t / 2., &action, size, rh),
                &action,
                size,
                Tone::OnSecondary,
                1.,
            ),
            Piece::fill("bar", bar, m.bar_h() * s / 2., Tone::Surface, e)
                .hit(Hit::Panel)
                .lift(Lift::Md),
        ];
        if let Focus::Tool(i) = self.focus {
            let (ia, _) = Self::span(m, i.min(m.items - 1));
            let on = moved(&f.about(bl + ia + t / 2., cy, t, t), 0., lift);
            out.push(Piece::key(on, t * s / 2., Tone::Surface, f.ring && e >= 1.));
        }
        out.push(Piece::fill("indicator", ind, t * s / 2., Tone::Primary, e));
        let mut rings = Vec::new();
        for i in 0..m.items {
            let r = self.presence.row(i, now);
            let (ia, ib) = Self::span(m, i);
            let cx = bl + ia + t / 2.;
            let hit = moved(&f.about(cx, cy, t, t), 0., lift);
            out.push(Piece::area("tool", hit, e).hit(Hit::Item(i)));
            rings.push(hit);
            let up = moved(
                &f.about(cx, cy, m.icon, m.icon),
                0.,
                lift - f.len(2. * m.base.u * (1. - r)),
            );
            out.push(
                Piece::icon("icon", up, ICONS[i % ICONS.len()], Tone::Muted, r)
                    .blend(Tone::OnPrimary, overlap(ia, ib, a, b)),
            );
        }
        let ring = f.len(2. * m.base.u + m.ring_w);
        let (target, radius) = match self.focus {
            Focus::Trigger => (trigger, 6. * m.base.u),
            Focus::Tool(i) => (rings[i.min(m.items - 1)], t / 2.),
        };
        out.push(Piece::ring(grown(&target, ring), radius * s + ring, f.ring));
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
                "Fitts: each tool is 44 × 44.",
                When::Spec,
                Measure::None,
            ),
            row(
                "bar",
                "capsule height",
                m.bar_h(),
                "T + 2·pad = 56",
                "A target plus equal padding.",
                When::RestAtMax,
                Measure::Height("bar"),
            ),
            row(
                "bar",
                "capsule width",
                m.bar_w(),
                "items·T + 2·pad = 188",
                "Hick: 4 tools.",
                When::RestAtMax,
                Measure::Width("bar"),
            ),
            row(
                "bar",
                "capsule radius",
                m.bar_h() / 2.,
                "bar_h / 2",
                "A real capsule (Avoid #1 allows it): a floating toolbar is one.",
                When::RestAtMax,
                Measure::Radius("bar"),
            ),
            row(
                "indicator",
                "circle size",
                b.target,
                "T",
                "Concentric with the capsule: 28 − 6 = 22 = T/2.",
                When::Rest,
                Measure::Width("indicator"),
            ),
            row(
                "indicator",
                "inset above",
                m.pad,
                "pad = 3u = 6",
                "Equal inset on every side.",
                When::RestAtMax,
                Measure::Distance(("bar", Side::Top), ("indicator", Side::Top)),
            ),
            row(
                "indicator",
                "inset below",
                m.pad,
                "pad",
                "Equal inset.",
                When::RestAtMax,
                Measure::Distance(("indicator", Side::Bottom), ("bar", Side::Bottom)),
            ),
            row(
                "bar",
                "gap to the bottom",
                m.below,
                "4u = 8",
                "A grid multiple above the screen edge.",
                When::RestAtMax,
                Measure::None,
            ),
            row(
                "bar",
                "elevation",
                0.,
                "theme.shadow.md",
                "Floating over content (theme `md`): a toolbar hovers like a menu; depth from a shadow, never a border (Avoid #8).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "enter",
                t.enter,
                ".2 s ease-out",
                "Encouraged #1 (the owner's .2 s).",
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
                "tool stagger",
                t.stagger,
                "40 ms + 30 ms · tool",
                "Overlap: the capsule moves first, its tools settle a beat later.",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "circle travel",
                b.lead,
                ".26 s / .3 s after .06 s",
                "Encouraged #20: one shared indicator, leading edge first (the owner's tab indicator).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "rise",
                m.rise,
                "10u = 20 px",
                "Rises into place, no bounce (Encouraged #13).",
                When::Spec,
                Measure::None,
            ),
        ]
    }
}
