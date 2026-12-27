//! Cards on GPUI's test platform: a pressable card is one button (pointer, touch, Enter, screen reader), a plain
//! card a named group, a disabled one ignores input; the styling contract.

use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{
    Context, Modifiers, Render, TestAppContext, VisualTestContext,
    accesskit::{Action, Node, Role as A11yRole},
    point, px,
};
use parallax_motion::{Curves, Timing};

use super::*;
use crate::{
    button::tests::{press, tap},
    test_support::{init_with_theme, redraw_with_sheet},
    toggle_control::tests::act,
};

type Build = fn(Card) -> Card;

struct Harness {
    presses: Rc<Cell<usize>>,
    build: Build,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let presses = self.presses.clone();
        div()
            .size(px(400.))
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child((self.build)(
                Card::new("trip")
                    .accessibility_label("Lisbon trip")
                    .header("Lisbon")
                    .child("Three days by the sea")
                    .on_click(move |_, _, _| presses.set(presses.get() + 1)),
            ))
            .child(
                Card::new("note")
                    .accessibility_label("Note")
                    .child("Plain card"),
            )
            .child(
                Card::new("off")
                    .accessibility_label("Off")
                    .disabled(true)
                    .on_click(|_, _, _| {}),
            )
    }
}

fn open(cx: &mut TestAppContext, build: Build) -> (VisualTestContext, Rc<Cell<usize>>) {
    cx.update(init_with_theme);
    let presses = Rc::new(Cell::new(0));
    let (_, mut cx) = cx.add_window_view({
        let presses = presses.clone();
        move |_, _| Harness { presses, build }
    });
    cx.simulate_a11y_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (cx, presses)
}

fn find(cx: &mut VisualTestContext, label: &str) -> Node {
    cx.a11y_tree_updates()
        .pop()
        .expect("a tree update")
        .nodes
        .into_iter()
        .map(|(_, node)| node)
        .find(|node| node.label() == Some(label))
        .expect("a node with the label")
}

fn size(cx: &mut VisualTestContext, label: &str) -> (f32, f32) {
    let bounds = find(cx, label).bounds().expect("bounds");
    let scale = cx.update(|window, _| window.scale_factor()) as f64;
    (
        ((bounds.x1 - bounds.x0) / scale) as f32,
        ((bounds.y1 - bounds.y0) / scale) as f32,
    )
}

/// (label, role, disabled): a pressable card is a button, a plain one a group, a disabled one a disabled button.
#[gpui::test]
fn roles_follow_what_the_card_does(cx: &mut TestAppContext) {
    let (ref mut cx, _) = open(cx, |card| card);
    let rows = [
        ("Lisbon trip", A11yRole::Button, false),
        ("Note", A11yRole::Group, false),
        ("Off", A11yRole::Group, true),
    ];
    for (label, role, disabled) in rows {
        let node = find(cx, label);
        assert_eq!(node.role(), role, "{label}");
        assert_eq!(node.is_disabled(), disabled, "{label}");
    }
}

/// A pressable card is pressed by a click, a tap, Enter (after Tab) and a screen reader's Click.
#[gpui::test]
fn a_pressable_card_presses_by_every_input(cx: &mut TestAppContext) {
    let (ref mut cx, presses) = open(cx, |card| card);
    let at = point(px(100.), px(40.));
    cx.simulate_click(at, Modifiers::default());
    tap(cx, at);
    cx.update(|window, cx| window.focus_next(cx));
    press(cx, "enter");
    act(cx, "Lisbon trip", Action::Click, None);
    assert_eq!(presses.get(), 4);
}

/// The styling contract: (a) a root style, (b) a part style, (c) a part × state style (only while hovered) and (d) a
/// motion override each take effect.
#[gpui::test]
fn root_part_and_state_styles_and_motion_take_effect(cx: &mut TestAppContext) {
    // (name, build, hover first, the card's width, its least height: the 100 px content alone)
    type Row = (&'static str, Build, bool, (Option<f32>, Option<f32>));
    let rows: [Row; 4] = [
        (
            "root style",
            |card| card.w(px(200.)),
            false,
            (Some(200.), None),
        ),
        (
            "part style",
            |card| card.part(CardPart::Content, |s| s.min_h(px(100.))),
            false,
            (None, Some(101.)),
        ),
        (
            "a state style outside its state does nothing",
            |card| card.part_state(CardPart::Root, State::Hovered, |s| s.w(px(150.))),
            false,
            (Some(360.), None),
        ),
        (
            "hovered",
            |card| card.part_state(CardPart::Root, State::Hovered, |s| s.w(px(150.))),
            true,
            (Some(150.), None),
        ),
    ];
    for (name, build, hover, (width, height)) in rows {
        let (ref mut cx, _) = open(cx, build);
        if hover {
            cx.simulate_mouse_move(point(px(100.), px(40.)), None, Modifiers::default());
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        let (w, h) = size(cx, "Lisbon trip");
        if let Some(width) = width {
            assert_eq!(w, width, "{name}: width");
        }
        if let Some(height) = height {
            assert!(h >= height, "{name}: height {h}");
        }
    }

    // (d): a 2 s highlight still moves 300 ms after the pointer enters; the theme's 100 ms one has landed.
    for (slow, moving) in [(false, false), (true, true)] {
        let build: Build = match slow {
            true => |card| {
                card.motion(|m| m.highlight(Timing::new(Duration::from_secs(2), Curves::LINEAR)))
            },
            false => |card| card,
        };
        let (ref mut cx, _) = open(cx, build);
        cx.simulate_mouse_move(point(px(100.), px(40.)), None, Modifiers::default());
        for _ in 0..20 {
            cx.advance_clock(Duration::from_millis(16));
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let frames = cx.update(|window, cx| window.run_next_frame_callbacks(cx));
        assert_eq!(frames > 0, moving, "slow highlight {slow}");
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.card` takes effect, and the app's own row beats
/// it. (name, build, the card's width)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows: [(&str, Build, f32); 2] = [
        ("the sheet's row", |card| card, 200.),
        (
            "the app's row beats it",
            |card| card.part(CardPart::Root, |s| s.w(px(250.))),
            250.,
        ),
    ];
    for (name, build, width) in rows {
        let (ref mut cx, _) = open(cx, build);
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            card: s.card.part(CardPart::Root, |s| s.w(px(200.))),
            ..s
        });
        assert_eq!(size(cx, "Lisbon trip").0, width, "{name}");
    }
}
