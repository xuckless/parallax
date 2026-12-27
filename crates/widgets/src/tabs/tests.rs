//! Tabs: gpui-base's tab tests as rows (keyboard roving, pointer activation, disabled gating, accessibility), plus
//! APG activation modes, panels, the indicator, the scrolling row and the styling contract.

use std::{cell::RefCell, rc::Rc, time::Duration};

use a11y_table::Tree;
use gpui::{
    Context, Modifiers, Render, TestAppContext, VisualTestContext,
    accesskit::{Action, Orientation, Role as AxRole},
    px,
};

use super::*;

/// How a test row builds the widget.
type Build = fn(Tabs) -> Tabs;
use crate::{
    button::tests::press,
    button::tests::tap,
    test_support::{init_with_theme, redraw_with_sheet},
};

/// Five tabs, the third disabled, each with a panel; the app keeps the selection.
pub(crate) struct Harness {
    pub selected: Option<usize>,
    pub activation: Activation,
    pub width: Option<gpui::Pixels>,
    pub build: fn(Tabs) -> Tabs,
    pub changes: Rc<RefCell<Vec<usize>>>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let changes = self.changes.clone();
        let tabs = (self.build)(
            Tabs::new("t")
                .accessibility_label("Sections")
                .selected(self.selected)
                .activation(self.activation)
                .tabs((0..5).map(|ix| {
                    TabItem::new(format!("Tab {ix}"))
                        .disabled(ix == 2)
                        .panel(div().child(format!("Panel {ix}")))
                }))
                .on_change(move |ix, _, cx| {
                    changes.borrow_mut().push(ix);
                    view.update(cx, |this, cx| {
                        this.selected = Some(ix);
                        cx.notify();
                    });
                }),
        );
        div()
            .flex()
            .flex_col()
            .when_some(self.width, |this, width| this.w(width))
            .child(tabs)
            .child(
                crate::Button::new("after")
                    .accessibility_id("after")
                    .child("After"),
            )
    }
}

fn open(
    cx: &mut TestAppContext,
    selected: Option<usize>,
    activation: Activation,
    width: Option<gpui::Pixels>,
    build: fn(Tabs) -> Tabs,
) -> (VisualTestContext, Rc<RefCell<Vec<usize>>>) {
    cx.update(init_with_theme);
    let changes: Rc<RefCell<Vec<usize>>> = Rc::default();
    let (_, mut cx) = cx.add_window_view({
        let changes = changes.clone();
        move |_, _| Harness {
            selected,
            activation,
            width,
            build,
            changes,
        }
    });
    cx.simulate_a11y_activation();
    settle(&mut cx);
    (cx, changes)
}

/// Draws until layout-dependent pieces (the indicator) have settled.
pub(crate) fn settle(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.advance_clock(Duration::from_millis(500));
        cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        cx.run_until_parked();
    }
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// gpui-base's tab keyboard tests and APG's activation modes, through the window: (name, activation, right to
/// left, selected at start, keys after Tab enters the list, focused tab, selection requests).
#[gpui::test]
fn keyboard_roves_selects_and_skips_disabled_tabs(cx: &mut TestAppContext) {
    type Row = (
        &'static str,
        Activation,
        bool,
        usize,
        &'static [&'static str],
        &'static str,
        &'static [usize],
    );
    let rows: [Row; 10] = [
        (
            "tab_enters_on_the_selected_tab",
            Activation::Automatic,
            false,
            1,
            &[],
            "t-tab-1",
            &[],
        ),
        (
            "right moves and selects (automatic)",
            Activation::Automatic,
            false,
            0,
            &["right"],
            "t-tab-1",
            &[1],
        ),
        (
            "the disabled tab is skipped",
            Activation::Automatic,
            false,
            1,
            &["right"],
            "t-tab-3",
            &[3],
        ),
        (
            "wraps past the last tab",
            Activation::Automatic,
            false,
            4,
            &["right"],
            "t-tab-0",
            &[0],
        ),
        (
            "wraps before the first tab",
            Activation::Automatic,
            false,
            0,
            &["left"],
            "t-tab-4",
            &[4],
        ),
        (
            "end and home reach the outer tabs",
            Activation::Automatic,
            false,
            1,
            &["end", "home"],
            "t-tab-0",
            &[4, 0],
        ),
        (
            "a row ignores down",
            Activation::Automatic,
            false,
            0,
            &["down"],
            "t-tab-0",
            &[],
        ),
        (
            "manual: arrows only move focus",
            Activation::Manual,
            false,
            0,
            &["right"],
            "t-tab-1",
            &[],
        ),
        (
            "manual: enter selects",
            Activation::Manual,
            false,
            0,
            &["right", "enter"],
            "t-tab-1",
            &[1],
        ),
        (
            "right to left: left is next",
            Activation::Automatic,
            true,
            0,
            &["left"],
            "t-tab-1",
            &[1],
        ),
    ];
    for (name, activation, rtl, selected, keys, focused, changes) in rows {
        let (ref mut cx, seen) = open(cx, Some(selected), activation, None, |t| t);
        let direction = if rtl {
            crate::LayoutDirection::Rtl
        } else {
            crate::LayoutDirection::Ltr
        };
        cx.update(|_, cx| direction.set_global(cx));
        cx.update(|window, cx| window.focus_next(cx));
        settle(cx);
        for key in keys {
            press(cx, key);
        }
        settle(cx);
        assert_eq!(Tree::last(cx).focused(), Some(focused), "{name}");
        assert_eq!(seen.borrow().as_slice(), changes, "{name}");
    }
    cx.update(|cx| crate::LayoutDirection::Ltr.set_global(cx));
}

/// `tab_enters_on_the_selected_tab_and_leaves_with_one_press`: the list is one Tab stop.
#[gpui::test]
fn the_list_is_one_tab_stop(cx: &mut TestAppContext) {
    let (ref mut cx, _) = open(cx, Some(3), Activation::Automatic, None, |t| t);
    cx.update(|window, cx| window.focus_next(cx));
    settle(cx);
    assert_eq!(Tree::last(cx).focused(), Some("t-tab-3"));
    cx.update(|window, cx| window.focus_next(cx));
    settle(cx);
    assert_eq!(
        Tree::last(cx).focused(),
        Some("after"),
        "the next Tab leaves the list"
    );
}

/// `pointer_activation_and_disabled_gating_match_tabs`, with a finger too: (name, tap, tab, requests).
#[gpui::test]
fn a_click_or_tap_selects_and_a_disabled_tab_is_inert(cx: &mut TestAppContext) {
    let rows: [(&str, bool, &str, &[usize]); 4] = [
        ("click", false, "t-tab-3", &[3]),
        ("tap", true, "t-tab-4", &[4]),
        ("the disabled tab ignores a click", false, "t-tab-2", &[]),
        ("the selected tab asks nothing", false, "t-tab-0", &[]),
    ];
    for (name, finger, tab, expected) in rows {
        let (ref mut cx, seen) = open(cx, Some(0), Activation::Automatic, None, |t| t);
        let at = Tree::last(cx).bounds(tab).center();
        match finger {
            true => tap(cx, at),
            false => cx.simulate_click(at, Modifiers::none()),
        }
        settle(cx);
        assert_eq!(seen.borrow().as_slice(), expected, "{name}");
    }
}

/// `exposes_tab_accessibility_state` and `tabs_expose_tab_list_role_and_orientation`, plus the panel: the selected
/// tab controls its panel, the only one drawn.
#[gpui::test]
fn the_tree_has_the_list_its_tabs_and_the_selected_panel(cx: &mut TestAppContext) {
    let (ref mut cx, _) = open(cx, Some(1), Activation::Automatic, None, |t| t);
    let tree = Tree::last(cx);
    let node = |id: &str| tree.node(id);
    let list = node("t-list");
    assert_eq!(list.role(), AxRole::TabList);
    assert_eq!(list.label(), Some("Sections"));
    assert_eq!(list.orientation(), Some(Orientation::Horizontal));
    // (id, selected, disabled, position: AccessKit counts from 0)
    let rows = [
        ("t-tab-0", false, false, 0),
        ("t-tab-1", true, false, 1),
        ("t-tab-2", false, true, 2),
    ];
    for (id, selected, disabled, position) in rows {
        let tab = node(id);
        assert_eq!(tab.role(), AxRole::Tab, "{id}");
        assert_eq!(tab.is_selected(), Some(selected), "{id}");
        assert_eq!(tab.is_disabled(), disabled, "{id}");
        assert_eq!(tab.supports_action(Action::Click), !disabled, "{id}");
        assert_eq!(tab.position_in_set(), Some(position), "{id}");
    }
    assert_eq!(list.size_of_set(), Some(5), "the set's size is on the list");
    let panel = node("t-panel-1");
    assert_eq!(panel.role(), AxRole::TabPanel);
    assert_eq!(panel.label(), Some("Tab 1"));
    assert!(!tree.has("t-panel-0"), "only the selected panel is drawn");
    assert_eq!(node("t-tab-1").controls(), [tree.node_id("t-panel-1")]);
}

/// The indicator sits under the selected tab and slides to the next one on the theme's transition, or on the
/// app's (`TabsMotion`): (name, build, still moving 300 ms after the change).
#[gpui::test]
fn the_indicator_follows_the_selection_on_its_motion(cx: &mut TestAppContext) {
    let rows: [(&str, Build, bool); 2] = [
        ("theme motion (250 ms)", |t| t, false),
        (
            "motion override (10 s)",
            |t| {
                t.motion(|m| {
                    m.indicator(parallax_motion::Timing::new(
                        Duration::from_secs(10),
                        parallax_motion::Curves::LINEAR,
                    ))
                })
            },
            true,
        ),
    ];
    for (name, build, moving) in rows {
        let (ref mut cx, _) = open(cx, Some(0), Activation::Automatic, None, build);
        let under = |cx: &mut VisualTestContext, tab: &str| {
            let tab = Tree::last(cx).bounds(tab);
            let bar = cx.debug_bounds("tabs-indicator").expect("an indicator");
            (bar.left() - tab.left()).abs() < px(1.) && (bar.right() - tab.right()).abs() < px(1.)
        };
        assert!(under(cx, "t-tab-0"), "{name}: under the first tab");
        let at = Tree::last(cx).bounds("t-tab-3").center();
        cx.simulate_click(at, Modifiers::none());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.advance_clock(Duration::from_millis(300));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(!under(cx, "t-tab-3"), moving, "{name}: moving after 300 ms");
        if !moving {
            settle(cx);
            assert!(under(cx, "t-tab-3"), "{name}: lands under the new tab");
        }
    }
}

/// Tabs too wide for their row scroll, and the selected one is scrolled into view (Flutter's scrollable `TabBar`).
#[gpui::test]
fn an_overflowing_row_scrolls_the_selected_tab_into_view(cx: &mut TestAppContext) {
    let (ref mut cx, _) = open(cx, Some(0), Activation::Automatic, Some(px(150.)), |t| t);
    let row = Tree::last(cx).bounds("t-list");
    assert!(
        Tree::last(cx).bounds("t-tab-4").left() >= row.right(),
        "the last tab starts off screen"
    );
    let at = Tree::last(cx).bounds("t-tab-1").center();
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
    press(cx, "end");
    settle(cx);
    let tab = Tree::last(cx).bounds("t-tab-4");
    assert!(tab.right() <= row.right() + px(1.), "{tab:?} is in {row:?}");
}

/// The styling contract: a root style, a part style, a part × state style (only in its state) each take effect:
/// (name, build, tab 0's width).
#[gpui::test]
fn root_part_and_state_styles_take_effect(cx: &mut TestAppContext) {
    let rows: [(&str, Build, &str, f32); 4] = [
        ("root style", |t| t.w(px(300.)), "t-list", 300.),
        (
            "part style",
            |t| t.part(TabsPart::Tab, |s| s.w(px(120.))),
            "t-tab-0",
            120.,
        ),
        (
            "a selected style on the selected tab",
            |t| t.part_state(TabsPart::Tab, State::Selected, |s| s.w(px(140.))),
            "t-tab-0",
            140.,
        ),
        (
            "a selected style leaves other tabs",
            |t| {
                t.part_state(TabsPart::Tab, State::Selected, |s| {
                    s.w(px(140.)).min_w(px(140.))
                })
            },
            "t-tab-1",
            0.,
        ),
    ];
    for (name, build, id, width) in rows {
        let (ref mut cx, _) = open(cx, Some(0), Activation::Automatic, None, build);
        let measured = Tree::last(cx).bounds(id).size.width;
        match width {
            0. => assert!(measured < px(140.), "{name}: {measured:?}"),
            width => assert_eq!(measured, px(width), "{name}"),
        }
    }
}

#[test]
fn ids_name_tabs_and_panels() {
    assert_eq!(tab_id("t", 2), "t-tab-2");
    assert_eq!(panel_id("t", 2), "t-panel-2");
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.tabs` takes effect, and the app's own row beats
/// it. (name, build, tab 1's width)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows: [(&str, Build, f32); 2] = [
        ("the sheet's row", |t| t, 120.),
        (
            "the app's row beats it",
            |t| t.part(TabsPart::Tab, |s| s.w(px(130.))),
            130.,
        ),
    ];
    for (name, build, width) in rows {
        let (ref mut cx, _) = open(cx, Some(0), Activation::Automatic, None, build);
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            tabs: s.tabs.part(TabsPart::Tab, |s| s.w(px(120.))),
            ..s
        });
        assert_eq!(
            Tree::last(cx).bounds("t-tab-1").size.width,
            px(width),
            "{name}"
        );
    }
}
