//! The laptop-liquid27 look: filled by its lane (the look's parity table, section 9.3). Neutral until then.

use parallax::platform::behaviour::Behaviour;
use parallax::widgets::{Appearance, Theme};

/// The look's theme in `appearance`.
pub(crate) fn theme(appearance: Appearance, behaviour: &Behaviour) -> Theme {
    Theme::neutral(appearance, behaviour)
}
