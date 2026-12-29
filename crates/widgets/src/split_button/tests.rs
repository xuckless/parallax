//! The split button's two halves: the main action clicks, the arrow opens the menu and has a menu popup, the
//! arrow sits at the end in either direction, and the styling contract's rows.

use std::{cell::Cell, rc::Rc};

use gpui::{
    Modifiers, TestAppContext,
    accesskit::{HasPopup, Role as A11yRole},
};

use super::*;
use crate::{
    MenuItem,
    test_support::{open_still, redraw_with_sheet},
};

fn split(clicks: Rc<Cell<u32>>) -> impl Fn() -> gpui::AnyElement {
    move || {
        let clicks = clicks.clone();
        SplitButton::new("open")
            .label("Open")
            .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
            .items([MenuItem::new("Open in New Window")])
            .into_any_element()
    }
}

/// The main half runs its action; the arrow opens the menu instead. (name, half, clicks, menu open)
#[gpui::test]
fn each_half_does_its_own_thing(cx: &mut TestAppContext) {
    let rows = [
        ("main", "split-button-main", 1, false),
        ("arrow", "split-button-arrow", 0, true),
    ];
    for (name, half, clicks, open) in rows {
        let count = Rc::new(Cell::new(0));
        let cx = &mut open_still(cx, split(count.clone()));
        let at = cx.debug_bounds(half).expect(half).center();
        cx.simulate_click(at, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(count.get(), clicks, "{name}: clicks");
        assert_eq!(
            cx.debug_bounds("menu-item:Open in New Window").is_some(),
            open,
            "{name}: menu"
        );
    }
}

/// A group of two buttons; the arrow is named and has a menu popup.
#[gpui::test]
fn it_is_a_group_of_two_buttons(cx: &mut TestAppContext) {
    let cx = &mut open_still(cx, split(Rc::default()));
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    let find = |role, label: &str| {
        update
            .nodes
            .iter()
            .map(|(_, node)| node)
            .find(|node| node.role() == role && node.label() == Some(label))
            .expect("a node with that role and label")
            .clone()
    };
    find(A11yRole::Group, "Open");
    assert_eq!(find(A11yRole::Button, "Open").has_popup(), None, "main");
    assert_eq!(
        find(A11yRole::Button, "More options").has_popup(),
        Some(HasPopup::Menu),
        "arrow"
    );
}

/// The arrow sits at the main action's end: after it in left to right, before it in right to left.
#[gpui::test]
fn the_arrow_sits_at_the_end(cx: &mut TestAppContext) {
    for (rtl, arrow_after) in [(false, true), (true, false)] {
        let cx = &mut open_still(cx, split(Rc::default()));
        cx.update(|window, cx| {
            match rtl {
                true => LayoutDirection::Rtl,
                false => LayoutDirection::Ltr,
            }
            .set_global(cx);
            window.draw(cx).clear(cx);
        });
        let main = cx.debug_bounds("split-button-main").expect("main");
        let arrow = cx.debug_bounds("split-button-arrow").expect("arrow");
        assert_eq!(arrow.left() >= main.right(), arrow_after, "rtl {rtl}");
        cx.update(|_, cx| LayoutDirection::Ltr.set_global(cx));
    }
}

/// The styling contract: (b) a part, (e) a theme sheet row with the app's row beating it. (name, app row, separator
/// width)
#[gpui::test]
fn part_and_sheet_styles_take_effect(cx: &mut TestAppContext) {
    let rows = [
        ("the sheet's row", false, gpui::px(3.)),
        ("the app's row beats it", true, gpui::px(5.)),
    ];
    for (name, own, width) in rows {
        let cx = &mut open_still(cx, move || {
            SplitButton::new("s")
                .label("Go")
                .when(own, |b| {
                    b.part(SplitButtonPart::Separator, |s| s.w(gpui::px(5.)))
                })
                .into_any_element()
        });
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            split_button: s
                .split_button
                .part(SplitButtonPart::Separator, |s| s.w(gpui::px(3.))),
            ..s
        });
        assert_eq!(
            cx.debug_bounds("split-button-separator")
                .map(|b| b.size.width),
            Some(width),
            "{name}"
        );
    }
}

/// The arrow's padding is a default under the forwarded rows: a sheet row on the arrow sets its width.
#[gpui::test]
fn an_arrow_row_beats_its_padding(cx: &mut TestAppContext) {
    let cx = &mut open_still(cx, || SplitButton::new("s").label("Go").into_any_element());
    redraw_with_sheet(cx, |s| crate::ThemeStyles {
        split_button: s.split_button.part(SplitButtonPart::Arrow, |s| {
            s.px(gpui::px(20.)).min_w(gpui::px(0.))
        }),
        ..s
    });
    let arrow = cx.debug_bounds("split-button-arrow").expect("arrow");
    assert!(arrow.size.width >= gpui::px(48.), "{:?}", arrow.size.width);
}

/// The `Joint` row rounds the joined edges in either direction: the main action's end and the arrow's start, so a
/// look writes no physical corners. Square without a row. (name, direction, joint radius, main's rounded corners,
/// arrow's) with corners as [top left, top right, bottom right, bottom left].
#[test]
fn the_joint_rounds_the_joined_edges() {
    let rows = [
        (
            "left to right",
            LayoutDirection::Ltr,
            4.,
            [false, true, true, false],
            [true, false, false, true],
        ),
        (
            "right to left",
            LayoutDirection::Rtl,
            4.,
            [true, false, false, true],
            [false, true, true, false],
        ),
        (
            "square without a row",
            LayoutDirection::Ltr,
            0.,
            [false, true, true, false],
            [true, false, false, true],
        ),
    ];
    for (name, direction, radius, main_set, arrow_set) in rows {
        let sheet = StyleSheet::default();
        let joint = match radius > 0. {
            true => sheet.part(SplitButtonPart::Joint, |s| s.rounded(px(radius))),
            false => sheet,
        }
        .resolve(SplitButtonPart::Joint, &[]);
        let (main, arrow) = joined_rows(direction, &joint, px(8.), px(0.));
        for (half, sheet, set) in [("main", main, main_set), ("arrow", arrow, arrow_set)] {
            let radii = sheet.resolve(ButtonPart::Surface, &[]).corner_radii;
            let corners = [
                radii.top_left,
                radii.top_right,
                radii.bottom_right,
                radii.bottom_left,
            ];
            let expected = set.map(|on| on.then_some(AbsoluteLength::from(px(radius))));
            assert_eq!(corners, expected, "{name}: {half}");
        }
    }
}
