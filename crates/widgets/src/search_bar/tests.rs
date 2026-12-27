//! Search bar: the search box node, submitting the query, the magnifier focusing the field, and the styling contract.

use std::{cell::RefCell, rc::Rc};

use a11y_table::Tree;
use gpui::{
    AppContext as _, Context, Focusable as _, Modifiers, Render, TestAppContext, VisualTestContext,
    accesskit::Role as AxRole,
};

use super::*;
use crate::{
    button::tests::press,
    tabs::tests::settle,
    test_support::{init_with_theme, redraw_with_sheet},
};

/// How a test row builds the bar.
type Build = fn(SearchBar) -> SearchBar;

/// A bar around a field with the placeholder "Search"; the queries it submitted.
struct Harness {
    field: Entity<TextField>,
    build: Build,
    submits: Rc<RefCell<Vec<SharedString>>>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let submits = self.submits.clone();
        div()
            .w(px(300.))
            .child((self.build)(SearchBar::new("bar", &self.field).on_submit(
                move |query, _, _| submits.borrow_mut().push(query),
            )))
    }
}

fn open(
    cx: &mut TestAppContext,
    build: Build,
) -> (
    VisualTestContext,
    Entity<TextField>,
    Rc<RefCell<Vec<SharedString>>>,
) {
    cx.update(init_with_theme);
    let submits: Rc<RefCell<Vec<SharedString>>> = Rc::default();
    let (view, mut cx) = cx.add_window_view({
        let submits = submits.clone();
        move |_, cx| Harness {
            field: cx.new(|cx| TextField::new("query", cx).placeholder("Search")),
            build,
            submits,
        }
    });
    cx.simulate_a11y_activation();
    settle(&mut cx);
    let field = view.read_with(&cx, |this, _| this.field.clone());
    (cx, field, submits)
}

/// The input is a search box, named by the bar's label, else hinted by its placeholder. (name, build, name read)
#[gpui::test]
fn the_input_is_a_search_box(cx: &mut TestAppContext) {
    let rows: [(&str, Build, Option<&str>); 2] = [
        (
            "named by the bar",
            |b| b.accessibility_label("Mail"),
            Some("Mail"),
        ),
        ("unnamed: the placeholder hints", |b| b, None),
    ];
    for (name, build, label) in rows {
        let (ref mut cx, _, _) = open(cx, build);
        let tree = Tree::last(cx);
        let node = tree.node("query");
        assert_eq!(node.role(), AxRole::SearchInput, "{name}");
        assert_eq!(node.label(), label, "{name}");
        assert_eq!(node.placeholder(), Some("Search"), "{name}");
    }
}

/// Enter in the field submits its text, empty or not. (name, text, queries submitted)
#[gpui::test]
fn enter_submits_the_query(cx: &mut TestAppContext) {
    let rows: [(&str, &str, &[&str]); 2] = [
        ("a query", "cats", &["cats"]),
        ("an empty query", "", &[""]),
    ];
    for (name, text, expected) in rows {
        let (ref mut cx, field, submits) = open(cx, |b| b);
        cx.update(|window, cx| {
            field.update(cx, |field, cx| {
                field.set_text(text, window, cx);
                field.focus(window, cx);
            })
        });
        settle(cx);
        press(cx, "enter");
        settle(cx);
        let submits = submits.borrow();
        let submitted: Vec<&str> = submits.iter().map(|q| q.as_ref()).collect();
        assert_eq!(submitted, expected, "{name}");
    }
}

/// A click on the drawn magnifier focuses the field (Flutter's bar tap); an app's leading element does its own.
/// (name, build, focused after the click)
#[gpui::test]
fn the_magnifier_focuses_the_field(cx: &mut TestAppContext) {
    let rows: [(&str, Build, bool); 2] = [
        ("the magnifier", |b| b, true),
        (
            "an app's leading element",
            |b| b.leading(div().size_full()),
            false,
        ),
    ];
    for (name, build, focused) in rows {
        let (ref mut cx, field, _) = open(cx, build);
        let at = cx.debug_bounds("search-bar-leading").expect(name).center();
        cx.simulate_click(at, Modifiers::none());
        settle(cx);
        let handle = cx.update(|_, cx| field.focus_handle(cx));
        assert_eq!(
            cx.update(|window, _| handle.is_focused(window)),
            focused,
            "{name}"
        );
    }
}

/// The styling contract: each part's row takes effect, `Input`'s on the field's box, and the GPUI style on the root.
/// (name, build, selector, its height)
#[gpui::test]
fn part_styles_take_effect(cx: &mut TestAppContext) {
    let rows: [(&str, Build, &str, f32); 5] = [
        ("root style", |b| b.min_h(px(72.)), "search-bar", 72.),
        (
            "root part",
            |b| b.part(SearchBarPart::Root, |s| s.min_h(px(70.))),
            "search-bar",
            70.,
        ),
        (
            "an input row reaches the field's box",
            |b| b.part(SearchBarPart::Input, |s| s.min_h(px(90.))),
            "search-bar",
            90.,
        ),
        (
            "leading part",
            |b| b.part(SearchBarPart::Leading, |s| s.size(px(40.))),
            "search-bar-leading",
            40.,
        ),
        (
            "trailing part",
            |b| {
                b.trailing(div().size(px(10.)))
                    .part(SearchBarPart::Trailing, |s| s.h(px(30.)))
            },
            "search-bar-trailing",
            30.,
        ),
    ];
    for (name, build, selector, height) in rows {
        let (ref mut cx, _, _) = open(cx, build);
        assert_eq!(
            cx.debug_bounds(selector).map(|b| b.size.height),
            Some(px(height)),
            "{name}"
        );
    }
}

/// The theme sheet: a row in `theme.styles.search_bar` takes effect, and the app's own row beats it. (name, build,
/// bar height)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows: [(&str, Build, f32); 2] = [
        ("the sheet's row", |b| b, 64.),
        (
            "the app's row beats it",
            |b| b.part(SearchBarPart::Root, |s| s.h(px(80.))),
            80.,
        ),
    ];
    for (name, build, height) in rows {
        let (ref mut cx, _, _) = open(cx, build);
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            search_bar: s.search_bar.part(SearchBarPart::Root, |s| s.h(px(64.))),
            ..s
        });
        assert_eq!(
            cx.debug_bounds("search-bar").map(|b| b.size.height),
            Some(px(height)),
            "{name}"
        );
    }
}
