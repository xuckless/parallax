// Ported from gskinner/flutter_animate lib/src/effects/{effect.dart, fade_effect.dart, slide_effect.dart,
// move_effect.dart, scale_effect.dart, tint_effect.dart, shake_effect.dart, custom_effect.dart} @ v4.5.2
// (62c12040b1e3f80403b4fbfa48649155df006eb5). Copyright (c) 2022, Grant Skinner. BSD-3-Clause, see
// third_party/flutter_animate/LICENSE.
//
// Each effect keeps flutter_animate's begin/end defaults (`neutralValue`, `defaultValue`) and draws through one
// layout-transparent `Layer` element, as each Flutter effect wraps its child in one transition widget:
// `FadeTransition` → subtree opacity (patch 0097), `SlideTransition` / `Transform.translate` → the element offset
// (hit tests follow, as `transformHitTests: true`), `Transform.scale` → the paint transform (patch 0098; hit tests
// stay on the layout box), `ColorFiltered` tint → a quad of the tint colour over the element. Changed: `MoveEffect`
// offsets may also be fractions of the window (`Reach`), for Reanimated's presets; `ScaleEffect` is uniform (0098
// has no non-uniform scale) with its alignment in fractions of the size (0.5, 0.5 = Flutter's `Alignment.center`);
// `ShakeEffect` shakes by offset only (no rotation in 0098), so its default is 5 px sideways (Flutter's default is a
// pi/36 rotation); a tint also colours transparent pixels inside the element's box (Flutter's colour matrix keeps
// alpha). Dropped: `getOptimizedBuilder` (GPUI rebuilds each frame), `transformHitTests`.

use std::{f32::consts::PI, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, Hsla, InspectorElementId,
    IntoElement, LayoutId, PaintTransform, Pixels, Point, Size, Window, fill, point, px,
};

use super::EffectEntry;
use crate::curves::Lerp;

/// An effect of a chain (flutter_animate's `Effect`). Implement it for a reusable effect of your own: give its
/// [`Look`] (drawn by a [`Layer`]) or, for anything else, override `build`. A one-off is a [`CustomEffect`]
/// (`.custom(begin, end, builder)`).
///
/// `progress` is the row's eased progress: 0 until the row starts, 1 after it ends (an overshooting curve or a
/// spring goes past them). `entry` is the row with its timing resolved.
pub trait Effect {
    /// How the element looks at `progress` in a window of `viewport` size; `None` leaves it as it is.
    fn look(&self, progress: f32, entry: &EffectEntry, viewport: Size<Pixels>) -> Option<Look> {
        let _ = (progress, entry, viewport);
        None
    }

    /// Wraps `child` for this frame (flutter_animate's `build`); by default in a [`Layer`] with [`Self::look`].
    fn build(
        &self,
        child: AnyElement,
        progress: f32,
        entry: &EffectEntry,
        window: &Window,
    ) -> AnyElement {
        match self.look(progress, entry, window.viewport_size()) {
            Some(look) => look.wrap(child),
            None => child,
        }
    }
}

/// What a built-in effect does to its element for one frame. To add a kind: a variant and its rows in
/// `Layer::prepaint` and `Layer::paint`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    /// Multiplies the subtree's opacity.
    Opacity(f32),
    /// Moves the subtree (painting and hit testing) by pixels.
    Translate(Point<Pixels>),
    /// Moves the subtree by fractions of its own size.
    Slide(Point<f32>),
    /// Scales what the subtree paints about a point given in fractions of its size (hit testing stays put).
    Scale {
        /// The factor.
        scale: f32,
        /// The fixed point, in fractions of the size: (0.5, 0.5) is the centre.
        alignment: Point<f32>,
    },
    /// Paints this colour over the element's box (its alpha is the tint's strength).
    Tint(Hsla),
}

impl Look {
    /// Wraps `child` in a [`Layer`] that looks like this.
    pub fn wrap(self, child: AnyElement) -> AnyElement {
        Layer { look: self, child }.into_any_element()
    }
}

/// A layout-transparent wrapper: takes its child's layout, and moves, fades, scales or tints what the child draws.
pub struct Layer {
    /// How the child looks.
    pub look: Look,
    /// What is drawn.
    pub child: AnyElement,
}

impl Element for Layer {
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
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        let mut prepaint = |window: &mut Window| {
            child.prepaint(window, cx);
        };
        match self.look {
            Look::Opacity(opacity) => window.with_element_opacity(Some(opacity), prepaint),
            Look::Translate(offset) => window.with_element_offset(offset, prepaint),
            Look::Slide(fraction) => window.with_element_offset(
                point(
                    bounds.size.width * fraction.x,
                    bounds.size.height * fraction.y,
                ),
                prepaint,
            ),
            Look::Scale { scale, alignment } => {
                window.with_paint_transform(scale_about(scale, alignment, bounds), prepaint)
            }
            Look::Tint(_) => prepaint(window),
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        match self.look {
            Look::Opacity(opacity) => {
                window.with_element_opacity(Some(opacity), |window| child.paint(window, cx))
            }
            Look::Translate(_) | Look::Slide(_) => child.paint(window, cx),
            Look::Scale { scale, alignment } => window
                .with_paint_transform(scale_about(scale, alignment, bounds), |window| {
                    child.paint(window, cx)
                }),
            Look::Tint(colour) => {
                child.paint(window, cx);
                window.paint_quad(fill(bounds, colour));
            }
        }
    }
}

fn scale_about(scale: f32, alignment: Point<f32>, bounds: Bounds<Pixels>) -> PaintTransform {
    PaintTransform::scale_about(
        scale,
        bounds.origin
            + point(
                bounds.size.width * alignment.x,
                bounds.size.height * alignment.y,
            ),
    )
}

/// Fades the element (`FadeTransition`). Default 0 to 1; given only `end`, from 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FadeEffect {
    /// Opacity at the start.
    pub begin: f32,
    /// Opacity at the end.
    pub end: f32,
}

impl FadeEffect {
    /// Opacity that leaves the element as it is.
    pub const NEUTRAL_VALUE: f32 = 1.0;
    /// Opacity a fade starts from by default.
    pub const DEFAULT_VALUE: f32 = 0.0;

    /// flutter_animate's defaults: `begin ?? (end == null ? defaultValue : neutralValue)`, `end ?? neutralValue`.
    pub fn new(begin: Option<f32>, end: Option<f32>) -> Self {
        FadeEffect {
            begin: begin.unwrap_or(match end {
                None => Self::DEFAULT_VALUE,
                Some(_) => Self::NEUTRAL_VALUE,
            }),
            end: end.unwrap_or(Self::NEUTRAL_VALUE),
        }
    }
}

impl Effect for FadeEffect {
    fn look(&self, progress: f32, _: &EffectEntry, _: Size<Pixels>) -> Option<Look> {
        Some(Look::Opacity(f32::lerp(self.begin, self.end, progress)))
    }
}

/// Moves the element by fractions of its size (`SlideTransition`). Default from `(0, -0.5)` (half its height up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlideEffect {
    /// Offset at the start, in fractions of the size.
    pub begin: Point<f32>,
    /// Offset at the end.
    pub end: Point<f32>,
}

impl SlideEffect {
    /// The offset that leaves the element in place, per axis.
    pub const NEUTRAL_SLIDE: f32 = 0.0;
    /// The vertical offset a slide starts from by default.
    pub const DEFAULT_SLIDE: f32 = -0.5;

    /// flutter_animate's defaults, as `FadeEffect`'s.
    pub fn new(begin: Option<Point<f32>>, end: Option<Point<f32>>) -> Self {
        let neutral = Point::new(Self::NEUTRAL_SLIDE, Self::NEUTRAL_SLIDE);
        SlideEffect {
            begin: begin.unwrap_or(match end {
                None => Point::new(Self::NEUTRAL_SLIDE, Self::DEFAULT_SLIDE),
                Some(_) => neutral,
            }),
            end: end.unwrap_or(neutral),
        }
    }

    /// `slideX`/`slideY`'s defaults for one axis.
    pub fn axis(begin: Option<f32>, end: Option<f32>) -> (f32, f32) {
        let begin = begin.unwrap_or(match end {
            None => Self::DEFAULT_SLIDE,
            Some(_) => Self::NEUTRAL_SLIDE,
        });
        (begin, end.unwrap_or(Self::NEUTRAL_SLIDE))
    }
}

impl Effect for SlideEffect {
    fn look(&self, progress: f32, _: &EffectEntry, _: Size<Pixels>) -> Option<Look> {
        Some(Look::Slide(Point::lerp(self.begin, self.end, progress)))
    }
}

/// An offset in pixels plus fractions of the window's size (Reanimated's presets start off screen).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reach {
    /// Pixels.
    pub px: Point<Pixels>,
    /// Fractions of the window's width and height, added to `px`.
    pub window: Point<f32>,
}

impl Reach {
    /// The offset in a window of `viewport` size.
    pub fn at(self, viewport: Size<Pixels>) -> Point<Pixels> {
        self.px
            + point(
                viewport.width * self.window.x,
                viewport.height * self.window.y,
            )
    }
}

impl From<Point<Pixels>> for Reach {
    fn from(px: Point<Pixels>) -> Self {
        Reach {
            px,
            window: Point::default(),
        }
    }
}

/// Moves the element by pixels (`Transform.translate`). Default from `(0, -16)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveEffect {
    /// Offset at the start.
    pub begin: Reach,
    /// Offset at the end.
    pub end: Reach,
}

impl MoveEffect {
    /// The vertical offset a move starts from by default.
    pub const DEFAULT_MOVE: Pixels = px(-16.);

    /// flutter_animate's defaults, as `FadeEffect`'s.
    pub fn new(begin: Option<Reach>, end: Option<Reach>) -> Self {
        MoveEffect {
            begin: begin.unwrap_or(match end {
                None => Point::new(Pixels::ZERO, Self::DEFAULT_MOVE).into(),
                Some(_) => Reach::default(),
            }),
            end: end.unwrap_or_default(),
        }
    }

    /// `moveX`/`moveY`'s defaults for one axis.
    pub fn axis(begin: Option<Pixels>, end: Option<Pixels>) -> (Pixels, Pixels) {
        let begin = begin.unwrap_or(match end {
            None => Self::DEFAULT_MOVE,
            Some(_) => Pixels::ZERO,
        });
        (begin, end.unwrap_or(Pixels::ZERO))
    }
}

impl Effect for MoveEffect {
    fn look(&self, progress: f32, _: &EffectEntry, viewport: Size<Pixels>) -> Option<Look> {
        Some(Look::Translate(Point::lerp(
            self.begin.at(viewport),
            self.end.at(viewport),
            progress,
        )))
    }
}

/// Scales the element about `alignment` (`Transform.scale`, uniform). Default 0 to 1; given only `end`, from 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleEffect {
    /// Scale at the start.
    pub begin: f32,
    /// Scale at the end.
    pub end: f32,
    /// The point that stays put, in fractions of the size (default the centre).
    pub alignment: Point<f32>,
}

impl ScaleEffect {
    /// The scale that leaves the element as it is.
    pub const NEUTRAL_SCALE: f32 = 1.0;
    /// The scale a scale effect starts from by default.
    pub const DEFAULT_SCALE: f32 = 0.0;
    /// The smallest scale drawn (flutter_animate issue 79: a zero scale breaks the transform).
    pub const MIN_SCALE: f32 = 0.000001;

    /// flutter_animate's defaults, as `FadeEffect`'s, about the centre.
    pub fn new(begin: Option<f32>, end: Option<f32>) -> Self {
        ScaleEffect {
            begin: begin.unwrap_or(match end {
                None => Self::DEFAULT_SCALE,
                Some(_) => Self::NEUTRAL_SCALE,
            }),
            end: end.unwrap_or(Self::NEUTRAL_SCALE),
            alignment: Point::new(0.5, 0.5),
        }
    }
}

impl Effect for ScaleEffect {
    fn look(&self, progress: f32, _: &EffectEntry, _: Size<Pixels>) -> Option<Look> {
        Some(Look::Scale {
            scale: f32::lerp(self.begin, self.end, progress).max(Self::MIN_SCALE),
            alignment: self.alignment,
        })
    }
}

/// Tints the element with `color` at a strength from `begin` to `end` (0: none, 1: all `color`, times its alpha).
/// Default 0 to 1 in black.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TintEffect {
    /// Strength at the start.
    pub begin: f32,
    /// Strength at the end.
    pub end: f32,
    /// The tint.
    pub color: Hsla,
}

impl TintEffect {
    /// The strength that leaves the element as it is.
    pub const NEUTRAL_VALUE: f32 = 0.0;
    /// The strength a tint ends at by default.
    pub const DEFAULT_VALUE: f32 = 1.0;

    /// flutter_animate's defaults: `begin ?? neutralValue`, `end ?? (begin == null ? defaultValue : neutralValue)`,
    /// colour opaque black.
    pub fn new(color: Option<Hsla>, begin: Option<f32>, end: Option<f32>) -> Self {
        TintEffect {
            begin: begin.unwrap_or(Self::NEUTRAL_VALUE),
            end: end.unwrap_or(match begin {
                None => Self::DEFAULT_VALUE,
                Some(_) => Self::NEUTRAL_VALUE,
            }),
            color: color.unwrap_or_else(gpui::black),
        }
    }
}

impl Effect for TintEffect {
    /// `getTintMatrix` mixes `1 - strength * alpha` of the element with the rest of the colour, which over an opaque
    /// pixel is the colour drawn on top at alpha `strength * alpha`.
    fn look(&self, progress: f32, _: &EffectEntry, _: Size<Pixels>) -> Option<Look> {
        let strength = f32::lerp(self.begin, self.end, progress);
        Some(Look::Tint(self.color.opacity(strength)))
    }
}

/// Shakes the element `hz` times a second by up to `offset` (`ShakeEffect` without its rotation).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShakeEffect {
    /// Shakes per second.
    pub hz: f32,
    /// The furthest it moves.
    pub offset: Point<Pixels>,
}

impl ShakeEffect {
    /// Default shakes per second.
    pub const DEFAULT_HZ: f32 = 8.;
    /// Default distance for `shake_x`, `shake_y` and `shake`.
    pub const DEFAULT_MOVE: Pixels = px(5.);

    /// `hz ?? defaultHz`; `offset` default `DEFAULT_MOVE` sideways (Flutter's default is a rotation).
    pub fn new(hz: Option<f32>, offset: Option<Point<Pixels>>) -> Self {
        ShakeEffect {
            hz: hz.unwrap_or(Self::DEFAULT_HZ),
            offset: offset.unwrap_or(Point::new(Self::DEFAULT_MOVE, Pixels::ZERO)),
        }
    }
}

impl Effect for ShakeEffect {
    /// `sin(progress * count * 2 pi)` of the offset, with `count` the row's whole number of shakes.
    fn look(&self, progress: f32, entry: &EffectEntry, _: Size<Pixels>) -> Option<Look> {
        let count = (entry.duration.as_secs_f32() * self.hz).round();
        let value = (progress * count * PI * 2.).sin();
        Some(Look::Translate(self.offset * value))
    }
}

/// The builder of a [`CustomEffect`]: the element, the value, the window; returns the element wrapped.
pub type CustomEffectBuilder = Rc<dyn Fn(AnyElement, f32, &Window) -> AnyElement>;

/// The app's own effect from a closure: `builder` wraps the element for each value from `begin` to `end` (default 0
/// to 1), as flutter_animate's `CustomEffect` wraps a widget.
#[derive(Clone)]
pub struct CustomEffect {
    /// Value at the start.
    pub begin: f32,
    /// Value at the end.
    pub end: f32,
    /// Wraps the element for a value.
    pub builder: CustomEffectBuilder,
}

impl CustomEffect {
    /// `begin ?? 0`, `end ?? 1`.
    pub fn new(
        begin: Option<f32>,
        end: Option<f32>,
        builder: impl Fn(AnyElement, f32, &Window) -> AnyElement + 'static,
    ) -> Self {
        CustomEffect {
            begin: begin.unwrap_or(0.0),
            end: end.unwrap_or(1.0),
            builder: Rc::new(builder),
        }
    }

    /// Its value at `progress`.
    pub fn value(&self, progress: f32) -> f32 {
        f32::lerp(self.begin, self.end, progress)
    }
}

impl Effect for CustomEffect {
    fn build(
        &self,
        child: AnyElement,
        progress: f32,
        _: &EffectEntry,
        window: &Window,
    ) -> AnyElement {
        (self.builder)(child, self.value(progress), window)
    }
}
