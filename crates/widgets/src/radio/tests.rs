//! gpui-base's radio and radio group tests, one per source test (named after it), plus touch and the window's
//! accessibility tree.

use std::{cell::RefCell, rc::Rc};

use gpui::{
    Context, Entity, Modifiers, Render, TestAppContext, VisualTestContext, accesskit::Action,
    point, px,
};

use super::*;
use crate::{
    button::tests::{press, tap},
    test_support::init_with_theme,
    toggle_control::tests::{act, node, nodes},
};

/// What radios reported: (index, from the keyboard).
type Reports = Rc<RefCell<Vec<(usize, bool)>>>;

/// Four radios, the third disabled, between two plain focus stops.
struct Harness {
    axis: Axis,
    checked: Option<usize>,
    reports: Reports,
    before: FocusHandle,
    after: FocusHandle,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let radios = (0..4).map(|ix| {
            let reports = self.reports.clone();
            let entity = cx.entity();
            Radio::new(("radio", ix))
                .checked(self.checked == Some(ix))
                .disabled(ix == 2)
                .accessibility_label(["One", "Two", "Three", "Four"][ix])
                // Explicit settings must not split the group's single stop.
                .tab_index(5)
                .tab_stop(true)
                .on_change(move |checked, event, _, cx| {
                    assert!(checked);
                    let keyboard = matches!(event, ClickEvent::Keyboard(_));
                    reports.borrow_mut().push((ix, keyboard));
                    entity.update(cx, |this, cx| {
                        this.checked = Some(ix);
                        cx.notify();
                    });
                })
        });
        div()
            .flex()
            .flex_col()
            .child(div().id("before").size(px(10.)).track_focus(&self.before))
            .child(
                RadioGroup::new("group")
                    .axis(self.axis)
                    .accessibility_label("Size")
                    .radios(radios),
            )
            .child(div().id("after").size(px(10.)).track_focus(&self.after))
    }
}

struct Fixture<'a> {
    cx: &'a mut VisualTestContext,
    view: Entity<Harness>,
    reports: Reports,
}

impl Fixture<'_> {
    fn draw(&mut self) {
        self.cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    /// A key; Tab and Shift-Tab move focus as GPUI's `focus_next` and `focus_prev` (as gpui-base's tests do).
    fn key(&mut self, key: &str) {
        match key {
            "tab" => self.cx.update(|window, cx| window.focus_next(cx)),
            "shift-tab" => self.cx.update(|window, cx| window.focus_prev(cx)),
            key => press(self.cx, key),
        }
        self.draw();
    }

    fn checked(&mut self) -> Option<usize> {
        self.cx.run_until_parked();
        self.view.read_with(self.cx, |this, _| this.checked)
    }

    /// The radio that has focus, found by asking Space to check it.
    fn focused(&mut self) -> Option<usize> {
        self.reports.borrow_mut().clear();
        // Force every radio unchecked so Space reports the focused one.
        self.view.update(self.cx, |this, cx| {
            this.checked = None;
            cx.notify();
        });
        self.draw();
        self.key("space");
        self.reports.borrow().last().map(|(ix, _)| *ix)
    }

    fn is_after_focused(&mut self) -> bool {
        let after = self.view.read_with(self.cx, |this, _| this.after.clone());
        self.cx.update(|window, _| after.is_focused(window))
    }
}

/// A group in a window with focus on the stop before it, then Tab into the group.
fn fixture(cx: &mut TestAppContext, axis: Axis, checked: Option<usize>) -> Fixture<'_> {
    cx.update(init_with_theme);
    let reports = Reports::default();
    let (view, cx) = cx.add_window_view({
        let reports = reports.clone();
        move |window, cx| {
            let before = cx.focus_handle().tab_stop(true);
            before.focus(window, cx);
            Harness {
                axis,
                checked,
                reports,
                before,
                after: cx.focus_handle().tab_stop(true),
            }
        }
    });
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.focus_next(cx);
        window.draw(cx).clear(cx);
    });
    Fixture { cx, view, reports }
}

#[gpui::test]
fn tab_enters_on_the_checked_radio_and_leaves_with_one_press(cx: &mut TestAppContext) {
    let mut f = fixture(cx, Axis::Vertical, Some(1));
    assert_eq!(f.focused(), Some(1));
    f.key("tab");
    assert!(f.is_after_focused());
}

#[gpui::test]
fn without_a_checked_radio_the_first_enabled_radio_is_the_stop(cx: &mut TestAppContext) {
    let mut f = fixture(cx, Axis::Vertical, None);
    assert_eq!(f.focused(), Some(0));
}

/// (key, the radio checked after it, why), from radio 0 on a vertical group; each move reports from the keyboard.
#[gpui::test]
fn arrows_move_check_skip_disabled_radios_and_wrap(cx: &mut TestAppContext) {
    let mut f = fixture(cx, Axis::Vertical, Some(0));
    let rows = [
        ("down", 1, "moving checks the radio"),
        ("down", 3, "the disabled radio is skipped"),
        ("right", 0, "wraps past the last radio"),
        ("left", 3, "wraps before the first radio"),
        ("up", 1, "skips the disabled radio back"),
    ];
    for (key, checked, why) in rows {
        f.reports.borrow_mut().clear();
        f.key(key);
        assert_eq!(f.checked(), Some(checked), "{key}: {why}");
        assert_eq!(&*f.reports.borrow(), &[(checked, true)], "{key}: {why}");
    }
    assert_eq!(f.focused(), Some(1), "focus moved with the selection");
    // Leaving after moving still takes one press.
    f.key("tab");
    assert!(f.is_after_focused());
}

#[gpui::test]
fn a_horizontal_group_uses_all_four_arrows(cx: &mut TestAppContext) {
    let mut f = fixture(cx, Axis::Horizontal, Some(0));
    for (key, checked) in [("right", 1), ("up", 0), ("down", 1), ("left", 0)] {
        f.key(key);
        assert_eq!(f.checked(), Some(checked), "{key}");
    }
}

#[gpui::test]
fn left_and_right_follow_the_global_rtl_direction(cx: &mut TestAppContext) {
    let mut f = fixture(cx, Axis::Horizontal, Some(0));
    f.cx.update(|_, cx| LayoutDirection::Rtl.set_global(cx));
    f.draw();
    for (key, checked, why) in [
        ("left", 1, "the next radio sits to the left"),
        ("right", 0, "the previous one to the right"),
    ] {
        f.key(key);
        assert_eq!(f.checked(), Some(checked), "{why}");
    }
}

#[gpui::test]
fn only_one_radio_is_a_tab_stop(cx: &mut TestAppContext) {
    let mut f = fixture(cx, Axis::Vertical, Some(3));
    f.key("tab");
    assert!(f.is_after_focused(), "one stop: Tab leaves at once");
    f.key("shift-tab");
    f.key("shift-tab");
    let before = f.view.read_with(f.cx, |this, _| this.before.clone());
    let back = f.cx.update(|window, _| before.is_focused(window));
    assert!(back, "and one stop going back");
}

/// A modifier keeps an arrow from moving the selection (it belongs to someone else).
#[gpui::test]
fn arrows_with_a_modifier_do_nothing(cx: &mut TestAppContext) {
    let mut f = fixture(cx, Axis::Vertical, Some(0));
    f.key("ctrl-down");
    f.key("shift-up");
    assert_eq!(f.checked(), Some(0));
    assert!(f.reports.borrow().is_empty());
}

/// The pure rules behind the keys: (slots, start, step) → target, and the tab stop.
#[test]
fn step_and_tab_stop_tables() {
    let slot = |disabled, checked, focused| Slot {
        disabled,
        checked,
        focused,
    };
    let four = [
        slot(false, false, false),
        slot(false, true, false),
        slot(true, false, false),
        slot(false, false, false),
    ];
    let rows = [
        (0, Step::Next, Some(1)),
        (1, Step::Next, Some(3)),
        (3, Step::Next, Some(0)),
        (0, Step::Previous, Some(3)),
        (3, Step::Previous, Some(1)),
    ];
    for (from, step, to) in rows {
        assert_eq!(step_target(&four, from, step), to, "{from} {step:?}");
    }
    assert_eq!(
        step_target(&[slot(true, false, false)], 0, Step::Next),
        None
    );

    let stops = [
        (
            vec![slot(false, false, false), slot(false, true, false)],
            Some(1),
        ),
        (
            vec![slot(false, false, true), slot(false, true, false)],
            Some(0),
        ),
        (
            vec![slot(true, true, false), slot(false, false, false)],
            Some(1),
        ),
        (vec![slot(true, false, false)], None),
    ];
    for (ix, (slots, stop)) in stops.into_iter().enumerate() {
        assert_eq!(tab_stop(&slots), stop, "row {ix}");
    }
    for (key, rtl, step) in [
        ("down", true, Some(Step::Next)),
        ("right", false, Some(Step::Next)),
        ("right", true, Some(Step::Previous)),
        ("left", true, Some(Step::Next)),
        ("a", false, None),
    ] {
        assert_eq!(arrow_step(key, rtl), step, "{key} rtl {rtl}");
    }
}

struct Standalone {
    checked: bool,
    disabled: bool,
    reports: Reports,
}

impl Render for Standalone {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let reports = self.reports.clone();
        Radio::new("radio")
            .checked(self.checked)
            .disabled(self.disabled)
            .accessibility_label("Choice")
            .w(px(100.))
            .h(px(100.))
            .on_change(move |checked, event, _, _| {
                assert!(checked);
                reports
                    .borrow_mut()
                    .push((0, matches!(event, ClickEvent::Keyboard(_))));
            })
    }
}

fn standalone(
    cx: &mut TestAppContext,
    checked: bool,
    disabled: bool,
) -> (&mut VisualTestContext, Reports) {
    cx.update(init_with_theme);
    let reports = Reports::default();
    let (_, cx) = cx.add_window_view({
        let reports = reports.clone();
        move |_, _| Standalone {
            checked,
            disabled,
            reports,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, reports)
}

/// gpui-base's `pointer_and_keyboard_activation_fire_once`, with a tap and a screen reader's Click.
#[gpui::test]
fn pointer_and_keyboard_activation_fire_once(cx: &mut TestAppContext) {
    let (cx, reports) = standalone(cx, false, false);
    cx.simulate_a11y_activation();
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    tap(cx, point(px(10.), px(10.)));
    for key in ["enter", "space"] {
        press(cx, key);
    }
    act(cx, "Choice", Action::Click, None);
    assert_eq!(
        &*reports.borrow(),
        &[(0, false), (0, false), (0, true), (0, true), (0, false)]
    );
}

/// gpui-base's `checked_and_disabled_radios_are_inert`.
#[gpui::test]
fn checked_and_disabled_radios_are_inert(cx: &mut TestAppContext) {
    for (checked, disabled) in [(true, false), (false, true)] {
        let (cx, reports) = standalone(cx, checked, disabled);
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        tap(cx, point(px(10.), px(10.)));
        cx.simulate_keystrokes("enter space");
        assert!(reports.borrow().is_empty(), "checked {checked}");
    }
}

/// gpui-base's `accessibility_exposes_role_state_and_action`, from the window's tree, with the group: each radio's
/// role, state, Click and position from 1 (patch 0080 gives the set size to the group).
#[gpui::test]
fn accessibility_exposes_role_state_and_action(cx: &mut TestAppContext) {
    let f = fixture(cx, Axis::Vertical, Some(1));
    f.cx.simulate_a11y_activation();
    let rows = [
        ("One", Toggled::False, true, false),
        ("Two", Toggled::True, false, false),
        ("Three", Toggled::False, false, true),
        ("Four", Toggled::False, true, false),
    ];
    for (ix, (label, toggled, click, disabled)) in rows.into_iter().enumerate() {
        let (_, radio) = node(f.cx, label);
        assert_eq!(radio.role(), Role::RadioButton, "{label}");
        assert_eq!(radio.toggled(), Some(toggled), "{label}");
        assert_eq!(
            radio.is_selected(),
            Some(toggled == Toggled::True),
            "{label}"
        );
        assert_eq!(radio.supports_action(Action::Click), click, "{label}");
        assert_eq!(radio.is_disabled(), disabled, "{label}");
        assert_eq!(
            radio.position_in_set(),
            Some(ix),
            "{label}: AccessKit counts from 0"
        );
    }
    let (_, group) = node(f.cx, "Size");
    assert_eq!(group.role(), Role::RadioGroup);
    assert_eq!(group.size_of_set(), Some(4));
    let groups = nodes(f.cx)
        .into_iter()
        .filter(|(_, node)| node.role() == Role::RadioGroup)
        .count();
    assert_eq!(groups, 1);
}

/// Three radios whose selection the group owns (`selected_index`, `on_change`); the first keeps its own handler.
struct GroupOwned {
    selected: Option<usize>,
    disabled: bool,
    axis: Axis,
    /// (who reported: "group" or "own", index).
    reports: Rc<RefCell<Vec<(&'static str, usize)>>>,
}

impl Render for GroupOwned {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (own, group) = (self.reports.clone(), self.reports.clone());
        let entity = cx.entity();
        let radios = (0..3).map(|ix| {
            Radio::new(("owned", ix))
                .accessibility_label(["Red", "Green", "Blue"][ix])
                .debug_selector(move || format!("radio-{ix}"))
                .w(px(60.))
                .h(px(48.))
                // A radio's own `checked` loses to the group's selection.
                .checked(ix == 2)
                .when(ix == 0, |radio| {
                    let own = own.clone();
                    radio.on_change(move |_, _, _, _| own.borrow_mut().push(("own", 0)))
                })
        });
        RadioGroup::new("colour")
            .axis(self.axis)
            .accessibility_label("Colour")
            .selected_index(self.selected)
            .disabled(self.disabled)
            .on_change(move |ix, _, _, cx| {
                group.borrow_mut().push(("group", ix));
                entity.update(cx, |this, cx| {
                    this.selected = Some(ix);
                    cx.notify();
                });
            })
            .radios(radios)
    }
}

fn group_owned(
    cx: &mut TestAppContext,
    axis: Axis,
    disabled: bool,
) -> (&mut VisualTestContext, Entity<GroupOwned>) {
    cx.update(init_with_theme);
    let (view, cx) = cx.add_window_view(move |_, _| GroupOwned {
        selected: Some(1),
        disabled,
        axis,
        reports: Rc::default(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, view)
}

/// gpui-kit component `RadioGroup::selected_index` and `on_change`: the group's index wins over each radio's
/// `checked`; a click or an arrow reports the index to the group, after the radio's own handler.
#[gpui::test]
fn the_group_owns_the_selected_index_and_hears_each_change(cx: &mut TestAppContext) {
    let (cx, view) = group_owned(cx, Axis::Vertical, false);
    cx.simulate_a11y_activation();
    let checked = |cx: &mut VisualTestContext| {
        ["Red", "Green", "Blue"].map(|label| node(cx, label).1.toggled() == Some(Toggled::True))
    };
    assert_eq!(
        checked(cx),
        [false, true, false],
        "the group's index, not radio 2's own"
    );
    // Vertical: radio 0 at the top, 48 px each.
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let reports = view.read_with(cx, |this, _| this.reports.clone());
    assert_eq!(&*reports.borrow(), &[("own", 0), ("group", 0)]);
    assert_eq!(checked(cx), [true, false, false]);
    reports.borrow_mut().clear();
    press(cx, "down");
    assert_eq!(
        &*reports.borrow(),
        &[("group", 1)],
        "an arrow reports to the group too"
    );
}

/// gpui-kit component `RadioGroup::disabled`: every radio is disabled and the group reads as disabled.
#[gpui::test]
fn a_disabled_group_disables_every_radio(cx: &mut TestAppContext) {
    let (cx, view) = group_owned(cx, Axis::Vertical, true);
    cx.simulate_a11y_activation();
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    tap(cx, point(px(10.), px(60.)));
    act(cx, "Red", Action::Click, None);
    let reports = view.read_with(cx, |this, _| this.reports.clone());
    assert!(reports.borrow().is_empty());
    for label in ["Red", "Green", "Blue", "Colour"] {
        assert!(node(cx, label).1.is_disabled(), "{label}");
    }
}

/// A horizontal group runs from the start edge: in right to left the first radio is the rightmost, so the arrows
/// (already mirrored) move the way they point.
#[gpui::test]
fn a_horizontal_group_mirrors_its_row_in_right_to_left(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        let (cx, _) = group_owned(cx, Axis::Horizontal, false);
        let direction = if rtl {
            LayoutDirection::Rtl
        } else {
            LayoutDirection::Ltr
        };
        cx.update(|window, cx| {
            direction.set_global(cx);
            window.draw(cx).clear(cx);
        });
        let x = |cx: &mut VisualTestContext, ix: usize| {
            cx.debug_bounds(["radio-0", "radio-1", "radio-2"][ix])
                .expect("radio bounds")
                .origin
                .x
        };
        let (red, blue) = (x(cx, 0), x(cx, 2));
        assert_eq!(
            red > blue,
            rtl,
            "rtl {rtl}: red at {red:?}, blue at {blue:?}"
        );
        cx.update(|_, cx| LayoutDirection::Ltr.set_global(cx));
    }
}

/// The styling contract on a radio: a root style, a part style and a part × state style each take effect, and the
/// group's `invalid`/`required` reach screen readers. (row, checked, configure, selector, expected height).
#[gpui::test]
fn styles_refine_the_root_and_parts(cx: &mut TestAppContext) {
    use crate::{TogglePart, ToggleStyleState};
    struct Restyled {
        checked: bool,
        configure: fn(Radio) -> Radio,
    }
    impl Render for Restyled {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            RadioGroup::new("restyled-group")
                .accessibility_label("Plan")
                .required(true)
                .invalid(true)
                .radio((self.configure)(
                    Radio::new("restyled")
                        .debug_selector(|| "radio-root".into())
                        .checked(self.checked)
                        .child("Pro"),
                ))
        }
    }
    let rows: [(&str, bool, Configure, &str, f32); 4] = [
        ("root", false, |r| r.h(px(70.)), "radio-root", 70.),
        (
            "part",
            true,
            |r| r.styles(|s| s.part(TogglePart::Mark, |s| s.size(px(12.)))),
            "radio-mark",
            12.,
        ),
        (
            "part x state, off",
            false,
            |r| {
                r.styles(|s| {
                    s.part_state(TogglePart::Indicator, ToggleStyleState::Checked, |s| {
                        s.size(px(30.))
                    })
                })
            },
            "radio-indicator",
            16.,
        ),
        (
            "part x state, on",
            true,
            |r| {
                r.styles(|s| {
                    s.part_state(TogglePart::Indicator, ToggleStyleState::Checked, |s| {
                        s.size(px(30.))
                    })
                })
            },
            "radio-indicator",
            30.,
        ),
    ];
    for (row, checked, configure, selector, height) in rows {
        cx.update(init_with_theme);
        let (_, cx) = cx.add_window_view(move |_, _| Restyled { checked, configure });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let bounds = cx.debug_bounds(selector).expect(selector);
        assert_eq!(bounds.size.height, px(height), "{row}");
        cx.simulate_a11y_activation();
        let (_, group) = node(cx, "Plan");
        assert!(group.is_required() && group.invalid().is_some(), "{row}");
    }
}

/// A test row's builder settings.
type Configure = fn(Radio) -> Radio;
