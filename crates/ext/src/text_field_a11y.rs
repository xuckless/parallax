//! Screen-reader editing for any text field built on GPUI's [`EntityInputHandler`].
//!
//! [`TextFieldA11yExt::text_field_a11y`] reads the field through its input handler while it renders and exposes it
//! to AccessKit: the role (`TextInput`, `MultilineTextInput`, `PasswordInput`), the value, one `TextRun` child per
//! line with its character lengths, and the selection. It answers the screen reader's editing actions through the
//! same handler: `SetValue` replaces the text, `ReplaceSelectedText` the selection, `SetTextSelection` moves it.
//! A password field (`TextInputConfiguration::secure`) never exposes its text: each character reads as AccessKit's
//! masking character, as `accesskit_consumer` 0.39 does since AccessKit #841 (our adapters are on 0.38).
//! How to use it: docs/a11y-core.md.

#[cfg(test)]
mod tests;

use std::{cell::RefCell, ops::Range, rc::Rc};

use gpui::accesskit::{self, Action, ActionData, NodeId, Role, TextPosition, TextSelection};
use gpui::{Context, EntityInputHandler, StatefulInteractiveElement, Window};

use crate::text_selection::Lines;

/// What a password field shows for each of its characters.
///
/// Ported from AccessKit consumer/src/node.rs @ accesskit_consumer-v0.39.2 (AccessKit #841). Copyright 2021 The
/// AccessKit Authors. MIT OR Apache-2.0, see third_party/accesskit/LICENSE-MIT and LICENSE-APACHE.
pub const PASSWORD_MASKING_CHARACTER: char = '\u{2022}';

/// (password, lines) → role. To add a kind of field: a row.
const ROLES: [(bool, Lines, Role); 4] = [
    (false, Lines::Single, Role::TextInput),
    (false, Lines::Multi, Role::MultilineTextInput),
    (true, Lines::Single, Role::PasswordInput),
    (true, Lines::Multi, Role::PasswordInput),
];

/// What a field shows assistive technology in one frame.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldText {
    /// The field's text, as its input handler gives it (unmasked).
    pub text: String,
    /// The selection in UTF-16 offsets, `reversed` when the caret is at its start.
    pub selection: Option<(Range<usize>, bool)>,
    pub password: bool,
    pub lines: Lines,
}

impl FieldText {
    /// Reads `field` through its input handler.
    pub fn read<V: EntityInputHandler>(
        field: &mut V,
        lines: Lines,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        let len = field.text_length_utf16(window, cx).unwrap_or(0);
        let text = field
            .text_for_range(0..len, &mut None, window, cx)
            .unwrap_or_default();
        let selection = field
            .selected_text_range(false, window, cx)
            .map(|selection| (selection.range, selection.reversed));
        let password = field.text_input_configuration(window, cx).secure;
        Self {
            text,
            selection,
            password,
            lines,
        }
    }

    pub fn role(&self) -> Role {
        ROLES
            .iter()
            .find(|(password, lines, _)| *password == self.password && *lines == self.lines)
            .map_or(Role::TextInput, |(_, _, role)| *role)
    }

    /// What screen readers read: the text, or one masking character per character of a password.
    pub fn exposed(&self) -> String {
        mask(&self.text, self.password)
    }

    /// The field's lines as AccessKit text runs (each keeps its line break); an empty last line is a run too, so the
    /// caret always has one to sit in.
    pub fn runs(&self) -> Vec<&str> {
        match self.lines {
            Lines::Single => vec![self.text.as_str()],
            Lines::Multi => {
                let mut runs: Vec<&str> = self.text.split_inclusive('\n').collect();
                if self.text.is_empty() || self.text.ends_with('\n') {
                    runs.push("");
                }
                runs
            }
        }
    }

    /// A UTF-16 offset as (run, character in the run). An offset past a run's line break is the next run's start.
    pub fn position(&self, offset: usize) -> (usize, usize) {
        let runs = self.runs();
        let mut start = 0;
        for (run, text) in runs.iter().enumerate() {
            let len = text.encode_utf16().count();
            let is_last = run + 1 == runs.len();
            if offset < start + len || is_last {
                let mut units = start;
                let character = text
                    .chars()
                    .take_while(|character| {
                        let before = units;
                        units += character.len_utf16();
                        before < offset
                    })
                    .count();
                return (run, character);
            }
            start += len;
        }
        (0, 0)
    }

    /// (run, character in the run) as a UTF-16 offset, clamped to the text.
    pub fn offset(&self, run: usize, character: usize) -> usize {
        let runs = self.runs();
        let before: usize = runs
            .iter()
            .take(run)
            .map(|text| text.encode_utf16().count())
            .sum();
        let within: usize = runs
            .get(run)
            .map(|text| text.chars().take(character).map(char::len_utf16).sum())
            .unwrap_or(0);
        before + within
    }
}

fn mask(text: &str, password: bool) -> String {
    if password {
        text.chars().map(|_| PASSWORD_MASKING_CHARACTER).collect()
    } else {
        text.to_string()
    }
}

/// Builds a text field's accessibility node; see the module docs.
pub trait TextFieldA11yExt: StatefulInteractiveElement + Sized {
    /// Exposes `field` (the view being rendered) to screen readers as an editable text field. The element needs an
    /// `.id(…)`, and `.track_focus(…)` for screen readers to focus it; give it a label with `.aria_label(…)`.
    fn text_field_a11y<V: EntityInputHandler>(
        self,
        field: &mut V,
        lines: Lines,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        let text = FieldText::read(field, lines, window, cx);
        // The run nodes' ids come from the builder; the selection action needs them to read its positions.
        let run_ids: Rc<RefCell<Vec<NodeId>>> = Rc::default();
        let entity = cx.entity();
        let mut element = self.role(text.role());
        if !matches!(lines, Lines::Multi) {
            element = element.aria_value(text.exposed());
        }
        let element = element.a11y_synthetic_children({
            let text = text.clone();
            let run_ids = run_ids.clone();
            move |builder| {
                let mut ids = Vec::new();
                for (index, run) in text.runs().into_iter().enumerate() {
                    let exposed = mask(run, text.password);
                    let mut node = accesskit::Node::new(Role::TextRun);
                    node.set_character_lengths(
                        exposed
                            .chars()
                            .map(|character| character.len_utf8() as u8)
                            .collect::<Vec<_>>(),
                    );
                    node.set_value(exposed);
                    let id = builder.synthetic_node_id(index);
                    builder.push_child(id, node);
                    ids.push(id);
                }
                if let Some((range, reversed)) = &text.selection {
                    let (anchor, focus) = if *reversed {
                        (range.end, range.start)
                    } else {
                        (range.start, range.end)
                    };
                    let at = |offset| {
                        let (run, character_index) = text.position(offset);
                        TextPosition {
                            node: ids[run],
                            character_index,
                        }
                    };
                    builder.parent_node().set_text_selection(TextSelection {
                        anchor: at(anchor),
                        focus: at(focus),
                    });
                }
                *run_ids.borrow_mut() = ids;
            }
        });
        element
            .on_a11y_action(Action::SetValue, {
                let entity = entity.clone();
                move |data, window, cx| {
                    let Some(ActionData::Value(value)) = data else {
                        return;
                    };
                    entity.update(cx, |field, cx| {
                        let len = field.text_length_utf16(window, cx).unwrap_or(0);
                        field.replace_text_in_range(Some(0..len), value, window, cx);
                    });
                }
            })
            .on_a11y_action(Action::ReplaceSelectedText, {
                let entity = entity.clone();
                move |data, window, cx| {
                    let Some(ActionData::Value(value)) = data else {
                        return;
                    };
                    entity.update(cx, |field, cx| {
                        field.replace_text_in_range(None, value, window, cx)
                    });
                }
            })
            .on_a11y_action(Action::SetTextSelection, move |data, window, cx| {
                let Some(ActionData::SetTextSelection(selection)) = data else {
                    return;
                };
                let ids = run_ids.borrow().clone();
                entity.update(cx, |field, cx| {
                    let text = FieldText::read(field, lines, window, cx);
                    let offset = |position: &TextPosition| {
                        ids.iter()
                            .position(|id| *id == position.node)
                            .map(|run| text.offset(run, position.character_index))
                    };
                    if let (Some(anchor), Some(focus)) =
                        (offset(&selection.anchor), offset(&selection.focus))
                    {
                        field.set_selected_text_range(
                            anchor.min(focus)..anchor.max(focus),
                            window,
                            cx,
                        );
                    }
                });
            })
    }
}

impl<E: StatefulInteractiveElement> TextFieldA11yExt for E {}
