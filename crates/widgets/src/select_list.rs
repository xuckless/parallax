//! The list behind [`crate::Select`] and [`crate::Combobox`]: which option is active, what a key, a press or a
//! typed letter does to it, and the themed listbox that draws it. Decisions are pure functions over plain values
//! (tested below, one row per state × input); the widgets only apply them. Behaviour follows the WAI-ARIA
//! Authoring Practices' select-only and editable combobox patterns. See docs/widgets-select.md.

use std::{cell::Cell, rc::Rc, time::Duration};

use web_time::Instant;

use gpui::{
    Anchor, AnyElement, App, Bounds, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, KeyBinding, MouseButton, ParentElement as _, Pixels, Role, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, relative,
};

use parallax_motion::Motion;

use crate::{
    A11yDisabledExt as _, ActiveTheme as _, ControlSize, DeferredPopover, GlobalState, Popup,
    actions::{Confirm, SelectDown, SelectFirst, SelectLast, SelectPageDown, SelectPageUp},
};

/// The key context a select's or combobox's outer element takes while its list is open: Tab and Alt+Up commit then.
pub(crate) const OPEN_CONTEXT: &str = "ListOpen";

gpui::actions!(
    ui,
    [
        /// Tab while the list is open: choose the active option, close, and move focus on (APG).
        SelectAndTab,
        /// Shift+Tab while the list is open: choose the active option, close, and move focus back.
        SelectAndTabPrev
    ]
);

/// Keys the ported roots do not bind: Home, End, Page Up and Page Down, Alt+Down (open), and, while open, Alt+Up
/// (choose and close) and Tab. One row per key and context; add a row to bind another.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("home", SelectFirst, Some("Select")),
        KeyBinding::new("end", SelectLast, Some("Select")),
        KeyBinding::new("pageup", SelectPageUp, Some("Select")),
        KeyBinding::new("pagedown", SelectPageDown, Some("Select")),
        KeyBinding::new("alt-down", SelectDown, Some("Select")),
        KeyBinding::new("alt-down", SelectDown, Some("Combobox")),
        KeyBinding::new("alt-up", Confirm { secondary: false }, Some(OPEN_CONTEXT)),
        KeyBinding::new(
            "alt-up",
            Confirm { secondary: false },
            Some("ListOpen > TextField"),
        ),
        KeyBinding::new("tab", SelectAndTab, Some(OPEN_CONTEXT)),
        KeyBinding::new("shift-tab", SelectAndTabPrev, Some(OPEN_CONTEXT)),
    ]);
}

/// APG: Page Up and Page Down jump ten options.
pub const PAGE_SIZE: usize = 10;

/// APG's type-ahead window: letters typed within it extend one search, a longer pause starts a new one.
pub const TYPE_AHEAD_TIMEOUT: Duration = Duration::from_millis(500);

/// One option: what it reads as and whether it can be chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectItem {
    pub label: SharedString,
    pub disabled: bool,
}

impl SelectItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            disabled: false,
        }
    }

    /// A disabled option is drawn and read, but keys skip it and a press does not choose it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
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

/// What a key, a press or the controlled root asks of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListInput {
    /// Open with the active option at the target.
    Open(Target),
    /// Move the active option while open.
    Highlight(Target),
    /// Choose the active option and close (Enter, Space, Alt+Up, Tab).
    Commit,
    /// Choose this option and close (a click or tap on it).
    Pick(usize),
    /// Close without choosing (Escape, a press outside).
    Cancel,
}

/// The next popup state and the option to commit, if any. Inputs that do not apply to the state are rejected: the
/// state comes back unchanged and nothing is committed. Every pair is listed, so a new input or state must say
/// what it does here.
pub fn transition(
    popup: ListPopup,
    input: ListInput,
    selected: Option<usize>,
    enabled: &[bool],
) -> (ListPopup, Option<usize>) {
    use ListInput as In;
    use ListPopup::{Closed, Open};
    let is_enabled = |ix: usize| enabled.get(ix).copied().unwrap_or(false);
    let open = |active| Open { active };
    match (popup, input) {
        (Closed, In::Open(target)) => (open(resolve(target, None, selected, enabled)), None),
        (Closed, In::Highlight(_) | In::Commit | In::Pick(_) | In::Cancel) => (popup, None),
        (Open { .. }, In::Open(_)) => (popup, None),
        (Open { active }, In::Highlight(target)) => {
            (open(resolve(target, active, selected, enabled)), None)
        }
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

/// The indices of the options whose label starts with `query` (case-insensitive): APG list autocomplete.
pub fn matches(items: &[SelectItem], query: &str) -> Vec<usize> {
    let query = query.to_lowercase();
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.label.to_lowercase().starts_with(&query))
        .map(|(ix, _)| ix)
        .collect()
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
            TypeAhead::Typing { mut query, last }
                if now.duration_since(last) <= TYPE_AHEAD_TIMEOUT =>
            {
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
}

/// The popup as a widget holds it: its [`ListPopup`] plus what follows from it — the reveal motion (0 closed, 1
/// open, the theme's open and close transitions), the open-popup registration, and the scroll position, which
/// follows the active option.
pub(crate) struct ListSurface {
    popup: ListPopup,
    reveal: Motion<f32>,
    /// Held while open, so a popover around the select knows a popup opened from inside it.
    deferred: Option<DeferredPopover>,
    pub scroll: ScrollHandle,
    /// The trigger's width as last laid out: the list is at least as wide.
    pub trigger_width: Rc<Cell<Pixels>>,
}

impl ListSurface {
    pub fn new(cx: &App) -> Self {
        Self {
            popup: ListPopup::Closed,
            reveal: Motion::new(0.).with_reduce_motion(cx.theme().motion.reduce_motion),
            deferred: None,
            scroll: ScrollHandle::new(),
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

    /// The list's opacity this frame.
    pub fn sample(&mut self, window: &mut gpui::Window, cx: &mut App) -> f32 {
        self.reveal.sample(window, cx)
    }

    pub fn set(&mut self, next: ListPopup, cx: &mut App) {
        if next.is_open() != self.popup.is_open() {
            let motion = &cx.theme().motion;
            let (target, transition) = match next {
                ListPopup::Open { .. } => (1., motion.open.clone()),
                ListPopup::Closed => (0., motion.close.clone()),
            };
            self.reveal.to(target, transition);
            self.deferred = next
                .is_open()
                .then(|| GlobalState::register_deferred_popover(cx));
        }
        crate::follow_active_item(&self.scroll, self.popup.active(), next.active());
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
}

/// The trigger's visible box: input-like (gpui-kit's select look) — `colors.input` outline, `colors.ring` while
/// focused or open, muted when disabled; `radius.md`; the control size's height, padding and font size. `text` is
/// the value, or the muted placeholder when `placeholder` is set.
pub(crate) fn trigger_box(
    look: &ListLook,
    lit: bool,
    text: Option<SharedString>,
    placeholder: bool,
    cx: &App,
) -> gpui::Div {
    let theme = cx.theme();
    let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
    let metrics = size.control(look.size);
    let (background, foreground) = match look.disabled {
        true => (colors.muted, colors.muted_foreground),
        false => (colors.background, colors.foreground),
    };
    div()
        .flex()
        .flex_grow(1.)
        .items_center()
        .justify_between()
        .gap(metrics.gap)
        .h(metrics.height)
        .px(metrics.padding_x)
        .rounded(radius.md)
        .border(size.border_width)
        .border_color(if lit { colors.ring } else { colors.input })
        .bg(background)
        .text_color(foreground)
        .text_size(metrics.font_size)
        .line_height(relative(1.))
        .child(
            div()
                .flex_1()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .when(placeholder, |this| this.text_color(colors.muted_foreground))
                .children(text),
        )
        .child(div().text_color(colors.muted_foreground).child("▾"))
}

/// The trigger's hit box around `visual` and the anchored list it opens: at least the touch-target minimum tall
/// (Button's rule); a press toggles the list and focuses `focus_handle`. While shown, the themed listbox: a
/// `ListBox` node with one `ListBoxOption` per row (position and set size, selected while active, the active
/// descendant of the focused combobox), rows at least the touch-target minimum tall, scrolling (by wheel or finger)
/// past `size.list_max_height`; hover moves the active option, a click or tap picks one, a press outside closes.
pub(crate) fn anchored_list<S: ListOwner>(
    state: &Entity<S>,
    visual: gpui::Div,
    look: ListLook,
    focus_handle: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
) -> Popup {
    let opacity = state.update(cx, |state, cx| state.surface_mut().sample(window, cx));
    let theme = cx.theme();
    let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
    let (surface_fill, shadow) = (theme.material.surface.fill(), theme.shadow.md.clone());
    let metrics = size.control(look.size);
    let read = state.read(cx);
    let open = read.surface().popup().is_open();
    let trigger_width = read.surface().trigger_width.clone();

    let trigger = div()
        .id("trigger")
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
        .child(visual);
    let popup = Popup::new("popup", trigger)
        .anchor(Anchor::TopLeft)
        .offset(size.overlay_offset)
        .on_position({
            let trigger_width = trigger_width.clone();
            move |_, trigger: Bounds<Pixels>| trigger_width.set(trigger.size.width)
        });
    if !read.surface().is_shown() {
        return popup;
    }

    let rows = read.rows();
    let (active, selected, count) = (read.surface().popup().active(), read.selected(), rows.len());
    let apply = |input: fn(usize) -> ListInput| {
        let state = state.clone();
        move |row: usize, window: &mut Window, cx: &mut App| {
            state.update(cx, |state, cx| state.apply(input(row), window, cx))
        }
    };
    let options: Vec<AnyElement> = rows
        .into_iter()
        .enumerate()
        .map(|(row, (item_ix, item))| {
            let is_active = active == Some(row);
            let hover = apply(|row| ListInput::Highlight(Target::Index(row)));
            let pick = apply(ListInput::Pick);
            div()
                .id(("option", item_ix))
                .role(Role::ListBoxOption)
                .when_some(look.accessibility_id.as_ref(), |this, id| {
                    this.accessibility_id(format!("{id}-option-{item_ix}"))
                })
                .aria_label(item.label.clone())
                .aria_selected(is_active)
                .aria_position_in_set(row + 1)
                .aria_size_of_set(count)
                .when(is_active, |this| this.aria_active_descendant())
                .flex()
                .items_center()
                .flex_shrink_0()
                .min_h(size.min_touch_target.max(metrics.height))
                .px(metrics.padding_x)
                .rounded(radius.sm)
                .text_size(metrics.font_size)
                .line_height(relative(1.))
                // Row look by state: disabled, active, chosen, plain.
                .map(
                    |this| match (item.disabled, is_active, selected == Some(item_ix)) {
                        (true, _, _) => this.text_color(colors.muted_foreground),
                        (false, true, _) => {
                            this.bg(colors.accent).text_color(colors.accent_foreground)
                        }
                        (false, false, true) => this.bg(colors.muted),
                        (false, false, false) => this,
                    },
                )
                .when(!item.disabled, |this| {
                    this.on_hover(move |hovered, window, cx| {
                        if *hovered {
                            hover(row, window, cx);
                        }
                    })
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        pick(row, window, cx);
                    })
                })
                .child(item.label.clone())
                .a11y_disabled(item.disabled)
                .into_any_element()
        })
        .collect();
    let list = div()
        .id("listbox")
        .role(Role::ListBox)
        .when_some(look.list_focus, |this, focus| this.track_focus(&focus))
        .when_some(look.label, |this, label| this.aria_label(label))
        .when_some(look.accessibility_id, |this, id| {
            this.accessibility_id(format!("{id}-listbox"))
        })
        .opacity(opacity)
        .flex()
        .flex_col()
        .min_w(trigger_width.get())
        .max_h(size.list_max_height)
        .overflow_y_scroll()
        .track_scroll(&read.surface().scroll)
        .bg(surface_fill)
        .text_color(colors.surface_foreground)
        .border(size.border_width)
        .border_color(colors.border)
        .rounded(radius.lg)
        .shadow(shadow)
        .p(size.border_width)
        .occlude()
        .on_mouse_down_out({
            let state = state.clone();
            move |_, window, cx| {
                state.update(cx, |state, cx| state.apply(ListInput::Cancel, window, cx))
            }
        })
        .children(options);
    let scroll = read.surface().scroll.clone();
    let list = div()
        .relative()
        .child(list)
        .children(crate::Scrollbars::Auto.bar(
            "listbox-scrollbar",
            &scroll,
            crate::ScrollbarAxis::Vertical,
        ));
    popup.content(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ListInput::{Cancel, Commit, Highlight, Pick};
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
        ];
        for (name, state, input, selected, next, commit) in rows {
            assert_eq!(
                transition(*state, *input, *selected, &ENABLED),
                (*next, *commit),
                "{name}"
            );
        }
    }

    /// An empty list opens with nothing active, and keys and Enter do nothing but close.
    #[test]
    fn an_empty_list() {
        let open = Open { active: None };
        #[rustfmt::skip]
        let rows: &[(&str, ListPopup, ListInput, ListPopup, Option<usize>)] = &[
            ("opens with nothing active", Closed, show(Target::Selected), open, None),
            ("next stays", open, Highlight(Target::Next), open, None),
            ("end stays", open, Highlight(Target::Last), open, None),
            ("enter closes", open, Commit, Closed, None),
            ("pick is rejected", open, Pick(0), open, None),
        ];
        for (name, state, input, next, commit) in rows {
            assert_eq!(
                transition(*state, *input, Some(0), &[]),
                (*next, *commit),
                "{name}"
            );
        }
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
    }

    #[test]
    fn autocomplete_matches_by_prefix() {
        let items = ["Rust", "Ruby", "Python", "rust-analyzer"].map(SelectItem::new);
        let rows: [(&str, &str, &[usize]); 4] = [
            ("empty query: everything", "", &[0, 1, 2, 3]),
            ("prefix, any case", "ru", &[0, 1, 3]),
            ("longer prefix", "rust", &[0, 3]),
            ("no match", "go", &[]),
        ];
        for (name, query, found) in rows {
            assert_eq!(matches(&items, query), found, "{name}");
        }
    }
}
