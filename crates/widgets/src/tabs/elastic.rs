// Ported from the owner's design: overlays.tsx `Tabs` and overlays.css `.ur-o-tabs`, `.ur-o-tab-ind`, `.ur-o-panel`
// (three equal tabs in a 4 px padded bed of 13 px radius, 36 px tall tabs, one indicator whose leading edge moves in
// 260 ms and whose trailing edge follows 60 ms later over 300 ms, a panel whose art and copy swap by overlapping
// layers that drift sideways). Changed ("calmer"): tab labels take the indicator's contrast colour by how much of the
// label it covers, so text never sits unreadable on the wrong ground mid-travel; the indicator is a solid colour role
// (Avoid #7), concentric with the bed (12 − 4 = 8). Added: fixed-step clock, whole-pixel edges, keyboard, focus ring.

//! The generic tabs: a bed of tabs, one indicator that travels and stretches between them, and a panel whose
//! content crossfades. Arrow keys, Home and End move the selection (roving focus).

use crate::overlays::{
    Content, Curve, Frame, Hit, Input, Key, Measure, Motion, OverlayBase, Piece, Rule, Side, Tone,
    Travel, Tween, When, Words, grown, hold, moved, overlap, row,
};
use crate::sizing::step;
use crate::slider::elastic::even_const;

/// Sizes, logical px; every default derives from [`OverlayBase`] ([`TabsMetrics::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabsMetrics {
    /// The base numbers.
    pub base: OverlayBase,
    /// Widget width: 300.
    pub frame_w: f32,
    /// Tabs: 3 (Hick's law).
    pub items: usize,
    /// The bed's padding: 2u = 4 (the owner's 4).
    pub pad: f32,
    /// One tab's least width: even(T·φ) = 72, a segment's; the widest of the tabs' words makes every tab wider.
    pub tab_w: f32,
    /// The bed's corner radius: 6u = 12 (the owner's 13).
    pub bed_r: f32,
    /// Gap bed to art: 12u = 24 (the owner's 22).
    pub gap: f32,
    /// Art size: T = 44 (the owner's 44).
    pub art: f32,
    /// Gap art to copy: 7u = 14 (the owner's 14).
    pub art_gap: f32,
    /// How far content drifts sideways while it swaps: 4u = 8.
    pub drift: f32,
    /// Focus ring width: u.
    pub ring_w: f32,
}

impl TabsMetrics {
    /// Every size from `b`.
    pub const fn derive(b: OverlayBase) -> Self {
        Self {
            base: b,
            frame_w: 300.,
            items: 3,
            pad: 2. * b.u,
            tab_w: even_const(b.target * b.phi),
            bed_r: step(6., b.u, b.target),
            gap: step(12., b.u, b.target),
            art: b.target,
            art_gap: step(7., b.u, b.target),
            drift: 4. * b.u,
            ring_w: b.u,
        }
    }

    /// The owner's design.
    pub const DESIGN: Self = Self::derive(OverlayBase::DEFAULT);

    /// Bed width: items·tab_w + 2·pad = 224.
    pub fn bed_w(&self) -> f32 {
        self.items as f32 * self.tab_w + 2. * self.pad
    }

    /// Tab height: T − 2·pad = 36 (the owner's 36).
    pub fn tab_h(&self) -> f32 {
        self.base.target - 2. * self.pad
    }

    /// Indicator radius: bed radius − padding = 8 (concentric).
    pub fn ind_r(&self) -> f32 {
        self.bed_r - self.pad
    }

    /// The width for `c`'s words: every tab holds the widest.
    pub(crate) fn fitted(self, c: &Content, words: Words) -> Self {
        let b = &self.base;
        let tab_w = hold(&c.items, b.font, b.label_pad(), self.tab_w, words);
        let m = Self { tab_w, ..self };
        Self {
            frame_w: m.frame_w.max(m.bed_w()),
            ..m
        }
    }

    /// The tabs alone, sharing `width`.
    pub(crate) fn sharing(self, width: f32) -> Self {
        Self {
            frame_w: width,
            tab_w: ((width - 2. * self.pad) / self.items.max(1) as f32).max(0.),
            ..self
        }
    }

    /// The room a label has in its tab: 2u from each side.
    pub(crate) fn label_room(&self) -> f32 {
        self.tab_w - 4. * self.base.u
    }

    /// The widget's box.
    pub fn frame(&self) -> (f32, f32) {
        (
            self.frame_w,
            self.base.target + self.gap + self.art + self.art_gap + self.base.row(),
        )
    }
}

impl Default for TabsMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel: the base's travel and fade times.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabsTuning {
    /// Leading edge time, s.
    pub lead: f32,
    /// Trailing edge time, s.
    pub trail: f32,
    /// The copy's crossfade time, s.
    pub swap: f32,
}

impl TabsTuning {
    /// The feel from `m`.
    pub const fn derive(m: &TabsMetrics) -> Self {
        Self {
            lead: m.base.lead,
            trail: m.base.trail,
            swap: m.base.detail_in,
        }
    }
}

/// `theme.parts.tabs`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabsTokens {
    /// Sizes.
    pub metrics: TabsMetrics,
    /// The feel.
    pub tuning: TabsTuning,
}

impl Default for TabsTokens {
    fn default() -> Self {
        Self {
            metrics: TabsMetrics::DESIGN,
            tuning: TabsTuning::derive(&TabsMetrics::DESIGN),
        }
    }
}

/// The tabs' state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabsModel {
    /// Sizes.
    pub metrics: TabsMetrics,
    /// Feel.
    pub tuning: TabsTuning,
    /// The selected tab (and the focused one: roving focus).
    pub selected: usize,
    /// Which way the last move went: +1 right, −1 left.
    pub dir: f32,
    /// The indicator's left and right edges, px from the bed's left.
    pub ind: Travel,
    /// Each tab's content layer: 1 on the selected one.
    pub layers: [Tween; 8],
}

impl TabsModel {
    /// At rest on tab `i`.
    pub fn new(i: usize) -> Self {
        let t = TabsTokens::default();
        let m = t.metrics;
        let mut layers = [Tween::rest(0.); 8];
        layers[i] = Tween::rest(1.);
        let (a, b) = Self::span(&m, i);
        Self {
            metrics: m,
            tuning: t.tuning,
            selected: i,
            dir: 1.,
            ind: Travel::at(a, b),
            layers,
        }
    }

    /// At rest on tab `i`, laid out by `metrics` (another tab count or width than the theme's).
    pub fn sized(metrics: TabsMetrics, i: usize) -> Self {
        let (a, b) = Self::span(&metrics, i);
        Self {
            metrics,
            ind: Travel::at(a, b),
            ..Self::new(i)
        }
    }

    fn span(m: &TabsMetrics, i: usize) -> (f32, f32) {
        let a = m.pad + i as f32 * m.tab_w;
        (a, a + m.tab_w)
    }

    fn select(&mut self, now: f64, i: usize) {
        let i = i.min(self.metrics.items - 1);
        if i == self.selected {
            return;
        }
        self.dir = if i > self.selected { 1. } else { -1. };
        self.selected = i;
        let (a, b) = Self::span(&self.metrics, i);
        let base = OverlayBase {
            lead: self.tuning.lead,
            trail: self.tuning.trail,
            ..self.metrics.base
        };
        self.ind.go(now, a, b, &base);
        for (k, layer) in self.layers.iter_mut().enumerate() {
            layer.go(
                now,
                f32::from(u8::from(k == i)),
                0.,
                self.tuning.swap,
                Curve::Ease,
            );
        }
    }
}

impl Motion for TabsModel {
    fn apply(&mut self, now: f64, input: Input) {
        let n = self.metrics.items;
        match input {
            Input::Pick(i) => self.select(now, i),
            Input::Key(Key::Next) => self.select(now, (self.selected + 1).min(n - 1)),
            Input::Key(Key::Prev) => self.select(now, self.selected.saturating_sub(1)),
            Input::Key(Key::First) => self.select(now, 0),
            Input::Key(Key::Last) => self.select(now, n - 1),
            Input::Open(_)
            | Input::Hover(_)
            | Input::Key(Key::Escape | Key::Activate | Key::TabNext | Key::TabPrev)
            | Input::Scroll(_)
            | Input::Press(_)
            | Input::Move(_)
            | Input::Release => {}
        }
    }

    fn moving(&self, now: f64) -> bool {
        self.ind.moving(now) || self.layers.iter().any(|l| !l.done(now))
    }

    fn open(&self) -> bool {
        true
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
        let size = m.base.font;
        let rh = m.base.row();
        let bx = (m.frame_w - m.bed_w()) / 2.;
        let (a, b) = self.ind.edges(now);
        let c = m.base.target / 2.;
        let mut out = vec![Piece::fill(
            "bed",
            f.rect(bx, 0., m.bed_w(), m.base.target),
            m.bed_r * s,
            Tone::Track,
            1.,
        )];
        for i in 0..m.items {
            let (l, _) = Self::span(m, i);
            out.push(
                Piece::fill(
                    "tab",
                    f.rect(bx + l, m.pad, m.tab_w, m.tab_h()),
                    m.ind_r() * s,
                    Tone::Track,
                    1.,
                )
                .hit(Hit::Item(i)),
            );
        }
        let ind = f.rect(bx + a, m.pad, b - a, m.tab_h());
        out.push(Piece::fill(
            "indicator",
            ind,
            m.ind_r() * s,
            Tone::Primary,
            1.,
        ));
        let item = |i: usize| f.content.items.get(i).cloned().unwrap_or_default();
        for i in 0..m.items {
            let (l, r) = Self::span(m, i);
            let label = item(i);
            let w = (f.measure)(&label, size);
            let (tl, tr) = (l + (m.tab_w - w) / 2., l + (m.tab_w + w) / 2.);
            out.push(
                Piece::text(
                    "label",
                    f.line(bx + tl, c, &label, size, rh),
                    &label,
                    size,
                    Tone::OnTrack,
                    1.,
                )
                .blend(Tone::OnPrimary, overlap(tl, tr, a, b)),
            );
            let _ = r;
        }
        let ay = m.base.target + m.gap;
        let art_cx = m.frame_w / 2.;
        let radii = [7. * m.base.u, m.art / 2., 3. * m.base.u];
        for i in 0..m.items {
            let fade = self.layers[i].at(now).clamp(0., 1.);
            let side = if i == self.selected {
                self.dir
            } else {
                -self.dir
            };
            let dx = f.len(side * m.drift * (1. - fade));
            let art = moved(&f.about(art_cx, ay + m.art / 2., m.art, m.art), dx, 0.);
            out.push(Piece::fill(
                "art",
                art,
                radii[i.min(2)] * s,
                Tone::Swatch(i as u8),
                fade,
            ));
            let copy = f.content.lines.get(i).cloned().unwrap_or_default();
            let cb = f.centred(art_cx, ay + m.art + m.art_gap + rh / 2., &copy, size, rh);
            out.push(Piece::text(
                "copy",
                moved(&cb, dx, 0.),
                &copy,
                size,
                Tone::Muted,
                fade,
            ));
        }
        let ring = f.len(2. * m.base.u + m.ring_w);
        out.push(Piece::ring(grown(&ind, ring), m.ind_r() * s + ring, f.ring));
        out
    }

    fn rules(&self) -> Vec<Rule> {
        let m = &self.metrics;
        let t = &self.tuning;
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
                "Fitts: the bed is one target tall.",
                When::Spec,
                Measure::None,
            ),
            row(
                "bed",
                "bed height",
                b.target,
                "T",
                "Fitts.",
                When::Always,
                Measure::Height("bed"),
            ),
            row(
                "bed",
                "bed width",
                m.bed_w(),
                "items·tab_w + 2·pad",
                "Equal tabs; the owner's bed is three 1fr columns.",
                When::Spec,
                Measure::None,
            ),
            row(
                "bed",
                "bed radius",
                m.bed_r,
                "6u = 12",
                "The owner's 13 to the grid.",
                When::Spec,
                Measure::None,
            ),
            row(
                "tab",
                "tab height",
                m.tab_h(),
                "T − 2·pad = 36",
                "The owner's 36 px tabs, so bed height = T.",
                When::Always,
                Measure::Height("tab"),
            ),
            row(
                "tab",
                "least tab width",
                m.tab_w,
                "even(T·φ) = 72",
                "A segment's least width; the widest label with 9u on each side makes every tab wider, never a selection.",
                When::Spec,
                Measure::None,
            ),
            row(
                "indicator",
                "indicator height",
                m.tab_h(),
                "= tab height",
                "The indicator fills its tab's height in every frame; only its width stretches.",
                When::Always,
                Measure::Height("indicator"),
            ),
            row(
                "indicator",
                "indicator width at rest",
                m.tab_w,
                "= tab width",
                "At rest it exactly covers its tab (no gap, no overhang).",
                When::Spec,
                Measure::None,
            ),
            row(
                "indicator",
                "inset above",
                m.pad,
                "pad = 2u = 4",
                "Equal inset on every side (the owner's 4).",
                When::Always,
                Measure::Distance(("bed", Side::Top), ("indicator", Side::Top)),
            ),
            row(
                "indicator",
                "inset below",
                m.pad,
                "pad",
                "Equal inset.",
                When::Always,
                Measure::Distance(("indicator", Side::Bottom), ("bed", Side::Bottom)),
            ),
            row(
                "indicator",
                "radius",
                m.ind_r(),
                "bed_r − pad = 8",
                "Concentric radii: outer = inner + inset.",
                When::Spec,
                Measure::None,
            ),
            row(
                "tab",
                "tab height constant",
                m.tab_h(),
                "T − 2·pad",
                "A widget never changes size or moves its slot centre with its state: measured in every frame, red at 0.5 px.",
                When::Always,
                Measure::Height("tab"),
            ),
            row(
                "label",
                "label slot centre constant",
                0.,
                "label centre − bed centre",
                "A widget never changes size or moves its slot centre with its state: measured in every frame, red at 0.5 px.",
                When::Always,
                Measure::Distance(("bed", Side::CentreY), ("label", Side::CentreY)),
            ),
            row(
                "motion",
                "leading edge",
                t.lead,
                ".26 s ease in-out",
                "Encouraged #20: one shared indicator; the leading edge moves first (the owner's .26 s).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "trailing edge",
                t.trail,
                ".3 s after .06 s",
                "It stretches on the way and shrinks on arrival (the owner's .3 s with .06 s delay).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "content swap",
                t.swap,
                ".24 s",
                "Overlap: the old layer leaves while the new one arrives, drifting 8 px the way the selection moved; an interruption retargets from the current opacity.",
                When::Spec,
                Measure::None,
            ),
        ]
    }
}
