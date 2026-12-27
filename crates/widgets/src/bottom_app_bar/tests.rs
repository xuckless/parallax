//! The bottom app bar's rows: actions from the start and the button at the end, its toolbar node, the bottom safe
//! area, and the styling contract.

use gpui::{Edges, TestAppContext, WindowInsets, accesskit::Role as A11yRole, px};

use super::*;
use crate::test_support::{a11y_node, open_still, redraw_with_sheet};
use crate::{Button, ButtonVariant};

fn bar(fab: bool) -> BottomAppBar {
    BottomAppBar::new("bar")
        .label("Actions")
        .action(
            Button::new("one")
                .accessibility_label("One")
                .debug_selector(|| "one".into()),
        )
        .action(Button::new("two").accessibility_label("Two"))
        .when(fab, |bar| {
            bar.fab(
                Button::new("add")
                    .variant(ButtonVariant::Fab)
                    .accessibility_label("Add")
                    .debug_selector(|| "add".into()),
            )
        })
}

/// (name, with a button) → (button shown, the first action at the start, the button at the end)
#[gpui::test]
fn actions_start_and_the_button_ends(cx: &mut TestAppContext) {
    for (name, fab) in [("actions only", false), ("actions and a button", true)] {
        let cx = &mut open_still(cx, move || bar(fab).w(px(300.)).into_any_element());
        let root = cx.debug_bounds("bottom-app-bar").expect("bar");
        let one = cx.debug_bounds("one").expect("first action");
        assert!(
            one.left() - root.left() < px(20.),
            "{name}: first action at the start"
        );
        let add = cx.debug_bounds("add");
        assert_eq!(add.is_some(), fab, "{name}");
        if let Some(add) = add {
            assert!(
                root.right() - add.right() < px(20.),
                "{name}: button at the end"
            );
        }
    }
}

/// A toolbar node named by its label, holding the actions.
#[gpui::test]
fn it_is_a_named_toolbar(cx: &mut TestAppContext) {
    let cx = &mut open_still(cx, || bar(true).into_any_element());
    a11y_node(cx, A11yRole::Toolbar, "Actions");
    a11y_node(cx, A11yRole::Button, "Add");
}

/// The styling contract: root, part, a theme sheet row and the app's row beating it. (name, the app's row, height)
#[gpui::test]
fn root_part_and_sheet_styles_take_effect(cx: &mut TestAppContext) {
    let cx_ = &mut open_still(cx, || {
        bar(false)
            .w(px(240.))
            .part(BottomAppBarPart::Actions, |s| s.h(px(30.)))
            .into_any_element()
    });
    assert_eq!(
        cx_.debug_bounds("bottom-app-bar").map(|b| b.size.width),
        Some(px(240.)),
        "root"
    );
    assert_eq!(
        cx_.debug_bounds("bottom-app-bar-actions")
            .map(|b| b.size.height),
        Some(px(30.)),
        "part"
    );
    let rows = [
        ("the sheet's row", false, px(80.)),
        ("the app's row beats it", true, px(90.)),
    ];
    for (name, own, height) in rows {
        let cx = &mut open_still(cx, move || {
            bar(false)
                .when(own, |b| b.part(BottomAppBarPart::Root, |s| s.h(px(90.))))
                .into_any_element()
        });
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            bottom_app_bar: s
                .bottom_app_bar
                .part(BottomAppBarPart::Root, |s| s.h(px(80.))),
            ..s
        });
        assert_eq!(
            cx.debug_bounds("bottom-app-bar").map(|b| b.size.height),
            Some(height),
            "{name}"
        );
    }
}

/// The safe area sits below the sheet's height, as Compose pads outside its 80: a `Root h(80)` row keeps the bar 80
/// and the whole element grows by the inset. (name, bottom inset, element height, bar height)
#[gpui::test]
fn the_safe_area_sits_below_the_bar(cx: &mut TestAppContext) {
    let rows = [("no inset", 0., 80., 80.), ("a 24 inset", 24., 104., 80.)];
    for (name, inset, outer, row) in rows {
        let cx = &mut open_still(cx, || bar(true).into_any_element());
        cx.simulate_insets_change(WindowInsets {
            safe_area: Edges {
                bottom: px(inset),
                ..Edges::default()
            },
            ..WindowInsets::default()
        });
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            bottom_app_bar: s
                .bottom_app_bar
                .part(BottomAppBarPart::Root, |s| s.h(px(80.))),
            ..s
        });
        let mut height = |selector| cx.debug_bounds(selector).map(|b| b.size.height);
        assert_eq!(height("bottom-app-bar"), Some(px(outer)), "{name}: element");
        assert_eq!(height("bottom-app-bar-row"), Some(px(row)), "{name}: bar");
    }
}
