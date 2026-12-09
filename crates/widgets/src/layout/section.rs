// Ported from seek-oss/braid-design-system packages/braid-design-system/src/lib/components/Stack/Stack.tsx @
// braid-design-system@34.11.1. Copyright (c) 2018 SEEK. MIT, see third_party/braid/LICENSE.
//
// Braid's layout rule, applied to a titled block: no component owns outer margin, every space is a stack's gap
// between children, so a block's first and last edges carry nothing and two containers never pad twice. The title,
// description and body are nested stacks with a gap each (`SectionGaps`). Dropped: Braid's `Heading`/`Text` capsize
// trims (parallax-widgets' text roles) and responsive spacing.

use gpui::{AnyElement, App, IntoElement, ParentElement, RenderOnce, SharedString, Window};

use super::{SectionGaps, VStack};
use crate::ActiveTheme as _;
use crate::surface::SurfaceTier;
use crate::typography::{Heading, Text};

/// A titled block: a title, an optional description under it, then the body (its children). The gaps between them
/// are data (`theme.layout.section`, or [`Section::gaps`]); the section has no padding or margin, so nothing sits
/// before its title or after its body. Stack sections in a [`VStack`] spaced by [`Space::Section`](crate::Space).
#[derive(IntoElement)]
pub struct Section {
    /// The title, made where the section is: its heading's accessibility id takes the app's call site.
    title: Text,
    tier: SurfaceTier,
    description: Option<SharedString>,
    gaps: Option<SectionGaps>,
    children: Vec<AnyElement>,
}

impl Section {
    /// A section headed `title`.
    #[track_caller]
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: Heading::h3(title),
            tier: SurfaceTier::Ground,
            description: None,
            gaps: None,
            children: Vec::new(),
        }
    }

    /// A line of muted text under the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The tier the section sits on (inside a card or sheet, its inner tier): its title and description keep their
    /// contrast against it.
    pub fn tier(mut self, tier: SurfaceTier) -> Self {
        self.tier = tier;
        self
    }

    /// This section's gaps, over the theme's.
    pub fn gaps(mut self, gaps: SectionGaps) -> Self {
        self.gaps = Some(gaps);
        self
    }
}

impl ParentElement for Section {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Section {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let gaps = self.gaps.unwrap_or(cx.theme().layout.section);
        // An absent description or body leaves no gap: a stack's gap sits only between children that exist.
        let heading = VStack::new(gaps.title_description)
            .child(self.title.tier(self.tier))
            .children(
                self.description
                    .map(|description| Text::muted(description).tier(self.tier)),
            );
        let body =
            (!self.children.is_empty()).then(|| VStack::new(gaps.body).children(self.children));
        VStack::new(gaps.heading_body).child(heading).children(body)
    }
}
