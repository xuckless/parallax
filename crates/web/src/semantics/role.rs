// `EngineSemanticsRole`, `get_engine_semantics_role` and the getters it reads are ported from flutter/flutter
// engine/src/flutter/lib/web_ui/lib/src/engine/semantics/semantics.dart (`EngineSemanticsRole`,
// `SemanticsObject._getEngineSemanticsRole`, `isIncrementable`, `isVisualOnly`, `isCheckable`, `isButtonLike`, ...)
// and the role constructors of tappable.dart, checkable.dart, heading.dart, image.dart, incrementable.dart,
// scrollable.dart, text_field.dart, platform_view.dart, route.dart, link.dart, header.dart, tabs.dart, table.dart,
// list.dart, menus.dart, alert.dart, landmarks.dart, form.dart and progress_bar.dart (`EngineSemanticsRole::spec`) @
// 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.

//! Which role a node takes, and what each role is made of: one table, role → element, ARIA role and behaviours.

use super::label::LabelRepresentation;
use super::node::{CheckedState, SemanticsAction, SemanticsNodeUpdate, SemanticsRole, Tristate};
use gpui::Assertiveness;

/// Flutter's `EngineSemanticsRole`. Dropped: `route` (AccessKit's only routes are dialogs) and `loadingSpinner`
/// (AccessKit has no spinner).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineSemanticsRole {
    /// Supports incrementing and/or decrementing its value.
    Incrementable,
    /// Able to scroll its contents vertically or horizontally.
    Scrollable,
    /// Accepts tap or click gestures.
    Button,
    /// Contains editable text.
    TextField,
    /// A control that has a checked state, such as a check box or a radio button.
    Checkable,
    /// Adds the "heading" ARIA role to the node. The attribute "aria-level" is also assigned.
    Heading,
    /// Visual only element.
    Image,
    /// Contains a platform view.
    PlatformView,
    /// A link.
    Link,
    /// A header. A header is a group of nodes that together introduce the content of the current screen or page.
    Header,
    /// An individual tab button.
    Tab,
    /// Contains the tab buttons.
    TabList,
    /// The main display for a tab.
    TabPanel,
    /// A pop up dialog.
    Dialog,
    /// An alert dialog.
    AlertDialog,
    /// A table structure containing data arranged in rows and columns.
    Table,
    /// A cell in a [`EngineSemanticsRole::Table`] that does not contain column or row header information.
    Cell,
    /// A row of [`EngineSemanticsRole::Cell`]s or [`EngineSemanticsRole::ColumnHeader`]s in a table.
    Row,
    /// A cell in a [`EngineSemanticsRole::Table`] that contains header information for a column.
    ColumnHeader,
    /// A group of radio buttons.
    RadioGroup,
    /// An element that contains a status update.
    Status,
    /// An element that contains important and usually time-sensitive information.
    Alert,
    /// A list of items.
    List,
    /// An item in a list.
    ListItem,
    /// A graphic object that shows progress.
    ProgressBar,
    /// A role used when a more specific role cannot be assigned to a `SemanticsObject`. Provides a label or a value.
    Generic,
    /// A menu.
    Menu,
    /// A menu bar.
    MenuBar,
    /// An item in a menu.
    MenuItem,
    /// An item with a checkbox in a menu.
    MenuItemCheckbox,
    /// An item with a radio button in a menu.
    MenuItemRadio,
    /// A supporting section of the document.
    Complementary,
    /// A region of the page that holds information about it (copyright, links).
    ContentInfo,
    /// The main content of the page.
    Main,
    /// A collection of links for navigating the page or other pages.
    Navigation,
    /// A section of content sufficiently important but cannot be described by one of the other landmark roles.
    Region,
    /// An area that represents a form.
    Form,
    /// A graphic object that can be incremented or decremented as a slider.
    Slider,
    /// Parallax's (Flutter's web engine has none): a combo box (a select's trigger, a combobox's field), the list
    /// box it opens and its options, a tooltip, an interactive grid (a calendar) and its cells.
    ComboBox,
    ListBox,
    ListBoxOption,
    Tooltip,
    Grid,
    GridCell,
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
    /// `aria-checked` (checkable.dart's `Checkable`), on menu items with a check box or radio button.
    Checkable,
    /// `aria-disabled` (disable.dart's `CanDisable`).
    CanDisable,
    /// `aria-posinset` and `aria-setsize`: Parallax's, from AccessKit's set position (Flutter has none).
    SetPosition,
    /// A `<button>` per custom action: Parallax's (Flutter's web engine shows none), on every role.
    CustomActions,
}

/// What `SemanticRole.withBasics` adds, given the role's preferred label representation. `addRouteName` is dropped:
/// AccessKit names routes (dialogs) by their own label.
fn with_basics(label: LabelRepresentation) -> [Behavior; 6] {
    [
        Behavior::Focusable,
        Behavior::LiveRegion,
        Behavior::LabelAndValue(label),
        Behavior::Selectable,
        Behavior::Expandable,
        Behavior::Requirable,
    ]
}

/// The element a role's node is: `flt-semantics` in Flutter (`px-semantics` here), a heading `h1`–`h6`, a link's
/// `<a>`, a header's `<header>`, a form's `<form>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementKind {
    Semantics,
    Heading,
    Link,
    Header,
    Form,
}

/// A role's constructor in Flutter ([`EngineSemanticsRole::spec`]).
#[derive(Clone, Copy, Debug)]
pub struct RoleSpec {
    pub element: ElementKind,
    /// `setAriaRole` in the constructor; roles that pick their ARIA role per update (generic, checkable, image,
    /// scrollable) have none.
    pub aria_role: Option<&'static str>,
    /// `SemanticRole.withBasics(preferredLabelRepresentation: …)`; `None` for `SemanticRole.blank`.
    pub basics: Option<LabelRepresentation>,
    /// The behaviours the constructor adds after the basics.
    pub behaviors: &'static [Behavior],
}

impl RoleSpec {
    /// Every behaviour, basics first, in update order; custom actions last, on every role.
    pub fn all_behaviors(&self) -> Vec<Behavior> {
        let mut all = self
            .basics
            .map_or_else(Vec::new, |label| with_basics(label).to_vec());
        all.extend_from_slice(self.behaviors);
        all.push(Behavior::CustomActions);
        all
    }
}

impl EngineSemanticsRole {
    /// Role → its constructor: element, ARIA role, behaviours. One arm per role, data only; to add a role, add its
    /// variant, its arm here and its branch in [`get_engine_semantics_role`].
    pub fn spec(self) -> RoleSpec {
        use Behavior::*;
        use LabelRepresentation::*;
        let spec = |element, aria_role, basics, behaviors| RoleSpec {
            element,
            aria_role,
            basics,
            behaviors,
        };
        let semantics = |aria_role, label, behaviors| {
            spec(ElementKind::Semantics, aria_role, Some(label), behaviors)
        };
        match self {
            EngineSemanticsRole::Generic => semantics(None, SizedSpan, &[Tappable]),
            EngineSemanticsRole::Button => semantics(Some("button"), DomText, &[Tappable]),
            EngineSemanticsRole::Checkable => semantics(None, AriaLabel, &[Tappable]),
            EngineSemanticsRole::Scrollable => semantics(Some("group"), AriaLabel, &[]),
            EngineSemanticsRole::Heading => spec(
                ElementKind::Heading,
                None,
                None,
                &[Focusable, LiveRegion, LabelAndValue(DomText), Selectable],
            ),
            EngineSemanticsRole::Image => spec(
                ElementKind::Semantics,
                None,
                None,
                &[Focusable, LiveRegion, Tappable, Selectable],
            ),
            // The incrementable manages focus on its own `<input>` (its own focus manager), so it has no Focusable.
            EngineSemanticsRole::Incrementable | EngineSemanticsRole::Slider => spec(
                ElementKind::Semantics,
                None,
                None,
                &[LiveRegion, LabelAndValue(AriaLabel)],
            ),
            // The text field labels its own `<input>`.
            EngineSemanticsRole::TextField => spec(ElementKind::Semantics, None, None, &[]),
            EngineSemanticsRole::PlatformView => semantics(None, AriaLabel, &[]),
            // `SemanticRouteBase`: the route names itself with `aria-label`, not `LabelAndValue`.
            EngineSemanticsRole::Dialog => spec(
                ElementKind::Semantics,
                Some("dialog"),
                None,
                &[Focusable, LiveRegion],
            ),
            EngineSemanticsRole::AlertDialog => spec(
                ElementKind::Semantics,
                Some("alertdialog"),
                None,
                &[Focusable, LiveRegion],
            ),
            EngineSemanticsRole::Link => spec(ElementKind::Link, None, Some(DomText), &[Tappable]),
            // Sized span: an empty `<header>` with only `aria-label` reads "empty banner", and crawlers ignore ARIA
            // labels.
            EngineSemanticsRole::Header => spec(ElementKind::Header, None, Some(SizedSpan), &[]),
            EngineSemanticsRole::Tab => semantics(Some("tab"), AriaLabel, &[Tappable, SetPosition]),
            EngineSemanticsRole::TabList => semantics(Some("tablist"), AriaLabel, &[]),
            EngineSemanticsRole::TabPanel => semantics(Some("tabpanel"), AriaLabel, &[]),
            EngineSemanticsRole::Table => semantics(Some("table"), AriaLabel, &[]),
            // Sized span: a leaf's `aria-label` would be ignored, and DOM text gets the wrong rect.
            EngineSemanticsRole::Cell => semantics(Some("cell"), SizedSpan, &[]),
            EngineSemanticsRole::Row => semantics(Some("row"), AriaLabel, &[SetPosition]),
            EngineSemanticsRole::ColumnHeader => semantics(Some("columnheader"), AriaLabel, &[]),
            EngineSemanticsRole::RadioGroup => semantics(Some("radiogroup"), AriaLabel, &[]),
            EngineSemanticsRole::Status => semantics(Some("status"), AriaLabel, &[]),
            EngineSemanticsRole::Alert => semantics(Some("alert"), AriaLabel, &[]),
            EngineSemanticsRole::List => semantics(Some("list"), AriaLabel, &[]),
            EngineSemanticsRole::ListItem => semantics(Some("listitem"), AriaLabel, &[SetPosition]),
            EngineSemanticsRole::ProgressBar => semantics(Some("progressbar"), AriaLabel, &[]),
            EngineSemanticsRole::Menu => semantics(Some("menu"), AriaLabel, &[]),
            EngineSemanticsRole::MenuBar => semantics(Some("menubar"), AriaLabel, &[]),
            EngineSemanticsRole::MenuItem => semantics(
                Some("menuitem"),
                AriaLabel,
                &[CanDisable, Tappable, SetPosition],
            ),
            // Tappable is Parallax's: without it a screen reader's click on the item reached nothing.
            EngineSemanticsRole::MenuItemCheckbox => semantics(
                Some("menuitemcheckbox"),
                AriaLabel,
                &[Checkable, CanDisable, Tappable, SetPosition],
            ),
            EngineSemanticsRole::MenuItemRadio => semantics(
                Some("menuitemradio"),
                AriaLabel,
                &[Checkable, CanDisable, Tappable, SetPosition],
            ),
            EngineSemanticsRole::Complementary => semantics(Some("complementary"), AriaLabel, &[]),
            EngineSemanticsRole::ContentInfo => semantics(Some("contentinfo"), AriaLabel, &[]),
            EngineSemanticsRole::Main => semantics(Some("main"), AriaLabel, &[]),
            EngineSemanticsRole::Navigation => semantics(Some("navigation"), AriaLabel, &[]),
            EngineSemanticsRole::Region => semantics(Some("region"), AriaLabel, &[]),
            EngineSemanticsRole::Form => spec(ElementKind::Form, None, Some(AriaLabel), &[]),
            // Parallax's. A combo box is named by its label and shows its value (the chosen option) as its content,
            // as APG's select-only combo box; its popup, expanded state and active option come from `ARIA_STATES`
            // and the basics.
            EngineSemanticsRole::ComboBox => {
                semantics(Some("combobox"), AriaLabelValueAsText, &[Tappable])
            }
            EngineSemanticsRole::ListBox => semantics(Some("listbox"), AriaLabel, &[]),
            EngineSemanticsRole::ListBoxOption => semantics(
                Some("option"),
                AriaLabel,
                &[CanDisable, Tappable, SetPosition],
            ),
            EngineSemanticsRole::Tooltip => semantics(Some("tooltip"), AriaLabel, &[]),
            EngineSemanticsRole::Grid => semantics(Some("grid"), AriaLabel, &[]),
            EngineSemanticsRole::GridCell => {
                semantics(Some("gridcell"), AriaLabel, &[CanDisable, Tappable])
            }
        }
    }

    /// Whether the role is a menu container, whose items it `aria-owns` and inside which unlabelled containers are
    /// `role="none"` (`hasMenuAncestor`).
    pub fn is_menu(self) -> bool {
        matches!(
            self,
            EngineSemanticsRole::Menu | EngineSemanticsRole::MenuBar
        )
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

    /// Whether this object represents a heading. Labeled empty headers are treated as headings too.
    pub fn is_heading(&self) -> bool {
        self.heading_level != 0 || self.flags.is_header && self.has_label() && !self.has_children()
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

    /// A shown live region's politeness.
    pub fn live_region(&self) -> Option<Assertiveness> {
        self.flags.live.filter(|_| !self.flags.is_hidden)
    }

    pub fn is_enabled(&self) -> bool {
        self.flags.is_enabled != Tristate::IsFalse
    }

    pub fn has_label(&self) -> bool {
        !self.label.is_empty()
    }

    /// Whether the menu item opens a menu (`hasExpandedState`).
    pub fn has_expanded_state(&self) -> bool {
        self.flags.is_expanded != Tristate::None
    }
}

/// `_getEngineSemanticsRole`: the most specific role takes precedence.
pub fn get_engine_semantics_role(node: &SemanticsNodeUpdate) -> EngineSemanticsRole {
    if node.platform_view.is_some() {
        return EngineSemanticsRole::PlatformView;
    }
    let by_role = match node.role {
        SemanticsRole::Tab => Some(EngineSemanticsRole::Tab),
        SemanticsRole::TabPanel => Some(EngineSemanticsRole::TabPanel),
        SemanticsRole::TabBar => Some(EngineSemanticsRole::TabList),
        SemanticsRole::Dialog => Some(EngineSemanticsRole::Dialog),
        SemanticsRole::AlertDialog => Some(EngineSemanticsRole::AlertDialog),
        SemanticsRole::Table => Some(EngineSemanticsRole::Table),
        SemanticsRole::Cell => Some(EngineSemanticsRole::Cell),
        SemanticsRole::Row => Some(EngineSemanticsRole::Row),
        SemanticsRole::ColumnHeader => Some(EngineSemanticsRole::ColumnHeader),
        SemanticsRole::RadioGroup => Some(EngineSemanticsRole::RadioGroup),
        SemanticsRole::Menu => Some(EngineSemanticsRole::Menu),
        SemanticsRole::MenuBar => Some(EngineSemanticsRole::MenuBar),
        SemanticsRole::MenuItem => Some(EngineSemanticsRole::MenuItem),
        SemanticsRole::MenuItemCheckbox => Some(EngineSemanticsRole::MenuItemCheckbox),
        SemanticsRole::MenuItemRadio => Some(EngineSemanticsRole::MenuItemRadio),
        SemanticsRole::Alert => Some(EngineSemanticsRole::Alert),
        SemanticsRole::Status => Some(EngineSemanticsRole::Status),
        // AccessKit's list is its own scroll container (Flutter's list sits inside a scrollable): the scrollable
        // takes it, as a `role="list"`.
        SemanticsRole::List if node.is_scroll_container() => None,
        SemanticsRole::List => Some(EngineSemanticsRole::List),
        SemanticsRole::ListItem => Some(EngineSemanticsRole::ListItem),
        SemanticsRole::Complementary => Some(EngineSemanticsRole::Complementary),
        SemanticsRole::ContentInfo => Some(EngineSemanticsRole::ContentInfo),
        SemanticsRole::Main => Some(EngineSemanticsRole::Main),
        SemanticsRole::Navigation => Some(EngineSemanticsRole::Navigation),
        SemanticsRole::Region => Some(EngineSemanticsRole::Region),
        SemanticsRole::Form => Some(EngineSemanticsRole::Form),
        SemanticsRole::ProgressBar => Some(EngineSemanticsRole::ProgressBar),
        SemanticsRole::Slider => Some(EngineSemanticsRole::Slider),
        // An editable combo box is a text field (its `<input>` says combobox, text_field.rs).
        SemanticsRole::ComboBox if node.flags.is_text_field => None,
        SemanticsRole::ComboBox => Some(EngineSemanticsRole::ComboBox),
        // A list box or grid that scrolls is a scrollable with its role, as the list is.
        SemanticsRole::ListBox | SemanticsRole::Grid if node.is_scroll_container() => None,
        SemanticsRole::ListBox => Some(EngineSemanticsRole::ListBox),
        SemanticsRole::ListBoxOption => Some(EngineSemanticsRole::ListBoxOption),
        SemanticsRole::Tooltip => Some(EngineSemanticsRole::Tooltip),
        SemanticsRole::Grid => Some(EngineSemanticsRole::Grid),
        SemanticsRole::GridCell => Some(EngineSemanticsRole::GridCell),
        // Fallback to checking semantics properties.
        SemanticsRole::None => None,
    };
    if let Some(role) = by_role {
        return role;
    }
    // IMPORTANT: because headings also cover certain kinds of headers, the `heading` role has precedence over the
    //            `header` role.
    if node.is_heading() {
        EngineSemanticsRole::Heading
    } else if node.flags.is_text_field {
        EngineSemanticsRole::TextField
    } else if node.is_incrementable() {
        EngineSemanticsRole::Incrementable
    } else if node.is_visual_only() {
        EngineSemanticsRole::Image
    } else if node.is_checkable() {
        EngineSemanticsRole::Checkable
    } else if node.flags.is_link {
        EngineSemanticsRole::Link
    } else if node.flags.is_button {
        EngineSemanticsRole::Button
    } else if node.is_scroll_container() {
        EngineSemanticsRole::Scrollable
    } else if node.flags.is_header {
        EngineSemanticsRole::Header
    } else if node.is_button_like() {
        EngineSemanticsRole::Button
    } else {
        EngineSemanticsRole::Generic
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semantics::node::{PlatformView, SemanticsFlags};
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
        let rows: [(&str, SemanticsNodeUpdate, EngineSemanticsRole); 19] = [
            ("nothing: generic", base(), EngineSemanticsRole::Generic),
            (
                "a platform view beats every role",
                with(|n| {
                    n.platform_view = Some(PlatformView {
                        dom_id: "gpui-native-view-0".into(),
                    });
                    n.role = SemanticsRole::Dialog;
                }),
                EngineSemanticsRole::PlatformView,
            ),
            (
                "a ui.SemanticsRole beats the flags",
                with(|n| {
                    n.role = SemanticsRole::Tab;
                    n.heading_level = 1;
                }),
                EngineSemanticsRole::Tab,
            ),
            (
                "a list: list",
                with(|n| n.role = SemanticsRole::List),
                EngineSemanticsRole::List,
            ),
            (
                "a scrolling list (AccessKit's): scrollable",
                with(|n| {
                    n.role = SemanticsRole::List;
                    n.flags.has_implicit_scrolling = true;
                }),
                EngineSemanticsRole::Scrollable,
            ),
            (
                "heading beats text field",
                with(|n| {
                    n.heading_level = 1;
                    n.flags.is_text_field = true;
                }),
                EngineSemanticsRole::Heading,
            ),
            (
                "text field beats incrementable",
                with(|n| {
                    n.flags.is_text_field = true;
                    n.actions = vec![SemanticsAction::Increase];
                }),
                EngineSemanticsRole::TextField,
            ),
            (
                "link beats button",
                with(|n| {
                    n.flags.is_link = true;
                    n.flags.is_button = true;
                }),
                EngineSemanticsRole::Link,
            ),
            (
                "header without tap: header",
                with(|n| n.flags.is_header = true),
                EngineSemanticsRole::Header,
            ),
            (
                "scrollable beats header",
                with(|n| {
                    n.flags.is_header = true;
                    n.flags.has_implicit_scrolling = true;
                }),
                EngineSemanticsRole::Scrollable,
            ),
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
