// The size-class breakpoints are ported from flutter/packages packages/flutter_adaptive_scaffold/lib/src/breakpoints.dart
// @ 6e26197 (`Breakpoints.small` 0..600, `medium` 600..840, `mediumLarge` and up from 840; `Breakpoint.isActive`'s
// half-open `begin <= width < end`). Copyright 2013 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE. The overlay rule is ported from adobe/react-spectrum
// packages/@adobe/react-spectrum/src/picker/Picker.tsx, menu/MenuTrigger.tsx, combobox/ComboBox.tsx and
// utils/useIsMobileDevice.ts @ 0621b6d (a `Tray` on a small screen, a `Popover` otherwise). Copyright 2020 Adobe.
// Apache-2.0, see third_party/react-aria/LICENSE. Changed: the screen test (`screen.width <= 700`) becomes the size
// class of the window, and the device that opened the overlay joins it, so a mouse on a narrow desktop window keeps
// its popover.

//! Size classes and adaptive overlays (docs/widgets-adaptive.md).
//!
//! - [`SizeClass`]: compact, medium or expanded, from an available width (one table, `SIZE_CLASSES`).
//!   [`SizeClassLayout`] measures the width its parent gives it and builds its child for that class.
//! - [`OverlayPresentation`]: what a select's, combobox's or dropdown menu's open list is shown as. `Auto` reads
//!   `OVERLAYS` (window size class × the device that opened it); an app forces one per widget.
//! - The native hook: parallax-widgets cannot depend on the `parallax-system` plugin, so a [`OverlaySurface::Native`]
//!   overlay goes to the presenter the plugin (or the app) installs with [`set_native_overlay_presenter`], and to a
//!   sheet when none is installed.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ElementId, Global, IntoElement, ParentElement as _, Pixels,
    PointerDevice, RenderOnce, SharedString, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::dialog::{Builder, DialogId};
use crate::measure::measure;
use crate::{Detent, Modals, Placement, StyledExt as _};

/// A width class: how much room a layout has (Material 3's window size classes, read from any width).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SizeClass {
    /// A phone in portrait, a narrow pane: one column, sheets for touch.
    Compact,
    /// A tablet in portrait, a phone in landscape, a half-screen window.
    Medium,
    /// A tablet in landscape, a desktop window.
    Expanded,
}

/// Where each class starts, ascending (flutter_adaptive_scaffold's `Breakpoints.small`, `medium`, `mediumLarge`: 0,
/// 600 and 840 logical pixels). A width belongs to the last row it reaches. Add a class with its starting width.
const SIZE_CLASSES: [(Pixels, SizeClass); 3] = [
    (px(0.), SizeClass::Compact),
    (px(600.), SizeClass::Medium),
    (px(840.), SizeClass::Expanded),
];

impl SizeClass {
    /// The class of a width in logical pixels (`begin <= width < next begin`, as Flutter's `Breakpoint.isActive`).
    pub fn from_width(width: Pixels) -> Self {
        SIZE_CLASSES
            .iter()
            .rev()
            .find(|(begin, _)| width >= *begin)
            .map_or(SizeClass::Compact, |(_, class)| *class)
    }

    /// The width it starts at.
    pub(crate) fn starts(self) -> Pixels {
        SIZE_CLASSES
            .iter()
            .find(|(_, class)| *class == self)
            .map_or(px(0.), |(begin, _)| *begin)
    }

    /// The class of the window's width: a convenience for whole-window decisions (overlays, the app shell). A
    /// layout inside a pane reads its own width with [`SizeClassLayout`].
    pub fn of_window(window: &Window) -> Self {
        Self::from_width(window.viewport_size().width)
    }
}

/// The width a [`SizeClassLayout`] was given, and its class.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct AvailableWidth {
    /// The width in logical pixels, as last laid out (the window's width on the first frame, which is drawn
    /// invisible).
    pub width: Pixels,
    /// [`SizeClass::from_width`] of it.
    pub size_class: SizeClass,
}

type BuildForWidth = Box<dyn FnOnce(AvailableWidth, &mut Window, &mut App) -> AnyElement>;

/// A full-width box that builds its child for the width its parent gives it (Flutter's `LayoutBuilder` for widths):
///
/// ```ignore
/// SizeClassLayout::new("form", |available, _, _| match available.size_class {
///     SizeClass::Compact => labels_above().into_any_element(),
///     SizeClass::Medium | SizeClass::Expanded => labels_beside().into_any_element(),
/// })
/// ```
///
/// The width is measured each frame and kept under the element's id; a change redraws with the new width the next
/// frame. GPUI lays out before it can build for a width, so the very first frame builds for the window's width and
/// is drawn invisible (opacity 0, still laid out): a form in a narrow pane never flashes its wide layout. The child
/// must not set the box's width (it fills its parent), or the width would chase itself.
///
/// The box sizes only its width; style its height like any element (`.h_full()` for a full-height shell, `.flex_1()`
/// in a column). Its width is the measure, so leave it alone.
#[derive(IntoElement)]
pub struct SizeClassLayout {
    id: ElementId,
    build: BuildForWidth,
    style: StyleRefinement,
}

impl SizeClassLayout {
    /// A layout whose child `build` makes for the available width. `id` keeps the measured width across frames:
    /// unique among its siblings.
    pub fn new(
        id: impl Into<ElementId>,
        build: impl FnOnce(AvailableWidth, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            build: Box::new(build),
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for SizeClassLayout {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for SizeClassLayout {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // `None` until the box has been laid out once.
        let measured = window.use_keyed_state(self.id, cx, |_, _| None::<Pixels>);
        let (width, shown) = match *measured.read(cx) {
            Some(width) => (width, true),
            None => (window.viewport_size().width, false),
        };
        let available = AvailableWidth {
            width,
            size_class: SizeClass::from_width(width),
        };
        // `min_w_0`: in a narrower flex row (a pane beside a sidebar, a split) a wide first build must not hold the
        // box at its min-content width (flexbox's `min-width: auto`), or the measure records the overflow.
        div()
            .relative()
            .w_full()
            .min_w_0()
            .when(!shown, |this| this.opacity(0.))
            .refine_style(&self.style)
            .child((self.build)(available, window, cx))
            .child(measure(move |bounds, _, cx| {
                let width = Some(bounds.size.width);
                measured.update(cx, |measured, _| {
                    std::mem::replace(measured, width) != width
                })
            }))
    }
}

/// What an overlay (a select's list, a combobox's list, a dropdown menu) is shown as, as the app asks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum OverlayPresentation {
    /// By `OVERLAYS`: the window's size class and the device that opened it.
    #[default]
    Auto,
    /// Anchored to its trigger.
    Popover,
    /// A bottom sheet fitting its content.
    Sheet,
    /// The OS's own menu, through the installed native presenter; a sheet when none is installed or the widget has
    /// no native form (a combobox filters as you type; native menus do not).
    Native,
}

/// Where an open overlay shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum OverlaySurface {
    /// Anchored to its trigger.
    Popover,
    /// A bottom sheet.
    Sheet,
    /// The OS's own menu (the installed native presenter).
    Native,
}

/// (window size class, the device that opened the overlay, `None` for a key or code) → where it shows. A popover
/// for a precise pointer or a key anywhere, and for touch once the window is medium (a tablet's popovers); on a
/// compact window touch gets the native menu, a sheet where there is none (React Spectrum's tray). Change a row to
/// change the feel.
const OVERLAYS: [(SizeClass, Option<PointerDevice>, OverlaySurface); 12] = [
    (
        SizeClass::Compact,
        Some(PointerDevice::Touch),
        OverlaySurface::Native,
    ),
    (
        SizeClass::Compact,
        Some(PointerDevice::Mouse),
        OverlaySurface::Popover,
    ),
    (
        SizeClass::Compact,
        Some(PointerDevice::Pen),
        OverlaySurface::Popover,
    ),
    (SizeClass::Compact, None, OverlaySurface::Popover),
    (
        SizeClass::Medium,
        Some(PointerDevice::Touch),
        OverlaySurface::Popover,
    ),
    (
        SizeClass::Medium,
        Some(PointerDevice::Mouse),
        OverlaySurface::Popover,
    ),
    (
        SizeClass::Medium,
        Some(PointerDevice::Pen),
        OverlaySurface::Popover,
    ),
    (SizeClass::Medium, None, OverlaySurface::Popover),
    (
        SizeClass::Expanded,
        Some(PointerDevice::Touch),
        OverlaySurface::Popover,
    ),
    (
        SizeClass::Expanded,
        Some(PointerDevice::Mouse),
        OverlaySurface::Popover,
    ),
    (
        SizeClass::Expanded,
        Some(PointerDevice::Pen),
        OverlaySurface::Popover,
    ),
    (SizeClass::Expanded, None, OverlaySurface::Popover),
];

/// Where an overlay asked as `presentation` shows: `size` and `device` pick the `Auto` row; a `Native` answer
/// becomes a sheet unless `native` (a presenter is installed and the widget has a native form).
pub(crate) fn surface(
    presentation: OverlayPresentation,
    size: SizeClass,
    device: Option<PointerDevice>,
    native: bool,
) -> OverlaySurface {
    let asked = match presentation {
        OverlayPresentation::Auto => OVERLAYS
            .iter()
            .find(|(s, d, _)| *s == size && *d == device)
            .map_or(OverlaySurface::Popover, |(.., surface)| *surface),
        OverlayPresentation::Popover => OverlaySurface::Popover,
        OverlayPresentation::Sheet => OverlaySurface::Sheet,
        OverlayPresentation::Native => OverlaySurface::Native,
    };
    match (asked, native) {
        (OverlaySurface::Native, false) => OverlaySurface::Sheet,
        (surface, _) => surface,
    }
}

impl OverlayPresentation {
    /// Where an overlay opening now in `window` shows, for a widget with a native form: read inside the press (or
    /// key) handler that opens it, so the device is the one being dispatched.
    pub fn resolve(self, window: &Window, cx: &App) -> OverlaySurface {
        self.resolve_for(true, window, cx)
    }

    /// [`Self::resolve`] for a widget with (`native`) or without a native form.
    pub(crate) fn resolve_for(self, native: bool, window: &Window, cx: &App) -> OverlaySurface {
        let device = window.pointer_source().map(|source| source.device);
        let installed = cx
            .try_global::<NativeOverlays>()
            .is_some_and(|overlays| overlays.presenter.is_some());
        surface(
            self,
            SizeClass::of_window(window),
            device,
            native && installed,
        )
    }
}

/// One row of a native overlay.
#[derive(Clone, Debug, PartialEq)]
pub enum NativeOverlayRow {
    /// A row the person can choose.
    #[non_exhaustive]
    Choice {
        /// What the row says.
        label: SharedString,
        /// Shown, but cannot be chosen.
        disabled: bool,
        /// `Some` for a check or radio row (a select's chosen option is `Some(true)`).
        checked: Option<bool>,
        /// Destroys something (drawn in the OS's destructive look).
        destructive: bool,
    },
    /// A line between groups of rows.
    Separator,
    /// A row that opens more rows.
    Submenu {
        /// What the row says.
        label: SharedString,
        /// The rows it opens.
        rows: Vec<NativeOverlayRow>,
    },
}

/// What a widget asks the native presenter to show.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct NativeOverlay {
    /// The trigger, in window coordinates: the menu hangs from it.
    pub anchor: Bounds<Pixels>,
    /// The overlay's accessible name, if the widget has one.
    pub label: Option<SharedString>,
    /// The rows, in order.
    pub rows: Vec<NativeOverlayRow>,
}

/// The presenter's answer, called once: the chosen row as its index at each level (`[2]`, or `[3, 0]` inside a
/// submenu, counting every row, separators too), or `None` when the person dismissed it.
pub type NativeOverlayAnswer = Box<dyn FnOnce(Option<Vec<usize>>, &mut Window, &mut App)>;

type Presenter = Rc<dyn Fn(NativeOverlay, NativeOverlayAnswer, &mut Window, &mut App)>;

/// The installed native presenter: app state in a GPUI global (the widgets cannot name the plugin that fills it).
#[derive(Default)]
struct NativeOverlays {
    presenter: Option<Presenter>,
}

impl Global for NativeOverlays {}

/// Installs the presenter that shows [`OverlaySurface::Native`] overlays (`parallax-system`'s `init` installs
/// the OS menus where it has them). It must call the answer once, later or at once. One per app: a later call
/// replaces the presenter.
pub fn set_native_overlay_presenter(
    cx: &mut App,
    presenter: impl Fn(NativeOverlay, NativeOverlayAnswer, &mut Window, &mut App) + 'static,
) {
    cx.set_global(NativeOverlays {
        presenter: Some(Rc::new(presenter)),
    });
}

/// Shows `overlay` with the installed presenter, after the current update (the presenter may answer at once, and
/// the widget asking is mid-update). Without one, answers `None`.
pub(crate) fn present_native(
    overlay: NativeOverlay,
    answer: NativeOverlayAnswer,
    window: &mut Window,
    cx: &mut App,
) {
    window.defer(cx, move |window, cx| {
        let presenter = cx
            .try_global::<NativeOverlays>()
            .and_then(|overlays| overlays.presenter.clone());
        match presenter {
            Some(presenter) => presenter(overlay, answer, window, cx),
            None => answer(None, window, cx),
        }
    });
}

/// Shows a single-choice list (a select's, an overlay menu's) in the native menu: `rows` as (label, disabled) choice
/// rows hanging from `anchor`, the `chosen` one checked. `answer` gets the picked row's index, or `None` when the
/// person dismissed the menu; a disabled row, or an answer that names no row, counts as no pick.
pub(crate) fn present_native_choice(
    anchor: Bounds<Pixels>,
    label: Option<SharedString>,
    rows: Vec<(SharedString, bool)>,
    chosen: Option<usize>,
    answer: impl FnOnce(Option<usize>, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let enabled: Vec<bool> = rows.iter().map(|(_, disabled)| !disabled).collect();
    let rows = rows
        .into_iter()
        .enumerate()
        .map(|(i, (label, disabled))| NativeOverlayRow::Choice {
            label,
            disabled,
            checked: Some(chosen == Some(i)),
            destructive: false,
        })
        .collect();
    let overlay = NativeOverlay {
        anchor,
        label,
        rows,
    };
    let answer: NativeOverlayAnswer = Box::new(move |path, window, cx| {
        let picked = match path.as_deref() {
            Some(&[row]) if enabled.get(row) == Some(&true) => Some(row),
            Some(_) | None => None,
        };
        answer(picked, window, cx)
    });
    present_native(overlay, answer, window, cx);
}

/// Opens the bottom sheet an overlay shows in (React Spectrum's tray), fitting its content, titled `title`: `body`
/// builds what it holds on every frame; `dismissed` runs when the person closes it (a drag, the scrim, back) or the
/// app does (`Modals::close`, `Modals::close_all`), not when the caller closes it by the returned id
/// (`Modals::close_id`); `accessibility_id` names the sheet's node for assistive technology and test drivers. `None`
/// without a `Root`: there is no sheet, and the caller keeps its popover. Every adaptive overlay opens its sheet here.
pub(crate) fn open_sheet(
    title: Option<SharedString>,
    accessibility_id: Option<SharedString>,
    body: impl Fn(&mut Window, &mut App) -> Vec<AnyElement> + 'static,
    dismissed: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Option<DialogId> {
    let dismissed = Rc::new(dismissed);
    let app_closed = dismissed.clone();
    let build: Builder = Rc::new(move |dialog, window, cx| {
        let dismissed = dismissed.clone();
        let dialog = dialog
            .sheet(Placement::Bottom)
            .detents([Detent::FitContent])
            .on_close(move |_, window, cx| dismissed(window, cx))
            .children(body(window, cx));
        let dialog = match title.clone() {
            Some(title) => dialog.title(title),
            None => dialog,
        };
        match accessibility_id.clone() {
            Some(id) => dialog.accessibility_id(id),
            None => dialog,
        }
    });
    Modals::open_tracked(window, cx, build, app_closed).ok()
}
