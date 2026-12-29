// Ported from Liquid Glass UI (https://github.com/bilalgursen/liquid-glass) @ 64e8148 (`engine.ts`: press, hover, slide;
// `glass-popup.tsx`; `glass-tab-bar-motion.ts`; `glass-slider.tsx`: how far a held thumb grows), MIT, Copyright (c) 2026
// Bilal Abdullah Gürşen. See third_party/liquid-glass-ui/PORTED.md.
//
// Dropped: their stepper (parallax-motion's springs), droplets and buds.

//! How glass moves. Glass may bounce; nothing else does. The springs live in [`GlassTokens::motion`](crate::GlassTokens),
//! and [`glass_transition`] alone decides whether a part gets one, so a widget never asks what it is made of. Closing,
//! colours and opacity never bounce. See docs/widgets-glass.md.

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement as _, LayoutId, MaterialTier, PaintTransform, Pixels, Window, point, px,
};
use parallax_motion::{Spring, Transition};

use crate::theme_tokens::Settles;
use crate::toggle_control::ThumbMotion;
use crate::{ActiveTheme as _, Material};

/// One of glass's springs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassSpring {
    /// Its undamped angular frequency, radians a second: higher is quicker.
    pub pace: f32,
    /// Its damping ratio: 1 never passes its target, less bounces more.
    pub damping: f32,
}

impl GlassSpring {
    pub(crate) const fn new(pace: f32, damping: f32) -> Self {
        Self { pace, damping }
    }
}

impl From<GlassSpring> for Transition {
    fn from(spring: GlassSpring) -> Self {
        Spring::from_ratio_stiffness(spring.damping, spring.pace * spring.pace).into()
    }
}

/// The springs of a look's glass ([`GlassTokens::motion`](crate::GlassTokens)).
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct GlassMotion {
    /// A part swelling while it is held.
    pub press: GlassSpring,
    /// A part widening under the pointer.
    pub hover_across: GlassSpring,
    /// A part rising under the pointer.
    pub hover_up: GlassSpring,
    /// A selection sliding to the new item.
    pub select: GlassSpring,
    /// A popup opening.
    pub open: GlassSpring,
    /// A surface travelling to its place: a dialog, a toast.
    pub cross: GlassSpring,
    /// A popup or a dialog going away.
    pub close: GlassSpring,
    /// A tab bar's pill settling.
    pub bar: GlassSpring,
}

impl GlassMotion {
    /// The neutral look's springs.
    pub const NEUTRAL: GlassMotion = GlassMotion {
        press: GlassSpring::new(16., 0.6),
        // The pointer only passes by: at rest in a quarter of a second, no wobble. A press bounces, once.
        hover_across: GlassSpring::new(30., 1.),
        hover_up: GlassSpring::new(30., 1.),
        select: GlassSpring::new(14., 0.75),
        // As every popup: there in 180 ms, gone in 140 (`Settles`).
        open: GlassSpring::new(6640. / Settles::OPEN, 1.),
        cross: GlassSpring::new(16., 0.58),
        close: GlassSpring::new(6640. / Settles::CLOSE, 1.),
        // A period of .4 s.
        bar: GlassSpring::new(std::f32::consts::TAU / 0.4, 0.85),
    };
}

/// How much a held part grows, and the most it grows by on any side.
const PRESS: (f32, Pixels) = (1.08, px(6.));
/// How much a part widens under the pointer, and how far it rises, over its height.
const HOVER: (f32, f32) = (1.04, 0.08);
/// How much a held thumb grows as it turns into a lens: the source's grows from 132 to 245.
const HELD_THUMB: f32 = 245. / 132.;

/// The transition of a part made of `material`: the glass spring `pick` names when the look sets glass motion and this
/// window draws the material as glass, else `shared`, the theme's own. Retargeting a motion with either keeps its place
/// and speed; under reduced motion both land at once.
pub(crate) fn glass_transition(
    material: Material,
    pick: fn(&GlassMotion) -> GlassSpring,
    shared: Transition,
    window: &Window,
    cx: &App,
) -> Transition {
    match (material, cx.theme().material.glass.motion) {
        (Material::Backdrop(_), Some(motion)) if draws_glass(window) => pick(&motion).into(),
        _ => shared,
    }
}

/// [`glass_transition`] for a popup of `material`: how it opens and how it goes away.
pub(crate) fn popup_transitions(
    material: Material,
    (open, close): (Transition, Transition),
    window: &Window,
    cx: &App,
) -> (Transition, Transition) {
    // A popup only settles: it ends where nobody sees it move, not a tenth of a second after.
    let settles = |spring: GlassSpring| Spring {
        overshoot_clamping: true,
        energy_threshold: 1e-6,
        ..Spring::from_ratio_stiffness(spring.damping, spring.pace * spring.pace)
    };
    match (material, cx.theme().material.glass.motion) {
        (Material::Backdrop(_), Some(motion)) if draws_glass(window) => {
            (settles(motion.open).into(), settles(motion.close).into())
        }
        _ => (open, close),
    }
}

/// Whether `window` draws a backdrop as glass, not as its fallback colour.
pub(crate) fn draws_glass(window: &Window) -> bool {
    window.material_tier() != MaterialTier::Solid
}

/// Whether a selection of `length` that is `off` its place still flies as a lens. From a quarter of its length on it
/// lands: the lens is a thumb again as it settles, and a spring's bounce past its place does not lift it anew.
pub(crate) fn in_flight(off: Pixels, length: Pixels) -> bool {
    off.abs() > length / 4.
}

/// How much a part of `length` grows on each side when it is held.
pub(crate) fn press_growth(length: Pixels) -> Pixels {
    growth(length, PRESS.0)
}

/// `by`, which a thing grows to each of its sides, on whole device px: layout puts each edge on one by itself, and the
/// thing would leave its middle by one.
pub(crate) fn whole_sides(by: Pixels, window: &Window) -> Pixels {
    let scale = window.scale_factor();
    (by * scale).round() / scale
}

/// How much a thumb of `length` grows on each side as it turns into a lens.
pub(crate) fn held_growth(length: Pixels) -> Pixels {
    growth(length, HELD_THUMB)
}

fn growth(length: Pixels, scale: f32) -> Pixels {
    (length * ((scale - 1.) / 2.)).min(PRESS.1)
}

/// `part` answering the pointer as glass does: it widens and rises under it, and swells while held. A part that is not
/// glass, or a look with no glass motion, is returned as it is.
pub(crate) fn answering(
    part: AnyElement,
    id: ElementId,
    material: Material,
    (hovered, held): (bool, bool),
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let (Material::Backdrop(_), Some(motion), true) =
        (material, theme.material.glass.motion, draws_glass(window))
    else {
        return part;
    };
    let reduce = theme.motion.reduce_motion;
    let state = window.use_keyed_state(id, cx, |_, _| {
        [(); 3].map(|()| ThumbMotion::new(0., reduce))
    });
    let on = |on: bool| if on { 1. } else { 0. };
    // Held, it swells where it is: the hover lets go.
    let rows = [
        (on(held), motion.press),
        (on(hovered && !held), motion.hover_across),
        (on(hovered && !held), motion.hover_up),
    ];
    let [press, wide, up] = state.update(cx, |state, cx| {
        let mut at = [0.; 3];
        for ((at, motion), (target, spring)) in at.iter_mut().zip(state).zip(rows) {
            *at = motion.sample(target, Some(spring.into()), window, cx);
        }
        at
    });
    match (press, wide, up) {
        (0., 0., 0.) => part,
        _ => Answer {
            part,
            press,
            wide,
            up,
        }
        .into_any_element(),
    }
}

/// A part painted swollen, widened and risen; it keeps its place in the layout, and its hit box follows what is drawn.
struct Answer {
    part: AnyElement,
    press: f32,
    wide: f32,
    up: f32,
}

impl Answer {
    fn transform(&self, bounds: Bounds<Pixels>) -> PaintTransform {
        let (width, height) = (bounds.size.width, bounds.size.height);
        let longer = width.max(height);
        let held = press_growth(longer) * 2. / longer.max(px(1.)) * self.press;
        let hover = growth(longer, HOVER.0) * 2. / longer.max(px(1.)) * self.wide;
        PaintTransform::scale_about(1. + held + hover, bounds.center()).then(
            PaintTransform::translate(point(px(0.), -height * HOVER.1 * self.up)),
        )
    }
}

impl Element for Answer {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.part.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_paint_transform(self.transform(bounds), |window| {
            self.part.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_paint_transform(self.transform(bounds), |window| self.part.paint(window, cx));
    }
}
