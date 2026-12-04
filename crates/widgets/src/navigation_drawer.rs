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
    AnyElement, App, Div, InteractiveElement, Interactivity, IntoElement, KeyDownEvent,
    ParentElement as _, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, accesskit, div, prelude::FluentBuilder as _, px,
};

use crate::{
    ActiveTheme as _, ControlSize, State, StyleSheet, StyledExt as _,
    a11y_disabled::A11yDisabledExt as _,
    ink::pressable,
    part_draw::{ring_overlay, ring_style},
    part_style::{Pointer, apply_part, ring_and_press},
    roving::{self, Arrows, Slot},
    theme_text::Typeset as _,
};

type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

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

/// A navigation drawer's content: a column of destinations, section headlines and dividers.
///
/// - The selected destination is tinted and filled with a pill ([`NavigationDrawerPart::ItemIndicator`]).
/// - A click, tap, Enter or Space on a destination calls [`NavigationDrawer::on_select`] with its index among the
///   destinations (headlines and dividers do not count), the selected one's too.
/// - Keyboard: one Tab stop; Up and Down (wrapping), Home and End move focus without selecting.
/// - Screen readers hear a navigation landmark holding a vertical tab list: each destination a tab, selected or not,
///   "n of m", its badge as its description; headlines are headings.
///
/// Each destination's node id is `<id>-<index>`; the landmark's is `<id>`. For a modal drawer, put it in a
/// [`crate::Dialog`] opened with `.sheet(Placement::Left)` (docs/widgets-navigation-drawer.md).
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
        }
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
        let (label_role, headline_role) = (theme.text.label_large, theme.text.label);
        let metrics = size.control(ControlSize::Large);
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

        let mut ix = 0;
        let mut children: Vec<AnyElement> = Vec::with_capacity(self.entries.len());
        for entry in self.entries {
            let item = match entry {
                Entry::Headline(text) => {
                    children.push(
                        div()
                            .id(children.len())
                            .debug_selector(|| "navigation-drawer-headline".into())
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
                            .into_any_element(),
                    );
                    continue;
                }
                Entry::Divider => {
                    children.push(
                        div()
                            .debug_selector(|| "navigation-drawer-divider".into())
                            .mx(metrics.padding_x)
                            .my(metrics.gap)
                            .h(size.border_width.max(px(1.)))
                            .bg(colors.border)
                            .refine_style(&parts.resolve(NavigationDrawerPart::Divider, &[]))
                            .into_any_element(),
                    );
                    continue;
                }
                Entry::Item(item) => item,
            };
            let at = ix;
            ix += 1;
            let selected = self.selected == Some(at);
            let id: SharedString = format!("{}-{at}", self.id).into();
            let states: Vec<State> = [
                selected.then_some(State::Selected),
                item.disabled.then_some(State::Disabled),
            ]
            .into_iter()
            .flatten()
            .collect();
            let resolve = |part| parts.resolve(part, &states);
            let overlay = ring_overlay(
                gpui::ElementId::Name(format!("{id}-ring").into()),
                &handles[at],
                radius.full,
                true,
                window,
                cx,
            );
            // Hover and press over the item's own fill; the pill stays on top of both.
            let pointer: Vec<_> = match item.disabled {
                true => ring_and_press(ring_style(cx.theme(), overlay.is_some()), None),
                false => ring_and_press(
                    ring_style(cx.theme(), overlay.is_some()),
                    Some(StyleRefinement::default().bg(colors.secondary_hover)),
                )
                .into_iter()
                .chain([(
                    State::Hovered,
                    Pointer::Hover,
                    StyleRefinement::default().bg(colors.muted),
                )])
                .collect(),
            };
            let handle = handles[at].clone();
            let tracked = !item.disabled || handle.is_focused(window);
            let ink = match (item.disabled, selected) {
                (true, _) => colors.muted_foreground.opacity(0.5),
                (false, true) => colors.foreground,
                (false, false) => colors.muted_foreground,
            };
            let indicator = selected.then(|| {
                div()
                    .debug_selector(|| "navigation-drawer-indicator".into())
                    .absolute()
                    .inset_0()
                    .rounded(radius.full)
                    .bg(colors.secondary_active)
                    .refine_style(&resolve(NavigationDrawerPart::ItemIndicator))
            });
            let icon = item.icon.map(|icon| {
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
                .child(item.label.clone())
                .refine_style(&resolve(NavigationDrawerPart::ItemLabel));
            let badge = item.badge.clone().map(|badge| {
                div()
                    .debug_selector(|| "navigation-drawer-badge".into())
                    .relative()
                    .flex_none()
                    .typeset(label_role, scale)
                    .child(badge)
                    .refine_style(&resolve(NavigationDrawerPart::ItemBadge))
            });
            let on_select = on_select.clone();
            let row = div()
                .id(id.clone())
                .accessibility_id(id.clone())
                .role(Role::Tab)
                .aria_label(item.label)
                .when_some(item.badge, |this, badge| this.aria_description(badge))
                .aria_selected(selected)
                .aria_position_in_set(at + 1)
                .aria_size_of_set(count)
                .relative()
                .flex()
                .items_center()
                .gap(metrics.gap)
                .w_full()
                .min_h(metrics.height.max(size.min_touch_target))
                .px(metrics.padding_x)
                .rounded(radius.full)
                .text_color(ink)
                .when(tracked, |this| {
                    this.track_focus(&handle.tab_index(0).tab_stop(stop == Some(at)))
                })
                .when(!item.disabled, |this| {
                    this.when_some(on_select, |this, on_select| {
                        this.on_click(move |_, window, cx| on_select(at, window, cx))
                    })
                })
                .children(indicator)
                .children(icon)
                .child(label)
                .children(badge)
                .children(overlay)
                .map(|this| {
                    apply_part(
                        parts,
                        NavigationDrawerPart::Item,
                        this,
                        &states,
                        &pointer,
                        None,
                    )
                })
                .map(|this| {
                    pressable(
                        this,
                        gpui::ElementId::Name(format!("{id}-ink").into()),
                        None,
                        handles[at].is_focused(window),
                        window,
                        cx,
                    )
                })
                .a11y_disabled(item.disabled);
            children.push(row.into_any_element());
        }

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
            .child(
                div()
                    .id("list")
                    .role(Role::TabList)
                    .aria_orientation(accesskit::Orientation::Vertical)
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(children),
            )
            .refine_style(&parts.resolve(NavigationDrawerPart::Root, &[]))
    }
}

#[cfg(test)]
mod tests;
