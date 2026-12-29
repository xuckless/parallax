// Ported from the owner's design: overlays.tsx `Tabs` indicator (one shape, leading edge 260 ms, trailing edge 300 ms
// after 60 ms) and `Cards` ring (one selection ring glides between cards), applied to a bottom tab bar of icons and
// labels. Changed ("calmer"): the indicator is a real capsule (the Material 3 navigation indicator; Avoid #1 allows
// a real capsule), icon and label take the selected colour by how far the indicator has covered them.
// Added: fixed-step clock, whole-pixel edges, keyboard, focus ring, derived sizes.

//! The generic tab bar: a bottom bar of icon-and-label destinations and one capsule that travels and stretches to the
//! selected one.

use crate::overlays::{
    Content, Frame, Hit, IconSpec, Input, Key, Measure, Motion, OverlayBase, Piece, Rule, Side,
    Tone, Travel, When, Words, grown, hold, overlap, row,
};
use crate::sizing::step;
use crate::slider::elastic::even_const;

/// The harness's icons, for its four destinations; an app's bar has the app's.
const ICONS: [IconSpec; 4] = [
    IconSpec::Name("home"),
    IconSpec::Name("search"),
    IconSpec::Name("bookmark"),
    IconSpec::Name("user"),
];

/// Sizes, logical px; every default derives from [`OverlayBase`] ([`TabBarMetrics::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabBarMetrics {
    /// The base numbers.
    pub base: OverlayBase,
    /// Destinations: 4 (Hick's law; Material allows 3 to 5).
    pub items: usize,
    /// Column width: even(T·φ) = 72.
    pub col_w: f32,
    /// Bar height: top + indicator + gap + label + top = 64 (Material's navigation bar).
    pub bar_h: f32,
    /// Indicator height: even(T/√2) = 32.
    pub ind_h: f32,
    /// Indicator width: even(ind_h·φ) = 52.
    pub ind_w: f32,
    /// Space above the indicator, and under the label: 3u = 6.
    pub top: f32,
    /// Gap indicator to label: 2u = 4.
    pub gap: f32,
    /// Icon box: 12u = 24.
    pub icon: f32,
    /// Label font: 12 (Material's label-medium).
    pub label_font: f32,
    /// Focus ring width: u.
    pub ring_w: f32,
}

impl TabBarMetrics {
    /// Every size from `b`.
    pub const fn derive(b: OverlayBase) -> Self {
        let col_w = even_const(b.target * b.phi);
        let ind_h = even_const(b.target / b.line);
        let (top, gap, label_font) = (step(3., b.u, b.target), 2. * b.u, 12.);
        Self {
            base: b,
            items: 4,
            col_w,
            bar_h: top + ind_h + gap + even_const(label_font * b.line) + top,
            ind_h,
            ind_w: even_const(ind_h * b.phi),
            top,
            gap,
            icon: step(12., b.u, b.target),
            label_font,
            ring_w: b.u,
        }
    }

    /// The owner's design.
    pub const DESIGN: Self = Self::derive(OverlayBase::DEFAULT);

    /// Label row: even(font·√2) = 16.
    pub const fn label_row(&self) -> f32 {
        even_const(self.label_font * self.base.line)
    }

    /// Bar width: items · column.
    pub fn bar_w(&self) -> f32 {
        self.items as f32 * self.col_w
    }

    /// Space under the label: bar − top − indicator − gap − label = 6.
    pub fn bottom(&self) -> f32 {
        self.bar_h - self.top - self.ind_h - self.gap - self.label_row()
    }

    /// The sizes for `c`'s words. Under icons a column holds the widest word; without them the word sits in the
    /// indicator, which is as wide and tall as it needs, and the bar loses the label's row.
    pub(crate) fn fitted(self, c: &Content, icons: bool, words: Words) -> Self {
        let b = &self.base;
        match icons {
            true => Self {
                col_w: hold(&c.items, self.label_font, 2. * b.u, self.col_w, words),
                ..self
            },
            false => {
                let ind_h = self.ind_h.max(self.label_row() + 4. * b.u);
                let ind_w = hold(&c.items, self.label_font, b.label_pad(), self.ind_w, words);
                let bar_h = b.target.max(ind_h + 2. * self.top);
                Self {
                    ind_h,
                    ind_w,
                    top: (bar_h - ind_h) / 2.,
                    col_w: self.col_w.max(ind_w + 2. * b.u),
                    bar_h,
                    ..self
                }
            }
        }
    }

    /// The bar over `width`: its columns share it.
    pub(crate) fn sharing(self, width: f32) -> Self {
        let col_w = width / self.items.max(1) as f32;
        Self {
            col_w,
            ind_w: self.ind_w.min(col_w),
            ..self
        }
    }

    /// The room a label has: its column less 2u on each side, or the indicator less its round ends' share.
    pub(crate) fn label_room(&self, icons: bool) -> f32 {
        match icons {
            true => self.col_w - 4. * self.base.u,
            false => self.ind_w - 8. * self.base.u,
        }
    }

    /// The widget's box.
    pub fn frame(&self) -> (f32, f32) {
        (self.bar_w(), self.bar_h)
    }
}

impl Default for TabBarMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabBarTuning {
    /// Leading edge time, s.
    pub lead: f32,
    /// Trailing edge time, s.
    pub trail: f32,
}

impl TabBarTuning {
    /// The feel from `m`.
    pub const fn derive(m: &TabBarMetrics) -> Self {
        Self {
            lead: m.base.lead,
            trail: m.base.trail,
        }
    }
}

/// `theme.parts.tab_bar`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabBarTokens {
    /// Sizes.
    pub metrics: TabBarMetrics,
    /// The feel.
    pub tuning: TabBarTuning,
}

impl Default for TabBarTokens {
    fn default() -> Self {
        Self {
            metrics: TabBarMetrics::DESIGN,
            tuning: TabBarTuning::derive(&TabBarMetrics::DESIGN),
        }
    }
}

/// The tab bar's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabBarModel {
    /// Sizes.
    pub metrics: TabBarMetrics,
    /// Feel.
    pub tuning: TabBarTuning,
    /// The selected destination.
    pub selected: usize,
    /// The indicator's edges, px from the bar's left.
    pub ind: Travel,
}

impl TabBarModel {
    /// At rest on `i`.
    pub fn new(i: usize) -> Self {
        let t = TabBarTokens::default();
        let (a, b) = Self::span(&t.metrics, i);
        Self {
            metrics: t.metrics,
            tuning: t.tuning,
            selected: i,
            ind: Travel::at(a, b),
        }
    }

    fn span(m: &TabBarMetrics, i: usize) -> (f32, f32) {
        let a = i as f32 * m.col_w + (m.col_w - m.ind_w) / 2.;
        (a, a + m.ind_w)
    }

    fn select(&mut self, now: f64, i: usize) {
        let i = i.min(self.metrics.items - 1);
        if i != self.selected {
            self.selected = i;
            let (a, b) = Self::span(&self.metrics, i);
            let base = OverlayBase {
                lead: self.tuning.lead,
                trail: self.tuning.trail,
                ..self.metrics.base
            };
            self.ind.go(now, a, b, &base);
        }
    }

    /// What is drawn, with `icons` over the words, in order; none: the words alone.
    pub(crate) fn drawn(&self, now: f64, f: &Frame, icons: &[IconSpec]) -> Vec<Piece> {
        let m = &self.metrics;
        let s = f.scale;
        let (a, b) = self.ind.edges(now);
        let ind_c = m.top + m.ind_h / 2.;
        // Without icons the words stand where the icons would: in the indicator, in its colour.
        let (label_c, label_on) = match icons {
            [] => (ind_c, Tone::OnPrimary),
            _ => (m.top + m.ind_h + m.gap + m.label_row() / 2., Tone::Text),
        };
        let mut out = vec![Piece::fill(
            "bar",
            f.rect(0., 0., m.bar_w(), m.bar_h),
            0.,
            Tone::Surface,
            1.,
        )];
        for i in 0..m.items {
            out.push(
                Piece::area(
                    "column",
                    f.rect(i as f32 * m.col_w, 0., m.col_w, m.bar_h),
                    1.,
                )
                .hit(Hit::Item(i)),
            );
        }
        let ind = f.rect(a, m.top, b - a, m.ind_h);
        out.push(Piece::fill(
            "indicator",
            ind,
            m.ind_h * s / 2.,
            Tone::Primary,
            1.,
        ));
        for i in 0..m.items {
            let (l, r) = Self::span(m, i);
            let covered = overlap(l, r, a, b);
            let cx = i as f32 * m.col_w + m.col_w / 2.;
            if let Some(icon) = icons.get(i) {
                out.push(
                    Piece::icon(
                        "icon",
                        f.about(cx, ind_c, m.icon, m.icon),
                        *icon,
                        Tone::Muted,
                        1.,
                    )
                    .blend(Tone::OnPrimary, covered),
                );
            }
            let label = f.content.items.get(i).cloned().unwrap_or_default();
            out.push(
                Piece::text(
                    "label",
                    f.centred(cx, label_c, &label, m.label_font, m.label_row()),
                    &label,
                    m.label_font,
                    Tone::Muted,
                    1.,
                )
                .blend(label_on, covered),
            );
        }
        let ring = f.len(2. * m.base.u + m.ring_w);
        out.push(Piece::ring(
            grown(&ind, ring),
            m.ind_h * s / 2. + ring,
            f.ring,
        ));
        out
    }
}

impl Motion for TabBarModel {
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
        self.ind.moving(now)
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
        self.drawn(now, f, &ICONS)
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
                "Fitts: a whole column (72 × 64) is the target.",
                When::Spec,
                Measure::None,
            ),
            row(
                "column",
                "least column width",
                m.col_w,
                "even(T·φ) = 72",
                "Golden ratio over the target; ≥ T on both axes. A longer word widens every column; an app's bar shares its width out.",
                When::Spec,
                Measure::None,
            ),
            row(
                "column",
                "column height",
                m.bar_h,
                "top + ind + gap + label + top = 64",
                "What is in it and one space above and below (Material's bar is 64).",
                When::Always,
                Measure::Height("column"),
            ),
            row(
                "bar",
                "bar width",
                m.bar_w(),
                "items · column = 288",
                "Hick: 4 destinations.",
                When::Spec,
                Measure::None,
            ),
            row(
                "indicator",
                "indicator height",
                m.ind_h,
                "even(T/√2) = 32",
                "√2 below the target (Material's 32).",
                When::Always,
                Measure::Height("indicator"),
            ),
            row(
                "indicator",
                "indicator width at rest",
                m.ind_w,
                "even(ind_h·φ) = 52",
                "Golden ratio (Material's 64 does not fit a 72 column with room to stretch).",
                When::Rest,
                Measure::Width("indicator"),
            ),
            row(
                "indicator",
                "indicator radius",
                m.ind_h / 2.,
                "ind_h / 2",
                "A real capsule (Avoid #1 allows it): Material's navigation indicator.",
                When::Always,
                Measure::Radius("indicator"),
            ),
            row(
                "indicator",
                "space above",
                m.top,
                "3u = 6",
                "Material's 6 dp above its indicator in the 64 dp bar.",
                When::Always,
                Measure::Distance(("bar", Side::Top), ("indicator", Side::Top)),
            ),
            row(
                "indicator",
                "label gap",
                m.gap,
                "2u = 4",
                "Material's 4 dp between indicator and label.",
                When::Always,
                Measure::None,
            ),
            row(
                "label",
                "space below",
                m.bottom(),
                "bar − top − ind − gap − label = 6",
                "As above the indicator.",
                When::Spec,
                Measure::None,
            ),
            row(
                "column",
                "column size constant: height",
                m.bar_h,
                "top + ind + gap + label + top = 64",
                "A widget never changes size or moves its slot centre with its state: measured in every frame, red at 0.5 px.",
                When::Always,
                Measure::Height("column"),
            ),
            row(
                "icon",
                "icon slot centre constant",
                m.top + m.ind_h / 2.,
                "top + ind_h/2",
                "A widget never changes size or moves its slot centre with its state: measured in every frame, red at 0.5 px.",
                When::Always,
                Measure::Distance(("bar", Side::Top), ("icon", Side::CentreY)),
            ),
            row(
                "label",
                "label slot centre constant",
                m.top + m.ind_h + m.gap + m.label_row() / 2.,
                "top + ind_h + gap + row/2",
                "A widget never changes size or moves its slot centre with its state: measured in every frame, red at 0.5 px.",
                When::Always,
                Measure::Distance(("bar", Side::Top), ("label", Side::CentreY)),
            ),
            row(
                "motion",
                "leading edge",
                t.lead,
                ".26 s",
                "Encouraged #20: shared indicator, leading edge first (the owner's .26 s).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "trailing edge",
                t.trail,
                ".3 s after .06 s",
                "Stretches on the way, shrinks on arrival (the owner's .3 s, .06 s delay).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "colour follows",
                0.,
                "overlap(indicator, icon)",
                "The icon's and label's colour follow the indicator's coverage, not a clock: never unreadable mid-travel.",
                When::Spec,
                Measure::None,
            ),
        ]
    }
}
