//! A themed select (dropdown): the WAI-ARIA select-only combobox. Built on the ported [`SelectRoot`], the
//! [`crate::Popup`] and the list in [`crate::select_list`]; the look follows gpui-kit's component select, read from
//! the theme. While the list is open, keyboard focus is on the listbox (gpui-base's content focus) and the active
//! option is its accessibility active descendant; closing gives focus back to the trigger. See
//! docs/widgets-select.md.

use gpui::{
    App, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, RenderOnce, SharedString, StyleRefinement,
    Styled, Window, div, prelude::FluentBuilder as _,
};

use crate::{
    ControlSize, SelectRoot, StyledExt as _,
    actions::{SelectDown, SelectFirst, SelectLast, SelectPageDown, SelectPageUp, SelectUp},
    select_list::{
        ListInput, ListLook, ListOwner, ListPopup, ListSurface, OPEN_CONTEXT, SelectAndTab,
        SelectAndTabPrev, SelectItem, Target, TypeAhead, anchored_list, resolve, transition,
        trigger_box, type_ahead, typed_text,
    },
};

/// What a [`SelectState`] tells its subscribers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectEvent {
    /// The user chose another option (its index).
    Change(usize),
}

/// A select's options, its chosen option and its popup. Create it with `cx.new`, keep it in the view, and draw it
/// with [`Select::new`].
pub struct SelectState {
    items: Vec<SelectItem>,
    selected: Option<usize>,
    surface: ListSurface,
    type_ahead: TypeAhead,
    /// The select's own focus: the trigger, a tab stop.
    focus_handle: FocusHandle,
    /// Focus while the list is open (APG's listbox focus, with the active option as its active descendant).
    list_focus: FocusHandle,
}

impl SelectState {
    /// `selected` is ignored when it is out of range.
    pub fn new(items: Vec<SelectItem>, selected: Option<usize>, cx: &mut Context<Self>) -> Self {
        Self {
            selected: selected.filter(|&ix| ix < items.len()),
            items,
            surface: ListSurface::new(cx),
            type_ahead: TypeAhead::Idle,
            focus_handle: cx.focus_handle(),
            list_focus: cx.focus_handle(),
        }
    }

    pub fn items(&self) -> &[SelectItem] {
        &self.items
    }

    /// Replaces the options; the chosen one is kept if it is still in range. An open list stays open on it.
    pub fn set_items(&mut self, items: Vec<SelectItem>, cx: &mut Context<Self>) {
        self.selected = self.selected.filter(|&ix| ix < items.len());
        self.items = items;
        if self.is_open() {
            let enabled: Vec<bool> = self.items.iter().map(|item| !item.disabled).collect();
            let active = resolve(Target::Selected, None, self.selected, &enabled);
            self.surface.set(ListPopup::Open { active }, cx);
        }
        cx.notify();
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.selected
    }

    /// Chooses an option from code: no [`SelectEvent`] is sent.
    pub fn set_selected_index(&mut self, selected: Option<usize>, cx: &mut Context<Self>) {
        self.selected = selected.filter(|&ix| ix < self.items.len());
        cx.notify();
    }

    pub fn is_open(&self) -> bool {
        self.surface.popup().is_open()
    }

    /// The option the keyboard is on while the list is open.
    pub fn active_index(&self) -> Option<usize> {
        self.surface.popup().active()
    }

    /// A typed letter: opens the list if closed and moves to the next option starting with what was typed.
    fn type_letter(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let labels: Vec<(&str, bool)> = self
            .items
            .iter()
            .map(|item| (item.label.as_ref(), !item.disabled))
            .collect();
        let query = self.type_ahead.push(text, now);
        let found = type_ahead(&labels, query, self.surface.popup().active());
        let input = match (self.surface.popup(), found) {
            (ListPopup::Closed, Some(ix)) => ListInput::Open(Target::Index(ix)),
            (ListPopup::Closed, None) => ListInput::Open(Target::Selected),
            (ListPopup::Open { .. }, Some(ix)) => ListInput::Highlight(Target::Index(ix)),
            (ListPopup::Open { .. }, None) => return,
        };
        self.apply(input, window, cx);
    }
}

impl ListOwner for SelectState {
    fn surface(&self) -> &ListSurface {
        &self.surface
    }

    fn surface_mut(&mut self) -> &mut ListSurface {
        &mut self.surface
    }

    fn rows(&self) -> Vec<(usize, &SelectItem)> {
        self.items.iter().enumerate().collect()
    }

    fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Runs `input` through the list's transition table and applies the result: focus moves into the list as it
    /// opens and back to the trigger as it closes (unless it already went elsewhere, as on a press outside).
    fn apply(&mut self, input: ListInput, window: &mut Window, cx: &mut Context<Self>) {
        let enabled: Vec<bool> = self.items.iter().map(|item| !item.disabled).collect();
        let (popup, commit) = transition(self.surface.popup(), input, self.selected, &enabled);
        match (self.surface.popup().is_open(), popup.is_open()) {
            (false, true) => self.list_focus.focus(window, cx),
            (true, false) => {
                self.type_ahead = TypeAhead::Idle;
                if self.list_focus.is_focused(window) {
                    self.focus_handle.focus(window, cx);
                }
            }
            (false, false) | (true, true) => {}
        }
        self.surface.set(popup, cx);
        if let Some(ix) = commit.filter(|&ix| self.selected != Some(ix)) {
            self.selected = Some(ix);
            cx.emit(SelectEvent::Change(ix));
        }
        cx.notify();
    }
}

impl Focusable for SelectState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<SelectEvent> for SelectState {}

/// The select element: a trigger showing the chosen option (or the placeholder) and the list it opens.
///
/// | Input | Closed | Open |
/// |---|---|---|
/// | Down, Alt+Down, Enter, Space | opens on the chosen option | Down: next option; Enter, Space: choose, close |
/// | Up | opens on the first option | previous option |
/// | Home, End | opens on the first, last option | first, last option |
/// | Page Up, Page Down | — | ten options up, down |
/// | Letters | opens on the next match | next match (type-ahead) |
/// | Escape | — | closes, nothing chosen |
/// | Tab, Alt+Up | — | chooses, closes (Tab then moves focus on) |
/// | Click or tap: trigger, option, outside | opens | closes; chooses and closes; closes |
#[derive(IntoElement)]
pub struct Select {
    id: ElementId,
    state: Entity<SelectState>,
    label: Option<SharedString>,
    placeholder: Option<SharedString>,
    accessibility_id: Option<SharedString>,
    size: ControlSize,
    disabled: bool,
    style: StyleRefinement,
}

impl Select {
    pub fn new(id: impl Into<ElementId>, state: &Entity<SelectState>) -> Self {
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

    /// The name screen readers give the select and its list.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Shown, and read as the value, while nothing is chosen.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// The id screen-reader tooling sees: the select is `<id>`, its list `<id>-listbox`, options `<id>-option-<n>`.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// A disabled select does not open, is skipped by Tab and reads as disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Styles the select's outer box.
impl Styled for Select {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn apply(state: &Entity<SelectState>, input: ListInput, window: &mut Window, cx: &mut App) {
    state.update(cx, |state, cx| state.apply(input, window, cx));
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state;
        let read = state.read(cx);
        let (open, focus_handle) = (read.is_open(), read.focus_handle.clone());
        let title = read
            .selected
            .and_then(|ix| read.items.get(ix))
            .map(|item| item.label.clone());
        let value = title.clone().or(self.placeholder.clone());
        let disabled = self.disabled;
        let look = ListLook {
            label: self.label.clone(),
            accessibility_id: self.accessibility_id.clone(),
            size: self.size,
            disabled,
            opens_on: Target::Selected,
            list_focus: Some(read.list_focus.clone()),
        };
        let lit = (open || focus_handle.is_focused(window)) && !disabled;
        let visual = trigger_box(&look, lit, value.clone(), title.is_none(), cx);
        let popup = anchored_list(&state, visual, look, &focus_handle, window, cx);

        let root = SelectRoot::new("root")
            .open(open)
            .disabled(disabled)
            .focus_handle(&focus_handle)
            .content_focus_handle(&state.read(cx).list_focus)
            .when_some(self.label, |this, label| this.accessibility_label(label))
            .when_some(value, |this, value| this.accessibility_value(value))
            .when_some(self.accessibility_id, |this, id| this.accessibility_id(id))
            .on_open_change({
                let state = state.clone();
                move |open, window, cx| {
                    let input = match open {
                        true => ListInput::Open(Target::Selected),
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

        // Keys the root leaves to the widget. Home and End open the list (APG); Page Up and Page Down only move in
        // an open one. `open` is the state this frame was drawn in, before the key.
        let on_key = |target: Target, opens: bool| {
            let state = state.clone();
            move |window: &mut Window, cx: &mut App| {
                let input = match (open, opens && !disabled) {
                    (true, _) => ListInput::Highlight(target),
                    (false, true) => ListInput::Open(target),
                    (false, false) => return,
                };
                apply(&state, input, window, cx);
            }
        };
        let (first, last) = (on_key(Target::First, true), on_key(Target::Last, true));
        let (page_up, page_down) = (
            on_key(Target::PageUp, false),
            on_key(Target::PageDown, false),
        );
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
                // The root opens a closed list on Up and Down (on the chosen option) and lets them through: Up
                // then moves to the first option (APG), Down stays.
                let state = state.clone();
                let target = if open {
                    Target::Previous
                } else {
                    Target::First
                };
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
            .on_action(move |_: &SelectFirst, window, cx| first(window, cx))
            .on_action(move |_: &SelectLast, window, cx| last(window, cx))
            .on_action(move |_: &SelectPageUp, window, cx| page_up(window, cx))
            .on_action(move |_: &SelectPageDown, window, cx| page_down(window, cx))
            .on_action(move |_: &SelectAndTab, window, cx| tab_next(window, cx))
            .on_action(move |_: &SelectAndTabPrev, window, cx| tab_prev(window, cx))
            .when(!disabled, |this| {
                let state = state.clone();
                this.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if let Some(text) = typed_text(&event.keystroke) {
                        cx.stop_propagation();
                        state.update(cx, |state, cx| state.type_letter(text, window, cx));
                    }
                })
            })
            .child(root)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests;
