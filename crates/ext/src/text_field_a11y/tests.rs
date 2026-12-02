use std::ops::Range;

use gpui::accesskit::{
    Action, ActionData, ActionRequest, Node, NodeId, Role, TextPosition, TextSelection, TreeId,
};
use gpui::{
    Bounds, Context, EntityInputHandler, FocusHandle, InteractiveElement as _, IntoElement,
    PASSWORD_MASKING_CHARACTER, Pixels, Point, Render, StatefulInteractiveElement as _,
    TestAppContext, TextInputConfiguration, UTF16Selection, VisualTestContext, Window, div,
};

use super::{Editing, FieldText, TextFieldA11yExt as _};
use crate::text_selection::Lines;

fn text(text: &str, password: bool, lines: Lines) -> FieldText {
    FieldText {
        text: text.to_string(),
        selection: None,
        password,
        lines,
    }
}

/// (row, text, lines, runs).
#[test]
fn run_rows() {
    let rows: [(&str, &str, Lines, &[&str]); 5] = [
        ("an empty field has one empty run", "", Lines::Single, &[""]),
        (
            "a single line is one run, line breaks and all",
            "a\nb",
            Lines::Single,
            &["a\nb"],
        ),
        (
            "each line is a run that keeps its break",
            "ab\ncd",
            Lines::Multi,
            &["ab\n", "cd"],
        ),
        (
            "a trailing break leaves an empty last line",
            "ab\n",
            Lines::Multi,
            &["ab\n", ""],
        ),
        ("an empty multi-line field", "", Lines::Multi, &[""]),
    ];
    for (name, value, lines, runs) in rows {
        assert_eq!(text(value, false, lines).runs(), runs, "{name}");
    }
}

/// (row, text, lines, UTF-16 offset, (run, character)); each also maps back.
#[test]
fn position_rows() {
    let rows = [
        ("the start", "ab\ncd", Lines::Multi, 0, (0, 0)),
        ("before the line break", "ab\ncd", Lines::Multi, 2, (0, 2)),
        (
            "after the line break: the next line's start",
            "ab\ncd",
            Lines::Multi,
            3,
            (1, 0),
        ),
        ("the end", "ab\ncd", Lines::Multi, 5, (1, 2)),
        (
            "after an emoji (two UTF-16 units, one character)",
            "a\u{1f44d}b",
            Lines::Single,
            3,
            (0, 2),
        ),
        (
            "the end of an empty last line",
            "ab\n",
            Lines::Multi,
            3,
            (1, 0),
        ),
    ];
    for (name, value, lines, offset, position) in rows {
        let field = text(value, false, lines);
        assert_eq!(field.position(offset), position, "{name}");
        assert_eq!(field.offset(position.0, position.1), offset, "{name}: back");
    }
}

/// A minimal ASCII field on the input handler.
struct Field {
    text: String,
    selection: Range<usize>,
    secure: bool,
    editing: Editing,
    focus: FocusHandle,
}

impl EntityInputHandler for Field {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        self.text.get(range).map(str::to_string)
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.selection.clone(),
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range.unwrap_or(self.selection.clone());
        self.text.replace_range(range.clone(), text);
        let caret = range.start + text.len();
        self.selection = caret..caret;
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace_text_in_range(range, text, window, cx);
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        None
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selection = range;
        cx.notify();
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.text.len())
    }

    fn text_input_configuration(
        &mut self,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> TextInputConfiguration {
        TextInputConfiguration {
            secure: self.secure,
            ..TextInputConfiguration::default()
        }
    }
}

impl Render for Field {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = self.focus.clone();
        div()
            .id("field")
            .track_focus(&focus)
            .aria_label("Name")
            .text_field_a11y(self, Lines::Single, self.editing, window, cx)
    }
}

fn open<'a>(
    cx: &'a mut TestAppContext,
    value: &str,
    secure: bool,
    editing: Editing,
) -> &'a mut VisualTestContext {
    let value = value.to_string();
    let (_, cx) = cx.add_window_view(move |_, cx| Field {
        selection: value.len()..value.len(),
        text: value,
        secure,
        editing,
        focus: cx.focus_handle(),
    });
    cx.simulate_a11y_activation();
    cx
}

/// The field's node and its one run, from the last tree update.
fn field(cx: &mut VisualTestContext) -> ((NodeId, Node), (NodeId, Node)) {
    let nodes = cx.a11y_tree_updates().pop().expect("a tree update").nodes;
    let find = |role: fn(Role) -> bool| nodes.iter().find(|(_, node)| role(node.role())).cloned();
    (
        find(|role| matches!(role, Role::TextInput | Role::PasswordInput)).expect("the field"),
        find(|role| role == Role::TextRun).expect("its run"),
    )
}

fn act(cx: &mut VisualTestContext, action: Action, target: NodeId, data: ActionData) {
    cx.simulate_a11y_action(ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: target,
        data: Some(data),
    });
}

/// The field's node: role, value, run and caret; then each editing action through the input handler.
#[gpui::test]
fn a_field_is_screen_reader_editable(cx: &mut TestAppContext) {
    let cx = open(cx, "hello", false, Editing::Editable);
    let ((id, node), (run_id, run)) = field(cx);
    assert_eq!(
        (node.role(), node.label(), node.value(), run.value()),
        (Role::TextInput, Some("Name"), Some("hello"), Some("hello"))
    );
    assert_eq!(run.character_lengths(), &[1, 1, 1, 1, 1]);
    let caret = TextPosition {
        node: run_id,
        character_index: 5,
    };
    assert_eq!(
        node.text_selection(),
        Some(&TextSelection {
            anchor: caret,
            focus: caret
        })
    );
    for action in [
        Action::SetValue,
        Action::ReplaceSelectedText,
        Action::SetTextSelection,
        Action::Focus,
    ] {
        assert!(node.supports_action(action), "{action:?}");
    }

    // (row, action, data from the run id, expected value, expected selection (anchor, focus) characters).
    type Data = fn(NodeId) -> ActionData;
    type Row = (&'static str, Action, Data, &'static str, (usize, usize));
    let rows: [Row; 3] = [
        (
            "SetValue replaces the text",
            Action::SetValue,
            |_| ActionData::Value("hi there".into()),
            "hi there",
            (8, 8),
        ),
        (
            "SetTextSelection selects through the run's positions",
            Action::SetTextSelection,
            |run| {
                ActionData::SetTextSelection(TextSelection {
                    anchor: TextPosition {
                        node: run,
                        character_index: 0,
                    },
                    focus: TextPosition {
                        node: run,
                        character_index: 2,
                    },
                })
            },
            "hi there",
            (0, 2),
        ),
        (
            "ReplaceSelectedText types over the selection",
            Action::ReplaceSelectedText,
            |_| ActionData::Value("yo".into()),
            "yo there",
            (2, 2),
        ),
    ];
    for (name, action, data, value, (anchor, focus)) in rows {
        let (_, (run_id, _)) = field(cx);
        act(cx, action, id, data(run_id));
        let ((_, node), (run_id, _)) = field(cx);
        assert_eq!(node.value(), Some(value), "{name}");
        let at = |character_index| TextPosition {
            node: run_id,
            character_index,
        };
        assert_eq!(
            node.text_selection(),
            Some(&TextSelection {
                anchor: at(anchor),
                focus: at(focus)
            }),
            "{name}"
        );
    }
}

/// A password field's node never holds its text (GPUI masks it, patch 0081), yet still takes a new value.
#[gpui::test]
fn a_password_never_exposes_its_text(cx: &mut TestAppContext) {
    let cx = open(cx, "secret", true, Editing::Editable);
    let ((id, node), (_, run)) = field(cx);
    let masked: String = std::iter::repeat_n(PASSWORD_MASKING_CHARACTER, 6).collect();
    assert_eq!(
        (node.role(), node.value(), run.value()),
        (
            Role::PasswordInput,
            Some(masked.as_str()),
            Some(masked.as_str())
        )
    );
    act(cx, Action::SetValue, id, ActionData::Value("abc".into()));
    let ((_, node), _) = field(cx);
    let masked: String = std::iter::repeat_n(PASSWORD_MASKING_CHARACTER, 3).collect();
    assert_eq!(node.value(), Some(masked.as_str()));
    let dump = cx
        .update(|window, _| window.debug_a11y_tree_json())
        .unwrap_or_default();
    assert!(
        !dump.contains("secret") && !dump.contains("abc"),
        "the debug dump holds no password"
    );
}

/// Each editing state's node: its flag and the actions it offers and refuses.
#[gpui::test]
fn editing_states_say_what_the_field_takes(cx: &mut TestAppContext) {
    // (row, state, (read_only, disabled), offered actions, refused actions).
    type Row = (
        &'static str,
        Editing,
        (bool, bool),
        &'static [Action],
        &'static [Action],
    );
    let rows: [Row; 3] = [
        (
            "an editable field takes every edit",
            Editing::Editable,
            (false, false),
            &[
                Action::SetValue,
                Action::ReplaceSelectedText,
                Action::SetTextSelection,
            ],
            &[],
        ),
        (
            "a read-only field selects but never edits",
            Editing::ReadOnly,
            (true, false),
            &[Action::SetTextSelection],
            &[Action::SetValue, Action::ReplaceSelectedText],
        ),
        (
            "a disabled field takes nothing",
            Editing::Disabled,
            (false, true),
            &[],
            &[
                Action::SetValue,
                Action::ReplaceSelectedText,
                Action::SetTextSelection,
            ],
        ),
    ];
    for (name, editing, flags, offered, refused) in rows {
        let cx = open(cx, "hello", false, editing);
        let ((_, node), _) = field(cx);
        assert_eq!((node.is_read_only(), node.is_disabled()), flags, "{name}");
        for action in offered {
            assert!(node.supports_action(*action), "{name}: offers {action:?}");
        }
        for action in refused {
            assert!(!node.supports_action(*action), "{name}: refuses {action:?}");
        }
    }
}
