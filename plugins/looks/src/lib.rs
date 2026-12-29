//! OS looks for Parallax apps (docs/looks.md): each [`Look`] builds a [`Theme`] over parallax-widgets, as data.

#![warn(missing_docs)]

mod colour;
mod derived;
mod donux;
pub mod doors11;
mod laptop_liquid27;
mod liquid27;
mod matter;
#[cfg(test)]
mod test_support;

use parallax::platform::SystemColors;
use parallax::platform::behaviour::Behaviour;
use parallax::widgets::{Appearance, Theme};

/// A look. To add one: a variant, a row in [`LOOKS`], a module with its `theme` and a row in [`Look::theme`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Look {
    /// parallax-widgets' own theme.
    Neutral,
    /// Android's newest design language.
    Matter,
    /// iOS 27's look.
    Liquid27,
    /// macOS 27's look.
    LaptopLiquid27,
    /// Windows 11's look.
    Doors11,
    /// GNOME's look.
    Donux,
}

/// Every look with its `--look` name (examples/widgets). To add one: a row.
pub const LOOKS: [(&str, Look); 6] = [
    ("neutral", Look::Neutral),
    ("matter", Look::Matter),
    ("liquid27", Look::Liquid27),
    ("laptop-liquid27", Look::LaptopLiquid27),
    ("doors11", Look::Doors11),
    ("donux", Look::Donux),
];

impl Look {
    /// The look named `name` (a [`LOOKS`] name).
    pub fn from_name(name: &str) -> Option<Look> {
        LOOKS
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, look)| *look)
    }

    /// The look's theme in `appearance`; `behaviour` is the target's row (`current_behaviour()`), as
    /// [`Theme::neutral`] takes it.
    pub fn theme(self, appearance: Appearance, behaviour: &Behaviour) -> Theme {
        match self {
            Look::Neutral => Theme::neutral(appearance, behaviour),
            Look::Matter => derived::kept(matter::theme(appearance, behaviour)),
            Look::Liquid27 => derived::kept(liquid27::theme(appearance, behaviour)),
            Look::LaptopLiquid27 => derived::kept(laptop_liquid27::theme(appearance, behaviour)),
            Look::Doors11 => derived::kept(doors11::theme(appearance, behaviour)),
            Look::Donux => derived::kept(donux::theme(appearance, behaviour)),
        }
    }

    /// [`Look::theme`] with the OS's live colours (`observe_system_colors`): Matter seeds its scheme from the accent
    /// and follows the contrast setting; Donux takes the portal's accent and the contrast setting; Doors11 takes the
    /// accent and, under high contrast, the OS's contrast colours; the other looks do not read them yet.
    pub fn theme_dynamic(
        self,
        appearance: Appearance,
        behaviour: &Behaviour,
        system: &SystemColors,
    ) -> Theme {
        match self {
            Look::Matter => derived::kept(matter::theme_dynamic(appearance, behaviour, system)),
            Look::Donux => derived::kept(donux::theme_dynamic(appearance, behaviour, system)),
            Look::Doors11 => derived::kept(doors11::theme_dynamic(appearance, behaviour, system)),
            Look::Neutral | Look::Liquid27 | Look::LaptopLiquid27 => {
                self.theme(appearance, behaviour)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parallax::platform::behaviour::current_behaviour;

    #[test]
    fn every_look_gives_a_theme_and_its_name_round_trips() {
        let behaviour = current_behaviour().expect("the host target has a behaviour row");
        for (name, look) in LOOKS {
            assert_eq!(Look::from_name(name), Some(look), "{name}");
            for appearance in [Appearance::Light, Appearance::Dark] {
                let theme = look.theme(appearance, &behaviour);
                assert_eq!(theme.appearance, appearance, "{name}");
            }
        }
        assert_eq!(Look::from_name("glossy"), None);
    }
}
