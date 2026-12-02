//! A themed combobox: the WAI-ARIA editable combobox with list autocomplete and automatic selection. Typing
//! filters the options to those starting with the text and makes the first one active; Enter puts the active
//! option's label in the field. Built on the ported [`ComboboxRoot`], the [`TextField`] and the list in
//! [`crate::select_list`]. See docs/widgets-select.md.

use gpui::{
    App, AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, SharedString,
    StyleRefinement, Styled, Subscription, Window, div, prelude::FluentBuilder as _,
};

use crate::{
    ActiveTheme as _, ComboboxRoot, ControlSize, StyledExt as _,
    actions::{Cancel, SelectDown, SelectUp},
    select_list::{
        ListInput, ListLook, ListOwner, ListPopup, ListSurface, OPEN_CONTEXT, SelectAndTab,
        SelectAndTabPrev, SelectItem, Target, anchored_list, matches, transition,
    },
    text_field::{Editing, TextField, TextFieldEvent},
};

/// What a [`ComboboxState`] tells its subscribers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComboboxEvent {
    /// The user chose an option (its index); the text is now its label.
    Change(usize),
}

/// A combobox's options, its field, the options matching the field's text, the chosen option and the popup.
pub struct ComboboxState {
    items: Vec<SelectItem>,
    selected: Option<usize>,
    /// The text field the user types in; it holds keyboard focus (APG's combobox input).
    field: Entity<TextField>,
    /// Whether the field was last set disabled, so render only tells it when that changes.
    field_disabled: bool,
    /// Indices of the options whose label starts with the field's text: the rows the list shows.
    shown: Vec<usize>,
    surface: ListSurface,
    _field_events: Subscription,
}

impl ComboboxState {
    /// `field` builds the text field (id, label, placeholder, max length:
    /// `|cx| TextField::new("lang", cx).label("Language")`); it starts with the chosen option's label. `selected` is
    /// ignored when it is out of range.
    pub fn new(
        items: Vec<SelectItem>,
        selected: Option<usize>,
        field: impl FnOnce(&mut Context<TextField>) -> TextField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let selected = selected.filter(|&ix| ix < items.len());
        let text = selected.map_or(SharedString::default(), |ix| items[ix].label.clone());
        let field = cx.new(field);
        field.update(cx, |field, cx| field.set_text(&text, window, cx));
        let field_events =
            cx.subscribe_in(&field, window, |this, _, event, window, cx| match event {
                TextFieldEvent::Change => this.text_changed(window, cx),
                TextFieldEvent::Submit => this.apply(ListInput::Commit, window, cx),
                TextFieldEvent::Select(_) | TextFieldEvent::Focus | TextFieldEvent::Blur => {}
            });
        Self {
            shown: matches(&items, &text),
            items,
            selected,
            field,
            field_disabled: false,
            surface: ListSurface::new(cx),
            _field_events: field_events,
        }
    }

    pub fn items(&self) -> &[SelectItem] {
        &self.items
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.selected
    }

    /// The text field, to read or change at runtime.
    pub fn field(&self) -> &Entity<TextField> {
        &self.field
    }

    /// What is in the field: a chosen label or whatever was typed.
    pub fn text<'a>(&self, cx: &'a App) -> &'a str {
        self.field.read(cx).text()
    }

    pub fn is_open(&self) -> bool {
        self.surface.popup().is_open()
    }

    /// The active row of the list as shown (the filtered options) while open.
    pub fn active_index(&self) -> Option<usize> {
        self.surface.popup().active()
    }

    /// Replaces the text from code: the list filters, but does not open.
    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field
            .update(cx, |field, cx| field.set_text(text, window, cx));
        self.shown = matches(&self.items, text);
        cx.notify();
    }

    /// The user edited the text: the list filters to the matches, opens on the first (automatic selection), or
    /// closes when nothing matches.
    fn text_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = matches(&self.items, self.field.read(cx).text());
        let input = match (self.shown.is_empty(), self.surface.popup()) {
            (true, _) => ListInput::Cancel,
            (false, ListPopup::Closed) => ListInput::Open(Target::First),
            (false, ListPopup::Open { .. }) => ListInput::Highlight(Target::First),
        };
        self.apply(input, window, cx);
    }

    fn set_disabled(&mut self, disabled: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.field_disabled != disabled {
            self.field_disabled = disabled;
            let editing = if disabled {
                Editing::Disabled
            } else {
                Editing::Editable
            };
            self.field
                .update(cx, |field, cx| field.set_editing(editing, window, cx));
        }
    }
}

impl ListOwner for ComboboxState {
    fn surface(&self) -> &ListSurface {
        &self.surface
    }

    fn surface_mut(&mut self) -> &mut ListSurface {
        &mut self.surface
    }

    fn rows(&self) -> Vec<(usize, &SelectItem)> {
        self.shown.iter().map(|&ix| (ix, &self.items[ix])).collect()
    }

    fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Runs `input` through the list's transition table over the rows shown; a commit puts the option's label in
    /// the field.
    fn apply(&mut self, input: ListInput, window: &mut Window, cx: &mut Context<Self>) {
        let enabled: Vec<bool> = self
            .shown
            .iter()
            .map(|&ix| !self.items[ix].disabled)
            .collect();
        let selected_row = self
            .selected
            .and_then(|ix| self.shown.iter().position(|&shown| shown == ix));
        let (popup, commit) = transition(self.surface.popup(), input, selected_row, &enabled);
        self.surface.set(popup, cx);
        if let Some(ix) = commit.and_then(|row| self.shown.get(row).copied()) {
            let label = self.items[ix].label.clone();
            self.set_text(&label, window, cx);
            self.selected = Some(ix);
            cx.emit(ComboboxEvent::Change(ix));
        }
        cx.notify();
    }
}

impl Focusable for ComboboxState {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl EventEmitter<ComboboxEvent> for ComboboxState {}

/// The combobox element: its text field, a ▾ button, and the list of matching options.
///
/// | Input | Closed | Open |
/// |---|---|---|
/// | Typing, Backspace | edits the text; opens on the first match | edits; the first match is active; no match closes |
/// | Down, Alt+Down | opens on the first match | next |
/// | Enter | the field's submit | puts the active label in the field, closes |
/// | Up | opens on the last match | previous |
/// | Escape | clears the text | closes |
/// | Tab, Alt+Up | — | chooses, closes (Tab then moves focus on) |
/// | Click or tap: the ▾ button, option, outside | opens | closes; chooses and closes; closes |
/// | Home, End, Left, Right | move the caret (the field's keys) | the same |
#[derive(IntoElement)]
pub struct Combobox {
    id: ElementId,
    state: Entity<ComboboxState>,
    label: Option<SharedString>,
    accessibility_id: Option<SharedString>,
    size: ControlSize,
    disabled: bool,
    style: StyleRefinement,
}

impl Combobox {
    pub fn new(id: impl Into<ElementId>, state: &Entity<ComboboxState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            label: None,
            accessibility_id: None,
            size: ControlSize::default(),
            disabled: false,
            style: StyleRefinement::default(),
        }
    }

    /// The name screen readers give the combobox and its list.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The id screen-reader tooling sees: the combobox is `<id>`, its list `<id>-listbox`, options
    /// `<id>-option-<n>`.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// A disabled combobox does not open or take text, is skipped by Tab and reads as disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Styles the combobox's outer box.
impl Styled for Combobox {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn apply(state: &Entity<ComboboxState>, input: ListInput, window: &mut Window, cx: &mut App) {
    state.update(cx, |state, cx| state.apply(input, window, cx));
}

impl RenderOnce for Combobox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state;
        let disabled = self.disabled;
        state.update(cx, |state, cx| state.set_disabled(disabled, window, cx));
        let read = state.read(cx);
        let (open, field) = (read.is_open(), read.field.clone());
        let focus_handle = field.focus_handle(cx);
        let text: SharedString = field.read(cx).text().to_owned().into();
        let look = ListLook {
            label: self.label.clone(),
            accessibility_id: self.accessibility_id.clone(),
            size: self.size,
            disabled,
            opens_on: Target::First,
            list_focus: None,
        };
        // The field draws its own outline and text; the ▾ beside it opens the list (a press on the field places the
        // caret).
        let theme = cx.theme();
        let (caret_color, caret_padding) = (
            theme.colors.muted_foreground,
            theme.size.control(self.size).padding_x,
        );
        let visual = div()
            .flex()
            .flex_grow(1.)
            .items_center()
            .child(div().flex_1().child(field))
            .child(div().px(caret_padding).text_color(caret_color).child("▾"));
        let popup = anchored_list(&state, visual, look, &focus_handle, window, cx);

        // The field holds focus, so the root takes none of its own.
        let root = ComboboxRoot::new("root")
            .open(open)
            .disabled(disabled)
            .when_some(self.label, |this, label| this.accessibility_label(label))
            .accessibility_value(text)
            .when_some(self.accessibility_id, |this, id| this.accessibility_id(id))
            .on_open_change({
                let state = state.clone();
                move |open, window, cx| {
                    let input = match open {
                        true => ListInput::Open(Target::First),
                        false => ListInput::Cancel,
                    };
                    apply(&state, input, window, cx);
                }
            })
            .on_confirm({
                let state = state.clone();
                move |window, cx| apply(&state, ListInput::Commit, window, cx)
            })
            .child(popup);

        let tab = |forward: bool| {
            let state = state.clone();
            move |window: &mut Window, cx: &mut App| {
                apply(&state, ListInput::Commit, window, cx);
                match forward {
                    true => window.focus_next(cx),
                    false => window.focus_prev(cx),
                }
            }
        };
        let (tab_next, tab_prev) = (tab(true), tab(false));
        div()
            .id(self.id)
            .flex()
            .when(open, |this| this.key_context(OPEN_CONTEXT))
            .on_action({
                // The root opens a closed list on Up and Down (on the first match) and lets them through: Up then
                // moves to the last match (APG), Down stays.
                let state = state.clone();
                let target = if open { Target::Previous } else { Target::Last };
                move |_: &SelectUp, window, cx| {
                    apply(&state, ListInput::Highlight(target), window, cx)
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &SelectDown, window, cx| {
                    if open {
                        apply(&state, ListInput::Highlight(Target::Next), window, cx);
                    }
                }
            })
            .on_action(move |_: &SelectAndTab, window, cx| tab_next(window, cx))
            .on_action(move |_: &SelectAndTabPrev, window, cx| tab_prev(window, cx))
            .when(!disabled, |this| {
                // The root closes an open list on Escape; a closed one lets it through: APG clears the field.
                let state = state.clone();
                this.on_action(move |_: &Cancel, window, cx| {
                    state.update(cx, |state, cx| state.set_text("", window, cx));
                })
            })
            .child(root)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests;
