// Ported from longbridge/gpui-kit crates/base/src/checkbox.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Dropped: `CheckboxIndicator` and `CheckboxStyles` (the theme draws the indicator; `ToggleStyles` refines it), the
// test-support observation. Changed: a disabled check box keeps a press from its parent, the one rule of every
// control here (Button, Switch). Added: themed box, tick and dash, touch-target hit area.

//! A check box: checked, unchecked or mixed (indeterminate), controlled by the app.

use gpui::{
    App, ClickEvent, IntoElement, ParentElement as _, PathBuilder, RenderOnce, Role,
    StatefulInteractiveElement as _, Styled as _, Toggled, Window, canvas, div, point,
    prelude::FluentBuilder as _,
};

use crate::{
    ActiveTheme as _, RoleOverride,
    toggle_control::{ToggleCore, ink, toggle_builders},
};

type ChangeHandler = std::rc::Rc<dyn Fn(CheckboxState, &ClickEvent, &mut Window, &mut App)>;

/// A check box's value.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CheckboxState {
    #[default]
    Unchecked,
    Checked,
    /// Mixed: some of what it stands for is checked (a "select all" over a partial selection).
    Indeterminate,
}

impl CheckboxState {
    /// The state screen readers hear.
    fn toggled(self) -> Toggled {
        match self {
            Self::Unchecked => Toggled::False,
            Self::Checked => Toggled::True,
            Self::Indeterminate => Toggled::Mixed,
        }
    }

    /// The state an activation asks for: a mixed box becomes checked.
    pub fn activated(self) -> Self {
        match self {
            Self::Unchecked | Self::Indeterminate => Self::Checked,
            Self::Checked => Self::Unchecked,
        }
    }
}

/// A check box that owns focus, Space and Enter, pointer and touch activation, accessibility and its themed look.
///
/// The value is the app's: activation reports the next one through [`Checkbox::on_change`], and the app renders it
/// back through [`Checkbox::state`]. Children (its label) sit after the box and toggle it too.
#[derive(IntoElement)]
pub struct Checkbox {
    core: ToggleCore,
    state: CheckboxState,
    on_change: Option<ChangeHandler>,
    role: RoleOverride,
}

toggle_builders!(Checkbox);

impl Checkbox {
    /// An unchecked check box.
    pub fn new(id: impl Into<gpui::ElementId>) -> Self {
        Self {
            core: ToggleCore::new(id),
            state: CheckboxState::Unchecked,
            on_change: None,
            role: RoleOverride::Implicit,
        }
    }

    /// Overrides the accessibility role. The default is [`Role::CheckBox`].
    pub fn role(mut self, role: impl Into<RoleOverride>) -> Self {
        self.role = role.into();
        self
    }

    /// Sets the value.
    pub fn state(mut self, state: CheckboxState) -> Self {
        self.state = state;
        self
    }

    /// Sets checked or unchecked, clearing any mixed state.
    pub fn checked(self, checked: bool) -> Self {
        self.state(if checked {
            CheckboxState::Checked
        } else {
            CheckboxState::Unchecked
        })
    }

    /// Sets or clears the mixed state; clearing it leaves the box unchecked.
    pub fn indeterminate(self, indeterminate: bool) -> Self {
        match (indeterminate, self.state) {
            (true, _) => self.state(CheckboxState::Indeterminate),
            (false, CheckboxState::Indeterminate) => self.state(CheckboxState::Unchecked),
            (false, _) => self,
        }
    }

    /// Handles an activation with the next state; the [`ClickEvent`] carries its modifiers.
    pub fn on_change(
        mut self,
        handler: impl Fn(CheckboxState, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(std::rc::Rc::new(handler));
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (colors, toggles) = (theme.colors, theme.size.toggle(self.core.size));
        let (radius, border) = (theme.radius.sm, theme.size.border_width);
        let disabled = self.core.disabled;
        let state = self.state;
        let ink = ink(disabled, &colors);
        let filled = state != CheckboxState::Unchecked;
        let mark_color = colors.primary_foreground;
        let (mark, stroke) = (toggles.mark, toggles.mark_stroke);

        let indicator = div()
            .size(toggles.indicator)
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius)
            .border(border)
            .border_color(ink)
            .when(filled, |this| this.bg(ink))
            .when(state == CheckboxState::Indeterminate, |this| {
                this.child(div().w(mark).h(stroke).bg(mark_color))
            })
            // A drawn tick, not a ✓ glyph: the web's embedded fonts have none.
            .when(state == CheckboxState::Checked, |this| {
                this.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            let at = |x: f32, y: f32| {
                                point(
                                    bounds.origin.x + bounds.size.width * x,
                                    bounds.origin.y + bounds.size.height * y,
                                )
                            };
                            let mut tick = PathBuilder::stroke(stroke);
                            tick.move_to(at(0., 0.5));
                            tick.line_to(at(0.4, 0.875));
                            tick.line_to(at(1., 0.125));
                            if let Ok(path) = tick.build() {
                                window.paint_path(path, mark_color);
                            }
                        },
                    )
                    .size(mark),
                )
            });

        let next = state.activated();
        let on_activate = self.on_change.map(|on_change| {
            std::rc::Rc::new(
                move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                    on_change(next, event, window, cx)
                },
            ) as crate::toggle_control::ActivateHandler
        });
        let role = self.role.resolve(|| Role::CheckBox);
        self.core.render(
            state.toggled(),
            indicator,
            on_activate,
            |node| node.when_some(role, |node, role| node.role(role)),
            window,
            cx,
        )
    }
}

#[cfg(test)]
mod tests;
