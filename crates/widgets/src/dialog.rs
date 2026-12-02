// Ported from longbridge/gpui-kit crates/base/src/dialog.rs, alert_dialog.rs and sheet.rs @ 57db94a. Copyright 2024 -
// 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Also ports the dialog and sheet stack of crates/component/src/root.rs (`WindowState::open_dialog`, `close_dialog`,
// `open_sheet_at`, `schedule_initial_focus`, removal after the exit transition) as the `Modals` root plugin.
// Changed: one `Dialog` builder for all three: `AlertDialog` is `DialogKind::Alert` (its role and "the scrim does not
// close it" are a row of one table) and a sheet is a dialog presented at a window edge (`Presentation::Sheet`), so
// focus, Escape, scrim and close order live once; the open state is the plugin's stack, not a `DialogHandle` or an
// `open` flag; the look comes from the theme (scrim material, surface, border, radius, shadow, padding).
// Added: open and close animated with parallax-motion (fade, sheets slide), a bottom sheet dragged down by touch or
// mouse settles by Flutter's `BottomSheet` rule (below), focus returns where it was.
//
// The bottom sheet's drag (`drag_move`, `sheet_drag_end`, `_kMinFlingVelocity`, `_kCloseProgressThreshold`): Ported
// from flutter/flutter packages/flutter/lib/src/material/bottom_sheet.dart @ 3.50.1. Copyright 2014 The Flutter
// Authors. BSD-3-Clause, see third_party/flutter/LICENSE. Kept: `_handleDragUpdate`, `_handleDragEnd`'s decision.
// Dropped: the widget, its animation controller (parallax-motion's `Motion` springs it back or closes it), drag
// handle states, `onDragStart`/`onDragEnd`.
// Dropped: the trigger, backdrop and popup part elements and their macros (a dialog opens from any control's handler;
// the scrim and surface are the theme's), `dismiss_below_y` (a custom title bar's strip), the text selection scopes,
// `DialogClose`'s focus anchor (a close button dispatches `Cancel` from inside the focused dialog).

//! Modal dialogs, alert dialogs and sheets, mounted by [`crate::Root`] above the window's content. See
//! docs/widgets-dialog.md.

use std::{cell::Cell, rc::Rc};

use web_time::Instant;

use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    KeyBinding, MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Render, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, TouchEvent, TouchPhase, WeakEntity,
    WeakFocusHandle, Window, anchored, canvas, deferred, div, point, prelude::FluentBuilder as _,
    px,
};
use parallax_motion::{Motion, Release};

use crate::{
    ActiveTheme as _, ControlSize, Error, FocusTrapElement as _, LayoutDirection, Placement, Root,
    RootPlugin,
    actions::{Cancel, Confirm},
};

const CONTEXT: &str = "Dialog";

/// Deferred paint priority of the bottom dialog; each one above it adds one. Below popups and tooltips, so a menu
/// or tooltip opened from a dialog shows over it.
pub const DIALOG_PRIORITY: usize = 10;

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, Some(CONTEXT)),
        KeyBinding::new("enter", Confirm { secondary: false }, Some(CONTEXT)),
    ]);
    Root::register_plugin(cx, |_, _| Modals::default());
}

/// Which kind of modal: its accessibility role and whether a press on the scrim closes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogKind {
    /// A dialog (`Role::Dialog`); a press on the scrim closes it.
    #[default]
    Dialog,
    /// An alert dialog (`Role::AlertDialog`): asks for a decision, so the scrim does not close it.
    Alert,
}

impl DialogKind {
    /// Kind → (role, scrim press closes). Extend with a row per new kind.
    const fn row(self) -> (Role, bool) {
        match self {
            DialogKind::Dialog => (Role::Dialog, true),
            DialogKind::Alert => (Role::AlertDialog, false),
        }
    }
}

/// Where the surface shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Presentation {
    /// Centred in the window, fading in.
    #[default]
    Center,
    /// Along a window edge, sliding in from it. `Left` and `Right` mean start and end: mirrored in right-to-left
    /// layout. A `Bottom` sheet has a drag handle: dragged down, it closes.
    Sheet(Placement),
}

/// Why a dialog closed, as `on_close` hears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseReason {
    /// Escape, or a control that dispatched [`Cancel`].
    Cancel,
    /// Enter, or a control that dispatched [`Confirm`].
    Confirm,
    /// A press on the scrim.
    ScrimPress,
    /// A bottom sheet dragged or flung down.
    Drag,
}

type Decision = Rc<dyn Fn(&mut Window, &mut App) -> bool>;
type Closed = Rc<dyn Fn(CloseReason, &mut Window, &mut App)>;

/// What a dialog shows and how it answers, built by the closure given to [`Modals::open`] on every render.
pub struct Dialog {
    kind: DialogKind,
    presentation: Presentation,
    title: Option<SharedString>,
    description: Option<SharedString>,
    accessibility_id: Option<SharedString>,
    close_on_escape: bool,
    children: Vec<AnyElement>,
    footer: Vec<AnyElement>,
    on_ok: Decision,
    on_cancel: Decision,
    on_close: Closed,
}

impl Dialog {
    fn new() -> Self {
        Self {
            kind: DialogKind::Dialog,
            presentation: Presentation::Center,
            title: None,
            description: None,
            accessibility_id: None,
            close_on_escape: true,
            children: Vec::new(),
            footer: Vec::new(),
            on_ok: Rc::new(|_, _| true),
            on_cancel: Rc::new(|_, _| true),
            on_close: Rc::new(|_, _, _| {}),
        }
    }

    /// An alert dialog: `Role::AlertDialog`, and a press on the scrim does not close it.
    pub fn alert(mut self) -> Self {
        self.kind = DialogKind::Alert;
        self
    }

    /// A sheet along `edge` of the window instead of a centred dialog.
    pub fn sheet(mut self, edge: Placement) -> Self {
        self.presentation = Presentation::Sheet(edge);
        self
    }

    /// The heading, and the dialog's accessible name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Text under the title, and the dialog's accessible description.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The identifier accessibility clients and UI tests see for the dialog's node.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    /// Whether Escape closes it (`true` by default).
    pub fn close_on_escape(mut self, value: bool) -> Self {
        self.close_on_escape = value;
        self
    }

    /// Controls along the bottom, end-aligned (Cancel, OK).
    pub fn footer(mut self, element: impl IntoElement) -> Self {
        self.footer.push(element.into_any_element());
        self
    }

    /// Runs on Enter or [`Confirm`]; returning `false` keeps the dialog open.
    pub fn on_ok(mut self, handler: impl Fn(&mut Window, &mut App) -> bool + 'static) -> Self {
        self.on_ok = Rc::new(handler);
        self
    }

    /// Runs on Escape, [`Cancel`], a scrim press or a drag down; returning `false` keeps the dialog open.
    pub fn on_cancel(mut self, handler: impl Fn(&mut Window, &mut App) -> bool + 'static) -> Self {
        self.on_cancel = Rc::new(handler);
        self
    }

    /// Runs once the dialog closes itself (not on [`Modals::close`]), with the reason.
    pub fn on_close(
        mut self,
        handler: impl Fn(CloseReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Rc::new(handler);
        self
    }
}

impl ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

type Builder = Rc<dyn Fn(Dialog, &mut Window, &mut App) -> Dialog>;

/// A layer's lifecycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Opened; focus moves to its first control after its first frame.
    Opening,
    Open,
    /// Fading or sliding out; removed once its reveal reaches zero.
    Closing,
}

/// A bottom sheet's drag in progress: where it began.
#[derive(Clone, Copy, Debug)]
struct Drag {
    start_y: Pixels,
    start_reveal: f32,
}

/// One open (or closing) dialog or sheet.
struct Layer {
    /// Stable for the layer's life: keys its elements and its close requests.
    id: usize,
    focus: FocusHandle,
    previous_focus: Option<WeakFocusHandle>,
    build: Builder,
    stage: Stage,
    /// 0 (gone) to 1 (shown): opacity, and for a sheet how far it has slid in.
    reveal: Motion<f32>,
    /// The surface's size along its sheet axis, as last laid out: how far it slides.
    extent: Rc<Cell<Pixels>>,
    drag: Option<Drag>,
}

/// The window's stack of dialogs and sheets (a [`RootPlugin`], registered by [`crate::init`]). Open one with
/// [`Modals::open`]; the newest is on top and modal.
#[derive(Default)]
pub struct Modals {
    layers: Vec<Layer>,
    next_id: usize,
}

impl Modals {
    fn entity(window: &Window, cx: &App) -> Result<Entity<Self>, Error> {
        Root::read(window, cx)?
            .plugin::<Self>()
            .ok_or(Error::NoRoot)
    }

    /// Opens a dialog on top of the window's stack. `build` runs on every render, so the dialog follows app state.
    /// Focus moves into it (its first control after the first frame) and returns where it was when it closes.
    pub fn open(
        window: &mut Window,
        cx: &mut App,
        build: impl Fn(Dialog, &mut Window, &mut App) -> Dialog + 'static,
    ) -> Result<(), Error> {
        let modals = Self::entity(window, cx)?;
        let previous_focus = window.focused(cx).map(|handle| handle.downgrade());
        let theme = cx.theme();
        let (reduce_motion, open) = (theme.motion.reduce_motion, theme.motion.open.clone());
        modals.update(cx, |modals, cx| {
            let focus = cx.focus_handle().tab_stop(false);
            focus.focus(window, cx);
            let mut reveal = Motion::new(0.).with_reduce_motion(reduce_motion);
            reveal.to(1., open);
            modals.layers.push(Layer {
                id: modals.next_id,
                focus,
                previous_focus,
                build: Rc::new(build),
                stage: Stage::Opening,
                reveal,
                extent: Rc::default(),
                drag: None,
            });
            modals.next_id += 1;
            cx.notify();
        });
        Ok(())
    }

    /// Closes the newest open dialog, without asking its `on_cancel` or telling its `on_close` (the app closed it).
    pub fn close(window: &mut Window, cx: &mut App) -> Result<(), Error> {
        let modals = Self::entity(window, cx)?;
        modals.update(cx, |modals, cx| {
            if let Some(id) = modals.top().map(|layer| layer.id) {
                modals.close_layer(id, window, cx);
            }
        });
        Ok(())
    }

    /// How many dialogs are open (closing ones not counted).
    pub fn open_count(&self) -> usize {
        self.layers
            .iter()
            .filter(|layer| layer.stage != Stage::Closing)
            .count()
    }

    fn top(&self) -> Option<&Layer> {
        self.layers
            .iter()
            .rev()
            .find(|layer| layer.stage != Stage::Closing)
    }

    fn layer_mut(&mut self, id: usize) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|layer| layer.id == id)
    }

    /// Starts the layer's exit and gives focus back. The dialog's `on_close` runs after, from the caller.
    fn close_layer(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        let close = cx.theme().motion.close.clone();
        let Some(layer) = self.layer_mut(id) else {
            return;
        };
        if layer.stage == Stage::Closing {
            return;
        }
        layer.stage = Stage::Closing;
        layer.drag = None;
        layer.reveal.to(0., close);
        let had_focus = layer.focus.contains_focused(window, cx) || window.focused(cx).is_none();
        let previous = layer
            .previous_focus
            .as_ref()
            .and_then(WeakFocusHandle::upgrade);
        if had_focus {
            match previous {
                Some(previous) => previous.focus(window, cx),
                None => window.blur(cx),
            }
        }
        cx.notify();
    }

    /// Asks the dialog's decision, then closes it and tells `on_close`.
    fn request_close(
        modals: &WeakEntity<Self>,
        id: usize,
        reason: CloseReason,
        decide: &Decision,
        closed: &Closed,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        if !decide(window, cx) {
            return false;
        }
        _ = modals.update(cx, |modals, cx| modals.close_layer(id, window, cx));
        closed(reason, window, cx);
        true
    }

    /// Moves focus from a new dialog's container to its first control, after its first frame (component's
    /// `schedule_initial_focus`). A control the app focused meanwhile keeps focus.
    fn focus_first_control(container: FocusHandle, window: &mut Window, cx: &mut App) {
        window.defer(cx, move |window, cx| {
            if !container.is_focused(window) {
                return;
            }
            let mut visited = Vec::new();
            window.focus_next(cx);
            while !container.contains_focused(window, cx) {
                let focused = window.focused(cx);
                if visited.contains(&focused) {
                    container.focus(window, cx);
                    break;
                }
                visited.push(focused);
                window.focus_next(cx);
            }
        });
    }

    fn drag_start(&mut self, id: usize, y: Pixels) {
        if let Some(layer) = self.layer_mut(id)
            && layer.stage != Stage::Closing
        {
            layer.drag = Some(Drag {
                start_y: y,
                start_reveal: layer.reveal.value(),
            });
        }
    }

    fn drag_move(&mut self, id: usize, y: Pixels, now: Instant, cx: &mut Context<Self>) {
        let Some(layer) = self.layer_mut(id) else {
            return;
        };
        let (Some(drag), extent) = (layer.drag, layer.extent.get()) else {
            return;
        };
        if extent <= px(0.) {
            return;
        }
        // Flutter's `_handleDragUpdate`: value -= primaryDelta / childHeight.
        let progress = drag.start_reveal - (y - drag.start_y) / extent;
        layer.reveal.track(progress.clamp(0., 1.), now);
        cx.notify();
    }

    /// Ends a drag: `sheet_drag_end` decides; closing goes through the dialog's `on_cancel` like Escape.
    fn drag_end(
        modals: &Entity<Self>,
        id: usize,
        dialog: (&Decision, &Closed),
        now: Instant,
        window: &mut Window,
        cx: &mut App,
    ) {
        let open = cx.theme().motion.open.clone();
        let settle = modals.update(cx, |modals, _| {
            let layer = modals.layer_mut(id)?;
            layer.drag.take()?;
            // Measure the release velocity, heading back open; a close below retargets with it.
            layer.reveal.release(Release::To(1., open), now);
            let velocity_y = -layer.reveal.velocity() * f32::from(layer.extent.get());
            Some(sheet_drag_end(layer.reveal.value(), velocity_y))
        });
        if settle == Some(SheetSettle::Close) {
            Self::request_close(
                &modals.downgrade(),
                id,
                CloseReason::Drag,
                dialog.0,
                dialog.1,
                window,
                cx,
            );
        }
        modals.update(cx, |_, cx| cx.notify());
    }
}

/// Where a released bottom sheet goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SheetSettle {
    Open,
    Close,
}

/// Flutter `BottomSheet`'s `_kMinFlingVelocity`: logical pixels per second.
#[allow(non_upper_case_globals)]
const _kMinFlingVelocity: f32 = 700.;
/// Flutter `BottomSheet`'s `_kCloseProgressThreshold`.
#[allow(non_upper_case_globals)]
const _kCloseProgressThreshold: f32 = 0.5;

/// Flutter `BottomSheet._handleDragEnd`: a downward fling faster than `_kMinFlingVelocity` closes; otherwise a sheet
/// shown less than `_kCloseProgressThreshold` closes and the rest springs back open. `velocity_y` is downward-positive.
pub(crate) fn sheet_drag_end(progress: f32, velocity_y: f32) -> SheetSettle {
    if velocity_y > _kMinFlingVelocity || progress < _kCloseProgressThreshold {
        SheetSettle::Close
    } else {
        SheetSettle::Open
    }
}

/// How a dialog's host lays out its surface.
type HostLayout = fn(gpui::Div) -> gpui::Div;

/// Edge → how the host lays out the surface, how far the closed surface sits from its place (as a fraction of its
/// extent, x then y), and whether its extent is a width. Extend with a row per edge.
fn sheet_row(edge: Placement) -> (HostLayout, (f32, f32), bool) {
    match edge {
        Placement::Bottom => (|host| host.flex_col().justify_end(), (0., 1.), false),
        Placement::Top => (|host| host.flex_col().justify_start(), (0., -1.), false),
        Placement::Left => (|host| host.flex_row().justify_start(), (-1., 0.), true),
        Placement::Right => (|host| host.flex_row().justify_end(), (1., 0.), true),
    }
}

/// A sheet's logical edge in `direction`: start and end swap in right-to-left layout (component's
/// `physical_placement`).
fn physical_edge(edge: Placement, direction: LayoutDirection) -> Placement {
    match (edge, direction.is_rtl()) {
        (Placement::Left, true) => Placement::Right,
        (Placement::Right, true) => Placement::Left,
        (edge, _) => edge,
    }
}

impl RootPlugin for Modals {
    fn has_open_layers(&self, _: &App) -> bool {
        !self.layers.is_empty()
    }
}

impl Render for Modals {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let top = self.top().map(|layer| layer.id);
        let entity = cx.entity();
        let mut rendered = Vec::with_capacity(self.layers.len());
        for (index, layer) in self.layers.iter_mut().enumerate() {
            if layer.stage == Stage::Opening {
                layer.stage = Stage::Open;
                Self::focus_first_control(layer.focus.clone(), window, cx);
            }
            let reveal = layer.reveal.sample(window, cx);
            // A closing layer is drawn until it has faded or slid out (at once if it never showed).
            if layer.stage == Stage::Closing && reveal <= 0. {
                continue;
            }
            rendered.push(LayerView {
                index,
                id: layer.id,
                focus: layer.focus.clone(),
                build: layer.build.clone(),
                reveal,
                extent: layer.extent.clone(),
                dragging: layer.drag.is_some(),
                topmost: top == Some(layer.id),
            });
        }
        // Drop the layers whose exit finished; their focus went back when they began closing.
        self.layers
            .retain(|layer| layer.stage != Stage::Closing || layer.reveal.value() > 0.);
        div().children(
            rendered
                .into_iter()
                .map(|view| view.render(&entity, window, cx)),
        )
    }
}

/// One layer's values for this frame.
struct LayerView {
    index: usize,
    id: usize,
    focus: FocusHandle,
    build: Builder,
    reveal: f32,
    extent: Rc<Cell<Pixels>>,
    dragging: bool,
    topmost: bool,
}

impl LayerView {
    fn render(self, modals: &Entity<Modals>, window: &mut Window, cx: &mut App) -> AnyElement {
        let dialog = (self.build)(Dialog::new(), window, cx);
        let theme = cx.theme();
        let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
        let (surface, scrim, shadow) = (
            theme.material.surface.fill(),
            theme.material.scrim.fill(),
            theme.shadow.lg.clone(),
        );
        let title_metrics = size.control(ControlSize::Large);
        let body_metrics = size.control(ControlSize::Medium);
        let (role, scrim_closes) = dialog.kind.row();
        let viewport = window.viewport_size();
        let weak = modals.downgrade();
        let id = self.id;
        let (on_ok, on_cancel, on_close) = (dialog.on_ok, dialog.on_cancel, dialog.on_close);

        let edge = match dialog.presentation {
            Presentation::Center => None,
            Presentation::Sheet(edge) => Some(physical_edge(edge, LayoutDirection::global(cx))),
        };
        let extent = self.extent.get();
        let hidden = 1. - self.reveal.clamp(0., 1.);
        let (layout, slide, along_x) = match edge {
            Some(edge) => {
                let (layout, (x, y), along_x) = sheet_row(edge);
                (
                    layout,
                    point(extent * (x * hidden), extent * (y * hidden)),
                    along_x,
                )
            }
            None => (
                (|host: gpui::Div| host.items_center().justify_center()) as HostLayout,
                point(px(0.), px(0.)),
                false,
            ),
        };

        let scrim_layer = div()
            .absolute()
            .inset_0()
            .bg(scrim)
            .opacity(self.reveal)
            .on_any_mouse_down({
                let (weak, on_cancel, on_close) =
                    (weak.clone(), on_cancel.clone(), on_close.clone());
                let closes = scrim_closes && self.topmost;
                move |event, window, cx| {
                    cx.stop_propagation();
                    if closes && event.button == MouseButton::Left {
                        Modals::request_close(
                            &weak,
                            id,
                            CloseReason::ScrimPress,
                            &on_cancel,
                            &on_close,
                            window,
                            cx,
                        );
                    }
                }
            });

        let handle = (edge == Some(Placement::Bottom)).then(|| {
            drag_handle(
                modals,
                id,
                self.dragging,
                (on_cancel.clone(), on_close.clone()),
                window,
                cx,
            )
        });

        let surface = div()
            .id(("dialog", id))
            .debug_selector(|| format!("dialog-{id}"))
            .role(role)
            .when_some(dialog.accessibility_id, |this, id| {
                this.accessibility_id(id)
            })
            .when_some(dialog.title.clone(), |this, title| this.aria_label(title))
            .when_some(dialog.description.clone(), |this, text| {
                this.aria_description(text)
            })
            // GPUI has no `aria_modal` setter: modal tells assistive technology that content outside the dialog
            // is inert. Only the topmost dialog is, so a stacked alert leaves the one below out of reach too.
            .when(self.topmost, |this| {
                this.a11y_synthetic_children(|builder| builder.parent_node().set_modal())
            })
            .relative()
            .left(slide.x)
            .top(slide.y)
            .when(edge.is_none(), |this| this.opacity(self.reveal))
            .flex()
            .flex_col()
            .gap(body_metrics.gap)
            // A dialog keeps the overlay margin from every window edge; a sheet only across its edge.
            .when(
                !matches!(edge, Some(Placement::Top | Placement::Bottom)),
                |this| this.max_w(viewport.width - size.overlay_margin * 2.),
            )
            .when(
                !matches!(edge, Some(Placement::Left | Placement::Right)),
                |this| this.max_h(viewport.height - size.overlay_margin * 2.),
            )
            .bg(surface)
            .text_color(colors.surface_foreground)
            .text_size(body_metrics.font_size)
            .border(size.border_width)
            .border_color(colors.border)
            .rounded(radius.lg)
            .shadow(shadow)
            .p(size.overlay_padding)
            .occlude()
            .key_context(CONTEXT)
            .when(dialog.close_on_escape, |this| {
                let (weak, on_cancel, on_close) =
                    (weak.clone(), on_cancel.clone(), on_close.clone());
                this.on_action(move |_: &Cancel, window, cx| {
                    Modals::request_close(
                        &weak,
                        id,
                        CloseReason::Cancel,
                        &on_cancel,
                        &on_close,
                        window,
                        cx,
                    );
                })
            })
            .on_action({
                let weak = weak.clone();
                move |_: &Confirm, window, cx| {
                    Modals::request_close(
                        &weak,
                        id,
                        CloseReason::Confirm,
                        &on_ok,
                        &on_close,
                        window,
                        cx,
                    );
                }
            })
            .children(handle)
            .when_some(dialog.title, |this, title| {
                this.child(
                    div()
                        .text_size(title_metrics.font_size)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(title),
                )
            })
            .when_some(dialog.description, |this, text| {
                this.child(div().text_color(colors.muted_foreground).child(text))
            })
            .children(dialog.children)
            .when(!dialog.footer.is_empty(), |this| {
                this.child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_end()
                        .gap(body_metrics.gap)
                        .children(dialog.footer),
                )
            })
            .child(
                canvas(
                    {
                        let extent = self.extent.clone();
                        move |bounds, _, _| {
                            extent.set(if along_x {
                                bounds.size.width
                            } else {
                                bounds.size.height
                            })
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full()
                .top_0()
                .left_0(),
            )
            .map(|this| match edge {
                Some(Placement::Top | Placement::Bottom) => this.w_full(),
                Some(Placement::Left | Placement::Right) => this.h_full(),
                None => this,
            })
            .track_focus(&self.focus)
            .focus_trap(("dialog-trap", id), &self.focus);

        let host = layout(
            div()
                .absolute()
                .top_0()
                .left_0()
                .w(viewport.width)
                .h(viewport.height)
                .flex(),
        )
        .child(scrim_layer.debug_selector(|| format!("scrim-{id}")))
        .child(surface);

        deferred(anchored().position(point(px(0.), px(0.))).child(host))
            .with_priority(DIALOG_PRIORITY + self.index)
            .into_any_element()
    }
}

/// A bottom sheet's grab handle: a touch or mouse drag on it moves the sheet; released, it settles by
/// [`sheet_drag_end`]. Its hit area is the theme's touch-target minimum.
fn drag_handle(
    modals: &Entity<Modals>,
    id: usize,
    dragging: bool,
    dialog: (Decision, Closed),
    _: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
    let bar = size.control(ControlSize::Small);
    let dialog = Rc::new(dialog);
    div()
        .id("sheet-handle")
        .debug_selector(|| format!("sheet-handle-{id}"))
        .flex()
        .items_center()
        .justify_center()
        .w_full()
        .h(size.min_touch_target)
        .child(
            div()
                .w(bar.height)
                .h(size.focus_ring_width * 2.)
                .rounded(radius.full)
                .bg(colors.border),
        )
        .on_touch({
            let (modals, dialog) = (modals.clone(), dialog.clone());
            move |event: &TouchEvent, window, cx| {
                let now = event
                    .time_stamp
                    .unwrap_or_else(|| cx.background_executor().now());
                match event.phase {
                    TouchPhase::Started => {
                        modals.update(cx, |modals, _| modals.drag_start(id, event.position.y))
                    }
                    TouchPhase::Moved => modals.update(cx, |modals, cx| {
                        modals.drag_move(id, event.position.y, now, cx)
                    }),
                    TouchPhase::Ended | TouchPhase::Cancelled => {
                        Modals::drag_end(&modals, id, (&dialog.0, &dialog.1), now, window, cx)
                    }
                }
            }
        })
        .on_mouse_down(MouseButton::Left, {
            let modals = modals.clone();
            move |event, _, cx| {
                cx.stop_propagation();
                modals.update(cx, |modals, cx| {
                    modals.drag_start(id, event.position.y);
                    cx.notify();
                })
            }
        })
        // While a mouse drags, follow it anywhere in the window.
        .when(dragging, |this| {
            let modals = modals.clone();
            this.child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        let (moving, ending) = (modals.clone(), modals.clone());
                        let dialog = dialog.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                            if phase.bubble() && event.pressed_button == Some(MouseButton::Left) {
                                let now = cx.background_executor().now();
                                moving.update(cx, |modals, cx| {
                                    modals.drag_move(id, event.position.y, now, cx)
                                });
                            }
                        });
                        window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                            if phase.bubble() {
                                let now = cx.background_executor().now();
                                Modals::drag_end(
                                    &ending,
                                    id,
                                    (&dialog.0, &dialog.1),
                                    now,
                                    window,
                                    cx,
                                );
                            }
                        });
                    },
                )
                .absolute()
                .size_0(),
            )
        })
        .into_any_element()
}

#[cfg(test)]
mod tests;
