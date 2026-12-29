// Ported from flutter/flutter packages/flutter/lib/src/cupertino/context_menu.dart @ 3.50.1. Copyright 2014 The
// Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Kept: the constants (`_kOpenScale`, `_kMinScaleFactor`, `_previewBorderRadiusRatio`, `_endBoxShadow`, the route's
// `blur(sigmaX: 5)` filter and `_kModalBarrierColor`, `_kPadding`, `_kModalPopupTransitionDuration`), the scale that
// keeps the lifted child on screen (`_getScaleFactor`), the menu's side of the child (`_contextMenuLocation`: centred
// when the screen's centre line cuts the child within a quarter of its width of its centre) and the clamp that moves
// the child up when child and menu do not fit (`_ContextMenuAlignedChildrenDelegate`, portrait).
// Changed: the child stays where it is when the menu fits below or above it (iOS; Flutter always moves the child up
// so its bottom sits at its old centre); the menu flips above when there is no room below (the widgets' Positioner);
// the lift is one spring for the open (its damping from `Curves.easeOutBack`'s 8.7 % overshoot) and a critically
// damped one 20 % faster for the close (the owner's exits, no undershoot), where Flutter runs `easeOutBack` /
// `easeInBack` over 335 ms; the lift starts when the long press is recognised (Flutter grows the child during the
// press: GPUI reports the long press once, when it is won).
// Dropped: the 800 ms press animation (`_previewLongPressTimeout`, `_DecoyChild`), dragging the preview to dismiss
// (`_ContextMenuRouteStatic`'s pan), landscape (menu beside the child), `CupertinoContextMenuAction`'s look (the menu
// is the widgets' `ContextMenu`), the scrollbar.

//! The lifted preview of a context menu (iOS's long press "Haptic Touch"): sizes and feel as data, and the pure
//! layout rules. Drawn by [`super::ContextMenu`]; see docs/widgets-menu-preview.md.

use std::time::Duration;

use gpui::{
    AnyElement, App, BackdropMaterial, Bounds, BoxShadow, Edges, Hsla, InteractiveElement as _,
    IntoElement as _, ParentElement as _, Pixels, Point, Size, Styled as _, Window, anchored, div,
    point, prelude::FluentBuilder as _, px, rgba, transparent_black,
};
use parallax_motion::{Spring, chain::Look};

use super::MenuPart;
use super::elastic::MenuMetrics;
use crate::{Align, RadiusTokens, positioner::window_margin, state_style::StyleSheet};

/// When a [`ContextMenu`](super::ContextMenu) lifts its element into a preview instead of opening a plain menu at the
/// pointer. The keyboard (Shift+F10, the Menu key) always opens the plain menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum PreviewOn {
    /// A touch long press lifts; a right click opens the plain menu at the pointer (iOS: Haptic Touch on touch, a
    /// plain menu for a pointer).
    #[default]
    Touch,
    /// A right click lifts too.
    TouchAndMouse,
    /// Never: always the plain menu at the pointer or finger.
    Never,
}

/// What opened a context menu, for [`PreviewOn::lifts`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Opener {
    LongPress,
    RightClick,
}

impl PreviewOn {
    /// Whether `opener` lifts the element. One row per (setting, opener).
    pub(crate) const fn lifts(self, opener: Opener) -> bool {
        match (self, opener) {
            (PreviewOn::Touch | PreviewOn::TouchAndMouse, Opener::LongPress) => true,
            (PreviewOn::TouchAndMouse, Opener::RightClick) => true,
            (PreviewOn::Touch, Opener::RightClick) | (PreviewOn::Never, _) => false,
        }
    }
}

/// The preview's sizes and feel (`theme.parts.menu_preview`; a menu's own with
/// [`ContextMenu::preview_tokens`](super::ContextMenu::preview_tokens)). Precedence: the menu's, then the theme's, then
/// [`MenuPreviewTokens::derive`]. Lengths are logical px.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct MenuPreviewTokens {
    /// How much the element grows when lifted: 1.15 (Flutter's `_kOpenScale`, eyeballed from iOS 13.1.2).
    pub lift: f32,
    /// The least it grows when a full lift would leave the screen: 1.02 (Flutter's `_kMinScaleFactor`, iOS 16.1).
    pub min_lift: f32,
    /// The preview's corner radius once lifted: 12 (Flutter's `_previewBorderRadiusRatio`, iOS 16.0).
    pub radius: f32,
    /// The lifted preview's shadow: black at this alpha, 0.25 (Flutter's `_endBoxShadow`, `0x40000000`).
    pub shadow_alpha: f32,
    /// Its blur, the Gaussian's sigma: 6.27, Flutter's blur radius 10 (`_endBoxShadow`) by its own
    /// `convertRadiusToSigma` (radius × 0.57735 + 0.5).
    pub shadow_blur: f32,
    /// Its spread: 0.5 (`_endBoxShadow`).
    pub shadow_spread: f32,
    /// How much what is behind blurs (the backdrop's frost, a CSS blur radius): 5 (Flutter's route filter,
    /// `blur(sigmaX: 5.0, sigmaY: 5.0)`). Where the window draws no backdrops only the dim shows.
    pub blur: f32,
    /// The dim over what is behind: `0x6604040F` (Flutter's `_kModalBarrierColor`, a 40 % blue-black).
    pub dim: Hsla,
    /// Room kept from the window's edges and insets: 20 (Flutter's `_kPadding`).
    pub edge: f32,
    /// The gap between the preview and the menu: 20 (Flutter's `_kPadding`, which it also keeps there).
    pub gap: f32,
    /// The lift opening: a spring of Flutter's 335 ms (`_kModalPopupTransitionDuration`, iOS 13.1.2) whose damping
    /// ratio 0.61 gives `Curves.easeOutBack`'s 8.7 % overshoot (ζ = −ln 0.087 / √(π² + ln² 0.087)).
    pub open: Spring,
    /// The lift closing: 20 % faster than the open (the owner's exits), critically damped (no bounce on the way out).
    pub close: Spring,
}

/// Flutter's `_kModalPopupTransitionDuration`.
const TRANSITION: Duration = Duration::from_millis(335);
/// `Curves.easeOutBack`'s overshoot, 8.7 %, as a damping ratio.
const OPEN_DAMPING: f32 = 0.61;
/// Exits run this share of the entrance's time (the owner's Encouraged #1).
const EXIT: f32 = 0.8;

impl MenuPreviewTokens {
    /// Every value from Flutter's measured constants (each field's doc names its source).
    pub fn derive() -> Self {
        Self {
            lift: 1.15,
            min_lift: 1.02,
            radius: 12.,
            shadow_alpha: 0.25,
            shadow_blur: 10. * 0.577_35 + 0.5,
            shadow_spread: 0.5,
            blur: 5.,
            dim: rgba(0x0404_0F66).into(),
            edge: 20.,
            gap: 20.,
            open: Spring::with_duration(TRANSITION, OPEN_DAMPING),
            close: Spring::with_duration(TRANSITION.mul_f32(EXIT), 1.),
        }
    }
}

impl Default for MenuPreviewTokens {
    fn default() -> Self {
        Self::derive()
    }
}

/// Flutter's `_getScaleFactor`: the largest lift up to `lift` that keeps `target`, grown about its centre, inside
/// `screen` (the safe area), but never below `min_lift`.
pub(crate) fn lift_scale(
    target: Bounds<Pixels>,
    screen: Bounds<Pixels>,
    t: &MenuPreviewTokens,
) -> f32 {
    let (centre, size) = (target.center(), target.size);
    let reach = |room: Pixels, length: Pixels| 2. * f32::from(room) / f32::from(length).max(1.);
    let width = reach(centre.x - screen.left(), size.width)
        .min(reach(screen.right() - centre.x, size.width));
    let height = reach(centre.y - screen.top(), size.height)
        .min(reach(screen.bottom() - centre.y, size.height));
    width.min(height).clamp(t.min_lift, t.lift.max(t.min_lift))
}

/// Flutter's `_contextMenuLocation`: the menu's horizontal alignment under the preview, physical (left is `Start`).
/// Centred when the screen's centre line cuts the element within a quarter of its width of its centre; else on the
/// side of the screen the element is on.
pub(crate) fn menu_align(target: Bounds<Pixels>, screen_width: Pixels) -> Align {
    let centre = screen_width / 2.;
    let cut = target.left() < centre && target.right() > centre;
    let off_centre = (centre - target.center().x).abs();
    match (
        cut && off_centre <= target.size.width / 4.,
        target.center().x > centre,
    ) {
        (true, _) => Align::Center,
        (false, true) => Align::End,
        (false, false) => Align::Start,
    }
}

/// `bounds` grown by `scale` about its centre.
pub(crate) fn scaled(bounds: Bounds<Pixels>, scale: f32) -> Bounds<Pixels> {
    let size = Size::new(bounds.size.width * scale, bounds.size.height * scale);
    let centre = bounds.center();
    Bounds::new(
        point(centre.x - size.width / 2., centre.y - size.height / 2.),
        size,
    )
}

/// Where the preview (`size`, before its lift) goes: centred on `target`, kept inside `screen` once lifted. When the
/// menu (`menu`, once measured) fits neither below nor above the lifted preview, the preview moves up so both fit,
/// as Flutter's clamp does (never above the screen's top).
pub(crate) fn preview_origin(
    target: Bounds<Pixels>,
    size: Size<Pixels>,
    scale: f32,
    menu: Option<Size<Pixels>>,
    screen: Bounds<Pixels>,
    gap: Pixels,
) -> Point<Pixels> {
    let centred = Bounds::new(
        point(
            target.center().x - size.width / 2.,
            target.center().y - size.height / 2.,
        ),
        size,
    );
    let lifted = scaled(centred, scale);
    // Inside the screen along one axis: the lifted start moved by the least that fits it (the start wins when
    // too big).
    let fit = |start: Pixels, length: Pixels, low: Pixels, high: Pixels| {
        start.min(high - length).max(low) - start
    };
    let dx = fit(
        lifted.left(),
        lifted.size.width,
        screen.left(),
        screen.right(),
    );
    let dy = fit(
        lifted.top(),
        lifted.size.height,
        screen.top(),
        screen.bottom(),
    );
    let lifted_top = lifted.top() + dy;
    let below = screen.bottom() - (lifted_top + lifted.size.height + gap);
    let above = lifted_top - gap - screen.top();
    let up = match menu {
        Some(menu) if menu.height > below && menu.height > above => {
            // Flutter's `maxClampedTop`: the top that leaves room for the menu under the preview.
            let top = screen.bottom() - (lifted.size.height + gap + menu.height);
            (lifted_top - top.max(screen.top())).max(px(0.))
        }
        Some(_) | None => px(0.),
    };
    point(centred.left() + dx, centred.top() + dy - up)
}

/// The full-window layer under a context menu's menu while its element is lifted: what is behind blurred and dimmed
/// (a press on it calls `dismiss` while `open`), and `content` in a box the size of `target`, grown by
/// the lift that keeps it inside the safe area ([`lift_scale`]) times `lift`, about its centre, with Flutter's corner
/// radius and shadow fading in. `lift` is the spring's value (past 1 while it overshoots); the blur, dim, radius and
/// shadow follow it clamped to 0..1. Returns the layer, where the preview ends lifted (for the menu to hang from) and
/// the menu's physical alignment under it ([`menu_align`]).
#[allow(clippy::too_many_arguments)]
pub(crate) fn preview_layer(
    t: &MenuPreviewTokens,
    target: Bounds<Pixels>,
    menu: Option<Size<Pixels>>,
    lift: f32,
    open: bool,
    content: AnyElement,
    dismiss: impl Fn(&mut Window, &mut App) + 'static,
    window: &Window,
) -> (AnyElement, Bounds<Pixels>, Align) {
    let shown = lift.clamp(0., 1.);
    let viewport = window.viewport_size();
    let safe_area = inset_bounds(viewport, window_margin(window, px(0.), None));
    let scale = lift_scale(target, safe_area, t);
    let screen = inset_bounds(viewport, window_margin(window, px(t.edge), None));
    let lifted = preview_origin(target, target.size, scale, menu, screen, px(t.gap));
    // The element travels to its lifted place with the lift, so it neither jumps there on the first frame nor back
    // when the close ends.
    let origin = target.origin + (lifted - target.origin) * shown;
    let placed = Bounds::new(origin, target.size);
    let backdrop = BackdropMaterial::frosted(t.blur * shown).fallback(transparent_black());
    let dim = Hsla {
        a: t.dim.a * shown,
        ..t.dim
    };
    let shadow = BoxShadow {
        color: Hsla {
            a: t.shadow_alpha * shown,
            ..gpui::black()
        },
        offset: point(px(0.), px(0.)),
        blur_radius: px(t.shadow_blur),
        spread_radius: px(t.shadow_spread),
        inset: false,
    };
    let preview = div()
        .absolute()
        .left(placed.left())
        .top(placed.top())
        .w(placed.size.width)
        .h(placed.size.height)
        .rounded(px(t.radius * shown))
        .shadow(vec![shadow])
        .overflow_hidden()
        .child(content)
        // A preview is a picture of the element: nothing in it answers the pointer.
        .child(div().absolute().inset_0().occlude());
    let preview = Look::Scale {
        scale: 1. + (scale - 1.) * lift,
        alignment: point(0.5, 0.5),
    }
    .wrap(preview.into_any_element());
    let layer = div()
        .w(viewport.width)
        .h(viewport.height)
        .child(
            div()
                .absolute()
                .inset_0()
                .when(shown > 0., |this| this.backdrop(backdrop)),
        )
        .child(div().absolute().inset_0().bg(dim))
        .child(preview)
        .when(open, |this| {
            this.occlude().on_any_mouse_down(move |_, window, cx| {
                cx.stop_propagation();
                dismiss(window, cx);
            })
        });
    (
        anchored()
            .position(point(px(0.), px(0.)))
            .child(layer)
            .into_any_element(),
        scaled(Bounds::new(lifted, target.size), scale),
        menu_align(target, viewport.width),
    )
}

/// The viewport less `margin` on each side.
fn inset_bounds(viewport: Size<Pixels>, margin: Edges<Pixels>) -> Bounds<Pixels> {
    Bounds::new(
        point(margin.left, margin.top),
        Size::new(
            (viewport.width - margin.left - margin.right).max(px(0.)),
            (viewport.height - margin.top - margin.bottom).max(px(0.)),
        ),
    )
}

/// The generic menu's look (`theme.parts.menu`, the elastic menu's metrics) for the menu under a preview: its
/// surface width, padding and concentric radius, its rows' height and radius. Under the app's own part styles.
pub(crate) fn elastic_parts(m: &MenuMetrics, corners: &RadiusTokens) -> StyleSheet<MenuPart> {
    StyleSheet::default()
        .part(MenuPart::Surface, |s| {
            s.min_w(px(m.panel_w))
                .p(px(m.pad))
                .rounded(corners.softened(px(m.panel_r())))
        })
        .part(MenuPart::Item, |s| {
            s.min_h(px(m.row_h)).rounded(corners.softened(px(m.row_r)))
        })
}
