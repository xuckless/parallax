// Written for Parallax to the owner's baseline. The tick's proportions are the golden ratio (legs at 45 degrees, the
// short leg 1/φ² of the width), so the spinner can morph into it. The status icons are `parallax-icons` (Lucide).

//! The feedback group's marks: the spinner's tick as points, and the status → icon name table.

use crate::theme_feedback::Status;

/// The tick, in the unit box, its bounding box (width 0.5, height 1/φ of that) centred: the spinner's morph target.
pub const TICK: [(f32, f32); 3] = [(0.25, 0.4635), (0.441, 0.6545), (0.75, 0.3455)];

/// Status → the icon's name in the theme's set (`parallax-icons`). To add a status, add a row.
pub fn status_icon(status: Status) -> &'static str {
    match status {
        Status::Neutral | Status::Info => "info",
        Status::Success => "check-circle",
        Status::Warning => "alert-triangle",
        Status::Danger => "x-circle",
    }
}
