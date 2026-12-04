//! The picker family's icons (the calendar's month chevrons): polylines in a unit box, stroked by the picker's painter.

use crate::pickers::Icon;

/// Icon → its polyline in the unit box. Add an icon with a row (the chevron's tip sits at 0.62 of the box, so its
/// optical centre is the box's centre: the stroke spans 0.38–0.62 on x).
pub(crate) fn points(icon: Icon) -> &'static [(f32, f32)] {
    match icon {
        Icon::ChevronLeft => &[(0.58, 0.32), (0.42, 0.5), (0.58, 0.68)],
        Icon::ChevronRight => &[(0.42, 0.32), (0.58, 0.5), (0.42, 0.68)],
    }
}
