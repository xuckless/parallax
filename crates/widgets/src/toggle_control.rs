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
    InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point, Refineable as _,
    SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Toggled,
    TouchDragEvent, TouchDragStart, TouchPhase, Window, canvas, div, prelude::FluentBuilder as _,
    relative, transparent_black,
};

use parallax_motion::{Motion, ReduceMotion, Transition};

use crate::{
    ActiveTheme as _, ColorTokens, ControlSize, LayoutDirection, StateStyle, StyledExt as _,
    a11y_disabled::A11yDisabledExt as _,
};

/// Runs when a toggle is activated (click, tap, Enter, Space).
pub(crate) type ActivateHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// App styles refined over a toggle's indicator per state, over the theme's look: value state first, then disabled.
#[derive(Default)]
pub struct ToggleStyles {
    checked: StyleRefinement,
    mixed: StyleRefinement,
    disabled: StyleRefinement,
}

impl ToggleStyles {
    /// Refines the indicator while checked (on).
    pub fn checked(mut self, build: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.checked
            .refine(&build(StateStyle::default()).into_refinement());
        self
    }

    /// Refines a check box's indicator while indeterminate.
    pub fn mixed(mut self, build: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.mixed
            .refine(&build(StateStyle::default()).into_refinement());
        self
    }

    /// Refines the indicator while disabled; wins over the value states.
    pub fn disabled(mut self, build: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.disabled
            .refine(&build(StateStyle::default()).into_refinement());
        self
    }

    /// The refinement for `toggled` and `disabled`, in the shared order (`state_style::resolve_style`).
    pub(crate) fn resolve(&self, toggled: Toggled, disabled: bool) -> StyleRefinement {
        let value = match toggled {
            Toggled::False => None,
            Toggled::True => Some(&self.checked),
            Toggled::Mixed => Some(&self.mixed),
        };
        crate::state_style::resolve_style(
            &StyleRefinement::default(),
            [value, disabled.then_some(&self.disabled)]
                .into_iter()
                .flatten(),
        )
    }
}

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
    pub(crate) fn render(
        self,
        toggled: Toggled,
        indicator: Div,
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
        let indicator_style = self.styles.resolve(toggled, disabled);

        node(self.base)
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
            .child(indicator.flex_none().refine_style(&indicator_style))
            .children(self.children)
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

            /// Refines the indicator's style per state, over the theme's look.
            pub fn styles(
                mut self,
                build: impl FnOnce($crate::ToggleStyles) -> $crate::ToggleStyles,
            ) -> Self {
                self.core.styles = build(self.core.styles);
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
