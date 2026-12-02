//! gpui-base's button tests, one per source test (named after it), plus the theme's look, the touch target, touch
//! activation and the accessibility tree.

use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{
    AppContext as _, ClickEvent, Context, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers,
    PointerDevice, Render, TestAppContext, TouchEvent, TouchId, TouchPhase, VisualTestContext,
    accesskit::{Action, Role},
    point, px,
};

use super::*;
use crate::{Root, test_support::init_with_theme};

struct ButtonHarness {
    disabled: bool,
    button_clicks: Rc<Cell<usize>>,
    parent_clicks: Rc<Cell<usize>>,
    keyboard_events: Rc<Cell<usize>>,
}

impl Render for ButtonHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let button_clicks = self.button_clicks.clone();
        let keyboard_events = self.keyboard_events.clone();
        let parent_clicks = self.parent_clicks.clone();

        div()
            .id("button-parent")
            .tab_group()
            .size(px(100.))
            .on_click(move |_, _, _| parent_clicks.set(parent_clicks.get() + 1))
            .child(
                Button::new("button")
                    .disabled(self.disabled)
                    .size_full()
                    .on_click(move |event, _, _| {
                        button_clicks.set(button_clicks.get() + 1);
                        if matches!(event, ClickEvent::Keyboard(_)) {
                            keyboard_events.set(keyboard_events.get() + 1);
                        }
                    }),
            )
    }
}

type Counters = (Rc<Cell<usize>>, Rc<Cell<usize>>, Rc<Cell<usize>>);

fn harness(cx: &mut TestAppContext, disabled: bool) -> (&mut VisualTestContext, Counters) {
    cx.update(init_with_theme);
    let counters: Counters = Default::default();
    let (_, cx) = cx.add_window_view({
        let (button_clicks, parent_clicks, keyboard_events) = counters.clone();
        move |_, _| ButtonHarness {
            disabled,
            button_clicks,
            parent_clicks,
            keyboard_events,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, counters)
}

/// A key pressed and released: GPUI's keyboard click fires on the release.
pub(crate) fn press(cx: &mut VisualTestContext, key: &str) {
    let keystroke = cx.update(|_, cx| {
        Keystroke::parse_with_os(key, cx.platform_info().os).expect("a valid keystroke")
    });
    cx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(KeyUpEvent { keystroke });
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

pub(crate) fn touch(
    cx: &mut VisualTestContext,
    phase: TouchPhase,
    position: gpui::Point<gpui::Pixels>,
) {
    cx.simulate_event(TouchEvent {
        id: TouchId(1),
        phase,
        position,
        predicted_position: None,
        force: None,
        device: PointerDevice::Touch,
        time_stamp: None,
    });
    cx.executor().advance_clock(Duration::from_millis(16));
    cx.run_until_parked();
}

/// A finger tap: down and up in place, as GPUI's touch-to-mouse turns it into a click.
pub(crate) fn tap(cx: &mut VisualTestContext, position: gpui::Point<gpui::Pixels>) {
    touch(cx, TouchPhase::Started, position);
    touch(cx, TouchPhase::Ended, position);
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn pointer_activation_fires_once(cx: &mut TestAppContext) {
    let (cx, (button_clicks, _, keyboard_events)) = harness(cx, false);

    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());

    assert_eq!(button_clicks.get(), 1);
    assert_eq!(keyboard_events.get(), 0);
}

/// Touch: a tap reaches the button as one pointer click (GPUI's touch-to-mouse), never twice or as a key.
#[gpui::test]
fn touch_activation_fires_once(cx: &mut TestAppContext) {
    let (cx, (button_clicks, _, keyboard_events)) = harness(cx, false);

    tap(cx, point(px(10.), px(10.)));

    assert_eq!(button_clicks.get(), 1);
    assert_eq!(keyboard_events.get(), 0);
}

#[gpui::test]
fn enter_and_space_use_one_native_keyboard_click_each(cx: &mut TestAppContext) {
    let (cx, (button_clicks, _, keyboard_events)) = harness(cx, false);
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    button_clicks.set(0);
    cx.update(|window, cx| {
        assert!(window.focused(cx).is_some());
        window.draw(cx).clear(cx);
    });

    for key in ["enter", "space"] {
        press(cx, key);
    }

    assert_eq!(button_clicks.get(), 2);
    assert_eq!(keyboard_events.get(), 2);
}

#[gpui::test]
fn disabled_button_is_inert_and_blocks_parent_activation(cx: &mut TestAppContext) {
    let (cx, (button_clicks, parent_clicks, _)) = harness(cx, true);

    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    tap(cx, point(px(10.), px(10.)));
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("enter space");

    assert_eq!(button_clicks.get(), 0);
    assert_eq!(parent_clicks.get(), 0);
}

struct DisableDuringFocus {
    handles: [FocusHandle; 3],
    disabled: bool,
    activations: usize,
}

impl Render for DisableDuringFocus {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .tab_group()
            .child(
                Button::new("before")
                    .track_focus(&self.handles[0])
                    .child("Before"),
            )
            .child(
                Button::new("disable-self")
                    .track_focus(&self.handles[1])
                    .disabled(self.disabled)
                    .child("Disable self")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.disabled = true;
                        this.activations += 1;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("after")
                    .track_focus(&self.handles[2])
                    .child("After"),
            )
    }
}

#[gpui::test]
fn disabling_focused_button_preserves_bidirectional_traversal(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    for (key, expected, back, opposite) in [("tab", 2, "shift-tab", 0), ("shift-tab", 0, "tab", 2)]
    {
        let handles = cx.update(|cx| std::array::from_fn(|_| cx.focus_handle()));
        let controls = cx.new(|_| DisableDuringFocus {
            handles: handles.clone(),
            disabled: false,
            activations: 0,
        });
        let (_, cx) = cx.add_window_view(|window, cx| Root::new(controls.clone(), window, cx));
        cx.update(|window, cx| {
            window.activate_window();
            window.draw(cx).clear(cx);
            handles[0].focus(window, cx);
            window.draw(cx).clear(cx);
        });
        press(cx, "tab");
        cx.update(|window, cx| {
            assert_eq!(window.focused(cx).as_ref(), Some(&handles[1]));
        });
        press(cx, "space");
        cx.update(|_, cx| {
            assert!(controls.read(cx).disabled);
            assert_eq!(controls.read(cx).activations, 1);
        });
        press(cx, "enter");
        press(cx, "space");
        cx.update(|_, cx| {
            assert_eq!(controls.read(cx).activations, 1, "disabled stays inert");
        });
        press(cx, key);
        cx.update(|window, cx| {
            assert_eq!(window.focused(cx).as_ref(), Some(&handles[expected]));
        });
        press(cx, back);
        cx.update(|window, cx| {
            assert_eq!(window.focused(cx).as_ref(), Some(&handles[opposite]));
        });
        controls.update(cx, |this, cx| {
            this.disabled = false;
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        press(cx, key);
        cx.update(|window, cx| {
            assert_eq!(window.focused(cx).as_ref(), Some(&handles[1]));
        });
    }
}

struct Sized {
    explicit: bool,
}

impl Render for Sized {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Button::new("sized")
            .debug_selector(|| "button".into())
            .when(self.explicit, |this| this.w(px(120.)).h(px(40.)))
            .child(
                div()
                    .debug_selector(|| "label".into())
                    .w(px(24.))
                    .h(px(12.)),
            )
    }
}

fn sized(
    cx: &mut TestAppContext,
    explicit: bool,
) -> (gpui::Bounds<gpui::Pixels>, gpui::Bounds<gpui::Pixels>) {
    cx.update(init_with_theme);
    let (_, cx) = cx.add_window_view(move |_, _| Sized { explicit });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (
        cx.debug_bounds("button").expect("button bounds"),
        cx.debug_bounds("label").expect("label bounds"),
    )
}

#[gpui::test]
fn fixed_height_button_centers_ordinary_child_geometry(cx: &mut TestAppContext) {
    let (button, label) = sized(cx, true);
    assert_eq!(label.center(), button.center());
}

/// The hit area is at least the theme's touch-target minimum (48 px on the test's behaviour row), whatever the
/// visible box's size.
#[gpui::test]
fn the_hit_area_is_at_least_the_touch_target(cx: &mut TestAppContext) {
    let (button, label) = sized(cx, false);
    assert!(button.size.width >= px(48.), "{button:?}");
    assert!(button.size.height >= px(48.), "{button:?}");
    assert_eq!(label.center(), button.center());
}

#[test]
fn state_styling_methods_are_available_to_applications() {
    let _ = Button::new("states").styles(|styles| {
        styles.disabled(|style| {
            style
                .opacity(0.5)
                .when(true, |style| style.border_1())
                .when_some(Some(0.4), |style, opacity| style.opacity(opacity))
                .when_none(&None::<f32>, |style| style.rounded_sm())
        })
    });
}

#[test]
fn disabled_style_applies_only_while_disabled_and_then_wins() {
    let enabled =
        Button::new("enabled").styles(|styles| styles.disabled(|style| style.opacity(0.5)));
    assert_eq!(enabled.resolved_style().opacity, None);

    let disabled = Button::new("disabled")
        .styles(|styles| {
            styles
                .selected(|style| style.opacity(0.9))
                .disabled(|style| style.opacity(0.5))
        })
        .selected(true)
        .disabled(true);
    assert_eq!(disabled.resolved_style().opacity, Some(0.5));
}

#[test]
fn is_disabled_reports_the_disabled_state() {
    assert!(!Button::new("enabled").is_disabled());
    assert!(Button::new("disabled").disabled(true).is_disabled());
}

#[test]
fn selected_disabled_and_instance_styles_follow_the_shared_priority() {
    let selected_color = gpui::hsla(0.6, 0.7, 0.5, 1.0);
    let disabled_color = gpui::hsla(0.1, 0.2, 0.3, 0.5);
    let button = |selected, disabled| {
        Button::new("button")
            .selected(selected)
            .disabled(disabled)
            .styles(|styles| {
                styles
                    .selected(|style| style.bg(selected_color))
                    .disabled(|style| style.bg(disabled_color))
            })
    };
    let rows = [
        ((false, false), None),
        ((true, false), Some(selected_color.into())),
        ((true, true), Some(disabled_color.into())),
    ];
    for ((selected, disabled), background) in rows {
        assert_eq!(
            button(selected, disabled).resolved_style().background,
            background,
            "selected {selected}, disabled {disabled}"
        );
    }
}

/// gpui-base's `disabled_button_ignores_hover_and_active_styles`, on the theme's look: which background each state
/// rests at or animates to. (variant, disabled, selected, hovered) → the role it paints.
#[test]
fn background_follows_state_through_the_variant_table() {
    let c = crate::ColorTokens::NEUTRAL_LIGHT;
    let rows = [
        (ButtonVariant::Primary, false, false, false, c.primary),
        (ButtonVariant::Primary, false, false, true, c.primary_hover),
        (ButtonVariant::Primary, false, true, false, c.primary_active),
        (
            ButtonVariant::Secondary,
            false,
            false,
            true,
            c.secondary_hover,
        ),
        (ButtonVariant::Outline, false, false, true, c.accent),
        (
            ButtonVariant::Ghost,
            false,
            false,
            false,
            transparent_black(),
        ),
        (ButtonVariant::Ghost, false, false, true, c.accent),
        (ButtonVariant::Danger, false, false, false, c.danger),
        // Disabled ignores hover and selection: muted.
        (ButtonVariant::Primary, true, false, true, c.muted),
        (ButtonVariant::Danger, true, true, false, c.muted),
    ];
    for (variant, disabled, selected, hovered, expected) in rows {
        let look = look(variant, disabled, &c);
        assert_eq!(
            background(look, selected, hovered),
            expected,
            "{variant:?} disabled {disabled} selected {selected} hovered {hovered}"
        );
    }
}

struct A11yProbe {
    expanded: bool,
}

impl Render for A11yProbe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .child(
                Button::new("enabled")
                    .accessibility_label("Save")
                    .on_click(|_, _, _| {}),
            )
            .child(
                Button::new("disabled")
                    .disabled(true)
                    .accessibility_label("Delete")
                    .on_click(|_, _, _| {}),
            )
            .child(
                Button::new("menu")
                    .accessibility_label("More")
                    .open(self.expanded),
            )
    }
}

/// gpui-base's `accessibility_role_label_and_disabled_action_surface`, read from the window's accessibility tree:
/// (label, disabled, offers Click, expanded).
#[gpui::test]
fn accessibility_role_label_and_disabled_action_surface(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let (view, cx) = cx.add_window_view(|_, _| A11yProbe { expanded: false });
    cx.simulate_a11y_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let rows = [
        ("Save", false, true, None),
        ("Delete", true, false, None),
        // A popup trigger offers Click even without a click handler of its own.
        ("More", false, true, Some(false)),
    ];
    let nodes = cx.a11y_tree_updates().pop().expect("a tree update").nodes;
    for (label, disabled, click, expanded) in rows {
        let (_, node) = nodes
            .iter()
            .find(|(_, node)| node.label() == Some(label))
            .expect("a node for each row's label");
        assert_eq!(node.role(), Role::Button, "{label}");
        assert_eq!(node.is_disabled(), disabled, "{label}");
        assert_eq!(node.supports_action(Action::Click), click, "{label}");
        assert_eq!(node.is_expanded(), expanded, "{label}");
    }

    view.update(cx, |probe, cx| {
        probe.expanded = true;
        cx.notify();
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let nodes = cx.a11y_tree_updates().pop().expect("a tree update").nodes;
    let more = nodes
        .iter()
        .find(|(_, node)| node.label() == Some("More"))
        .map(|(_, node)| node.is_expanded());
    assert_eq!(more, Some(Some(true)), "an open trigger reads as expanded");
}
