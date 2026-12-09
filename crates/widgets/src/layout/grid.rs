// The column count is CSS Grid's auto-repeat rule, W3C CSS Grid Layout Module Level 1 §7.2.3.2 ("Repeat-to-fill:
// auto-fill and auto-fit repetitions"): the number of repetitions is the largest positive integer that does not
// overflow the container, each track taken at its minimum when its maximum (here `1fr`) is not definite, gaps
// counted, and 1 when any count overflows; `auto-fit` then collapses the repeated tracks no item fills. For
// `repeat(auto-fit, minmax(min, 1fr))` in a container W wide with gap g that is `n·min + (n − 1)·g ≤ W`, so
// `n = floor((W + g) / (min + g))`, at least 1 and at most the item count. No code is ported.

use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, Pixels, RenderOnce, Styled as _,
    Window, div,
};

use crate::ActiveTheme as _;
use crate::SizeClassLayout;
use crate::space::Space;

/// A grid of equal columns as many as fit its own width, each at least `min` wide: CSS
/// `grid-template-columns: repeat(auto-fit, minmax(min, 1fr))` in one call.
///
/// ```ignore
/// AutoGrid::min_col("cards", px(240.)).children(cards)
/// ```
///
/// The width is the grid's own, measured as [`SizeClassLayout`] measures it (the window's on the first frame), so
/// it reflows inside a pane as well as with the window. Columns stretch to share the width; with fewer children than
/// columns fit, the children share it (auto-fit collapses the empty tracks). Rows are as tall as their tallest
/// child. Fills its parent's width: do not set its width.
#[derive(IntoElement)]
pub struct AutoGrid {
    id: ElementId,
    min_col: Pixels,
    gap: Option<Space>,
    children: Vec<AnyElement>,
}

impl AutoGrid {
    /// A grid whose columns are each at least `min` wide. `id` keeps the measured width across frames: unique among
    /// its siblings.
    pub fn min_col(id: impl Into<ElementId>, min: Pixels) -> Self {
        Self {
            id: id.into(),
            min_col: min,
            gap: None,
            children: Vec::new(),
        }
    }

    /// The gap between columns and between rows, in place of the theme's (`theme.layout.grid_gap`).
    pub fn gap(mut self, gap: Space) -> Self {
        self.gap = Some(gap);
        self
    }
}

impl ParentElement for AutoGrid {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for AutoGrid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let gap = self
            .gap
            .unwrap_or(cx.theme().layout.grid_gap)
            .px(window, cx);
        let (min, children) = (self.min_col, self.children);
        SizeClassLayout::new(self.id, move |available, _, _| {
            // §7.2.3.2: as many `min` tracks and their gaps as fit, at least one, auto-fit's empty ones collapsed.
            let fit = ((available.width + gap).as_f32() / (min + gap).as_f32()).floor() as usize;
            let columns = fit.min(children.len()).max(1);
            div()
                .grid()
                .grid_cols(u16::try_from(columns).unwrap_or(u16::MAX))
                .gap(gap)
                .w_full()
                .min_w_0()
                .children(children)
                .into_any_element()
        })
    }
}
