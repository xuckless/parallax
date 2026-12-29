// Ported from the owner's design: overlays.tsx `Floating kind="popover"` and overlays.css `.ur-o-surface`,
// `.ur-o-popover` (a 260 px surface of 16 px padding and 14 px radius that opens from its trigger in 200 ms ease-out,
// leaves in 160 ms, its rows arriving 40 ms later and 30 ms apart). Changed ("calmer"): the surface does not scale
// from .95 around a point, it grows edge by edge out of the trigger's own rectangle, so it never starts from nothing
// that was on screen; the rows rise 4 px, not by a transform on a faded layer. Added: fixed-step clock, whole-pixel
// edges, derived sizes ([`PopoverModel::rules`]), keyboard and focus ring.

//! The generic popover: a trigger and a non-modal surface that grows out of it. Escape, a press outside or the action
//! closes it.

use crate::overlays::{
    Content, Frame, Hang, Hit, Input, Key, Lift, Measure, Motion, OverlayBase, Piece, Presence,
    PresenceTuning, Rule, Side, Tone, When, Words, clear_edges, grow, grown, hold, lerp, moved,
    row,
};
use crate::sizing::{at_font, step};
use gpui::SharedString;

/// The trigger's words when the content names none.
const TRIGGER: SharedString = SharedString::new_static("Quick look");

/// The trigger's words: the first of the content's items.
pub(crate) fn trigger(c: &Content) -> SharedString {
    c.items.first().cloned().unwrap_or(TRIGGER)
}

/// Sizes, logical px; every default derives from [`OverlayBase`] ([`PopoverMetrics::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopoverMetrics {
    /// The base numbers.
    pub base: OverlayBase,
    /// Widget width: the design's phone-ish column, 300.
    pub frame_w: f32,
    /// Least trigger width: T = 44; its words make it wider.
    pub anchor_w: f32,
    /// Trigger height: T = 44.
    pub anchor_h: f32,
    /// Trigger (and action) corner radius: 6u = 12 (the owner's 12).
    pub anchor_r: f32,
    /// Gap between trigger and surface: 4u = 8 (the owner's 8).
    pub gap: f32,
    /// Least surface width: frame_w − 20u = 260 (the owner's 260); longer words make it wider.
    pub panel_w: f32,
    /// Surface padding: 8u = 16 (the owner's 16).
    pub pad: f32,
    /// Surface corner radius: 7u = 14 (the owner's 14).
    pub panel_r: f32,
    /// Gap under the title: 2u = 4.
    pub title_gap: f32,
    /// Gap above the action: 4u = 8.
    pub action_gap: f32,
    /// Least action width: 2T = 88; its words make it wider.
    pub action_w: f32,
    /// Focus ring width: u = 2; its gap to the part: 2u.
    pub ring_w: f32,
}

impl PopoverMetrics {
    /// Every size from `b`.
    pub const fn derive(b: OverlayBase) -> Self {
        Self {
            base: b,
            frame_w: at_font(300., b.font, 14.),
            anchor_w: b.target,
            anchor_h: b.target,
            anchor_r: step(6., b.u, b.target),
            gap: step(4., b.u, b.target),
            panel_w: at_font(300., b.font, 14.) - 20. * b.u,
            pad: step(8., b.u, b.target),
            panel_r: step(7., b.u, b.target),
            title_gap: 2. * b.u,
            action_gap: step(4., b.u, b.target),
            action_w: 2. * b.target,
            ring_w: b.u,
        }
    }

    /// The owner's design.
    pub const DESIGN: Self = Self::derive(OverlayBase::DEFAULT);

    /// Surface height: 2·pad + title + gap + 2 lines + gap + action = 148.
    pub const fn panel_h(&self) -> f32 {
        2. * self.pad
            + self.base.row()
            + self.title_gap
            + 2. * self.base.row()
            + self.action_gap
            + self.base.target
    }

    /// The widths for `c`'s words: the trigger, the action and the surface that holds the lines and the action.
    pub(crate) fn fitted(self, c: &Content, words: Words) -> Self {
        let b = &self.base;
        let button = |t: &SharedString, least| hold([t], b.font, b.label_pad(), least, words);
        let action_w = button(&c.action, self.action_w);
        let lines = c.lines.iter().chain([&c.title]);
        let panel_w =
            hold(lines, b.font, self.pad, self.panel_w, words).max(action_w + 2. * self.pad);
        Self {
            anchor_w: button(&trigger(c), self.anchor_w),
            action_w,
            panel_w,
            frame_w: self.frame_w.max(panel_w + 20. * b.u),
            ..self
        }
    }

    /// The same with a surface no wider than `room`.
    pub(crate) fn within(self, room: f32) -> Self {
        let panel_w = self.panel_w.min(room);
        Self {
            panel_w,
            action_w: self.action_w.min(panel_w - 2. * self.pad),
            ..self
        }
    }

    /// The widget's box: trigger, gap, surface.
    pub const fn frame(&self) -> (f32, f32) {
        (self.frame_w, self.anchor_h + self.gap + self.panel_h())
    }
}

impl Default for PopoverMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel: only the presence times.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopoverTuning {
    /// How the surface and its rows come and go.
    pub presence: PresenceTuning,
}

impl PopoverTuning {
    /// The feel from `m`.
    pub const fn derive(m: &PopoverMetrics) -> Self {
        Self {
            presence: PresenceTuning::surface(&m.base),
        }
    }
}

/// `theme.parts.popover`: defaults an app sets; an instance's own numbers win.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopoverTokens {
    /// Sizes.
    pub metrics: PopoverMetrics,
    /// The feel.
    pub tuning: PopoverTuning,
}

impl Default for PopoverTokens {
    fn default() -> Self {
        Self {
            metrics: PopoverMetrics::DESIGN,
            tuning: PopoverTuning::derive(&PopoverMetrics::DESIGN),
        }
    }
}

/// Where keyboard focus is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// On the trigger.
    Trigger,
    /// On the action in the surface.
    Action,
}

/// The popover's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopoverModel {
    /// Sizes.
    pub metrics: PopoverMetrics,
    /// Feel.
    pub tuning: PopoverTuning,
    /// Open or closed, and the progress.
    pub presence: Presence,
    /// Keyboard focus.
    pub focus: Focus,
}

impl PopoverModel {
    /// At rest, open or closed.
    pub fn new(open: bool) -> Self {
        let t = PopoverTokens::default();
        Self {
            metrics: t.metrics,
            tuning: t.tuning,
            presence: Presence::new(open),
            focus: Focus::Trigger,
        }
    }

    fn set(&mut self, now: f64, open: bool) {
        self.presence.set(now, open, &self.tuning.presence);
        self.focus = if open { Focus::Action } else { Focus::Trigger };
    }
}

impl PopoverModel {
    /// Where the action is, when it has the keys, with the padding, px from the surface's top.
    pub(crate) fn marked(&self) -> Option<(f32, f32)> {
        let m = &self.metrics;
        let end = m.panel_h();
        (self.focus == Focus::Action).then_some((end - 2. * m.pad - m.base.target, end))
    }

    /// What is drawn with the surface where `hang` puts it: where the window has room.
    pub(crate) fn hung(&self, now: f64, f: &Frame, hang: &Hang) -> Vec<Piece> {
        let by = hang.by;
        let m = &self.metrics;
        let s = f.scale;
        let e = self.presence.e(now);
        let content = f.content;
        let size = m.base.font;
        let row_h = m.base.row();
        let ax = (m.frame_w - m.anchor_w) / 2.;
        let anchor = f.rect(ax, 0., m.anchor_w, m.anchor_h);
        let word = trigger(content);
        let top = m.anchor_h + m.gap + by.y;
        let px_ = (m.frame_w - m.panel_w) / 2. + by.x;
        let full = f.rect(px_, top, m.panel_w, hang.h);
        let panel = grow(&anchor, &full, e);
        let radius = lerp(m.anchor_r, m.panel_r, e) * s;
        let inner = px_ + m.pad;
        let rise = |r: f32| f.len(2. * m.base.u * (1. - r));
        let mut y = top + m.pad - hang.at;
        let title_y = y + row_h / 2.;
        y += row_h + m.title_gap;
        let body_y = [y + row_h / 2., y + row_h * 1.5];
        y += 2. * row_h + m.action_gap;
        let action = f.rect(inner, y, m.action_w, m.base.target);
        let r = |i| self.presence.row(i, now);
        let text = |name, l, cy, t: &SharedString, tone, i| {
            let b = f.line(l, cy, t, size, row_h);
            Piece::text(name, moved(&b, 0., -rise(r(i))), t, size, tone, r(i))
        };
        let line = |i: usize| content.lines.get(i).cloned().unwrap_or_default();
        let lead = SharedString::from(content.action.to_string());
        let mut out = vec![
            // Behind the trigger: it grows out from under it, so a closed one shows the trigger alone.
            Piece::fill("panel", panel, radius, Tone::Surface, (e * 4.).min(1.))
                .hit(Hit::Panel)
                .lift(Lift::Md),
            Piece::fill("anchor", anchor, m.anchor_r * s, Tone::Secondary, 1.).hit(Hit::Trigger),
            Piece::text(
                "anchor-label",
                f.centred(ax + m.anchor_w / 2., m.anchor_h / 2., &word, size, row_h),
                &word,
                size,
                Tone::OnSecondary,
                1.,
            ),
            text("title", inner, title_y, &content.title, Tone::Text, 0),
            text("body-1", inner, body_y[0], &line(0), Tone::Muted, 1),
            text("body-2", inner, body_y[1], &line(1), Tone::Muted, 1),
        ];
        let moved_action = moved(&action, 0., -rise(r(2)));
        out.push(
            Piece::fill("action", moved_action, m.anchor_r * s, Tone::Primary, r(2))
                .hit(Hit::Item(0)),
        );
        let label = f.centred(
            inner + m.action_w / 2.,
            y + m.base.target / 2.,
            &lead,
            size,
            row_h,
        );
        out.push(Piece::text(
            "action-label",
            moved(&label, 0., -rise(r(2))),
            &lead,
            size,
            Tone::OnPrimary,
            r(2),
        ));
        let (target, radius) = match self.focus {
            Focus::Trigger => (anchor, m.anchor_r),
            Focus::Action => (moved_action, m.anchor_r),
        };
        let ring = f.len(2. * m.base.u + m.ring_w);
        out.push(Piece::ring(
            grown(&target, ring),
            radius * s + ring,
            f.ring && (self.focus == Focus::Trigger || e >= 1.),
        ));
        clear_edges(&mut out, &panel, &full, f.len(8. * m.base.u));
        out
    }
}

impl Motion for PopoverModel {
    fn apply(&mut self, now: f64, input: Input) {
        let open = self.presence.open;
        match input {
            Input::Open(o) => self.set(now, o),
            Input::Pick(_) | Input::Key(Key::Escape) => self.set(now, false),
            Input::Key(Key::Activate) => self.set(now, !open && self.focus == Focus::Trigger),
            Input::Key(Key::TabNext | Key::TabPrev | Key::Next | Key::Prev) if open => {
                self.focus = match self.focus {
                    Focus::Trigger => Focus::Action,
                    Focus::Action => Focus::Trigger,
                };
            }
            Input::Key(
                Key::TabNext | Key::TabPrev | Key::Next | Key::Prev | Key::First | Key::Last,
            )
            | Input::Hover(_)
            | Input::Scroll(_)
            | Input::Press(_)
            | Input::Move(_)
            | Input::Release => {}
        }
    }

    fn moving(&self, now: f64) -> bool {
        self.presence.moving(now)
    }

    fn open(&self) -> bool {
        self.presence.open
    }

    fn parts(&self, now: f64, f: &Frame) -> Vec<Piece> {
        self.hung(now, f, &Hang::all(self.metrics.panel_h()))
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
                "Pixel grid: an even unit puts half of any multiple on a whole pixel.",
                When::Spec,
                Measure::None,
            ),
            row(
                "base",
                "target",
                b.target,
                "T = 44",
                "Fitts / HIG 44 pt: the trigger and the action are 44 px tall (WCAG 2.5.8 24 px minimum).",
                When::Spec,
                Measure::None,
            ),
            row(
                "anchor",
                "trigger width",
                m.anchor_w,
                "words + 2·9u, at least T",
                "The words make the width, with a button's padding.",
                When::Spec,
                Measure::None,
            ),
            row(
                "anchor",
                "trigger height",
                m.anchor_h,
                "T",
                "Fitts.",
                When::Always,
                Measure::Height("anchor"),
            ),
            row(
                "anchor",
                "trigger radius",
                m.anchor_r,
                "6u = 12",
                "The owner's button radius 12; concentric with the surface's 14 less its 2u inset is not needed (they never nest).",
                When::Spec,
                Measure::None,
            ),
            row(
                "anchor",
                "label centre (constant)",
                0.,
                "label centre − trigger centre = 0",
                "The label sits at one fixed centre in the trigger in every phase.",
                When::Always,
                Measure::Distance(("anchor", Side::CentreY), ("anchor-label", Side::CentreY)),
            ),
            row(
                "panel",
                "surface width",
                m.panel_w,
                "frame − 20u = 260",
                "The owner's 260 px popover; 10u side margins. Longer words widen it.",
                When::Spec,
                Measure::None,
            ),
            row(
                "panel",
                "surface height",
                m.panel_h(),
                "2·pad + title + 2 lines + gaps + action = 148",
                "Content plus the owner's 16 px padding; the rows are 20 px (even(14·√2)).",
                When::RestAtMax,
                Measure::Height("panel"),
            ),
            row(
                "panel",
                "gap to trigger",
                m.gap,
                "4u = 8",
                "The owner's 8 px (10 above); a grid multiple.",
                When::RestAtMax,
                Measure::Distance(("anchor", Side::Bottom), ("panel", Side::Top)),
            ),
            row(
                "panel",
                "centred on trigger",
                0.,
                "panel centre − trigger centre = 0",
                "The surface hangs from its trigger's centre line (the owner's left: 50%).",
                When::RestAtMax,
                Measure::Distance(("anchor", Side::CentreX), ("panel", Side::CentreX)),
            ),
            row(
                "panel",
                "surface radius",
                m.panel_r,
                "7u = 14",
                "The owner's 14; no principle beyond the owner (Avoid #16: a plain circular arc, not a squircle).",
                When::Spec,
                Measure::None,
            ),
            row(
                "action",
                "inset left",
                m.pad,
                "pad = 8u = 16",
                "Equal padding on every side of the content (the owner's 16).",
                When::RestAtMax,
                Measure::Distance(("panel", Side::Left), ("action", Side::Left)),
            ),
            row(
                "action",
                "inset bottom",
                m.pad,
                "pad",
                "Equal padding.",
                When::RestAtMax,
                Measure::Distance(("action", Side::Bottom), ("panel", Side::Bottom)),
            ),
            row(
                "action",
                "height",
                m.base.target,
                "T",
                "Fitts.",
                When::RestAtMax,
                Measure::Height("action"),
            ),
            row(
                "panel",
                "elevation",
                0.,
                "theme.shadow.md",
                "Floating (the theme gives popovers and menus `md`): depth from a shadow, never a border (Avoid #8); one step above its trigger, below a modal.",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "enter",
                t.enter,
                "owner .2 s",
                "Encouraged #1: ease-out entrance (the owner's .2 s, cubic-bezier(.22,1,.36,1)).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "exit",
                t.exit,
                "enter × 0.8 = .16 s",
                "Encouraged #1: exits about 20% faster (the owner's .16 s), on the entrance's curve.",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "row delay",
                t.delay,
                "40 ms",
                "Overlap: the body moves first, details settle a beat later (the owner's 40 ms).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "row stagger",
                t.stagger,
                "30 ms",
                "Overlap: the owner's 30 ms between rows.",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "growth",
                0.,
                "edges lerp anchor → surface",
                "Morph over teleport: the surface leaves the trigger's own rectangle. Encouraged #7 (arcs) not applied: it grows in place under its trigger, nothing travels.",
                When::Spec,
                Measure::None,
            ),
        ]
    }
}
