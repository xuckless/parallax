//! The audit's gaps (Wave 19 fix round) and the multi-line field, on the test platform: one named row per case.

use std::time::Duration;

use gpui::accesskit::{Invalid, Role};
use gpui::{
    Context, Edges, Entity, IntoElement, Pixels, Render, ScrollHandle, TestAppContext,
    TextInputConfiguration, Window, WindowInsets, div, prelude::*, px,
};
use parallax_ext::text_selection::Selection;

use super::super::keys::Chord;
use super::super::{CursorBlink, TextFieldPart};
use super::{Step, TextField, TextFieldEvent, field, open, run};
use crate::ActiveTheme as _;
use crate::part_tokens::LabelPlacement;
use crate::state_style::State;

/// The field's own state after `steps`, read through `read`.
fn after<T>(
    cx: &mut TestAppContext,
    build: impl FnOnce(TextField) -> TextField + 'static,
    steps: &[Step],
    read: impl FnOnce(&TextField) -> T,
) -> T {
    let (form, ref mut cx) = open(cx, build);
    run(&form, cx, steps);
    // A scroll the caret asked for applies on the next frame (the test platform draws on demand).
    cx.update(|window, _| window.refresh());
    cx.run_until_parked_with_frame();
    field(&form, cx).read_with(cx, |field, _| read(field))
}

/// The field's node, with a screen reader running.
fn a11y_node(cx: &mut gpui::VisualTestContext) -> gpui::accesskit::Node {
    cx.simulate_a11y_activation();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked_with_frame();
    super::node(cx)
}

/// Long text scrolls inside a single-line field: the caret stays within the field (the audit's clip bug).
#[gpui::test]
fn long_text_scrolls_to_keep_the_caret_in_view(cx: &mut TestAppContext) {
    let long =
        "an address long enough to run well past the field's right edge, twice over at least";
    let rows: [(&str, Vec<Step>, bool); 3] = [
        ("typing to the end scrolls", vec![Step::Type(long)], true),
        (
            "home scrolls back",
            vec![Step::Type(long), Step::Keys("home")],
            false,
        ),
        ("short text never scrolls", vec![Step::Type("ab")], false),
    ];
    for (row, steps, scrolled) in rows {
        let (scroll, caret_inside) = after(
            cx,
            |field| field,
            &steps,
            |field| {
                let bounds = field.last_bounds.expect("drawn");
                let caret = field.layout().local(
                    field.selection.extent,
                    parallax_ext::text_selection::Affinity::Downstream,
                );
                let x = field.last_origin.x + caret.x;
                (
                    -field.scroll.offset().x,
                    x >= bounds.left() && x <= bounds.right(),
                )
            },
        );
        assert_eq!(scroll > px(0.), scrolled, "{row}: scroll {scroll:?}");
        assert!(caret_inside, "{row}: the caret left the field");
    }
}

/// Focus and Blur events, programmatic focus and selection (the audit's Focus/Blur and focus rows).
#[gpui::test]
fn focus_blur_and_programmatic_selection(cx: &mut TestAppContext) {
    let (form, ref mut cx) = open(cx, |field| field);
    run(&form, cx, &[Step::Type("hello")]);
    let field = field(&form, cx);
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked_with_frame();
    cx.update(|window, cx| field.update(cx, |field, cx| field.focus(window, cx)));
    cx.run_until_parked_with_frame();
    cx.update(|window, cx| {
        field.update(cx, |field, cx| {
            // Past the end and inside no character: clamped.
            field.set_selection(
                Selection {
                    base: 1,
                    extent: 99,
                },
                window,
                cx,
            )
        })
    });
    cx.run_until_parked_with_frame();
    let events: Vec<TextFieldEvent> = form.read_with(cx, |form, _| {
        form.events
            .iter()
            .filter(|event| matches!(event, TextFieldEvent::Focus | TextFieldEvent::Blur))
            .cloned()
            .collect()
    });
    // `open` focuses it first.
    assert_eq!(
        events,
        [
            TextFieldEvent::Focus,
            TextFieldEvent::Blur,
            TextFieldEvent::Focus
        ]
    );
    let selection = field.read_with(cx, |field, _| field.selection);
    assert_eq!(selection, Selection { base: 1, extent: 5 });
}

/// The error state and helper text reach the accessibility node; a required field says so.
#[gpui::test]
fn invalid_required_and_described(cx: &mut TestAppContext) {
    type Build = Box<dyn FnOnce(TextField) -> TextField>;
    let rows: Vec<(&str, Build, Option<&str>, bool, bool)> = vec![
        ("plain", Box::new(|field| field), None, false, false),
        (
            "helper text is the description",
            Box::new(|field: TextField| field.description("We never share it")),
            Some("We never share it"),
            false,
            false,
        ),
        (
            "an error replaces the helper text and marks it invalid",
            Box::new(|field: TextField| field.description("help").invalid("Enter an email")),
            Some("Enter an email"),
            true,
            false,
        ),
        (
            "required",
            Box::new(|field: TextField| field.required(true)),
            None,
            false,
            true,
        ),
    ];
    for (row, build, description, invalid, required) in rows {
        let (_form, ref mut cx) = open(cx, build);
        let node = a11y_node(cx);
        assert_eq!(node.description(), description, "{row}");
        assert_eq!(node.invalid() == Some(Invalid::True), invalid, "{row}");
        assert_eq!(node.is_required(), required, "{row}");
    }
}

/// A reveal button flips a password field at runtime: the drawn text and the node's role follow.
#[gpui::test]
fn secure_flips_at_runtime(cx: &mut TestAppContext) {
    let (form, ref mut cx) = open(cx, |field| {
        field.configuration(TextInputConfiguration {
            secure: true,
            ..TextInputConfiguration::default()
        })
    });
    run(&form, cx, &[Step::Type("pw")]);
    let field = field(&form, cx);
    assert_eq!(a11y_node(cx).role(), Role::PasswordInput);
    cx.update(|window, cx| field.update(cx, |field, cx| field.set_secure(false, window, cx)));
    cx.run_until_parked_with_frame();
    let drawn = field.read_with(cx, |field, _| {
        field.last_layout.as_ref().map(|shaped| shaped.text())
    });
    assert_eq!(drawn.as_deref(), Some("pw"));
    assert_eq!(a11y_node(cx).role(), Role::TextInput);
}

/// The caret blinks every 500 ms while focused, stays on while typing, and a steady policy never blinks.
#[gpui::test]
fn the_caret_blinks(cx: &mut TestAppContext) {
    let rows: [(&str, Option<CursorBlink>, bool); 2] = [
        ("Flutter's 500 ms blink", None, false),
        (
            "a steady caret (motion override)",
            Some(CursorBlink::Steady),
            true,
        ),
    ];
    for (row, policy, visible_after) in rows {
        let (form, ref mut cx) = open(cx, move |field| match policy {
            Some(policy) => field.motion(move |motion| motion.caret_blink(policy)),
            None => field,
        });
        run(&form, cx, &[Step::Type("a")]);
        let field = field(&form, cx);
        let visible = |cx: &mut gpui::VisualTestContext| {
            field.read_with(cx, |field, cx| field.blink.read(cx).visible())
        };
        assert!(visible(cx), "{row}: on after typing");
        // The typing pause (300 ms) ends in a blink off.
        cx.advance_clock(Duration::from_millis(400));
        cx.run_until_parked_with_frame();
        assert_eq!(visible(cx), visible_after, "{row}: after a blink");
    }
}

/// The field is at least the touch-target minimum tall (Flutter's 48 px field), as a button's hit area.
#[gpui::test]
fn at_least_a_touch_target_tall(cx: &mut TestAppContext) {
    let (form, ref mut cx) = open(cx, |field| field);
    run(&form, cx, &[]);
    let target = cx.update(|_, cx| cx.theme().size.min_touch_target);
    let bounds = a11y_node(cx).bounds().expect("the field has bounds");
    assert!(
        bounds.height() >= f64::from(f32::from(target)) - 0.5,
        "{bounds:?}"
    );
}

/// A column taller than the window, scrolling, with a field below the fold.
struct Column {
    field: Entity<TextField>,
    scroll: ScrollHandle,
}

impl Render for Column {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("column")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(div().h(px(2000.)))
            .child(div().w(px(300.)).child(self.field.clone()))
            .child(div().h(px(2000.)))
    }
}

/// Focusing a field below the fold scrolls the column to it; the on-screen keyboard rising over it scrolls it
/// above the keyboard (Flutter's `showOnScreen` with `scrollPadding`, patch 0111).
#[gpui::test]
fn a_focused_field_is_scrolled_into_view(cx: &mut TestAppContext) {
    cx.update(crate::test_support::init_with_theme);
    let (column, ref mut cx) = cx.add_window_view(|_, cx| Column {
        field: cx.new(|cx| TextField::new("field", cx)),
        scroll: ScrollHandle::new(),
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked_with_frame();
    let (field, scroll) = column.read_with(cx, |column, _| {
        (column.field.clone(), column.scroll.clone())
    });
    assert_eq!(scroll.offset().y, px(0.));
    cx.update(|window, cx| field.update(cx, |field, cx| field.focus(window, cx)));
    cx.run_until_parked_with_frame();
    // The scroll applies on the frame after the request (GPUI's test platform draws frames on demand).
    let next_frame = |cx: &mut gpui::VisualTestContext| {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked_with_frame();
    };
    next_frame(cx);
    let viewport = cx.update(|window, _| window.viewport_size());
    let shown = |cx: &mut gpui::VisualTestContext, bottom: Pixels| {
        field.read_with(cx, |field, _| {
            let bounds = field.last_bounds.expect("drawn");
            bounds.top() >= px(0.) && bounds.bottom() <= bottom
        })
    };
    assert!(scroll.offset().y < px(0.), "focus scrolled the column");
    assert!(shown(cx, viewport.height), "the field is on screen");
    let keyboard = viewport.height / 2.;
    cx.simulate_insets_change(WindowInsets {
        ime: Edges {
            bottom: keyboard,
            ..Edges::default()
        },
        ..WindowInsets::default()
    });
    cx.run_until_parked_with_frame();
    next_frame(cx);
    assert!(
        shown(cx, viewport.height - keyboard),
        "the field is above the keyboard"
    );
}

/// A multi-line field: wraps, grows between its least and most rows, Enter breaks lines, the submit chord submits,
/// and its node is a multi-line text input with one run per line.
#[gpui::test]
fn multi_line_rows(cx: &mut TestAppContext) {
    type Build = Box<dyn FnOnce(TextField) -> TextField>;
    let multi = |min, max| -> Build {
        Box::new(move |field: TextField| field.multi_line(min, max, Some(Chord::Secondary)))
    };
    // (row, field, steps, text, rows of text, rows shown).
    type Row = (&'static str, Build, Vec<Step>, &'static str, usize, usize);
    let rows: Vec<Row> = vec![
        ("empty: its least rows", multi(3, Some(5)), vec![], "", 1, 3),
        (
            "enter breaks the line",
            multi(1, Some(5)),
            vec![Step::Type("a"), Step::Keys("enter"), Step::Type("b")],
            "a\nb",
            2,
            2,
        ),
        (
            "shift-enter breaks the line too",
            multi(1, Some(5)),
            vec![Step::Type("a"), Step::Keys("shift-enter")],
            "a\n",
            2,
            2,
        ),
        (
            "the submit chord submits",
            multi(1, Some(5)),
            vec![Step::Type("a"), Step::Keys("ctrl-enter")],
            "a",
            1,
            1,
        ),
        (
            "long text wraps and grows to its most rows, then scrolls",
            multi(1, Some(3)),
            vec![Step::Type(
                "every word here wraps at the field's width so the field grows a row for each line it makes until \
                 it reaches its most rows and then the text scrolls inside it",
            )],
            "",
            4,
            3,
        ),
        (
            "a pasted line break is kept",
            multi(1, None),
            vec![Step::Commit("one\r\ntwo")],
            "one\ntwo",
            2,
            2,
        ),
    ];
    for (row, build, steps, text, text_rows, shown_rows) in rows {
        let (form, ref mut cx) = open(cx, build);
        run(&form, cx, &steps);
        let field = field(&form, cx);
        let (content, rows, height, line) = field.read_with(cx, |field, _| {
            let shaped = field.last_layout.clone();
            (
                field.content.clone(),
                shaped.as_ref().map_or(1, |shaped| shaped.rows.len()),
                field.last_bounds.expect("drawn").size.height,
                shaped.map_or(px(0.), |shaped| shaped.line_height),
            )
        });
        if !text.is_empty() {
            assert_eq!(content, text, "{row}");
        }
        assert!(rows >= text_rows, "{row}: {rows} rows");
        if line > px(0.) {
            assert_eq!(height, line * shown_rows as f32, "{row}: height");
        }
        let node = a11y_node(cx);
        assert_eq!(node.role(), Role::MultilineTextInput, "{row}");
    }
}

/// Up and Down move by visual line in a multi-line field, keeping the column.
#[gpui::test]
fn vertical_moves_keep_the_column(cx: &mut TestAppContext) {
    let (form, ref mut cx) = open(cx, |field| field.multi_line(1, None, None));
    run(&form, cx, &[Step::Set("abcdef\nab\nabcdef")]);
    let field = field(&form, cx);
    cx.update(|window, cx| {
        field.update(cx, |field, cx| {
            field.set_selection(Selection::collapsed(5), window, cx)
        })
    });
    let mut carets = Vec::new();
    for keys in ["down", "down", "up"] {
        cx.simulate_keystrokes(keys);
        carets.push(field.read_with(cx, |field, _| field.selection.extent));
    }
    // Column 5 → the short line's end (9) → column 5 again on the third line (15) → back to the short line's end.
    assert_eq!(carets, [9, 15, 9]);
}

/// The styling contract: a root style, a part style, a part × state style and a motion override each take effect.
#[gpui::test]
fn styles_and_motion_take_effect(cx: &mut TestAppContext) {
    let red = gpui::red();
    let (form, ref mut cx) = open(cx, move |field| {
        field
            .w(px(250.))
            .part(TextFieldPart::Caret, move |style| style.bg(red).w(px(5.)))
            .part_state(TextFieldPart::Selection, State::Focused, move |style| {
                style.bg(red)
            })
            .motion(|motion| motion.caret_blink(CursorBlink::Steady))
    });
    run(&form, cx, &[Step::Type("ab")]);
    let field = field(&form, cx);
    let (width, looks, policy) = cx.update(|window, cx| {
        let field = field.read(cx);
        let width = field.last_bounds.expect("drawn").size.width;
        (
            width,
            field.part_looks(window, cx),
            field.blink.read(cx).policy(),
        )
    });
    assert!(width < px(250.), "root width: {width:?}");
    assert_eq!(looks.caret, red, "caret part");
    assert_eq!(looks.caret_width, px(5.), "caret part width");
    assert_eq!(looks.selection, red, "selection part while focused");
    assert_eq!(policy, CursorBlink::Steady, "motion override");
}

/// A field's motions come to rest: rendering it again does not restart them, so an idle window asks for no frames.
#[gpui::test]
fn motions_rest_when_nothing_changes(cx: &mut TestAppContext) {
    type Build = fn(TextField) -> TextField;
    // (name, builder, a theme with a floating label, the text typed in)
    let rows: [(&str, Build, bool, &str); 4] = [
        ("plain", |field| field, false, ""),
        ("invalid", |field| field.invalid("Required"), false, ""),
        ("floating label", |field| field.label("Name"), true, ""),
        (
            "floating label, floated",
            |field| field.label("Name"),
            true,
            "Ada",
        ),
    ];
    for (row, build, floating, text) in rows {
        let (form, ref mut cx) = open(cx, build);
        if floating {
            cx.update(|window, cx| {
                let mut theme = cx.theme().clone();
                theme.parts.field.label = LabelPlacement::Floating { notch: false };
                theme.set(cx);
                window.draw(cx).clear(cx);
            });
        }
        let field = field(&form, cx);
        if !text.is_empty() {
            cx.update(|window, cx| field.update(cx, |f, cx| f.set_text(text, window, cx)));
        }
        // Every turn longer than the longest of the field's motions, with the field rendered again in each.
        for _ in 0..4 {
            cx.advance_clock(Duration::from_secs(1));
            field.update(cx, |_, cx| cx.notify());
            cx.run_until_parked_with_frame();
        }
        let moving = field.read_with(cx, |field, _| {
            (
                field.outline.motion.is_animating(),
                field.error_opacity.motion.is_animating(),
                field.floated.motion.is_animating(),
            )
        });
        assert_eq!(moving, (false, false, false), "{row}");
    }
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.text_field` takes effect, and the app's own row
/// beats it. (name, the app's row, the caret's width)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows = [
        ("the sheet's row", false, px(3.)),
        ("the app's row beats it", true, px(5.)),
    ];
    for (name, own, width) in rows {
        let (form, ref mut cx) = open(cx, move |field| match own {
            true => field.part(TextFieldPart::Caret, |style| style.w(px(5.))),
            false => field,
        });
        crate::test_support::redraw_with_sheet(cx, |s| crate::ThemeStyles {
            text_field: s
                .text_field
                .part(TextFieldPart::Caret, |style| style.w(px(3.))),
            ..s
        });
        let field = field(&form, cx);
        let caret = cx.update(|window, cx| field.read(cx).part_looks(window, cx).caret_width);
        assert_eq!(caret, width, "{name}");
    }
}
