//! gpui-base's button tests, one per source test (named after it), plus the theme's look, the touch target, touch
//! activation and the accessibility tree.

use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{
    AppContext as _, ClickEvent, Context, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Render,
    TestAppContext, TouchEvent, TouchId, TouchPhase, VisualTestContext,
    accesskit::{Action, Role},
    point, px,
};

use super::*;
use crate::{
    Root, ThemeStyles,
    test_support::{init_with_theme, redraw_with_sheet},
};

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

fn harness(cx: &mut TestAppContext, disabled: bool) -> (VisualTestContext, Counters) {
    cx.update(init_with_theme);
    let counters: Counters = Default::default();
    let (_, mut cx) = cx.add_window_view({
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
    cx.simulate_event(TouchEvent::new(TouchId(1), phase, position));
    cx.advance_clock(Duration::from_millis(16));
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
    let (ref mut cx, (button_clicks, _, keyboard_events)) = harness(cx, false);

    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());

    assert_eq!(button_clicks.get(), 1);
    assert_eq!(keyboard_events.get(), 0);
}

/// Touch: a tap reaches the button as one pointer click (GPUI's touch-to-mouse), never twice or as a key.
#[gpui::test]
fn touch_activation_fires_once(cx: &mut TestAppContext) {
    let (ref mut cx, (button_clicks, _, keyboard_events)) = harness(cx, false);

    tap(cx, point(px(10.), px(10.)));

    assert_eq!(button_clicks.get(), 1);
    assert_eq!(keyboard_events.get(), 0);
}

#[gpui::test]
fn enter_and_space_use_one_native_keyboard_click_each(cx: &mut TestAppContext) {
    let (ref mut cx, (button_clicks, _, keyboard_events)) = harness(cx, false);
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
    let (ref mut cx, (button_clicks, parent_clicks, _)) = harness(cx, true);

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
        let (_, ref mut cx) =
            cx.add_window_view(|window, cx| Root::new(controls.clone(), window, cx));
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
    let (_, ref mut cx) = cx.add_window_view(move |_, _| Sized { explicit });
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

/// An icon with no label: the visible box is a square of the control's height (an icon button, a FAB).
struct IconOnly;

impl Render for IconOnly {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().child(
            Button::new("icon")
                .accessibility_label("Favourite")
                .icon(div().child("+")),
        )
    }
}

#[gpui::test]
fn an_icon_only_button_is_a_square_of_its_control_height(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let (_, ref mut cx) = cx.add_window_view(|_, _| IconOnly);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let height = cx.update(|_, cx| cx.theme().size.control(crate::ControlSize::Medium).height);
    let surface = cx.debug_bounds("button-surface").expect("surface drawn");
    assert_eq!(surface.size.height, height, "{surface:?}");
    assert_eq!(surface.size.width, height, "{surface:?}");
}

/// One button built by `build`, measured by its outer box.
struct StyledButton {
    build: fn(Button) -> Button,
}

impl Render for StyledButton {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().child(
            (self.build)(Button::new("styled").debug_selector(|| "styled".into())).child("Go"),
        )
    }
}

fn styled_width(cx: &mut TestAppContext, build: fn(Button) -> Button) -> gpui::Pixels {
    sheet_width(cx, |s| s, build)
}

/// `styled_width` with `sheet` in the theme's sheet.
fn sheet_width(
    cx: &mut TestAppContext,
    sheet: fn(ThemeStyles) -> ThemeStyles,
    build: fn(Button) -> Button,
) -> gpui::Pixels {
    cx.update(init_with_theme);
    let (_, ref mut cx) = cx.add_window_view(move |_, _| StyledButton { build });
    redraw_with_sheet(cx, sheet);
    cx.debug_bounds("styled").expect("button drawn").size.width
}

/// The styling contract (docs/widgets-styling.md): a root style, a part style and a part × state style each take
/// effect, a state style only in its state, and disabled wins (gpui-base's `disabled_style_applies_only_while_disabled`
/// and `selected_disabled_and_instance_styles_follow_the_shared_priority` as rows). The focus ring is 2 px a side.
#[gpui::test]
fn root_part_and_state_styles_take_effect_in_the_shared_order(cx: &mut TestAppContext) {
    type Build = fn(Button) -> Button;
    let rows: [(&str, Build, f32); 7] = [
        ("root style", |b| b.w(px(150.)), 150.),
        (
            "part style",
            |b| b.part(ButtonPart::Surface, |s| s.min_w(px(200.))),
            204.,
        ),
        (
            "a state style outside its state does nothing",
            |b| b.part_state(ButtonPart::Surface, State::Disabled, |s| s.min_w(px(220.))),
            55., // "Go" and the padding: the 220 px is not applied
        ),
        (
            "disabled",
            |b| {
                b.disabled(true)
                    .part_state(ButtonPart::Surface, State::Disabled, |s| s.min_w(px(220.)))
            },
            224.,
        ),
        (
            "toggled on is selected",
            |b| {
                b.toggled(true)
                    .part_state(ButtonPart::Surface, State::Selected, |s| s.min_w(px(240.)))
            },
            244.,
        ),
        (
            "loading is busy",
            |b| {
                b.loading(true)
                    .part_state(ButtonPart::Surface, State::Busy, |s| s.min_w(px(160.)))
            },
            164.,
        ),
        (
            "disabled wins over selected",
            |b| {
                b.selected(true)
                    .disabled(true)
                    .part_state(ButtonPart::Surface, State::Disabled, |s| s.min_w(px(100.)))
                    .part_state(ButtonPart::Surface, State::Selected, |s| s.min_w(px(300.)))
            },
            104.,
        ),
    ];
    for (name, build, width) in rows {
        assert_eq!(styled_width(cx, build), px(width), "{name}");
    }
}

/// The theme sheet (docs/widgets-styling.md): a row for every variant and a row for the button's variant take effect,
/// another variant's row does not, and the app's own row beats the sheet. (name, sheet, build, width)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    type Sheet = fn(ThemeStyles) -> ThemeStyles;
    type Build = fn(Button) -> Button;
    fn every(s: ThemeStyles) -> ThemeStyles {
        ThemeStyles {
            button: s
                .button
                .all(|s| s.part(ButtonPart::Surface, |s| s.min_w(px(200.)))),
            ..s
        }
    }
    let rows: [(&str, Sheet, Build, f32); 5] = [
        ("a row for every variant", every, |b| b, 204.),
        (
            "the app's GPUI style on the button beats the sheet's root row",
            |s| ThemeStyles {
                button: s
                    .button
                    .all(|s| s.part(ButtonPart::Root, |s| s.w(px(200.)))),
                ..s
            },
            |b| b.w(px(150.)),
            150.,
        ),
        (
            "a row for the button's variant (secondary by default)",
            |s| ThemeStyles {
                button: s.button.variant(ButtonVariant::Secondary, |s| {
                    s.part(ButtonPart::Surface, |s| s.min_w(px(210.)))
                }),
                ..s
            },
            |b| b,
            214.,
        ),
        (
            "another variant's row does nothing",
            |s| ThemeStyles {
                button: s.button.variant(ButtonVariant::Primary, |s| {
                    s.part(ButtonPart::Surface, |s| s.min_w(px(210.)))
                }),
                ..s
            },
            |b| b,
            55.,
        ),
        (
            "the app's row beats the sheet",
            every,
            |b| b.part(ButtonPart::Surface, |s| s.min_w(px(230.))),
            234.,
        ),
    ];
    for (name, sheet, build, width) in rows {
        assert_eq!(sheet_width(cx, sheet, build), px(width), "{name}");
    }
}

/// The label and icon parts (G3): each box takes its part style, before the harness's "Go" child, 8 px apart; the
/// medium icon box is 16 px. (name, build, width over the plain button)
#[gpui::test]
fn label_and_icon_parts_take_their_styles(cx: &mut TestAppContext) {
    type Build = fn(Button) -> Button;
    let rows: [(&str, Build, f32); 3] = [
        (
            "label part",
            |b| b.label("Go").part(ButtonPart::Label, |s| s.w(px(80.))),
            88.,
        ),
        (
            "icon before the label, icon_size square",
            |b| {
                b.icon(div())
                    .label("Go")
                    .part(ButtonPart::Label, |s| s.w(px(80.)))
            },
            112.,
        ),
        (
            "icon part",
            |b| b.icon(div()).part(ButtonPart::Icon, |s| s.w(px(40.))),
            48.,
        ),
    ];
    let plain = styled_width(cx, |b| b);
    for (name, build, width) in rows {
        assert_eq!(styled_width(cx, build), plain + px(width), "{name}");
    }
}

#[test]
fn state_styling_methods_are_available_to_applications() {
    let _ = Button::new("states").part_state(ButtonPart::Surface, State::Disabled, |style| {
        style
            .opacity(0.5)
            .when(true, |style| style.border_1())
            .when_some(Some(0.4), |style, opacity| style.opacity(opacity))
            .when_none(&None::<f32>, |style| style.rounded_sm())
    });
}

#[test]
fn is_disabled_reports_the_disabled_state() {
    assert!(!Button::new("enabled").is_disabled());
    assert!(Button::new("disabled").disabled(true).is_disabled());
}

#[test]
fn activity_comes_from_disabled_and_loading() {
    // (disabled, loading) → activity
    let rows = [
        ((false, false), Activity::Enabled),
        ((false, true), Activity::Busy),
        ((true, false), Activity::Disabled),
        ((true, true), Activity::Disabled),
    ];
    for ((disabled, loading), activity) in rows {
        assert_eq!(
            Activity::of(disabled, loading),
            activity,
            "{disabled} {loading}"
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
        (ButtonVariant::Elevated, false, false, false, c.surface),
        (ButtonVariant::Fab, false, false, false, c.secondary),
        (ButtonVariant::Fab, false, false, true, c.secondary_hover),
        // A chip rests on the background and fills with the secondary colour while selected.
        (ButtonVariant::Chip, false, false, false, c.background),
        (ButtonVariant::Chip, false, true, false, c.secondary),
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
            .child(
                Button::new("bold")
                    .accessibility_label("Bold")
                    .toggled(true)
                    .on_click(|_, _, _| {}),
            )
            .child(
                Button::new("italic")
                    .accessibility_label("Italic")
                    .toggled(false)
                    .on_click(|_, _, _| {}),
            )
            .child(
                Button::new("upload")
                    .accessibility_label("Upload")
                    .loading(true)
                    .on_click(|_, _, _| {}),
            )
    }
}

/// gpui-base's `accessibility_role_label_and_disabled_action_surface`, read from the window's accessibility tree:
/// (label, disabled, offers Click, expanded, toggled). A toggle button reads as pressed or not (gpui-kit's
/// `toggled`, APG `aria-pressed`); a loading one is busy (`aria-busy`), not disabled, and offers no Click.
#[gpui::test]
fn accessibility_role_label_and_disabled_action_surface(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let (view, ref mut cx) = cx.add_window_view(|_, _| A11yProbe { expanded: false });
    cx.simulate_a11y_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let rows = [
        ("Save", false, true, None, None),
        ("Delete", true, false, None, None),
        // A popup trigger offers Click even without a click handler of its own.
        ("More", false, true, Some(false), None),
        ("Bold", false, true, None, Some(gpui::Toggled::True)),
        ("Italic", false, true, None, Some(gpui::Toggled::False)),
        ("Upload", false, false, None, None),
    ];
    let nodes = cx.a11y_tree_updates().pop().expect("a tree update").nodes;
    for (label, disabled, click, expanded, toggled) in rows {
        let (_, node) = nodes
            .iter()
            .find(|(_, node)| node.label() == Some(label))
            .expect("a node for each row's label");
        assert_eq!(node.role(), Role::Button, "{label}");
        assert_eq!(node.is_disabled(), disabled, "{label}");
        assert_eq!(node.supports_action(Action::Click), click, "{label}");
        assert_eq!(node.is_expanded(), expanded, "{label}");
        assert_eq!(node.toggled(), toggled, "{label}");
        assert_eq!(node.is_busy(), label == "Upload", "{label}");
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

/// A 100 px button with an app hover handler that records each value it sees.
struct HoverHarness {
    seen: Rc<std::cell::RefCell<Vec<bool>>>,
}

impl Render for HoverHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let seen = self.seen.clone();
        // Away from the window's origin, where the test pointer starts.
        div().size(px(300.)).pl(px(100.)).pt(px(100.)).child(
            Button::new("hover")
                .w(px(100.))
                .h(px(100.))
                .on_hover(move |hovered, _, _| seen.borrow_mut().push(*hovered)),
        )
    }
}

/// gpui-kit's `on_hover`: an app hover handler on a Button no longer collides with the button's own listener (GPUI
/// keeps one per element and debug-asserts on a second), and it hears mouse hover but not a finger's tap, so a tap
/// leaves no hover colour behind (React Aria's `useHover`).
#[gpui::test]
fn app_hover_handler_hears_the_mouse_but_not_a_tap(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let seen = Rc::new(std::cell::RefCell::new(Vec::new()));
    let (_, ref mut cx) = cx.add_window_view({
        let seen = seen.clone();
        move |_, _| HoverHarness { seen }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    tap(cx, point(px(150.), px(150.)));
    assert_eq!(&*seen.borrow(), &[] as &[bool], "a tap is not a hover");

    // (pointer moves to, hover values seen so far)
    let rows: [(f32, &[bool]); 3] = [
        // GPUI saw the finger "enter"; the pointer leaving is still heard.
        (20., &[false]),
        (150., &[false, true]),
        (280., &[false, true, false]),
    ];
    for (x, expected) in rows {
        cx.simulate_mouse_move(point(px(x), px(150.)), None, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(&*seen.borrow(), expected, "mouse at {x}");
    }
}

struct Loading {
    clicks: Rc<Cell<usize>>,
    parent_clicks: Rc<Cell<usize>>,
    focus: Option<FocusHandle>,
}

impl Render for Loading {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (clicks, parent_clicks) = (self.clicks.clone(), self.parent_clicks.clone());
        let focus = self.focus.get_or_insert_with(|| cx.focus_handle()).clone();
        div()
            .id("parent")
            .size(px(100.))
            .on_click(move |_, _, _| parent_clicks.set(parent_clicks.get() + 1))
            .child(
                Button::new("loading")
                    .loading(true)
                    .track_focus(&focus)
                    .size_full()
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
            )
    }
}

/// gpui-kit's `loading`: a busy button ignores clicks, taps, Enter and Space, keeps a press from its parent, and
/// keeps keyboard focus.
#[gpui::test]
fn a_loading_button_is_inert_but_keeps_focus(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let clicks = Rc::new(Cell::new(0));
    let parent_clicks = Rc::new(Cell::new(0));
    let (view, ref mut cx) = cx.add_window_view({
        let (clicks, parent_clicks) = (clicks.clone(), parent_clicks.clone());
        move |_, _| Loading {
            clicks,
            parent_clicks,
            focus: None,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let focus = view.read_with(cx, |view, _| view.focus.clone().expect("rendered"));
    cx.update(|window, cx| window.focus(&focus, cx));

    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    tap(cx, point(px(10.), px(10.)));
    for key in ["enter", "space"] {
        press(cx, key);
    }
    assert_eq!(clicks.get(), 0, "no activation while loading");
    assert_eq!(parent_clicks.get(), 0, "the press stops at the button");
    cx.update(|window, _| assert!(focus.is_focused(window), "focus stays"));
}

struct Tall;

impl Render for Tall {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().child(
            Button::new("tall")
                .debug_selector(|| "tall".into())
                .child(div().w(px(20.)).h(px(80.))),
        )
    }
}

/// The visible box's height is a minimum, so a label the OS text scale makes taller than the control grows the
/// button instead of being clipped (Flutter's `textScaler`).
#[gpui::test]
fn a_tall_label_grows_the_button(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let (_, ref mut cx) = cx.add_window_view(|_, _| Tall);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let ring = cx.update(|_, cx| cx.theme().size.focus_ring_width);
    let height = cx.debug_bounds("tall").expect("drawn").size.height;
    assert!(height >= px(80.) + ring * 2., "{height:?}");
}

struct Moving {
    long: bool,
}

impl Render for Moving {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let long = self.long;
        div().size(px(300.)).pl(px(100.)).pt(px(100.)).child(
            Button::new("moving")
                .w(px(100.))
                .h(px(100.))
                .motion(move |m| match long {
                    true => m.hover(parallax_motion::Timing::new(
                        Duration::from_secs(10),
                        parallax_motion::Curves::LINEAR,
                    )),
                    false => m,
                }),
        )
    }
}

/// `ButtonMotion`: the hover fill runs the app's transition, not the theme's. (long hover override, still
/// animating 300 ms after the pointer entered)
#[gpui::test]
fn a_motion_override_takes_effect(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    for (long, animating) in [(false, false), (true, true)] {
        let (_, ref mut cx) = cx.add_window_view(move |_, _| Moving { long });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_mouse_move(point(px(150.), px(150.)), None, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.advance_clock(Duration::from_millis(300));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let frames = cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        assert_eq!(frames > 0, animating, "long hover {long}");
    }
}

/// G1: the ink part. (name, ink kind, a press asks for frames while the ripple moves) The ripple fade-out is covered by `ink::tests`, as it needs a clock the test platform does not drive.
#[gpui::test]
fn ink_runs_frames_only_when_the_look_asks_for_it(cx: &mut TestAppContext) {
    let rows = [
        ("default: none", crate::InkKind::None, false),
        ("ripple", crate::InkKind::Ripple, true),
    ];
    for (name, kind, frames) in rows {
        let mut app = cx.clone();
        let (ref mut cx, _) = harness(&mut app, false);
        cx.update(|window, cx| {
            let mut theme = cx.theme().clone();
            theme.parts.ink.kind = kind;
            theme.set(cx);
            window.draw(cx).clear(cx);
        });
        cx.simulate_mouse_down(
            point(px(10.), px(10.)),
            gpui::MouseButton::Left,
            Modifiers::default(),
        );
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let asked = cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        if frames {
            assert!(asked > 0, "{name}: moving");
        }
    }
}

/// G21: the focus ring part. (name, ring width, offset, animate) → whether the window asks for frames once the
/// keyboard focuses the button, which only an animated ring's overlay does (a ring that is not animated draws as box shadows; the default look keeps the border
/// colour, both without an overlay).
#[gpui::test]
fn the_ring_animates_in_only_when_the_look_asks(cx: &mut TestAppContext) {
    let rows = [
        ("default: today's border ring", None, 0., false, false),
        ("a ring width, not animated", Some(2.), 0., false, false),
        ("an offset ring, animated", Some(2.), 2., true, true),
        (
            "animate without a width is today's ring",
            None,
            0.,
            true,
            false,
        ),
    ];
    let mut baseline = None;
    for (name, width, offset, animate, animating) in rows {
        let mut app = cx.clone();
        let (ref mut cx, _) = harness(&mut app, false);
        cx.update(|window, cx| {
            let mut theme = cx.theme().clone();
            theme.parts.ring = crate::part_tokens::RingTokens {
                width: width.map(px),
                offset: px(offset),
                animate,
            };
            theme.set(cx);
            window.draw(cx).clear(cx);
        });
        cx.update(|window, cx| window.focus_next(cx));
        cx.simulate_keystrokes("f1");
        cx.update(|window, cx| window.draw(cx).clear(cx));
        // The ring's frames end with its motion: the frames asked while it moves, over those asked once it rests.
        let moving = cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        cx.advance_clock(Duration::from_millis(600));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let rest = cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let rest = rest + cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        let delta = moving.saturating_sub(rest);
        // The first row (today's look) is what the harness asks for with no ring moving.
        let base = *baseline.get_or_insert(delta);
        assert_eq!(
            delta > base,
            animating,
            "{name}: frames only while the ring moves"
        );
    }
}
