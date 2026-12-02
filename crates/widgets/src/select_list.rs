// Ports, from longbridge/gpui-kit crates/component/src @ 57db94a (Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE): `searchable_list/vec.rs`'s `SelectGroup` (as a group title per item),
// `searchable_list/delegate.rs`'s default `contains` match, `searchable_list/adapter.rs`'s trailing check on the
// chosen row, `select.rs`'s `menu_width`/`menu_max_h` (the list as wide as the trigger) and `cleanable` clear button,
// `list/loading.rs`'s loading rows (one row). From adobe/react-spectrum @ 0621b6d (Copyright 2020 Adobe. Apache-2.0,
// see third_party/react-aria/LICENSE): `react-aria/src/selection/useSelectableCollection.ts`'s rule that only
// keyboard and code moves scroll the active option into view, and `react-stately/src/combobox/useComboBoxState.ts`'s
// rule that an empty list does not open (`allowsEmptyCollection` false). Rows are drawn by GPUI's `uniform_list`, so
// only the visible ones are built (gpui-base's `virtual_list.rs` is not ported).

//! The list behind [`crate::Select`] and [`crate::Combobox`]: which option is active, what a key, a press or a
//! typed letter does to it, and the themed listbox that draws it. Decisions are pure functions over plain values
//! (tested below, one row per state × input); the widgets only apply them. Behaviour follows the WAI-ARIA
//! Authoring Practices' select-only and editable combobox patterns. See docs/widgets-select.md.

use std::{cell::Cell, ops::Range, rc::Rc, time::Duration};

use web_time::Instant;

use gpui::{
    Anchor, AnyElement, App, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    KeyBinding, ListSizingBehavior, MouseButton, ParentElement as _, Pixels, Role, ScrollStrategy,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled as _,
    UniformListScrollHandle, Window, canvas, div, prelude::FluentBuilder as _, relative,
    uniform_list,
};

use parallax_motion::{Motion, Transition};

use crate::{
    A11yDisabledExt as _, ActiveTheme as _, ControlSize, DeferredPopover, GlobalState,
    LayoutDirection, Popup, StateStyle, StyledExt as _,
    actions::{Confirm, SelectDown, SelectFirst, SelectLast, SelectPageDown, SelectPageUp},
    state_style::resolve_style,
};

/// The key context a select's or combobox's outer element takes while its list is open: Tab and Alt+Up commit then.
pub(crate) const OPEN_CONTEXT: &str = "ListOpen";

/// The key context an open select's list takes while a type-ahead search runs: Space then types a space.
pub(crate) const TYPING_CONTEXT: &str = "TypeAhead";

gpui::actions!(
    ui,
    [
        /// Tab while the list is open: choose the active option, close, and move focus on (APG).
        SelectAndTab,
        /// Shift+Tab while the list is open: choose the active option, close, and move focus back.
        SelectAndTabPrev,
        /// Space during a type-ahead search: part of the search ("New York"), else Space's usual choose (APG).
        TypeSpace
    ]
);

/// Keys the ported roots do not bind: Home, End, Page Up and Page Down, Alt+Down (open), and, while open, Alt+Up
/// (choose and close), Tab, and Space during a type-ahead search. One row per key and context; add a row to bind
/// another.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("home", SelectFirst, Some("Select")),
        KeyBinding::new("end", SelectLast, Some("Select")),
        KeyBinding::new("pageup", SelectPageUp, Some("Select")),
        KeyBinding::new("pagedown", SelectPageDown, Some("Select")),
        KeyBinding::new("alt-down", SelectDown, Some("Select")),
        KeyBinding::new("alt-down", SelectDown, Some("Combobox")),
        KeyBinding::new("alt-up", Confirm { secondary: false }, Some(OPEN_CONTEXT)),
        KeyBinding::new("tab", SelectAndTab, Some(OPEN_CONTEXT)),
        KeyBinding::new("shift-tab", SelectAndTabPrev, Some(OPEN_CONTEXT)),
        KeyBinding::new("space", TypeSpace, Some(TYPING_CONTEXT)),
    ]);
}

/// APG: Page Up and Page Down jump ten options.
pub const PAGE_SIZE: usize = 10;

/// APG's type-ahead window: letters typed within it extend one search, a longer pause starts a new one.
pub const TYPE_AHEAD_TIMEOUT: Duration = Duration::from_millis(500);

/// The glyphs the list draws: the trigger's caret, the clear button and the chosen row's check (gpui-kit's
/// `IconName::ChevronDown`, `Close` and `Check`).
const CARET: &str = "▾";
const CLEAR: &str = "✕";
const CHECK: &str = "✓";

/// One option: the value it stands for, what it reads as, and how it is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectItem {
    /// What the option stands for: a select keeps its choice by value when its options change. The label unless
    /// set.
    pub value: SharedString,
    /// The text: drawn, read by screen readers, matched by type-ahead and the combobox filter.
    pub label: SharedString,
    /// A second, muted line under the label (also the option's accessibility description).
    pub description: Option<SharedString>,
    /// A leading glyph or emoji.
    pub icon: Option<SharedString>,
    /// The title of the group the option is in (gpui-kit's `SelectGroup`). Options with the same group sit
    /// together; a new group starts with a divider and, unless its title is empty, a header row.
    pub group: Option<SharedString>,
    pub disabled: bool,
}

impl SelectItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        let label = label.into();
        Self {
            value: label.clone(),
            label,
            description: None,
            icon: None,
            group: None,
            disabled: false,
        }
    }

    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = value.into();
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Puts the option in the group with this title; an empty title draws only the divider.
    pub fn group(mut self, title: impl Into<SharedString>) -> Self {
        self.group = Some(title.into());
        self
    }

    /// A disabled option is drawn and read, but keys skip it and a press does not choose it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Draws an option's content in place of its label and description: the row (hit box, highlight, check) stays
/// the list's, and the label stays the option's accessibility name.
pub type RenderItem = Rc<dyn Fn(&SelectItem, &mut Window, &mut App) -> AnyElement>;

/// The visible pieces of a select or combobox, each styled with `.part(ListPart::…, |s| …)` (docs/widgets-styling.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListPart {
    /// The select's trigger box (a combobox's field draws itself).
    Trigger,
    /// The chosen label or placeholder in a select's trigger.
    Value,
    /// The ▾.
    Caret,
    /// The ✕ of a cleanable select or combobox.
    Clear,
    /// The list's surface.
    Surface,
    /// An option row.
    Option,
    /// An option's leading glyph.
    OptionIcon,
    /// An option's second line.
    OptionDescription,
    /// The chosen option's ✓.
    Check,
    /// A group's header row.
    GroupHeader,
    /// The loading row.
    Loading,
    /// The description or error line under a select.
    HelpText,
}

/// States a part can be in. Their styles layer in this order over the part's own (later wins): [`STATE_ORDER`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListState {
    /// The highlighted option (keyboard or pointer).
    Active,
    /// The chosen option.
    Selected,
    /// The trigger while it has keyboard focus.
    Focused,
    /// The trigger while its list is open.
    Open,
    /// The trigger and help text of an invalid select.
    Invalid,
    /// A disabled select, combobox or option: always last.
    Disabled,
}

/// The layering order of state styles: the styling contract's (hover, focus, selected/open, invalid, then disabled
/// last).
const STATE_ORDER: [ListState; 6] = [
    ListState::Active,
    ListState::Focused,
    ListState::Selected,
    ListState::Open,
    ListState::Invalid,
    ListState::Disabled,
];

/// An app's styles for a list's parts: theme defaults → the part's style → its active states' styles, in
/// [`STATE_ORDER`]. One row per (part, state); add rows with [`ListStyles::part`] and [`ListStyles::part_state`].
#[derive(Clone, Default)]
pub struct ListStyles {
    rows: Vec<(ListPart, Option<ListState>, StyleRefinement)>,
}

impl ListStyles {
    /// Refines `part` in every state.
    pub fn part(mut self, part: ListPart, build: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.rows
            .push((part, None, build(StateStyle::default()).into_refinement()));
        self
    }

    /// Refines `part` while it is in `state`.
    pub fn part_state(
        mut self,
        part: ListPart,
        state: ListState,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.rows.push((
            part,
            Some(state),
            build(StateStyle::default()).into_refinement(),
        ));
        self
    }

    /// The app's refinement of `part` in the `active` states (laid over the theme's look by the caller).
    pub fn resolve(&self, part: ListPart, active: &[ListState]) -> StyleRefinement {
        let rows = |state: Option<ListState>| {
            self.rows
                .iter()
                .filter(move |(at, on, _)| *at == part && *on == state)
                .map(|(_, _, style)| style)
        };
        let base = resolve_style(&StyleRefinement::default(), rows(None));
        let states = STATE_ORDER
            .iter()
            .filter(|state| active.contains(state))
            .flat_map(|state| rows(Some(*state)));
        resolve_style(&base, states)
    }
}

/// Every transition a select's or combobox's list runs. Defaults are the theme's (`motion.open`, `motion.close`,
/// `motion.hover`), so an app restyles every list with the theme; one widget overrides with `.motion(|m| …)`.
/// Reduced motion still applies (parallax-motion's `MotionKind` table).
#[derive(Clone)]
pub struct ListMotion {
    /// The list appearing (its opacity 0 → 1).
    pub open: Transition,
    /// The list going away.
    pub close: Transition,
    /// The highlight fading in on a newly active option.
    pub highlight: Transition,
}

impl ListMotion {
    /// The theme's transitions.
    pub fn from_theme(cx: &App) -> Self {
        let motion = &cx.theme().motion;
        ListMotion {
            open: motion.open.clone(),
            close: motion.close.clone(),
            highlight: motion.hover.clone(),
        }
    }

    pub fn open(mut self, transition: impl Into<Transition>) -> Self {
        self.open = transition.into();
        self
    }

    pub fn close(mut self, transition: impl Into<Transition>) -> Self {
        self.close = transition.into();
        self
    }

    pub fn highlight(mut self, transition: impl Into<Transition>) -> Self {
        self.highlight = transition.into();
        self
    }
}

/// A widget's motion override: applied to the theme's [`ListMotion`] when the list next moves.
pub type MotionOverride = Rc<dyn Fn(ListMotion) -> ListMotion>;

/// Whether a combobox shows `item` for the typed text.
pub type Filter = Rc<dyn Fn(&SelectItem, &str) -> bool>;

/// The default filter: the label contains the text, ignoring case (gpui-kit's `SearchableListDelegate::matches`).
pub fn contains(item: &SelectItem, query: &str) -> bool {
    item.label.to_lowercase().contains(&query.to_lowercase())
}

/// The APG example's filter: the label starts with the text, ignoring case.
pub fn starts_with(item: &SelectItem, query: &str) -> bool {
    item.label.to_lowercase().starts_with(&query.to_lowercase())
}

/// The indices of the options `filter` keeps for `query`: APG list autocomplete.
pub fn matches(
    items: &[SelectItem],
    query: &str,
    filter: &dyn Fn(&SelectItem, &str) -> bool,
) -> Vec<usize> {
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| filter(item, query))
        .map(|(ix, _)| ix)
        .collect()
}

/// Where the active option goes. Indices are into the list as shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The committed option, else the first enabled one.
    Selected,
    First,
    Last,
    Next,
    Previous,
    PageDown,
    PageUp,
    /// This option, if it is enabled.
    Index(usize),
}

/// The popup's state: closed, or open with an active (visually focused) option.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListPopup {
    Closed,
    Open { active: Option<usize> },
}

impl ListPopup {
    pub fn is_open(self) -> bool {
        matches!(self, ListPopup::Open { .. })
    }

    pub fn active(self) -> Option<usize> {
        match self {
            ListPopup::Closed => None,
            ListPopup::Open { active } => active,
        }
    }
}

/// What a key, a pointer or the controlled root asks of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListInput {
    /// Open with the active option at the target.
    Open(Target),
    /// Move the active option while open (keys, code): the list scrolls it into view.
    Highlight(Target),
    /// The pointer is over this option: it becomes active, but the list does not scroll under a still pointer.
    Hover(usize),
    /// Choose the active option and close (Enter, Space, Alt+Up, Tab).
    Commit,
    /// Choose this option and close (a click or tap on it).
    Pick(usize),
    /// Close without choosing (Escape, a press outside).
    Cancel,
}

impl ListInput {
    /// Whether the new active option is scrolled into view: every move but a hover (React Aria scrolls only for
    /// keyboard and code moves).
    pub fn reveals(self) -> bool {
        !matches!(self, ListInput::Hover(_))
    }
}

/// The next popup state and the option to commit, if any. `enabled` has one flag per option shown; `loading` says
/// more are coming. An empty list does not open unless it is loading (React Aria). Inputs that do not apply to the
/// state are rejected: the state comes back unchanged and nothing is committed. Every pair is listed, so a new
/// input or state must say what it does here.
pub fn transition(
    popup: ListPopup,
    input: ListInput,
    selected: Option<usize>,
    enabled: &[bool],
    loading: bool,
) -> (ListPopup, Option<usize>) {
    use ListInput as In;
    use ListPopup::{Closed, Open};
    let is_enabled = |ix: usize| enabled.get(ix).copied().unwrap_or(false);
    let open = |active| Open { active };
    match (popup, input) {
        (Closed, In::Open(_)) if enabled.is_empty() && !loading => (popup, None),
        (Closed, In::Open(target)) => (open(resolve(target, None, selected, enabled)), None),
        (Closed, In::Highlight(_) | In::Hover(_) | In::Commit | In::Pick(_) | In::Cancel) => {
            (popup, None)
        }
        (Open { .. }, In::Open(_)) => (popup, None),
        (Open { active }, In::Highlight(target)) => {
            (open(resolve(target, active, selected, enabled)), None)
        }
        (Open { active }, In::Hover(ix)) => (
            open(resolve(Target::Index(ix), active, selected, enabled)),
            None,
        ),
        (Open { active }, In::Commit) => (Closed, active.filter(|&ix| is_enabled(ix))),
        (Open { .. }, In::Pick(ix)) if is_enabled(ix) => (Closed, Some(ix)),
        (Open { .. }, In::Pick(_)) => (popup, None),
        (Open { .. }, In::Cancel) => (Closed, None),
    }
}

/// Where `target` puts the active option, from `from`. Disabled options are skipped; a move past either end stays.
pub fn resolve(
    target: Target,
    from: Option<usize>,
    selected: Option<usize>,
    enabled: &[bool],
) -> Option<usize> {
    let first = enabled.iter().position(|&on| on);
    let last = enabled.iter().rposition(|&on| on);
    let next = |from: Option<usize>| match from {
        None => first,
        Some(ix) => (ix + 1..enabled.len())
            .find(|&next| enabled[next])
            .or(Some(ix)),
    };
    let previous = |from: Option<usize>| match from {
        None => last,
        Some(ix) => (0..ix).rev().find(|&prev| enabled[prev]).or(Some(ix)),
    };
    let page =
        |step: &dyn Fn(Option<usize>) -> Option<usize>| (0..PAGE_SIZE).fold(from, |at, _| step(at));
    match target {
        Target::Selected => selected
            .filter(|&ix| enabled.get(ix).copied().unwrap_or(false))
            .or(first),
        Target::First => first,
        Target::Last => last,
        Target::Next => next(from),
        Target::Previous => previous(from),
        Target::PageDown => page(&next),
        Target::PageUp => page(&previous),
        Target::Index(ix) if enabled.get(ix).copied().unwrap_or(false) => Some(ix),
        Target::Index(_) => from,
    }
}

/// The option a type-ahead `query` lands on, searching from `from`: a new letter starts after the active option
/// (so repeating it cycles), a longer query may stay on it. A query of one repeated letter cycles through the
/// options starting with that letter. Case-insensitive; disabled options are skipped.
pub fn type_ahead(labels: &[(&str, bool)], query: &str, from: Option<usize>) -> Option<usize> {
    let query = query.to_lowercase();
    let mut letters = query.chars();
    let first_letter = letters.next()?;
    let repeated = letters.all(|letter| letter == first_letter);
    let (needle, start) = match (query.chars().count(), repeated) {
        (1, _) | (_, true) => (first_letter.to_string(), from.map_or(0, |ix| ix + 1)),
        _ => (query, from.unwrap_or(0)),
    };
    let len = labels.len();
    (0..len)
        .map(|offset| (start + offset) % len)
        .find(|&ix| labels[ix].1 && labels[ix].0.to_lowercase().starts_with(&needle))
}

/// The type-ahead buffer: idle, or a query and when its last letter came.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypeAhead {
    Idle,
    Typing { query: String, last: Instant },
}

impl TypeAhead {
    /// Adds `text` typed at `now` and returns the query to search: the buffer starts over after
    /// [`TYPE_AHEAD_TIMEOUT`].
    pub fn push(&mut self, text: &str, now: Instant) -> &str {
        let query = match std::mem::replace(self, TypeAhead::Idle) {
            TypeAhead::Typing { mut query, last } if within(last, now) => {
                query.push_str(text);
                query
            }
            TypeAhead::Typing { .. } | TypeAhead::Idle => text.to_owned(),
        };
        *self = TypeAhead::Typing { query, last: now };
        match self {
            TypeAhead::Typing { query, .. } => query,
            TypeAhead::Idle => "",
        }
    }

    /// Whether a search is still running at `now`: a key typed now extends it.
    pub fn is_typing(&self, now: Instant) -> bool {
        match self {
            TypeAhead::Typing { last, .. } => within(*last, now),
            TypeAhead::Idle => false,
        }
    }
}

fn within(last: Instant, now: Instant) -> bool {
    now.duration_since(last) <= TYPE_AHEAD_TIMEOUT
}

/// One line of the drawn list. Every line is one row tall (the list is a `uniform_list`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// A group's title: not an option, not focusable, not counted in the set.
    Header { title: SharedString, divider: bool },
    /// The option at this row of the list as shown.
    Option { row: usize, divider: bool },
    /// More options are on their way (gpui-kit's loading rows).
    Loading { divider: bool },
}

/// The lines for options in these groups (one entry per option shown): a group starts where the title changes,
/// with a divider above it (but not above the first line) and a header row unless the title is empty or none.
/// `loading` adds a loading line at the end.
pub fn lines(groups: &[Option<&str>], loading: bool) -> Vec<Line> {
    let mut lines = Vec::with_capacity(groups.len() + 1);
    for (row, group) in groups.iter().enumerate() {
        let starts = row > 0 && groups[row - 1] != *group;
        match group {
            Some(title) if !title.is_empty() && (row == 0 || starts) => {
                lines.push(Line::Header {
                    title: SharedString::from(title.to_string()),
                    divider: starts,
                });
                lines.push(Line::Option {
                    row,
                    divider: false,
                });
            }
            _ => lines.push(Line::Option {
                row,
                divider: starts,
            }),
        }
    }
    if loading {
        lines.push(Line::Loading {
            divider: !groups.is_empty(),
        });
    }
    lines
}

/// The line that draws option `row`.
fn line_of(lines: &[Line], row: usize) -> Option<usize> {
    lines
        .iter()
        .position(|line| matches!(line, Line::Option { row: at, .. } if *at == row))
}

/// The popup as a widget holds it: its [`ListPopup`] plus what follows from it — the reveal motion (0 closed, 1
/// open, the theme's open and close transitions), the open-popup registration, the scroll position, which follows
/// the active option on keyboard moves, and whether more options are loading.
pub(crate) struct ListSurface {
    popup: ListPopup,
    reveal: Motion<f32>,
    /// The active option's highlight: 0 → 1 by `ListMotion::highlight` each time another option becomes active.
    highlight: Motion<f32>,
    /// The widget's motion override, from its last frame.
    pub motion: Option<MotionOverride>,
    /// Held while open, so a popover around the select knows a popup opened from inside it.
    deferred: Option<DeferredPopover>,
    pub scroll: UniformListScrollHandle,
    /// The option row to scroll into view when the list is next drawn.
    scroll_to: Option<usize>,
    /// More options are on their way: the list shows a loading row and opens even while empty.
    pub loading: bool,
    /// The trigger's width as last laid out: the list is as wide unless the widget sets a width.
    pub trigger_width: Rc<Cell<Pixels>>,
}

impl ListSurface {
    pub fn new(cx: &App) -> Self {
        Self {
            popup: ListPopup::Closed,
            reveal: Motion::new(0.).with_reduce_motion(cx.theme().motion.reduce_motion),
            highlight: Motion::new(1.).with_reduce_motion(cx.theme().motion.reduce_motion),
            motion: None,
            deferred: None,
            scroll: UniformListScrollHandle::new(),
            scroll_to: None,
            loading: false,
            trigger_width: Rc::default(),
        }
    }

    pub fn popup(&self) -> ListPopup {
        self.popup
    }

    /// Whether the list is drawn: while open, and while it fades out after closing.
    pub fn is_shown(&self) -> bool {
        self.popup.is_open() || self.reveal.value() > 0.
    }

    /// The list's opacity and the highlight's strength this frame.
    pub fn sample(&mut self, window: &mut gpui::Window, cx: &mut App) -> (f32, f32) {
        (
            self.reveal.sample(window, cx),
            self.highlight.sample(window, cx),
        )
    }

    /// The transitions in force: the theme's, with the widget's override.
    pub fn motion(&self, cx: &App) -> ListMotion {
        let theme = ListMotion::from_theme(cx);
        match &self.motion {
            Some(override_motion) => override_motion(theme),
            None => theme,
        }
    }

    /// Moves to `next`; a new active option is scrolled into view when `reveal` (see [`ListInput::reveals`]).
    pub fn set(&mut self, next: ListPopup, reveal: bool, cx: &mut App) {
        let motion = self.motion(cx);
        if next.is_open() && next.active().is_some() && next.active() != self.popup.active() {
            self.highlight.set(0.);
            self.highlight.to(1., motion.highlight.clone());
        }
        if next.is_open() != self.popup.is_open() {
            let (target, transition) = match next {
                ListPopup::Open { .. } => (1., motion.open.clone()),
                ListPopup::Closed => (0., motion.close.clone()),
            };
            self.reveal.to(target, transition);
            self.deferred = next
                .is_open()
                .then(|| GlobalState::register_deferred_popover(cx));
        }
        if reveal && next.active() != self.popup.active() {
            self.scroll_to = next.active();
        }
        self.popup = next;
    }
}

/// Text a key press types, if any: a printable character with no command modifier.
pub(crate) fn typed_text(keystroke: &gpui::Keystroke) -> Option<&str> {
    let modifiers = keystroke.modifiers;
    if modifiers.control || modifiers.platform || modifiers.function || modifiers.alt {
        return None;
    }
    keystroke
        .key_char
        .as_deref()
        .filter(|text| !text.is_empty() && text.chars().all(|ch| !ch.is_control()))
}

/// A widget state that owns a list: [`crate::SelectState`] and [`crate::ComboboxState`].
pub(crate) trait ListOwner: Sized + 'static {
    fn surface(&self) -> &ListSurface;
    fn surface_mut(&mut self) -> &mut ListSurface;
    /// The options shown, in order, with their index among all options.
    fn rows(&self) -> Vec<(usize, &SelectItem)>;
    /// The committed option's index among all options.
    fn selected(&self) -> Option<usize>;
    fn apply(&mut self, input: ListInput, window: &mut Window, cx: &mut Context<Self>);
}

/// How a select or combobox is drawn this frame.
pub(crate) struct ListLook {
    pub label: Option<SharedString>,
    /// The widget's accessibility id: the list is `<id>-listbox`, each option `<id>-option-<index>`.
    pub accessibility_id: Option<SharedString>,
    pub size: ControlSize,
    pub disabled: bool,
    /// Where a press on the closed trigger opens the list.
    pub opens_on: Target,
    /// The handle the open list takes focus with, if focus moves into it (a select's does, a combobox's stays in
    /// the field).
    pub list_focus: Option<FocusHandle>,
    /// While a type-ahead search runs, the open list takes [`TYPING_CONTEXT`].
    pub typing: bool,
    /// The list's width; the trigger's when unset (gpui-kit's `menu_width`).
    pub width: Option<Pixels>,
    /// The list's tallest; the theme's `size.list_max_height` when unset (gpui-kit's `menu_max_h`).
    pub max_height: Option<Pixels>,
    pub render_item: Option<RenderItem>,
    /// What the loading row says.
    pub loading_label: SharedString,
    /// The app's part styles.
    pub styles: Rc<ListStyles>,
    /// The app's motion override.
    pub motion: Option<MotionOverride>,
}

/// The trigger's visible box: input-like (gpui-kit's select look) — `colors.input` outline, `colors.ring` while
/// focused or open, `colors.danger` while invalid, muted when disabled; `radius.md`; the control size's height,
/// padding and font size. `text` is the value, or the muted placeholder when `placeholder` is set; `trailing` is
/// [`trailing`]'s caret or clear button. Mirrored in right-to-left layout.
pub(crate) fn trigger_box(
    look: &ListLook,
    outline: Outline,
    states: &[ListState],
    text: AnyElement,
    placeholder: bool,
    trailing: AnyElement,
    cx: &App,
) -> gpui::Div {
    let theme = cx.theme();
    let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
    let metrics = size.control(look.size);
    let rtl = LayoutDirection::global(cx).is_rtl();
    let (background, foreground) = match look.disabled {
        true => (colors.muted, colors.muted_foreground),
        false => (colors.background, colors.foreground),
    };
    div()
        .flex()
        .when(rtl, |this| this.flex_row_reverse())
        .flex_grow(1.)
        .items_center()
        .justify_between()
        .gap(metrics.gap)
        .h(metrics.height)
        .px(metrics.padding_x)
        .rounded(radius.md)
        .border(size.border_width)
        .border_color(outline.color(cx))
        .bg(background)
        .text_color(foreground)
        .text_size(metrics.font_size)
        .line_height(relative(1.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .when(rtl, |this| this.text_right())
                .when(placeholder, |this| this.text_color(colors.muted_foreground))
                .refine_style(&look.styles.resolve(ListPart::Value, states))
                .child(text),
        )
        .child(trailing)
        .refine_style(&look.styles.resolve(ListPart::Trigger, states))
}

/// The states a trigger is in (each flag names its state).
pub(crate) fn trigger_states(flags: [(bool, ListState); 4]) -> Vec<ListState> {
    flags
        .into_iter()
        .filter_map(|(on, state)| on.then_some(state))
        .collect()
}

/// A trigger's outline by state, strongest first: invalid, lit (focused or open), plain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outline {
    Invalid,
    Lit,
    Plain,
}

impl Outline {
    pub fn new(invalid: bool, lit: bool) -> Self {
        match (invalid, lit) {
            (true, _) => Outline::Invalid,
            (false, true) => Outline::Lit,
            (false, false) => Outline::Plain,
        }
    }

    pub fn color(self, cx: &App) -> gpui::Hsla {
        let colors = cx.theme().colors;
        match self {
            Outline::Invalid => colors.danger,
            Outline::Lit => colors.ring,
            Outline::Plain => colors.input,
        }
    }
}

/// What a clear button does.
pub(crate) type ClearAction = Rc<dyn Fn(&mut Window, &mut App)>;

/// The trigger's trailing control: a ✕ button that runs `clear` (gpui-kit's `cleanable`) when given, else the ▾.
/// Both are at least the touch-target minimum wide and tall (the extra is transparent and may overhang the visible
/// box), so a finger can hit them. A press on the ✕ does not reach the trigger. The ✕'s accessibility id is
/// `<id>-clear`.
pub(crate) fn trailing(
    clear: Option<(SharedString, ClearAction)>,
    look: &ListLook,
    cx: &App,
) -> AnyElement {
    let styles = &look.styles;
    let theme = cx.theme();
    let (touch, muted) = (theme.size.min_touch_target, theme.colors.muted_foreground);
    let slot = div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .min_w(touch)
        .h(touch)
        .text_color(muted);
    match clear {
        Some((label, clear)) => slot
            .id("clear")
            .role(Role::Button)
            .aria_label(label)
            .when_some(look.accessibility_id.as_ref(), |this, id| {
                this.accessibility_id(format!("{id}-clear"))
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                clear(window, cx);
            })
            .child(CLEAR)
            .refine_style(&styles.resolve(ListPart::Clear, &[]))
            .into_any_element(),
        None => slot
            .child(CARET)
            .refine_style(&styles.resolve(ListPart::Caret, &[]))
            .into_any_element(),
    }
}

/// The trigger's hit box around `visual` and the anchored list it opens: at least the touch-target minimum tall
/// (Button's rule); a press toggles the list and focuses `focus_handle`. While shown, the themed listbox: a
/// `ListBox` node with one `ListBoxOption` per option (position and set size, selected while active, the active
/// descendant of the focused listbox), group headers, a loading row, every row at least the touch-target minimum
/// tall; only the rows in view are built (`uniform_list`), and the list scrolls (by wheel or finger) past its max
/// height. Hover moves the active option without scrolling, a click or tap picks one, a press outside closes.
pub(crate) fn anchored_list<S: ListOwner>(
    state: &Entity<S>,
    visual: gpui::Div,
    look: ListLook,
    focus_handle: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
) -> Popup {
    let ((opacity, highlight), scroll_to) = state.update(cx, |state, cx| {
        let surface = state.surface_mut();
        surface.motion = look.motion.clone();
        (surface.sample(window, cx), surface.scroll_to.take())
    });
    let theme = cx.theme();
    let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
    let (surface_fill, shadow) = (theme.material.surface.fill(), theme.shadow.md.clone());
    let metrics = size.control(look.size);
    let rtl = LayoutDirection::global(cx).is_rtl();
    let read = state.read(cx);
    let open = read.surface().popup().is_open();
    let trigger_width = read.surface().trigger_width.clone();

    let trigger = div()
        .id("trigger")
        .relative()
        .flex()
        .items_center()
        .min_h(size.min_touch_target)
        .when(!look.disabled, |this| {
            let (state, focus_handle, opens_on) =
                (state.clone(), focus_handle.clone(), look.opens_on);
            this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                focus_handle.focus(window, cx);
                state.update(cx, |state, cx| {
                    // A press outside the open list has already closed it in this event.
                    if state.surface().popup().is_open() == open {
                        let input = match open {
                            true => ListInput::Cancel,
                            false => ListInput::Open(opens_on),
                        };
                        state.apply(input, window, cx);
                    }
                });
            })
        })
        .child(visual)
        // The trigger's width, each frame before the list is laid out: the list matches it from the first frame.
        .child({
            let trigger_width = trigger_width.clone();
            canvas(
                move |bounds, _, _| trigger_width.set(bounds.size.width),
                |_, _, _, _| {},
            )
            .absolute()
            .size_full()
            .top_0()
            .left_0()
        });
    let popup = Popup::new("popup", trigger)
        .anchor(Anchor::TopLeft)
        .offset(size.overlay_offset);
    if !read.surface().is_shown() {
        return popup;
    }

    let rows = read.rows();
    let (active, selected, count) = (read.surface().popup().active(), read.selected(), rows.len());
    let groups: Vec<Option<&str>> = rows.iter().map(|(_, item)| item.group.as_deref()).collect();
    let loading = read.surface().loading;
    let lines = Rc::new(lines(&groups, loading));
    if let Some(line) = scroll_to.and_then(|row| line_of(&lines, row)) {
        read.surface()
            .scroll
            .scroll_to_item(line, ScrollStrategy::Nearest);
    }
    // One row height for every line (a uniform list): two text lines when any option has a description.
    let described = rows.iter().any(|(_, item)| item.description.is_some());
    let small_font = size.control(ControlSize::Small).font_size;
    let row_height = size.min_touch_target.max(metrics.height)
        + if described { small_font } else { Pixels::ZERO };
    let width = look.width.unwrap_or(trigger_width.get());
    let max_height = look.max_height.unwrap_or(size.list_max_height);
    let scroll = read.surface().scroll.clone();

    let draw_lines = {
        let state = state.clone();
        // A select focuses its list; a combobox keeps focus in its field (`focus_handle`).
        let descendant_of = look.list_focus.is_none().then(|| focus_handle.clone());
        let (lines, accessibility_id, render_item, loading_label, styles) = (
            lines.clone(),
            look.accessibility_id.clone(),
            look.render_item.clone(),
            look.loading_label.clone(),
            look.styles.clone(),
        );
        move |range: Range<usize>, window: &mut Window, cx: &mut App| -> Vec<AnyElement> {
            // The options these lines draw, copied out so `render_item` can borrow the app.
            let read = state.read(cx);
            let rows = read.rows();
            // (line index, line, the option it draws: index and a copy)
            type Visible = (usize, Line, Option<(usize, SelectItem)>);
            let visible: Vec<Visible> = range
                .filter_map(|ix| lines.get(ix).map(|line| (ix, line)))
                .map(|(ix, line)| {
                    let option = match line {
                        Line::Option { row, .. } => rows
                            .get(*row)
                            .map(|(item_ix, item)| (*item_ix, (*item).clone())),
                        Line::Header { .. } | Line::Loading { .. } => None,
                    };
                    (ix, line.clone(), option)
                })
                .collect();
            let theme = cx.theme();
            let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
            let row = |divider: bool| {
                div()
                    .flex()
                    .when(rtl, |this| this.flex_row_reverse())
                    .items_center()
                    .flex_shrink_0()
                    .gap(metrics.gap)
                    .h(row_height)
                    .px(metrics.padding_x)
                    .text_size(metrics.font_size)
                    .line_height(relative(1.))
                    .when(divider, |this| {
                        this.border_t(size.border_width).border_color(colors.border)
                    })
            };
            let text = || {
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .when(rtl, |this| this.text_right())
            };
            let apply = |input: fn(usize) -> ListInput| {
                let state = state.clone();
                move |row: usize, window: &mut Window, cx: &mut App| {
                    state.update(cx, |state, cx| state.apply(input(row), window, cx))
                }
            };
            visible
                .into_iter()
                .map(|line| match line {
                    (ix, Line::Header { title, divider }, _) => row(divider)
                        .id(("line", ix))
                        .role(Role::Group)
                        .aria_label(title.clone())
                        .text_color(colors.muted_foreground)
                        .child(text().flex_1().child(title))
                        .refine_style(&styles.resolve(ListPart::GroupHeader, &[]))
                        .into_any_element(),
                    (ix, Line::Loading { divider }, _) => row(divider)
                        .id(("line", ix))
                        .role(Role::ProgressIndicator)
                        .aria_label(loading_label.clone())
                        .text_color(colors.muted_foreground)
                        .child(text().flex_1().child(loading_label.clone()))
                        .refine_style(&styles.resolve(ListPart::Loading, &[]))
                        .into_any_element(),
                    (_, Line::Option { row: at, divider }, Some((item_ix, item))) => {
                        let is_active = active == Some(at);
                        let chosen = selected == Some(item_ix);
                        let (hover, pick) = (apply(ListInput::Hover), apply(ListInput::Pick));
                        let states: Vec<ListState> = [
                            (is_active, ListState::Active),
                            (chosen, ListState::Selected),
                            (item.disabled, ListState::Disabled),
                        ]
                        .into_iter()
                        .filter_map(|(on, state)| on.then_some(state))
                        .collect();
                        let content = match &render_item {
                            Some(render) => render(&item, window, cx),
                            None => div()
                                .flex()
                                .flex_col()
                                .gap(size.border_width)
                                .child(text().child(item.label.clone()))
                                .when_some(item.description.clone(), |this, description| {
                                    this.child(
                                        text()
                                            .text_size(small_font)
                                            .text_color(colors.muted_foreground)
                                            .child(description)
                                            .refine_style(
                                                &styles
                                                    .resolve(ListPart::OptionDescription, &states),
                                            ),
                                    )
                                })
                                .into_any_element(),
                        };
                        row(divider)
                            .id(("option", item_ix))
                            .role(Role::ListBoxOption)
                            .when_some(accessibility_id.as_ref(), |this, id| {
                                this.accessibility_id(format!("{id}-option-{item_ix}"))
                            })
                            .aria_label(item.label.clone())
                            .when_some(item.description.clone(), |this, description| {
                                this.aria_description(description)
                            })
                            .aria_selected(is_active)
                            .aria_position_in_set(at + 1)
                            .aria_size_of_set(count)
                            // The active option is the focus screen readers report: of the focused listbox (a
                            // select), or of the field that keeps focus (a combobox, patch 0109's claim).
                            .when(is_active, |this| match &descendant_of {
                                None => this.aria_active_descendant(),
                                Some(field) => this.aria_active_descendant_for(field),
                            })
                            .rounded(radius.sm)
                            // Row look by state: disabled, active, chosen, plain.
                            .map(|this| match (item.disabled, is_active, chosen) {
                                (true, _, _) => this.text_color(colors.muted_foreground),
                                (false, true, _) => this
                                    .bg(colors.accent.opacity(highlight))
                                    .text_color(colors.accent_foreground),
                                (false, false, true) => this.bg(colors.muted),
                                (false, false, false) => this,
                            })
                            .when(!item.disabled, |this| {
                                this.on_hover(move |hovered, window, cx| {
                                    if *hovered {
                                        hover(at, window, cx);
                                    }
                                })
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    pick(at, window, cx);
                                })
                            })
                            .when_some(item.icon.clone(), |this, icon| {
                                this.child(
                                    div().flex_shrink_0().child(icon).refine_style(
                                        &styles.resolve(ListPart::OptionIcon, &states),
                                    ),
                                )
                            })
                            .child(div().flex_1().min_w_0().child(content))
                            .when(chosen, |this| {
                                this.child(
                                    div()
                                        .flex_shrink_0()
                                        .child(CHECK)
                                        .refine_style(&styles.resolve(ListPart::Check, &states)),
                                )
                            })
                            .refine_style(&styles.resolve(ListPart::Option, &states))
                            .a11y_disabled(item.disabled)
                            .into_any_element()
                    }
                    (_, Line::Option { .. }, None) => div().into_any_element(),
                })
                .collect()
        }
    };

    let list = div()
        .id("listbox")
        .role(Role::ListBox)
        // More options on their way (patch 0110): screen readers say the list is busy.
        .aria_busy(loading)
        .when_some(look.list_focus, |this, focus| this.track_focus(&focus))
        .when(look.typing, |this| this.key_context(TYPING_CONTEXT))
        .when_some(look.label, |this, label| this.aria_label(label))
        .when_some(look.accessibility_id, |this, id| {
            this.accessibility_id(format!("{id}-listbox"))
        })
        .opacity(opacity)
        .when(width > Pixels::ZERO, |this| this.w(width))
        // The popup caps its content at the room beside the trigger: the list shrinks to it and scrolls.
        .flex()
        .flex_col()
        .min_h_0()
        .max_h(max_height)
        .overflow_hidden()
        .bg(surface_fill)
        .text_color(colors.surface_foreground)
        .border(size.border_width)
        .border_color(colors.border)
        .rounded(radius.lg)
        .shadow(shadow)
        .p(size.border_width)
        .refine_style(&look.styles.resolve(ListPart::Surface, &[]))
        .occlude()
        .on_mouse_down_out({
            let state = state.clone();
            move |_, window, cx| {
                state.update(cx, |state, cx| state.apply(ListInput::Cancel, window, cx))
            }
        })
        .child(
            uniform_list("options", lines.len(), draw_lines)
                .track_scroll(&scroll)
                .with_sizing_behavior(ListSizingBehavior::Infer)
                .w_full()
                .min_h_0()
                .max_h(max_height),
        );
    popup.content(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ListInput::{Cancel, Commit, Highlight, Hover, Pick};
    use ListPopup::{Closed, Open};

    /// `ListInput::Open`, named apart from `ListPopup::Open`.
    const fn show(target: Target) -> ListInput {
        ListInput::Open(target)
    }

    /// Five options; the third is disabled.
    const ENABLED: [bool; 5] = [true, true, false, true, true];

    /// One row per (state, input) → (next state, commit), rejected inputs included.
    #[test]
    fn transitions() {
        let open = |active| Open {
            active: Some(active),
        };
        #[rustfmt::skip]
        type Row = (&'static str, ListPopup, ListInput, Option<usize>, ListPopup, Option<usize>);
        let rows: &[Row] = &[
            // name, state, input, selected, next, commit
            (
                "closed open selected",
                Closed,
                show(Target::Selected),
                Some(3),
                open(3),
                None,
            ),
            (
                "closed open selected, none chosen: first",
                Closed,
                show(Target::Selected),
                None,
                open(0),
                None,
            ),
            (
                "closed open selected, disabled chosen: first",
                Closed,
                show(Target::Selected),
                Some(2),
                open(0),
                None,
            ),
            (
                "closed open first (Home, Up)",
                Closed,
                show(Target::First),
                Some(3),
                open(0),
                None,
            ),
            (
                "closed open last (End)",
                Closed,
                show(Target::Last),
                None,
                open(4),
                None,
            ),
            (
                "closed open at a type-ahead match",
                Closed,
                show(Target::Index(3)),
                None,
                open(3),
                None,
            ),
            (
                "closed rejects highlight",
                Closed,
                Highlight(Target::Next),
                None,
                Closed,
                None,
            ),
            (
                "closed rejects commit",
                Closed,
                Commit,
                Some(1),
                Closed,
                None,
            ),
            ("closed rejects pick", Closed, Pick(1), None, Closed, None),
            ("closed rejects cancel", Closed, Cancel, None, Closed, None),
            (
                "open rejects open",
                open(1),
                show(Target::First),
                None,
                open(1),
                None,
            ),
            (
                "open next skips disabled",
                open(1),
                Highlight(Target::Next),
                None,
                open(3),
                None,
            ),
            (
                "open previous skips disabled",
                open(3),
                Highlight(Target::Previous),
                None,
                open(1),
                None,
            ),
            (
                "open next stops at the end",
                open(4),
                Highlight(Target::Next),
                None,
                open(4),
                None,
            ),
            (
                "open previous stops at the start",
                open(0),
                Highlight(Target::Previous),
                None,
                open(0),
                None,
            ),
            (
                "open home",
                open(3),
                Highlight(Target::First),
                None,
                open(0),
                None,
            ),
            (
                "open end",
                open(0),
                Highlight(Target::Last),
                None,
                open(4),
                None,
            ),
            (
                "open page down: to the last",
                open(0),
                Highlight(Target::PageDown),
                None,
                open(4),
                None,
            ),
            (
                "open page up: to the first",
                open(4),
                Highlight(Target::PageUp),
                None,
                open(0),
                None,
            ),
            (
                "open hover a disabled option: rejected",
                open(1),
                Highlight(Target::Index(2)),
                None,
                open(1),
                None,
            ),
            (
                "open hover an option",
                open(1),
                Highlight(Target::Index(4)),
                None,
                open(4),
                None,
            ),
            ("open commit", open(3), Commit, Some(0), Closed, Some(3)),
            (
                "open commit, nothing active",
                Open { active: None },
                Commit,
                Some(0),
                Closed,
                None,
            ),
            ("open pick", open(0), Pick(4), None, Closed, Some(4)),
            (
                "open pick a disabled option: rejected",
                open(0),
                Pick(2),
                None,
                open(0),
                None,
            ),
            ("open cancel", open(3), Cancel, Some(0), Closed, None),
            ("closed rejects hover", Closed, Hover(1), None, Closed, None),
            (
                "open hover an option",
                open(1),
                Hover(4),
                None,
                open(4),
                None,
            ),
            (
                "open hover a disabled option: rejected",
                open(1),
                Hover(2),
                None,
                open(1),
                None,
            ),
        ];
        for (name, state, input, selected, next, commit) in rows {
            assert_eq!(
                transition(*state, *input, *selected, &ENABLED, false),
                (*next, *commit),
                "{name}"
            );
        }
    }

    /// An empty list does not open (React Aria's `allowsEmptyCollection` false) unless more options are loading;
    /// open and loading, keys and Enter do nothing but close.
    #[test]
    fn an_empty_list() {
        let open = Open { active: None };
        #[rustfmt::skip]
        type Row = (&'static str, bool, ListPopup, ListInput, ListPopup, Option<usize>);
        let rows: &[Row] = &[
            // name, loading, state, input, next, commit
            (
                "does not open",
                false,
                Closed,
                show(Target::Selected),
                Closed,
                None,
            ),
            (
                "opens with nothing active while loading",
                true,
                Closed,
                show(Target::Selected),
                open,
                None,
            ),
            (
                "next stays",
                true,
                open,
                Highlight(Target::Next),
                open,
                None,
            ),
            ("end stays", true, open, Highlight(Target::Last), open, None),
            ("enter closes", true, open, Commit, Closed, None),
            ("pick is rejected", true, open, Pick(0), open, None),
        ];
        for (name, loading, state, input, next, commit) in rows {
            assert_eq!(
                transition(*state, *input, Some(0), &[], *loading),
                (*next, *commit),
                "{name}"
            );
        }
    }

    /// Part styles layer in one order whatever order states are listed in: part, then each active state in
    /// `STATE_ORDER`, disabled last; other parts are untouched.
    #[test]
    fn part_styles_layer_in_order() {
        use gpui::Styled as _;
        let styles = ListStyles::default()
            .part(ListPart::Option, |style| style.opacity(0.9))
            .part_state(ListPart::Option, ListState::Disabled, |style| {
                style.opacity(0.5)
            })
            .part_state(ListPart::Option, ListState::Active, |style| {
                style.opacity(0.8)
            });
        #[rustfmt::skip]
        let rows: [(&str, ListPart, &[ListState], Option<f32>); 4] = [
            ("the part alone", ListPart::Option, &[], Some(0.9)),
            ("a state over the part", ListPart::Option, &[ListState::Active], Some(0.8)),
            ("disabled last", ListPart::Option, &[ListState::Disabled, ListState::Active], Some(0.5)),
            ("another part", ListPart::Check, &[ListState::Active], None),
        ];
        for (name, part, states, opacity) in rows {
            assert_eq!(styles.resolve(part, states).opacity, opacity, "{name}");
        }
    }

    /// Hover moves the active option without scrolling; every other input scrolls it into view.
    #[test]
    fn only_hover_keeps_the_scroll() {
        let rows = [
            ("hover", ListInput::Hover(1), false),
            ("highlight", Highlight(Target::Next), true),
            ("open", show(Target::Selected), true),
            ("commit", Commit, true),
        ];
        for (name, input, reveals) in rows {
            assert_eq!(input.reveals(), reveals, "{name}");
        }
    }

    /// Groups (gpui-kit's `SelectGroup`): a header where a titled group starts, a divider above every group but the
    /// first, none for options without a group; the loading row last.
    #[test]
    fn lines_rows() {
        let header = |title: &str, divider| Line::Header {
            title: SharedString::from(title.to_string()),
            divider,
        };
        let option = |row, divider| Line::Option { row, divider };
        #[rustfmt::skip]
        type Row = (&'static str, Vec<Option<&'static str>>, bool, Vec<Line>);
        let rows: Vec<Row> = vec![
            (
                "no groups",
                vec![None, None],
                false,
                vec![option(0, false), option(1, false)],
            ),
            (
                "one group",
                vec![Some("Fruit"), Some("Fruit")],
                false,
                vec![header("Fruit", false), option(0, false), option(1, false)],
            ),
            (
                "two groups",
                vec![Some("Fruit"), Some("Veg")],
                false,
                vec![
                    header("Fruit", false),
                    option(0, false),
                    header("Veg", true),
                    option(1, false),
                ],
            ),
            (
                "an untitled group: a divider only",
                vec![Some("Fruit"), Some("")],
                false,
                vec![header("Fruit", false), option(0, false), option(1, true)],
            ),
            (
                "ungrouped after a group",
                vec![Some("Fruit"), None],
                false,
                vec![header("Fruit", false), option(0, false), option(1, true)],
            ),
            (
                "loading",
                vec![None],
                true,
                vec![option(0, false), Line::Loading { divider: true }],
            ),
            (
                "loading, nothing yet",
                vec![],
                true,
                vec![Line::Loading { divider: false }],
            ),
        ];
        for (name, groups, loading, expected) in rows {
            assert_eq!(lines(&groups, loading), expected, "{name}");
        }
        let two = lines(&[Some("Fruit"), Some("Veg")], false);
        assert_eq!(line_of(&two, 1), Some(3), "option 1 is the fourth line");
    }

    /// Page Down and Page Up move ten enabled options, or to the end.
    #[test]
    fn pages_move_ten_options() {
        let enabled = [true; 25];
        let rows = [
            ("down from 0", Target::PageDown, 0, 10),
            ("down from 20", Target::PageDown, 20, 24),
            ("up from 24", Target::PageUp, 24, 14),
            ("up from 5", Target::PageUp, 5, 0),
        ];
        for (name, target, from, to) in rows {
            assert_eq!(
                resolve(target, Some(from), None, &enabled),
                Some(to),
                "{name}"
            );
        }
    }

    #[test]
    fn type_ahead_rows() {
        let labels = [
            ("Apple", true),
            ("Apricot", true),
            ("Banana", true),
            ("Blueberry", false),
            ("Cherry", true),
            ("avocado", true),
        ];
        #[rustfmt::skip]
        let rows: &[(&str, &str, Option<usize>, Option<usize>)] = &[
            ("a letter finds the first match", "b", None, Some(2)),
            ("matching ignores case", "C", None, Some(4)),
            ("a letter starts after the active option", "a", Some(0), Some(1)),
            ("repeating a letter cycles and wraps", "aaa", Some(5), Some(0)),
            ("a longer query may stay on the active option", "apr", Some(1), Some(1)),
            ("a longer query", "av", Some(0), Some(5)),
            ("disabled options are skipped", "bl", None, None),
            ("no match", "z", Some(0), None),
            ("an empty query", "", Some(0), None),
        ];
        for (name, query, from, found) in rows {
            assert_eq!(type_ahead(&labels, query, *from), *found, "{name}");
        }
        assert_eq!(type_ahead(&[], "a", None), None, "an empty list");
    }

    #[test]
    fn type_ahead_buffer_starts_over_after_a_pause() {
        let start = Instant::now();
        let mut buffer = TypeAhead::Idle;
        let rows = [
            ("first letter", "a", 0, "a"),
            ("within the window", "p", 300, "ap"),
            ("at the window's edge", "r", 800, "apr"),
            ("after a pause", "b", 1400, "b"),
        ];
        for (name, text, at_ms, query) in rows {
            let now = start + Duration::from_millis(at_ms);
            assert_eq!(buffer.push(text, now), query, "{name}");
        }
        let after = |ms: u64| start + Duration::from_millis(1400 + ms);
        assert!(
            buffer.is_typing(after(500)),
            "still typing at the window's edge"
        );
        assert!(!buffer.is_typing(after(501)), "the search ended");
        assert!(!TypeAhead::Idle.is_typing(start), "idle");
    }

    /// The combobox filters: `contains` (the default, gpui-kit's) and `starts_with` (APG's example).
    #[test]
    fn autocomplete_filters() {
        let items = ["Rust", "Ruby", "Python", "rust-analyzer", "Crystal"].map(SelectItem::new);
        type Filter = fn(&SelectItem, &str) -> bool;
        #[rustfmt::skip]
        let rows: [(&str, Filter, &str, &[usize]); 7] = [
            ("contains: empty query, everything", contains, "", &[0, 1, 2, 3, 4]),
            ("contains: any case, anywhere", contains, "RU", &[0, 1, 3]),
            ("contains: inside a word", contains, "yst", &[4]),
            ("contains: no match", contains, "go", &[]),
            ("starts with: prefix, any case", starts_with, "ru", &[0, 1, 3]),
            ("starts with: not inside a word", starts_with, "yst", &[]),
            ("starts with: longer prefix", starts_with, "rust", &[0, 3]),
        ];
        for (name, filter, query, found) in rows {
            assert_eq!(matches(&items, query, &filter), found, "{name}");
        }
    }
}
