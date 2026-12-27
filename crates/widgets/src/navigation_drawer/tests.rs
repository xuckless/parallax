//! Navigation drawer: the vertical tab list keyboard (focus moves, Enter and Space select), clicks counting
//! destinations only, the accessibility tree, and the styling contract.

use std::{cell::RefCell, rc::Rc};

use a11y_table::Tree;
use gpui::{
    Context, Entity, Modifiers, Render, TestAppContext, VisualTestContext,
    accesskit::{Orientation, Role as AxRole},
};

use super::*;
use crate::{
    State,
    button::tests::{press, tap},
    tabs::tests::settle,
    test_support::{init_with_theme, redraw_with_sheet},
};

/// How a test row builds the drawer.
type Build = fn(NavigationDrawer) -> NavigationDrawer;

/// A headline, Inbox (badge 24), Outbox, a divider, a second headline, Drafts (disabled) and Trash; the app keeps
/// the selection.
struct Harness {
    selected: Option<usize>,
    build: Build,
    selects: Rc<RefCell<Vec<usize>>>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let selects = self.selects.clone();
        div().w(px(300.)).child((self.build)(
            NavigationDrawer::new("nav")
                .accessibility_label("Mail folders")
                .selected(self.selected)
                .headline("Mail")
                .item(NavigationDrawerItem::new("Inbox").badge("24"))
                .item(NavigationDrawerItem::new("Outbox"))
                .divider()
                .headline("Labels")
                .items([
                    NavigationDrawerItem::new("Drafts").disabled(true),
                    NavigationDrawerItem::new("Trash"),
                ])
                .on_select(move |ix, _, cx| {
                    selects.borrow_mut().push(ix);
                    view.update(cx, |this, cx| {
                        this.selected = Some(ix);
                        cx.notify();
                    });
                }),
        ))
    }
}

fn open(
    cx: &mut TestAppContext,
    selected: Option<usize>,
    build: Build,
) -> (VisualTestContext, Entity<Harness>, Rc<RefCell<Vec<usize>>>) {
    cx.update(init_with_theme);
    let selects: Rc<RefCell<Vec<usize>>> = Rc::default();
    let (view, mut cx) = cx.add_window_view({
        let selects = selects.clone();
        move |_, _| Harness {
            selected,
            build,
            selects,
        }
    });
    cx.simulate_a11y_activation();
    settle(&mut cx);
    (cx, view, selects)
}

/// APG vertical tabs with manual activation: (name, selected, keys after Tab enters, focused, selections).
#[gpui::test]
fn the_keyboard_moves_focus_and_enter_or_space_selects(cx: &mut TestAppContext) {
    type Row = (
        &'static str,
        Option<usize>,
        &'static [&'static str],
        &'static str,
        &'static [usize],
    );
    let rows: [Row; 8] = [
        (
            "tab enters on the selected item",
            Some(1),
            &[],
            "nav-1",
            &[],
        ),
        (
            "tab enters on the first with none selected",
            None,
            &[],
            "nav-0",
            &[],
        ),
        (
            "down moves without selecting, past the disabled one",
            Some(1),
            &["down"],
            "nav-3",
            &[],
        ),
        (
            "up from the first wraps to the last",
            Some(0),
            &["up"],
            "nav-3",
            &[],
        ),
        ("end and home", Some(1), &["end", "home"], "nav-0", &[]),
        (
            "left and right do nothing",
            Some(0),
            &["right", "left"],
            "nav-0",
            &[],
        ),
        (
            "enter selects the focused item",
            Some(0),
            &["down", "enter"],
            "nav-1",
            &[1],
        ),
        (
            "space selects the focused item",
            Some(0),
            &["end", "space"],
            "nav-3",
            &[3],
        ),
    ];
    for (name, selected, keys, focused, expected) in rows {
        let (ref mut cx, _, selects) = open(cx, selected, |d| d);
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

/// A click or tap selects by the index among destinations (headlines and dividers do not count); the selected item
/// asks again; a disabled one is inert. (name, finger, item, selections)
#[gpui::test]
fn clicks_and_taps_select_by_destination_index(cx: &mut TestAppContext) {
    let rows: [(&str, bool, &str, &[usize]); 4] = [
        ("click past a divider and a headline", false, "nav-3", &[3]),
        ("tap", true, "nav-1", &[1]),
        ("re-selecting the selected item", false, "nav-0", &[0]),
        ("the disabled item ignores a click", false, "nav-2", &[]),
    ];
    for (name, finger, item, expected) in rows {
        let (ref mut cx, _, selects) = open(cx, Some(0), |d| d);
        let at = Tree::last(cx).bounds(item).center();
        match finger {
            true => tap(cx, at),
            false => cx.simulate_click(at, Modifiers::none()),
        }
        settle(cx);
        assert_eq!(selects.borrow().as_slice(), expected, "{name}");
    }
}

/// A navigation landmark; each headline opens a group named by it holding a heading and its own vertical tab list,
/// which holds only tabs (WAI-ARIA: a tablist owns tabs alone). Each destination is a tab with its name, selection,
/// position over all destinations and badge.
#[gpui::test]
fn the_tree_is_a_navigation_landmark_of_tabs(cx: &mut TestAppContext) {
    let (ref mut cx, _, _) = open(cx, Some(1), |d| d);
    let tree = Tree::last(cx);
    let nav = tree.node("nav");
    assert_eq!(nav.role(), AxRole::Navigation);
    assert_eq!(nav.label(), Some("Mail folders"));
    // (id, name, selected, disabled, position: AccessKit counts from 0, ARIA's `aria-posinset` from 1)
    let rows = [
        ("nav-0", "Inbox", false, false, 0),
        ("nav-1", "Outbox", true, false, 1),
        ("nav-2", "Drafts", false, true, 2),
        ("nav-3", "Trash", false, false, 3),
    ];
    for (id, label, selected, disabled, position) in rows {
        let item = tree.node(id);
        assert_eq!(item.role(), AxRole::Tab, "{id}");
        assert_eq!(item.label(), Some(label), "{id}");
        assert_eq!(item.is_selected(), Some(selected), "{id}");
        assert_eq!(item.is_disabled(), disabled, "{id}");
        assert_eq!(item.position_in_set(), Some(position), "{id}");
    }
    assert_eq!(tree.node("nav-0").description(), Some("24"));

    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    let nodes: std::collections::HashMap<_, _> = update.nodes.iter().cloned().collect();
    let parent = |child| {
        nodes
            .iter()
            .find(|(_, node)| node.children().contains(&child))
            .map(|(id, node)| (*id, node.clone()))
            .expect("a parent")
    };
    let find = |role, label: &str| {
        nodes
            .iter()
            .find(|(_, node)| node.role() == role && node.label() == Some(label))
            .map(|(id, _)| *id)
            .expect("a node with that role and label")
    };
    // (section, its destinations): each list holds only its section's tabs, in a group named by the headline,
    // beside the headline's heading (ARIA level 2; AccessKit counts levels from 0).
    let sections = [
        ("Mail", ["Inbox", "Outbox"]),
        ("Labels", ["Drafts", "Trash"]),
    ];
    for (headline, tabs) in sections {
        let (list_id, list) = parent(find(AxRole::Tab, tabs[0]));
        assert_eq!(list.role(), AxRole::TabList, "{headline}");
        assert_eq!(
            list.orientation(),
            Some(Orientation::Vertical),
            "{headline}"
        );
        let names: Vec<_> = list
            .children()
            .iter()
            .map(|child| (nodes[child].role(), nodes[child].label()))
            .collect();
        assert_eq!(
            names,
            tabs.map(|tab| (AxRole::Tab, Some(tab))),
            "{headline}: only its tabs"
        );
        let (_, group) = parent(list_id);
        assert_eq!(
            (group.role(), group.label()),
            (AxRole::Group, Some(headline)),
            "{headline}: the group"
        );
        let heading = find(AxRole::Heading, headline);
        assert_eq!(nodes[&heading].level(), Some(1), "{headline}");
        assert!(
            group.children().contains(&heading),
            "{headline}: heading in the group"
        );
        // GPUI moves the items' set size to their container, where AccessKit reads it: all destinations.
        assert_eq!(list.size_of_set(), Some(4), "{headline}");
    }
}

/// The styling contract: (name, build, node, width): the GPUI style on the root, a part row, a state row on the
/// selected item only (Outbox is selected).
#[gpui::test]
fn part_and_state_styles_take_effect(cx: &mut TestAppContext) {
    const SELECTED_WIDER: Build = |d| {
        d.part(NavigationDrawerPart::Item, |s| s.w(px(150.)))
            .part_state(NavigationDrawerPart::Item, State::Selected, |s| {
                s.w(px(170.))
            })
    };
    let rows: [(&str, Build, &str, f32); 4] = [
        ("root style", |d| d.w(px(250.)), "nav", 250.),
        (
            "item part",
            |d| d.part(NavigationDrawerPart::Item, |s| s.w(px(150.))),
            "nav-0",
            150.,
        ),
        (
            "a selected row on the selected item",
            SELECTED_WIDER,
            "nav-1",
            170.,
        ),
        ("and not on another", SELECTED_WIDER, "nav-3", 150.),
    ];
    for (name, build, id, width) in rows {
        let (ref mut cx, _, _) = open(cx, Some(1), build);
        assert_eq!(Tree::last(cx).bounds(id).size.width, px(width), "{name}");
    }
}

/// The selected item's pill fills it, and only it; the pill and divider parts take their rows. (name, selected,
/// build, selector, its height or none drawn)
#[gpui::test]
fn the_pill_and_divider_draw_and_take_their_rows(cx: &mut TestAppContext) {
    type Row = (
        &'static str,
        Option<usize>,
        Build,
        &'static str,
        Option<f32>,
    );
    let rows: [Row; 4] = [
        (
            "the pill fills the selected item",
            Some(1),
            |d| d.part(NavigationDrawerPart::Item, |s| s.h(px(56.))),
            "navigation-drawer-indicator",
            Some(56.),
        ),
        (
            "no pill with nothing selected",
            None,
            |d| d,
            "navigation-drawer-indicator",
            None,
        ),
        (
            "an indicator row",
            Some(1),
            |d| d.part(NavigationDrawerPart::ItemIndicator, |s| s.h(px(20.))),
            "navigation-drawer-indicator",
            Some(20.),
        ),
        (
            "a divider row",
            Some(1),
            |d| d.part(NavigationDrawerPart::Divider, |s| s.h(px(4.))),
            "navigation-drawer-divider",
            Some(4.),
        ),
    ];
    for (name, selected, build, selector, height) in rows {
        let (ref mut cx, _, _) = open(cx, selected, build);
        assert_eq!(
            cx.debug_bounds(selector).map(|b| b.size.height),
            height.map(px),
            "{name}"
        );
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.navigation_drawer` takes effect, and the app's
/// own row beats it. (name, build, item width)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows: [(&str, Build, f32); 2] = [
        ("the sheet's row", |d| d, 120.),
        (
            "the app's row beats it",
            |d| d.part(NavigationDrawerPart::Item, |s| s.w(px(140.))),
            140.,
        ),
    ];
    for (name, build, width) in rows {
        let (ref mut cx, _, _) = open(cx, Some(0), build);
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            navigation_drawer: s
                .navigation_drawer
                .part(NavigationDrawerPart::Item, |s| s.w(px(120.))),
            ..s
        });
        assert_eq!(
            Tree::last(cx).bounds("nav-1").size.width,
            px(width),
            "{name}"
        );
    }
}

/// Entries to blocks: a headline opens a section, a divider stands alone, a destination joins the open section or
/// opens one without a headline; indices count destinations only. (name, entries, blocks written as text)
#[test]
fn entries_group_into_sections() {
    let item = |label: &str| Entry::Item(NavigationDrawerItem::new(label.to_string()));
    let headline = |text: &str| Entry::Headline(text.to_string().into());
    let rows: [(&str, Vec<Entry>, &str); 4] = [
        ("items alone", vec![item("a"), item("b")], "[-: 0 1]"),
        (
            "headlines and a divider",
            vec![
                headline("H"),
                item("a"),
                Entry::Divider,
                headline("K"),
                item("b"),
            ],
            "[H: 0] | [K: 1]",
        ),
        (
            "items after a divider open a section",
            vec![item("a"), Entry::Divider, item("b")],
            "[-: 0] | [-: 1]",
        ),
        ("a headline with no items", vec![headline("H")], "[H:]"),
    ];
    for (name, entries, expected) in rows {
        let text: Vec<String> = blocks(entries)
            .into_iter()
            .map(|block| match block {
                Block::Divider => "|".to_string(),
                Block::Section { headline, items } => {
                    let ixs: String = items.iter().map(|(ix, _)| format!(" {ix}")).collect();
                    format!("[{}:{ixs}]", headline.as_deref().unwrap_or("-"))
                }
            })
            .collect();
        assert_eq!(text.join(" "), expected, "{name}");
    }
}
