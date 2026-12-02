//! A themed combobox: the WAI-ARIA editable combobox with list autocomplete and automatic selection. Typing
//! filters the options to those starting with the text and makes the first one active; Enter puts the active
//! option's label in the field. Built on the ported [`ComboboxRoot`] and the list in [`crate::select_list`]. See
//! docs/widgets-select.md.

use gpui::{
    App, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, RenderOnce, SharedString, StyleRefinement,
    Styled, Window, div, prelude::FluentBuilder as _,
};

use crate::{
    ComboboxRoot, ControlSize, StyledExt as _,
    actions::{Cancel, SelectDown, SelectUp},
    select_list::{
        ListInput, ListLook, ListOwner, ListPopup, ListSurface, OPEN_CONTEXT, SelectAndTab,
        SelectAndTabPrev, SelectItem, Target, anchored_list, matches, transition, trigger_box,
        typed_text,
    },
};

/// What a [`ComboboxState`] tells its subscribers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComboboxEvent {
    /// The user chose an option (its index); the text is now its label.
    Change(usize),
}

/// A combobox's options, its text, the options matching the text, the chosen option and the popup.
pub struct ComboboxState {
    items: Vec<SelectItem>,
    selected: Option<usize>,
    text: String,
    /// Indices of the options whose label starts with `text`: the rows the list shows.
    shown: Vec<usize>,
    surface: ListSurface,
    focus_handle: FocusHandle,
}

impl ComboboxState {
    /// The text starts as the chosen option's label. `selected` is ignored when it is out of range.
    pub fn new(items: Vec<SelectItem>, selected: Option<usize>, cx: &mut Context<Self>) -> Self {
        let selected = selected.filter(|&ix| ix < items.len());
        let text = selected
            .map(|ix| items[ix].label.to_string())
            .unwrap_or_default();
        Self {
            shown: matches(&items, &text),
            items,
            selected,
            text,
            surface: ListSurface::new(cx),
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn items(&self) -> &[SelectItem] {
        &self.items
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.selected
    }

    /// What is in the field: a chosen label or whatever was typed.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_open(&self) -> bool {
        self.surface.popup().is_open()
    }

    /// The active row of the list as shown (the filtered options) while open.
    pub fn active_index(&self) -> Option<usize> {
        self.surface.popup().active()
    }

    /// Replaces the text, as typing does: the list filters to the matches, opens on the first, or closes when
    /// nothing matches.
    pub fn set_text(
        &mut self,
        text: impl Into<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.text = text.into();
        self.shown = matches(&self.items, &self.text);
        let input = match (self.shown.is_empty(), self.surface.popup()) {
            (true, _) => ListInput::Cancel,
            (false, ListPopup::Closed) => ListInput::Open(Target::First),
            (false, ListPopup::Open { .. }) => ListInput::Highlight(Target::First),
        };
        self.apply(input, window, cx);
    }

    /// Empties the field without opening the list (APG's Escape on a closed combobox).
    pub fn clear_text(&mut self, cx: &mut Context<Self>) {
        self.text.clear();
        self.shown = matches(&self.items, "");
        cx.notify();
    }

    /// One key's edit to the text (stand-in until text-field lands): typed characters append, Backspace deletes
    /// the last character.
    fn edit(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let mut text = self.text.clone();
        match (typed_text(&event.keystroke), event.keystroke.key.as_str()) {
            (Some(typed), _) => text.push_str(typed),
            (None, "backspace") => _ = text.pop(),
            (None, _) => return false,
        }
        self.set_text(text, window, cx);
        true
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
    fn apply(&mut self, input: ListInput, _: &mut Window, cx: &mut Context<Self>) {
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
            self.text = self.items[ix].label.to_string();
            self.shown = matches(&self.items, &self.text);
            self.selected = Some(ix);
            cx.emit(ComboboxEvent::Change(ix));
        }
        cx.notify();
    }
}

impl Focusable for ComboboxState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<ComboboxEvent> for ComboboxState {}

/// The combobox element: a field showing the text (or the placeholder) and the list of matching options.
///
/// | Input | Closed | Open |
/// |---|---|---|
/// | Typing, Backspace | edits the text; opens on the first match | edits; the first match is active; no match closes |
/// | Down, Alt+Down, Enter | opens on the first match | Down: next; Enter: put the active label in the field, close |
/// | Up | opens on the last match | previous |
/// | Escape | clears the text | closes |
/// | Tab, Alt+Up | — | chooses, closes (Tab then moves focus on) |
/// | Click or tap: field, option, outside | opens | closes; chooses and closes; closes |
#[derive(IntoElement)]
pub struct Combobox {
    id: ElementId,
    state: Entity<ComboboxState>,
    label: Option<SharedString>,
    placeholder: Option<SharedString>,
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
            placeholder: None,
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

    /// Shown while the text is empty.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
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
        let read = state.read(cx);
        let (open, focus_handle) = (read.is_open(), read.focus_handle.clone());
        let text: SharedString = read.text.clone().into();
        let empty = text.is_empty();
        let disabled = self.disabled;
        let look = ListLook {
            label: self.label.clone(),
            accessibility_id: self.accessibility_id.clone(),
            size: self.size,
            disabled,
            opens_on: Target::First,
            list_focus: None,
        };
        let lit = (open || focus_handle.is_focused(window)) && !disabled;
        // stand-in until text-field lands: the field draws its text; `ComboboxState::edit` takes the keys.
        let shown = if empty {
            self.placeholder.clone()
        } else {
            Some(text.clone())
        };
        let visual = trigger_box(&look, lit, shown, empty, cx);
        let popup = anchored_list(&state, visual, look, &focus_handle, window, cx);

        let root = ComboboxRoot::new("root")
            .open(open)
            .disabled(disabled)
            .focus_handle(&focus_handle)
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
                let edit_state = state.clone();
                let clear_state = state.clone();
                this.on_action(move |_: &Cancel, _, cx| {
                    clear_state.update(cx, |state, cx| state.clear_text(cx));
                })
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if edit_state.update(cx, |state, cx| state.edit(event, window, cx)) {
                        cx.stop_propagation();
                    }
                })
            })
            .child(root)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests;
