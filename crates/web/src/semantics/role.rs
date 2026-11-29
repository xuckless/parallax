// `EngineSemanticsRole`, `get_engine_semantics_role` and the getters it reads are ported from flutter/flutter
// engine/src/flutter/lib/web_ui/lib/src/engine/semantics/semantics.dart (`EngineSemanticsRole`,
// `SemanticsObject._getEngineSemanticsRole`, `isIncrementable`, `isVisualOnly`, `isCheckable`, `isButtonLike`, ...)
// and the role constructors of tappable.dart, checkable.dart, heading.dart, image.dart, incrementable.dart and
// scrollable.dart (`EngineSemanticsRole::spec`) @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter
// Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! Which role a node takes, and what each role is made of: one table, role → element, ARIA role and behaviours.

use super::label::LabelRepresentation;
use super::node::{CheckedState, SemanticsAction, SemanticsNodeUpdate, SemanticsRole, Tristate};

/// Flutter's `EngineSemanticsRole`, the roles this batch ports. Batch 2 adds `textField`, `platformView`, `route`,
/// `link`, `header`, dialogs, tabs, tables, lists, menus and landmarks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineSemanticsRole {
    /// Supports incrementing and/or decrementing its value.
    Incrementable,
    /// Able to scroll its contents vertically or horizontally.
    Scrollable,
    /// Accepts tap or click gestures.
    Button,
    /// A control that has a checked state, such as a check box or a radio button.
    Checkable,
    /// Adds the "heading" ARIA role to the node. The attribute "aria-level" is also assigned.
    Heading,
    /// Visual only element.
    Image,
    /// A graphic object that can be incremented or decremented as a slider.
    Slider,
    /// A role used when a more specific role cannot be assigned to a `SemanticsObject`. Provides a label or a value.
    Generic,
}

/// The behaviours a role adds (Flutter's `add*` calls), in the order Flutter adds them, which is the order they
/// update in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behavior {
    Focusable,
    LiveRegion,
    LabelAndValue(LabelRepresentation),
    Selectable,
    Expandable,
    Requirable,
    Tappable,
}

/// What `SemanticRole.withBasics` adds, given the role's preferred label representation. `addRouteName` is batch 2
/// (route.dart).
const fn with_basics(label: LabelRepresentation) -> [Behavior; 6] {
    [
        Behavior::Focusable,
        Behavior::LiveRegion,
        Behavior::LabelAndValue(label),
        Behavior::Selectable,
        Behavior::Expandable,
        Behavior::Requirable,
    ]
}

/// The element a role's node is: `flt-semantics` in Flutter (`px-semantics` here), a heading `h1`–`h6`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementKind {
    Semantics,
    Heading,
}

/// A role's constructor in Flutter ([`EngineSemanticsRole::spec`]).
#[derive(Clone, Copy, Debug)]
pub struct RoleSpec {
    pub element: ElementKind,
    /// `setAriaRole` in the constructor; roles that pick their ARIA role per update (generic, checkable) have none.
    pub aria_role: Option<&'static str>,
    pub behaviors: &'static [Behavior],
}

const GENERIC: [Behavior; 7] = {
    let [a, b, c, d, e, f] = with_basics(LabelRepresentation::SizedSpan);
    [a, b, c, d, e, f, Behavior::Tappable]
};
const BUTTON: [Behavior; 7] = {
    let [a, b, c, d, e, f] = with_basics(LabelRepresentation::DomText);
    [a, b, c, d, e, f, Behavior::Tappable]
};
const CHECKABLE: [Behavior; 7] = {
    let [a, b, c, d, e, f] = with_basics(LabelRepresentation::AriaLabel);
    [a, b, c, d, e, f, Behavior::Tappable]
};
const SCROLLABLE: [Behavior; 6] = with_basics(LabelRepresentation::AriaLabel);

impl EngineSemanticsRole {
    /// Role → its constructor: element, ARIA role, behaviours. One arm per role, data only; to add a role, add its
    /// variant, its arm here and its branch in [`get_engine_semantics_role`].
    pub fn spec(self) -> RoleSpec {
        let semantics = |aria_role, behaviors| RoleSpec {
            element: ElementKind::Semantics,
            aria_role,
            behaviors,
        };
        match self {
            EngineSemanticsRole::Generic => semantics(None, &GENERIC),
            EngineSemanticsRole::Button => semantics(Some("button"), &BUTTON),
            EngineSemanticsRole::Checkable => semantics(None, &CHECKABLE),
            EngineSemanticsRole::Scrollable => semantics(Some("group"), &SCROLLABLE),
            // `SemanticRole.blank` roles list their behaviours themselves.
            EngineSemanticsRole::Heading => RoleSpec {
                element: ElementKind::Heading,
                aria_role: None,
                behaviors: &[
                    Behavior::Focusable,
                    Behavior::LiveRegion,
                    Behavior::LabelAndValue(LabelRepresentation::DomText),
                    Behavior::Selectable,
                ],
            },
            EngineSemanticsRole::Image => semantics(
                None,
                &[
                    Behavior::Focusable,
                    Behavior::LiveRegion,
                    Behavior::Tappable,
                    Behavior::Selectable,
                ],
            ),
            // The incrementable manages focus on its own `<input>` (its own focus manager), so it has no Focusable.
            EngineSemanticsRole::Incrementable | EngineSemanticsRole::Slider => semantics(
                None,
                &[
                    Behavior::LiveRegion,
                    Behavior::LabelAndValue(LabelRepresentation::AriaLabel),
                ],
            ),
        }
    }
}

/// The node getters `_getEngineSemanticsRole` reads (Flutter's `SemanticsObject` getters).
impl SemanticsNodeUpdate {
    /// Whether the object represents an UI element with "increase" or "decrease" controls, e.g. a slider.
    pub fn is_incrementable(&self) -> bool {
        self.has_action(SemanticsAction::Increase) || self.has_action(SemanticsAction::Decrease)
    }

    /// Represents a tappable or clickable widget, such as button, icon button, "hamburger" menu, etc.
    pub fn is_tappable(&self) -> bool {
        self.has_action(SemanticsAction::Tap)
    }

    pub fn has_children(&self) -> bool {
        !self.children.is_empty()
    }

    /// Whether the object behaves like a button even if it does not formally have the `isButton` flag.
    pub fn is_button_like(&self) -> bool {
        self.is_tappable() && !self.has_children()
    }

    /// Whether this object represents an image with no tappable functionality.
    pub fn is_visual_only(&self) -> bool {
        self.flags.is_image && !self.is_tappable() && !self.flags.is_button
    }

    /// Something that can be in a "checked" or "toggled" state, such as checkboxes, radios, and switches.
    pub fn is_checkable(&self) -> bool {
        self.flags.is_checked != CheckedState::None || self.flags.is_toggled != Tristate::None
    }

    pub fn is_heading(&self) -> bool {
        self.heading_level != 0
    }

    /// Whether this object represents a scrollable area in any direction (`hasImplicitScrolling`).
    pub fn is_scroll_container(&self) -> bool {
        self.flags.has_implicit_scrolling
    }

    pub fn is_vertical_scroll_container(&self) -> bool {
        self.has_action(SemanticsAction::ScrollDown) || self.has_action(SemanticsAction::ScrollUp)
    }

    pub fn is_horizontal_scroll_container(&self) -> bool {
        self.has_action(SemanticsAction::ScrollLeft)
            || self.has_action(SemanticsAction::ScrollRight)
    }

    pub fn is_focusable(&self) -> bool {
        self.flags.is_focused != Tristate::None
    }

    pub fn has_focus(&self) -> bool {
        self.flags.is_focused == Tristate::IsTrue
    }

    pub fn is_live_region(&self) -> bool {
        self.flags.is_live_region && !self.flags.is_hidden
    }
}

/// `_getEngineSemanticsRole`: the most specific role takes precedence. The branches for batch 2's roles
/// (platform view, the `ui.SemanticsRole` rows but slider, text field, link, route, header) are not ported yet.
pub fn get_engine_semantics_role(node: &SemanticsNodeUpdate) -> EngineSemanticsRole {
    match node.role {
        SemanticsRole::Slider => return EngineSemanticsRole::Slider,
        SemanticsRole::None => {}
    }
    // IMPORTANT: because headings also cover certain kinds of headers, the `heading` role has precedence over the
    //            `header` role.
    if node.is_heading() {
        EngineSemanticsRole::Heading
    } else if node.is_incrementable() {
        EngineSemanticsRole::Incrementable
    } else if node.is_visual_only() {
        EngineSemanticsRole::Image
    } else if node.is_checkable() {
        EngineSemanticsRole::Checkable
    } else if node.flags.is_button {
        EngineSemanticsRole::Button
    } else if node.is_scroll_container() {
        EngineSemanticsRole::Scrollable
    } else if node.is_button_like() {
        EngineSemanticsRole::Button
    } else {
        EngineSemanticsRole::Generic
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semantics::node::SemanticsFlags;
    use gpui::accesskit::NodeId;

    /// Flutter's precedence, one row per branch, most specific first.
    #[test]
    fn the_most_specific_role_wins() {
        let base = SemanticsNodeUpdate::default;
        let with = |build: fn(&mut SemanticsNodeUpdate)| {
            let mut node = base();
            build(&mut node);
            node
        };
        let rows: [(&str, SemanticsNodeUpdate, EngineSemanticsRole); 10] = [
            ("nothing: generic", base(), EngineSemanticsRole::Generic),
            (
                "slider role beats everything",
                with(|n| {
                    n.role = SemanticsRole::Slider;
                    n.heading_level = 1;
                }),
                EngineSemanticsRole::Slider,
            ),
            (
                "heading beats incrementable",
                with(|n| {
                    n.heading_level = 2;
                    n.actions = vec![SemanticsAction::Increase];
                }),
                EngineSemanticsRole::Heading,
            ),
            (
                "increase or decrease: incrementable",
                with(|n| n.actions = vec![SemanticsAction::Decrease]),
                EngineSemanticsRole::Incrementable,
            ),
            (
                "image without tap: image",
                with(|n| n.flags.is_image = true),
                EngineSemanticsRole::Image,
            ),
            (
                "tappable image: a button",
                with(|n| {
                    n.flags.is_image = true;
                    n.actions = vec![SemanticsAction::Tap];
                }),
                EngineSemanticsRole::Button,
            ),
            (
                "checked state beats button",
                with(|n| {
                    n.flags = SemanticsFlags {
                        is_checked: CheckedState::IsFalse,
                        is_button: true,
                        ..Default::default()
                    };
                }),
                EngineSemanticsRole::Checkable,
            ),
            (
                "implicit scrolling: scrollable",
                with(|n| n.flags.has_implicit_scrolling = true),
                EngineSemanticsRole::Scrollable,
            ),
            (
                "tappable leaf: button-like",
                with(|n| n.actions = vec![SemanticsAction::Tap]),
                EngineSemanticsRole::Button,
            ),
            (
                "tappable with children: generic (inner tappable overrides ancestor tappable)",
                with(|n| {
                    n.actions = vec![SemanticsAction::Tap];
                    n.children = vec![NodeId(2)];
                }),
                EngineSemanticsRole::Generic,
            ),
        ];
        for (name, node, expected) in rows {
            assert_eq!(get_engine_semantics_role(&node), expected, "{name}");
        }
    }
}
