// Ported from longbridge/gpui-kit crates/base/src/radio.rs and radio_group.rs @ 57db94a. Copyright 2024 - 2026
// Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Dropped: `RadioStyles` (`TogglePart` styles refine the indicator), the test-support observation, and the group's
// thread-local registry with its layout-time scope element: the group takes its radios as values (`RadioGroup::radio`)
// so it knows them in order while rendering, which also drops radios nested in wrapper elements and the second frame
// the registry needed to settle the tab stop. Added: themed circle and dot, touch-target hit area, a group label, the
// set position given by the group. From crates/component/src/radio.rs @ 57db94a: the group's `selected_index`,
// `on_change` and `disabled`, and the horizontal row mirrored in right to left (`flex_row_dir`).

//! Radios and the radio group: one Tab stop, arrows move and select, the app owns the selection.

use std::rc::Rc;

use gpui::{
    App, Axis, ClickEvent, Div, ElementId, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, KeyboardClickEvent, ParentElement as _, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, Toggled, Window, accesskit, div,
    prelude::FluentBuilder as _,
};

use crate::{
    ActiveTheme as _, LayoutDirection, StyledExt as _,
    a11y_disabled::A11yDisabledExt as _,
    toggle_control::{
        ActivateHandler, ToggleCore, TogglePart, check_progress, ink, toggle_builders,
    },
};

type ChangeHandler = Rc<dyn Fn(bool, &ClickEvent, &mut Window, &mut App)>;
type GroupChangeHandler = Rc<dyn Fn(usize, &ClickEvent, &mut Window, &mut App)>;

/// Who says which radio of a group is checked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Selection {
    /// Each radio's own `checked`.
    #[default]
    PerRadio,
    /// The group's `selected_index`: this radio, or none.
    Group(Option<usize>),
}

/// A radio: focus, Space and Enter, pointer and touch activation, accessibility and its themed look.
///
/// Selection is the app's: activating an unchecked radio calls [`Radio::on_change`] with `true`; a checked radio
/// cannot uncheck itself. Put radios in a [`RadioGroup`] for the group's keyboard contract.
#[derive(IntoElement)]
pub struct Radio {
    core: ToggleCore,
    checked: bool,
    on_change: Option<ChangeHandler>,
    /// This radio's position from 1 and its group's size, for "2 of 5".
    set_position: Option<(usize, usize)>,
}

toggle_builders!(Radio);

impl Radio {
    /// An unchecked radio.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            core: ToggleCore::new(id),
            checked: false,
            on_change: None,
            set_position: None,
        }
    }

    /// Sets whether this radio is the selected one.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Handles a request to select this radio (the callback receives `true`).
    pub fn on_change(
        mut self,
        handler: impl Fn(bool, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Sets this radio's position, from 1, and its group's size. A [`RadioGroup`] sets them for its radios.
    pub fn set_position(mut self, position: usize, size: usize) -> Self {
        self.set_position = Some((position, size));
        self
    }
}

impl RenderOnce for Radio {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let toggled = if self.checked {
            Toggled::True
        } else {
            Toggled::False
        };
        let look = self.core.look(toggled, window, cx);
        let shown = check_progress(&self.core.id, self.checked, &look, window, cx);
        let theme = cx.theme();
        let (colors, t, border, radius) = (
            theme.colors,
            theme.size.toggle(self.core.size),
            theme.size.border_width,
            theme.radius.full,
        );
        let (checked, disabled) = (self.checked, self.core.disabled);
        let ink = ink(disabled, &colors);
        let mark = match &self.core.slot {
            Some(slot) => div().id("mark").child(slot(toggled)),
            None => div()
                .id("mark")
                .debug_selector(|| "radio-mark".into())
                .size(t.mark)
                .rounded(radius)
                .bg(ink),
        };
        let indicator = div()
            .id("indicator")
            .debug_selector(|| "radio-indicator".into())
            .size(t.indicator)
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius)
            .border(border)
            .border_color(ink)
            // The dot fades in and out on the check motion.
            .when(shown > 0., |this| {
                this.child(look.part(TogglePart::Mark, mark.opacity(shown)))
            });

        // A checked radio takes no activation: it cannot uncheck itself.
        let on_activate = (!checked)
            .then_some(self.on_change)
            .flatten()
            .map(|on_change| {
                Rc::new(
                    move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                        on_change(true, event, window, cx)
                    },
                ) as ActivateHandler
            });
        let set_position = self.set_position;
        self.core.render(
            &look,
            toggled,
            indicator,
            on_activate,
            // Screen readers read either toggled or selected: state both.
            move |node| {
                node.role(Role::RadioButton)
                    .aria_selected(checked)
                    .when_some(set_position, |node, (position, size)| {
                        node.aria_position_in_set(position).aria_size_of_set(size)
                    })
            },
            window,
            cx,
        )
    }
}

/// A set of radios with the ARIA radio group pattern's keyboard contract:
///
/// - The group is one Tab stop: Tab enters on the checked radio (the first enabled one when none is) and the next
///   Tab leaves.
/// - Down and Right move to the next enabled radio, Up and Left to the previous, on either axis, wrapping at both
///   ends; right to left swaps Left and Right. Moving selects: the radio's `on_change(true)` runs.
/// - Space selects the focused radio. Disabled radios are skipped.
///
/// The group sets each radio's tab order, focus handle (unless the radio has its own) and set position.
#[derive(IntoElement)]
pub struct RadioGroup {
    id: ElementId,
    base: Stateful<Div>,
    style: StyleRefinement,
    axis: Axis,
    accessibility_label: Option<SharedString>,
    radios: Vec<Radio>,
    selection: Selection,
    on_change: Option<GroupChangeHandler>,
    disabled: bool,
    invalid: bool,
    required: bool,
}

impl RadioGroup {
    /// An empty vertical group.
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            style: StyleRefinement::default(),
            axis: Axis::Vertical,
            accessibility_label: None,
            radios: Vec::new(),
            selection: Selection::PerRadio,
            on_change: None,
            disabled: false,
            invalid: false,
            required: false,
        }
    }

    /// Marks the group's selection invalid; screen readers hear it on the group.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Marks the group as one the user must pick from; screen readers hear it on the group.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Checks the radio at `index` (none for `None`), overriding each radio's own `checked`.
    pub fn selected_index(mut self, index: Option<usize>) -> Self {
        self.selection = Selection::Group(index);
        self
    }

    /// Handles a request to select the radio at an index, after that radio's own `on_change`.
    pub fn on_change(
        mut self,
        handler: impl Fn(usize, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Disables every radio and marks the group disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the axis screen readers hear and the radios are laid out on. The arrows work the same on both.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Sets the group's name screen readers read.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Adds a radio.
    pub fn radio(mut self, radio: Radio) -> Self {
        self.radios.push(radio);
        self
    }

    /// Adds radios.
    pub fn radios(mut self, radios: impl IntoIterator<Item = Radio>) -> Self {
        self.radios.extend(radios);
        self
    }
}

/// A move between a group's radios.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Next,
    Previous,
}

/// Arrow → move, left to right. Right to left swaps the horizontal rows' moves. Add a key with a row.
const ARROWS: [(&str, Step, bool); 4] = [
    // (key, move, horizontal: mirrored in right to left)
    ("down", Step::Next, false),
    ("up", Step::Previous, false),
    ("right", Step::Next, true),
    ("left", Step::Previous, true),
];

/// The move `key` makes, if any.
fn arrow_step(key: &str, rtl: bool) -> Option<Step> {
    let (_, step, horizontal) = ARROWS.iter().find(|(arrow, _, _)| *arrow == key)?;
    Some(match (rtl && *horizontal, step) {
        (false, step) => *step,
        (true, Step::Next) => Step::Previous,
        (true, Step::Previous) => Step::Next,
    })
}

/// One radio as the group's keyboard sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Slot {
    disabled: bool,
    checked: bool,
    focused: bool,
}

/// The group's single Tab stop: the focused enabled radio, else the checked one, else the first enabled one.
fn tab_stop(slots: &[Slot]) -> Option<usize> {
    let enabled =
        |pick: fn(&Slot) -> bool| slots.iter().position(|slot| !slot.disabled && pick(slot));
    enabled(|slot| slot.focused)
        .or_else(|| enabled(|slot| slot.checked))
        .or_else(|| enabled(|_| true))
}

/// The enabled radio `step` moves to from `current`, wrapping.
fn step_target(slots: &[Slot], current: usize, step: Step) -> Option<usize> {
    let enabled: Vec<usize> = (0..slots.len()).filter(|&ix| !slots[ix].disabled).collect();
    match step {
        Step::Next => enabled
            .iter()
            .copied()
            .find(|&ix| ix > current)
            .or(enabled.first().copied()),
        Step::Previous => enabled
            .iter()
            .rev()
            .copied()
            .find(|&ix| ix < current)
            .or(enabled.last().copied()),
    }
}

/// What the group's key handler needs of each radio.
struct Entry {
    slot: Slot,
    focus_handle: FocusHandle,
    on_change: Option<ChangeHandler>,
}

fn handle_key_down(entries: &[Entry], event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
    if event.keystroke.modifiers.modified() || window.default_prevented() {
        return;
    }
    let rtl = LayoutDirection::global(cx).is_rtl();
    let Some(step) = arrow_step(&event.keystroke.key, rtl) else {
        return;
    };
    let Some(current) = entries
        .iter()
        .position(|entry| entry.focus_handle.is_focused(window))
    else {
        return;
    };
    let slots: Vec<Slot> = entries.iter().map(|entry| entry.slot).collect();
    let Some(target) = step_target(&slots, current, step) else {
        return;
    };
    let entry = &entries[target];
    cx.stop_propagation();
    window.prevent_default();
    window.focus(&entry.focus_handle, cx);
    // Selection follows focus in a radio group.
    if let (false, Some(on_change)) = (entry.slot.checked, &entry.on_change) {
        let event = ClickEvent::Keyboard(KeyboardClickEvent::default());
        on_change(true, &event, window, cx);
    }
}

impl Styled for RadioGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl InteractiveElement for RadioGroup {
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for RadioGroup {}

impl RenderOnce for RadioGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = self.radios.len();
        let handles = window.use_keyed_state(self.id.clone(), cx, |_, _| Vec::<FocusHandle>::new());
        let handles = handles.update(cx, |handles, cx| {
            while handles.len() < count {
                handles.push(cx.focus_handle());
            }
            handles.clone()
        });

        let (selection, group_disabled) = (self.selection, self.disabled);
        let group_change = self.on_change.clone();
        let radios: Vec<Radio> = self
            .radios
            .into_iter()
            .enumerate()
            .map(|(ix, mut radio)| {
                if let Selection::Group(selected) = selection {
                    radio.checked = selected == Some(ix);
                }
                radio.core.disabled |= group_disabled;
                if let Some(group_change) = group_change.clone() {
                    let own = radio.on_change.take();
                    radio.on_change = Some(Rc::new(move |checked, event, window, cx| {
                        if let Some(own) = &own {
                            own(checked, event, window, cx);
                        }
                        group_change(ix, event, window, cx);
                    }));
                }
                radio
            })
            .collect();
        let entries: Vec<Entry> = radios
            .iter()
            .zip(&handles)
            .map(|(radio, handle)| {
                let focus_handle = radio.core.focus_handle.clone().unwrap_or(handle.clone());
                Entry {
                    slot: Slot {
                        disabled: radio.core.disabled,
                        checked: radio.checked,
                        focused: focus_handle.is_focused(window),
                    },
                    focus_handle,
                    on_change: radio.on_change.clone(),
                }
            })
            .collect();
        let slots: Vec<Slot> = entries.iter().map(|entry| entry.slot).collect();
        let stop = tab_stop(&slots);
        let radios = radios
            .into_iter()
            .zip(&entries)
            .enumerate()
            .map(|(ix, (mut radio, entry))| {
                radio.core.focus_handle = Some(entry.focus_handle.clone());
                radio.core.tab_index = 0;
                radio.core.tab_stop = stop == Some(ix);
                radio.set_position(ix + 1, count)
            })
            .collect::<Vec<_>>();

        let entries = Rc::new(entries);
        let gap = cx.theme().size.control(crate::ControlSize::Medium).gap;
        let rtl = LayoutDirection::global(cx).is_rtl();
        self.base
            .flex()
            .when(self.axis == Axis::Vertical, |this| this.flex_col())
            // A horizontal group starts on the start edge: the right in right to left, as its arrows do.
            .when(self.axis == Axis::Horizontal && rtl, |this| {
                this.flex_row_reverse()
            })
            .gap(gap)
            .role(Role::RadioGroup)
            .aria_invalid(self.invalid)
            .aria_required(self.required)
            .aria_orientation(match self.axis {
                Axis::Horizontal => accesskit::Orientation::Horizontal,
                Axis::Vertical => accesskit::Orientation::Vertical,
            })
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .on_key_down(move |event, window, cx| handle_key_down(&entries, event, window, cx))
            .children(radios)
            .refine_style(&self.style)
            .a11y_disabled(group_disabled)
    }
}

#[cfg(test)]
mod tests;
