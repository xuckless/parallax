// Ported from longbridge/gpui-kit crates/base/src/button.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Dropped: the app-owned `hover`/`active`/`group_hover`/`group_active` styles and the test-support observation (the
// theme draws every state). Added: the look from the theme (variant → colour roles, control size), a hit area of at
// least the theme's touch-target minimum, hover colour animated with parallax-motion, `aria_expanded` while a popup
// it opens is open.

//! A button: focus, Enter and Space, pointer and touch activation, accessibility, and a themed look.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FocusHandle, Hsla, InteractiveElement,
    Interactivity, IntoElement, MouseButton, ParentElement, Refineable as _, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, relative, transparent_black,
};
use parallax_motion::{Motion, Transition};

use crate::{
    ActiveTheme as _, ColorTokens, ControlSize, Disableable, RoleOverride, Selectable, StateStyle,
    StyledExt as _, a11y_disabled::A11yDisabledExt as _,
};

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The group name a button's visual box reads its pressed state from.
const GROUP: &str = "parallax-button";

/// What a button is for, which picks its colour roles ([`ButtonVariant::colors`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    /// The main action.
    Primary,
    /// Any other action.
    Secondary,
    /// A bordered button on the background.
    Outline,
    /// No fill until hovered.
    Ghost,
    /// A destructive action.
    Danger,
}

/// The colours one button state paints with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonColors {
    pub rest: Hsla,
    pub hover: Hsla,
    pub active: Hsla,
    pub foreground: Hsla,
    pub border: Hsla,
}

impl ButtonVariant {
    /// Variant → colour roles. Add a variant with a row (and its roles in `ColorTokens` if new).
    pub fn colors(self, c: &ColorTokens) -> ButtonColors {
        let none = transparent_black();
        let row = |rest, hover, active, foreground, border| ButtonColors {
            rest,
            hover,
            active,
            foreground,
            border,
        };
        match self {
            ButtonVariant::Primary => row(
                c.primary,
                c.primary_hover,
                c.primary_active,
                c.primary_foreground,
                c.primary,
            ),
            ButtonVariant::Secondary => row(
                c.secondary,
                c.secondary_hover,
                c.secondary_active,
                c.secondary_foreground,
                c.secondary,
            ),
            ButtonVariant::Outline => row(c.background, c.accent, c.muted, c.foreground, c.border),
            ButtonVariant::Ghost => row(none, c.accent, c.muted, c.foreground, none),
            ButtonVariant::Danger => row(
                c.danger,
                c.danger_hover,
                c.danger_active,
                c.danger_foreground,
                c.danger,
            ),
        }
    }
}

/// The colours a button paints with: its variant's row, or, disabled, muted with no hover or press.
fn look(variant: ButtonVariant, disabled: bool, c: &ColorTokens) -> ButtonColors {
    if !disabled {
        return variant.colors(c);
    }
    ButtonColors {
        rest: c.muted,
        hover: c.muted,
        active: c.muted,
        foreground: c.muted_foreground,
        border: c.muted,
    }
}

/// The background a button rests at, or animates to while hovered.
fn background(look: ButtonColors, selected: bool, hovered: bool) -> Hsla {
    match (hovered, selected) {
        (true, _) => look.hover,
        (false, true) => look.active,
        (false, false) => look.rest,
    }
}

/// Per-button state kept across frames: its focus handle and its animated background.
struct ButtonState {
    focus_handle: FocusHandle,
    hovered: bool,
    background: Motion<Hsla>,
    target: Hsla,
}

impl ButtonState {
    /// Moves the background toward `target` when it changed.
    fn retarget(&mut self, target: Hsla, transition: Transition) {
        if self.target != target {
            self.target = target;
            self.background.to(target, transition);
        }
    }
}

/// A button that owns interaction, focus, keyboard, accessibility and its themed look.
///
/// Its hit area is at least the theme's `size.min_touch_target` on each axis, with the visible button (the
/// variant's colours, the control size's height) centred in it. GPUI's [`Styled`] API styles that outer box
/// (width, margins); [`Button::styles`] refines the visible box per semantic state.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    base: Stateful<Div>,
    style: StyleRefinement,
    semantic_styles: ButtonStyles,
    variant: ButtonVariant,
    size: ControlSize,
    selected: bool,
    expanded: Option<bool>,
    disabled: bool,
    children: Vec<AnyElement>,
    on_click: Option<ClickHandler>,
    accessibility_label: Option<SharedString>,
    role: RoleOverride,
    provided_focus_handle: Option<FocusHandle>,
    tab_index: isize,
    tab_stop: bool,
    focusable: bool,
}

impl Button {
    /// A secondary, medium button.
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            style: StyleRefinement::default(),
            semantic_styles: ButtonStyles::default(),
            variant: ButtonVariant::Secondary,
            size: ControlSize::Medium,
            selected: false,
            expanded: None,
            disabled: false,
            children: Vec::new(),
            on_click: None,
            accessibility_label: None,
            role: RoleOverride::Implicit,
            provided_focus_handle: None,
            tab_index: 0,
            tab_stop: true,
            focusable: true,
        }
    }

    /// Sets the variant: which colour roles the button paints with.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the control size: which row of the theme's `size.controls` the button reads.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Sets whether the button ignores pointer and keyboard activation.
    ///
    /// Disabled buttons are skipped during Tab traversal. If this button already
    /// owns focus when it becomes disabled, it retains the focus binding until
    /// focus moves away, so keyboard traversal can continue in either direction.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the button is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Sets the application-controlled selected presentation state: the variant's pressed colour at rest.
    ///
    /// This supports persistent trigger presentation while an associated menu
    /// or popover is open. It is distinct from momentary `active` and from
    /// accessibility toggle metadata.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Refines the visible box's style per semantic state, over the theme's look.
    pub fn styles(mut self, build: impl FnOnce(ButtonStyles) -> ButtonStyles) -> Self {
        self.semantic_styles = build(self.semantic_styles);
        self
    }

    /// Sets the label exposed to accessibility clients.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Overrides the accessibility role. The default is [`Role::Button`].
    pub fn role(mut self, role: impl Into<RoleOverride>) -> Self {
        self.role = role.into();
        self
    }

    /// Uses a caller-owned focus handle instead of creating keyed state.
    pub fn track_focus(mut self, focus_handle: &FocusHandle) -> Self {
        self.provided_focus_handle = Some(focus_handle.clone());
        self
    }

    /// Sets the activation handler for pointer, touch, Enter, and Space input.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Sets the focus traversal index. The default is `0`.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Sets whether the button participates in keyboard focus traversal.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Sets whether pressing the button moves focus onto it. The default is `true`.
    ///
    /// A non-focusable button leaves focus wherever it already is. It also
    /// gives up Enter and Space activation, so only use it for a button that a
    /// focused sibling already exposes to the keyboard.
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
        self
    }

    fn resolved_style(&self) -> StyleRefinement {
        crate::state_style::resolve_style(
            &StyleRefinement::default(),
            [
                self.selected.then_some(&self.semantic_styles.selected),
                self.disabled.then_some(&self.semantic_styles.disabled),
            ]
            .into_iter()
            .flatten(),
        )
    }
}

impl Selectable for Button {
    fn selected(self, selected: bool) -> Self {
        Button::selected(self, selected)
    }

    fn is_selected(&self) -> bool {
        self.selected
    }

    /// A popup this button opens is open: selected look, and `aria-expanded` for screen readers.
    fn open(mut self, open: bool) -> Self {
        self.expanded = Some(open);
        self.selected(open)
    }

    fn is_open(&self) -> bool {
        self.expanded.unwrap_or(self.selected)
    }
}

impl Disableable for Button {
    fn disabled(self, disabled: bool) -> Self {
        Button::disabled(self, disabled)
    }
}

/// Semantic styles supported by [`Button`], refined over the theme's look of its visible box.
#[derive(Default)]
pub struct ButtonStyles {
    selected: StyleRefinement,
    disabled: StyleRefinement,
}

impl ButtonStyles {
    /// Refines the visible box when the button is selected.
    pub fn selected(mut self, build: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.selected
            .refine(&build(StateStyle::default()).into_refinement());
        self
    }

    /// Refines the visible box when the button is disabled.
    pub fn disabled(mut self, build: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.disabled
            .refine(&build(StateStyle::default()).into_refinement());
        self
    }
}

impl Styled for Button {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Button {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl InteractiveElement for Button {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for Button {}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
        let (hover, reduce_motion) = (theme.motion.hover.clone(), theme.motion.reduce_motion);
        let metrics = size.control(self.size);
        let disabled = self.disabled;
        let look = look(self.variant, disabled, &colors);
        let rest = background(look, self.selected, false);

        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| ButtonState {
            focus_handle: cx.focus_handle(),
            hovered: false,
            background: Motion::new(rest).with_reduce_motion(reduce_motion),
            target: rest,
        });
        let focus_handle = self
            .provided_focus_handle
            .clone()
            .unwrap_or_else(|| state.read(cx).focus_handle.clone());
        let target = background(look, self.selected, state.read(cx).hovered);
        let background = state.update(cx, |state, cx| {
            state.retarget(target, hover);
            state.background.sample(window, cx)
        });

        let visual_style = self.resolved_style();
        let trigger_without_click = !disabled && self.expanded.is_some() && self.on_click.is_none();
        let on_click = self.on_click;
        let visual = div()
            .id("visual")
            .flex()
            .flex_grow(1.)
            .items_center()
            .justify_center()
            .gap(metrics.gap)
            .h(metrics.height)
            .px(metrics.padding_x)
            .rounded(radius.md)
            .border(size.border_width)
            .border_color(look.border)
            .bg(background)
            .text_color(look.foreground)
            .text_size(metrics.font_size)
            // A neutral line height is geometry, not visual policy: `relative(1.)` makes the text box exactly the
            // font size, so the control's height sets where its label sits.
            .line_height(relative(1.))
            .when(!disabled, |this| {
                this.group_active(GROUP, move |style| style.bg(look.active))
            })
            .children(self.children)
            .refine_style(&visual_style);

        self.base
            .group(GROUP)
            .flex()
            .items_center()
            .justify_center()
            .min_w(size.min_touch_target)
            .min_h(size.min_touch_target)
            .rounded(radius.md)
            .border(size.focus_ring_width)
            .border_color(transparent_black())
            .focus_visible(move |style| style.border_color(colors.ring))
            .when_some(self.role.resolve(|| Role::Button), |this, role| {
                this.role(role)
            })
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .when_some(self.expanded, |this, expanded| this.aria_expanded(expanded))
            // Keep the current focus in the dispatch tree when activation
            // disables this button, so Tab can still leave it in either direction.
            .when(
                self.focusable && (!disabled || focus_handle.is_focused(window)),
                |this| {
                    this.track_focus(
                        &focus_handle
                            .tab_index(self.tab_index)
                            .tab_stop(self.tab_stop && !disabled),
                    )
                },
            )
            .when(disabled, |this| {
                this.on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
            })
            .when(!disabled, |this| {
                this.on_hover({
                    let state = state.clone();
                    move |hovered, window, cx| {
                        state.update(cx, |state, _| state.hovered = *hovered);
                        window.refresh();
                    }
                })
            })
            .when_some(
                (!disabled).then_some(on_click).flatten(),
                |this, on_click| {
                    this.on_click(move |event, window, cx| {
                        on_click(event, window, cx);
                    })
                },
            )
            // A popup trigger with no click handler of its own still offers screen readers Click: GPUI advertises it
            // for elements with a click listener, and answers it with a press at the node's centre, which reaches
            // the popup's own press handler (Popover's). Keyboard and pointer paths are unchanged.
            .when(trigger_without_click, |this| this.on_click(|_, _, _| {}))
            .child(visual)
            .refine_style(&self.style)
            .a11y_disabled(disabled)
    }
}

#[cfg(test)]
pub(crate) mod tests;
