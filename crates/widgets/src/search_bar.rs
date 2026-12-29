// Behaviour after Material 3's search bar: Compose's `SearchBar` / `DockedSearchBar` input field (a pill with
// leading and trailing icons around the query) and Flutter's `SearchBar` (packages/flutter/lib/src/material/
// search_anchor.dart: `leading`, `trailing`, `hintText`, `onSubmitted`; a tap on the bar focuses its field).
// Reference only: no code copied. The input's role follows WAI-ARIA's `searchbox`. Written for Parallax on the
// `TextField`.

//! A search bar: a pill holding a leading icon (a drawn magnifier by default), the [`TextField`] the query is typed
//! in, and trailing slots (a clear button, an avatar). See docs/widgets-search-bar.md.

use std::rc::Rc;

use gpui::{
    AnyElement, App, CornerShape, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription, Window, canvas, div,
    prelude::FluentBuilder as _, px, transparent_black,
};

use crate::hit_reach::{hit_reach, reach};
use crate::{
    ActiveTheme as _, ControlSize, State, StyleSheet, StyledExt as _,
    part_draw::{RingPlace, focus_ring, stroke_polyline},
    text_field::{TextField, TextFieldEvent, TextFieldPart},
};

type SubmitHandler = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;

/// A search bar's pieces, for [`SearchBar::part`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SearchBarPart {
    /// The pill: background, height, padding, corners (also GPUI `Styled` on the bar).
    Root,
    /// The leading icon's box.
    Leading,
    /// The text field's box (its rows reach the field as `TextFieldPart::Field`).
    Input,
    /// The box holding the trailing elements.
    Trailing,
}

/// Calls the bar's submit handler when its field submits. Kept per bar and field while the bar renders (a new field
/// gets a new relay); the handler is the latest render's.
struct SubmitRelay {
    handler: Option<SubmitHandler>,
    _subscription: Subscription,
}

/// A search bar over an app-owned [`TextField`] (its placeholder is the bar's hint text). Screen readers hear the
/// field as a search box, named by [`SearchBar::accessibility_label`] (else the field's label, else its placeholder
/// as a hint).
///
/// The field is the app's, so the bar writes into it on every render, as [`crate::Combobox`] does: its host parts
/// (borderless, unfilled, the `Input` rows) and its search-box accessibility role and name. Nothing undoes them when
/// the bar goes away (no `Drop` side effects): a field that leaves the bar keeps them. `on_submit` runs through a
/// relay subscribed to the field, kept per bar id and field: wrap one field in one bar, since a field wrapped in two
/// bars calls `on_submit` twice on one Enter (once per bar).
///
/// ```ignore
/// let field = cx.new(|cx| TextField::new("search", cx).placeholder("Search"));
/// SearchBar::new("search-bar", &field).trailing(avatar).on_submit(|query, window, cx| run(query))
/// ```
#[derive(IntoElement)]
pub struct SearchBar {
    id: SharedString,
    field: Entity<TextField>,
    style: StyleRefinement,
    parts: StyleSheet<SearchBarPart>,
    /// `None` draws the magnifier.
    leading: Option<AnyElement>,
    trailing: Vec<AnyElement>,
    accessibility_label: Option<SharedString>,
    on_submit: Option<SubmitHandler>,
}

impl SearchBar {
    /// A bar around `field`, with the drawn magnifier leading and nothing trailing.
    pub fn new(id: impl Into<SharedString>, field: &Entity<TextField>) -> Self {
        Self {
            id: id.into(),
            field: field.clone(),
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            leading: None,
            trailing: Vec::new(),
            accessibility_label: None,
            on_submit: None,
        }
    }

    /// Replaces the magnifier with `leading` (a back button, a menu button).
    pub fn leading(mut self, leading: impl IntoElement) -> Self {
        self.leading = Some(leading.into_any_element());
        self
    }

    /// Adds an element at the end (a clear button, a voice button, an avatar), in order.
    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing.push(trailing.into_any_element());
        self
    }

    /// The search box's accessible name.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Runs with the query when the field submits (Enter, or the keyboard's search key).
    pub fn on_submit(
        mut self,
        handler: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_submit = Some(Rc::new(handler));
        self
    }
}

crate::state_style::stylable!(
    SearchBar,
    SearchBarPart,
    parts,
    "Refines `part` in a state; the bar sets none itself (`Input` takes the field's: `Focused`, `FocusVisible`, `Disabled`, …).",
);

impl Styled for SearchBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The magnifier, as polylines in a unit box: the lens (a 16-gon) and the handle.
fn magnifier() -> [Vec<(f32, f32)>; 2] {
    let lens = (0..=16)
        .map(|step| {
            let angle = step as f32 / 16. * std::f32::consts::TAU;
            (0.42 + 0.28 * angle.cos(), 0.42 + 0.28 * angle.sin())
        })
        .collect();
    [lens, vec![(0.62, 0.62), (0.88, 0.88)]]
}

/// What `style` says of where the bar stands and how wide it is, without what it draws.
fn place(style: &StyleRefinement) -> StyleRefinement {
    let mut place = StyleRefinement {
        position: style.position,
        inset: style.inset.clone(),
        margin: style.margin.clone(),
        align_self: style.align_self,
        flex_grow: style.flex_grow,
        flex_shrink: style.flex_shrink,
        flex_basis: style.flex_basis,
        ..StyleRefinement::default()
    };
    place.size.width = style.size.width;
    place.min_size.width = style.min_size.width;
    place.max_size.width = style.max_size.width;
    place
}

impl RenderOnce for SearchBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let parts = cx.theme().styles.search_bar.then(&self.parts);
        let theme = cx.theme();
        let (colors, size, corner, shape) = (
            theme.colors,
            theme.size,
            theme.control_radius(ControlSize::Medium),
            theme.radius.shape,
        );
        let metrics = size.control(ControlSize::Medium);
        let icon_size = size.nav.icon_size;
        let resolve = |part| parts.resolve(part, &[] as &[State]);

        let place = place(&self.style);

        // The field draws borderless and unfilled inside the pill; the bar's `Input` rows over that.
        let host = StyleSheet::default()
            .part(TextFieldPart::Field, |s| {
                s.border_0()
                    .bg(transparent_black())
                    .px(px(0.))
                    .min_h(px(0.))
            })
            .then(&parts.forward(SearchBarPart::Input, TextFieldPart::Field));
        let label = self.accessibility_label;
        // The ring goes round the bar. The OS looks (circular corners) keep it round the words.
        let rings = shape != CornerShape::Circular;
        self.field.update(cx, |field, _| {
            field.set_host_parts(host);
            field.set_host_ring(rings);
            field.set_a11y_override(Some(Rc::new(move |node| {
                node.role(Role::SearchInput)
                    .when_some(label.clone(), |node, label| node.aria_label(label))
            })));
        });
        let relay = window.use_keyed_state(
            SharedString::from(format!("{}-submit-{}", self.id, self.field.entity_id())),
            cx,
            |window, cx| SubmitRelay {
                handler: None,
                _subscription: cx.subscribe_in(
                    &self.field,
                    window,
                    |relay: &mut SubmitRelay, field, event, window, cx| match event {
                        TextFieldEvent::Submit => {
                            if let Some(handler) = relay.handler.clone() {
                                let query = SharedString::from(field.read(cx).text().to_owned());
                                handler(query, window, cx);
                            }
                        }
                        TextFieldEvent::Change
                        | TextFieldEvent::Select(_)
                        | TextFieldEvent::Focus
                        | TextFieldEvent::Blur => {}
                    },
                ),
            },
        );
        relay.update(cx, |relay, _| relay.handler = self.on_submit);

        // The drawn magnifier focuses the field when tapped (Flutter's bar tap); an app's leading element does its own.
        let leading = div().id(SharedString::from(format!("{}-leading", self.id)));
        let leading = match self.leading {
            Some(element) => leading
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(element),
            None => {
                let field = self.field.clone();
                let stroke = icon_size / 12.;
                let color = colors.muted_foreground;
                leading
                    .on_click(move |_, window, cx| {
                        field.update(cx, |field, cx| field.focus(window, cx))
                    })
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                for line in magnifier() {
                                    stroke_polyline(window, bounds, &line, false, stroke, color);
                                }
                            },
                        )
                        .size_full(),
                    )
            }
        };
        let own = resolve(SearchBarPart::Root);
        let reach = reach(size.min_touch_target, metrics.height, px(0.), &own, window);
        let pill = div()
            .debug_selector(|| "search-bar".into())
            .flex()
            .items_center()
            .gap(metrics.gap)
            .w_full()
            .min_h(metrics.height)
            .px(metrics.padding_x)
            .corners(corner, shape)
            .bg(colors.muted)
            .text_color(colors.foreground)
            .refine_style(&resolve(SearchBarPart::Root))
            .child(
                leading
                    .debug_selector(|| "search-bar-leading".into())
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(icon_size)
                    .text_color(colors.muted_foreground)
                    .refine_style(&resolve(SearchBarPart::Leading)),
            )
            .child(div().flex_1().min_w_0().child(self.field.clone()))
            .when(!self.trailing.is_empty(), |this| {
                this.child(
                    div()
                        .debug_selector(|| "search-bar-trailing".into())
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(metrics.gap)
                        .children(self.trailing)
                        .refine_style(&resolve(SearchBarPart::Trailing)),
                )
            })
            .refine_style(&self.style);
        let focused = self.field.read(cx).focus_handle(cx).is_focused(window);
        let pill = focus_ring(
            pill,
            SharedString::from(format!("{}-ring", self.id)),
            focused && rings,
            RingPlace::Outside,
            window,
            cx,
        );
        // The hit area: at least a finger's, the drawn pill in the middle of it. A press beside the words focuses the
        // field (Flutter's bar tap). It takes the place and width the app gave the bar; the pill fills it.
        let field = self.field;
        let area = div()
            .debug_selector(|| "search-bar-hit".into())
            .flex()
            .items_center()
            .w_full()
            .min_h(size.min_touch_target)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                field.update(cx, |field, cx| field.focus(window, cx));
                window.prevent_default();
            })
            .child(
                pill.relative()
                    .inset_auto()
                    .m(px(0.))
                    .w_full()
                    .flex_1()
                    .min_w_0()
                    .max_w_full(),
            );
        div()
            .flex()
            .flex_col()
            .w_full()
            .refine_style(&place)
            .child(hit_reach(
                SharedString::from(format!("{}-hit", self.id)),
                reach,
                area,
            ))
    }
}

pub mod elastic;

#[cfg(test)]
mod tests;
