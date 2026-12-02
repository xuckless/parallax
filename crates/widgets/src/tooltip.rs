// Ported from longbridge/gpui-kit crates/base/src/tooltip.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Also ports the trigger side of crates/component/src/tooltip.rs (`ManagedTooltipExt`) and the tooltip part of
// crates/component/src/root.rs (`WindowState`: the overlay per window, a press keeps the tooltip away).
// Changed: the overlay's flags (`content`, `had_recent_tooltip`, `is_switching`, two tasks, an epoch) are one `Phase`
// enum, and dropping a phase's timer cancels it; the delays are theme tokens, not a `TooltipDefaults` global; the
// overlay is a `RootPlugin`. Touch is decided by the pointer, not the OS (`is_mobile`): a tap's synthesized hover never
// shows a tooltip, a long press does. Added: keyboard focus shows it, Escape hides it, the trigger is described by
// its text, the look comes from the theme, it fades in with `motion.open`.
// Dropped: the app-supplied renderer and its `TooltipTransition` (the look is the theme's), the placeholder that held
// GPUI's native tooltip slot (Parallax widgets never use `.tooltip()`), rich tooltip content (text only).

//! Tooltips: a short text that describes a trigger, shown after the pointer or keyboard focus rests on it, or at
//! once on a long press. See docs/widgets-tooltip.md.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    AnyElement, App, Bounds, Context, ElementId, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, LongPressEvent, MouseButton, ParentElement as _, Pixels, PointerDevice, Render,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled as _, Subscription, Task,
    TouchPhase, Window, canvas, deferred, div, prelude::FluentBuilder as _,
};
use parallax_motion::Motion;

use crate::{ActiveTheme as _, Placement, Positioner, Root, RootPlugin};

/// Deferred paint priority of the tooltip: above popups and dialogs.
pub const TOOLTIP_PRIORITY: usize = 200;

pub(crate) fn init(cx: &mut App) {
    Root::register_plugin(cx, TooltipLayer::new);
}

/// What a trigger asks the window's tooltip layer to show.
#[derive(Clone, Debug, PartialEq)]
struct TooltipRequest {
    /// The trigger's keyed state: who may hide this request.
    trigger: gpui::EntityId,
    text: SharedString,
    accessibility_id: Option<SharedString>,
    trigger_bounds: Bounds<Pixels>,
    placement: Placement,
}

/// The tooltip layer's lifecycle. Each phase owns the timer that ends it; replacing the phase drops (cancels) it.
enum Phase {
    /// Nothing shown and none shown recently: the next request waits for the show delay.
    Idle,
    /// A request waits for its show delay.
    Waiting {
        request: TooltipRequest,
        _show: Task<()>,
    },
    /// Shown until its trigger lets go.
    Shown { request: TooltipRequest },
    /// Still shown after its trigger let go, until the timer hides it. A request now switches at once.
    Lingering {
        request: TooltipRequest,
        _hide: Task<()>,
    },
}

impl Phase {
    fn request(&self) -> Option<&TooltipRequest> {
        match self {
            Phase::Idle => None,
            Phase::Waiting { request, .. }
            | Phase::Shown { request }
            | Phase::Lingering { request, .. } => Some(request),
        }
    }

    fn shown(&self) -> Option<&TooltipRequest> {
        match self {
            Phase::Shown { request } | Phase::Lingering { request, .. } => Some(request),
            Phase::Idle | Phase::Waiting { .. } => None,
        }
    }
}

/// The window's tooltip: one at a time, mounted by [`Root`] above the content. Triggers reach it through
/// [`Tooltip`].
pub struct TooltipLayer {
    phase: Phase,
    /// The fade in, 0 to 1, restarted whenever a tooltip appears from nothing.
    reveal: Motion<f32>,
    _escape: Subscription,
}

impl TooltipLayer {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Escape hides a shown tooltip wherever focus is (WAI-ARIA tooltip), and only the tooltip: it is taken
        // before any key binding sees it.
        let (layer, this_window) = (cx.weak_entity(), window.window_handle());
        let escape = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != this_window || event.keystroke.key != "escape" {
                return;
            }
            let hid = layer.update(cx, |layer, cx| {
                let shown = layer.phase.shown().is_some();
                layer.dismiss(cx);
                shown
            });
            if hid.unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        Self {
            phase: Phase::Idle,
            reveal: Motion::new(0.).with_reduce_motion(cx.theme().motion.reduce_motion),
            _escape: escape,
        }
    }

    /// The text shown now, if any.
    pub fn shown_text(&self) -> Option<SharedString> {
        self.phase.shown().map(|request| request.text.clone())
    }

    pub(crate) fn layer(window: &Window, cx: &App) -> Option<Entity<Self>> {
        Root::read(window, cx).ok()?.plugin::<Self>()
    }

    /// A trigger asks for its tooltip: at once while one shows (a switch) or with no delay, else after `delay`.
    fn show(
        &mut self,
        request: TooltipRequest,
        delay: Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let showing = self.phase.shown().is_some();
        if showing || delay.is_zero() {
            if !showing {
                self.appear(cx);
            }
            self.phase = Phase::Shown { request };
        } else {
            let show = cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(delay).await;
                _ = this.update(cx, |this, cx| {
                    if let Phase::Waiting { request, .. } = &this.phase {
                        let request = request.clone();
                        this.appear(cx);
                        this.phase = Phase::Shown { request };
                        cx.notify();
                    }
                });
            });
            self.phase = Phase::Waiting {
                request,
                _show: show,
            };
        }
        cx.notify();
    }

    /// The trigger let go (pointer left, focus left, finger lifted): a waiting request is dropped, a shown one stays
    /// for `linger`. Another trigger's request is left alone: hover leave and enter arrive in either order.
    fn leave(
        &mut self,
        trigger: gpui::EntityId,
        linger: Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .phase
            .request()
            .is_none_or(|request| request.trigger != trigger)
        {
            return;
        }
        self.phase = match std::mem::replace(&mut self.phase, Phase::Idle) {
            Phase::Shown { request } | Phase::Lingering { request, .. } => {
                let hide = cx.spawn_in(window, async move |this, cx| {
                    cx.background_executor().timer(linger).await;
                    _ = this.update(cx, |this, cx| {
                        if matches!(this.phase, Phase::Lingering { .. }) {
                            this.phase = Phase::Idle;
                            cx.notify();
                        }
                    });
                });
                Phase::Lingering {
                    request,
                    _hide: hide,
                }
            }
            Phase::Idle | Phase::Waiting { .. } => Phase::Idle,
        };
        cx.notify();
    }

    /// Hides at once and forgets the recent tooltip (Escape, a press).
    pub fn dismiss(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.phase, Phase::Idle) {
            self.phase = Phase::Idle;
            cx.notify();
        }
    }

    fn appear(&mut self, cx: &mut Context<Self>) {
        self.reveal.set(0.);
        self.reveal.to(1., cx.theme().motion.open.clone());
    }
}

impl RootPlugin for TooltipLayer {
    fn has_open_layers(&self, _: &App) -> bool {
        self.phase.shown().is_some()
    }
}

impl Render for TooltipLayer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(request) = self.phase.shown().cloned() else {
            return div().into_any_element();
        };
        let reveal = self.reveal.sample(window, cx);
        let theme = cx.theme();
        let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
        let metrics = size.control(crate::ControlSize::Small);
        let (surface, shadow) = (theme.material.surface.fill(), theme.shadow.sm.clone());
        deferred(
            div().child(
                Positioner::side(request.trigger_bounds)
                    .placement(request.placement)
                    .offset(size.overlay_offset)
                    .margin(size.overlay_margin)
                    .child(
                        div()
                            .id("tooltip")
                            .debug_selector(|| "tooltip".into())
                            .role(Role::Tooltip)
                            .when_some(request.accessibility_id.clone(), |this, id| {
                                this.accessibility_id(id)
                            })
                            .aria_label(request.text.clone())
                            .opacity(reveal)
                            .bg(surface)
                            .text_color(colors.surface_foreground)
                            .text_size(metrics.font_size)
                            .border(size.border_width)
                            .border_color(colors.border)
                            .rounded(radius.md)
                            .shadow(shadow)
                            .px(metrics.padding_x)
                            .py(metrics.gap)
                            .child(request.text),
                    ),
            ),
        )
        .with_priority(TOOLTIP_PRIORITY)
        .into_any_element()
    }
}

/// What a trigger's handlers read: refreshed every render, so the latest text and bounds are sent.
struct TriggerInfo {
    text: SharedString,
    accessibility_id: Option<SharedString>,
    placement: Placement,
    bounds: Bounds<Pixels>,
    /// A press hid the tooltip; it stays away until the pointer leaves the trigger.
    pressed: bool,
}

/// A trigger's state across frames: its focus scope and the subscriptions that show the tooltip on keyboard focus.
struct TriggerState {
    focus: FocusHandle,
    info: Rc<RefCell<TriggerInfo>>,
    _focus: [Subscription; 2],
}

impl TriggerState {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle().tab_stop(false);
        let info = Rc::new(RefCell::new(TriggerInfo {
            text: SharedString::default(),
            accessibility_id: None,
            placement: Placement::Top,
            bounds: Bounds::default(),
            pressed: false,
        }));
        let trigger = cx.entity_id();
        let focus_in = window.on_focus_in(&focus, cx, {
            let info = info.clone();
            move |window, cx| {
                // Keyboard focus only (focus-visible): a click focuses its button too, and must not show it.
                if window.last_input_was_keyboard() {
                    let delay = cx.theme().motion.tooltip_show_delay;
                    request_show(trigger, &info, delay, window, cx);
                }
            }
        });
        let focus_out = window.on_focus_out(&focus, cx, move |_, window, cx| {
            let linger = cx.theme().motion.tooltip_grace_period;
            request_leave(trigger, linger, window, cx);
        });
        Self {
            focus,
            info,
            _focus: [focus_in, focus_out],
        }
    }
}

fn request_show(
    trigger: gpui::EntityId,
    info: &RefCell<TriggerInfo>,
    delay: Duration,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(layer) = TooltipLayer::layer(window, cx) else {
        return;
    };
    let request = {
        let info = info.borrow();
        TooltipRequest {
            trigger,
            text: info.text.clone(),
            accessibility_id: info.accessibility_id.clone(),
            trigger_bounds: info.bounds,
            placement: info.placement,
        }
    };
    layer.update(cx, |layer, cx| layer.show(request, delay, window, cx));
}

fn request_leave(trigger: gpui::EntityId, linger: Duration, window: &mut Window, cx: &mut App) {
    if let Some(layer) = TooltipLayer::layer(window, cx) {
        layer.update(cx, |layer, cx| layer.leave(trigger, linger, window, cx));
    }
}

/// Whether the pointer event being dispatched was made from a touch (a tap's hover and press). Outside a pointer
/// dispatch (a hover GPUI recomputes after a frame) the last input decides.
fn from_touch(window: &Window) -> bool {
    window
        .pointer_source()
        .map_or(window.last_input_was_touch(), |source| {
            source.device != PointerDevice::Mouse
        })
}

/// A tooltip on a trigger.
///
/// ```ignore
/// Tooltip::new("save-tip", "Save the file").trigger(Button::new("save").child("Save"))
/// ```
///
/// | Input | Result |
/// |---|---|
/// | Pointer rests on the trigger | Shows after `motion.tooltip_show_delay`; leaving keeps it `tooltip_grace_period`, and a trigger entered meanwhile switches at once |
/// | Keyboard focus moves onto it | Shows after the same delay; focus leaving hides it |
/// | Long press (touch) | Shows at once; stays `tooltip_touch_duration` after the finger lifts. A tap never shows it |
/// | Escape, a press on the trigger | Hides it |
/// | Screen reader | The trigger is described by the text (`aria_description`); the tooltip is a `Tooltip` node |
///
/// The window's root view must be a [`Root`]; without one only the description is set.
#[derive(IntoElement)]
pub struct Tooltip {
    id: ElementId,
    text: SharedString,
    accessibility_id: Option<SharedString>,
    placement: Placement,
    trigger: Option<AnyElement>,
}

impl Tooltip {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            accessibility_id: None,
            placement: Placement::Top,
            trigger: None,
        }
    }

    /// The side the tooltip prefers; it flips when it does not fit. `Top` by default.
    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    /// The identifier accessibility clients and UI tests see for the tooltip's node.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    /// The element the tooltip describes. Its accessibility description becomes the text.
    pub fn trigger(mut self, trigger: impl StatefulInteractiveElement + IntoElement) -> Self {
        self.trigger = Some(
            trigger
                .aria_description(self.text.clone())
                .into_any_element(),
        );
        self
    }
}

impl RenderOnce for Tooltip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, TriggerState::new);
        let trigger = state.entity_id();
        let (focus, info) = {
            let state = state.read(cx);
            (state.focus.clone(), state.info.clone())
        };
        {
            let mut info = info.borrow_mut();
            info.text = self.text;
            info.accessibility_id = self.accessibility_id;
            info.placement = self.placement;
        }
        div()
            .id(self.id)
            .track_focus(&focus)
            .on_hover({
                let info = info.clone();
                move |hovered, window, cx| {
                    if from_touch(window) {
                        return;
                    }
                    let motion = &cx.theme().motion;
                    let (delay, linger) = (motion.tooltip_show_delay, motion.tooltip_grace_period);
                    if !*hovered {
                        info.borrow_mut().pressed = false;
                        request_leave(trigger, linger, window, cx);
                    } else if !info.borrow().pressed {
                        request_show(trigger, &info, delay, window, cx);
                    }
                }
            })
            .on_mouse_down(MouseButton::Left, {
                let info = info.clone();
                move |_, window, cx| {
                    // A finger's synthesized press: the long press that showed the tooltip lifting.
                    if from_touch(window) {
                        return;
                    }
                    info.borrow_mut().pressed = true;
                    if let Some(layer) = TooltipLayer::layer(window, cx) {
                        layer.update(cx, |layer, cx| layer.dismiss(cx));
                    }
                }
            })
            .children(self.trigger)
            .child(
                canvas(
                    {
                        let info = info.clone();
                        move |bounds, _, _| info.borrow_mut().bounds = bounds
                    },
                    move |bounds, _, window, _| {
                        let info = info.clone();
                        window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
                            if !phase.bubble() || !bounds.contains(&event.start_position) {
                                return;
                            }
                            match event.phase {
                                // Claim the press (GPUI then sends its end here, and no tap follows), unless
                                // something inside claimed it first, a context menu say.
                                TouchPhase::Started if !window.default_prevented() => {
                                    window.prevent_default();
                                    request_show(trigger, &info, Duration::ZERO, window, cx)
                                }
                                TouchPhase::Started => {}
                                TouchPhase::Ended | TouchPhase::Cancelled => {
                                    let linger = cx.theme().motion.tooltip_touch_duration;
                                    request_leave(trigger, linger, window, cx);
                                }
                                TouchPhase::Moved => {}
                            }
                        });
                    },
                )
                .absolute()
                .size_full()
                .top_0()
                .left_0(),
            )
    }
}

#[cfg(test)]
mod tests;
