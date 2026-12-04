// Ported from flutter/flutter packages/flutter/lib/src/material/ink_ripple.dart @ the stable tag pinned in
// third_party/flutter/PORTED.md. Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Dropped: `InkFeature`/`MaterialInkController` (the render-object ink tree), `InkSplash`/`InkSparkle`, the
// `onRemoved` callback, and `rectCallback`/`customBorder` (the clip is the element's bounds).

//! G1: ink. A circle grows from the press point (Flutter's `InkRipple`), fades out after release, and the part's
//! state layer shows hover, focus and press as a flat overlay. Frames are asked for only while a ripple moves.
//! See docs/widgets-parts.md.

use std::time::Duration;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    Bounds, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Point,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, fill, point, px, size,
};
use parallax_motion::{Curve as _, Curves};
use web_time::Instant;

use crate::{
    ActiveTheme as _, InkKind, InkRipple, InkTokens, pointer::hover_by_touch, press_track,
};

/// What one ripple looks like at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RippleFrame {
    pub radius: Pixels,
    pub center: Point<Pixels>,
    /// Multiplier of the ink's opacity, 0..=1.
    pub alpha: f32,
}

/// Flutter's `_getSplashRadiusForPositionInSize`: the distance from `origin` to the farthest corner of `size`.
pub(crate) fn target_radius(size: gpui::Size<Pixels>, origin: Point<Pixels>) -> Pixels {
    let corners = [
        point(px(0.), px(0.)),
        point(size.width, px(0.)),
        point(px(0.), size.height),
        point(size.width, size.height),
    ];
    corners
        .into_iter()
        .map(|c| (f32::from(c.x - origin.x).powi(2) + f32::from(c.y - origin.y).powi(2)).sqrt())
        .fold(0., f32::max)
        .into()
}

fn interval(elapsed: Duration, begin: Duration, end: Duration) -> f32 {
    ((elapsed.as_secs_f32() - begin.as_secs_f32()) / (end - begin).as_secs_f32()).clamp(0., 1.)
}

/// The ripple `since_down` after the press, `since_up` after the release (`None` while held), in a box of `size`
/// pressed at `origin`. `None` once it has faded out. Flutter's controllers: the radius and the origin ease over
/// `radius` from the press point to the centre, alpha rises over `fade_in`, and after release falls over `fade_out`.
pub(crate) fn frame(
    spec: &InkRipple,
    size: gpui::Size<Pixels>,
    origin: Point<Pixels>,
    since_down: Duration,
    since_up: Option<Duration>,
) -> Option<RippleFrame> {
    if since_up.is_some_and(|up| up >= spec.fade_out) {
        return None;
    }
    let target = target_radius(size, origin);
    let ease = |t: f32| Curves::EASE.transform(t);
    let t = ease(interval(since_down, Duration::ZERO, spec.radius));
    let start = f32::from(target) * spec.start_fraction;
    let radius = px(start + (f32::from(target) + f32::from(spec.end_extra) - start) * t);
    let centre = point(size.width / 2., size.height / 2.);
    let center = point(
        origin.x + (centre.x - origin.x) * t,
        origin.y + (centre.y - origin.y) * t,
    );
    let rise = interval(since_down, Duration::ZERO, spec.fade_in);
    let fall = since_up.map_or(1., |up| 1. - interval(up, Duration::ZERO, spec.fade_out));
    Some(RippleFrame {
        radius,
        center,
        alpha: rise * fall,
    })
}

/// One press: where, when, and when it was let go.
#[derive(Clone, Copy)]
struct Press {
    origin: Point<Pixels>,
    down: Instant,
    up: Option<Instant>,
}

/// The ripples of one ink layer, kept in keyed state, and whether the pointer is over it (for a surface that does not
/// track hover itself).
#[derive(Default)]
struct Ripples {
    presses: Vec<Press>,
    hovered: bool,
}

impl Ripples {
    /// The element's origin is not known here: the window position is stored, `paint` subtracts it.
    fn press(&mut self, origin: Point<Pixels>, now: Instant) {
        self.presses.push(Press {
            origin,
            down: now,
            up: None,
        });
    }

    fn release(&mut self, now: Instant) {
        self.presses
            .iter_mut()
            .filter(|p| p.up.is_none())
            .for_each(|press| press.up = Some(now));
    }

    /// A press that leaves nothing to fade: the state layer alone follows it.
    fn forget(&mut self, _: Instant) {
        self.presses.clear();
    }
}

/// What an ink layer listens for, from its tokens: nothing, the press (for the state layer), or ripples too.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tracking {
    Off,
    PressState,
    Ripple,
}

/// G1: the ink layer. Put it as the last child of a `relative` part (the button's surface); it fills the part, paints
/// the state layer and ripples over it, and lets every pointer event through. With the default [`InkKind::None`] it paints nothing and asks for no frame.
/// `hovered` is the surface's own hover, or `None` for the layer to track the pointer over itself (it covers the
/// surface).
pub(crate) fn ink(
    id: impl Into<gpui::ElementId>,
    tokens: InkTokens,
    hovered: Option<bool>,
    focused: bool,
    window: &mut Window,
    cx: &mut gpui::App,
) -> impl IntoElement {
    let color = tokens.color.unwrap_or(cx.theme().colors.foreground);
    let layer = tokens.state_layer;
    let ripples = window.use_keyed_state(id, cx, |_, _| Ripples::default());
    let own_hover = hovered.is_none() && layer.hover > 0.;
    let hovered = hovered.unwrap_or_else(|| ripples.read(cx).hovered);
    let pressed = ripples.read(cx).presses.iter().any(|p| p.up.is_none());
    let overlay = [
        (pressed, layer.press),
        (focused, layer.focus),
        (hovered, layer.hover),
    ]
    .into_iter()
    .find_map(|(on, alpha)| (on && alpha > 0.).then_some(alpha))
    .unwrap_or(0.);
    let tracking = match (tokens.kind, layer.press > 0.) {
        (InkKind::Ripple, _) => Tracking::Ripple,
        (_, true) => Tracking::PressState,
        (_, false) => Tracking::Off,
    };
    let ripple_spec = (tracking == Tracking::Ripple).then_some(tokens.ripple);
    let paint_state = ripples.clone();
    let hover_state = ripples.clone();
    let layer = div()
        .id("ink-layer")
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .when(own_hover, move |el| {
            el.on_hover(move |on, window, cx| {
                if *on && hover_by_touch(window) {
                    return;
                }
                hover_state.update(cx, |r, _| r.hovered = *on);
                window.refresh();
            })
        });
    let layer = match tracking {
        Tracking::Off => layer,
        Tracking::PressState => press_track::listen(
            layer,
            &ripples,
            |r, at, now| r.press(at, now),
            Ripples::forget,
        ),
        Tracking::Ripple => press_track::listen(
            layer,
            &ripples,
            |r, at, now| r.press(at, now),
            Ripples::release,
        ),
    };
    layer.child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                paint(
                    bounds,
                    overlay,
                    color,
                    ripple_spec.as_ref(),
                    &paint_state,
                    window,
                    cx,
                )
            },
        )
        .absolute()
        .size_full(),
    )
}

/// `surface` with the ink layer over it when the theme's `parts.ink` asks for ink or a state layer, else `surface`
/// as it was. Every pressable widget with a surface calls this once, so a look turns ink on for all of them. The
/// surface becomes `relative` and clips its children to its bounds.
pub(crate) fn pressable<E: gpui::Styled + gpui::ParentElement>(
    surface: E,
    id: impl Into<gpui::ElementId>,
    hovered: Option<bool>,
    focused: bool,
    window: &mut Window,
    cx: &mut gpui::App,
) -> E {
    let tokens = cx.theme().parts.ink;
    let layer = tokens.state_layer;
    let on =
        tokens.kind != InkKind::None || layer.press > 0. || layer.hover > 0. || layer.focus > 0.;
    match on {
        true => surface
            .relative()
            .overflow_hidden()
            .child(ink(id, tokens, hovered, focused, window, cx)),
        false => surface,
    }
}

fn paint(
    bounds: Bounds<Pixels>,
    overlay: f32,
    color: Hsla,
    spec: Option<&InkRipple>,
    ripples: &gpui::Entity<Ripples>,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
        if overlay > 0. {
            window.paint_quad(fill(bounds, color.opacity(overlay)));
        }
        let Some(spec) = spec else {
            return;
        };
        let now = cx.background_executor().now();
        let mut moving = false;
        ripples.update(cx, |r, _| {
            r.presses.retain(|press| {
                let local = point(
                    press.origin.x - bounds.origin.x,
                    press.origin.y - bounds.origin.y,
                );
                let Some(f) = frame(
                    spec,
                    bounds.size,
                    local,
                    now - press.down,
                    press.up.map(|up| now - up),
                ) else {
                    return false;
                };
                // Held and fully grown: nothing moves, so no frame is asked for.
                moving |= press.up.is_some() || now - press.down < spec.radius;
                let circle = Bounds::new(
                    point(
                        bounds.origin.x + f.center.x - f.radius,
                        bounds.origin.y + f.center.y - f.radius,
                    ),
                    size(f.radius * 2., f.radius * 2.),
                );
                window.paint_quad(
                    fill(circle, color.opacity(spec.opacity * f.alpha)).corner_radii(f.radius),
                );
                true
            });
        });
        if moving {
            window.request_animation_frame();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: gpui::Size<Pixels> = size(px(100.), px(40.));

    #[test]
    fn target_radius_reaches_the_farthest_corner() {
        // (name, origin, expected)
        let rows = [
            (
                "top left",
                point(px(0.), px(0.)),
                (100f32.powi(2) + 40f32.powi(2)).sqrt(),
            ),
            (
                "centre",
                point(px(50.), px(20.)),
                (50f32.powi(2) + 20f32.powi(2)).sqrt(),
            ),
        ];
        for (name, origin, expected) in rows {
            assert!(
                (f32::from(target_radius(SIZE, origin)) - expected).abs() < 1e-3,
                "{name}"
            );
        }
    }

    #[test]
    fn a_ripple_follows_flutters_timeline() {
        let spec = InkRipple::FLUTTER;
        let origin = point(px(10.), px(10.));
        let ms = Duration::from_millis;
        // (name, since down, since up, expected alpha, radius check)
        let rows: [(&str, Duration, Option<Duration>, Option<f32>); 5] = [
            ("at the press", ms(0), None, Some(0.)),
            ("faded in", ms(75), None, Some(1.)),
            ("held, grown", ms(1000), None, Some(1.)),
            (
                "half faded out",
                ms(300),
                Some(ms(187)),
                Some(1. - 187. / 375.),
            ),
            ("gone", ms(700), Some(ms(375)), None),
        ];
        for (name, down, up, alpha) in rows {
            let got = frame(&spec, SIZE, origin, down, up);
            assert_eq!(
                got.map(|f| (f.alpha * 100.).round() / 100.),
                alpha.map(|a| (a * 100.).round() / 100.),
                "{name}"
            );
        }
        let start = frame(&spec, SIZE, origin, ms(0), None).expect("starts");
        let end = frame(&spec, SIZE, origin, ms(225), None).expect("grown");
        let target = f32::from(target_radius(SIZE, origin));
        assert!(
            (f32::from(start.radius) - target * 0.3).abs() < 1e-3,
            "starts at 30%"
        );
        assert!(
            (f32::from(end.radius) - (target + 5.)).abs() < 1e-3,
            "ends at target + 5"
        );
        assert_eq!(
            end.center,
            point(px(50.), px(20.)),
            "the centre moves to the middle"
        );
    }

    #[test]
    fn the_default_ink_paints_nothing() {
        assert_eq!(InkTokens::default().kind, InkKind::None);
        assert_eq!(
            InkTokens::default().state_layer,
            crate::StateLayer::default()
        );
    }
}
