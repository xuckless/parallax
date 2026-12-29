// Ported from the owner's design: overlays.tsx `Modal` and overlays.css `.ur-o-dialog` (a 20 px radius panel of 26 px
// padding on a scrim; it enters in 300 ms with cubic-bezier(.22,1,.36,1) and leaves in 210 ms, its children arriving
// 60 ms apart; Tab and Shift-Tab cycle between the buttons, the primary one is focused first). Changed ("calmer"):
// the panel rises 16 px and settles instead of growing out of the trigger from .15 scale; the children rise 6 px.
// Added: fixed-step clock, whole-pixel edges, derived sizes, focus ring.

//! The generic dialog: a scrim and a panel that rises and settles; it leaves about 30% faster. Tab and Shift-Tab
//! cycle between its two buttons (a focus trap), Escape and the scrim close it.

use crate::overlays::{
    Content, Curve, Frame, Hit, Input, Key, Lift, Measure, Motion, OverlayBase, Piece, Presence,
    PresenceTuning, Rule, Side, Tone, Tween, When, Words, grown, hold, moved, row,
};
use crate::sizing::{at_font, step};
use crate::slider::elastic::even_const;

/// Sizes, logical px; every default derives from [`OverlayBase`] ([`DialogMetrics::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DialogMetrics {
    /// The base numbers.
    pub base: OverlayBase,
    /// Widget width: 300.
    pub frame_w: f32,
    /// Widget height: 360.
    pub frame_h: f32,
    /// Least trigger width: T = 44; its words make it wider.
    pub trigger_w: f32,
    /// Least panel width: frame_w − 20u = 260; longer words or buttons make it wider.
    pub panel_w: f32,
    /// Panel padding: 12u = 24 (the owner's 26 to the grid).
    pub pad: f32,
    /// Panel corner radius: 10u = 20 (the owner's 20).
    pub panel_r: f32,
    /// Title font: font + 2u = 18 (the owner's 19).
    pub title_font: f32,
    /// Gap under the title: 4u = 8 (the owner's 8).
    pub title_gap: f32,
    /// Gap above the buttons: 12u = 24 (the owner's 22).
    pub action_gap: f32,
    /// Least ghost button width: 2T = 88; its words make it wider.
    pub ghost_w: f32,
    /// Least primary button width: even(2T·√2) = 124; its words make it wider.
    pub primary_w: f32,
    /// Gap between the buttons: 4u = 8 (the owner's 8).
    pub btn_gap: f32,
    /// The Button's own radius: 6u = 12 (the owner's 11).
    pub btn_own_r: f32,
    /// How far the panel rises: 8u = 16.
    pub rise: f32,
    /// How far the children rise: 3u = 6 (the owner's 6).
    pub child_rise: f32,
    /// Focus ring width: u.
    pub ring_w: f32,
}

impl DialogMetrics {
    /// Every size from `b`.
    pub const fn derive(b: OverlayBase) -> Self {
        Self {
            base: b,
            frame_w: at_font(300., b.font, 14.),
            frame_h: 360.,
            trigger_w: b.target,
            panel_w: at_font(300., b.font, 14.) - 20. * b.u,
            pad: step(12., b.u, b.target),
            panel_r: step(10., b.u, b.target),
            title_font: b.font + 2. * b.u,
            title_gap: step(4., b.u, b.target),
            action_gap: step(12., b.u, b.target),
            ghost_w: 2. * b.target,
            primary_w: even_const(2. * b.target * b.line),
            btn_gap: step(4., b.u, b.target),
            btn_own_r: step(6., b.u, b.target),
            rise: 8. * b.u,
            child_rise: 3. * b.u,
            ring_w: b.u,
        }
    }

    /// The owner's design.
    pub const DESIGN: Self = Self::derive(OverlayBase::DEFAULT);

    /// The buttons' radius: concentric with the panel (panel radius − inset = 20 − 24 < 0) but never under the
    /// Button's own radius, so the Button keeps its shape: 12.
    pub const fn btn_r(&self) -> f32 {
        let concentric = self.panel_r - self.pad;
        if concentric > self.btn_own_r {
            concentric
        } else {
            self.btn_own_r
        }
    }

    /// Title row: even(title font · √2) = 26.
    pub const fn title_row(&self) -> f32 {
        even_const(self.title_font * self.base.line)
    }

    /// Panel height: 2·pad + title + gap + 2 lines + gap + button = 190.
    pub const fn panel_h(&self) -> f32 {
        2. * self.pad
            + self.title_row()
            + self.title_gap
            + 2. * self.base.row()
            + self.action_gap
            + self.base.target
    }

    /// The widths for `c`'s words: the trigger, both buttons and the panel that holds them.
    pub(crate) fn fitted(self, c: &Content, words: Words) -> Self {
        let b = &self.base;
        let button =
            |t: Option<&gpui::SharedString>, least| hold(t, b.font, b.label_pad(), least, words);
        let (ghost_w, primary_w) = (
            button(c.items.first(), self.ghost_w),
            button(c.items.get(1), self.primary_w),
        );
        let panel_w = hold(&c.lines, b.font, self.pad, self.panel_w, words)
            .max(hold([&c.title], self.title_font, self.pad, 0., words))
            .max(ghost_w + self.btn_gap + primary_w + 2. * self.pad);
        Self {
            trigger_w: button(Some(&c.action), self.trigger_w),
            ghost_w,
            primary_w,
            panel_w,
            frame_w: self.frame_w.max(panel_w + 20. * b.u),
            frame_h: self.frame_h.max(self.panel_h() + 20. * b.u),
            ..self
        }
    }

    /// The same with a panel no wider than `room`; the buttons give way together.
    pub(crate) fn within(self, room: f32) -> Self {
        let panel_w = self.panel_w.min(room);
        let buttons = panel_w - 2. * self.pad - self.btn_gap;
        let k = (buttons / (self.ghost_w + self.primary_w)).min(1.);
        Self {
            panel_w,
            ghost_w: (self.ghost_w * k).floor(),
            primary_w: (self.primary_w * k).floor(),
            ..self
        }
    }

    /// The widget's box.
    pub const fn frame(&self) -> (f32, f32) {
        (self.frame_w, self.frame_h)
    }
}

impl Default for DialogMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DialogTuning {
    /// The panel and its children.
    pub presence: PresenceTuning,
    /// The scrim fades in this long, s (the owner's .2).
    pub scrim_in: f32,
    /// ...and out in this long, s (20% faster).
    pub scrim_out: f32,
}

impl DialogTuning {
    /// The feel from `m`.
    pub const fn derive(m: &DialogMetrics) -> Self {
        Self {
            presence: PresenceTuning::sheet(&m.base),
            scrim_in: m.base.surface_in,
            scrim_out: m.base.surface_in * m.base.surface_out,
        }
    }
}

/// `theme.parts.dialog`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DialogTokens {
    /// Sizes.
    pub metrics: DialogMetrics,
    /// The feel.
    pub tuning: DialogTuning,
}

impl Default for DialogTokens {
    fn default() -> Self {
        Self {
            metrics: DialogMetrics::DESIGN,
            tuning: DialogTuning::derive(&DialogMetrics::DESIGN),
        }
    }
}

/// Where keyboard focus is (the trap cycles between the two buttons; the trigger when closed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// On the trigger.
    Trigger,
    /// On the ghost button.
    Ghost,
    /// On the primary button.
    Primary,
}

/// The dialog's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DialogModel {
    /// Sizes.
    pub metrics: DialogMetrics,
    /// Feel.
    pub tuning: DialogTuning,
    /// Open or closed, and the progress.
    pub presence: Presence,
    /// The scrim's opacity.
    pub scrim: Tween,
    /// Keyboard focus.
    pub focus: Focus,
}

impl DialogModel {
    /// At rest, open or closed.
    pub fn new(open: bool) -> Self {
        let t = DialogTokens::default();
        Self {
            metrics: t.metrics,
            tuning: t.tuning,
            presence: Presence::new(open),
            scrim: Tween::rest(f32::from(u8::from(open))),
            focus: if open { Focus::Primary } else { Focus::Trigger },
        }
    }

    /// Where the button with the keys is, with the padding, px from the panel's top.
    pub(crate) fn marked(&self) -> Option<(f32, f32)> {
        let m = &self.metrics;
        let end = m.panel_h();
        (self.focus != Focus::Trigger).then_some((end - 2. * m.pad - m.base.target, end))
    }

    fn set(&mut self, now: f64, open: bool) {
        self.presence.set(now, open, &self.tuning.presence);
        let (to, dur, curve) = if open {
            (1., self.tuning.scrim_in, Curve::Ease)
        } else {
            (0., self.tuning.scrim_out, Curve::Ease)
        };
        self.scrim.go(now, to, 0., dur, curve);
        self.focus = if open { Focus::Primary } else { Focus::Trigger };
    }
}

impl Motion for DialogModel {
    fn apply(&mut self, now: f64, input: Input) {
        let open = self.presence.open;
        match (input, open) {
            (Input::Open(o), _) => self.set(now, o),
            (Input::Pick(_) | Input::Key(Key::Escape), _) => self.set(now, false),
            (Input::Key(Key::Activate), false) => self.set(now, true),
            (Input::Key(Key::Activate), true) => self.set(now, false),
            (Input::Key(Key::TabNext | Key::Next), true) => {
                self.focus = if self.focus == Focus::Primary {
                    Focus::Ghost
                } else {
                    Focus::Primary
                };
            }
            (Input::Key(Key::TabPrev | Key::Prev), true) => {
                self.focus = if self.focus == Focus::Ghost {
                    Focus::Primary
                } else {
                    Focus::Ghost
                };
            }
            (Input::Key(Key::First), true) => self.focus = Focus::Ghost,
            (Input::Key(Key::Last), true) => self.focus = Focus::Primary,
            (Input::Key(_), false)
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
        self.presence.moving(now) || !self.scrim.done(now)
    }

    fn open(&self) -> bool {
        self.presence.open
    }

    fn parts(&self, now: f64, f: &Frame) -> Vec<Piece> {
        let m = &self.metrics;
        let s = f.scale;
        let e = self.presence.e(now);
        let size = m.base.font;
        let rh = m.base.row();
        let c = f.content;
        let tx = (m.frame_w - m.trigger_w) / 2.;
        let trigger = f.rect(tx, 0., m.trigger_w, m.base.target);
        let (pl, pt) = ((m.frame_w - m.panel_w) / 2., (m.frame_h - m.panel_h()) / 2.);
        let lift = f.len(m.rise * (1. - e));
        let panel = moved(&f.rect(pl, pt, m.panel_w, m.panel_h()), 0., lift);
        let inner = pl + m.pad;
        let r = |i| self.presence.row(i, now);
        let up = |i: usize, b: gpui::Bounds<f32>| moved(&b, 0., f.len(m.child_rise * (1. - r(i))));
        let mut y = pt + m.pad;
        let title_c = y + m.title_row() / 2.;
        y += m.title_row() + m.title_gap;
        let body_c = [y + rh / 2., y + rh * 1.5];
        y += 2. * rh + m.action_gap;
        let by = y;
        let primary_l = pl + m.panel_w - m.pad - m.primary_w;
        let ghost_l = primary_l - m.btn_gap - m.ghost_w;
        let ghost = up(2, f.rect(ghost_l, by, m.ghost_w, m.base.target));
        let primary = up(2, f.rect(primary_l, by, m.primary_w, m.base.target));
        let line = |i: usize| c.lines.get(i).cloned().unwrap_or_default();
        let item = |i: usize| c.items.get(i).cloned().unwrap_or_default();
        let (go_back, good) = (item(0), item(1));
        let bc = by + m.base.target / 2.;
        let mut out = vec![
            Piece::fill("trigger", trigger, m.btn_r() * s, Tone::Secondary, 1.).hit(Hit::Trigger),
            Piece::text(
                "trigger-label",
                f.centred(
                    tx + m.trigger_w / 2.,
                    m.base.target / 2.,
                    &c.action,
                    size,
                    rh,
                ),
                &c.action,
                size,
                Tone::OnSecondary,
                1.,
            ),
            Piece::fill(
                "scrim",
                f.rect(0., 0., m.frame_w, m.frame_h),
                0.,
                Tone::Scrim,
                self.scrim.at(now).clamp(0., 1.),
            )
            .hit(Hit::Scrim),
            Piece::fill(
                "panel",
                panel,
                m.panel_r * s,
                Tone::Surface,
                (e * 2.).min(1.),
            )
            .hit(Hit::Panel)
            .lift(Lift::Lg),
        ];
        let child =
            |name, l: f32, cy: f32, t: &gpui::SharedString, fs: f32, tone, i, row_h: f32| {
                Piece::text(
                    name,
                    up(i, f.line(l, cy, t, fs, row_h)),
                    t,
                    fs,
                    tone,
                    r(i) * (e * 2.).min(1.),
                )
            };
        out.push(child(
            "title",
            inner,
            title_c + 0.,
            &c.title,
            m.title_font,
            Tone::Text,
            0,
            m.title_row(),
        ));
        let (l1, l2) = (line(0), line(1));
        out.push(child(
            "body-1",
            inner,
            body_c[0],
            &l1,
            size,
            Tone::Muted,
            1,
            rh,
        ));
        out.push(child(
            "body-2",
            inner,
            body_c[1],
            &l2,
            size,
            Tone::Muted,
            1,
            rh,
        ));
        let o = r(2) * (e * 2.).min(1.);
        out.push(Piece::fill("ghost", ghost, m.btn_r() * s, Tone::Surface, o).hit(Hit::Item(0)));
        out.push(child(
            "ghost-label",
            ghost_l + (m.ghost_w - (f.measure)(&go_back, size)) / 2.,
            bc,
            &go_back,
            size,
            Tone::Muted,
            2,
            rh,
        ));
        out.push(
            Piece::fill("primary", primary, m.btn_r() * s, Tone::Primary, o).hit(Hit::Item(1)),
        );
        out.push(child(
            "primary-label",
            primary_l + (m.primary_w - (f.measure)(&good, size)) / 2.,
            bc,
            &good,
            size,
            Tone::OnPrimary,
            2,
            rh,
        ));
        let ring = f.len(2. * m.base.u + m.ring_w);
        let target = match self.focus {
            Focus::Trigger => trigger,
            Focus::Ghost => ghost,
            Focus::Primary => primary,
        };
        out.push(Piece::ring(
            grown(&target, ring),
            m.btn_r() * s + ring,
            f.ring && (self.focus == Focus::Trigger || e >= 1.),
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
                "Fitts / HIG 44 pt: both buttons are 44 px tall.",
                When::Spec,
                Measure::None,
            ),
            row(
                "trigger",
                "trigger width",
                m.trigger_w,
                "words + 2·9u, at least T",
                "The words make the width, with a button's padding.",
                When::Spec,
                Measure::None,
            ),
            row(
                "panel",
                "panel width",
                m.panel_w,
                "frame − 20u = 260",
                "10u side margins; the owner's dialog is 380 max on a 360 phone less 32. Longer words widen it.",
                When::Spec,
                Measure::None,
            ),
            row(
                "panel",
                "panel height",
                m.panel_h(),
                "2·pad + title 26 + 8 + 2·20 + 24 + T = 190",
                "Content plus equal padding on every side.",
                When::RestAtMax,
                Measure::Height("panel"),
            ),
            row(
                "panel",
                "panel radius",
                m.panel_r,
                "10u = 20",
                "The owner's 20 px; no concentric rule (padding 24 > radius).",
                When::Spec,
                Measure::None,
            ),
            row(
                "panel",
                "centred on frame",
                0.,
                "panel centre − frame centre = 0",
                "A modal sits on the screen's centre line.",
                When::RestAtMax,
                Measure::Distance(("scrim", Side::CentreY), ("panel", Side::CentreY)),
            ),
            row(
                "primary",
                "inset right",
                m.pad,
                "pad = 12u = 24",
                "Buttons right-aligned on the padding (the owner's actions row).",
                When::RestAtMax,
                Measure::Distance(("primary", Side::Right), ("panel", Side::Right)),
            ),
            row(
                "primary",
                "inset bottom",
                m.pad,
                "pad",
                "Equal padding.",
                When::RestAtMax,
                Measure::Distance(("primary", Side::Bottom), ("panel", Side::Bottom)),
            ),
            row(
                "primary",
                "height",
                b.target,
                "T",
                "Fitts.",
                When::RestAtMax,
                Measure::Height("primary"),
            ),
            row(
                "ghost",
                "gap to primary",
                m.btn_gap,
                "4u = 8",
                "The owner's 8 px between actions.",
                When::RestAtMax,
                Measure::Distance(("ghost", Side::Right), ("primary", Side::Left)),
            ),
            row(
                "panel",
                "elevation",
                0.,
                "theme.shadow.lg",
                "Above everything (the theme gives dialogs `lg`), over a scrim: depth from shadow, never a border (Avoid #8).",
                When::Spec,
                Measure::None,
            ),
            row(
                "button",
                "button radius",
                m.btn_r(),
                "max(panel_r − pad, button radius) = max(20 − 24, 12)",
                "Concentric radii (outer − inset) would be negative here, so the buttons keep the Button's own radius 12 (clamped up to it).",
                When::Spec,
                Measure::None,
            ),
            row(
                "ghost",
                "ghost button's least width",
                m.ghost_w,
                "2T",
                "Its words make it wider.",
                When::Spec,
                Measure::None,
            ),
            row(
                "ghost",
                "ghost button height constant",
                b.target,
                "T",
                "A widget never changes size or moves its slot centre with its state: measured in every frame, red at 0.5 px.",
                When::Always,
                Measure::Height("ghost"),
            ),
            row(
                "primary",
                "primary button's least width",
                m.primary_w,
                "even(2T·√2)",
                "Its words make it wider.",
                When::Spec,
                Measure::None,
            ),
            row(
                "primary",
                "primary button height constant",
                b.target,
                "T",
                "A widget never changes size or moves its slot centre with its state: measured in every frame, red at 0.5 px.",
                When::Always,
                Measure::Height("primary"),
            ),
            row(
                "motion",
                "enter",
                t.presence.enter,
                ".3 s",
                "Encouraged #1: ease-out entrance; the owner's dialog .3 s, cubic-bezier(.22,1,.36,1).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "exit",
                t.presence.exit,
                "enter × .7 = .21 s",
                "Exits faster than 20% (the owner's .21 s).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "children stagger",
                t.presence.stagger,
                "60 ms",
                "Overlap: the owner's children arrive .06 s apart.",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "rise",
                m.rise,
                "8u = 16 px",
                "The panel rises and settles; no bounce (Encouraged #13).",
                When::Spec,
                Measure::None,
            ),
            row(
                "focus",
                "trap",
                2.,
                "Tab cycles ghost ↔ primary",
                "WCAG 2.4.3 focus order inside a modal; the primary is focused first (the owner's autoFocus).",
                When::Spec,
                Measure::None,
            ),
        ]
    }
}
