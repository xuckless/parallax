// Ported from longbridge/gpui-kit crates/component/src/menu/popup_menu.rs, dropdown_menu.rs, context_menu.rs and
// menu_item.rs @ 57db94a (gpui-base has no menu). Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE.
//
// Kept: items as data (command, check, separator, label, submenu), Up and Down skipping what cannot be chosen and
// wrapping, Right and Left opening and closing submenus by the side they open on, activation closing the whole menu
// and running the command, focus going back where it was, a press outside closing it, a context menu at the pointer
// (right click, long press, Shift+F10).
// Changed: one `MenuState` holds the open path as a list of levels (component: a `PopupMenu` entity per submenu with
// parent links); Escape closes one level (WAI-ARIA menu pattern; component closes the chain, as macOS); every look
// value is the theme's (component: its own theme, icons, `Kbd`); the menu fades with `motion.open`/`close`.
// Added: Home and End, type-ahead, radio items, the trigger's Up and Down open it on the last or first item,
// Right and Left mirrored in right-to-left layout, menu and item roles with checked and expanded state.
// Dropped: actions as items (`Box<dyn Action>`, dispatched to an action context), links, icons, custom element
// items, scrolling long menus, the app menu bar and native menus.

//! Menus: a dropdown menu on a button and a context menu on any element, with submenus, check and radio items,
//! separators, labels and shortcut hints. Keyboard follows the WAI-ARIA menu pattern. See docs/widgets-menu.md.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use web_time::Instant;

use gpui::{
    Anchor, AnyElement, App, Bounds, ClickEvent, Context, ElementId, Entity, FocusHandle,
    InteractiveElement as _, IntoElement, KeyBinding, KeyDownEvent, LongPressEvent, MouseButton,
    ParentElement as _, Pixels, Point, Render, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TouchPhase, Window, accesskit::Toggled, actions,
    canvas, deferred, div, prelude::FluentBuilder as _,
};
use parallax_motion::Motion;

use crate::{
    A11yDisabledExt as _, ActiveTheme as _, Align, Button, ControlSize, DeferredPopover,
    GlobalState, LayoutDirection, POPUP_PRIORITY, Placement, Popup, Positioner, Selectable as _,
    actions::{
        Cancel, Confirm, SelectDown, SelectFirst, SelectLast, SelectLeft, SelectRight, SelectUp,
    },
    logical_anchor,
};

actions!(
    menu,
    [
        /// Opens the context menu of the focused element, as a right click on it would: Shift+F10, the keyboard's
        /// way to a context menu on Windows and Linux (component's `ShowContextMenu`).
        ShowContextMenu
    ]
);

const CONTEXT: &str = "Menu";
const BUTTON_CONTEXT: &str = "MenuButton";
const CONTEXT_MENU_CONTEXT: &str = "ContextMenu";

/// How long typed characters keep adding to one type-ahead search (the WAI-ARIA menu example's 500 ms).
const TYPE_AHEAD_RESET: Duration = Duration::from_millis(500);

pub(crate) fn init(cx: &mut App) {
    // Key → action in an open menu, on its trigger and on a context menu's region. Extend with a row per key.
    cx.bind_keys([
        KeyBinding::new("up", SelectUp, Some(CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(CONTEXT)),
        KeyBinding::new("left", SelectLeft, Some(CONTEXT)),
        KeyBinding::new("right", SelectRight, Some(CONTEXT)),
        KeyBinding::new("enter", Confirm { secondary: false }, Some(CONTEXT)),
        KeyBinding::new("space", Confirm { secondary: false }, Some(CONTEXT)),
        KeyBinding::new("escape", Cancel, Some(CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(BUTTON_CONTEXT)),
        KeyBinding::new("up", SelectUp, Some(BUTTON_CONTEXT)),
        KeyBinding::new("shift-f10", ShowContextMenu, Some(CONTEXT_MENU_CONTEXT)),
    ]);
}

type OnSelect = Rc<dyn Fn(&mut Window, &mut App)>;

/// What a menu row is.
#[derive(Clone)]
enum ItemKind {
    Command,
    Checkbox(bool),
    Radio(bool),
    Submenu(Rc<[MenuItem]>),
    Label,
    Separator,
}

impl ItemKind {
    /// Kind → (accessibility role, can be highlighted and chosen). Extend with a row per kind.
    fn row(&self) -> (Option<Role>, bool) {
        match self {
            ItemKind::Command | ItemKind::Submenu(_) => (Some(Role::MenuItem), true),
            ItemKind::Checkbox(_) => (Some(Role::MenuItemCheckBox), true),
            ItemKind::Radio(_) => (Some(Role::MenuItemRadio), true),
            ItemKind::Label => (Some(Role::Label), false),
            ItemKind::Separator => (None, false),
        }
    }

    fn checked(&self) -> Option<bool> {
        match self {
            ItemKind::Checkbox(checked) | ItemKind::Radio(checked) => Some(*checked),
            ItemKind::Command | ItemKind::Submenu(_) | ItemKind::Label | ItemKind::Separator => {
                None
            }
        }
    }
}

/// One row of a menu.
#[derive(Clone)]
pub struct MenuItem {
    kind: ItemKind,
    label: SharedString,
    shortcut: Option<SharedString>,
    disabled: bool,
    accessibility_id: Option<SharedString>,
    on_select: Option<OnSelect>,
}

impl MenuItem {
    fn with_kind(kind: ItemKind, label: impl Into<SharedString>) -> Self {
        Self {
            kind,
            label: label.into(),
            shortcut: None,
            disabled: false,
            accessibility_id: None,
            on_select: None,
        }
    }

    /// A command.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self::with_kind(ItemKind::Command, label)
    }

    /// An option that is on or off (`Role::MenuItemCheckBox`).
    pub fn checkbox(label: impl Into<SharedString>, checked: bool) -> Self {
        Self::with_kind(ItemKind::Checkbox(checked), label)
    }

    /// One of a group of exclusive options (`Role::MenuItemRadio`); the app keeps one checked.
    pub fn radio(label: impl Into<SharedString>, checked: bool) -> Self {
        Self::with_kind(ItemKind::Radio(checked), label)
    }

    /// A row that opens `items` beside it.
    pub fn submenu(
        label: impl Into<SharedString>,
        items: impl IntoIterator<Item = MenuItem>,
    ) -> Self {
        Self::with_kind(ItemKind::Submenu(items.into_iter().collect()), label)
    }

    /// A line between groups.
    pub fn separator() -> Self {
        Self::with_kind(ItemKind::Separator, "")
    }

    /// A group heading: shown, read, never chosen.
    pub fn label(text: impl Into<SharedString>) -> Self {
        Self::with_kind(ItemKind::Label, text)
    }

    /// The shortcut hint shown at the row's end and announced by screen readers ("Ctrl+C"). It binds nothing.
    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// A disabled row is shown but skipped by the keyboard and never chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The identifier accessibility clients and UI tests see for the row's node.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    /// Runs when the row is chosen, after the menu closed.
    pub fn on_select(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    fn choosable(&self) -> bool {
        self.kind.row().1 && !self.disabled
    }

    fn submenu_items(&self) -> Option<&Rc<[MenuItem]>> {
        match &self.kind {
            ItemKind::Submenu(items) if !self.disabled => Some(items),
            _ => None,
        }
    }
}

/// A move of the highlight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Nav {
    Next,
    Prev,
    First,
    Last,
}

/// The row `nav` moves the highlight to, skipping rows that cannot be chosen, wrapping at the ends (component's
/// `select_down`/`select_up`: Down from nothing is the first row, Up from nothing the last).
pub(crate) fn navigate(items: &[MenuItem], from: Option<usize>, nav: Nav) -> Option<usize> {
    let mut choosable = items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.choosable())
        .map(|(index, _)| index);
    let first = choosable.clone().next();
    let last = choosable.clone().next_back();
    match (nav, from) {
        (Nav::First, _) | (Nav::Next, None) => first,
        (Nav::Last, _) | (Nav::Prev, None) => last,
        (Nav::Next, Some(from)) => choosable.find(|index| *index > from).or(first),
        (Nav::Prev, Some(from)) => choosable.rfind(|index| *index < from).or(last),
    }
}

/// What Right or Left does in a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Horizontal {
    /// Opens the highlighted submenu.
    Open,
    /// Closes this submenu, back to its parent.
    Close,
}

/// (Right pressed, right-to-left layout) → what it does: submenus open toward the end edge. Extend never: four rows.
pub(crate) fn horizontal(right: bool, rtl: bool) -> Horizontal {
    match (right, rtl) {
        (true, false) | (false, true) => Horizontal::Open,
        (false, false) | (true, true) => Horizontal::Close,
    }
}

/// Characters typed in a menu, matched against labels (WAI-ARIA menu: type-ahead).
#[derive(Default)]
pub(crate) struct TypeAhead {
    query: String,
    last: Option<Instant>,
}

impl TypeAhead {
    /// Adds `text` typed at `now`, starting over after [`TYPE_AHEAD_RESET`]; the query so far.
    pub(crate) fn push(&mut self, text: &str, now: Instant) -> &str {
        if self
            .last
            .is_none_or(|last| now.saturating_duration_since(last) > TYPE_AHEAD_RESET)
        {
            self.query.clear();
        }
        self.last = Some(now);
        self.query.push_str(&text.to_lowercase());
        &self.query
    }
}

/// The row a type-ahead `query` moves to: the next choosable row whose label starts with it. One character searches
/// after the highlight (repeating it cycles through rows with that letter); more keep the highlight if it still
/// matches. Wraps; `None` when nothing matches.
pub(crate) fn type_ahead(items: &[MenuItem], from: Option<usize>, query: &str) -> Option<usize> {
    let count = items.len();
    let start = match from {
        Some(from) if query.chars().count() > 1 => from,
        Some(from) => from + 1,
        None => 0,
    };
    (0..count)
        .map(|offset| (start + offset) % count.max(1))
        .find(|index| {
            let item = &items[*index];
            item.choosable() && item.label.to_lowercase().starts_with(query)
        })
}

/// One open level: the root menu, or a submenu opened from the row highlighted one level up.
struct Level {
    focus: FocusHandle,
    highlighted: Option<usize>,
    /// The level's surface as last painted: a press inside any level is not a press outside the menu.
    bounds: Rc<Cell<Bounds<Pixels>>>,
    /// Each row's bounds as last painted: a submenu opens beside its row.
    rows: Rc<RefCell<Vec<Bounds<Pixels>>>>,
}

impl Level {
    fn new(cx: &mut App, highlighted: Option<usize>) -> Self {
        Self {
            focus: cx.focus_handle(),
            highlighted,
            bounds: Rc::default(),
            rows: Rc::default(),
        }
    }
}

/// Where the root menu shows.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Placing {
    /// Below its trigger (a dropdown menu).
    Trigger,
    /// At a point (a context menu: the pointer, or a corner of the focused element).
    At(Point<Pixels>),
}

/// The menu's lifecycle.
enum Stage {
    Closed,
    Open {
        placing: Placing,
        levels: Vec<Level>,
        previous_focus: Option<FocusHandle>,
        /// Held while open: popups opened from inside know they are nested.
        _registration: DeferredPopover,
    },
    /// Fading out: drawn, no longer answering input.
    Closing {
        placing: Placing,
    },
}

/// A menu's state across frames, kept for its element id.
pub struct MenuState {
    items: Rc<[MenuItem]>,
    /// A dropdown's trigger as last painted: a press on it belongs to its own toggle, not to "outside".
    trigger: Rc<Cell<Bounds<Pixels>>>,
    stage: Stage,
    type_ahead: TypeAhead,
    /// How far the menu shows, 0 to 1: `motion.open` and `motion.close`.
    reveal: Motion<f32>,
}

impl MenuState {
    fn new(cx: &mut App) -> Self {
        Self {
            items: Rc::from([]),
            trigger: Rc::default(),
            stage: Stage::Closed,
            type_ahead: TypeAhead::default(),
            reveal: Motion::new(0.).with_reduce_motion(cx.theme().motion.reduce_motion),
        }
    }

    pub fn is_open(&self) -> bool {
        matches!(self.stage, Stage::Open { .. })
    }

    /// Each open level's highlighted row, root first.
    pub fn highlighted_path(&self) -> Vec<Option<usize>> {
        match &self.stage {
            Stage::Open { levels, .. } => levels.iter().map(|level| level.highlighted).collect(),
            Stage::Closed | Stage::Closing { .. } => Vec::new(),
        }
    }

    fn levels_mut(&mut self) -> Option<&mut Vec<Level>> {
        match &mut self.stage {
            Stage::Open { levels, .. } => Some(levels),
            Stage::Closed | Stage::Closing { .. } => None,
        }
    }

    /// The items of open level `depth` (0 is the root menu).
    fn items_at(&self, depth: usize) -> Option<Rc<[MenuItem]>> {
        let Stage::Open { levels, .. } = &self.stage else {
            return None;
        };
        let mut items = self.items.clone();
        for level in &levels[..depth] {
            let next = items.get(level.highlighted?)?.submenu_items()?.clone();
            items = next;
        }
        Some(items)
    }

    /// Opens at `placing` with the highlight `nav` gives (`None`: nothing highlighted, a pointer opened it), and
    /// focuses the menu.
    fn open(
        &mut self,
        placing: Placing,
        nav: Option<Nav>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let previous_focus = window.focused(cx);
        let highlighted = nav.and_then(|nav| navigate(&self.items, None, nav));
        let level = Level::new(cx, highlighted);
        level.focus.focus(window, cx);
        self.stage = Stage::Open {
            placing,
            levels: vec![level],
            previous_focus,
            _registration: GlobalState::register_deferred_popover(cx),
        };
        self.reveal.to(1., cx.theme().motion.open.clone());
        cx.notify();
    }

    /// Closes every level and gives focus back where it was, if focus was in the menu.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Stage::Open {
            placing,
            levels,
            previous_focus,
            ..
        } = std::mem::replace(&mut self.stage, Stage::Closed)
        else {
            return;
        };
        let had_focus = window.focused(cx).is_none()
            || levels
                .iter()
                .any(|level| level.focus.contains_focused(window, cx));
        if had_focus {
            match previous_focus {
                Some(previous) => previous.focus(window, cx),
                None => window.blur(cx),
            }
        }
        self.stage = Stage::Closing { placing };
        self.reveal.to(0., cx.theme().motion.close.clone());
        cx.notify();
    }

    fn highlight(&mut self, depth: usize, index: Option<usize>, cx: &mut Context<Self>) {
        if let Some(levels) = self.levels_mut() {
            levels.truncate(depth + 1);
            if let Some(level) = levels.get_mut(depth) {
                level.highlighted = index;
            }
            cx.notify();
        }
    }

    fn navigate(&mut self, depth: usize, nav: Nav, cx: &mut Context<Self>) {
        let (Some(items), Some(levels)) = (self.items_at(depth), self.levels_mut()) else {
            return;
        };
        let from = levels.get(depth).and_then(|level| level.highlighted);
        let to = navigate(&items, from, nav);
        self.highlight(depth, to, cx);
    }

    /// Opens the submenu of the row highlighted at `depth`, if it is one; `focus`: move focus and the highlight
    /// into it (keyboard), else leave both (pointer hover). Whether a submenu opened.
    fn open_submenu(
        &mut self,
        depth: usize,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(items) = self.items_at(depth) else {
            return false;
        };
        let Some(levels) = self.levels_mut() else {
            return false;
        };
        let Some(submenu) = levels
            .get(depth)
            .and_then(|level| level.highlighted)
            .and_then(|index| items.get(index))
            .and_then(MenuItem::submenu_items)
        else {
            return false;
        };
        let highlighted = focus.then(|| navigate(submenu, None, Nav::First)).flatten();
        levels.truncate(depth + 1);
        let level = Level::new(cx, highlighted);
        if focus {
            level.focus.focus(window, cx);
        }
        levels.push(level);
        cx.notify();
        true
    }

    /// Closes the submenu at `depth` (and deeper) and focuses its parent, keeping the parent's highlight on the row
    /// that opened it.
    fn close_submenu(&mut self, depth: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(levels) = self.levels_mut() else {
            return;
        };
        if depth == 0 || depth >= levels.len() {
            return;
        }
        levels.truncate(depth);
        if let Some(parent) = levels.last() {
            parent.focus.focus(window, cx);
        }
        cx.notify();
    }

    fn on_horizontal(
        &mut self,
        depth: usize,
        right: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rtl = LayoutDirection::global(cx).is_rtl();
        match horizontal(right, rtl) {
            Horizontal::Open => {
                self.open_submenu(depth, true, window, cx);
            }
            Horizontal::Close => self.close_submenu(depth, window, cx),
        }
    }

    /// Escape: a submenu closes back to its parent; the root menu closes.
    fn on_escape(&mut self, depth: usize, window: &mut Window, cx: &mut Context<Self>) {
        if depth == 0 {
            self.close(window, cx);
        } else {
            self.close_submenu(depth, window, cx);
        }
    }

    /// Chooses row `index` at `depth`: a submenu opens; a command closes the menu and returns its handler, for the
    /// caller to run once this state is no longer borrowed.
    fn choose(
        &mut self,
        depth: usize,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<OnSelect> {
        let item = self.items_at(depth)?.get(index)?.clone();
        if !item.choosable() {
            return None;
        }
        self.highlight(depth, Some(index), cx);
        if self.open_submenu(depth, true, window, cx) {
            return None;
        }
        self.close(window, cx);
        item.on_select
    }

    fn on_type(&mut self, depth: usize, text: &str, now: Instant, cx: &mut Context<Self>) {
        let Some(items) = self.items_at(depth) else {
            return;
        };
        let from = self
            .levels_mut()
            .and_then(|levels| levels.get(depth))
            .and_then(|level| level.highlighted);
        let query = self.type_ahead.push(text, now).to_owned();
        if let Some(index) = type_ahead(&items, from, &query) {
            self.highlight(depth, Some(index), cx);
        }
    }

    /// A press at `position` outside the deepest level: outside every level and the trigger, it closes the menu.
    fn on_press_outside(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let on_trigger = self.trigger.get().contains(&position);
        let inside = on_trigger
            || self.levels_mut().is_some_and(|levels| {
                levels
                    .iter()
                    .any(|level| level.bounds.get().contains(&position))
            });
        if !inside {
            self.close(window, cx);
        }
    }
}

impl Render for MenuState {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Runs `choose` and then the chosen command's handler, outside the state's borrow.
fn choose(
    state: &Entity<MenuState>,
    depth: usize,
    index: usize,
    window: &mut Window,
    cx: &mut App,
) {
    let handler = state.update(cx, |state, cx| state.choose(depth, index, window, cx));
    if let Some(handler) = handler {
        handler(window, cx);
    }
}

/// Samples the reveal, ends a finished close, and refreshes the items: the start of every menu render.
fn prepare(
    state: &Entity<MenuState>,
    items: Rc<[MenuItem]>,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    state.update(cx, |state, cx| {
        state.items = items;
        let reveal = state.reveal.sample(window, cx);
        // Drawn while closing until it has faded out (at once if it never showed).
        if matches!(state.stage, Stage::Closing { .. }) && reveal <= 0. {
            state.stage = Stage::Closed;
        }
        // Items can change while open: drop levels whose submenu row is gone.
        let valid = (1..=state.levels_mut().map_or(0, |levels| levels.len()))
            .take_while(|depth| state.items_at(*depth - 1).is_some())
            .count();
        if let Some(levels) = state.levels_mut() {
            levels.truncate(valid.max(1));
        }
        reveal
    })
}

/// The root menu's surface, with every open submenu as a deferred child beside its row. `None` when closed.
fn render_menu(
    state: &Entity<MenuState>,
    label: Option<SharedString>,
    accessibility_id: Option<SharedString>,
    reveal: f32,
    cx: &mut App,
) -> Option<AnyElement> {
    let menu = state.read(cx);
    let open = menu.is_open();
    if matches!(menu.stage, Stage::Closed) {
        return None;
    }
    let depths = match &menu.stage {
        Stage::Open { levels, .. } => levels.len(),
        Stage::Closed | Stage::Closing { .. } => 1,
    };
    let mut submenus = Vec::new();
    for depth in (1..depths).rev() {
        let surface = render_level(state, depth, None, None, reveal, open, cx)?;
        let row = state.update(cx, |state, _| {
            let levels = state.levels_mut()?;
            let parent = levels.get(depth - 1)?;
            parent.rows.borrow().get(parent.highlighted?).copied()
        })?;
        let rtl = LayoutDirection::global(cx).is_rtl();
        let margin = cx.theme().size.overlay_margin;
        submenus.push(
            deferred(
                Positioner::side(row)
                    .placement(if rtl {
                        Placement::Left
                    } else {
                        Placement::Right
                    })
                    .align(Align::Start)
                    .margin(margin)
                    .occlude()
                    .child(surface),
            )
            .with_priority(POPUP_PRIORITY + depth)
            .into_any_element(),
        );
    }
    let root = render_level(state, 0, label, accessibility_id, reveal, open, cx)?;
    Some(div().child(root).children(submenus).into_any_element())
}

#[allow(clippy::too_many_arguments)]
fn render_level(
    state: &Entity<MenuState>,
    depth: usize,
    label: Option<SharedString>,
    accessibility_id: Option<SharedString>,
    reveal: f32,
    open: bool,
    cx: &mut App,
) -> Option<AnyElement> {
    let menu = state.read(cx);
    let items = match open {
        true => menu.items_at(depth)?,
        false => menu.items.clone(),
    };
    let level = match &menu.stage {
        Stage::Open { levels, .. } => levels.get(depth).map(|level| {
            (
                level.focus.clone(),
                level.highlighted,
                level.bounds.clone(),
                level.rows.clone(),
            )
        }),
        Stage::Closed | Stage::Closing { .. } => None,
    };
    let deepest = match &menu.stage {
        Stage::Open { levels, .. } => levels.len() == depth + 1,
        Stage::Closed | Stage::Closing { .. } => false,
    };
    let theme = cx.theme();
    let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
    let (surface, shadow) = (theme.material.surface.fill(), theme.shadow.md.clone());
    let metrics = size.control(ControlSize::Medium);
    let rtl = LayoutDirection::global(cx).is_rtl();
    let (highlighted, bounds, rows) = match &level {
        Some((_, highlighted, bounds, rows)) => {
            (*highlighted, Some(bounds.clone()), Some(rows.clone()))
        }
        None => (None, None, None),
    };
    if let Some(rows) = &rows {
        rows.borrow_mut().resize(items.len(), Bounds::default());
    }

    let row_elements = items.iter().enumerate().map(|(index, item)| {
        let (role, choosable_kind) = item.kind.row();
        let is_highlighted = highlighted == Some(index);
        let choosable = choosable_kind && !item.disabled;
        if matches!(item.kind, ItemKind::Separator) {
            return div()
                .my(metrics.gap / 2.)
                .h(size.border_width)
                .bg(colors.border)
                .into_any_element();
        }
        let expanded =
            matches!(item.kind, ItemKind::Submenu(_)).then(|| is_highlighted && !deepest && open);
        let indicator = match item.kind.checked() {
            Some(true) if matches!(item.kind, ItemKind::Radio(_)) => "•",
            Some(true) => "✓",
            Some(false) | None => "",
        };
        let arrow = match (&item.kind, rtl) {
            (ItemKind::Submenu(_), false) => "›",
            (ItemKind::Submenu(_), true) => "‹",
            _ => "",
        };
        let foreground = match (item.disabled || !choosable_kind, is_highlighted) {
            (true, _) => colors.muted_foreground,
            (false, true) => colors.accent_foreground,
            (false, false) => colors.surface_foreground,
        };
        div()
            .id(("menu-item", index))
            .debug_selector(|| format!("menu-item:{}", item.label))
            .when_some(role, |this, role| this.role(role))
            .when_some(item.accessibility_id.clone(), |this, id| {
                this.accessibility_id(id)
            })
            .aria_label(item.label.clone())
            .when_some(item.shortcut.clone(), |this, keys| {
                this.aria_keyshortcuts(keys)
            })
            .when_some(item.kind.checked(), |this, checked| {
                this.aria_toggled(if checked {
                    Toggled::True
                } else {
                    Toggled::False
                })
            })
            .when_some(expanded, |this, expanded| this.aria_expanded(expanded))
            .when(choosable && is_highlighted && open, |this| {
                this.aria_active_descendant()
            })
            .flex()
            .flex_row()
            .items_center()
            .gap(metrics.gap)
            .min_h(size.min_touch_target)
            .px(metrics.padding_x)
            .rounded(radius.sm)
            .text_color(foreground)
            .when(is_highlighted && choosable, |this| this.bg(colors.accent))
            .when(choosable_kind, |this| {
                this.child(div().w(metrics.font_size).child(indicator))
            })
            .child(div().flex_1().child(item.label.clone()))
            .when_some(item.shortcut.clone(), |this, keys| {
                this.child(div().text_color(colors.muted_foreground).child(keys))
            })
            .when(!arrow.is_empty(), |this| this.child(arrow))
            .when(open && choosable, |this| {
                let (hover_state, click_state) = (state.clone(), state.clone());
                this.on_hover(move |hovered, window, cx| {
                    if !*hovered {
                        return;
                    }
                    hover_state.update(cx, |state, cx| {
                        state.highlight(depth, Some(index), cx);
                        state.open_submenu(depth, false, window, cx);
                        let focus = state
                            .levels_mut()
                            .and_then(|levels| levels.get(depth))
                            .map(|level| level.focus.clone());
                        if let Some(focus) = focus
                            && !focus.is_focused(window)
                        {
                            focus.focus(window, cx);
                        }
                    });
                })
                .on_click(move |_: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    choose(&click_state, depth, index, window, cx);
                })
            })
            .when_some(rows.clone(), |this, rows| {
                this.child(
                    canvas(
                        move |bounds, _, _| {
                            if let Some(row) = rows.borrow_mut().get_mut(index) {
                                *row = bounds;
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full()
                    .top_0()
                    .left_0(),
                )
            })
            .a11y_disabled(item.disabled)
            .into_any_element()
    });

    let element = div()
        .id(("menu", depth))
        .debug_selector(|| format!("menu-level-{depth}"))
        .role(Role::Menu)
        .when_some(label, |this, label| this.aria_label(label))
        .when_some(accessibility_id, |this, id| this.accessibility_id(id))
        .opacity(reveal)
        .flex()
        .flex_col()
        .min_w(metrics.height * 4.)
        .p(metrics.gap / 2.)
        .bg(surface)
        .text_color(colors.surface_foreground)
        .text_size(metrics.font_size)
        .border(size.border_width)
        .border_color(colors.border)
        .rounded(radius.lg)
        .shadow(shadow)
        .occlude()
        .children(row_elements)
        .when_some(level, |this, (focus, _, _, _)| {
            let (confirm_state, type_state, out_state) =
                (state.clone(), state.clone(), state.clone());
            let state = state.clone();
            let on = move |f: fn(&mut MenuState, usize, &mut Window, &mut Context<MenuState>)| {
                let state = state.clone();
                move |window: &mut Window, cx: &mut App| {
                    state.update(cx, |state, cx| f(state, depth, window, cx))
                }
            };
            let next = on(|s, d, _, cx| s.navigate(d, Nav::Next, cx));
            let prev = on(|s, d, _, cx| s.navigate(d, Nav::Prev, cx));
            let first = on(|s, d, _, cx| s.navigate(d, Nav::First, cx));
            let last = on(|s, d, _, cx| s.navigate(d, Nav::Last, cx));
            let left = on(|s, d, w, cx| s.on_horizontal(d, false, w, cx));
            let right = on(|s, d, w, cx| s.on_horizontal(d, true, w, cx));
            let escape = on(MenuState::on_escape);
            this.track_focus(&focus)
                .key_context(CONTEXT)
                .on_action(move |_: &SelectDown, window, cx| next(window, cx))
                .on_action(move |_: &SelectUp, window, cx| prev(window, cx))
                .on_action(move |_: &SelectFirst, window, cx| first(window, cx))
                .on_action(move |_: &SelectLast, window, cx| last(window, cx))
                .on_action(move |_: &SelectLeft, window, cx| left(window, cx))
                .on_action(move |_: &SelectRight, window, cx| right(window, cx))
                .on_action(move |_: &Cancel, window, cx| escape(window, cx))
                .on_action(move |_: &Confirm, window, cx| {
                    let index = confirm_state
                        .update(cx, |state, _| state.levels_mut()?.get(depth)?.highlighted);
                    if let Some(index) = index {
                        choose(&confirm_state, depth, index, window, cx);
                    }
                })
                .on_key_down(move |event: &KeyDownEvent, _, cx| {
                    let keystroke = &event.keystroke;
                    let modified = keystroke.modifiers.control
                        || keystroke.modifiers.alt
                        || keystroke.modifiers.platform
                        || keystroke.modifiers.function;
                    let Some(text) = keystroke.key_char.as_deref() else {
                        return;
                    };
                    if modified || text.trim().is_empty() {
                        return;
                    }
                    let now = cx.background_executor().now();
                    type_state.update(cx, |state, cx| state.on_type(depth, text, now, cx));
                })
                .when(deepest, |this| {
                    this.on_mouse_down_out(move |event, window, cx| {
                        out_state.update(cx, |state, cx| {
                            state.on_press_outside(event.position, window, cx)
                        });
                    })
                })
        })
        .when_some(bounds, |this, bounds| {
            this.child(
                canvas(move |rect, _, _| bounds.set(rect), |_, _, _, _| {})
                    .absolute()
                    .size_full()
                    .top_0()
                    .left_0(),
            )
        });
    Some(element.into_any_element())
}

/// A button that opens a menu below it (WAI-ARIA menu button).
///
/// ```ignore
/// DropdownMenu::new("file")
///     .label("File")
///     .trigger(Button::new("file-button").child("File"))
///     .items([MenuItem::new("Open").shortcut("Ctrl+O").on_select(|_, cx| …), MenuItem::separator(), …])
/// ```
///
/// Click, tap, Enter or Space on the button toggle it (from the keyboard the first row is highlighted); Down opens
/// it on the first row, Up on the last. Inside: see [`MenuItem`] and docs/widgets-menu.md.
#[derive(IntoElement)]
pub struct DropdownMenu {
    id: ElementId,
    label: Option<SharedString>,
    accessibility_id: Option<SharedString>,
    anchor: Anchor,
    trigger: Option<Button>,
    items: Vec<MenuItem>,
}

impl DropdownMenu {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            accessibility_id: None,
            anchor: Anchor::TopLeft,
            trigger: None,
            items: Vec::new(),
        }
    }

    /// The menu's accessible name.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The identifier accessibility clients and UI tests see for the menu's node.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    /// Which corner of the menu hangs from the trigger (`TopLeft`: below, start-aligned; mirrored in RTL).
    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }

    /// The button that opens the menu. It reads as expanded while the menu is open.
    pub fn trigger(mut self, trigger: Button) -> Self {
        self.trigger = Some(trigger);
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = MenuItem>) -> Self {
        self.items.extend(items);
        self
    }
}

impl RenderOnce for DropdownMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| MenuState::new(cx));
        let reveal = prepare(&state, self.items.into(), window, cx);
        let open = state.read(cx).is_open();
        let offset = cx.theme().size.overlay_offset;
        let content = render_menu(&state, self.label, self.accessibility_id, reveal, cx);
        let trigger = self.trigger.map(|trigger| {
            let state = state.clone();
            trigger.open(open).on_click(move |event, window, cx| {
                let nav = event.is_keyboard().then_some(Nav::First);
                state.update(cx, |state, cx| match state.is_open() {
                    true => state.close(window, cx),
                    false => state.open(Placing::Trigger, nav, window, cx),
                });
            })
        });
        let trigger_bounds = state.read(cx).trigger.clone();
        let (down, up) = (state.clone(), state);
        let trigger = div().children(trigger).child(
            canvas(
                move |bounds, _, _| trigger_bounds.set(bounds),
                |_, _, _, _| {},
            )
            .absolute()
            .size_full()
            .top_0()
            .left_0(),
        );
        Popup::new(self.id, trigger)
            .anchor(self.anchor)
            .offset(offset)
            .key_context(BUTTON_CONTEXT)
            .on_action(move |_: &SelectDown, window, cx| {
                down.update(cx, |state, cx| {
                    state.open(Placing::Trigger, Some(Nav::First), window, cx)
                })
            })
            .on_action(move |_: &SelectUp, window, cx| {
                up.update(cx, |state, cx| {
                    state.open(Placing::Trigger, Some(Nav::Last), window, cx)
                })
            })
            .when_some(content, |popup, content| popup.content(content))
    }
}

/// A menu that opens on an element: a right click or long press at the pointer, Shift+F10 at the element's corner
/// while focus is in it.
///
/// ```ignore
/// ContextMenu::new("row-menu").label("Row").child(row).items([MenuItem::new("Delete"), …])
/// ```
#[derive(IntoElement)]
pub struct ContextMenu {
    id: ElementId,
    label: Option<SharedString>,
    accessibility_id: Option<SharedString>,
    children: Vec<AnyElement>,
    items: Vec<MenuItem>,
}

impl ContextMenu {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            accessibility_id: None,
            children: Vec::new(),
            items: Vec::new(),
        }
    }

    /// The menu's accessible name.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The identifier accessibility clients and UI tests see for the menu's node.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = MenuItem>) -> Self {
        self.items.extend(items);
        self
    }
}

impl gpui::ParentElement for ContextMenu {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ContextMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| MenuState::new(cx));
        let reveal = prepare(&state, self.items.into(), window, cx);
        let content = render_menu(&state, self.label, self.accessibility_id, reveal, cx);
        let at = match state.read(cx).stage {
            Stage::Open { placing, .. } | Stage::Closing { placing } => placing,
            Stage::Closed => Placing::Trigger,
        };
        let margin = cx.theme().size.overlay_margin;
        let anchor = logical_anchor(Anchor::TopLeft, LayoutDirection::global(cx));
        let region = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let (mouse, keyboard, touch) = (state.clone(), state.clone(), state);
        div()
            .id(self.id)
            .key_context(CONTEXT_MENU_CONTEXT)
            .children(self.children)
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                cx.stop_propagation();
                mouse.update(cx, |state, cx| {
                    state.open(Placing::At(event.position), None, window, cx)
                });
            })
            .on_action({
                let region = region.clone();
                move |_: &ShowContextMenu, window, cx| {
                    let corner = region.get().bottom_left();
                    keyboard.update(cx, |state, cx| {
                        state.open(Placing::At(corner), Some(Nav::First), window, cx)
                    });
                }
            })
            .child(
                canvas(
                    move |bounds, _, _| region.set(bounds),
                    move |bounds, _, window, _| {
                        let touch = touch.clone();
                        window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
                            if phase.bubble()
                                && event.phase == TouchPhase::Started
                                && bounds.contains(&event.start_position)
                                && !window.default_prevented()
                            {
                                window.prevent_default();
                                touch.update(cx, |state, cx| {
                                    state.open(Placing::At(event.position), None, window, cx)
                                });
                            }
                        });
                    },
                )
                .absolute()
                .size_full()
                .top_0()
                .left_0(),
            )
            .when_some(
                content.zip(match at {
                    Placing::At(point) => Some(point),
                    Placing::Trigger => None,
                }),
                |this, (content, point)| {
                    this.child(
                        deferred(
                            Positioner::corner(anchor, point)
                                .margin(margin)
                                .occlude()
                                .child(content),
                        )
                        .with_priority(POPUP_PRIORITY),
                    )
                },
            )
    }
}

#[cfg(test)]
mod tests;
