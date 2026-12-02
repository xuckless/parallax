// Adapted from longbridge/gpui-kit crates/base/src/checkbox.rs, switch.rs and radio.rs @ 57db94a. Copyright 2024 -
// 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// The parts the three files repeat word for word (focus handle, tab order, label, disabled semantics, activation,
// semantic styles), gathered once. Added: the touch-target hit area and focus ring of `Button`. From
// crates/component/src/{switch,checkbox,radio}.rs @ 57db94a: `size` (`Sizable`), `label_side` and the right-to-left
// row (`flex_row_dir`, crates/base/src/layout_direction.rs).

//! What check boxes, switches and radios share: one control box that takes focus, Enter and Space, pointer and touch
//! activation, and carries the accessibility node; the widget supplies its role, toggle state and themed indicator.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FocusHandle, HitboxBehavior, Hsla,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point, SharedString,
    Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Toggled, TouchDragEvent,
    TouchDragStart, TouchPhase, Window, canvas, div, prelude::FluentBuilder as _, relative,
    transparent_black,
};

use parallax_motion::{Motion, ReduceMotion, Transition};

use crate::{
    ActiveTheme as _, ColorTokens, ControlSize, LayoutDirection, StyledExt as _,
    a11y_disabled::A11yDisabledExt as _,
    part_style::{PartStyles, Pointer},
};

/// Runs when a toggle is activated (click, tap, Enter, Space).
pub(crate) type ActivateHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A toggle's visible pieces, for [`ToggleStyles::part`]: a check box has `Indicator` (the box), `Mark` (tick or
/// dash) and `Label`; a radio `Indicator` (the circle), `Mark` (the dot) and `Label`; a switch `Indicator` (the
/// track), `Thumb` and `Label`. The control's own box is styled through GPUI's `Styled`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TogglePart {
    Indicator,
    Mark,
    Thumb,
    Label,
}

/// The states a toggle part style applies in. Resolved in this order, disabled last; `Hovered` and `Pressed` follow
/// the pointer over the whole control and land on top while it takes input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToggleStyleState {
    Hovered,
    Pressed,
    /// Focused from the keyboard (focus-visible).
    FocusVisible,
    Checked,
    /// A check box's indeterminate state.
    Mixed,
    Invalid,
    Disabled,
}

/// App styles for a toggle's parts per state, over the theme's look: `.part(TogglePart::Indicator, |s| …)`,
/// `.part_state(TogglePart::Thumb, ToggleStyleState::Checked, |s| …)`.
pub type ToggleStyles = PartStyles<TogglePart, ToggleStyleState>;

/// The group name a toggle's parts follow the pointer by.
const TOGGLE_GROUP: &str = "parallax-toggle";

/// The transitions a toggle runs, each defaulting to the theme's `motion.toggle`: the switch's thumb slide and the
/// check box's and radio's mark appearing. Reduced motion still lands each at once.
#[derive(Clone, Default)]
pub struct ToggleMotion {
    thumb: Option<Transition>,
    check: Option<Transition>,
}

impl ToggleMotion {
    /// The switch thumb's slide between off and on.
    pub fn thumb(mut self, transition: impl Into<Transition>) -> Self {
        self.thumb = Some(transition.into());
        self
    }

    /// The check box's tick or dash and the radio's dot fading in and out.
    pub fn check(mut self, transition: impl Into<Transition>) -> Self {
        self.check = Some(transition.into());
        self
    }
}

/// One render's look of a toggle: its part styles and the states active now.
pub(crate) struct Look {
    styles: ToggleStyles,
    active: Vec<ToggleStyleState>,
    interactive: bool,
    motion: ToggleMotion,
}

impl Look {
    /// `element` styled as `part`.
    pub(crate) fn part<E: StatefulInteractiveElement + Styled>(
        &self,
        part: TogglePart,
        element: E,
    ) -> E {
        let pointer: &[(ToggleStyleState, Pointer)] = if self.interactive {
            &[
                (ToggleStyleState::Hovered, Pointer::Hover),
                (ToggleStyleState::Pressed, Pointer::Press),
            ]
        } else {
            &[]
        };
        self.styles.apply(
            part,
            element,
            &self.active,
            pointer,
            Some(TOGGLE_GROUP.into()),
        )
    }

    /// The thumb's transition: the app's, else the theme's.
    pub(crate) fn thumb_motion(&self, cx: &App) -> Transition {
        self.motion
            .thumb
            .clone()
            .unwrap_or_else(|| cx.theme().motion.toggle.clone())
    }

    /// The mark's transition: the app's, else the theme's.
    pub(crate) fn check_motion(&self, cx: &App) -> Transition {
        self.motion
            .check
            .clone()
            .unwrap_or_else(|| cx.theme().motion.toggle.clone())
    }
}

/// The states active for a toggle `toggled`, in [`ToggleStyleState`] order (the pointer states are GPUI's).
pub(crate) fn active_states(
    toggled: Toggled,
    focus_visible: bool,
    invalid: bool,
    disabled: bool,
) -> Vec<ToggleStyleState> {
    [
        (focus_visible, ToggleStyleState::FocusVisible),
        (toggled == Toggled::True, ToggleStyleState::Checked),
        (toggled == Toggled::Mixed, ToggleStyleState::Mixed),
        (invalid, ToggleStyleState::Invalid),
        (disabled, ToggleStyleState::Disabled),
    ]
    .into_iter()
    .filter_map(|(on, state)| on.then_some(state))
    .collect()
}

/// How far a check box's or radio's mark has faded in (0 hidden, 1 shown), heading for `shown` on the look's
/// check transition.
pub(crate) fn check_progress(
    id: &ElementId,
    shown: bool,
    look: &Look,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let target = if shown { 1. } else { 0. };
    let transition = look.check_motion(cx);
    let reduce_motion = cx.theme().motion.reduce_motion;
    let mark = window.use_keyed_state((id.clone(), "check"), cx, |_, _| {
        ThumbMotion::new(target, reduce_motion)
    });
    mark.update(cx, |mark, cx| {
        mark.sample(target, Some(transition), window, cx)
    })
}

/// What a toggle draws in its mark's place (or in a switch's thumb) instead of the theme's, given its state.
pub(crate) type Slot = Rc<dyn Fn(Toggled) -> AnyElement>;

/// The colour a toggle draws its active parts in (a check box's box, a radio's dot, a slider's fill): the primary
/// role, or the muted text role while disabled.
pub(crate) fn ink(disabled: bool, c: &ColorTokens) -> Hsla {
    if disabled {
        c.muted_foreground
    } else {
        c.primary
    }
}

/// A thumb's position along its travel (0 to 1) as it heads for its value: a switch's thumb, a slider's thumbs.
pub(crate) struct ThumbMotion {
    motion: Motion<f32>,
    target: f32,
}

impl ThumbMotion {
    pub(crate) fn new(at: f32, reduce_motion: ReduceMotion) -> Self {
        Self {
            motion: Motion::new(at).with_reduce_motion(reduce_motion),
            target: at,
        }
    }

    /// Heads for `target`, animated with `transition` or, with none (a drag holds the thumb), at once; returns this
    /// frame's position.
    pub(crate) fn sample(
        &mut self,
        target: f32,
        transition: Option<Transition>,
        window: &mut Window,
        cx: &App,
    ) -> f32 {
        if self.target != target {
            self.target = target;
            match transition {
                Some(transition) => self.motion.to(target, transition),
                None => self.motion.set(target),
            }
        }
        self.motion.sample(window, cx)
    }
}

/// What holds a thumb (a slider's, a switch's), if anything; `G` is what a held thumb carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Hold<G> {
    Idle,
    /// A mouse holds the thumb.
    Pointer(G),
    /// A touch on the control was offered as a drag and the control competes for it, until it travels past the
    /// slop (so a tap stays a tap).
    TouchOffered {
        start_position: Point<Pixels>,
    },
    /// A touch drag won. Every event of one drag carries the same start.
    Touch {
        start_position: Point<Pixels>,
        grip: G,
    },
}

/// What a touch drag event means for a [`Hold`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TouchStep {
    /// The offer at touch down: compete for the drag.
    Offer,
    /// The drag this control competed for won past the slop.
    Win,
    Move,
    End,
    /// Another drag's event, or one this control does not hold.
    Ignore,
}

impl<G> Hold<G> {
    /// What `event` does to this hold: (phase, start, hold) → step, for the drag this hold started only.
    pub(crate) fn touch_step(&self, event: &TouchDragEvent) -> TouchStep {
        let start = event.start_position;
        match (event.phase, event.start, self) {
            (TouchPhase::Started, TouchDragStart::Down, _) => TouchStep::Offer,
            (
                TouchPhase::Started,
                TouchDragStart::PastSlop(_),
                Hold::TouchOffered { start_position },
            ) if *start_position == start => TouchStep::Win,
            (TouchPhase::Moved, _, Hold::Touch { start_position, .. })
                if *start_position == start =>
            {
                TouchStep::Move
            }
            (TouchPhase::Ended | TouchPhase::Cancelled, _, Hold::Touch { start_position, .. })
                if *start_position == start =>
            {
                TouchStep::End
            }
            _ => TouchStep::Ignore,
        }
    }
}

/// A layer over a control that hears GPUI's touch drags (`on_drag` is mouse-only): `on_drag` gets each event and
/// whether this layer is hit.
pub(crate) fn touch_drag_layer(
    on_drag: impl Fn(&TouchDragEvent, bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let on_drag = Rc::new(on_drag);
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let on_drag = on_drag.clone();
            window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                if phase.bubble() {
                    let hit = hitbox.is_hovered(window);
                    on_drag(event, hit, window, cx);
                }
            });
        },
    )
    .absolute()
    .size_full()
}

/// Which side of its indicator a toggle's label (its children) sits on, in the layout direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LabelSide {
    /// Before the indicator: its left in left to right, its right in right to left (a settings row with the switch
    /// at the end).
    Start,
    /// After the indicator, the default.
    #[default]
    End,
}

/// Whether a toggle's row runs reversed on screen (label left of the indicator): the label goes to the start, or
/// the layout runs right to left, but not both.
pub(crate) fn row_reversed(label_side: LabelSide, rtl: bool) -> bool {
    (label_side == LabelSide::Start) != rtl
}

/// What every toggle holds besides its value.
pub(crate) struct ToggleCore {
    pub(crate) id: ElementId,
    pub(crate) base: Stateful<Div>,
    pub(crate) style: StyleRefinement,
    pub(crate) styles: ToggleStyles,
    pub(crate) disabled: bool,
    pub(crate) children: Vec<AnyElement>,
    pub(crate) accessibility_label: Option<SharedString>,
    pub(crate) tab_index: isize,
    pub(crate) tab_stop: bool,
    pub(crate) focus_handle: Option<FocusHandle>,
    pub(crate) size: ControlSize,
    pub(crate) label_side: LabelSide,
    pub(crate) motion: ToggleMotion,
    pub(crate) invalid: bool,
    pub(crate) required: bool,
    pub(crate) slot: Option<Slot>,
}

impl ToggleCore {
    pub(crate) fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            style: StyleRefinement::default(),
            styles: ToggleStyles::default(),
            disabled: false,
            children: Vec::new(),
            accessibility_label: None,
            tab_index: 0,
            tab_stop: true,
            focus_handle: None,
            size: ControlSize::Medium,
            label_side: LabelSide::End,
            motion: ToggleMotion::default(),
            invalid: false,
            required: false,
            slot: None,
        }
    }

    /// This render's look for `toggled`: takes the part styles and motion out of the builder.
    pub(crate) fn look(&mut self, toggled: Toggled, window: &mut Window, cx: &mut App) -> Look {
        let focus_visible =
            self.focus_handle(window, cx).is_focused(window) && window.last_input_was_keyboard();
        Look {
            styles: std::mem::take(&mut self.styles),
            active: active_states(toggled, focus_visible, self.invalid, self.disabled),
            interactive: !self.disabled,
            motion: std::mem::take(&mut self.motion),
        }
    }

    /// The caller's focus handle, or one kept in keyed state.
    pub(crate) fn focus_handle(&self, window: &mut Window, cx: &mut App) -> FocusHandle {
        self.focus_handle.clone().unwrap_or_else(|| {
            window
                .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        })
    }

    /// The control: a box at least the touch-target minimum on each axis holding `indicator` and the children (the
    /// label, so a click on it toggles too), in the order `label_side` and the layout direction give, with
    /// `toggled` on its node. `node` adds the widget's role and other
    /// semantics. Disabled, it takes no activation and keeps a press from reaching its parent.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render(
        self,
        look: &Look,
        toggled: Toggled,
        indicator: Stateful<Div>,
        on_activate: Option<ActivateHandler>,
        node: impl FnOnce(Stateful<Div>) -> Stateful<Div>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let focus_handle = self.focus_handle(window, cx);
        let theme = cx.theme();
        let (colors, size) = (theme.colors, theme.size);
        let metrics = size.control(self.size);
        let reversed = row_reversed(self.label_side, LayoutDirection::global(cx).is_rtl());
        let disabled = self.disabled;
        let label = (!self.children.is_empty()).then(|| {
            look.part(
                TogglePart::Label,
                div()
                    .id("label")
                    .flex()
                    .items_center()
                    .gap(metrics.gap)
                    .children(self.children),
            )
        });

        node(self.base)
            .group(TOGGLE_GROUP)
            .flex()
            .when(reversed, |this| this.flex_row_reverse())
            .items_center()
            .gap(metrics.gap)
            .min_w(size.min_touch_target)
            .min_h(size.min_touch_target)
            .border(size.focus_ring_width)
            .border_color(transparent_black())
            .rounded(theme.radius.md)
            .focus_visible(move |style| style.border_color(colors.ring))
            .text_color(if disabled {
                colors.muted_foreground
            } else {
                colors.foreground
            })
            .text_size(metrics.font_size)
            .line_height(relative(1.))
            .aria_toggled(toggled)
            .aria_invalid(self.invalid)
            .aria_required(self.required)
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            // Keep the current focus in the dispatch tree when activation disables this control, so Tab can still
            // leave in either direction.
            .when(!disabled || focus_handle.is_focused(window), |this| {
                this.track_focus(
                    &focus_handle
                        .tab_index(self.tab_index)
                        .tab_stop(self.tab_stop && !disabled),
                )
            })
            .when(disabled, |this| {
                this.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            })
            .when_some(
                (!disabled).then_some(on_activate).flatten(),
                |this, on_activate| {
                    this.on_click(move |event, window, cx| on_activate(event, window, cx))
                },
            )
            .child(look.part(TogglePart::Indicator, indicator.flex_none()))
            .children(label)
            .refine_style(&self.style)
            .a11y_disabled(disabled)
            .into_any_element()
    }
}

/// The builder methods every toggle shares, on a type with a `core: ToggleCore` field.
macro_rules! toggle_builders {
    ($ty:ty) => {
        impl $ty {
            /// Sets whether pointer, touch and keyboard activation are ignored. A disabled control is skipped by Tab
            /// and reads as disabled.
            pub fn disabled(mut self, disabled: bool) -> Self {
                self.core.disabled = disabled;
                self
            }

            /// Styles the parts per state over the theme's look ([`ToggleStyles`]($crate::ToggleStyles)).
            pub fn styles(
                mut self,
                build: impl FnOnce($crate::ToggleStyles) -> $crate::ToggleStyles,
            ) -> Self {
                self.core.styles = build(self.core.styles);
                self
            }

            /// Sets the transitions it runs over the theme's ([`ToggleMotion`]($crate::ToggleMotion)).
            pub fn motion(
                mut self,
                build: impl FnOnce($crate::ToggleMotion) -> $crate::ToggleMotion,
            ) -> Self {
                self.core.motion = build(self.core.motion);
                self
            }

            /// Marks the value invalid: screen readers hear it, and `ToggleStyleState::Invalid` styles apply.
            pub fn invalid(mut self, invalid: bool) -> Self {
                self.core.invalid = invalid;
                self
            }

            /// Marks the control as one the user must set; screen readers hear it.
            pub fn required(mut self, required: bool) -> Self {
                self.core.required = required;
                self
            }

            /// Draws `slot`'s element instead of the theme's mark (a check box's tick or dash, a radio's dot) or
            /// inside a switch's thumb (an icon), given the toggle's state.
            pub fn slot(
                mut self,
                slot: impl Fn(gpui::Toggled) -> gpui::AnyElement + 'static,
            ) -> Self {
                self.core.slot = Some(std::rc::Rc::new(slot));
                self
            }

            /// Sets the name screen readers read. Set it whenever the control has no text children.
            pub fn accessibility_label(mut self, label: impl Into<gpui::SharedString>) -> Self {
                self.core.accessibility_label = Some(label.into());
                self
            }

            /// Sets the focus traversal index. The default is `0`.
            pub fn tab_index(mut self, tab_index: isize) -> Self {
                self.core.tab_index = tab_index;
                self
            }

            /// Sets whether the control is a Tab stop. The default is `true`.
            pub fn tab_stop(mut self, tab_stop: bool) -> Self {
                self.core.tab_stop = tab_stop;
                self
            }

            /// Sets the size: the indicator (`size.toggle`) and the label (`size.control`). The default is medium.
            pub fn size(mut self, size: $crate::ControlSize) -> Self {
                self.core.size = size;
                self
            }

            /// Sets which side of the indicator the label sits on. The default is after it
            /// ([`LabelSide::End`]($crate::LabelSide::End)).
            pub fn label_side(mut self, label_side: $crate::LabelSide) -> Self {
                self.core.label_side = label_side;
                self
            }

            /// Uses a caller-owned focus handle instead of one kept in keyed state.
            pub fn track_focus(mut self, focus_handle: &gpui::FocusHandle) -> Self {
                self.core.focus_handle = Some(focus_handle.clone());
                self
            }
        }

        impl $crate::Disableable for $ty {
            fn disabled(self, disabled: bool) -> Self {
                <$ty>::disabled(self, disabled)
            }
        }

        impl gpui::Styled for $ty {
            fn style(&mut self) -> &mut gpui::StyleRefinement {
                &mut self.core.style
            }
        }

        impl gpui::ParentElement for $ty {
            fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
                self.core.children.extend(elements);
            }
        }

        impl gpui::InteractiveElement for $ty {
            fn interactivity(&mut self) -> &mut gpui::Interactivity {
                self.core.base.interactivity()
            }
        }

        impl gpui::StatefulInteractiveElement for $ty {}
    };
}

pub(crate) use toggle_builders;

#[cfg(test)]
pub(crate) mod tests;
