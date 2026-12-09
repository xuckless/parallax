// `SemanticsNodeUpdate`, `SemanticsFlags`, `Tristate`, `CheckedState` and `SemanticsAction` keep the names and fields of
// flutter/flutter engine/src/flutter/lib/web_ui/lib/src/engine/semantics/semantics.dart (`SemanticsNodeUpdate`) and
// lib/ui/semantics.dart @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors.
// BSD-3-Clause, see third_party/flutter/LICENSE.

//! One node of GPUI's AccessKit tree as Flutter's web engine reads a node: `SemanticsNodeUpdate`'s fields, filled
//! from the AccessKit node by [`SemanticsNodeUpdate::from_node`]. The rest of the port reads only these fields, so
//! Flutter's role and behaviour code is kept as it is and the AccessKit glue is this file's tables.

use gpui::Assertiveness;
use gpui::accesskit::{
    Action, AutoComplete, CustomAction, HasPopup, Live, NodeId, Role, Toggled, TreeId,
};

/// Flutter's `ui.Tristate`: a flag the node may have no opinion on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tristate {
    #[default]
    None,
    IsTrue,
    IsFalse,
}

impl Tristate {
    fn from_option(value: Option<bool>) -> Self {
        match value {
            None => Tristate::None,
            Some(true) => Tristate::IsTrue,
            Some(false) => Tristate::IsFalse,
        }
    }
}

/// Flutter's `ui.CheckedState`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckedState {
    #[default]
    None,
    IsTrue,
    IsFalse,
    Mixed,
}

/// Flutter's `ui.SemanticsValidationResult`: whether a form control's value passed validation (`aria-invalid`).
/// AccessKit says only `invalid`, so `Valid` never comes from GPUI's tree; it is kept for Flutter's mapping.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SemanticsValidationResult {
    #[default]
    None,
    Valid,
    Invalid,
}

/// Flutter's `ui.SemanticsFlags`, the flags the ported roles and behaviours read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SemanticsFlags {
    pub is_checked: CheckedState,
    pub is_toggled: Tristate,
    pub is_selected: Tristate,
    pub is_enabled: Tristate,
    pub is_focused: Tristate,
    pub is_expanded: Tristate,
    pub is_required: Tristate,
    pub is_button: bool,
    pub is_image: bool,
    pub is_hidden: bool,
    pub is_in_mutually_exclusive_group: bool,
    pub has_implicit_scrolling: bool,
    /// A live region's politeness (AccessKit's `live`; Flutter's `isLiveRegion`, always polite there).
    pub live: Option<Assertiveness>,
    pub is_text_field: bool,
    pub is_multiline: bool,
    pub is_obscured: bool,
    pub is_link: bool,
    pub is_header: bool,
    /// The route names itself: a dialog (AccessKit's only routes) with a label.
    pub names_route: bool,
    /// Parallax's, from AccessKit (Flutter has none): the content is loading (`aria-busy`).
    pub is_busy: bool,
}

/// Flutter's `ui.SemanticsAction`, the actions the ported roles send or read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SemanticsAction {
    Tap,
    ScrollLeft,
    ScrollRight,
    ScrollUp,
    ScrollDown,
    Increase,
    Decrease,
    Focus,
    ScrollToOffset,
    /// `customAction`: one of the node's [`SemanticsNodeUpdate::custom_actions`], named by the request's data.
    CustomAction,
}

/// Flutter action ↔ AccessKit action, both ways: a node supports the Flutter action when it supports the AccessKit
/// one, and a DOM event that sends the Flutter action sends the AccessKit request. Add a row to map another action.
pub const ACTIONS: [(SemanticsAction, Action); 10] = [
    (SemanticsAction::Tap, Action::Click),
    (SemanticsAction::ScrollLeft, Action::ScrollLeft),
    (SemanticsAction::ScrollRight, Action::ScrollRight),
    (SemanticsAction::ScrollUp, Action::ScrollUp),
    (SemanticsAction::ScrollDown, Action::ScrollDown),
    (SemanticsAction::Increase, Action::Increment),
    (SemanticsAction::Decrease, Action::Decrement),
    (SemanticsAction::Focus, Action::Focus),
    (SemanticsAction::ScrollToOffset, Action::SetScrollOffset),
    (SemanticsAction::CustomAction, Action::CustomAction),
];

impl SemanticsAction {
    /// The AccessKit action a DOM event sends for this one (`ACTIONS`).
    pub fn accesskit(self) -> Option<Action> {
        ACTIONS
            .iter()
            .find(|(action, _)| *action == self)
            .map(|(_, accesskit)| *accesskit)
    }
}

/// Flutter's `ui.SemanticsRole`, the roles that pick an `EngineSemanticsRole` before the flags do. Dropped: the ones
/// Flutter's web engine does not implement yet (`dragHandle`, `spinButton`, `comboBox`, `tooltip`, `hotKey`) and
/// `loadingSpinner` (AccessKit has no spinner apart from its progress indicator).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SemanticsRole {
    #[default]
    None,
    Tab,
    TabPanel,
    TabBar,
    Dialog,
    AlertDialog,
    Table,
    Cell,
    Row,
    ColumnHeader,
    RadioGroup,
    Menu,
    MenuBar,
    MenuItem,
    MenuItemCheckbox,
    MenuItemRadio,
    Alert,
    Status,
    List,
    ListItem,
    Complementary,
    ContentInfo,
    Main,
    Navigation,
    Region,
    Form,
    ProgressBar,
    Slider,
    /// Parallax's, for roles Flutter's web engine has no `ui.SemanticsRole` for (its `comboBox` is unimplemented):
    /// AccessKit's combo box, list box and option, tooltip, and an interactive grid and its cells (a calendar).
    ComboBox,
    ListBox,
    ListBoxOption,
    Tooltip,
    Grid,
    GridCell,
}

/// Flutter's `ui.SemanticsInputType`: the kind of text a text field takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SemanticsInputType {
    #[default]
    None,
    Search,
    Url,
    Phone,
    Email,
}

/// The text field a role implies (Flutter's `isTextField`, `isMultiline`, `isObscured` and `inputType`).
#[derive(Clone, Copy, Debug)]
enum TextField {
    SingleLine(SemanticsInputType),
    Multiline,
    Obscured,
}

/// What an AccessKit role says in Flutter's terms: the `ui.SemanticsRole` and the flags the role implies.
#[derive(Clone, Copy, Debug, Default)]
struct RoleFlags {
    role: SemanticsRole,
    is_button: bool,
    is_image: bool,
    /// The checked state comes from `toggled` as a check box (`isChecked`), or as a switch (`isToggled`).
    checked_from_toggled: Option<Checked>,
    is_in_mutually_exclusive_group: bool,
    has_implicit_scrolling: bool,
    /// Label nodes (GPUI's text) carry their text as `value`, which Flutter calls the label.
    label_from_value: bool,
    text_field: Option<TextField>,
    is_link: bool,
    is_header: bool,
    scopes_route: bool,
}

#[derive(Clone, Copy, Debug)]
enum Checked {
    AsChecked,
    AsToggled,
}

const NO_FLAGS: RoleFlags = RoleFlags {
    role: SemanticsRole::None,
    is_button: false,
    is_image: false,
    checked_from_toggled: None,
    is_in_mutually_exclusive_group: false,
    has_implicit_scrolling: false,
    label_from_value: false,
    text_field: None,
    is_link: false,
    is_header: false,
    scopes_route: false,
};

/// A row whose AccessKit role is a `ui.SemanticsRole` and implies no flag.
const fn role(role: SemanticsRole) -> RoleFlags {
    RoleFlags { role, ..NO_FLAGS }
}

const fn text_field(text_field: TextField) -> RoleFlags {
    RoleFlags {
        text_field: Some(text_field),
        ..NO_FLAGS
    }
}

/// AccessKit role → Flutter role and flags. A role with no row has none (Flutter then picks by actions: tappable,
/// incrementable, ...). Add a row to give another AccessKit role its Flutter counterpart.
const ROLES: [(Role, RoleFlags); 54] = [
    (
        Role::TextInput,
        text_field(TextField::SingleLine(SemanticsInputType::None)),
    ),
    // An editable combobox is its text input (APG puts the combobox role on the input): a text field whose role is
    // the combo box's, which its `<input>` (and the IME mirror while editing) carries as `role="combobox"`.
    (
        Role::EditableComboBox,
        RoleFlags {
            role: SemanticsRole::ComboBox,
            ..text_field(TextField::SingleLine(SemanticsInputType::None))
        },
    ),
    (
        Role::SearchInput,
        text_field(TextField::SingleLine(SemanticsInputType::Search)),
    ),
    (
        Role::UrlInput,
        text_field(TextField::SingleLine(SemanticsInputType::Url)),
    ),
    (
        Role::PhoneNumberInput,
        text_field(TextField::SingleLine(SemanticsInputType::Phone)),
    ),
    (
        Role::EmailInput,
        text_field(TextField::SingleLine(SemanticsInputType::Email)),
    ),
    (Role::MultilineTextInput, text_field(TextField::Multiline)),
    (Role::PasswordInput, text_field(TextField::Obscured)),
    (
        Role::Link,
        RoleFlags {
            is_link: true,
            ..NO_FLAGS
        },
    ),
    // The `<header>` element is ARIA's banner.
    (
        Role::Banner,
        RoleFlags {
            is_header: true,
            ..NO_FLAGS
        },
    ),
    (
        Role::Header,
        RoleFlags {
            is_header: true,
            ..NO_FLAGS
        },
    ),
    (
        Role::Dialog,
        RoleFlags {
            role: SemanticsRole::Dialog,
            scopes_route: true,
            ..NO_FLAGS
        },
    ),
    (
        Role::AlertDialog,
        RoleFlags {
            role: SemanticsRole::AlertDialog,
            scopes_route: true,
            ..NO_FLAGS
        },
    ),
    (Role::Tab, role(SemanticsRole::Tab)),
    (Role::TabPanel, role(SemanticsRole::TabPanel)),
    (Role::TabList, role(SemanticsRole::TabBar)),
    (Role::Table, role(SemanticsRole::Table)),
    (Role::Grid, role(SemanticsRole::Grid)),
    (Role::TreeGrid, role(SemanticsRole::Table)),
    (Role::Cell, role(SemanticsRole::Cell)),
    (Role::GridCell, role(SemanticsRole::GridCell)),
    (Role::ComboBox, role(SemanticsRole::ComboBox)),
    (Role::ListBox, role(SemanticsRole::ListBox)),
    (Role::ListBoxOption, role(SemanticsRole::ListBoxOption)),
    (Role::Tooltip, role(SemanticsRole::Tooltip)),
    (Role::Row, role(SemanticsRole::Row)),
    (Role::ColumnHeader, role(SemanticsRole::ColumnHeader)),
    (Role::RadioGroup, role(SemanticsRole::RadioGroup)),
    (Role::Menu, role(SemanticsRole::Menu)),
    (Role::MenuListPopup, role(SemanticsRole::Menu)),
    (Role::MenuBar, role(SemanticsRole::MenuBar)),
    (Role::MenuItem, role(SemanticsRole::MenuItem)),
    (
        Role::MenuItemCheckBox,
        RoleFlags {
            checked_from_toggled: Some(Checked::AsChecked),
            ..role(SemanticsRole::MenuItemCheckbox)
        },
    ),
    (
        Role::MenuItemRadio,
        RoleFlags {
            checked_from_toggled: Some(Checked::AsChecked),
            ..role(SemanticsRole::MenuItemRadio)
        },
    ),
    (Role::Alert, role(SemanticsRole::Alert)),
    (Role::Status, role(SemanticsRole::Status)),
    (Role::List, role(SemanticsRole::List)),
    (Role::ListItem, role(SemanticsRole::ListItem)),
    (Role::Complementary, role(SemanticsRole::Complementary)),
    (Role::ContentInfo, role(SemanticsRole::ContentInfo)),
    (Role::Main, role(SemanticsRole::Main)),
    (Role::Navigation, role(SemanticsRole::Navigation)),
    (Role::Region, role(SemanticsRole::Region)),
    (Role::Form, role(SemanticsRole::Form)),
    (Role::ProgressIndicator, role(SemanticsRole::ProgressBar)),
    (
        Role::Button,
        RoleFlags {
            is_button: true,
            ..NO_FLAGS
        },
    ),
    (
        Role::DefaultButton,
        RoleFlags {
            is_button: true,
            ..NO_FLAGS
        },
    ),
    (
        Role::Image,
        RoleFlags {
            is_image: true,
            ..NO_FLAGS
        },
    ),
    (
        Role::CheckBox,
        RoleFlags {
            checked_from_toggled: Some(Checked::AsChecked),
            ..NO_FLAGS
        },
    ),
    (
        Role::Switch,
        RoleFlags {
            checked_from_toggled: Some(Checked::AsToggled),
            ..NO_FLAGS
        },
    ),
    (
        Role::RadioButton,
        RoleFlags {
            checked_from_toggled: Some(Checked::AsChecked),
            is_in_mutually_exclusive_group: true,
            ..NO_FLAGS
        },
    ),
    (
        Role::ScrollView,
        RoleFlags {
            has_implicit_scrolling: true,
            ..NO_FLAGS
        },
    ),
    (
        Role::Slider,
        RoleFlags {
            role: SemanticsRole::Slider,
            ..NO_FLAGS
        },
    ),
    (
        Role::Label,
        RoleFlags {
            label_from_value: true,
            ..NO_FLAGS
        },
    ),
];

/// A rectangle in GPUI's window coordinates (device pixels, as AccessKit bounds are).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Rect {
    pub fn width(&self) -> f64 {
        self.right - self.left
    }

    pub fn height(&self) -> f64 {
        self.bottom - self.top
    }
}

/// Flutter's `SemanticsNodeUpdate`, the fields the ported code reads. Strings are empty when unset, as Flutter's are.
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticsNodeUpdate {
    pub id: NodeId,
    pub flags: SemanticsFlags,
    pub actions: Vec<SemanticsAction>,
    pub rect: Rect,
    pub identifier: String,
    pub label: String,
    pub hint: String,
    pub value: String,
    pub increased_value: String,
    pub decreased_value: String,
    pub tooltip: String,
    /// Traversal order, which is also hit-test order: AccessKit has one child order.
    pub children: Vec<NodeId>,
    pub scroll_position: f64,
    pub scroll_extent_max: f64,
    pub scroll_extent_min: f64,
    pub heading_level: usize,
    pub role: SemanticsRole,
    /// Nodes read as this node's children wherever they are in the tree (`aria-owns`): AccessKit's `owns`, the
    /// parent's side of Flutter's `traversalParent`.
    pub owns: Vec<NodeId>,
    pub link_url: String,
    pub input_type: SemanticsInputType,
    /// A progress bar's range (Flutter's `minValue` / `maxValue`).
    pub min_value: String,
    pub max_value: String,
    /// The item's position in its set from 1 and the set's size (`aria-posinset`, `aria-setsize`): AccessKit counts
    /// positions from 0 and may put the size on the set's container. Flutter has neither.
    pub position_in_set: Option<usize>,
    pub size_of_set: Option<usize>,
    /// The native view this node is the placeholder of (Flutter's `platformViewId`): not AccessKit's, the platform
    /// window says which nodes are ([`crate::semantics::host`]).
    pub platform_view: Option<PlatformView>,
    /// Where the node's actions go: its id in the AccessKit tree it belongs to (the window's, or a graft's).
    pub target: ActionTarget,
    /// Flutter's `validationResult` (`aria-invalid`).
    pub validation_result: SemanticsValidationResult,
    /// The nodes this node controls (`aria-controls`): AccessKit's `controls`, which GPUI resolves from authors'
    /// identifiers (patch 0109), so Flutter's `controlsNodes` identifiers and `identifiersToIds` are not needed.
    pub controls: Vec<NodeId>,
    /// The nodes that label and describe this node (`aria-labelledby`, `aria-describedby`): AccessKit's
    /// `labelled_by` / `described_by`, resolved by GPUI the same way (patch 0109). Flutter has neither.
    pub labelled_by: Vec<NodeId>,
    pub described_by: Vec<NodeId>,
    /// Parallax's, from AccessKit (Flutter has none of them): the node it reports as focused while it keeps DOM
    /// focus (`aria-activedescendant`), the popup it opens (`aria-haspopup`), how it completes typing
    /// (`aria-autocomplete`).
    pub active_descendant: Option<NodeId>,
    pub has_popup: Option<HasPopup>,
    pub auto_complete: Option<AutoComplete>,
    /// The node's custom actions (GPUI's `aria_custom_action`): Flutter's `additionalActions` holds their ids and
    /// its custom action updates their labels; AccessKit's node carries both. Flutter's web engine shows none;
    /// Parallax gives each a button (`SemanticBehavior::CustomActions`).
    pub custom_actions: Vec<CustomAction>,
}

/// A native view's element, which its placeholder's element `aria-owns` (Flutter's `getPlatformViewDomId`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformView {
    pub dom_id: String,
}

/// A node as an AccessKit action request names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionTarget {
    pub node: NodeId,
    pub tree: TreeId,
}

impl ActionTarget {
    pub fn root(node: NodeId) -> Self {
        Self {
            node,
            tree: TreeId::ROOT,
        }
    }
}

/// A node's id in the semantics tree, unique across the window's tree and the trees grafted into it: the window's
/// nodes keep their AccessKit ids (so `px-semantic-node-N` is GPUI's id), a graft's are mixed with its tree's
/// index. `accesskit_consumer`'s id is `local << 64 | tree index` as a `u128`.
pub fn semantics_id(id: accesskit_consumer::FullNodeId) -> NodeId {
    let id = u128::from(id);
    let (local, tree_index) = ((id >> 64) as u64, id as u64);
    match tree_index {
        0 => NodeId(local),
        // SplitMix64's finaliser: a graft's small ids land far from each other and from the window's.
        _ => {
            let mut z = local ^ tree_index.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            NodeId(z ^ (z >> 31))
        }
    }
}

/// Flutter's defaults (`SemanticsTester.updateNode`'s): empty strings, no flags, no children, a zero rect.
impl Default for SemanticsNodeUpdate {
    fn default() -> Self {
        Self {
            id: NodeId(0),
            flags: SemanticsFlags::default(),
            actions: Vec::new(),
            rect: Rect::default(),
            identifier: String::new(),
            label: String::new(),
            hint: String::new(),
            value: String::new(),
            increased_value: String::new(),
            decreased_value: String::new(),
            tooltip: String::new(),
            children: Vec::new(),
            scroll_position: 0.0,
            scroll_extent_max: 0.0,
            scroll_extent_min: 0.0,
            heading_level: 0,
            role: SemanticsRole::None,
            owns: Vec::new(),
            link_url: String::new(),
            input_type: SemanticsInputType::None,
            min_value: String::new(),
            max_value: String::new(),
            position_in_set: None,
            size_of_set: None,
            platform_view: None,
            target: ActionTarget::root(NodeId(0)),
            validation_result: SemanticsValidationResult::None,
            controls: Vec::new(),
            labelled_by: Vec::new(),
            described_by: Vec::new(),
            active_descendant: None,
            has_popup: None,
            auto_complete: None,
            custom_actions: Vec::new(),
        }
    }
}

impl SemanticsNodeUpdate {
    /// Flutter's fields from AccessKit's node `node` of the consumer tree `state` (bounds in window coordinates, focus
    /// from the tree; a graft node's child is its tree's root). The one place that reads AccessKit properties.
    pub fn from_node(
        node: &accesskit_consumer::NodeRef,
        state: &accesskit_consumer::TreeState,
    ) -> Self {
        let data = node.data();
        let role_flags = ROLES
            .iter()
            .find(|(role, _)| *role == data.role())
            .map_or(NO_FLAGS, |(_, flags)| *flags);
        let supports = |action| data.supports_action(action);
        let actions: Vec<SemanticsAction> = ACTIONS
            .iter()
            .filter(|(_, accesskit)| supports(*accesskit))
            .map(|(action, _)| *action)
            .collect();
        let toggled = data.toggled();
        let checked = |state: Option<Toggled>| match state {
            None => CheckedState::None,
            Some(Toggled::True) => CheckedState::IsTrue,
            Some(Toggled::False) => CheckedState::IsFalse,
            Some(Toggled::Mixed) => CheckedState::Mixed,
        };
        let (is_checked, is_toggled) = match role_flags.checked_from_toggled {
            None => (CheckedState::None, Tristate::None),
            Some(Checked::AsChecked) => (checked(toggled.or(Some(Toggled::False))), Tristate::None),
            Some(Checked::AsToggled) => (
                CheckedState::None,
                Tristate::from_option(Some(toggled == Some(Toggled::True))),
            ),
        };
        let interactive = supports(Action::Click) || supports(Action::Focus);
        let is_enabled = match (data.is_disabled(), interactive) {
            (true, _) => Tristate::IsFalse,
            (false, true) => Tristate::IsTrue,
            (false, false) => Tristate::None,
        };
        // Only nodes that take focus have an opinion: GPUI's tree points focus at the root when nothing has it.
        let is_focused = match (supports(Action::Focus), node.is_focused_in_tree()) {
            (true, true) => Tristate::IsTrue,
            (true, false) => Tristate::IsFalse,
            (false, _) => Tristate::None,
        };
        let rect = node.bounding_box().map_or(Rect::default(), |bounds| Rect {
            left: bounds.x0,
            top: bounds.y0,
            right: bounds.x1,
            bottom: bounds.y1,
        });
        let text = |value: Option<&str>| value.unwrap_or_default().to_string();
        let (label, value) = match role_flags.label_from_value {
            true => (text(data.value().or(data.label())), String::new()),
            // The text value, else the numeric one (a slider's).
            false => (
                text(data.label()),
                match (data.value(), data.numeric_value()) {
                    (Some(value), _) => value.to_string(),
                    (None, Some(number)) => format_number(number),
                    (None, None) => String::new(),
                },
            ),
        };
        // Vertical scrolling wins, as in Flutter's `isVerticalScrollContainer` checks.
        let vertical = data.scroll_y_max().is_some()
            || supports(Action::ScrollDown)
            || supports(Action::ScrollUp);
        let (scroll_position, scroll_extent_min, scroll_extent_max) = match vertical {
            true => (data.scroll_y(), data.scroll_y_min(), data.scroll_y_max()),
            false => (data.scroll_x(), data.scroll_x_min(), data.scroll_x_max()),
        };
        // Whether the value has reached `limit` going in `direction` (1: up to the maximum, -1: down to the minimum).
        let at_limit = |limit: Option<f64>, direction: f64| match (data.numeric_value(), limit) {
            (Some(value), Some(limit)) => (value - limit) * direction >= 0.0,
            (None, _) | (_, None) => false,
        };
        let step = |sign: f64| {
            let value = data.numeric_value()?;
            let step = data.numeric_value_step().unwrap_or(1.0);
            Some(format_number(value + sign * step))
        };
        let (local_id, tree_id) = node.locate();
        // A relation's nodes (owns, controls, labelled by, described by) as semantics ids; one not in the tree drops.
        let related = |ids: &[NodeId]| -> Vec<NodeId> {
            ids.iter()
                .filter_map(|related| state.node_by_tree_local_id(*related, tree_id))
                .map(|related| semantics_id(related.id()))
                .collect()
        };
        let names_route = role_flags.scopes_route && !label.trim().is_empty();
        let number = |value: Option<f64>| value.map(format_number).unwrap_or_default();
        Self {
            id: semantics_id(node.id()),
            flags: SemanticsFlags {
                is_checked,
                is_toggled,
                is_selected: Tristate::from_option(data.is_selected()),
                is_enabled,
                is_focused,
                is_expanded: Tristate::from_option(data.is_expanded()),
                is_required: match data.is_required() {
                    true => Tristate::IsTrue,
                    false => Tristate::None,
                },
                is_button: role_flags.is_button,
                is_image: role_flags.is_image,
                is_hidden: data.is_hidden(),
                is_in_mutually_exclusive_group: role_flags.is_in_mutually_exclusive_group,
                // A scroll container reports its range (patch 0075), whatever its role.
                has_implicit_scrolling: role_flags.has_implicit_scrolling
                    || data.scroll_y_max().is_some()
                    || data.scroll_x_max().is_some(),
                live: match data.live() {
                    None | Some(Live::Off) => None,
                    Some(Live::Polite) => Some(Assertiveness::Polite),
                    Some(Live::Assertive) => Some(Assertiveness::Assertive),
                },
                is_text_field: role_flags.text_field.is_some(),
                is_multiline: matches!(role_flags.text_field, Some(TextField::Multiline)),
                is_obscured: matches!(role_flags.text_field, Some(TextField::Obscured)),
                is_link: role_flags.is_link,
                is_header: role_flags.is_header,
                names_route,
                is_busy: data.is_busy(),
            },
            // Flutter can step a value when its framework names the next one; AccessKit, when the action is there
            // and the value is short of its limit.
            increased_value: match supports(Action::Increment)
                && !at_limit(data.max_numeric_value(), 1.0)
            {
                true => step(1.0).unwrap_or_else(|| value.clone()),
                false => String::new(),
            },
            decreased_value: match supports(Action::Decrement)
                && !at_limit(data.min_numeric_value(), -1.0)
            {
                true => step(-1.0).unwrap_or_else(|| value.clone()),
                false => String::new(),
            },
            actions,
            rect,
            identifier: text(data.author_id()),
            label,
            hint: text(data.description()),
            value,
            tooltip: text(data.tooltip()),
            children: node.child_ids().map(semantics_id).collect(),
            scroll_position: scroll_position.unwrap_or_default(),
            scroll_extent_max: scroll_extent_max.unwrap_or_default(),
            scroll_extent_min: scroll_extent_min.unwrap_or_default(),
            // AccessKit counts a level from 0, Flutter's `headingLevel` (as ARIA) from 1.
            heading_level: match data.role() {
                Role::Heading => data.level().map_or(2, |level| level + 1),
                _ => 0,
            },
            role: role_flags.role,
            owns: related(data.owns()),
            link_url: text(data.url()),
            input_type: match role_flags.text_field {
                Some(TextField::SingleLine(input_type)) => input_type,
                Some(TextField::Multiline | TextField::Obscured) | None => SemanticsInputType::None,
            },
            min_value: number(data.min_numeric_value()),
            max_value: number(data.max_numeric_value()),
            // An item names its set's size, or its container does (patch 0080 moves it there).
            position_in_set: data.position_in_set().map(|index| index + 1),
            size_of_set: data.position_in_set().and_then(|_| {
                data.size_of_set().or_else(|| {
                    node.size_of_set_from_container(&|_: &accesskit_consumer::NodeRef| {
                        accesskit_consumer::FilterResult::Include
                    })
                })
            }),
            platform_view: None,
            target: ActionTarget {
                node: local_id,
                tree: tree_id,
            },
            validation_result: match data.invalid() {
                Some(_) => SemanticsValidationResult::Invalid,
                None => SemanticsValidationResult::None,
            },
            controls: related(data.controls()),
            labelled_by: related(data.labelled_by()),
            described_by: related(data.described_by()),
            active_descendant: data
                .active_descendant()
                .and_then(|active| state.node_by_tree_local_id(active, tree_id))
                .map(|active| semantics_id(active.id())),
            has_popup: data.has_popup(),
            auto_complete: data.auto_complete(),
            custom_actions: data.custom_actions().to_vec(),
        }
    }

    pub fn has_action(&self, action: SemanticsAction) -> bool {
        self.actions.contains(&action)
    }
}

/// `50` rather than `50.0`, as a screen reader reads it.
fn format_number(number: f64) -> String {
    format!("{number}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::accesskit::{Invalid, Node, TreeId, TreeInfo, TreeUpdate};

    fn update_for(node: Node, focused: bool) -> SemanticsNodeUpdate {
        let root = NodeId(0);
        let child = NodeId(1);
        let mut window = Node::new(Role::Window);
        window.set_children(vec![child]);
        let tree = accesskit_consumer::Tree::new(
            TreeUpdate {
                nodes: vec![(root, window), (child, node)],
                tree: Some(TreeInfo::new(root)),
                tree_id: TreeId::ROOT,
                focus: if focused { child } else { root },
            },
            true,
        );
        let state = tree.state();
        let node = state
            .node_by_tree_local_id(child, TreeId::ROOT)
            .expect("the child is in the tree");
        SemanticsNodeUpdate::from_node(&node, state)
    }

    fn node(role: Role, build: impl FnOnce(&mut Node)) -> Node {
        let mut node = Node::new(role);
        build(&mut node);
        node
    }

    /// Each row: AccessKit node → the Flutter fields it must give.
    #[test]
    fn accesskit_nodes_read_as_flutter_fields() {
        type Check = fn(&SemanticsNodeUpdate) -> bool;
        let rows: [(&str, Node, bool, Check); 28] = [
            (
                "custom actions: each with its id and label, and the customAction action",
                node(Role::ListItem, |n| {
                    n.add_action(Action::CustomAction);
                    n.push_custom_action(CustomAction {
                        id: 3,
                        description: "Delete".into(),
                    });
                }),
                false,
                |u| {
                    u.has_action(SemanticsAction::CustomAction)
                        && u.custom_actions
                            == [CustomAction {
                                id: 3,
                                description: "Delete".into(),
                            }]
                },
            ),
            ("button: isButton", node(Role::Button, |_| {}), false, |u| {
                u.flags.is_button
            }),
            (
                "label node: its value is the label",
                node(Role::Label, |n| n.set_value("Hello")),
                false,
                |u| u.label == "Hello" && u.value.is_empty(),
            ),
            (
                "click: tap action, enabled",
                node(Role::Button, |n| n.add_action(Action::Click)),
                false,
                |u| u.has_action(SemanticsAction::Tap) && u.flags.is_enabled == Tristate::IsTrue,
            ),
            (
                "disabled control: isEnabled false",
                node(Role::Button, |n| {
                    n.add_action(Action::Click);
                    n.set_disabled();
                }),
                false,
                |u| u.flags.is_enabled == Tristate::IsFalse,
            ),
            (
                "no actions: no enabled state",
                node(Role::GenericContainer, |_| {}),
                false,
                |u| u.flags.is_enabled == Tristate::None,
            ),
            (
                "check box toggled true: isChecked",
                node(Role::CheckBox, |n| n.set_toggled(Toggled::True)),
                false,
                |u| {
                    u.flags.is_checked == CheckedState::IsTrue
                        && u.flags.is_toggled == Tristate::None
                },
            ),
            (
                "check box with no toggled: unchecked",
                node(Role::CheckBox, |_| {}),
                false,
                |u| u.flags.is_checked == CheckedState::IsFalse,
            ),
            (
                "switch: isToggled",
                node(Role::Switch, |n| n.set_toggled(Toggled::True)),
                false,
                |u| {
                    u.flags.is_toggled == Tristate::IsTrue
                        && u.flags.is_checked == CheckedState::None
                },
            ),
            (
                "radio: checked, in a mutually exclusive group",
                node(Role::RadioButton, |n| n.set_toggled(Toggled::False)),
                false,
                |u| {
                    u.flags.is_checked == CheckedState::IsFalse
                        && u.flags.is_in_mutually_exclusive_group
                },
            ),
            (
                "focusable and focused",
                node(Role::Button, |n| n.add_action(Action::Focus)),
                true,
                |u| u.flags.is_focused == Tristate::IsTrue,
            ),
            (
                "focused without a Focus action (GPUI's root when nothing has focus): no opinion",
                node(Role::GenericContainer, |_| {}),
                true,
                |u| u.flags.is_focused == Tristate::None,
            ),
            (
                "focusable, not focused",
                node(Role::Button, |n| n.add_action(Action::Focus)),
                false,
                |u| u.flags.is_focused == Tristate::IsFalse,
            ),
            (
                "slider: numeric value, increase and decrease by its step",
                node(Role::Slider, |n| {
                    n.set_numeric_value(50.0);
                    n.set_numeric_value_step(10.0);
                    n.add_action(Action::Increment);
                    n.add_action(Action::Decrement);
                }),
                false,
                |u| {
                    u.role == SemanticsRole::Slider
                        && u.value == "50"
                        && u.increased_value == "60"
                        && u.decreased_value == "40"
                },
            ),
            (
                "polite live region",
                node(Role::Label, |n| n.set_live(Live::Polite)),
                false,
                |u| u.flags.live == Some(Assertiveness::Polite),
            ),
            (
                "heading: its level",
                node(Role::Heading, |n| n.set_level(2)),
                false,
                |u| u.heading_level == 3,
            ),
            (
                "text input: a text field",
                node(Role::TextInput, |_| {}),
                false,
                |u| u.flags.is_text_field && !u.flags.is_multiline && !u.flags.is_obscured,
            ),
            (
                "password input: an obscured text field",
                node(Role::PasswordInput, |_| {}),
                false,
                |u| u.flags.is_text_field && u.flags.is_obscured,
            ),
            (
                "email input: a text field of the email type",
                node(Role::EmailInput, |_| {}),
                false,
                |u| u.flags.is_text_field && u.input_type == SemanticsInputType::Email,
            ),
            (
                "link: its url",
                node(Role::Link, |n| n.set_url("https://example.com")),
                false,
                |u| u.flags.is_link && u.link_url == "https://example.com",
            ),
            (
                "list item: ARIA's position (from 1) and its set's size",
                node(Role::ListItem, |n| {
                    n.set_position_in_set(0);
                    n.set_size_of_set(3);
                }),
                false,
                |u| u.position_in_set == Some(1) && u.size_of_set == Some(3),
            ),
            (
                "a dialog with a label names its route",
                node(Role::Dialog, |n| n.set_label("Close the dialog?")),
                false,
                |u| u.role == SemanticsRole::Dialog && u.flags.names_route,
            ),
            (
                "invalid: Flutter's invalid validation result",
                node(Role::TextInput, |n| n.set_invalid(Invalid::True)),
                false,
                |u| u.validation_result == SemanticsValidationResult::Invalid,
            ),
            ("busy", node(Role::List, |n| n.set_busy()), false, |u| {
                u.flags.is_busy
            }),
            (
                "has popup and autocomplete",
                node(Role::ComboBox, |n| {
                    n.set_has_popup(HasPopup::Listbox);
                    n.set_auto_complete(AutoComplete::List);
                }),
                false,
                |u| {
                    u.has_popup == Some(HasPopup::Listbox)
                        && u.auto_complete == Some(AutoComplete::List)
                },
            ),
            (
                "controls: the controlled node's id",
                node(Role::ComboBox, |n| n.set_controls(vec![NodeId(0)])),
                false,
                |u| u.controls == [NodeId(0)],
            ),
            (
                "a focused node keeps DOM focus and names its active descendant",
                node(Role::ComboBox, |n| {
                    n.add_action(Action::Focus);
                    n.set_active_descendant(NodeId(0));
                }),
                true,
                |u| u.active_descendant == Some(NodeId(0)) && u.has_focus(),
            ),
            (
                "a node in the window's tree keeps its id and targets the window's tree",
                node(Role::Button, |_| {}),
                false,
                |u| u.id == NodeId(1) && u.target == ActionTarget::root(NodeId(1)),
            ),
        ];
        for (name, node, focused, check) in rows {
            let update = update_for(node, focused);
            assert!(check(&update), "{name}: {update:?}");
        }
    }

    #[test]
    fn every_flutter_action_has_one_accesskit_action() {
        for (action, accesskit) in ACTIONS {
            assert_eq!(action.accesskit(), Some(accesskit), "{action:?}");
            assert_eq!(
                ACTIONS.iter().filter(|(a, _)| *a == action).count(),
                1,
                "{action:?}"
            );
        }
    }
}
