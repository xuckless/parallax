//! Tab bar and tab stacks: the tab list keyboard, clicks, taps and re-selection, the accessibility tree, safe areas,
//! hiding on scroll, the rail, one navigator per tab keeping its pages, re-selecting popping to the root, and the
//! styling contract.

use std::{cell::RefCell, rc::Rc, time::Duration};

use a11y_table::Tree;
use gpui::{
    Context, Edges, FocusHandle, Modifiers, Render, TestAppContext, VisualTestContext,
    WindowInsets,
    accesskit::{Orientation, Role as AxRole},
    point,
};
use parallax_motion::navigator::Route;

use super::*;

/// How a test row builds the widget.
type Build = fn(TabBar) -> TabBar;
use crate::{
    button::tests::{press, tap},
    tabs::tests::settle,
    test_support::{init_with_theme, redraw_with_sheet},
};

/// Four items, the third disabled, the second with a badge; the app keeps the selection.
struct Harness {
    selected: usize,
    scroll: ScrollHandle,
    build: fn(TabBar) -> TabBar,
    selects: Rc<RefCell<Vec<usize>>>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let selects = self.selects.clone();
        let items = ["Home", "Inbox", "Files", "Me"].map(|label| {
            let item = TabBarItem::new(label).disabled(label == "Files");
            match label {
                "Inbox" => item.badge("3").badge_label("3 unread"),
                _ => item,
            }
        });
        div().size_full().flex().flex_col().justify_end().child(
            (self.build)(
                TabBar::new("bar")
                    .debug_selector(|| "bar".into())
                    .accessibility_label("Sections")
                    .selected(self.selected)
                    .items(items)
                    .on_select(move |ix, _, cx| {
                        selects.borrow_mut().push(ix);
                        view.update(cx, |this, cx| {
                            this.selected = ix;
                            cx.notify();
                        });
                    }),
            )
            .hide_on_scroll(&self.scroll),
        )
    }
}

fn open(
    cx: &mut TestAppContext,
    selected: usize,
    build: fn(TabBar) -> TabBar,
) -> (VisualTestContext, Entity<Harness>, Rc<RefCell<Vec<usize>>>) {
    cx.update(init_with_theme);
    let selects: Rc<RefCell<Vec<usize>>> = Rc::default();
    let (view, mut cx) = cx.add_window_view({
        let selects = selects.clone();
        move |_, _| Harness {
            selected,
            scroll: ScrollHandle::new(),
            build,
            selects,
        }
    });
    cx.simulate_a11y_activation();
    settle(&mut cx);
    (cx, view, selects)
}

/// APG tabs keys on the bar and the rail: (name, build, selected, keys after Tab enters, focused, requests).
#[gpui::test]
fn the_keyboard_moves_along_the_bar(cx: &mut TestAppContext) {
    type Row = (
        &'static str,
        Build,
        usize,
        &'static [&'static str],
        &'static str,
        &'static [usize],
    );
    let rows: [Row; 7] = [
        (
            "tab enters on the selected item",
            |b| b,
            1,
            &[],
            "bar-item-1",
            &[],
        ),
        (
            "right selects the next, past the disabled one",
            |b| b,
            1,
            &["right"],
            "bar-item-3",
            &[3],
        ),
        (
            "end and home",
            |b| b,
            1,
            &["end", "home"],
            "bar-item-0",
            &[3, 0],
        ),
        (
            "manual: arrows move, enter selects",
            |b| b.activation(Activation::Manual),
            0,
            &["right", "enter"],
            "bar-item-1",
            &[1],
        ),
        (
            "a rail moves with down",
            |b| b.rail(true),
            0,
            &["down"],
            "bar-item-1",
            &[1],
        ),
        (
            "a rail ignores right",
            |b| b.rail(true),
            0,
            &["right"],
            "bar-item-0",
            &[],
        ),
        (
            "an expanded wide rail moves with down",
            |b| b.layout(TabBarLayout::WideRail(Expansion::Expanded)),
            0,
            &["down"],
            "bar-item-1",
            &[1],
        ),
    ];
    for (name, build, selected, keys, focused, expected) in rows {
        let (ref mut cx, _, selects) = open(cx, selected, build);
        cx.update(|window, cx| window.focus_next(cx));
        settle(cx);
        for key in keys {
            press(cx, key);
        }
        settle(cx);
        assert_eq!(Tree::last(cx).focused(), Some(focused), "{name}");
        assert_eq!(selects.borrow().as_slice(), expected, "{name}");
    }
}

/// A click or tap selects; on the selected item it asks again (re-selection pops a stack to its root); a disabled
/// item is inert. (name, finger, item, requests)
#[gpui::test]
fn clicks_and_taps_select_and_reselect(cx: &mut TestAppContext) {
    let rows: [(&str, bool, &str, &[usize]); 4] = [
        ("click", false, "bar-item-3", &[3]),
        ("tap", true, "bar-item-1", &[1]),
        ("re-selecting the selected item", true, "bar-item-0", &[0]),
        (
            "the disabled item ignores a click",
            false,
            "bar-item-2",
            &[],
        ),
    ];
    for (name, finger, item, expected) in rows {
        let (ref mut cx, _, selects) = open(cx, 0, |b| b);
        let at = Tree::last(cx).bounds(item).center();
        match finger {
            true => tap(cx, at),
            false => cx.simulate_click(at, Modifiers::none()),
        }
        settle(cx);
        assert_eq!(selects.borrow().as_slice(), expected, "{name}");
    }
}

#[gpui::test]
fn the_tree_is_a_tab_list(cx: &mut TestAppContext) {
    let (ref mut cx, _, _) = open(cx, 0, |b| b);
    let tree = Tree::last(cx);
    let list = tree.node("bar");
    assert_eq!(list.role(), AxRole::TabList);
    assert_eq!(list.label(), Some("Sections"));
    assert_eq!(list.orientation(), Some(Orientation::Horizontal));
    let rows = [
        ("bar-item-0", "Home", true, false),
        ("bar-item-1", "Inbox", false, false),
        ("bar-item-2", "Files", false, true),
    ];
    for (id, label, selected, disabled) in rows {
        let item = tree.node(id);
        assert_eq!(item.role(), AxRole::Tab, "{id}");
        assert_eq!(item.label(), Some(label), "{id}");
        assert_eq!(item.is_selected(), Some(selected), "{id}");
        assert_eq!(item.is_disabled(), disabled, "{id}");
    }
    assert_eq!(tree.node("bar-item-1").description(), Some("3 unread"));
}

/// The bar sits above the bottom safe area (home indicator), the rail beside the start one; both keep their
/// items' hit areas at least the touch target. (name, build, inset edges, bar size along its edge)
#[gpui::test]
fn the_bar_and_the_rail_keep_clear_of_the_safe_area(cx: &mut TestAppContext) {
    let (ref mut cx, _, _) = open(cx, 0, |b| b);
    let insets = WindowInsets {
        safe_area: Edges {
            bottom: px(34.),
            left: px(20.),
            ..Edges::default()
        },
        ..WindowInsets::default()
    };
    cx.simulate_insets_change(insets.clone());
    settle(cx);
    let bar = cx.debug_bounds("bar").expect("the bar");
    // It floats its margin above the edge, inside the home indicator's strip.
    assert_eq!(bar.size.height, px(60. + 20.));
    let item = Tree::last(cx).bounds("bar-item-0");
    assert!(
        item.bottom() <= bar.bottom() - px(20.),
        "{item:?} above its margin"
    );
    assert!(
        item.size.height >= px(48.) && item.size.width >= px(48.),
        "{item:?}"
    );

    let (ref mut cx, _, _) = open(cx, 0, |b| b.rail(true));
    cx.simulate_insets_change(insets);
    settle(cx);
    let rail = cx.debug_bounds("bar").expect("the rail");
    assert_eq!(rail.size.width, px(20. + 20. + 60.));
    assert!(Tree::last(cx).bounds("bar-item-0").left() >= px(20. + 20.));
    assert_eq!(
        Tree::last(cx).node("bar").orientation(),
        Some(Orientation::Vertical)
    );
}

/// A wide rail: collapsed as slim as a rail, expanded as wide as its longest label beside its icon; a header sits above
/// a rail's items and a bottom bar ignores it. (name, build, a rail, label beside the icon, header shown)
#[gpui::test]
fn a_wide_rail_widens_and_puts_labels_beside_icons(cx: &mut TestAppContext) {
    type Row = (&'static str, Build, bool, bool, bool);
    let rows: [Row; 4] = [
        (
            "collapsed",
            |b| b.layout(TabBarLayout::WideRail(Expansion::Collapsed)),
            true,
            false,
            false,
        ),
        (
            "expanded",
            |b| b.layout(TabBarLayout::WideRail(Expansion::Expanded)),
            true,
            true,
            false,
        ),
        (
            "a rail's header",
            |b| {
                b.layout(TabBarLayout::WideRail(Expansion::Expanded))
                    .header(div().debug_selector(|| "header".into()).size(px(40.)))
            },
            true,
            true,
            true,
        ),
        (
            "a bottom bar ignores the header",
            |b| b.header(div().debug_selector(|| "header".into()).size(px(40.))),
            false,
            false,
            false,
        ),
    ];
    for (name, build, is_rail, beside, header) in rows {
        let (ref mut cx, _, _) = open(cx, 0, build);
        if is_rail {
            let rail = cx.debug_bounds("bar").expect("the rail");
            assert_eq!(rail.size.width > px(20. + 60.), beside, "{name}: {rail:?}");
            let item = Tree::last(cx).bounds("bar-item-0");
            assert_eq!(item.size.height, px(48.), "{name}: {item:?}");
            assert_eq!(item.size.width > px(48.), beside, "{name}: {item:?}");
        }
        let header_bounds = cx.debug_bounds("header");
        assert_eq!(header_bounds.is_some(), header, "{name}: header");
        if let Some(header_bounds) = header_bounds {
            let first = Tree::last(cx).bounds("bar-item-0");
            assert!(first.top() >= header_bounds.bottom() + px(24.), "{name}");
        }
    }
}

/// `hide_on_scroll`: the bar slides away as the content scrolls forward and returns on a scroll back.
#[gpui::test]
fn the_bar_hides_on_scroll(cx: &mut TestAppContext) {
    let (ref mut cx, view, _) = open(cx, 0, |b| b);
    let rows = [(0., 80.), (30., 50.), (500., 0.), (470., 30.)];
    for (offset, height) in rows {
        view.update(cx, |this, cx| {
            this.scroll.set_offset(point(px(0.), px(-offset)));
            cx.notify();
        });
        settle(cx);
        assert_eq!(
            cx.debug_bounds("bar").map(|b| b.size.height),
            Some(px(height)),
            "offset {offset}"
        );
    }
}

/// The styling contract and `TabBarMotion`: (name, build, item 0's width) and the pill's growth.
#[gpui::test]
fn root_part_state_and_motion_take_effect(cx: &mut TestAppContext) {
    let rows: [(&str, Build, &str, f32); 3] = [
        ("root style", |b| b.w(px(320.)), "bar", 320.),
        (
            "part style",
            |b| b.part(TabBarPart::Item, |s| s.flex_none().w(px(70.))),
            "bar-item-1",
            70.,
        ),
        (
            "a selected style on the selected item only",
            |b| {
                b.part(TabBarPart::Item, |s| s.flex_none().w(px(70.)))
                    .part_state(TabBarPart::Item, State::Selected, |s| s.w(px(90.)))
            },
            "bar-item-0",
            90.,
        ),
    ];
    for (name, build, id, width) in rows {
        let (ref mut cx, _, _) = open(cx, 0, build);
        assert_eq!(Tree::last(cx).bounds(id).size.width, px(width), "{name}");
    }

    // In a theme that marks the chosen item with a pill, it slides to the new tab on the theme's transition, or the app's: done in 300 ms on the theme's, still
    // on its way on a 10 s one.
    let motions: [(&str, Build, bool); 2] = [
        ("theme", |b| b, true),
        (
            "10 s pill",
            |b| {
                b.motion(|m| {
                    m.indicator(parallax_motion::Timing::new(
                        Duration::from_secs(10),
                        parallax_motion::Curves::LINEAR,
                    ))
                })
            },
            false,
        ),
    ];
    for (name, build, arrived) in motions {
        let (ref mut cx, _, _) = open(cx, 0, build);
        cx.update(|_, cx| {
            let mut theme = cx.theme().clone();
            theme.size.nav.item_mark = crate::ItemMark::Pill;
            theme.set(cx);
        });
        settle(cx);
        let at = Tree::last(cx).bounds("bar-item-3").center();
        cx.simulate_click(at, Modifiers::none());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.advance_clock(Duration::from_millis(300));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let pill = cx.debug_bounds("tab-bar-indicator").expect("a pill");
        assert_eq!(
            (pill.center().x - at.x).abs() < px(1.),
            arrived,
            "{name}: {pill:?}"
        );
    }
}

/// Two tabs of stacks, each page a labelled node: which pages show, by accessibility id.
struct Stacks {
    stacks: Entity<TabStacks>,
}

fn named_page(name: &'static str) -> Route {
    Route::new(move |_, _, _| {
        div()
            .id(name)
            .accessibility_id(name)
            .role(Role::Group)
            .aria_label(name)
            .size_full()
            .into_any_element()
    })
    .name(name)
}

impl Render for Stacks {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.stacks.clone())
    }
}

/// `TabStacks`: switching tabs keeps each stack's pages, only the shown stack is in the tree, and re-selecting the
/// shown tab pops it to its root (React Navigation, `CupertinoTabScaffold`).
#[gpui::test]
fn tab_stacks_keep_each_stack_and_reselect_pops_to_the_root(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let (view, ref mut cx) = cx.add_window_view(|_, cx| Stacks {
        stacks: cx.new(|cx| TabStacks::new([named_page("home"), named_page("inbox")], cx)),
    });
    cx.simulate_a11y_activation();
    settle(cx);
    let stacks = view.read_with(cx, |this, _| this.stacks.clone());
    let shown = |cx: &mut VisualTestContext| {
        let tree = Tree::last(cx);
        ["home", "home-detail", "inbox"]
            .into_iter()
            .filter(|id| tree.has(id))
            .collect::<Vec<_>>()
    };
    assert_eq!(shown(cx), ["home"]);

    // Push a page on the home stack, switch away and back: it is still there.
    let home = stacks.read_with(cx, |stacks, _| stacks.navigators()[0].clone());
    cx.update(|window, cx| {
        home.update(cx, |nav, cx| {
            // Nobody waits for the page's result.
            drop(nav.push::<()>(named_page("home-detail"), window, cx));
        })
    });
    settle(cx);
    assert!(shown(cx).contains(&"home-detail"));
    cx.update(|window, cx| stacks.update(cx, |stacks, cx| stacks.select(1, window, cx)));
    settle(cx);
    assert_eq!(shown(cx), ["inbox"]);
    assert_eq!(stacks.read_with(cx, |s, _| s.selected()), 1);
    cx.update(|window, cx| stacks.update(cx, |stacks, cx| stacks.select(0, window, cx)));
    settle(cx);
    assert!(
        shown(cx).contains(&"home-detail"),
        "the home stack kept its page"
    );
    assert!(!shown(cx).contains(&"inbox"));

    // Re-selecting the shown tab pops it to its root.
    cx.update(|window, cx| stacks.update(cx, |stacks, cx| stacks.select(0, window, cx)));
    settle(cx);
    assert_eq!(shown(cx), ["home"]);
    assert_eq!(home.read_with(cx, |nav, _| nav.routes().len()), 1);

    // An index past the last tab is ignored.
    cx.update(|window, cx| stacks.update(cx, |stacks, cx| stacks.select(7, window, cx)));
    assert_eq!(stacks.read_with(cx, |s, _| s.selected()), 0);
}

/// `TabStacks` focus (`CupertinoTabScaffold`'s per-tab `FocusScope`): switching tabs moves focus into the shown tab
/// (its first focusable) and gives a tab its focused element back. One row per step, in order.
#[gpui::test]
fn tab_stacks_move_focus_with_the_shown_tab(cx: &mut TestAppContext) {
    cx.update(init_with_theme);
    let buttons: Vec<FocusHandle> =
        cx.update(|cx| (0..2).map(|_| cx.focus_handle().tab_stop(true)).collect());
    let page = |name: &'static str, button: &FocusHandle| {
        let button = button.clone();
        Route::new(move |_, _, _| {
            div()
                .size_full()
                .child(div().id(name).track_focus(&button).size_10())
                .into_any_element()
        })
    };
    let roots = [page("home", &buttons[0]), page("inbox", &buttons[1])];
    let (view, ref mut cx) = cx.add_window_view(|_, cx| Stacks {
        stacks: cx.new(|cx| TabStacks::new(roots, cx)),
    });
    settle(cx);
    let stacks = view.read_with(cx, |this, _| this.stacks.clone());
    cx.update(|window, cx| window.focus(&buttons[0], cx));
    type Step = fn(&Entity<TabStacks>, &mut Window, &mut App);
    // The tab button that has focus once the step settled.
    let rows: [(&str, Step, usize); 3] = [
        (
            "switch: the new tab's first focusable",
            |s, window, cx| s.update(cx, |s, cx| s.select(1, window, cx)),
            1,
        ),
        (
            "back: the first tab's button again",
            |s, window, cx| s.update(cx, |s, cx| s.select(0, window, cx)),
            0,
        ),
        (
            "and the second tab's",
            |s, window, cx| s.update(cx, |s, cx| s.select(1, window, cx)),
            1,
        ),
    ];
    for (name, step, expected) in rows {
        cx.update(|window, cx| step(&stacks, window, cx));
        settle(cx);
        let focused = cx.update(|window, cx| window.focused(cx));
        assert_eq!(focused.as_ref(), Some(&buttons[expected]), "{name}");
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.tab_bar` takes effect, and the app's own row
/// beats it. (name, build, item 1's width)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows: [(&str, Build, f32); 2] = [
        ("the sheet's row", |b| b, 70.),
        (
            "the app's row beats it",
            |b| b.part(TabBarPart::Item, |s| s.w(px(80.))),
            80.,
        ),
    ];
    for (name, build, width) in rows {
        let (ref mut cx, _, _) = open(cx, 0, build);
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            tab_bar: s
                .tab_bar
                .part(TabBarPart::Item, |s| s.flex_none().w(px(70.))),
            ..s
        });
        assert_eq!(
            Tree::last(cx).bounds("bar-item-1").size.width,
            px(width),
            "{name}"
        );
    }
}
