//! Extension traits on GPUI elements, and Flutter's text selection behaviour for Android and touch desktops
//! ([`text_selection`], docs/text-selection.md); screen-reader editing for text fields ([`text_field_a11y`],
//! docs/a11y-core.md); Flutter's max length formatter ([`text_formatter`], docs/widgets-text-field.md).

#![warn(missing_docs)]

pub mod text_field_a11y;
pub mod text_formatter;
pub mod text_selection;
