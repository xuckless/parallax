//! Border wrappers GPUI's single border colour cannot draw: [`Stroke`] (G24, a gradient border, as on an elevation
//! edge) and [`SideBorders`] (G26, a width and colour per side, with a hover colour). Both wrap content; neither
//! changes the content's layout beyond the border width. See docs/widgets-parts.md.

use gpui::{
    AnyElement, App, Background, Hsla, InteractiveElement as _, IntoElement, ParentElement, Pixels,
    RenderOnce, SharedString, Styled as _, Window, div, px,
};

/// G24: `children` inside a `width` border painted with any GPUI [`Background`], a gradient included. The border is
/// an outer box of that background, the content an inner box inset by `width`, so the gradient shows only as the
/// edge. The content needs its own fill; the inner box is transparent.
#[derive(IntoElement)]
pub struct Stroke {
    width: Pixels,
    radius: Pixels,
    background: Background,
    children: Vec<AnyElement>,
}

impl Stroke {
    /// A stroke of `width` with outer corner `radius`, painted with `background`.
    pub fn new(width: Pixels, radius: Pixels, background: impl Into<Background>) -> Self {
        Self {
            width,
            radius,
            background: background.into(),
            children: Vec::new(),
        }
    }
}

impl ParentElement for Stroke {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Stroke {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .p(self.width)
            .rounded(self.radius)
            .bg(self.background)
            .child(
                div()
                    .rounded((self.radius - self.width).max(px(0.)))
                    .overflow_hidden()
                    .children(self.children),
            )
    }
}

/// One side of [`SideBorders`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct BorderSide {
    /// Line thickness.
    pub width: Pixels,
    /// Line colour.
    pub color: Hsla,
    /// The colour while the pointer is over the whole wrapper; `None`: `color`.
    pub hover: Option<Hsla>,
}

impl BorderSide {
    /// A side of `width` in `color`.
    pub fn new(width: Pixels, color: Hsla) -> Self {
        Self {
            width,
            color,
            hover: None,
        }
    }

    /// The colour on hover.
    pub fn hover(mut self, color: Hsla) -> Self {
        self.hover = Some(color);
        self
    }
}

/// The four sides, in the order of the table in [`SideBorders`]'s render: top, right, bottom, left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Sides {
    /// The top side.
    pub top: Option<BorderSide>,
    /// The right side.
    pub right: Option<BorderSide>,
    /// The bottom side.
    pub bottom: Option<BorderSide>,
    /// The left side.
    pub left: Option<BorderSide>,
}

/// G26: `children` with a border per side, each its own width and colour (GPUI's style has per-side widths but one
/// colour), the colour changing on hover. The sides are lines laid over the content's edge, so they do not move it.
#[derive(IntoElement)]
pub struct SideBorders {
    id: SharedString,
    sides: Sides,
    children: Vec<AnyElement>,
}

impl SideBorders {
    /// A wrapper with no sides yet; `id` names its hover group, so it is unique per wrapper on screen.
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            sides: Sides::default(),
            children: Vec::new(),
        }
    }

    /// All four sides at once.
    pub fn sides(mut self, sides: Sides) -> Self {
        self.sides = sides;
        self
    }

    /// The top side.
    pub fn top(mut self, side: BorderSide) -> Self {
        self.sides.top = Some(side);
        self
    }

    /// The right side.
    pub fn right(mut self, side: BorderSide) -> Self {
        self.sides.right = Some(side);
        self
    }

    /// The bottom side.
    pub fn bottom(mut self, side: BorderSide) -> Self {
        self.sides.bottom = Some(side);
        self
    }

    /// The left side.
    pub fn left(mut self, side: BorderSide) -> Self {
        self.sides.left = Some(side);
        self
    }
}

impl ParentElement for SideBorders {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// Which edge a line sits on: the table `render` walks (top, right, bottom, left).
#[derive(Clone, Copy)]
enum Edge {
    Top,
    Right,
    Bottom,
    Left,
}

const EDGES: [Edge; 4] = [Edge::Top, Edge::Right, Edge::Bottom, Edge::Left];

impl Sides {
    fn get(&self, edge: Edge) -> Option<BorderSide> {
        match edge {
            Edge::Top => self.top,
            Edge::Right => self.right,
            Edge::Bottom => self.bottom,
            Edge::Left => self.left,
        }
    }
}

impl RenderOnce for SideBorders {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let group = self.id.clone();
        let lines = EDGES.into_iter().filter_map(|edge| {
            let side = self.sides.get(edge)?;
            let line = div().absolute().bg(side.color);
            let line = match edge {
                Edge::Top => line.top_0().left_0().right_0().h(side.width),
                Edge::Right => line.top_0().bottom_0().right_0().w(side.width),
                Edge::Bottom => line.bottom_0().left_0().right_0().h(side.width),
                Edge::Left => line.top_0().bottom_0().left_0().w(side.width),
            };
            let hover = side.hover;
            let group = group.clone();
            Some(match hover {
                Some(color) => line.group_hover(group, move |style| style.bg(color)),
                None => line,
            })
        });
        div()
            .id(self.id.clone())
            .group(self.id)
            .relative()
            .children(self.children)
            .children(lines)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{black, px, red, white};

    use super::*;

    #[test]
    fn the_default_sides_draw_nothing() {
        assert!(EDGES.into_iter().all(|e| Sides::default().get(e).is_none()));
    }

    #[test]
    fn a_side_takes_its_own_width_and_colour() {
        let rows = [("top", black()), ("bottom", red())];
        for (name, color) in rows {
            let side = BorderSide::new(px(2.), color).hover(white());
            assert_eq!(side.color, color, "{name}");
            assert_eq!(side.hover, Some(white()), "{name}");
        }
    }
}
