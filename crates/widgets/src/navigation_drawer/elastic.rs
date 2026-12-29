// Ported from the owner's design: touch-physics.ts (`band`, `springStep`: follow the finger, rubber band past an end,
// spring to rest with the release velocity carried) and the sheet timings of overlays.css (300 ms in, 210 ms out),
// applied to a navigation drawer. The owner's design has no drawer; every number is derived. Changed ("calmer"): a
// critically damped spring (no overshoot), the band only at the open end. Added: fixed-step clock, whole-pixel edges,
// rows that arrive as the panel opens (Overlap, driven by the panel's position so they follow a finger too),
// keyboard, focus ring.

//! The generic navigation drawer: a panel that follows the finger, rubber-bands past its open end, and flings open or
//! shut on release. One capsule travels between the destinations.

use parallax_motion::touch_physics::{SpringState, spring_step};

use crate::overlays::{
    Curve, Frame, HOVER_MIX, Hit, IconSpec, Input, Key, Lift, MAX_ROWS, Measure, Motion,
    OverlayBase, Piece, Rule, Side, Tone, Travel, Tween, When, at_rest, banded, grown, overlap,
    row, spring_for,
};
use crate::sizing::{at_font, step};
use crate::slider::elastic::even_const;

const ICONS: [IconSpec; 4] = [
    IconSpec::Name("mail"),
    IconSpec::Name("send"),
    IconSpec::Name("file"),
    IconSpec::Name("trash"),
];

/// Sizes, logical px; every default derives from [`OverlayBase`] ([`DrawerMetrics::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawerMetrics {
    /// The base numbers.
    pub base: OverlayBase,
    /// Widget width: 300.
    pub frame_w: f32,
    /// Widget height: 400.
    pub frame_h: f32,
    /// Destinations: 4.
    pub items: usize,
    /// Panel width: frame − 28u = 244 (Material: screen − 56).
    pub panel_w: f32,
    /// Panel corner radius at its right edge: 8u = 16 (Material's 16).
    pub panel_r: f32,
    /// Inset of the indicator and title: 6u = 12 (Material's 12).
    pub inset: f32,
    /// Gap between destinations: 2u = 4.
    pub gap: f32,
    /// Icon box: 12u = 24.
    pub icon: f32,
    /// The drag edge's width: 12u = 24.
    pub edge: f32,
    /// The menu button's inset: 3u = 6.
    pub pad: f32,
    /// How far past open the band reaches: 12u = 24.
    pub band: f32,
    /// Focus ring width: u.
    pub ring_w: f32,
}

impl DrawerMetrics {
    /// Every size from `b`.
    pub const fn derive(b: OverlayBase) -> Self {
        Self {
            base: b,
            frame_w: at_font(300., b.font, 14.),
            frame_h: 400.,
            items: 4,
            panel_w: at_font(300., b.font, 14.) - 28. * b.u,
            panel_r: step(8., b.u, b.target),
            inset: step(6., b.u, b.target),
            gap: 2. * b.u,
            icon: step(12., b.u, b.target),
            edge: 12. * b.u,
            pad: step(3., b.u, b.target),
            band: 12. * b.u,
            ring_w: b.u,
        }
    }

    /// The owner's design.
    pub const DESIGN: Self = Self::derive(OverlayBase::DEFAULT);

    /// Title font: font + 2u = 18; its row even(18·√2) = 26.
    pub const fn title_row(&self) -> f32 {
        even_const((self.base.font + 2. * self.base.u) * self.base.line)
    }

    /// Where the first destination starts: under the title's row, which is as tall as a destination: inset + T = 56.
    pub const fn items_top(&self) -> f32 {
        self.inset + self.base.target
    }

    /// The destination box's radius, concentric with the panel's corner: panel radius minus the inset (4).
    pub const fn item_r(&self) -> f32 {
        self.panel_r - self.inset
    }

    /// The height of the title, the destinations and the insets round them.
    pub(crate) fn content_h(&self) -> f32 {
        let n = self.items as f32;
        self.items_top() + n * self.base.target + (n - 1.).max(0.) * self.gap + self.inset
    }

    /// The room a destination's words have: from the icon to 8u before the row's end.
    pub(crate) fn label_room(&self) -> f32 {
        self.panel_w - 2. * self.inset - self.icon - 22. * self.base.u
    }

    /// The widget's box.
    pub const fn frame(&self) -> (f32, f32) {
        (self.frame_w, self.frame_h)
    }
}

impl Default for DrawerMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawerTuning {
    /// The opening spring (ω², 2ζω): critically damped, the sheet time.
    pub open: (f32, f32),
    /// The closing spring: critically damped, about 30% faster.
    pub close: (f32, f32),
    /// Slowest release that still flings, px/s (Flutter's kMinFlingVelocity 365).
    pub fling: f32,
    /// Pointer travel before the finger owns the panel, px: u.
    pub slop: f32,
}

impl DrawerTuning {
    /// The feel from `m`.
    pub fn derive(m: &DrawerMetrics) -> Self {
        let b = &m.base;
        Self {
            open: spring_for(1., b.sheet_in),
            close: spring_for(1., b.sheet_in * b.sheet_out),
            fling: 365.,
            slop: b.u,
        }
    }
}

/// `theme.parts.drawer`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawerTokens {
    /// Sizes.
    pub metrics: DrawerMetrics,
    /// The feel.
    pub tuning: DrawerTuning,
}

impl Default for DrawerTokens {
    fn default() -> Self {
        Self {
            metrics: DrawerMetrics::DESIGN,
            tuning: DrawerTuning::derive(&DrawerMetrics::DESIGN),
        }
    }
}

/// Who moves the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// Nobody: it springs to its side.
    Free,
    /// A finger is down but has not moved past the slop.
    Waiting {
        /// Where it went down, px along the widget.
        press: f32,
    },
    /// The finger owns the panel.
    Dragging {
        /// The panel's visible width when the drag began.
        from_x: f32,
        /// The finger's place when the drag began.
        from_raw: f32,
        /// The finger's place now.
        raw: f32,
    },
}

/// The drawer's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawerModel {
    /// Sizes.
    pub metrics: DrawerMetrics,
    /// Feel.
    pub tuning: DrawerTuning,
    /// Where it is going when let go.
    pub target_open: bool,
    /// Who moves it.
    pub hold: Hold,
    /// How much of the panel shows, px (past the panel's width: the band).
    pub x: SpringState,
    /// Smoothed speed, px/s.
    pub velocity: f32,
    /// The chosen destination.
    pub chosen: usize,
    /// The capsule's top and bottom edges, px from the panel's top.
    pub ind: Travel,
    /// Keyboard focus.
    pub focus: usize,
    /// Each destination's hover mix, 0..1 (a solid mix of primary into the surface).
    pub hov: [Tween; MAX_ROWS],
}

impl DrawerModel {
    /// At rest, open or closed.
    pub fn new(open: bool) -> Self {
        let t = DrawerTokens::default();
        let m = t.metrics;
        let (a, b) = Self::span(&m, 0);
        Self {
            metrics: m,
            tuning: t.tuning,
            target_open: open,
            hold: Hold::Free,
            x: SpringState {
                x: if open { m.panel_w } else { 0. },
                v: 0.,
            },
            velocity: 0.,
            chosen: 0,
            ind: Travel::at(a, b),
            focus: 0,
            hov: [Tween::rest(0.); MAX_ROWS],
        }
    }

    fn span(m: &DrawerMetrics, i: usize) -> (f32, f32) {
        let a = m.items_top() + i as f32 * (m.base.target + m.gap);
        (a, a + m.base.target)
    }

    /// Where the destination with the keys is, with the inset, px from the panel's top; the first with the title.
    pub(crate) fn marked(&self) -> (f32, f32) {
        let (a, b) = Self::span(&self.metrics, self.focus);
        let top = if self.focus == 0 {
            0.
        } else {
            a - self.metrics.inset
        };
        (top, b + self.metrics.inset)
    }

    fn home(&self) -> f32 {
        if self.target_open {
            self.metrics.panel_w
        } else {
            0.
        }
    }

    /// How open it is, 0..=1.
    pub fn fraction(&self) -> f32 {
        (self.x.x / self.metrics.panel_w).clamp(0., 1.)
    }

    fn pick(&mut self, now: f64, i: usize) {
        let i = i.min(self.metrics.items - 1);
        if i != self.chosen {
            self.chosen = i;
            let (a, b) = Self::span(&self.metrics, i);
            self.ind.go(now, a, b, &self.metrics.base);
        }
        self.target_open = false;
    }
}

impl Motion for DrawerModel {
    fn apply(&mut self, now: f64, input: Input) {
        let n = self.metrics.items;
        match (input, self.hold) {
            (Input::Open(o), _) => {
                self.hold = Hold::Free;
                self.target_open = o;
            }
            (Input::Press(p), Hold::Free) => self.hold = Hold::Waiting { press: p },
            (Input::Press(_), Hold::Waiting { .. } | Hold::Dragging { .. }) => {}
            (Input::Move(p), Hold::Waiting { press }) if (p - press).abs() > self.tuning.slop => {
                self.hold = Hold::Dragging {
                    from_x: self.x.x,
                    from_raw: p,
                    raw: p,
                };
            }
            (Input::Move(_), Hold::Waiting { .. } | Hold::Free) => {}
            (
                Input::Move(p),
                Hold::Dragging {
                    from_x, from_raw, ..
                },
            ) => {
                self.hold = Hold::Dragging {
                    from_x,
                    from_raw,
                    raw: p,
                };
            }
            (Input::Release, Hold::Waiting { press }) => {
                self.hold = Hold::Free;
                if self.target_open && press > self.x.x {
                    self.target_open = false;
                }
            }
            (Input::Release, Hold::Dragging { .. }) => {
                self.hold = Hold::Free;
                self.x.v = self.velocity;
                self.target_open = if self.velocity.abs() > self.tuning.fling {
                    self.velocity > 0.
                } else {
                    self.x.x >= self.metrics.panel_w / 2.
                };
            }
            (Input::Release, Hold::Free) => {}
            (Input::Pick(i), _) => self.pick(now, i),
            (Input::Key(Key::Escape), _) => self.target_open = false,
            (Input::Key(Key::Next), _) => self.focus = (self.focus + 1).min(n - 1),
            (Input::Key(Key::Prev), _) => self.focus = self.focus.saturating_sub(1),
            (Input::Key(Key::First), _) => self.focus = 0,
            (Input::Key(Key::Last), _) => self.focus = n - 1,
            (Input::Key(Key::Activate), _) => {
                if self.target_open {
                    self.pick(now, self.focus);
                } else {
                    self.target_open = true;
                }
            }
            (Input::Key(Key::TabNext | Key::TabPrev), _) | (Input::Scroll(_), _) => {}
            (Input::Hover(h), _) => {
                let fade = self.metrics.base.fade;
                for (i, v) in self.hov.iter_mut().enumerate().take(n) {
                    v.go(
                        now,
                        f32::from(u8::from(h == Some(i))),
                        0.,
                        fade,
                        Curve::Ease,
                    );
                }
            }
        }
    }

    fn step(&mut self, _now: f64, dt: f32) {
        let m = self.metrics;
        let before = self.x.x;
        match self.hold {
            Hold::Dragging {
                from_x,
                from_raw,
                raw,
            } => {
                let v = from_x + raw - from_raw;
                let shown = if v > m.panel_w {
                    m.panel_w + banded(v - m.panel_w, m.band)
                } else {
                    v.max(0.)
                };
                self.x = SpringState { x: shown, v: 0. };
            }
            Hold::Waiting { .. } => {}
            Hold::Free => {
                let (k, c) = if self.target_open {
                    self.tuning.open
                } else {
                    self.tuning.close
                };
                let home = self.home();
                spring_step(&mut self.x, home, k, c, dt);
            }
        }
        let inst = (self.x.x - before) / dt;
        let keep = 0.6f32.powf(dt * 60.);
        self.velocity = self.velocity * keep + inst * (1. - keep);
        if self.velocity.abs() < 0.5 && self.hold == Hold::Free {
            self.velocity = 0.;
        }
    }

    fn moving(&self, now: f64) -> bool {
        self.hold != Hold::Free
            || !at_rest(&self.x, self.home())
            || self.velocity != 0.
            || self.ind.moving(now)
            || self.hov.iter().any(|v| !v.done(now))
    }

    fn open(&self) -> bool {
        self.target_open
    }

    fn chosen(&self) -> usize {
        self.chosen
    }

    fn settle(&mut self) {
        self.ind.settle(Self::span(&self.metrics, self.chosen));
    }

    fn parts(&self, now: f64, f: &Frame) -> Vec<Piece> {
        let m = &self.metrics;
        let s = f.scale;
        let frac = self.fraction();
        let x = self.x.x.max(0.);
        let left = (x - m.panel_w).min(0.);
        let t = m.base.target;
        let trigger = f.about(m.pad + t / 2., m.pad + t / 2., t, t);
        let mut out = vec![
            Piece::area("trigger", trigger, 1.).hit(Hit::Trigger),
            Piece::icon(
                "trigger-icon",
                f.about(m.pad + t / 2., m.pad + t / 2., m.icon, m.icon),
                IconSpec::Morph("menu", "arrow-left", frac),
                Tone::Text,
                1.,
            ),
            Piece::area(
                "edge",
                f.rect(0., m.pad + t, m.edge, m.frame_h - m.pad - t),
                1.,
            )
            .hit(Hit::Edge),
            Piece::fill(
                "scrim",
                f.rect(0., 0., m.frame_w, m.frame_h),
                0.,
                Tone::Scrim,
                frac,
            )
            .hit(Hit::Scrim),
            Piece::fill(
                "panel",
                f.rect(left - m.panel_r, 0., x - left + m.panel_r, m.frame_h),
                m.panel_r * s,
                Tone::Surface,
                f32::from(u8::from(x * s >= 1.)),
            )
            .hit(Hit::Panel)
            .lift(Lift::Lg),
        ];
        let title = f.content.title.clone();
        let tr = m.title_row();
        let title_font = m.base.font + 2. * m.base.u;
        out.push(Piece::text(
            "title",
            f.line(
                left + m.inset + m.base.u * 2.,
                m.inset + m.base.target / 2.,
                &title,
                title_font,
                tr,
            ),
            &title,
            title_font,
            Tone::Text,
            (frac * 2.).min(1.),
        ));
        let panel_on = f32::from(u8::from(x * s >= 1.));
        for (i, hov) in self.hov.iter().enumerate().take(m.items) {
            let (ia, _) = Self::span(m, i);
            let k = hov.at(now).clamp(0., 1.);
            out.push(
                Piece::fill(
                    "item-hover",
                    f.rect(left + m.inset, ia, m.panel_w - 2. * m.inset, t),
                    m.item_r() * s,
                    Tone::Surface,
                    f32::from(u8::from(k > 0.)) * panel_on,
                )
                .blend(Tone::Primary, HOVER_MIX * k),
            );
        }
        let (a, b) = self.ind.edges(now);
        let iw = m.panel_w - 2. * m.inset;
        let (on, _) = Self::span(m, self.focus.min(m.items - 1));
        out.push(Piece::key(
            f.rect(left + m.inset, on, iw, t),
            m.item_r() * s,
            Tone::Surface,
            f.ring && frac >= 0.99,
        ));
        out.push(Piece::fill(
            "indicator",
            f.rect(left + m.inset, a, iw, b - a),
            m.item_r() * s,
            Tone::Primary,
            f32::from(u8::from(x * s >= 1.)),
        ));
        let rise = |r: f32| f.len(2. * m.base.u * (1. - r));
        let mut rings = Vec::new();
        // The last destination has arrived when the panel has, however many there are.
        let late = (0.4 / (m.items.max(2) - 1) as f32).min(0.1);
        for i in 0..m.items {
            let r = ((frac - 0.2 - i as f32 * late) / 0.4).clamp(0., 1.);
            let (ia, ib) = Self::span(m, i);
            let hit = f.rect(left + m.inset, ia, iw, t);
            out.push(Piece::area("item", hit, r).hit(Hit::Item(i)));
            rings.push(hit);
            let covered = overlap(ia, ib, a, b);
            let c = ia + t / 2.;
            let ix = left + m.inset + m.base.u * 8.;
            let down = |b: gpui::Bounds<f32>| crate::overlays::moved(&b, 0., rise(r));
            out.push(
                Piece::icon(
                    "item-icon",
                    down(f.about(ix + m.icon / 2., c, m.icon, m.icon)),
                    ICONS[i % ICONS.len()],
                    Tone::Muted,
                    r,
                )
                .blend(Tone::OnPrimary, covered),
            );
            let label = f.content.items.get(i).cloned().unwrap_or_default();
            out.push(
                Piece::text(
                    "item-label",
                    down(f.line(
                        ix + m.icon + 6. * m.base.u,
                        c,
                        &label,
                        m.base.font,
                        m.base.row(),
                    )),
                    &label,
                    m.base.font,
                    Tone::Muted,
                    r,
                )
                .blend(Tone::OnPrimary, covered),
            );
        }
        let ring = f.len(2. * m.base.u + m.ring_w);
        out.push(Piece::ring(
            grown(&rings[self.focus.min(m.items - 1)], ring),
            m.item_r() * s + ring,
            f.ring && frac >= 0.99,
        ));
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
                "Fitts: each destination is 44 px tall.",
                When::Spec,
                Measure::None,
            ),
            row(
                "panel",
                "panel width",
                m.panel_w,
                "frame − 28u = 244",
                "Material: the drawer leaves 56 dp of the screen visible.",
                When::RestAtMax,
                Measure::Distance(("screen", Side::Left), ("panel", Side::Right)),
            ),
            row(
                "panel",
                "panel height",
                m.frame_h,
                "frame",
                "Full height.",
                When::Always,
                Measure::None,
            ),
            row(
                "indicator",
                "indicator height",
                b.target,
                "T",
                "Fitts; a real capsule (Material's active indicator).",
                When::RestAtMax,
                Measure::Height("indicator"),
            ),
            row(
                "indicator",
                "indicator radius",
                m.item_r(),
                "panel_r - inset = 4",
                "Concentric with the panel's corner (owner: concentric radii), the same for the hover box.",
                When::Spec,
                Measure::None,
            ),
            row(
                "indicator",
                "inset left",
                m.inset,
                "6u = 12",
                "Material's 12 dp inset; equal on the right.",
                When::RestAtMax,
                Measure::Distance(("screen", Side::Left), ("indicator", Side::Left)),
            ),
            row(
                "indicator",
                "inset right",
                m.inset,
                "6u = 12",
                "Equal inset.",
                When::RestAtMax,
                Measure::Distance(("indicator", Side::Right), ("panel", Side::Right)),
            ),
            row(
                "item",
                "item gap",
                m.gap,
                "2u = 4",
                "Material's 0 to 4; one grid unit pair.",
                When::Spec,
                Measure::None,
            ),
            row(
                "panel",
                "elevation",
                0.,
                "theme.shadow.lg",
                "Above everything, like a modal sheet (the theme gives dialogs `lg`); its shadow follows the panel edge as it slides.",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "open",
                t.open.0,
                "k = (5.83/.3)²",
                "Critically damped, the owner's sheet 300 ms: no overshoot (Encouraged #13).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "close",
                t.close.0,
                "k = (5.83/.21)²",
                "Exits faster: .21 s (the owner's dialog exit).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "fling",
                t.fling,
                "365 px/s",
                "Flutter's kMinFlingVelocity: a release faster than this goes the way it was thrown.",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "rubber band",
                m.band,
                "12u = 24 px",
                "Encouraged #19: past the open end the panel stretches like the owner's `band`, asymptote 24 px.",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "rows arrive",
                0.4,
                "r_i = (open − .2 − min(.1, .4/(n − 1))·i)/.4",
                "Overlap: the panel moves first, rows settle a beat later one after another; driven by the panel's position, so they follow a finger and reverse with it.",
                When::Spec,
                Measure::None,
            ),
        ]
    }
}
