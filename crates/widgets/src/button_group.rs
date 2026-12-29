// Ported from androidx/androidx compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ButtonGroup.kt
// @ 5086ec67fb0ed9263046241f1efff502af9cf5ba (material3 1.5): the pressed item's growth and its neighbours' give
// (`ButtonGroupMeasurePolicy.measure`), `ButtonGroupDefaults.ExpandedRatio`, the release that waits for 0.75 of the
// growth (`EnlargeOnPressNode`), and the connected shapes (`ButtonGroupDefaults.connected*ButtonShapes`), with the
// numbers of tokens/StandardButtonGroupSmallTokens.kt and tokens/ConnectedButtonGroupSmallTokens.kt. Copyright 2024
// The Android Open Source Project. Apache-2.0, see third_party/androidx/LICENSE.
//
// Dropped: the overflow menu (`overflowIndicator`, `ButtonGroupMenuState`), weights, vertical groups, per-item
// compression limits (every item gives up at most its content padding) and several items growing at once (one press
// at a time). Added: selection as one value and the keyboard of React Aria's `ToggleButtonGroup` (reference, see
// third_party/react-aria): a toolbar, or a radio group when one item is chosen, one Tab stop, arrows move focus.

//! A button group (Material 3 Expressive): buttons in a row that grow while pressed, or joined into one connected
//! control, as plain actions or single or multiple select toggles. See docs/widgets-button-group.md.

use std::rc::Rc;

use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, accesskit, div, prelude::FluentBuilder as _, px,
};
use parallax_motion::{Motion, Transition};

use crate::{
    ActiveTheme as _, Button, ButtonPart, ButtonVariant, ControlSize, Customize, LayoutDirection,
    MotionTokens, RoleOverride, SegmentItem, State, StateStyle, StyleSheet, StyledExt as _,
    measure::measure,
    roving::{self, Arrows, Slot},
};

type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// How much of its width a pressed item grows by, taken from its neighbours (`ButtonGroupDefaults.ExpandedRatio`).
const EXPANDED_RATIO: f32 = 0.15;

/// How far the growth gets before a released press settles back (`EnlargeOnPressNode`'s `waitUntil`).
const RELEASE_AT: f32 = 0.75;

/// A connected group's inner corner at rest and pressed (`ConnectedButtonGroupSmallTokens.InnerCornerCornerSize`,
/// `PressedInnerCornerCornerSize`); outer edges and the selected item are fully round.
const INNER_CORNER: Pixels = px(8.);
const INNER_CORNER_PRESSED: Pixels = px(4.);

/// A button group's pieces, for [`ButtonGroup::part`] and [`ButtonGroup::part_state`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ButtonGroupPart {
    /// The row holding the items: gap, padding.
    Root,
    /// Each item's surface (forwarded to its `ButtonPart::Surface`). It ignores `State::FocusVisible`: the focus
    /// ring is the button root's (`ButtonPart::Root`), styled through `theme.styles.button`.
    Item,
}

/// The two Material 3 Expressive groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ButtonGroupKind {
    /// Buttons apart; a pressed one grows and its neighbours narrow (`ButtonGroup`).
    Standard,
    /// Buttons joined: outer corners round, inner corners small, the selected one fully round
    /// (`ButtonGroupDefaults.connected*ButtonShapes`).
    Connected,
}

impl ButtonGroupKind {
    /// Kind → (gap between items, whether a pressed item grows). Compose's connected samples lay out a plain row.
    fn layout(self) -> (Pixels, bool) {
        match self {
            // StandardButtonGroupSmallTokens.BetweenSpace.
            ButtonGroupKind::Standard => (px(12.), true),
            // ConnectedButtonGroupSmallTokens.BetweenSpace.
            ButtonGroupKind::Connected => (px(2.), false),
        }
    }
}

/// What the items choose: nothing (actions), one, or any number.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ButtonGroupSelection {
    /// Plain actions: a toolbar of buttons.
    None,
    /// One item chosen (or none yet): a radio group; activating the chosen one does nothing.
    Single(Option<usize>),
    /// Any number chosen: a toolbar of toggle buttons.
    Multiple(Vec<usize>),
}

impl ButtonGroupSelection {
    /// Whether item `ix` is chosen.
    fn has(&self, ix: usize) -> bool {
        match self {
            ButtonGroupSelection::None => false,
            ButtonGroupSelection::Single(chosen) => *chosen == Some(ix),
            ButtonGroupSelection::Multiple(chosen) => chosen.contains(&ix),
        }
    }

    /// Selection → (the group's role, an item's role, whether items are toggles). React Aria's `ToggleButtonGroup`.
    fn roles(&self) -> (Role, Role, bool) {
        match self {
            ButtonGroupSelection::None => (Role::Toolbar, Role::Button, false),
            ButtonGroupSelection::Single(_) => (Role::RadioGroup, Role::RadioButton, true),
            ButtonGroupSelection::Multiple(_) => (Role::Toolbar, Role::Button, true),
        }
    }
}

/// Where an item sits in a connected group, which says which of its edges are joined.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Position {
    Only,
    Leading,
    Middle,
    Trailing,
}

/// An item's edge: on the group's outside (fully round) or joined to a neighbour (the inner corner).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    Outer,
    Inner,
}

/// Position → (start edge, end edge). A new position gets its arm here; the match keeps every one answered.
fn edges(position: Position) -> (Edge, Edge) {
    match position {
        Position::Only => (Edge::Outer, Edge::Outer),
        Position::Leading => (Edge::Outer, Edge::Inner),
        Position::Middle => (Edge::Inner, Edge::Inner),
        Position::Trailing => (Edge::Inner, Edge::Outer),
    }
}

fn position(ix: usize, count: usize) -> Position {
    match (ix, count.saturating_sub(1)) {
        (0, 0) => Position::Only,
        (0, _) => Position::Leading,
        (ix, last) if ix == last => Position::Trailing,
        _ => Position::Middle,
    }
}

/// A press on an item, as `EnlargeOnPressNode` animates it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    Idle,
    /// Held: growing toward 1.
    Held(usize),
    /// Released before the growth reached [`RELEASE_AT`]: still growing, so a quick tap shows.
    Releasing(usize),
    /// Settling back to 0.
    Settling(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum PressInput {
    Down(usize),
    Up,
    /// A frame drew with the growth at this value.
    Frame(f32),
}

impl Press {
    /// `state × input → next`. A press while another runs takes over; only a held press releases.
    fn step(self, input: PressInput) -> Press {
        match (self, input) {
            (
                Press::Idle | Press::Held(_) | Press::Releasing(_) | Press::Settling(_),
                PressInput::Down(ix),
            ) => Press::Held(ix),
            (Press::Held(ix), PressInput::Up) => Press::Releasing(ix),
            (Press::Idle | Press::Releasing(_) | Press::Settling(_), PressInput::Up) => self,
            (Press::Releasing(ix), PressInput::Frame(at)) if at > RELEASE_AT => Press::Settling(ix),
            (Press::Settling(_), PressInput::Frame(at)) if at <= 0. => Press::Idle,
            (
                Press::Idle | Press::Held(_) | Press::Releasing(_) | Press::Settling(_),
                PressInput::Frame(_),
            ) => self,
        }
    }

    /// Whether the press steps on frames, so the group asks for them even when the growth stands still: a release
    /// waiting for [`RELEASE_AT`], a settle waiting for rest. Held or idle, nothing changes until an input.
    fn needs_frames(self) -> bool {
        match self {
            Press::Releasing(_) | Press::Settling(_) => true,
            Press::Idle | Press::Held(_) => false,
        }
    }

    /// Where the growth heads.
    fn target(self) -> f32 {
        match self {
            Press::Held(_) | Press::Releasing(_) => 1.,
            Press::Idle | Press::Settling(_) => 0.,
        }
    }

    /// The item growing, if any.
    fn item(self) -> Option<usize> {
        match self {
            Press::Idle => None,
            Press::Held(ix) | Press::Releasing(ix) | Press::Settling(ix) => Some(ix),
        }
    }
}

/// `ButtonGroupMeasurePolicy.measure`'s widths: item `pressed` grows by `progress` of [`EXPANDED_RATIO`] of its
/// width (half on each side for a middle item), each neighbour giving up as much, never more than `limit` (its
/// content padding) or its own width.
fn grown(widths: &[f32], pressed: usize, progress: f32, limit: f32) -> Vec<f32> {
    let mut widths = widths.to_vec();
    let last = widths.len().saturating_sub(1);
    if widths.len() < 2 || pressed > last || progress == 0. {
        return widths;
    }
    let growth = match pressed {
        0 => {
            let target = (progress * (EXPANDED_RATIO * widths[0]).min(limit)).round();
            let right = target.min(widths[1]);
            widths[1] -= right;
            right
        }
        ix if ix == last => {
            let target = (progress * (EXPANDED_RATIO * widths[ix]).min(limit)).round();
            let left = target.min(widths[ix - 1]);
            widths[ix - 1] -= left;
            left
        }
        ix => {
            let growth = (progress * (EXPANDED_RATIO * widths[ix] / 2.).min(limit)).round();
            let (left, right) = (growth.min(widths[ix - 1]), growth.min(widths[ix + 1]));
            widths[ix - 1] -= left;
            widths[ix + 1] -= right;
            left + right
        }
    };
    widths[pressed] += growth;
    widths
}

/// Per-group state kept across frames: the press, each item's growth, and the items' widths at rest.
struct GroupState {
    press: Press,
    growth: Vec<Motion<f32>>,
    natural: Vec<f32>,
}

impl GroupState {
    /// Steps the press, moving the growth when its target changed. An item another press took over from settles by
    /// itself while the new one grows.
    fn feed(&mut self, input: PressInput, transition: &Transition) {
        let before = self.press;
        self.press = self.press.step(input);
        let (left, now) = (before.item(), self.press.item());
        let changed = [
            (left != now).then_some((left, 0.)),
            (left != now || before.target() != self.press.target())
                .then_some((now, self.press.target())),
        ];
        for (item, target) in changed.into_iter().flatten() {
            if let Some(growth) = item.and_then(|ix| self.growth.get_mut(ix)) {
                growth.to(target, transition.clone());
            }
        }
    }

    /// Whether no item is grown, so the widths laid out are the items' own.
    fn at_rest(&self) -> bool {
        self.press == Press::Idle && self.growth.iter().all(|growth| growth.value() <= 0.)
    }
}

/// A mouse listener feeding `input` to the group's press (any event type: down, up, up outside).
fn feeder<E>(
    state: &gpui::Entity<GroupState>,
    transition: &Transition,
    input: PressInput,
) -> impl Fn(&E, &mut Window, &mut App) + 'static {
    let (state, transition) = (state.clone(), transition.clone());
    move |_, window, cx| {
        state.update(cx, |state, _| state.feed(input, &transition));
        window.refresh();
    }
}

/// The transitions a button group runs; defaults from `theme.motion`. Change them with [`ButtonGroup::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct ButtonGroupMotion {
    /// A pressed item growing and settling back (`theme.motion.fast_spatial`, Compose's `FastSpatial`).
    pub press: Transition,
}

impl ButtonGroupMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            press: motion.fast_spatial.clone(),
        }
    }

    /// The pressed item's growth.
    pub fn press(mut self, transition: impl Into<Transition>) -> Self {
        self.press = transition.into();
        self
    }
}

/// A button group: [`Button`]s in a row, [`ButtonGroupKind::Standard`] (apart, a pressed one growing into its
/// neighbours) or [`ButtonGroupKind::Connected`] (joined). Items are actions or toggles ([`ButtonGroupSelection`]);
/// the selection is the app's, changed in [`ButtonGroup::on_select`].
///
/// Keyboard (React Aria's `ToggleButtonGroup`): one Tab stop, Left and Right (mirrored right to left), Home and End
/// move focus; Enter and Space activate. Screen readers hear a toolbar, or a radio group for a single choice. Each
/// item's node id is `<id>-<index>`.
#[derive(IntoElement)]
pub struct ButtonGroup {
    id: SharedString,
    style: StyleRefinement,
    parts: StyleSheet<ButtonGroupPart>,
    motion: Option<Customize<ButtonGroupMotion>>,
    kind: ButtonGroupKind,
    selection: ButtonGroupSelection,
    items: Vec<SegmentItem>,
    variant: ButtonVariant,
    size: ControlSize,
    accessibility_label: Option<SharedString>,
    on_select: Option<SelectHandler>,
}

impl ButtonGroup {
    /// An empty standard group of secondary, medium actions.
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
            kind: ButtonGroupKind::Standard,
            selection: ButtonGroupSelection::None,
            items: Vec::new(),
            variant: ButtonVariant::Secondary,
            size: ControlSize::Medium,
            accessibility_label: None,
            on_select: None,
        }
    }

    /// Standard or connected.
    pub fn kind(mut self, kind: ButtonGroupKind) -> Self {
        self.kind = kind;
        self
    }

    /// What the items choose, and which are chosen.
    pub fn selection(mut self, selection: ButtonGroupSelection) -> Self {
        self.selection = selection;
        self
    }

    /// Adds an item: a [`SegmentItem`], the item a [`SegmentedControl`](crate::SegmentedControl) takes too.
    pub fn item(mut self, item: SegmentItem) -> Self {
        self.items.push(item);
        self
    }

    /// Adds items.
    pub fn items(mut self, items: impl IntoIterator<Item = SegmentItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Every item's variant (a chosen item shows the variant's selected look).
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Every item's size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// The group's name screen readers read.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Handles an item's activation (its index): run the action, choose it (single) or flip it (multiple). A single
    /// choice's chosen item does not call it.
    pub fn on_select(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

crate::state_style::stylable!(
    ButtonGroup,
    ButtonGroupPart,
    parts,
    "Refines `part` in `state`; `Item` takes the button surface's states (`Hovered`, `Pressed`, `Selected`, `Disabled`), not `FocusVisible`.",
    ButtonGroupMotion,
    motion,
    "Changes the transitions, starting from the theme's.",
);

impl Styled for ButtonGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ButtonGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let parts = theme.styles.button_group.then(&self.parts);
        let (outer, shape) = (
            theme.radius.group.unwrap_or(theme.radius.full),
            theme.radius.shape,
        );
        let limit = theme.size.control(self.size).padding_x.as_f32();
        let motion = ButtonGroupMotion::from_theme(&theme.motion);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let reduce_motion = theme.motion.reduce_motion;
        let rtl = LayoutDirection::global(cx).is_rtl();
        let (gap, grows) = self.kind.layout();
        let (group_role, item_role, toggles) = self.selection.roles();
        // A single choice's chosen item asks nothing: choosing it again changes nothing.
        let single = matches!(self.selection, ButtonGroupSelection::Single(_));

        let count = self.items.len();
        let disabled: Vec<bool> = self.items.iter().map(|item| item.disabled).collect();
        let pressable: Vec<bool> = disabled.iter().map(|d| grows && !d).collect();
        let handles = roving::focus_handles(
            SharedString::from(format!("{}-items", self.id)),
            count,
            window,
            cx,
        );
        let slots: Vec<Slot> = (0..count)
            .map(|ix| Slot {
                disabled: disabled[ix],
                selected: self.selection.has(ix),
                focused: handles[ix].is_focused(window),
            })
            .collect();
        let stop = roving::tab_stop(&slots);

        let state = window.use_keyed_state(
            SharedString::from(format!("{}-state", self.id)),
            cx,
            |_, _| GroupState {
                press: Press::Idle,
                growth: Vec::new(),
                natural: Vec::new(),
            },
        );
        let widths = state.update(cx, |state, cx| {
            state.growth.resize_with(count, || {
                Motion::new(0.)
                    .with_reduce_motion(reduce_motion)
                    .keeping_speed()
            });
            // A held item that stopped being pressable (disabled, removed) never sees its mouse up: release it here.
            if matches!(state.press, Press::Held(ix) if pressable.get(ix) != Some(&true)) {
                state.feed(PressInput::Up, &motion.press);
            }
            let at = state
                .press
                .item()
                .and_then(|ix| state.growth.get(ix))
                .map_or(0., Motion::value);
            state.feed(PressInput::Frame(at), &motion.press);
            let progress: Vec<f32> = state
                .growth
                .iter_mut()
                .map(|growth| growth.sample(window, cx))
                .collect();
            state.natural.resize(count, 0.);
            // A moving growth asks for its own frames.
            if state.press.needs_frames() && !state.growth.iter().any(Motion::is_animating) {
                window.request_animation_frame();
            }
            let grown_now = grows && !state.at_rest() && state.natural.iter().all(|w| *w > 0.);
            grown_now.then(|| {
                progress
                    .iter()
                    .enumerate()
                    .filter(|(_, progress)| **progress > 0.)
                    .fold(state.natural.clone(), |widths, (ix, progress)| {
                        grown(&widths, ix, *progress, limit)
                    })
            })
        });

        // A connected item's corners: its outer edges `outer`, its inner ones `inner`, start and end mirrored right to
        // left.
        let corners = |position: Position, inner: Pixels| {
            let (start, end) = edges(position);
            let size = |edge| match edge {
                Edge::Outer => outer,
                Edge::Inner => inner,
            };
            let (left, right) = match rtl {
                false => (size(start), size(end)),
                true => (size(end), size(start)),
            };
            move |s: StateStyle| {
                s.rounded_tl(left)
                    .rounded_bl(left)
                    .rounded_tr(right)
                    .rounded_br(right)
            }
        };
        let forwarded = parts.forward(ButtonGroupPart::Item, ButtonPart::Surface);
        let on_select = self.on_select;
        let items: Vec<AnyElement> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(ix, item)| {
                let chosen = self.selection.has(ix);
                let id: SharedString = format!("{}-{ix}", self.id).into();
                let defaults = match self.kind {
                    ButtonGroupKind::Standard => StyleSheet::default(),
                    ButtonGroupKind::Connected => {
                        let at = position(ix, count);
                        StyleSheet::default()
                            .part(ButtonPart::Surface, corners(at, INNER_CORNER))
                            .part_state(
                                ButtonPart::Surface,
                                State::Pressed,
                                corners(at, INNER_CORNER_PRESSED),
                            )
                            .part_state(ButtonPart::Surface, State::Selected, move |s| {
                                s.corners(outer, shape)
                            })
                    }
                };
                let button = Button::new(id.clone())
                    // It grows under a press, its neighbours making room.
                    .firm()
                    .accessibility_id(id)
                    .variant(self.variant)
                    .size(self.size)
                    .disabled(item.disabled)
                    .role(RoleOverride::Role(item_role))
                    .accessibility_label(item.label.clone())
                    .when_some(item.icon, |b, icon| b.icon(icon))
                    // The item's own content replaces its label text; the label stays its name.
                    .map(|b| match item.content {
                        Some(content) => b.child(content),
                        None => b.label(item.label),
                    })
                    .map(|b| match toggles {
                        true => b.toggled(chosen),
                        false => b,
                    })
                    .track_focus(&handles[ix])
                    .tab_stop(stop == Some(ix))
                    .keyboard_item(false)
                    .flex_grow(1.)
                    .parts(defaults.then(&forwarded))
                    .when(!(chosen && single), |b| {
                        b.when_some(on_select.clone(), |b, on_select| {
                            b.on_click(move |_, window, cx| on_select(ix, window, cx))
                        })
                    })
                    .when(pressable[ix], |b| {
                        let transition = &motion.press;
                        b.on_mouse_down(
                            MouseButton::Left,
                            feeder(&state, transition, PressInput::Down(ix)),
                        )
                        .on_mouse_up(
                            MouseButton::Left,
                            feeder(&state, transition, PressInput::Up),
                        )
                        .on_mouse_up_out(
                            MouseButton::Left,
                            feeder(&state, transition, PressInput::Up),
                        )
                    });
                let record = {
                    let state = state.clone();
                    move |bounds: gpui::Bounds<Pixels>, _: &mut Window, cx: &mut App| {
                        let width = bounds.size.width.as_f32();
                        state.update(cx, |state, _| {
                            let resting = state.at_rest();
                            let changed = state.natural.get(ix) != Some(&width);
                            if resting && changed && ix < state.natural.len() {
                                state.natural[ix] = width;
                            }
                            resting && changed
                        })
                    }
                };
                div()
                    .relative()
                    .flex()
                    .flex_none()
                    .when_some(widths.as_ref().and_then(|w| w.get(ix)), |this, &width| {
                        this.w(px(width))
                    })
                    .child(button)
                    .child(measure(record))
                    .into_any_element()
            })
            .collect();

        let key_handler = move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
            roving::move_focus(event, Arrows::Horizontal, &handles, &disabled, window, cx);
        };
        div()
            .id(SharedString::from(format!("{}-group", self.id)))
            .accessibility_id(self.id.clone())
            .role(group_role)
            .aria_orientation(accesskit::Orientation::Horizontal)
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .flex()
            .items_center()
            .gap(gap)
            .when(rtl, |this| this.flex_row_reverse())
            .on_key_down(key_handler)
            .children(items)
            .refine_style(&parts.resolve(ButtonGroupPart::Root, &[]))
            .refine_style(&self.style)
    }
}

pub mod elastic; // the generic one: the owner's baseline, every number a derived field

#[cfg(test)]
mod tests;
