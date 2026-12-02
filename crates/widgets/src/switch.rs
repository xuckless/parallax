// Ported from longbridge/gpui-kit crates/base/src/switch.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Dropped: `SwitchTrack`, `SwitchThumb` and their style structs (the theme draws track and thumb; `ToggleStyles`
// refines the track), the test-support observation. Added: themed track and thumb, the thumb sliding on the theme's
// `motion.toggle` (at once under reduced motion), touch-target hit area.

//! A switch: on or off, controlled by the app, its thumb sliding between the two.

use gpui::{
    App, ClickEvent, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role,
    StatefulInteractiveElement as _, Styled as _, Toggled, Window, div,
};

use crate::{
    ActiveTheme as _,
    toggle_control::{ActivateHandler, ThumbMotion, ToggleCore, toggle_builders},
};

type ChangeHandler = std::rc::Rc<dyn Fn(bool, &ClickEvent, &mut Window, &mut App)>;

/// A switch that owns focus, Space and Enter, pointer and touch activation, accessibility and its themed look.
///
/// The value is the app's: activation reports the next one through [`Switch::on_change`], and the app renders it
/// back through [`Switch::checked`]. Children (its label) sit after the track and toggle it too.
#[derive(IntoElement)]
pub struct Switch {
    core: ToggleCore,
    checked: bool,
    on_change: Option<ChangeHandler>,
}

toggle_builders!(Switch);

/// Where a switch's thumb rests: 0 off, 1 on.
fn thumb_target(checked: bool) -> f32 {
    if checked { 1. } else { 0. }
}

impl Switch {
    /// An off switch.
    pub fn new(id: impl Into<gpui::ElementId>) -> Self {
        Self {
            core: ToggleCore::new(id),
            checked: false,
            on_change: None,
        }
    }

    /// Sets the value.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Handles an activation with the next value.
    pub fn on_change(
        mut self,
        handler: impl Fn(bool, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(std::rc::Rc::new(handler));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (colors, t, radius) = (theme.colors, theme.size.toggles, theme.radius.full);
        let (transition, reduce_motion) = (theme.motion.toggle.clone(), theme.motion.reduce_motion);
        let (checked, disabled) = (self.checked, self.core.disabled);
        let target = thumb_target(checked);

        let thumb = window.use_keyed_state((self.core.id.clone(), "thumb"), cx, |_, _| {
            ThumbMotion::new(target, reduce_motion)
        });
        let position = thumb.update(cx, |thumb, cx| {
            thumb.sample(target, Some(transition), window, cx)
        });

        // (checked, disabled) → track colour; the thumb is always the background.
        let track = match (checked, disabled) {
            (true, false) => colors.primary,
            (false, false) => colors.input,
            (true, true) => colors.muted_foreground,
            (false, true) => colors.muted,
        };
        let thumb_size = t.switch_height - t.switch_inset * 2.;
        let travel = t.switch_width - t.switch_height;
        let indicator = div()
            .relative()
            .w(t.switch_width)
            .h(t.switch_height)
            .rounded(radius)
            .bg(track)
            .child(
                div()
                    .debug_selector(|| "switch-thumb".into())
                    .absolute()
                    .top(t.switch_inset)
                    .left(t.switch_inset + travel * position)
                    .size(thumb_size)
                    .rounded(radius)
                    .bg(colors.background),
            );

        let on_activate = self.on_change.map(|on_change| {
            std::rc::Rc::new(
                move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                    on_change(!checked, event, window, cx)
                },
            ) as ActivateHandler
        });
        let toggled = if checked {
            Toggled::True
        } else {
            Toggled::False
        };
        self.core.render(
            toggled,
            indicator,
            on_activate,
            |node| node.role(Role::Switch),
            window,
            cx,
        )
    }
}

#[cfg(test)]
mod tests;
