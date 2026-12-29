// Behaviour after Material 3's navigation drawer: Compose's `ModalDrawerSheet` and `NavigationDrawerItem` (an item is
// a tab with an icon, a label and a badge slot, its full-width pill filled while selected) and Flutter's
// `NavigationDrawer` and `NavigationDrawerDestination` (packages/flutter/lib/src/material/navigation_drawer.dart:
// `selectedIndex` counts destinations only, headlines and dividers are plain children, each destination says "Tab n
// of m"). Reference only: no code copied. The landmark follows WAI-ARIA's `navigation` role; the keys are WAI-ARIA
// APG's vertical tab list through roving.rs, with manual activation.

//! A navigation drawer's content: destinations (icon, label, badge text), one selected, with section headlines and
//! dividers between them. Shown modally inside a [`crate::Dialog`] presented as a start-edge sheet. See
//! docs/widgets-navigation-drawer.md.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, Interactivity, IntoElement, KeyDownEvent,
    ParentElement as _, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, accesskit, div, prelude::FluentBuilder as _, px,
};

use crate::{
    ActiveTheme as _, ControlSize, StyleSheet, StyledExt as _,
    roving::{self, Arrows, Slot},
    surface::{OnTier, SurfaceTier},
    tab_bar::{Destination, SelectHandler},
    theme_text::Typeset as _,
};

/// A navigation drawer's pieces, for [`NavigationDrawer::part`] and [`NavigationDrawer::part_state`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NavigationDrawerPart {
    /// The column holding every entry: padding, background (also GPUI `Styled` on the drawer).
    Root,
    /// A section headline's text.
    Headline,
    /// A destination: its hit area and the row of icon, label and badge.
    Item,
    /// The pill filling the selected destination.
    ItemIndicator,
    /// The box around a destination's icon.
    ItemIcon,
    /// A destination's label.
    ItemLabel,
    /// A destination's badge text, at the row's end.
    ItemBadge,
    /// The line between sections.
    Divider,
}

/// One destination: its label (also its accessible name), icon and badge text.
pub struct NavigationDrawerItem {
    label: SharedString,
    icon: Option<AnyElement>,
    badge: Option<SharedString>,
    disabled: bool,
}

impl NavigationDrawerItem {
    /// An enabled destination with `label` and no icon or badge.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            badge: None,
            disabled: false,
        }
    }

    /// The icon before the label. A different icon while selected (Flutter's `selectedIcon`) is the app's choice
    /// here: it knows which destination it selected.
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// Text at the row's end (an unread count, "100+"); screen readers hear it after the label.
    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    /// Sets whether the destination ignores input and is skipped by the arrow keys.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// One entry of the drawer's column, in order.
enum Entry {
    Item(NavigationDrawerItem),
    Headline(SharedString),
    Divider,
}

/// A block of the drawer's tree: the tab lists hold only tabs, so a headline opens a section (a group named by it,
/// holding its heading and its own tab list) and a divider stands between blocks.
enum Block {
    Section {
        headline: Option<SharedString>,
        /// Each destination with its index among all destinations.
        items: Vec<(usize, NavigationDrawerItem)>,
    },
    Divider,
}

/// The entries as blocks: a headline starts a section, a divider ends one, a destination joins the open section or
/// starts one without a headline.
fn blocks(entries: Vec<Entry>) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut ix = 0;
    for entry in entries {
        match (entry, blocks.last_mut()) {
            (Entry::Headline(text), _) => blocks.push(Block::Section {
                headline: Some(text),
                items: Vec::new(),
            }),
            (Entry::Divider, _) => blocks.push(Block::Divider),
            (Entry::Item(item), Some(Block::Section { items, .. })) => {
                items.push((ix, item));
                ix += 1;
            }
            (Entry::Item(item), Some(Block::Divider) | None) => {
                blocks.push(Block::Section {
                    headline: None,
                    items: vec![(ix, item)],
                });
                ix += 1;
            }
        }
    }
    blocks
}

/// A navigation drawer's content: a column of destinations, section headlines and dividers.
///
/// - The selected destination is tinted and filled with a pill ([`NavigationDrawerPart::ItemIndicator`]).
/// - A click, tap, Enter or Space on a destination calls [`NavigationDrawer::on_select`] with its index among the
///   destinations (headlines and dividers do not count), the selected one's too.
/// - Keyboard: one Tab stop; Up and Down (wrapping), Home and End move focus without selecting.
/// - Screen readers hear a navigation landmark; each headline opens a group named by it holding a heading and the
///   section's vertical tab list, which holds only tabs (dividers sit between). Each destination is a tab, selected
///   or not, "n of m" over all destinations, its badge as its description. The arrow keys move across every list.
///
/// Each destination's node id is `<id>-<index>`; the landmark's is `<id>`. For a modal drawer, put it in a
/// [`crate::Dialog`] opened with `.sheet(Placement::Left)`: a sheet's `Left` is the start edge, mirrored to the right
/// in right-to-left layout (docs/widgets-navigation-drawer.md).
#[derive(IntoElement)]
pub struct NavigationDrawer {
    id: SharedString,
    base: Stateful<Div>,
    style: StyleRefinement,
    parts: StyleSheet<NavigationDrawerPart>,
    entries: Vec<Entry>,
    selected: Option<usize>,
    accessibility_label: Option<SharedString>,
    on_select: Option<SelectHandler>,
    tier: SurfaceTier,
    content: Vec<OnTier>,
}

impl NavigationDrawer {
    /// An empty drawer with nothing selected.
    pub fn new(id: impl Into<SharedString>) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            entries: Vec::new(),
            selected: None,
            accessibility_label: None,
            on_select: None,
            tier: SurfaceTier::Ground,
            content: Vec::new(),
        }
    }

    /// The tier the drawer's column sits on: `Raised1` inside a sheet or a sidebar surface. The drawer paints no
    /// surface of its own; its rows, dividers and headlines resolve against this one (docs/widgets-surface.md).
    pub fn tier(mut self, tier: SurfaceTier) -> Self {
        self.tier = tier;
        self
    }

    /// Content below the destinations (a footer of controls), built when the drawer renders and given the tier
    /// its column sits on: hand it to the controls.
    pub fn content<E: IntoElement>(
        mut self,
        content: impl FnOnce(SurfaceTier, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.content.push(Box::new(move |tier, window, cx| {
            content(tier, window, cx).into_any_element()
        }));
        self
    }

    /// Adds a destination.
    pub fn item(mut self, item: NavigationDrawerItem) -> Self {
        self.entries.push(Entry::Item(item));
        self
    }

    /// Adds destinations.
    pub fn items(mut self, items: impl IntoIterator<Item = NavigationDrawerItem>) -> Self {
        self.entries.extend(items.into_iter().map(Entry::Item));
        self
    }

    /// Adds a section headline.
    pub fn headline(mut self, text: impl Into<SharedString>) -> Self {
        self.entries.push(Entry::Headline(text.into()));
        self
    }

    /// Adds a divider between sections.
    pub fn divider(mut self) -> Self {
        self.entries.push(Entry::Divider);
        self
    }

    /// Which destination is selected, by its index among the destinations.
    pub fn selected(mut self, selected: impl Into<Option<usize>>) -> Self {
        self.selected = selected.into();
        self
    }

    /// The landmark's name screen readers read ("Mail folders").
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Handles a destination's activation (its index), the selected one's too.
    pub fn on_select(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

crate::state_style::stylable!(
    NavigationDrawer,
    NavigationDrawerPart,
    parts,
    "Refines `part` while in `state`: a destination's parts take `Selected`, `Hovered`, `Pressed`, `FocusVisible` (the `Item`) and `Disabled`.",
);

impl Styled for NavigationDrawer {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl InteractiveElement for NavigationDrawer {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for NavigationDrawer {}

impl RenderOnce for NavigationDrawer {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tier = self.tier;
        let content: Vec<AnyElement> = std::mem::take(&mut self.content)
            .into_iter()
            .map(|build| build(tier, window, cx))
            .collect();
        let theme = cx.theme();
        let (colors, size, corner, shape) = (
            theme.colors_on(self.tier),
            theme.size,
            theme.control_radius(ControlSize::Medium),
            theme.radius.shape,
        );
        let (label_role, headline_role) = (theme.text.label_large, theme.text.label);
        let metrics = size.control(ControlSize::Medium);
        let parts = &theme
            .styles
            .navigation_drawer
            .then(&StyleSheet::instance(
                NavigationDrawerPart::Root,
                &self.style,
            ))
            .then(&self.parts);
        let scale = cx.text_scale_factor();

        let disabled: Vec<bool> = self
            .entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Item(item) => Some(item.disabled),
                Entry::Headline(_) | Entry::Divider => None,
            })
            .collect();
        let count = disabled.len();
        let handles = roving::focus_handles(
            SharedString::from(format!("{}-items", self.id)),
            count,
            window,
            cx,
        );
        let slots: Vec<Slot> = (0..count)
            .map(|ix| Slot {
                disabled: disabled[ix],
                selected: self.selected == Some(ix),
                focused: handles[ix].is_focused(window),
            })
            .collect();
        let stop = roving::tab_stop(&slots);
        let on_select = self.on_select;

        let row = |at: usize, item: NavigationDrawerItem, window: &mut Window, cx: &mut App| {
            let badge = item.badge.clone();
            let label = item.label.clone();
            let icon = item.icon;
            Destination {
                id: format!("{}-{at}", self.id).into(),
                label: item.label,
                description: item.badge,
                ix: at,
                count,
                selected: self.selected == Some(at),
                disabled: item.disabled,
                handle: handles[at].clone(),
                tab_stop: stop == Some(at),
                on_select: on_select.clone(),
                corner,
                parts,
                part: NavigationDrawerPart::Item,
                // Hover and press over the item's own fill; the pill stays on top of both.
                press: (!item.disabled)
                    .then(|| StyleRefinement::default().bg(colors.secondary_hover)),
                hover: (!item.disabled).then(|| StyleRefinement::default().bg(colors.muted)),
            }
            .render(window, cx, |row, states| {
                let resolve = |part| parts.resolve(part, states);
                let indicator = (self.selected == Some(at)).then(|| {
                    div()
                        .debug_selector(|| "navigation-drawer-indicator".into())
                        .absolute()
                        .inset_0()
                        .corners(corner, shape)
                        .bg(colors.secondary_active)
                        .refine_style(&resolve(NavigationDrawerPart::ItemIndicator))
                });
                let icon = icon.map(|icon| {
                    div()
                        .relative()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(size.nav.icon_size)
                        .child(icon)
                        .refine_style(&resolve(NavigationDrawerPart::ItemIcon))
                });
                let label = div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .typeset(label_role, scale)
                    .child(label)
                    .refine_style(&resolve(NavigationDrawerPart::ItemLabel));
                let badge = badge.map(|badge| {
                    div()
                        .debug_selector(|| "navigation-drawer-badge".into())
                        .relative()
                        .flex_none()
                        .typeset(label_role, scale)
                        .child(badge)
                        .refine_style(&resolve(NavigationDrawerPart::ItemBadge))
                });
                row.flex()
                    .items_center()
                    .gap(metrics.gap)
                    .w_full()
                    .min_h(metrics.height.max(size.min_touch_target))
                    .px(metrics.padding_x)
                    .children(indicator)
                    .children(icon)
                    .child(label)
                    .children(badge)
            })
        };

        let mut children: Vec<AnyElement> = Vec::new();
        for (block_ix, block) in blocks(self.entries).into_iter().enumerate() {
            let child = match block {
                Block::Divider => div()
                    .debug_selector(|| "navigation-drawer-divider".into())
                    .mx(metrics.padding_x)
                    .my(metrics.gap)
                    .h(size.border_width.max(px(1.)))
                    .bg(colors.border)
                    .refine_style(&parts.resolve(NavigationDrawerPart::Divider, &[]))
                    .into_any_element(),
                Block::Section { headline, items } => {
                    let rows: Vec<AnyElement> = items
                        .into_iter()
                        .map(|(at, item)| row(at, item, window, cx))
                        .collect();
                    let list = (!rows.is_empty()).then(|| {
                        div()
                            .id(ElementId::NamedInteger("list".into(), block_ix as u64))
                            .role(Role::TabList)
                            .aria_orientation(accesskit::Orientation::Vertical)
                            .flex()
                            .flex_col()
                            .w_full()
                            .children(rows)
                    });
                    let heading = headline.clone().map(|text| {
                        div()
                            .debug_selector(|| "navigation-drawer-headline".into())
                            .id(ElementId::NamedInteger("headline".into(), block_ix as u64))
                            .role(Role::Heading)
                            .aria_level(2)
                            .aria_label(text.clone())
                            .px(metrics.padding_x)
                            .min_h(size.min_touch_target)
                            .flex()
                            .items_center()
                            .typeset(headline_role, scale)
                            .text_color(colors.muted_foreground)
                            .child(text)
                            .refine_style(&parts.resolve(NavigationDrawerPart::Headline, &[]))
                    });
                    div()
                        .id(ElementId::NamedInteger("section".into(), block_ix as u64))
                        .when_some(headline, |this, text| {
                            this.role(Role::Group).aria_label(text)
                        })
                        .flex()
                        .flex_col()
                        .w_full()
                        .children(heading)
                        .children(list)
                        .into_any_element()
                }
            };
            children.push(child);
        }
        children.extend(content);

        let key_handler = move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
            // Focus moves; Enter and Space select (the focused item's click).
            roving::move_focus(event, Arrows::Vertical, &handles, &disabled, window, cx);
        };
        self.base
            .accessibility_id(self.id.clone())
            .role(Role::Navigation)
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .debug_selector(|| "navigation-drawer".into())
            .on_key_down(key_handler)
            .flex()
            .flex_col()
            .p(size.overlay_padding)
            .children(children)
            .refine_style(&parts.resolve(NavigationDrawerPart::Root, &[]))
    }
}

#[cfg(test)]
mod tests;

/// The generic (neutral) version: the owner's overlay motion, every number a derived field.
pub mod elastic;
