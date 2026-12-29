// Written for Parallax from the elastic button group ([`crate::button_group::elastic`]) and the owner's baseline: a
// main action joined to a menu button by the group's 2 px gap, the group's corner rule and press, the elastic button's
// sizes; the chevron lives in one fixed icon slot and turns half a turn about its centre when the menu opens (an icon
// morphing on one skeleton, the slot and the button never changing size); the menu button takes the on role while its
// menu is open. The menu itself is the app's (the overlay widgets); this widget holds whether it is open. Keys follow
// the WAI-ARIA menu button: arrows move the ring between the two buttons, Down opens, Escape closes, Space and Enter
// act on the focused one.

//! The elastic split button: a main action and its menu button. Its motion is a pure model ([`SplitModel`])
//! advanced by an explicit clock, so a harness can replay recorded input at any time, and its geometry is a pure
//! function ([`split_parts`]) of that model, in the device pixels it is drawn on.

use crate::i18n::{Text, text};
use crate::text_scale::AtTextScale as _;
use gpui::{
    App, Context, Entity, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    Pixels, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TextAlign, Window, canvas, div, prelude::FluentBuilder as _, px,
};
use parallax_motion::touch_physics::{SpringState, spring_step};

use crate::ActiveTheme as _;
use crate::button_group::elastic::{
    BASE, GroupMetrics, GroupTuning, corners, matches_button, ring_corners,
};
use crate::choice_kit::{
    ButtonFills, ChoiceBase, ChoiceState, Motion, follow_hover, hitbox, logical, paint_box_corners,
    paint_box_ring, paint_icon, paint_text, rows, shape, wire,
};
use crate::fluid::Ruler;
use crate::slider::elastic::{
    Clock, Measure as M, Part, Rule, Side, dev, elastic_font, even, rect, spring_for,
};

/// The main action's index in the model's arrays.
pub const MAIN: usize = 0;
/// The menu button's index in the model's arrays.
pub const MENU: usize = 1;

/// Sizes, logical px: the button group's, plus the menu button's icon slot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitMetrics {
    /// The group's sizes (height, radii, padding, gap, label, ring).
    pub group: GroupMetrics,
    /// The icon slot: the elastic button's (20).
    pub icon: f32,
    /// The chevron's stroke: the elastic button's (2).
    pub stroke: f32,
    /// The menu button's width: T = 44 (a square target).
    pub menu_w: f32,
}

impl SplitMetrics {
    /// Every size from `b`.
    pub const fn derive(b: ChoiceBase) -> Self {
        let group = GroupMetrics::derive(b);
        Self {
            group,
            icon: group.button.icon,
            stroke: group.button.stroke,
            menu_w: b.target,
        }
    }

    /// The owner's design, derived from [`ChoiceBase::DEFAULT`] with the button's letters.
    pub const DESIGN: Self = Self::derive(BASE);

    /// The main button's width for a label `label` px wide, device px.
    fn main_w(&self, label: f32, s: f32) -> f32 {
        even(dev(label * s) + 2. * dev(self.group.pad * s)).max(even(self.group.height * s))
    }

    /// What the main button leaves free of `width`, device px.
    fn beside(&self, s: f32) -> f32 {
        dev(self.group.gap * s) + even(self.menu_w * s)
    }
}

impl Default for SplitMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel's numbers: the group's, plus the chevron's turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitTuning {
    /// The group's fills, ring and pulse.
    pub group: GroupTuning,
    /// The chevron's half turn: (ω², 2ζω), the settle's.
    pub turn: (f32, f32),
}

impl SplitTuning {
    /// The feel from `m`'s base.
    pub fn derive(m: &SplitMetrics) -> Self {
        let b = m.group.base;
        Self {
            group: GroupTuning::derive(&m.group),
            turn: spring_for(b.settle_zeta, b.settle_time),
        }
    }

    /// The calmer feel: derived from [`SplitMetrics::DESIGN`].
    pub fn calm() -> Self {
        Self::derive(&SplitMetrics::DESIGN)
    }
}

impl Default for SplitTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The elastic split button's defaults in the theme (`theme.parts.elastic_split_button`); an instance's
/// `.metrics(..)` / `.tuning(..)` win over them.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticSplitTokens {
    /// Sizes.
    pub metrics: SplitMetrics,
    /// The feel.
    pub tuning: SplitTuning,
}

/// The split button's geometry table.
pub fn geometry(m: &SplitMetrics, t: &SplitTuning) -> Vec<Rule> {
    let g = &m.group;
    let b = &g.base;
    let mut table = matches_button(g, "main", Some("main-label"));
    table.extend(rows! {
        "base", "target", b.target, "T = 44", "Fitts / minimum touch target: Apple HIG 44 pt (WCAG 2.5.8 24 px minimum). Both buttons are full-height targets.", Spec, M::None;
        "main", "label centred on main", 0., "label_cy − main_cy = 0", "One centre line.", Always, M::Distance(("main", Side::CentreY), ("main-label", Side::CentreY));
        "menu", "menu width", m.menu_w, "w = T", "A square target of the button's height.", Always, M::Width("menu");
        "menu", "menu height", g.height, "h = T", "As the main button.", Always, M::Height("menu");
        "menu", "gap to main", g.gap, "u = 2", "The button group's 2 px strip of the page, no divider (owner's Avoid #6).", Always, M::Distance(("main", Side::Right), ("menu", Side::Left));
        "icon", "icon slot", m.icon, "even(15 · 4/3) = 20", "The elastic button's icon box. One fixed slot: the chevron turns inside it, so neither the slot nor the button changes size with the menu's state.", Always, M::Width("chevron");
        "icon", "icon slot centre x", 0., "slot_cx − menu_cx = 0", "The slot's centre is constant across phases (owner's pattern, the Button).", Always, M::Distance(("menu", Side::CentreX), ("chevron", Side::CentreX));
        "icon", "icon slot centre y", 0., "slot_cy − menu_cy = 0", "As x.", Always, M::Distance(("menu", Side::CentreY), ("chevron", Side::CentreY));
        "icon", "chevron turn", t.turn.0, "parallax-icons chevron-down to chevron-up morph pair, k = ω²", "Morph on one skeleton: down becomes up as the menu opens, on the settle spring; an interruption retargets from the current value (owner's morph icons). The icon is drawn in the button's 20 px slot, stroke 2.", Spec, M::None;
        "ring", "focus ring offset", g.ring(), "button_top − ring_top = gap + width = 2u + u", "The switch's and the button's ring. Keyboard focus only (WCAG 2.4.7). It slides between the two buttons.", Always, M::Distance(("ring", Side::Top), ("main", Side::Top));
        "ring", "focus ring height", g.height + 2. * g.ring(), "T + 2·(gap + width)", "Concentric with the button.", Always, M::Height("ring");
        "colour", "contrast", b.contrast, "off: secondary; on: primary; label and chevron: the higher of background/foreground on each", "WCAG 1.4.3 4.5:1 for the label, 1.4.11 3:1 for the chevron and each fill against the page. Avoid #7: open by colour role, never opacity.", Spec, M::None;
        "motion", "morph, never teleport", 0., "fills, chevron and ring are springs", "Owner's baseline: opening the menu turns the chevron and moves the menu button's colour; an interruption retargets from the current value and velocity.", Spec, M::None;
        "motion", "settle spring", t.group.settle.0, "k = ω², ζ = 1, t = 0.3 s", "Encouraged #13 (no bounce); Material medium 300 ms; the switch's.", Spec, M::None;
        "motion", "press preview", t.group.preview, "1/φ³ toward the other role", "The button group's: the press answers before the release (no 0.97 scale: the buttons share edges on whole pixels).", Spec, M::None;
        "motion", "action pulse", t.group.pulse, "1/φ² peak, ζ = 1", "Encouraged #8: the main action confirms with a pulse of its fill.", Spec, M::None;
    });
    table
}

/// What the split button holds, emitted on every change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Split {
    /// Whether the menu is open (the app shows it).
    pub open: bool,
    /// How many times the main action has fired.
    pub activations: u32,
}

/// Whether the pointer is down, and on which button ([`MAIN`] or [`MENU`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// No pointer.
    Free,
    /// A pointer is down on this button.
    Held(usize),
}

/// One input to the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SplitInput {
    /// A pointer went down on this button.
    Press(usize),
    /// It let go over this button: activates it when it is the one pressed.
    Release(usize),
    /// It let go outside both.
    Cancel,
    /// Keys or the screen reader activate this button.
    Activate(usize),
    /// Keys move the ring to this button.
    Focus(usize),
    /// The app opens or closes the menu (it closed itself, or a key opened it).
    Open(bool),
}

/// The split button's motion: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct SplitModel {
    /// The feel.
    pub tuning: SplitTuning,
    /// The clock time the model has reached, seconds.
    pub time: f64,
    /// What it holds.
    pub value: Split,
    /// Whether a pointer is down.
    pub hold: Hold,
    /// The button the keyboard is on.
    pub cursor: usize,
    /// Each button's fill, 0 off role to 1 on role.
    pub fill: [SpringState; 2],
    /// The chevron's turn, in half turns (0 down, 1 up).
    pub turn: SpringState,
    /// The ring's position, in buttons from the main one.
    pub ring: SpringState,
}

impl SplitModel {
    /// At rest, the menu closed or open, at time `t`.
    pub fn new(open: bool, t: f64) -> Self {
        let at = |x| SpringState { x, v: 0. };
        let o = f32::from(u8::from(open));
        Self {
            tuning: SplitTuning::calm(),
            time: t,
            value: Split {
                open,
                activations: 0,
            },
            hold: Hold::Free,
            cursor: MAIN,
            fill: [at(0.), at(o)],
            turn: at(o),
            ring: at(0.),
        }
    }

    /// Where button `i`'s fill is headed: the menu button takes the on role while open; a press moves a fill
    /// `preview` toward the other role.
    fn target(&self, i: usize) -> f32 {
        let base = f32::from(u8::from(i == MENU && self.value.open));
        let held = f32::from(u8::from(self.hold == Hold::Held(i)));
        base + (1. - 2. * base) * held * self.tuning.group.preview
    }
}

impl Motion for SplitModel {
    type Input = SplitInput;
    type Value = Split;
    type Tuning = SplitTuning;

    fn value(&self) -> Split {
        self.value
    }

    fn time(&self) -> f64 {
        self.time
    }

    fn set_time(&mut self, t: f64) {
        self.time = t;
    }

    fn step(&mut self, dt: f32) {
        let t = self.tuning;
        for i in [MAIN, MENU] {
            let to = self.target(i);
            let k = if to > self.fill[i].x {
                t.group.settle
            } else {
                t.group.settle_exit
            };
            spring_step(&mut self.fill[i], to, k.0, k.1, dt);
        }
        let turn = f32::from(u8::from(self.value.open));
        spring_step(&mut self.turn, turn, t.turn.0, t.turn.1, dt);
        spring_step(
            &mut self.ring,
            self.cursor as f32,
            t.group.ring.0,
            t.group.ring.1,
            dt,
        );
    }

    fn apply_now(&mut self, input: SplitInput) {
        // (hold, input) → next. Every input retargets the springs from where they are: nothing jumps.
        let activate = |m: &mut Self, i: usize| {
            m.cursor = i;
            match i {
                MAIN => {
                    m.fill[MAIN].v += m.tuning.group.pulse_kick;
                    m.value.activations += 1;
                }
                _ => m.value.open = !m.value.open,
            }
        };
        match (self.hold, input) {
            (Hold::Free, SplitInput::Press(i)) if i <= MENU => {
                self.hold = Hold::Held(i);
                self.cursor = i;
            }
            (Hold::Held(held), SplitInput::Release(i)) => {
                self.hold = Hold::Free;
                if held == i {
                    activate(self, i);
                }
            }
            (Hold::Held(_), SplitInput::Cancel) => self.hold = Hold::Free,
            (_, SplitInput::Activate(i)) if i <= MENU => {
                self.hold = Hold::Free;
                activate(self, i);
            }
            (_, SplitInput::Focus(i)) if i <= MENU => self.cursor = i,
            (_, SplitInput::Open(open)) => self.value.open = open,
            (Hold::Free, SplitInput::Press(_) | SplitInput::Release(_) | SplitInput::Cancel)
            | (Hold::Held(_), SplitInput::Press(_))
            | (_, SplitInput::Activate(_) | SplitInput::Focus(_)) => {}
        }
    }

    fn moving(&self) -> bool {
        let rest = |s: &SpringState, at: f32| s.v == 0. && s.x == at;
        self.hold != Hold::Free
            || !(rest(&self.fill[MAIN], self.target(MAIN))
                && rest(&self.fill[MENU], self.target(MENU))
                && rest(&self.turn, f32::from(u8::from(self.value.open)))
                && rest(&self.ring, self.cursor as f32))
    }

    fn held(&self) -> bool {
        self.hold != Hold::Free
    }

    fn released(mut self) -> Self {
        self.hold = Hold::Free;
        self
    }

    fn set_tuning(&mut self, tuning: SplitTuning) {
        self.tuning = tuning;
    }

    fn key(&self, key: &str) -> Option<SplitInput> {
        // Key → move the ring, open or close the menu, or act on the focused button (WAI-ARIA menu button).
        match (key, self.value.open) {
            ("right" | "left", _) => Some(SplitInput::Focus(1 - self.cursor)),
            ("down", false) => Some(SplitInput::Open(true)),
            ("escape", true) => Some(SplitInput::Open(false)),
            ("space" | "enter", _) => Some(SplitInput::Activate(self.cursor)),
            _ => None,
        }
    }

    fn end(&self) -> Option<bool> {
        Some(self.value.open)
    }
}

/// What [`split_parts`] needs besides the model.
#[derive(Clone, Copy)]
pub struct Frame {
    /// The box's top-left, logical px; the buttons are centred in it.
    pub origin: Point<Pixels>,
    /// The box's width, logical px.
    pub width: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// The main label's width in logical px.
    pub label_width: f32,
    /// Whether the focus ring shows (keyboard focus).
    pub ring: bool,
    /// Sizes.
    pub metrics: SplitMetrics,
}

/// The split button's parts, in drawing order, device px: every size even about one whole-pixel centre line and
/// every edge whole, so GPUI's edge snapping draws exactly these rectangles.
pub fn split_parts(model: &SplitModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let (m, g) = (frame.metrics, frame.metrics.group);
    let cy = dev(f32::from(frame.origin.y) * s) + dev(g.height * s / 2.);
    let (bh, row, ring) = (even(g.height * s), even(g.label_row * s), dev(g.ring() * s));
    let (lw, gap, icon) = (dev(frame.label_width * s), dev(g.gap * s), even(m.icon * s));
    let main_w = m.main_w(frame.label_width, s);
    let menu_w = even(m.menu_w * s);
    let left =
        dev(f32::from(frame.origin.x) * s) + dev((frame.width * s - main_w - gap - menu_w) / 2.);
    let menu_left = left + main_w + gap;
    // The ring: between the two buttons' boxes by the fraction its position has travelled.
    let k = model.ring.x.clamp(0., 1.);
    let (rl, rr) = (
        dev(left + (menu_left - left) * k),
        dev(left + main_w + (menu_left + menu_w - left - main_w) * k),
    );
    vec![
        Part {
            name: "main",
            bounds: rect(left, cy - bh / 2., main_w, bh),
            opacity: 1.,
        },
        Part {
            name: "main-label",
            bounds: rect(dev(left + (main_w - lw) / 2.), cy - row / 2., lw, row),
            opacity: f32::from(u8::from(lw > 0.)),
        },
        Part {
            name: "menu",
            bounds: rect(menu_left, cy - bh / 2., menu_w, bh),
            opacity: 1.,
        },
        Part {
            name: "chevron",
            bounds: rect(menu_left + (menu_w - icon) / 2., cy - icon / 2., icon, icon),
            opacity: 1.,
        },
        Part {
            name: "ring",
            bounds: rect(
                rl - ring,
                cy - bh / 2. - ring,
                rr - rl + 2. * ring,
                bh + 2. * ring,
            ),
            opacity: f32::from(u8::from(frame.ring)),
        },
    ]
}

/// The split button's state entity.
pub type SplitState = ChoiceState<SplitModel>;

/// The parts hook: called each paint with the drawn parts (debug harnesses).
type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The elastic split button element: the main action and the menu button, centred in the box it is given.
#[derive(IntoElement)]
pub struct ElasticSplitButton {
    state: Entity<SplitState>,
    label: SharedString,
    width: Option<f32>,
    metrics: Option<SplitMetrics>,
    tuning: Option<SplitTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticSplitButton {
    /// A split button over `state`, as wide as its two buttons.
    pub fn new(state: &Entity<SplitState>, label: impl Into<SharedString>) -> Self {
        Self {
            state: state.clone(),
            label: label.into(),
            width: None,
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// Sizes for this instance, over the theme's (`theme.parts.elastic_split_button.metrics`).
    pub fn metrics(mut self, metrics: SplitMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: SplitTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// The box's width, logical px, over the buttons' own; they are centred in it, and a long label is cut to fit it.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Debug hook: `hook` gets every drawn part each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticSplitButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.elastic_split_button;
        let metrics = self.metrics.unwrap_or(tokens.metrics).at_text_scale(cx);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let g = metrics.group;
        let state = self.state.clone();
        state.update(cx, |s, cx| s.prepare(tuning, cx));
        let (open, disabled, focus) = {
            let s = state.read(cx);
            (s.value().open, s.disabled, s.focus.clone())
        };
        let colours = cx.theme().colors;
        let fills = ButtonFills::of(&colours, disabled);
        let font = elastic_font(window, cx);
        let (label, on_parts) = (self.label.clone(), self.on_parts);
        let scale = window.scale_factor();
        let ruler = Ruler::new(font.clone());
        let whole = ruler.width(window, &label, g.font);
        let main_w = metrics.main_w(whole, scale) / scale;
        let hug = main_w + metrics.beside(scale) / scale;
        let width = self.width.unwrap_or(hug);
        let hugs = self.width.is_none();
        let height = g.height;
        let paint_state = state.clone();
        let key_state = state.clone();
        // The screen reader's nodes sit under the canvas, so they never take its pointer.
        let left = (width - hug) / 2.;
        let menu_x = hug - metrics.menu_w;
        let spots = [(left, main_w), (left + menu_x, metrics.menu_w)];
        let node = |i: usize| {
            div()
                .id(("elastic-split-node", i))
                .absolute()
                .top_0()
                .left(px(spots[i].0))
                .w(px(spots[i].1))
                .h(px(g.height))
                .role(Role::Button)
        };
        div()
            .id(("elastic-split-button", state.entity_id()))
            .track_focus(&focus.clone().tab_stop(!disabled))
            .role(Role::Group)
            .aria_disabled(disabled)
            .relative()
            .w(px(width))
            // Siblings never squeeze it under what it paints; a column narrower than its buttons does.
            .flex_none()
            .when(hugs, |this| this.max_w_full())
            .h(px(height))
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                if !crate::slider::chorded(&event.keystroke.modifiers)
                    && key_state.update(cx, |s, cx| s.key(&event.keystroke.key, cx))
                {
                    cx.stop_propagation();
                }
            })
            .child(node(MAIN).aria_label(label.clone()))
            .child(
                node(MENU)
                    .aria_label(text(Text::MoreActions))
                    .aria_expanded(open)
                    .aria_has_popup(gpui::accesskit::HasPopup::Menu),
            )
            .child(
                canvas(
                    move |bounds, window, _| hitbox(bounds, window),
                    move |bounds, hitbox, window, cx| {
                        let s = window.scale_factor();
                        let width = f32::from(bounds.size.width);
                        // The last px is what rounding a width to even may add.
                        let room = match metrics.main_w(whole, s) + metrics.beside(s) {
                            all if all <= width * s + 1. => f32::INFINITY,
                            _ => width - (metrics.beside(s) + 2.) / s - 2. * g.pad,
                        };
                        let label = ruler.cut(window, &label, g.font, room);
                        let line_width = ruler.width(window, &label, g.font);
                        let mark = crate::part_draw::focus_visible(&focus, window);
                        let model = paint_state.read(cx).model.clone();
                        let frame = Frame {
                            origin: bounds.origin,
                            width,
                            scale: s,
                            label_width: line_width,
                            ring: crate::part_draw::ring_visible(&focus, window, cx),
                            metrics,
                        };
                        let parts = split_parts(&model, &frame);
                        let (hovers, fading) = paint_state.read(cx).hovers(cx);
                        let fill = |i: usize| {
                            // The arrow keys' button has the fill of one under the pointer.
                            let near = match mark {
                                true => 1. - (model.ring.x - i as f32).abs(),
                                false => 0.,
                            };
                            fills.fill(
                                model.fill[i].x,
                                model.tuning.group.preview,
                                hovers[i].max(near),
                            )
                        };
                        for part in parts.iter().filter(|p| p.opacity > 0.) {
                            let b = logical(&part.bounds, s);
                            // Part → how it is drawn. A new part adds a row.
                            match part.name {
                                "ring" => paint_box_ring(
                                    window,
                                    &cx.theme().radius,
                                    &part.bounds,
                                    s,
                                    ring_corners(model.ring.x, 2, &g),
                                    g.ring_w,
                                    colours.ring,
                                ),
                                "main" => paint_box_corners(
                                    window,
                                    &cx.theme().radius,
                                    &part.bounds,
                                    s,
                                    corners(0, 2, &g),
                                    fill(MAIN),
                                ),
                                "menu" => paint_box_corners(
                                    window,
                                    &cx.theme().radius,
                                    &part.bounds,
                                    s,
                                    corners(1, 2, &g),
                                    fill(MENU),
                                ),
                                "main-label" => {
                                    let colour = fills.ink(fill(MAIN));
                                    let line = shape(window, &label, g.font, colour, &font);
                                    paint_text(&line, &b, TextAlign::Left, window, cx);
                                }
                                "chevron" => {
                                    let colour = fills.ink(fill(MENU));
                                    let turn = model.turn.x.clamp(0., 1.);
                                    let drawn = parallax_icons::MORPHS
                                        .iter()
                                        .find_map(|p| {
                                            p.at_named("chevron-down", "chevron-up", turn)
                                        })
                                        .and_then(Result::ok);
                                    if let Some(paths) = drawn {
                                        paint_icon(
                                            window,
                                            &paths,
                                            b,
                                            metrics.icon,
                                            metrics.stroke,
                                            colour,
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                        if let Some(hook) = &on_parts {
                            hook(&parts, window, cx);
                        }
                        if (model.moving() || fading)
                            && matches!(paint_state.read(cx).clock, Clock::Live(_))
                        {
                            window.request_animation_frame();
                        }
                        // Hit spans of the two buttons in the canvas's own logical px.
                        let span = |name: &str| {
                            parts.iter().find(|p| p.name == name).map_or((0., 0.), |p| {
                                let x = p.bounds.origin.x / s - f32::from(bounds.origin.x);
                                (x, x + p.bounds.size.width / s)
                            })
                        };
                        let spans = [span("main"), span("menu")];
                        let band = (0., g.height);
                        let button_at = move |p: Point<f32>| {
                            (p.y >= band.0 && p.y <= band.1)
                                .then(|| spans.iter().position(|(a, b)| p.x >= *a && p.x <= *b))
                                .flatten()
                        };
                        follow_hover(window, &hitbox, &paint_state, button_at);
                        wire(
                            window,
                            hitbox,
                            bounds,
                            &paint_state,
                            cx,
                            move |p| button_at(p).map(SplitInput::Press),
                            |_| None,
                            move |p| {
                                Some(button_at(p).map_or(SplitInput::Cancel, SplitInput::Release))
                            },
                        );
                    },
                )
                .size_full(),
            )
    }
}

impl ChoiceState<SplitModel> {
    /// A split button state with the menu `open` or closed, on the live clock.
    pub fn split_button(open: bool, cx: &mut Context<Self>) -> Self {
        Self::new(|t| SplitModel::new(open, t), cx)
    }
}
