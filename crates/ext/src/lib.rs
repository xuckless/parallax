//! Extension traits on GPUI elements, and Flutter's text selection behaviour for Android and touch desktops
//! ([`text_selection`], docs/text-selection.md); screen-reader editing for text fields ([`text_field_a11y`],
//! docs/a11y-core.md); Flutter's max length formatter ([`text_formatter`], docs/widgets-text-field.md); a
//! picture file's format by its name ([`image_format`]).

#![warn(missing_docs)]

pub mod image_format;
pub mod text_field_a11y;
pub mod text_formatter;
pub mod text_selection;
