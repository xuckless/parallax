//! The expander's `state × event → next` table, its header node and keys, the enable switch, and the styling
//! contract's rows.

use std::{cell::Cell, rc::Rc};

use gpui::{Modifiers, TestAppContext, accesskit::Role as A11yRole, px};

use super::*;
use crate::test_support::{a11y_node, open_still, redraw_with_sheet};

/// Every (state, event) pair, rejected ones included.
#[test]
fn disclosure_follows_its_table() {
    use Disclosure::*;
    use DisclosureEvent::*;
    let rows = [
        ("collapsed, header: expands", Collapsed, Toggle, Expanded),
        ("expanded, header: collapses", Expanded, Toggle, Collapsed),
        ("off, header: rejected", Off, Toggle, Off),
        ("off, switch on: expands", Off, Enable, Expanded),
        (
            "collapsed, switch on: no change",
            Collapsed,
            Enable,
            Collapsed,
        ),
        ("expanded, switch on: no change", Expanded, Enable, Expanded),
        ("off, switch off: no change", Off, Disable, Off),
        ("collapsed, switch off", Collapsed, Disable, Off),
        ("expanded, switch off: collapses", Expanded, Disable, Off),
    ];
    for (name, state, event, next) in rows {
        assert_eq!(state.next(event), next, "{name}");
    }
}

fn expander(
    state: Disclosure,
    seen: Rc<Cell<Option<Disclosure>>>,
) -> impl Fn() -> gpui::AnyElement {
    move || {
        let seen = seen.clone();
        Expander::new("wifi")
            .title("Wi-Fi")
            .subtitle("Connected")
            .state(state)
            .enable_switch(true)
            .on_change(move |next, _, _| seen.set(Some(next)))
            .child(
                div()
                    .debug_selector(|| "inside".into())
                    .h(px(40.))
                    .child("Network"),
            )
            .into_any_element()
    }
}

/// (name, state, input, next reported, content shown)
#[gpui::test]
fn the_header_and_switch_report_the_next_state(cx: &mut TestAppContext) {
    let rows = [
        (
            "click collapsed",
            Disclosure::Collapsed,
            "click",
            Some(Disclosure::Expanded),
            false,
        ),
        (
            "click expanded",
            Disclosure::Expanded,
            "click",
            Some(Disclosure::Collapsed),
            true,
        ),
        ("click off: nothing", Disclosure::Off, "click", None, false),
        (
            "enter collapsed",
            Disclosure::Collapsed,
            "enter",
            Some(Disclosure::Expanded),
            false,
        ),
        (
            "space expanded",
            Disclosure::Expanded,
            "space",
            Some(Disclosure::Collapsed),
            true,
        ),
        (
            "switch off",
            Disclosure::Expanded,
            "switch",
            Some(Disclosure::Off),
            true,
        ),
        (
            "switch on",
            Disclosure::Off,
            "switch",
            Some(Disclosure::Expanded),
            false,
        ),
    ];
    for (name, state, input, next, shown) in rows {
        let seen = Rc::new(Cell::new(None));
        let cx = &mut open_still(cx, expander(state, seen.clone()));
        assert_eq!(
            cx.debug_bounds("inside").is_some(),
            shown,
            "{name}: content"
        );
        let header = cx.debug_bounds("expander-header").expect("header");
        match input {
            "click" => cx.simulate_click(header.center(), Modifiers::default()),
            "switch" => {
                let at = gpui::point(px(190.), header.center().y);
                cx.simulate_click(at, Modifiers::default())
            }
            key => {
                cx.simulate_click(header.center(), Modifiers::default());
                seen.set(None);
                cx.update(|window, cx| window.draw(cx).clear(cx));
                crate::button::tests::press(cx, key);
            }
        }
        assert_eq!(seen.get(), next, "{name}");
    }
}

/// The header is a button named by the title, expanded while the row is and disabled while it is off. (state,
/// expanded, disabled)
#[gpui::test]
fn the_header_reads_expanded_and_disabled(cx: &mut TestAppContext) {
    let rows = [
        (Disclosure::Collapsed, false, false),
        (Disclosure::Expanded, true, false),
        (Disclosure::Off, false, true),
    ];
    for (state, expanded, disabled) in rows {
        let cx = &mut open_still(cx, expander(state, Rc::default()));
        let node = a11y_node(cx, A11yRole::Button, "Wi-Fi");
        assert_eq!(node.is_expanded(), Some(expanded), "{state:?}");
        assert_eq!(node.is_disabled(), disabled, "{state:?}");
    }
}

/// The styling contract: (b) a part, (c) a part × state style only in its state, (e) a theme sheet row with the
/// app's row beating it.
#[gpui::test]
fn part_state_and_sheet_styles_take_effect(cx: &mut TestAppContext) {
    for (state, height) in [
        (Disclosure::Collapsed, px(20.)),
        (Disclosure::Expanded, px(30.)),
    ] {
        let cx = &mut open_still(cx, move || {
            Expander::new("e")
                .title("T")
                .state(state)
                .part(ExpanderPart::Title, |s| s.h(px(20.)))
                .part_state(ExpanderPart::Title, State::Open, |s| s.h(px(30.)))
                .into_any_element()
        });
        assert_eq!(
            cx.debug_bounds("expander-title").map(|b| b.size.height),
            Some(height),
            "{state:?}"
        );
    }
    for (name, own, size) in [("sheet", false, px(14.)), ("app beats it", true, px(18.))] {
        let cx = &mut open_still(cx, move || {
            Expander::new("e")
                .title("T")
                .when(own, |e| e.part(ExpanderPart::Arrow, |s| s.size(px(18.))))
                .into_any_element()
        });
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            expander: s.expander.part(ExpanderPart::Arrow, |s| s.size(px(14.))),
            ..s
        });
        assert_eq!(
            cx.debug_bounds("expander-arrow").map(|b| b.size.width),
            Some(size),
            "{name}"
        );
    }
}
