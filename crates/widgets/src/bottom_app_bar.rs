// Behaviour from Compose material3's `BottomAppBar(actions, floatingActionButton)` (AppBar.kt, androidx
// 5086ec67fb0ed9263046241f1efff502af9cf5ba: icon actions from the start, the floating action button at the end, the
// window's bottom inset below) and Flutter's `BottomAppBar` (material/bottom_app_bar.dart: a bar at the bottom of a
// scaffold holding a row of actions). Written for Parallax: a row, no notch (see docs/widgets-navigation.md).

//! A bottom app bar: a strip at the bottom of the screen with icon actions from the start and an optional floating
//! action button at the end. See docs/widgets-navigation.md.

use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, Interactivity, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _,
};

use crate::{
    ActiveTheme as _, ControlSize, State, StyleSheet, StyledExt as _,
    theme_tokens::MaterialExt as _,
};

/// A bottom app bar's pieces, for [`BottomAppBar::part`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BottomAppBarPart {
    /// The bar itself: height, padding, background. It sits inside the box that pads by the bottom safe area, so a
    /// look's `h(80)` gives an 80 bar with the inset below it, as Compose's `windowInsetsPadding` outside the 80
    /// does. Its background also fills the inset, so the bar reads as one surface to the screen's edge.
    Root,
    /// The row of actions from the start.
    Actions,
    /// The box holding the floating action button at the end.
    Fab,
}

/// A bottom app bar. Screen readers hear a toolbar named by its label; the actions and the button are ordinary
/// controls in it, in reading order.
///
/// Two boxes: the outer one (the element's own `Styled` rows, its id and toolbar role) pads by the window's bottom
/// safe area; the inner one is [`BottomAppBarPart::Root`], the bar of the sheet's height.
#[derive(IntoElement)]
pub struct BottomAppBar {
    base: Stateful<Div>,
    style: StyleRefinement,
    parts: StyleSheet<BottomAppBarPart>,
    label: Option<SharedString>,
    actions: Vec<AnyElement>,
    fab: Option<AnyElement>,
    safe_area: bool,
}

impl BottomAppBar {
    /// An empty bar that pads itself by the window's bottom safe area.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            base: div().id(id.into()),
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            label: None,
            actions: Vec::new(),
            fab: None,
            safe_area: true,
        }
    }

    /// The toolbar's accessible name.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Adds an action (usually an icon-only [`crate::Button`]) after the others.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// The floating action button at the end (usually a `ButtonVariant::Fab` button).
    pub fn fab(mut self, fab: impl IntoElement) -> Self {
        self.fab = Some(fab.into_any_element());
        self
    }

    /// Whether the bar pads itself by the window's bottom safe area (default on).
    pub fn safe_area(mut self, safe_area: bool) -> Self {
        self.safe_area = safe_area;
        self
    }
}

crate::state_style::stylable!(
    BottomAppBar,
    BottomAppBarPart,
    parts,
    "Refines `part` in a state; the bar sets none itself.",
);

impl InteractiveElement for BottomAppBar {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for BottomAppBar {}

impl Styled for BottomAppBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for BottomAppBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let parts = cx.theme().styles.bottom_app_bar.then(&self.parts);
        let theme = cx.theme();
        let (nav, metrics) = (theme.size.nav, theme.size.control(ControlSize::Medium));
        let bottom = match self.safe_area {
            true => window.insets().safe_area.bottom,
            false => gpui::px(0.),
        };
        let resolve = |part| parts.resolve(part, &[] as &[State]);
        let root = resolve(BottomAppBarPart::Root);
        self.base
            .debug_selector(|| "bottom-app-bar".into())
            .role(Role::Toolbar)
            .when_some(self.label, |this, label| this.aria_label(label))
            .w_full()
            .pb(bottom)
            .material(theme.material.bar)
            .relative()
            // What parts it from a page of its own colour, as the tab bar's line does. It takes no height.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(theme.size.border_width)
                    .bg(theme.colors.border),
            )
            .when_some(root.background.clone(), |this, background| {
                this.bg(background)
            })
            .text_color(theme.colors.foreground)
            .refine_style(&self.style)
            .child(
                div()
                    .debug_selector(|| "bottom-app-bar-row".into())
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(metrics.gap)
                    .min_h(nav.app_bar_height)
                    .px(metrics.gap)
                    .refine_style(&root)
                    .child(
                        div()
                            .debug_selector(|| "bottom-app-bar-actions".into())
                            .flex_1()
                            .flex()
                            .items_center()
                            .gap(metrics.gap)
                            .children(self.actions)
                            .refine_style(&resolve(BottomAppBarPart::Actions)),
                    )
                    .children(self.fab.map(|fab| {
                        div()
                            .debug_selector(|| "bottom-app-bar-fab".into())
                            .flex()
                            .items_center()
                            .child(fab)
                            .refine_style(&resolve(BottomAppBarPart::Fab))
                    })),
            )
    }
}

#[cfg(test)]
mod tests;

/// The generic (neutral) version: the owner's overlay motion, every number a derived field.
pub mod elastic;
