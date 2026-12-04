//! Whether a collapsible piece shows all of itself, shared by the widgets that fold away: a floating toolbar's
//! buttons (docs/widgets-floating-toolbar.md), a wide navigation rail's labels (docs/widgets-wide-rail.md).

/// Whether a collapsible piece shows all of itself: a floating toolbar's buttons, a wide navigation rail's labels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Expansion {
    /// Showing everything.
    #[default]
    Expanded,
    /// Folded away.
    Collapsed,
}

impl Expansion {
    /// Expanded → 1, collapsed → 0: the progress its motion runs to.
    pub(crate) fn progress(self) -> f32 {
        match self {
            Expansion::Expanded => 1.,
            Expansion::Collapsed => 0.,
        }
    }
}
