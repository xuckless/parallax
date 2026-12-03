//! When a window's semantics tree is on: the app's mode, GPUI's init and the placeholder decide, in one table.

/// The app's choice (owner decision, 2026-11-28): `Auto` is Flutter's behaviour, the tree turns on when assistive
/// technology activates the enabler's placeholder and stays on; `On` and `Off` force it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SemanticsMode {
    /// On once assistive technology activates the placeholder, then stays on (Flutter's behaviour).
    #[default]
    Auto,
    /// Always on.
    On,
    /// Always off.
    Off,
}

/// A window's semantics phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// GPUI has not handed over its accessibility callbacks (or never will: `Application::new_inaccessible`).
    Uninitialized,
    /// The placeholder waits for assistive technology.
    Waiting,
    Off,
    /// The tree is in the DOM and GPUI builds it every frame.
    Enabled,
}

/// What can change the phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostEvent {
    /// GPUI's `a11y_init` (once per window).
    Init,
    /// The app set the mode.
    Mode(SemanticsMode),
    /// Assistive technology activated the placeholder.
    PlaceholderActivated,
}

/// `phase × event → next`, `mode` being the app's mode when the event arrives.
pub fn next_phase(phase: Phase, event: HostEvent, mode: SemanticsMode) -> Phase {
    match (phase, event) {
        (Phase::Uninitialized, HostEvent::Init) => match mode {
            SemanticsMode::Auto => Phase::Waiting,
            SemanticsMode::On => Phase::Enabled,
            SemanticsMode::Off => Phase::Off,
        },
        (Phase::Uninitialized, HostEvent::Mode(_) | HostEvent::PlaceholderActivated) => {
            Phase::Uninitialized
        }
        (Phase::Waiting | Phase::Off, HostEvent::Mode(SemanticsMode::On)) => Phase::Enabled,
        (Phase::Waiting, HostEvent::PlaceholderActivated) => Phase::Enabled,
        (Phase::Waiting | Phase::Enabled, HostEvent::Mode(SemanticsMode::Off)) => Phase::Off,
        (Phase::Off, HostEvent::Mode(SemanticsMode::Auto)) => Phase::Waiting,
        // Once on, the tree stays on until the app forces it off, as Flutter's does.
        (Phase::Enabled, HostEvent::Mode(SemanticsMode::On | SemanticsMode::Auto)) => {
            Phase::Enabled
        }
        (Phase::Waiting, HostEvent::Mode(SemanticsMode::Auto)) => Phase::Waiting,
        (Phase::Off, HostEvent::Mode(SemanticsMode::Off) | HostEvent::PlaceholderActivated) => {
            Phase::Off
        }
        (Phase::Waiting | Phase::Off | Phase::Enabled, HostEvent::Init)
        | (Phase::Enabled, HostEvent::PlaceholderActivated) => phase,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use HostEvent::{Init, Mode, PlaceholderActivated};
    use Phase::{Enabled, Off, Uninitialized, Waiting};
    use SemanticsMode::{Auto, On};

    /// One row per (phase, event), rejected events included: (phase, event, mode, next).
    #[test]
    fn phase_transitions() {
        let rows: [(Phase, HostEvent, SemanticsMode, Phase); 19] = [
            (Uninitialized, Init, Auto, Waiting),
            (Uninitialized, Init, On, Enabled),
            (Uninitialized, Init, SemanticsMode::Off, Off),
            (Uninitialized, Mode(On), On, Uninitialized),
            (Uninitialized, PlaceholderActivated, Auto, Uninitialized),
            (Waiting, PlaceholderActivated, Auto, Enabled),
            (Waiting, Mode(On), On, Enabled),
            (Waiting, Mode(SemanticsMode::Off), SemanticsMode::Off, Off),
            (Waiting, Mode(Auto), Auto, Waiting),
            (Waiting, Init, Auto, Waiting),
            (Off, Mode(On), On, Enabled),
            (Off, Mode(Auto), Auto, Waiting),
            (Off, Mode(SemanticsMode::Off), SemanticsMode::Off, Off),
            (Off, PlaceholderActivated, SemanticsMode::Off, Off),
            (Enabled, Mode(SemanticsMode::Off), SemanticsMode::Off, Off),
            (Enabled, Mode(Auto), Auto, Enabled),
            (Enabled, Mode(On), On, Enabled),
            (Enabled, PlaceholderActivated, Auto, Enabled),
            (Enabled, Init, Auto, Enabled),
        ];
        for (phase, event, mode, next) in rows {
            assert_eq!(
                next_phase(phase, event, mode),
                next,
                "{phase:?} × {event:?} ({mode:?})"
            );
        }
    }
}
