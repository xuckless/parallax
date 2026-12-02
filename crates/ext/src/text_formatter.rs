// Ported from flutter/flutter packages/flutter/lib/src/services/text_formatter.dart @ 3.50.1 (ae9b586f34): its
// LengthLimitingTextInputFormatter (truncate, formatEditUpdate). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.

//! Flutter's `LengthLimitingTextInputFormatter`: a text field's max length, in characters (grapheme clusters, as
//! Flutter's `characters` count them), applied to each edit. Offsets are UTF-8 bytes (Flutter's are UTF-16 units).
//! Which enforcement a target uses is the behaviour table's (`Behaviour::max_length`, docs/behaviour.md).

#[cfg(test)]
mod tests;

use std::ops::Range;

use parallax_platform::behaviour::MaxLengthEnforcement;
use unicode_segmentation::UnicodeSegmentation;

use crate::text_selection::Selection;

/// Flutter's `TextEditingValue`: the text, its selection and the IME's composing range (`None`: not composing).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextEditingValue {
    pub text: String,
    pub selection: Selection,
    pub composing: Option<Range<usize>>,
}

/// `text.characters.length`.
fn characters(text: &str) -> usize {
    text.graphemes(true).count()
}

/// `LengthLimitingTextInputFormatter.truncate`: `value` cut to its first `max_length` characters, its selection and
/// composing range clamped to what is left.
pub fn truncate(value: TextEditingValue, max_length: usize) -> TextEditingValue {
    let end = value
        .text
        .grapheme_indices(true)
        .nth(max_length)
        .map_or(value.text.len(), |(index, _)| index);
    let truncated = &value.text[..end];
    let composing = value
        .composing
        .filter(|composing| !composing.is_empty() && truncated.len() > composing.start)
        .map(|composing| composing.start..composing.end.min(truncated.len()));
    TextEditingValue {
        text: truncated.to_string(),
        selection: Selection {
            base: value.selection.start().min(truncated.len()),
            extent: value.selection.end().min(truncated.len()),
        },
        composing,
    }
}

/// Flutter's `TextEditingValue.isComposingRangeValid`: non-empty and within `text`.
fn is_composing_valid(value: &TextEditingValue) -> bool {
    value
        .composing
        .as_ref()
        .is_some_and(|composing| !composing.is_empty() && composing.end <= value.text.len())
}

/// `LengthLimitingTextInputFormatter.formatEditUpdate`: the value an edit from `old` to `new` leaves in a field of
/// `max_length` characters.
pub fn limit_length(
    old: TextEditingValue,
    new: TextEditingValue,
    max_length: usize,
    enforcement: MaxLengthEnforcement,
) -> TextEditingValue {
    if characters(&new.text) <= max_length {
        return new;
    }
    let old_at_limit = characters(&old.text) == max_length;
    match enforcement {
        // If already at the maximum and tried to enter even more, and has no selection, keep the old value.
        MaxLengthEnforcement::Enforced if old_at_limit && old.selection.is_collapsed() => old,
        // Enforced to return a truncated value.
        MaxLengthEnforcement::Enforced => truncate(new, max_length),
        // If already at the maximum and tried to enter even more, and the old value is not composing, keep the old
        // value.
        MaxLengthEnforcement::TruncateAfterCompositionEnds
            if old_at_limit && !is_composing_valid(&old) =>
        {
            old
        }
        // Temporarily exempt `newValue` from the maxLength limit if it has a composing text going and no
        // enforcement to the composing value, until the composing is finished.
        MaxLengthEnforcement::TruncateAfterCompositionEnds if is_composing_valid(&new) => new,
        MaxLengthEnforcement::TruncateAfterCompositionEnds => truncate(new, max_length),
    }
}
