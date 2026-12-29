// Ported from longbridge/gpui-kit crates/base/src/checkbox.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Dropped: `CheckboxIndicator` and `CheckboxStyles` (the theme draws the indicator; `TogglePart` styles refine it), the
// test-support observation. Changed: a disabled check box keeps a press from its parent, the one rule of every
// control here (Button, Switch). Added: themed box, tick and dash, touch-target hit area.

//! A check box: checked, unchecked or mixed (indeterminate), controlled by the app.

use gpui::{
    App, ClickEvent, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role,
    StatefulInteractiveElement as _, Styled as _, Toggled, Window, canvas, div, point,
    prelude::FluentBuilder as _, px,
};

use crate::{
    ActiveTheme as _, CheckDraw, RoleOverride, StyledExt as _,
    toggle_control::{ToggleCore, TogglePart, check_progress, ink, toggle_builders},
};

type ChangeHandler = std::rc::Rc<dyn Fn(CheckboxState, &ClickEvent, &mut Window, &mut App)>;

/// A check box's value.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CheckboxState {
    /// Not checked.
    #[default]
    Unchecked,
    /// Checked.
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

/// The tick's corners as fractions of the mark box, start to end.
const TICK: [(f32, f32); 3] = [(0., 0.5), (0.4, 0.875), (1., 0.125)];

/// How much further the tick's ink reaches past its lowest corner (a mitre, 0.73 of the stroke) than past its highest
/// (a cut end, 0.31), halved: the lift that centres it, over the stroke.
const TICK_LIFT: f32 = 0.21;

/// G6: (the fill's opacity, how much of the tick is drawn) while the check has faded in by `shown`. Today both follow
/// `shown`'s fade as one opacity; drawing in, the fill fills over the first half and the tick draws over the second.
fn draw_in(shown: f32, tokens: CheckDraw) -> (f32, f32) {
    match tokens.draw_in {
        false => (shown, 1.),
        true => ((shown * 2.).min(1.), ((shown - 0.5) * 2.).clamp(0., 1.)),
    }
}

/// The corners of [`TICK`] up to `progress` of its length, the last one cut short; fewer than two when nothing shows.
fn tick_points(progress: f32) -> Vec<(f32, f32)> {
    let length = |a: (f32, f32), b: (f32, f32)| ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let total: f32 = TICK.windows(2).map(|w| length(w[0], w[1])).sum();
    let mut left = total * progress.clamp(0., 1.);
    let mut points = vec![TICK[0]];
    for w in TICK.windows(2) {
        let segment = length(w[0], w[1]);
        if left <= 0. {
            break;
        }
        // A corner reached is exact, whatever the rounding of the running length.
        let t = left / segment;
        points.push(match t >= 1. - 1e-4 {
            true => w[1],
            false => (
                w[0].0 + (w[1].0 - w[0].0) * t,
                w[0].1 + (w[1].1 - w[0].1) * t,
            ),
        });
        left -= segment;
    }
    points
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
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state;
        let toggled = state.toggled();
        let look = self.core.look(toggled, |s| &s.checkbox, window, cx);
        let filled = state != CheckboxState::Unchecked;
        // The mark that fades out after an uncheck is the one last shown.
        let last = window.use_keyed_state((self.core.id.clone(), "mark"), cx, |_, _| state);
        let shown_mark = match state {
            CheckboxState::Unchecked => *last.read(cx),
            CheckboxState::Checked | CheckboxState::Indeterminate => {
                last.update(cx, |last, _| *last = state);
                state
            }
        };
        let shown = check_progress(&self.core.id, filled, &look, window, cx);

        let theme = cx.theme();
        let (colors, toggles) = (theme.colors, theme.size.toggle(self.core.size));
        let (radius, shape, border) =
            (theme.radius.sm, theme.radius.shape, theme.size.border_width);
        let disabled = self.core.disabled;
        let ink = ink(disabled, &colors);
        let mark_color = colors.primary_foreground;
        let (mark, stroke) = (toggles.mark, toggles.mark_stroke);
        let (fade, drawn) = draw_in(shown, theme.parts.check);

        let themed_mark = match shown_mark {
            CheckboxState::Indeterminate => div().w(mark).h(stroke).bg(mark_color),
            // A drawn tick, not a ✓ glyph: the web's embedded fonts have none.
            CheckboxState::Checked | CheckboxState::Unchecked => div().size(mark).child({
                let lift = match theme.parts.centre_ink {
                    true => stroke * TICK_LIFT,
                    false => px(0.),
                };
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let points = tick_points(drawn);
                        crate::part_draw::stroke_polyline(
                            window,
                            bounds - point(px(0.), lift),
                            &points,
                            false,
                            stroke,
                            mark_color,
                        );
                    },
                )
                .size_full()
            }),
        };
        let mark = match &self.core.slot {
            Some(slot) => div().id("mark").child(slot(shown_mark.toggled())),
            None => themed_mark
                .id("mark")
                .debug_selector(|| "checkbox-mark".into()),
        };
        let indicator = div()
            .id("indicator")
            .debug_selector(|| "checkbox-indicator".into())
            .relative()
            .size(toggles.indicator)
            .corners(radius, shape)
            .border(border)
            .border_color(ink)
            // The fill and its mark fade in and out together on the check motion.
            .when(shown > 0., |this| {
                this.child(
                    // Over the border too: a fill inside it with the box's own radius leaves light pixels in the corners.
                    div()
                        .absolute()
                        .inset(-border)
                        .flex()
                        .items_center()
                        .justify_center()
                        .corners(radius, shape)
                        .bg(ink)
                        .opacity(fade)
                        .child(look.part(TogglePart::Mark, mark)),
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
            &look,
            toggled,
            indicator,
            on_activate,
            |node| node.when_some(role, |node, role| node.role(role)),
            window,
            cx,
        )
    }
}

pub mod elastic; // the generic one: the owner's baseline, every number a derived field

#[cfg(test)]
mod tests;
