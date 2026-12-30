//! Container-owned spacing (docs/widgets-layout.md): leaf widgets carry no outer margin, the container they sit in
//! owns every gap. [`VStack`] / [`HStack`] / [`Cluster`] gap by a [`Space`] step, [`Section`] spaces its title,
//! description and body by data, [`Split`] divides two panes, [`Spacer`] takes the free room and [`Divider`] draws a
//! one-device-pixel line. [`Form`] lays labelled rows out for its own width. [`AutoGrid`] fits as many equal columns
//! as its width holds.

mod divider;
mod form;
mod form_state;
mod grid;
mod section;
mod split;
mod stack;

pub use divider::Divider;
pub use form::{Form, FormControl, FormLink, FormRow, FormTokens, LabelAlign};
pub use form_state::{
    FieldStatus, FormEvent, FormPhase, FormState, FormStatus, FormValues, KeyboardActions,
    ShowErrors, Validator,
};
pub use grid::AutoGrid;
pub use section::Section;
pub use split::Split;
pub use stack::{Cluster, HStack, Spacer, Stack, VStack};

use gpui::{Pixels, px};
use parallax_platform::behaviour::VisualDensity;

use crate::space::{Space, SpaceTokens};

/// The containers' look values, in `theme.layout`. Precedence: an instance's own setter > these > the derived default
/// ([`LayoutTokens::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct LayoutTokens {
    /// The gaps inside a [`Section`].
    pub section: SectionGaps,
    /// A [`Divider`]'s insets.
    pub divider: DividerTokens,
    /// A [`Split`]'s handle.
    pub split: SplitTokens,
    /// A [`Form`]'s gaps, label column and label alignment.
    pub form: FormTokens,
    /// The [`crate::Scaffold`]'s margins, drawer and title bar.
    pub scaffold: crate::ScaffoldTokens,
    /// The gap between an [`AutoGrid`]'s columns and rows: [`Space::Section`], the next step over the
    /// [`Space::Group`] padding inside the cards a grid usually holds ([`Space::next`]).
    pub grid_gap: Space,
}

/// The gaps inside a [`Section`], as spacing steps: tighter inside the heading than between the heading and the
/// body, so the title reads with its description (the Law of Proximity). Sections themselves sit [`Space::Section`]
/// apart in their stack: a section owns no outer margin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SectionGaps {
    /// Title → description: [`Space::Tight`], the parts of one item.
    pub title_description: Space,
    /// Heading (title and description) → body: [`Space::Related`], the heading belongs to what it heads.
    pub heading_body: Space,
    /// Between the body's children: [`Space::Related`], the items of one group.
    pub body: Space,
}

/// A [`Divider`]'s insets by look: UIKit insets its separators from the start (where a row's text starts), Material
/// and Braid draw them edge to edge (the neutral default).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct DividerTokens {
    /// How far the line starts in from its leading edge (the left in left to right, the top on a vertical line).
    pub inset_start: Pixels,
    /// How far the line stops before its trailing edge.
    pub inset_end: Pixels,
}

/// A [`Split`]'s handle and keys.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct SplitTokens {
    /// How far the handle's hit band reaches past its line on each side.
    pub hit_padding: Pixels,
    /// The smallest a pane gets unless the instance sets its own.
    pub min_pane: Pixels,
    /// How far one arrow key moves the divider.
    pub key_step: Space,
}

/// Density → a split handle's hit padding past its line. A fine pointer keeps gpui-kit's `HANDLE_PADDING` (4 px in
/// resize_handle.rs, the `Inline` step); a finger gets the `Related` step (10 px at standard density), a band of
/// about half the touch target T that still leaves the panes' edges tappable. A new density gets an arm.
fn split_hit_padding(density: VisualDensity) -> Space {
    match density {
        VisualDensity::Standard => Space::Related,
        VisualDensity::Comfortable | VisualDensity::Compact => Space::Inline,
    }
}

impl LayoutTokens {
    /// The derived defaults for the spacing steps `space` (`theme.space`), whose density picks the split handle's
    /// hit band.
    pub fn derive(space: &SpaceTokens) -> Self {
        Self {
            section: SectionGaps {
                title_description: Space::Tight,
                heading_body: Space::Related,
                body: Space::Related,
            },
            divider: DividerTokens {
                inset_start: px(0.),
                inset_end: px(0.),
            },
            split: SplitTokens {
                hit_padding: space.get(split_hit_padding(space.density)),
                // gpui-kit's `PANEL_MIN_SIZE` (resizable/mod.rs): a pane never closes to a sliver by drag.
                min_pane: px(100.),
                // One Group step: the padding inside a pane, the smallest move that reads as a resize.
                key_step: Space::Group,
            },
            form: FormTokens::derive(),
            scaffold: crate::ScaffoldTokens::derive(&crate::slider::elastic::ElasticBase::DEFAULT),
            grid_gap: Space::Group.next(),
        }
    }
}
