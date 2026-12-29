// Ported from longbridge/gpui-kit crates/base/src/avatar.rs @ 57db94a (the image slot over the fallback slot, its
// tests) and crates/component/src/avatar/avatar.rs, avatar_group.rs (`extract_text_initials`, the name as the
// avatar's alternative text, the group's overlap, `limit` and reversed paint order, the "more" avatar). Copyright
// 2024 - 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Dropped: the per-name identity colours (OkLCH hues; the theme has no categorical palette yet: an app colours the
// fallback with `.part(AvatarPart::Fallback, …)`), `Sizable` (sizes are the theme's `lists.avatar_sizes`). Added: the
// image falling back to the initials when it fails to load (GPUI's `with_fallback`), a status dot, the "+N" count, a
// group's accessible name.

//! An avatar: an image, or initials or an icon when there is none; a status dot; a group that overlaps them and
//! counts the rest. See docs/widgets-lists.md.

use std::sync::Arc;

use gpui::{
    AnyElement, App, Div, ElementId, Hsla, ImageSource, InteractiveElement as _, IntoElement,
    ParentElement, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, StyledImage as _, Window, div, img, prelude::FluentBuilder as _, px,
};

use crate::centre::centred;
use crate::{
    ActiveTheme as _, LayoutDirection, StyleSheet, StyledExt as _, theme_tokens::ColorTokens,
};

/// How big an avatar is: a row of the theme's `lists.avatar_sizes`, or any size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AvatarSize {
    /// The theme's smallest size.
    XSmall,
    /// The theme's small size.
    Small,
    /// The theme's medium size (the default).
    Medium,
    /// The theme's large size.
    Large,
    /// The theme's largest size.
    XLarge,
    /// Any diameter.
    Custom(Pixels),
}

impl AvatarSize {
    /// The diameter: the theme's row for a named size.
    pub fn diameter(self, sizes: &[Pixels; 5]) -> Pixels {
        match self {
            AvatarSize::XSmall => sizes[0],
            AvatarSize::Small => sizes[1],
            AvatarSize::Medium => sizes[2],
            AvatarSize::Large => sizes[3],
            AvatarSize::XLarge => sizes[4],
            AvatarSize::Custom(size) => size,
        }
    }
}

/// A presence shown as a dot at the avatar's bottom trailing corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AvatarStatus {
    /// Online and available.
    Online,
    /// Away from the device.
    Away,
    /// Busy: do not disturb.
    Busy,
    /// Not online.
    Offline,
}

impl AvatarStatus {
    /// Status → colour role. Restyle a status with `.part(AvatarPart::Status, …)`; add one with a row.
    pub fn color(self, colors: &ColorTokens) -> Hsla {
        match self {
            AvatarStatus::Online => colors.primary,
            AvatarStatus::Away => colors.secondary_foreground,
            AvatarStatus::Busy => colors.danger,
            AvatarStatus::Offline => colors.muted_foreground,
        }
    }

    /// The word a screen reader adds after the name. English; an app in another language names the avatar itself
    /// with [`Avatar::accessibility_label`].
    fn word(self) -> &'static str {
        match self {
            AvatarStatus::Online => "online",
            AvatarStatus::Away => "away",
            AvatarStatus::Busy => "busy",
            AvatarStatus::Offline => "offline",
        }
    }
}

/// An avatar's pieces, for [`Avatar::part`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AvatarPart {
    /// The round box (GPUI's [`Styled`] on the avatar styles it too).
    Root,
    /// The picture.
    Image,
    /// The initials or icon shown without a picture.
    Fallback,
    /// The status dot.
    Status,
}

/// The initials of a name: the first letters of its first two words, or its first two letters (gpui-kit's
/// `extract_text_initials`), upper case.
pub fn initials(name: &str) -> String {
    let words: String = name
        .split_whitespace()
        .filter_map(|word| word.chars().next())
        .take(2)
        .collect();
    let initials = match words.chars().count() {
        1 => name.trim().chars().take(2).collect(),
        _ => words,
    };
    initials.to_uppercase()
}

/// An avatar: the picture at `src`, or the name's initials (or the icon slot) on a muted circle when there is no
/// picture or it fails to load. Screen readers read it as an image named by the name and status.
#[derive(IntoElement)]
pub struct Avatar {
    id: Option<gpui::ElementId>,
    style: StyleRefinement,
    parts: StyleSheet<AvatarPart>,
    src: Option<ImageSource>,
    name: Option<SharedString>,
    icon: Option<AnyElement>,
    size: AvatarSize,
    status: Option<AvatarStatus>,
    status_slot: Option<AnyElement>,
    accessibility_label: Option<SharedString>,
    accessibility_id: Option<SharedString>,
}

impl Default for Avatar {
    fn default() -> Self {
        Self::new()
    }
}

impl Avatar {
    /// An empty medium avatar: set a picture, a name or an icon.
    pub fn new() -> Self {
        Self {
            id: None,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            src: None,
            name: None,
            icon: None,
            size: AvatarSize::Medium,
            status: None,
            status_slot: None,
            accessibility_label: None,
            accessibility_id: None,
        }
    }

    /// The element id (and accessibility id) of the avatar's node.
    pub fn id(mut self, id: impl Into<gpui::ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// The picture.
    pub fn src(mut self, src: impl Into<ImageSource>) -> Self {
        self.src = Some(src.into());
        self
    }

    /// Whose avatar it is: the initials without a picture, and the accessible name.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Shown without a picture or name (a person icon).
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// How big the avatar is (default: medium).
    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    /// A presence dot.
    pub fn status(mut self, status: AvatarStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// Any element at the bottom trailing corner instead of the status dot (a badge, a count).
    pub fn status_slot(mut self, slot: impl IntoElement) -> Self {
        self.status_slot = Some(slot.into_any_element());
        self
    }

    /// The accessible name, instead of the name and status.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The identifier accessibility clients and UI tests see for the avatar.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }
}

crate::state_style::stylable!(
    Avatar,
    AvatarPart,
    parts,
    "Refines `part` in `state` (`Disabled` is the only state an avatar sets: never; for app-set looks only).",
);

impl Styled for Avatar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Avatar {
    fn render(mut self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        // The theme's sheet under the app's styles (docs/widgets-styling.md).
        self.parts = cx.theme().styles.avatar.then(&self.parts);
        let theme = cx.theme();
        let (colors, radius) = (theme.colors, theme.radius);
        let diameter = self.size.diameter(&theme.lists.avatar_sizes);
        let centre_ink = theme.parts.centre_ink;
        let lettered = move |text: SharedString| centred(text, centre_ink);
        let rtl = LayoutDirection::global(cx).is_rtl();
        let fallback_style = self.parts.resolve(AvatarPart::Fallback, &[]);
        let initials = self
            .name
            .as_deref()
            .map(initials)
            .filter(|text| !text.is_empty())
            .map(SharedString::from);
        // Built again if the picture fails: GPUI's fallback takes a closure with no app context.
        let fallback = move || -> Div {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(radius.full)
                .bg(colors.muted)
                .text_color(colors.muted_foreground)
                .text_size(diameter * 0.4)
                .refine_style(&fallback_style)
        };
        let content = match (self.src, initials, self.icon) {
            (Some(src), initials, _) => {
                let failed = fallback.clone();
                let initials = initials.clone();
                img(src)
                    .size_full()
                    .rounded(radius.full)
                    .with_fallback(move || {
                        failed()
                            .children(initials.clone().map(lettered))
                            .into_any_element()
                    })
                    .refine_style(&self.parts.resolve(AvatarPart::Image, &[]))
                    .into_any_element()
            }
            (None, Some(initials), _) => fallback().child(lettered(initials)).into_any_element(),
            (None, None, icon) => fallback().children(icon).into_any_element(),
        };
        let dot = diameter * 0.3;
        let status = match (self.status_slot, self.status) {
            (Some(slot), _) => Some(slot),
            (None, Some(status)) => Some(
                div()
                    .size(dot.max(px(6.)))
                    .rounded(radius.full)
                    .bg(status.color(&colors))
                    .border(theme.size.border_width * 2.)
                    .border_color(colors.background)
                    .refine_style(&self.parts.resolve(AvatarPart::Status, &[]))
                    .into_any_element(),
            ),
            (None, None) => None,
        };
        let label = self.accessibility_label.or_else(|| {
            self.name.map(|name| match self.status {
                Some(status) => format!("{name}, {}", status.word()).into(),
                None => name,
            })
        });
        let id = self.id.unwrap_or_else(|| "avatar".into());
        div()
            .id(id)
            .relative()
            .flex_none()
            .size(diameter)
            .rounded(radius.full)
            .when_some(self.accessibility_id, |this, id| this.accessibility_id(id))
            .map(|this| match label {
                Some(label) => this.role(Role::Image).aria_label(label),
                // No name: decorative, as an `<img alt="">`.
                None => this.aria_hidden(true),
            })
            .child(
                div()
                    .size_full()
                    .rounded(radius.full)
                    .overflow_hidden()
                    .child(content),
            )
            .children(status.map(|status| {
                div()
                    .absolute()
                    .bottom_0()
                    .when(rtl, |this| this.left_0())
                    .when(!rtl, |this| this.right_0())
                    .child(status)
            }))
            .refine_style(&self.style)
            .refine_style(&self.parts.resolve(AvatarPart::Root, &[]))
    }
}

/// Avatars overlapping in a row, the first on top, and a "+N" avatar for the ones past [`limit`](Self::limit).
#[derive(IntoElement)]
pub struct AvatarGroup {
    id: gpui::ElementId,
    style: StyleRefinement,
    avatars: Vec<Avatar>,
    size: AvatarSize,
    limit: usize,
    label: Option<SharedString>,
    accessibility_id: Option<SharedString>,
}

impl AvatarGroup {
    /// An empty group of medium avatars showing up to 3; `id` keys its element.
    pub fn new(id: impl Into<gpui::ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            avatars: Vec::new(),
            size: AvatarSize::Medium,
            limit: 3,
            label: None,
            accessibility_id: None,
        }
    }

    /// Adds `avatar` to the end of the row.
    pub fn child(mut self, avatar: Avatar) -> Self {
        self.avatars.push(avatar);
        self
    }

    /// Adds `avatars` to the end of the row.
    pub fn children(mut self, avatars: impl IntoIterator<Item = Avatar>) -> Self {
        self.avatars.extend(avatars);
        self
    }

    /// How many avatars show before the rest become "+N" (default 3, gpui-kit's).
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }

    /// Every avatar's size.
    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    /// The identifier accessibility clients and UI tests see for the group.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    /// The group's accessible name (a list of the people, "Alice, Bob and 3 more").
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[deprecated(
        since = "0.4.0",
        note = "renamed to `accessibility_label`, as on every widget"
    )]
    /// Renamed to `accessibility_label`.
    pub fn label(self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label(label)
    }
}

impl Styled for AvatarGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// How many avatars show and how many the "+N" counts: (shown, more).
pub(crate) fn group_split(count: usize, limit: usize) -> (usize, usize) {
    let shown = count.min(limit);
    (shown, count - shown)
}

impl RenderOnce for AvatarGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let diameter = self.size.diameter(&theme.lists.avatar_sizes);
        let (colors, border, round) = (
            theme.colors,
            theme.size.border_width * 2.,
            theme.radius.full,
        );
        let rtl = LayoutDirection::global(cx).is_rtl();
        let group = self.id.clone();
        let (shown, more) = group_split(self.avatars.len(), self.limit);
        let overlap = -(diameter * 0.3);
        let size = self.size;
        let more = (more > 0).then(|| {
            Avatar::new()
                .name(format!("+{more}"))
                .accessibility_label(format!("{more} more"))
                .size(size)
                .part(AvatarPart::Fallback, |s| s.text_size(diameter * 0.35))
        });
        // Earlier avatars paint on top: children go in reverse, and the row is reversed back so the first sits at
        // the start edge.
        let avatars: Vec<Avatar> = self.avatars.into_iter().take(shown).chain(more).collect();
        let items = avatars
            .into_iter()
            .enumerate()
            .rev()
            .map(move |(index, mut avatar)| {
                if avatar.id.is_none() {
                    avatar.id = Some(ElementId::NamedChild(
                        Arc::new(group.clone()),
                        index.to_string().into(),
                    ));
                }
                div()
                    .when(index > 0 && !rtl, |this| this.ml(overlap))
                    .when(index > 0 && rtl, |this| this.mr(overlap))
                    .rounded(round)
                    .border(border)
                    .border_color(colors.background)
                    .child(avatar.size(size))
            });
        div()
            .id(self.id)
            .role(Role::Group)
            .when_some(self.label, |this, label| this.aria_label(label))
            .when_some(self.accessibility_id, |this, id| this.accessibility_id(id))
            .flex()
            .when(!rtl, |this| this.flex_row_reverse())
            .justify_end()
            .children(items)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests;
