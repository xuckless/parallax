// Ported from seek-oss/braid-design-system packages/braid-design-system/src/lib/components/Stack/Stack.tsx and
// Inline/Inline.tsx @ braid-design-system@34.11.1. Copyright (c) 2018 SEEK. MIT, see third_party/braid/LICENSE.
// Ported from flutter/flutter packages/flutter/lib/src/rendering/wrap.dart @ 3.50.1. Copyright 2014 The Flutter
// Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Braid's rule: a stack spaces its children by one `gap` (CSS gap: between children only, never before the first or
// after the last), its children own no margin, and an `Inline` wraps (`flexWrap: wrap`) with the same gap both ways.
// Flutter's `RenderWrap` defaults: `alignment`, `runAlignment` and `crossAxisAlignment` all `start`; its
// `WrapAlignment` / `WrapCrossAlignment` values are CSS's justify-content / align-content / align-items values (its
// `_distributeSpace`, spaceBetween falling back to start for one item, is CSS's), so they are GPUI's `Styled` calls.
// Dropped: Braid's responsive values, `component`, `collapseBelow`, `reverse`; Flutter's `verticalDirection` and
// `clipBehavior`.

use gpui::{
    AnyElement, App, Axis, Div, FlexDirection, IntoElement, ParentElement, RenderOnce,
    StyleRefinement, Styled, Window, div,
};

use crate::layout_direction::LayoutDirection;
use crate::space::Space;

/// A flex line of children spaced by one [`Space`] step, made by [`VStack::new`], [`HStack::new`] or
/// [`Cluster::new`]. The gap sits between children only, so the stack never pads its own edges: its container does.
/// `Styled` passes through (an app's `.gap(…)`, `.items_start()`, `.p(…)` win), as does `.animated_layout(…)` from
/// parallax-motion, since a stack is a `ParentElement`.
///
/// GPUI's flexbox trap: a flex item's automatic minimum main size is its content (see [`Stack::fill`]), so a scroll
/// view in a stack scrolls only when the stack is bounded and the scroll view may shrink. `fill` gives a child both.
#[derive(IntoElement)]
pub struct Stack {
    axis: Axis,
    space: Space,
    /// The gap between runs when the stack wraps; `None`: one line.
    run: Option<Space>,
    base: Div,
}

/// A vertical [`Stack`]: children top to bottom, stretched across (Braid's `Stack` default, so a control fills its
/// column), `space` apart.
pub struct VStack;

#[allow(
    clippy::new_ret_no_self,
    reason = "one `Stack` engine; the type names the kind of stack it starts"
)]
impl VStack {
    /// Children top to bottom, `space` apart, each as wide as the stack.
    pub fn new(space: Space) -> Stack {
        Stack {
            axis: Axis::Vertical,
            space,
            run: None,
            base: div().flex().flex_col(),
        }
    }
}

/// A horizontal [`Stack`]: children in the reading direction (mirrored right to left), centred across like SwiftUI's
/// `HStack`, `space` apart.
pub struct HStack;

#[allow(
    clippy::new_ret_no_self,
    reason = "one `Stack` engine; the type names the kind of stack it starts"
)]
impl HStack {
    /// Children in the reading direction, `space` apart, centred on the cross axis.
    pub fn new(space: Space) -> Stack {
        Stack {
            axis: Axis::Horizontal,
            space,
            run: None,
            base: div().flex().flex_row().items_center(),
        }
    }
}

/// A wrapping row: Braid's `Inline`, Flutter's `Wrap`. Children flow in the reading direction and wrap into runs;
/// every alignment starts (Flutter's defaults: `alignment`, `runAlignment`, `crossAxisAlignment` all `start`).
/// Other alignments are GPUI's calls: `justify_center()` etc. for `alignment`, `content_*()` for `runAlignment`,
/// `items_*()` for `crossAxisAlignment`.
pub struct Cluster;

#[allow(
    clippy::new_ret_no_self,
    reason = "one `Stack` engine; the type names the kind of stack it starts"
)]
impl Cluster {
    /// Chips and buttons `space` apart both along a run (`spacing`) and between runs (`runSpacing`, as Braid's
    /// `Inline`); [`Stack::wrap`] sets another run gap.
    pub fn new(space: Space) -> Stack {
        Stack {
            axis: Axis::Horizontal,
            space,
            run: Some(space),
            base: div()
                .flex()
                .flex_row()
                .flex_wrap()
                .justify_start()
                .content_start()
                .items_start(),
        }
    }
}

impl Stack {
    /// Wraps the children into runs `run` apart (Flutter's `runSpacing`).
    pub fn wrap(mut self, run: Space) -> Self {
        self.run = Some(run);
        self.base = self.base.flex_wrap();
        self
    }

    /// Adds `child` as the one that takes the stack's free room and may shrink below its content: `flex_1` and a zero
    /// minimum on the main axis. Give it to a scroll view, a virtual list or a nested stack that should scroll.
    ///
    /// Why the zero minimum: Taffy 0.15 (`compute/flexbox.rs`, step 4.5, CSS Flexbox §4.5 `min-size: auto`) sets a
    /// flex item's minimum main size, when its `min_size` is unset and its overflow is visible, to its min-content
    /// size. A wrapper around a list then never gets shorter than the whole list, so the stack grows to the content
    /// and nothing scrolls. Only a scroll container (overflow hidden or scroll) gets a zero automatic minimum.
    pub fn fill(self, child: impl IntoElement + Styled) -> Self {
        let child = child.flex_1();
        let child = match self.axis {
            Axis::Vertical => child.min_h_0(),
            Axis::Horizontal => child.min_w_0(),
        };
        self.child(child)
    }
}

impl ParentElement for Stack {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.base.extend(elements);
    }
}

impl Styled for Stack {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for Stack {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let gap = self.space.px(window, cx);
        let run = self.run.map(|run| run.px(window, cx));
        let rtl = LayoutDirection::global(cx).is_rtl();
        let style = self.base.style();
        // The main-axis gap is `space`, the cross-axis one the run gap; an app's own `.gap(…)` wins.
        let (main, cross) = match self.axis {
            Axis::Vertical => (&mut style.gap.height, &mut style.gap.width),
            Axis::Horizontal => (&mut style.gap.width, &mut style.gap.height),
        };
        main.get_or_insert(gap.into());
        if let Some(run) = run {
            cross.get_or_insert(run.into());
        }
        // A row follows the reading direction: right to left, its first child sits at the right (GPUI does not
        // mirror a flex row itself).
        if self.axis == Axis::Horizontal && rtl && style.flex_direction == Some(FlexDirection::Row)
        {
            style.flex_direction = Some(FlexDirection::RowReverse);
        }
        // The layout inspector shows every stack's padding, gaps and overflowing children (docs/inspector.md).
        #[cfg(any(debug_assertions, feature = "inspector"))]
        let base = crate::inspector::probe_stack(self.base, window, cx);
        #[cfg(not(any(debug_assertions, feature = "inspector")))]
        let base = self.base;
        base
    }
}

/// Takes the free room along its stack (`flex_1`), pushing its siblings apart: a toolbar's trailing buttons.
#[derive(IntoElement, Default)]
pub struct Spacer;

impl Spacer {
    /// A spacer.
    pub fn new() -> Self {
        Self
    }
}

impl RenderOnce for Spacer {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex_1().min_w_0().min_h_0()
    }
}
