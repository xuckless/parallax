//! AdwBanner's documented behaviour as rows (hidden by default, `revealed` shows it, the button runs its handler),
//! its status node, and the styling contract's rows.

use std::{cell::Cell, rc::Rc};

use gpui::{Modifiers, TestAppContext, accesskit::Role as A11yRole, px};

use super::*;
use crate::test_support::{a11y_node, open_still, redraw_with_sheet};

/// (name, revealed, button label, strip shown, button shown)
#[gpui::test]
fn revealed_shows_the_strip_and_its_button(cx: &mut TestAppContext) {
    let rows = [
        ("hidden by default", None, None, false, false),
        ("revealed, no button", Some(true), None, true, false),
        (
            "revealed with a button",
            Some(true),
            Some("Undo"),
            true,
            true,
        ),
        ("hidden again", Some(false), Some("Undo"), false, false),
    ];
    for (name, revealed, button, strip, shown) in rows {
        let cx = &mut open_still(cx, move || {
            Banner::new("banner")
                .title("Offline")
                .when_some(revealed, |b, r| b.revealed(r))
                .when_some(button, |b, label| b.button_label(label))
                .into_any_element()
        });
        assert_eq!(cx.debug_bounds("banner-strip").is_some(), strip, "{name}");
        assert_eq!(cx.debug_bounds("banner-button").is_some(), shown, "{name}");
    }
}

/// A status node named by the title; the button runs `on_button`.
#[gpui::test]
fn it_is_a_status_and_its_button_clicks(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let cx = &mut open_still(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            Banner::new("banner")
                .title("Offline")
                .button_label("Retry")
                .revealed(true)
                .on_button(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element()
        }
    });
    let node = a11y_node(cx, A11yRole::Status, "Offline");
    assert_eq!(node.live(), Some(Live::Polite));
    let update = cx.a11y_tree_updates().pop().expect("a tree update");
    let named = update
        .nodes
        .iter()
        .filter(|(_, n)| {
            !n.is_hidden() && (n.label() == Some("Offline") || n.value() == Some("Offline"))
        })
        .count();
    assert_eq!(named, 1, "the title is read once, as the strip's name");
    a11y_node(cx, A11yRole::Button, "Retry");
    let strip = cx.debug_bounds("banner-strip").expect("strip");
    let button = cx.debug_bounds("banner-button").expect("button");
    assert!(
        button.right() <= strip.right(),
        "the button sits in the strip"
    );
    cx.simulate_click(button.center(), Modifiers::default());
    assert_eq!(clicks.get(), 1);
}

/// The styling contract: (a) root, (b) part, (e) a theme sheet row with the app's row beating it. (name, the app's
/// row, strip height)
#[gpui::test]
fn root_part_and_sheet_styles_take_effect(cx: &mut TestAppContext) {
    let cx_ = &mut open_still(cx, || {
        Banner::new("b")
            .title("T")
            .revealed(true)
            .w(px(120.))
            .part(BannerPart::Title, |s| s.h(px(30.)))
            .into_any_element()
    });
    assert_eq!(
        cx_.debug_bounds("banner-strip").map(|b| b.size.width),
        Some(px(120.)),
        "root"
    );
    assert_eq!(
        cx_.debug_bounds("banner-title").map(|b| b.size.height),
        Some(px(30.)),
        "part"
    );
    let rows = [
        ("the sheet's row", false, px(50.)),
        ("the app's row beats it", true, px(60.)),
    ];
    for (name, own, height) in rows {
        let cx = &mut open_still(cx, move || {
            Banner::new("b")
                .title("T")
                .revealed(true)
                .when(own, |b| b.part(BannerPart::Strip, |s| s.h(px(60.))))
                .into_any_element()
        });
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            banner: s.banner.part(BannerPart::Strip, |s| s.h(px(50.))),
            ..s
        });
        assert_eq!(
            cx.debug_bounds("banner-strip").map(|b| b.size.height),
            Some(height),
            "{name}"
        );
    }
}
