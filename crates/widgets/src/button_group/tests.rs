//! Button group: Compose's pressed-item growth and release, the connected positions, React Aria's toolbar and radio
//! group keyboard and tree, selection through the app, and the styling contract.

use std::{cell::RefCell, rc::Rc};

use a11y_table::Tree;
use gpui::{
    Context, Modifiers, MouseButton, Render, TestAppContext, Toggled, VisualTestContext,
    accesskit::Role as AxRole,
};

use super::*;
use crate::{
    button::tests::press,
    tabs::tests::settle,
    test_support::{init_with_theme, redraw_with_sheet},
};

/// Day, Week, Month (the `disabled` indices; Month at first; Day with its own content when `content`), the app
/// keeping the selection `selection` builds.
struct Harness {
    selection: ButtonGroupSelection,
    disabled: Vec<usize>,
    content: bool,
    kind: ButtonGroupKind,
    picks: Rc<RefCell<Vec<usize>>>,
    sheet: StyleSheet<ButtonGroupPart>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let picks = self.picks.clone();
        let mut group = ButtonGroup::new("g")
            .accessibility_label("Range")
            .kind(self.kind)
            .selection(self.selection.clone())
            .items(
                ["Day", "Week", "Month"]
                    .into_iter()
                    .enumerate()
                    .map(|(ix, label)| {
                        let item = SegmentItem::new(label).disabled(self.disabled.contains(&ix));
                        match self.content && ix == 0 {
                            true => item.content(
                                div().debug_selector(|| "day-content".into()).size(px(12.)),
                            ),
                            false => item,
                        }
                    }),
            )
            .on_select(move |ix, _, _| picks.borrow_mut().push(ix));
        group.parts = group.parts.then(&self.sheet);
        div().w(px(400.)).flex().child(group)
    }
}

fn open(
    cx: &mut TestAppContext,
    selection: ButtonGroupSelection,
    kind: ButtonGroupKind,
    sheet: StyleSheet<ButtonGroupPart>,
) -> (
    VisualTestContext,
    Rc<RefCell<Vec<usize>>>,
    gpui::Entity<Harness>,
) {
    cx.update(|cx| {
        init_with_theme(cx);
        cx.set_reduce_motion(true);
    });
    let picks: Rc<RefCell<Vec<usize>>> = Rc::default();
    let (view, mut cx) = cx.add_window_view({
        let picks = picks.clone();
        move |_, _| Harness {
            selection,
            disabled: vec![2],
            content: false,
            kind,
            picks,
            sheet,
        }
    });
    cx.simulate_a11y_activation();
    settle(&mut cx);
    (cx, picks, view)
}

/// `ButtonGroupMeasurePolicy`'s widths, the growth rounded to whole pixels as Compose's: (name, widths, pressed,
/// progress, expected). Limit 16.
#[test]
fn a_pressed_item_grows_into_its_neighbours() {
    type Row = (&'static str, &'static [f32], usize, f32, &'static [f32]);
    let rows: [Row; 6] = [
        ("at rest", &[100., 100., 100.], 0, 0., &[100., 100., 100.]),
        (
            "the first takes 15 % from the next",
            &[100., 100., 100.],
            0,
            1.,
            &[115., 85., 100.],
        ),
        (
            "the last takes from the previous",
            &[100., 100., 100.],
            2,
            1.,
            &[100., 85., 115.],
        ),
        (
            "a middle one takes half from each side",
            &[100., 100., 100.],
            1,
            1.,
            &[92., 116., 92.],
        ),
        (
            "never more than the neighbour's padding",
            &[200., 200.],
            0,
            1.,
            &[216., 184.],
        ),
        (
            "halfway through the growth",
            &[100., 100.],
            1,
            0.5,
            &[92., 108.],
        ),
    ];
    for (name, widths, pressed, progress, expected) in rows {
        assert_eq!(grown(widths, pressed, progress, 16.), expected, "{name}");
    }
}

/// `EnlargeOnPressNode`: (name, state, input, next, growth target, steps on frames).
#[test]
fn a_press_grows_and_a_release_waits_for_three_quarters() {
    use PressInput::{Down, Frame, Up};
    let rows = [
        (
            "a press grows",
            Press::Idle,
            Down(1),
            Press::Held(1),
            1.,
            false,
        ),
        (
            "idle ignores frames",
            Press::Idle,
            Frame(0.),
            Press::Idle,
            0.,
            false,
        ),
        ("a stray release", Press::Idle, Up, Press::Idle, 0., false),
        (
            "a release keeps growing",
            Press::Held(1),
            Up,
            Press::Releasing(1),
            1.,
            true,
        ),
        (
            "held ignores frames",
            Press::Held(2),
            Frame(1.),
            Press::Held(2),
            1.,
            false,
        ),
        (
            "a second press while held moves",
            Press::Held(2),
            Down(0),
            Press::Held(0),
            1.,
            false,
        ),
        (
            "until past three quarters",
            Press::Releasing(1),
            Frame(0.5),
            Press::Releasing(1),
            1.,
            true,
        ),
        (
            "then settles",
            Press::Releasing(1),
            Frame(0.8),
            Press::Settling(1),
            0.,
            true,
        ),
        (
            "a second release while releasing",
            Press::Releasing(1),
            Up,
            Press::Releasing(1),
            1.,
            true,
        ),
        (
            "a press while releasing takes over",
            Press::Releasing(1),
            Down(2),
            Press::Held(2),
            1.,
            false,
        ),
        (
            "settled at rest",
            Press::Settling(1),
            Frame(0.),
            Press::Idle,
            0.,
            false,
        ),
        (
            "still settling",
            Press::Settling(1),
            Frame(0.3),
            Press::Settling(1),
            0.,
            true,
        ),
        (
            "a release while settling",
            Press::Settling(1),
            Up,
            Press::Settling(1),
            0.,
            true,
        ),
        (
            "another press takes over",
            Press::Settling(1),
            Down(0),
            Press::Held(0),
            1.,
            false,
        ),
    ];
    for (name, press, input, next, target, frames) in rows {
        let got = press.step(input);
        assert_eq!(got, next, "{name}");
        assert_eq!(got.target(), target, "{name}");
        assert_eq!(got.needs_frames(), frames, "{name}: frames");
    }
}

/// A connected item's position and which of its edges are joined: (count, index, position, (start, end)).
#[test]
fn positions_and_edges_by_index() {
    use Edge::{Inner, Outer};
    let rows = [
        (1, 0, Position::Only, (Outer, Outer)),
        (3, 0, Position::Leading, (Outer, Inner)),
        (3, 1, Position::Middle, (Inner, Inner)),
        (3, 2, Position::Trailing, (Inner, Outer)),
    ];
    for (count, ix, at, sides) in rows {
        assert_eq!(position(ix, count), at, "{ix} of {count}");
        assert_eq!(edges(at), sides, "{ix} of {count}: edges");
    }
}

/// React Aria's `ToggleButtonGroup`: (name, selection, group role, (item, role, toggled)).
#[gpui::test]
fn the_tree_is_a_toolbar_or_a_radio_group(cx: &mut TestAppContext) {
    type Row = (
        &'static str,
        ButtonGroupSelection,
        AxRole,
        [(&'static str, AxRole, Option<Toggled>); 2],
    );
    let rows: [Row; 3] = [
        (
            "actions",
            ButtonGroupSelection::None,
            AxRole::Toolbar,
            [("g-0", AxRole::Button, None), ("g-1", AxRole::Button, None)],
        ),
        (
            "single",
            ButtonGroupSelection::Single(Some(0)),
            AxRole::RadioGroup,
            [
                ("g-0", AxRole::RadioButton, Some(Toggled::True)),
                ("g-1", AxRole::RadioButton, Some(Toggled::False)),
            ],
        ),
        (
            "multiple",
            ButtonGroupSelection::Multiple(vec![1]),
            AxRole::Toolbar,
            [
                ("g-0", AxRole::Button, Some(Toggled::False)),
                ("g-1", AxRole::Button, Some(Toggled::True)),
            ],
        ),
    ];
    for (name, selection, group, items) in rows {
        let (ref mut cx, _, _) = open(
            cx,
            selection,
            ButtonGroupKind::Standard,
            StyleSheet::default(),
        );
        let tree = Tree::last(cx);
        assert_eq!(tree.node("g").role(), group, "{name}");
        assert_eq!(tree.node("g").label(), Some("Range"), "{name}");
        for (id, role, toggled) in items {
            assert_eq!(tree.node(id).role(), role, "{name} {id}");
            assert_eq!(tree.node(id).toggled(), toggled, "{name} {id}");
        }
    }
}

/// A [`SegmentItem`]'s content takes the place of its label text; the label stays its name. (name, content, drawn)
#[gpui::test]
fn an_items_content_replaces_its_text(cx: &mut TestAppContext) {
    let rows = [("label text", false, false), ("own content", true, true)];
    for (name, content, drawn) in rows {
        let (ref mut cx, _, view) = open(
            cx,
            ButtonGroupSelection::None,
            ButtonGroupKind::Standard,
            StyleSheet::default(),
        );
        view.update(cx, |h, cx| {
            h.content = content;
            cx.notify();
        });
        settle(cx);
        assert_eq!(cx.debug_bounds("day-content").is_some(), drawn, "{name}");
        assert_eq!(Tree::last(cx).node("g-0").label(), Some("Day"), "{name}");
    }
}

/// Clicks: (name, selection, item, picks).
#[gpui::test]
fn a_click_asks_the_app(cx: &mut TestAppContext) {
    let rows: [(&str, ButtonGroupSelection, &str, &[usize]); 5] = [
        ("an action", ButtonGroupSelection::None, "g-1", &[1]),
        (
            "single: another item",
            ButtonGroupSelection::Single(Some(0)),
            "g-1",
            &[1],
        ),
        (
            "single: the chosen item asks nothing",
            ButtonGroupSelection::Single(Some(0)),
            "g-0",
            &[],
        ),
        (
            "multiple: the chosen item flips",
            ButtonGroupSelection::Multiple(vec![0]),
            "g-0",
            &[0],
        ),
        (
            "a disabled item ignores it",
            ButtonGroupSelection::None,
            "g-2",
            &[],
        ),
    ];
    for (name, selection, item, expected) in rows {
        let (ref mut cx, picks, _) = open(
            cx,
            selection,
            ButtonGroupKind::Standard,
            StyleSheet::default(),
        );
        let at = Tree::last(cx).bounds(item).center();
        cx.simulate_click(at, Modifiers::none());
        settle(cx);
        assert_eq!(picks.borrow().as_slice(), expected, "{name}");
    }
}

/// The toolbar keyboard: arrows move focus, never the selection; the disabled item is skipped. (name, keys, focused)
#[gpui::test]
fn arrows_move_focus_only(cx: &mut TestAppContext) {
    let rows: [(&str, &[&str], &str); 4] = [
        ("tab enters on the chosen item", &[], "g-1"),
        ("right moves on, past the disabled item", &["right"], "g-0"),
        ("left moves back", &["left"], "g-0"),
        ("home", &["home"], "g-0"),
    ];
    for (name, keys, focused) in rows {
        let (ref mut cx, picks, _) = open(
            cx,
            ButtonGroupSelection::Single(Some(1)),
            ButtonGroupKind::Standard,
            StyleSheet::default(),
        );
        cx.update(|window, cx| window.focus_next(cx));
        settle(cx);
        for key in keys {
            press(cx, key);
        }
        settle(cx);
        assert_eq!(Tree::last(cx).focused(), Some(focused), "{name}");
        assert!(picks.borrow().is_empty(), "{name}");
    }
}

/// How a held press ends.
#[derive(Clone, Copy)]
enum End {
    /// The mouse lifts over the item.
    MouseUp,
    /// The app disables the item while it is held, so no mouse up reaches it.
    Disabled,
}

/// While held, a standard group's pressed item is wider and its neighbour narrower; a connected one keeps its widths.
/// However the press ends, the item goes back. (name, kind, first grows, end)
#[gpui::test]
fn a_held_item_grows_in_a_standard_group(cx: &mut TestAppContext) {
    let rows = [
        ("standard", ButtonGroupKind::Standard, true, End::MouseUp),
        ("connected", ButtonGroupKind::Connected, false, End::MouseUp),
        (
            "disabled while held",
            ButtonGroupKind::Standard,
            true,
            End::Disabled,
        ),
    ];
    for (name, kind, grows, end) in rows {
        let (ref mut cx, _, view) =
            open(cx, ButtonGroupSelection::None, kind, StyleSheet::default());
        let before = Tree::last(cx);
        let (first, second) = (before.bounds("g-0"), before.bounds("g-1"));
        cx.simulate_mouse_down(first.center(), MouseButton::Left, Modifiers::none());
        settle(cx);
        let held = Tree::last(cx);
        assert_eq!(
            held.bounds("g-0").size.width > first.size.width,
            grows,
            "{name}: pressed"
        );
        assert_eq!(
            held.bounds("g-1").size.width < second.size.width,
            grows,
            "{name}: neighbour"
        );
        match end {
            End::MouseUp => {
                cx.simulate_mouse_up(first.center(), MouseButton::Left, Modifiers::none())
            }
            End::Disabled => view.update(cx, |h, cx| {
                h.disabled.push(0);
                cx.notify();
            }),
        }
        settle(cx);
        settle(cx);
        let after = Tree::last(cx);
        assert_eq!(
            after.bounds("g-0").size.width,
            first.size.width,
            "{name}: back"
        );
    }
}

/// The styling contract: an `Item` row reaches each button, a theme sheet row too, and the app's row beats it.
/// (name, the app's row, item height: the surface's and the neutral focus ring's 2 px each side)
#[gpui::test]
fn item_rows_and_sheet_rows_take_effect(cx: &mut TestAppContext) {
    let rows = [
        ("the sheet's row", false, px(64.)),
        ("the app's row beats it", true, px(74.)),
    ];
    for (name, own, height) in rows {
        let sheet = match own {
            true => StyleSheet::default().part(ButtonGroupPart::Item, |s| s.min_h(px(70.))),
            false => StyleSheet::default(),
        };
        let (ref mut cx, _, _) = open(
            cx,
            ButtonGroupSelection::None,
            ButtonGroupKind::Connected,
            sheet,
        );
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            button_group: s
                .button_group
                .part(ButtonGroupPart::Item, |s| s.min_h(px(60.))),
            ..s
        });
        settle(cx);
        assert_eq!(Tree::last(cx).bounds("g-0").size.height, height, "{name}");
    }
}
