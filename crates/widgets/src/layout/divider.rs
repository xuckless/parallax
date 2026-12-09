// Ported from seek-oss/braid-design-system packages/braid-design-system/src/lib/components/Divider/Divider.tsx @
// braid-design-system@34.11.1. Copyright (c) 2018 SEEK. MIT, see third_party/braid/LICENSE.
//
// Braid's rule: the divider is a zero-height block, its line laid over it (`position: absolute`), so the line adds
// nothing to the stack's spacing: the gaps on either side of it are the stack's own. Dropped: `weight` (one colour
// here, the theme's border role, overridable per instance) and the background-lightness colour switch.

use gpui::{
    App, Axis, Bounds, Hsla, IntoElement, Pixels, RenderOnce, Styled as _, Window, canvas, fill,
    point, px, size,
};

use crate::ActiveTheme as _;
use crate::layout_direction::LayoutDirection;

/// A one-device-pixel line across its container, taking no room in its stack (Braid's `Divider`): in a
/// [`VStack`](super::VStack) the stack's gap sits on both sides of it. Insets come from `theme.layout.divider` (by
/// look) unless set here; the colour is the theme's `border` role.
#[derive(IntoElement)]
pub struct Divider {
    /// The line's direction.
    axis: Axis,
    inset: Option<(Pixels, Pixels)>,
    color: Option<Hsla>,
}

impl Divider {
    /// A horizontal line, for a vertical stack.
    pub fn horizontal() -> Self {
        Self {
            axis: Axis::Horizontal,
            inset: None,
            color: None,
        }
    }

    /// A vertical line, for a horizontal stack.
    pub fn vertical() -> Self {
        Self {
            axis: Axis::Vertical,
            inset: None,
            color: None,
        }
    }

    /// Insets the line from its leading edge (`start`: the left in left to right, the right in right to left, the top
    /// on a vertical line) and its trailing edge (`end`), over the theme's.
    pub fn inset(mut self, start: Pixels, end: Pixels) -> Self {
        self.inset = Some((start, end));
        self
    }

    /// The line's colour, over the theme's `border`.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl RenderOnce for Divider {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (start, end) = self.inset.unwrap_or((
            theme.layout.divider.inset_start,
            theme.layout.divider.inset_end,
        ));
        let color = self.color.unwrap_or(theme.colors.border);
        // A horizontal line's start is the reading direction's; a vertical line's is its top.
        let mirrored = self.axis == Axis::Horizontal && LayoutDirection::global(cx).is_rtl();
        let (start, end) = if mirrored { (end, start) } else { (start, end) };
        let axis = self.axis;
        let line = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                let s = window.scale_factor();
                // Every edge on a whole device pixel: the line is one device pixel thick, from where the box sits.
                let snap = |v: Pixels| px((v.as_f32() * s).round() / s);
                let one = px(1. / s);
                let line = match axis {
                    Axis::Horizontal => {
                        let (left, right) =
                            (snap(bounds.left() + start), snap(bounds.right() - end));
                        Bounds::new(point(left, snap(bounds.top())), size(right - left, one))
                    }
                    Axis::Vertical => {
                        let (top, bottom) =
                            (snap(bounds.top() + start), snap(bounds.bottom() - end));
                        Bounds::new(point(snap(bounds.left()), top), size(one, bottom - top))
                    }
                };
                window.paint_quad(fill(line, color));
            },
        )
        .flex_none()
        .self_stretch();
        match axis {
            Axis::Horizontal => line.h(px(0.)),
            Axis::Vertical => line.w(px(0.)),
        }
    }
}
