// The density is Flutter's `VisualDensity` (ported in parallax_platform::behaviour from flutter/flutter
// packages/flutter/lib/src/material/theme_data.dart @ 3.50.1): `baseSizeAdjustment`'s 4 px per step and
// `defaultDensityForPlatform`. The scale itself is Parallax's: ElasticBase's touch target over powers of φ (a golden
// modular scale), on its u grid. No code is ported here.

//! Spacing tokens: six named steps every container takes its padding and gaps from, derived from the widgets' base
//! numbers and the device's density (docs/widgets-space.md).

use gpui::{App, Pixels, Window, px};
use parallax_platform::behaviour::VisualDensity;

use crate::ActiveTheme as _;
use crate::slider::elastic::ElasticBase;

/// One spacing step, smallest first. Each is the next one over φ, so padding inside a container (a step) is always
/// smaller than the gap between containers ([`Space::next`]): the Law of Proximity holds by construction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    /// T/φ⁵ (4 px at standard density): between an icon and its label inside one control.
    Inline,
    /// T/φ⁴ (6 px): between the parts of one item, a title and its subtitle, a label and its field.
    Tight,
    /// T/φ³ (10 px): between items of one group, the rows of a form, the buttons of a bar.
    Related,
    /// T/φ² (16 px): padding inside a container (a card, a section body) and between groups.
    Group,
    /// T/φ (28 px): between sections and between containers padded by `Group`.
    Section,
    /// T (44 px): between a page's top-level regions; the largest step.
    Page,
}

impl Space {
    /// Every step, smallest first: step `i` is `T / φ^(5 - i)`.
    pub const ALL: [Space; 6] = [
        Space::Inline,
        Space::Tight,
        Space::Related,
        Space::Group,
        Space::Section,
        Space::Page,
    ];

    /// The step's logical px in the window's theme ([`SpaceTokens`]), on whole device pixels at the window's scale.
    pub fn px(self, window: &Window, cx: &App) -> Pixels {
        let scale = window.scale_factor();
        px((cx.theme().space.get(self).as_f32() * scale).round() / scale)
    }

    /// The gap between siblings padded by `self`: the next step up, so their padding stays smaller than the gap
    /// around them. [`Space::Page`] is the largest and stays.
    pub fn next(self) -> Space {
        // Step → the step above it.
        match self {
            Space::Inline => Space::Tight,
            Space::Tight => Space::Related,
            Space::Related => Space::Group,
            Space::Group => Space::Section,
            Space::Section | Space::Page => Space::Page,
        }
    }
}

/// The six steps in logical px, read by [`Space::px`]. Derived by [`SpaceTokens::derive`]; set a field to change one
/// (an instance's own padding or gap still wins over it).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpaceTokens {
    /// The density the steps were derived for.
    pub density: VisualDensity,
    /// [`Space::Inline`].
    pub inline: Pixels,
    /// [`Space::Tight`].
    pub tight: Pixels,
    /// [`Space::Related`].
    pub related: Pixels,
    /// [`Space::Group`].
    pub group: Pixels,
    /// [`Space::Section`].
    pub section: Pixels,
    /// [`Space::Page`].
    pub page: Pixels,
}

impl SpaceTokens {
    /// The steps for `density`: the anchor is the touch target `base.target` moved by the density's
    /// `baseSizeAdjustment` (44 px standard, 40 comfortable, 36 compact), each step the anchor over a power of
    /// `base.phi`, rounded to the `base.u` grid and at least one `u` above the step below it, so no two steps meet.
    /// Standard: 4, 6, 10, 16, 28, 44. Compact: 4, 6, 8, 14, 22, 36.
    pub fn derive(base: &ElasticBase, density: VisualDensity) -> Self {
        let anchor = base.target + density.base_size_adjustment().as_f32();
        let mut below = 0.;
        let [inline, tight, related, group, section, page] = [5, 4, 3, 2, 1, 0].map(|power| {
            let on_grid = (anchor / base.phi.powi(power) / base.u).round() * base.u;
            below = on_grid.max(below + base.u);
            px(below)
        });
        Self {
            density,
            inline,
            tight,
            related,
            group,
            section,
            page,
        }
    }

    /// The px of `space`.
    pub fn get(&self, space: Space) -> Pixels {
        match space {
            Space::Inline => self.inline,
            Space::Tight => self.tight,
            Space::Related => self.related,
            Space::Group => self.group,
            Space::Section => self.section,
            Space::Page => self.page,
        }
    }
}
