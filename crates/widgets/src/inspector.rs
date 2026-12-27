// Ported from flutter/flutter packages/flutter/lib/src/rendering/debug.dart, box.dart (`debugPaintSize`,
// `debugPaintBaselines`), debug_overflow_indicator.dart and packages/flutter_test/lib/src/accessibility.dart
// (`MinimumTapTargetGuideline`, `MinimumTextContrastGuideline`) @ 3.50.1. Copyright 2014 The Flutter Authors.
// BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Taken: the debug paint colours, the guideline constants and the large-text rule (`targetContrastRatio`).
// Dropped: the semantics-tree walk (GPUI's inspector picks one element at a time; stacks report themselves), the
// overflow indicator's striped gradient (an outline and a label instead), the AAA contrast level, the labelled tap
// target guideline, the repaint rainbow.

//! The layout inspector (docs/inspector.md): a debug overlay on any window whose root is [`crate::Root`], toggled by
//! Ctrl/Cmd+Shift+I (Alt+Shift+I on the web, where the browser keeps its DevTools key). It rides on GPUI's own
//! inspector: GPUI reserves the side panel, picks the element under the pointer (scroll to go deeper, click to pin)
//! and hands over its bounds, content size and style; this module paints Flutter's debug lines and flags over it.
//! Every [`crate::layout::Stack`] (so every `VStack`, `HStack`, `Cluster` and `Section`) also reports its padding,
//! gaps and children while the inspector is open, so their padding (green), gaps (purple) and overflowing children
//! show across the whole window.
//!
//! Compiled only with `debug_assertions` or the `inspector` feature, as GPUI's own inspector is: a release build
//! carries none of it.

#[cfg(debug_assertions)]
mod dev_panel;
mod style_edit;

use std::collections::HashMap;

use gpui::{
    AnyElement, App, Axis, Bounds, Context, CursorStyle, DefiniteLength, Div, DivInspectorState,
    Edges, EdgesRefinement, FontWeight, Global, Hsla, InspectorElementId, InteractiveElement,
    IntoElement, KeyBinding, ParentElement, Pixels, Refineable, SharedString, Size,
    StatefulInteractiveElement, Styled, TextStyleRefinement, Window, WindowId, actions, canvas,
    deferred, div, fill, point, prelude::FluentBuilder as _, px, rgb, rgba, size,
};

use crate::blueprint::{
    LABEL_LINE, RulerInk, hair, label, off_grid_edge, outline_outside, paint_ruler,
};
use crate::slider::elastic::ElasticBase;
use crate::surface::contrast;
use crate::{Root, Theme};

actions!(
    inspector,
    [
        /// Opens or closes the layout inspector on the focused window.
        ToggleInspector
    ]
);

/// (web, Apple) → the toggle's keystroke. The browser keeps Ctrl/Cmd+Shift+I for its own DevTools (owner decision,
/// 2026-12-08). Spelled out per OS: `KeyBinding::new` cannot resolve GPUI's `secondary-`.
const TOGGLE_KEY: &str = match (
    cfg!(target_family = "wasm"),
    cfg!(any(target_os = "macos", target_os = "ios")),
) {
    (true, _) => "alt-shift-i",
    (false, true) => "cmd-shift-i",
    (false, false) => "ctrl-shift-i",
};

// `MinimumTextContrastGuideline`: WCAG AA's ratios and what counts as large text (accessibility.dart).
const MINIMUM_RATIO_NORMAL_TEXT: f32 = 4.5;
const MINIMUM_RATIO_LARGE_TEXT: f32 = 3.0;
const LARGE_TEXT_MINIMUM_SIZE: f32 = 18.;
const BOLD_TEXT_MINIMUM_SIZE: f32 = 14.;
/// The grid unit every inspector length is a multiple of ([`ElasticBase`]).
const U: f32 = ElasticBase::DEFAULT.u;
/// Below this overhang (logical px) a child still fits: float noise, as the blueprint's pixel-grid check allows.
const FIT_EPSILON: f32 = 1e-3;

/// The inspector's look. Colours are Flutter's debug paint where it has one; padding green and gap purple are the
/// owner's (2026-12-08). Override with [`set_inspector_tokens`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct InspectorTokens {
    /// The picked element's outline: `debugPaintSize`'s cyan, 0xFF00FFFF.
    pub bounds: Hsla,
    /// Padding: green at Flutter's padding fill alpha (0x90, `debugPaintPadding`), the harness's ok green 0x4ade80.
    pub padding: Hsla,
    /// Gaps between a stack's children: purple at Flutter's spacing fill alpha (0x90).
    pub gap: Hsla,
    /// Text baselines: `debugPaintBaselines`' alphabetic green, 0xFF00FF00.
    pub baseline: Hsla,
    /// A flagged box's outline and its label's text: the overflow indicator's label red, 0xFF900000.
    pub flag: Hsla,
    /// A flag label's ground: the overflow indicator's label white.
    pub flag_ground: Hsla,
    /// Ruler band thickness: the harness's 20 px (10 u), room for a 9 px number over a 14 px major tick.
    pub ruler: Pixels,
    /// Labels and the panel's text: the harness's 11 px measuring label.
    pub text_size: Pixels,
    /// The panel's padding, the gap between its blocks and the pick button's inline padding: 4 u. Half of it pads
    /// and rounds the button vertically; a quarter (u) separates the picked element's lines and pads a flag row.
    pub space: Pixels,
}

impl InspectorTokens {
    /// The defaults above.
    pub fn derive() -> Self {
        Self {
            bounds: rgb(0x00ffff).into(),
            padding: rgba(0x4ade8090).into(),
            gap: rgba(0xa855f790).into(),
            baseline: rgb(0x00ff00).into(),
            flag: rgb(0x900000).into(),
            flag_ground: rgb(0xffffff).into(),
            ruler: px(10. * U),
            text_size: px(11.),
            space: px(4. * U),
        }
    }
}

/// The inspector on one window. GPUI's `Inspector` holds the pick (its pick depth and active element); this names
/// its states as one value for the panel.
#[derive(Clone, Debug, PartialEq)]
pub enum InspectorMode {
    /// Closed.
    Off,
    /// Open with nothing picked; the app is live.
    Open,
    /// Following the pointer: the element under it is shown, neither the app nor the panel gets pointer events.
    Hover,
    /// One element held; the app is live again.
    Pinned(InspectorElementId),
}

impl InspectorMode {
    /// The mode GPUI's inspector is in (it is open whenever it renders the panel).
    fn of(inspector: &gpui::Inspector) -> Self {
        match (inspector.is_picking(), inspector.active_element_id()) {
            (true, _) => Self::Hover,
            (false, Some(id)) => Self::Pinned(id.clone()),
            (false, None) => Self::Open,
        }
    }
}

/// What a stack reported this frame: its box, resolved padding and children's boxes.
#[derive(Clone)]
struct StackRecord {
    bounds: Bounds<Pixels>,
    padding: Edges<Pixels>,
    children: Vec<Bounds<Pixels>>,
}

/// One problem the inspector flags on a box.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Finding {
    /// A pointer-cursor box smaller than the touch minimum (`MinimumTapTargetGuideline`).
    SmallTarget { size: Size<Pixels>, min: Pixels },
    /// Text whose contrast on its ground is below the guideline's ratio (`MinimumTextContrastGuideline`).
    LowContrast { ratio: f32, min: f32 },
    /// Content larger than the box, or a child past its parent's edge, by this much.
    Overflow { by: Pixels },
    /// An edge off the device-pixel grid (the harness's check), device px.
    OffGrid { edge: f32 },
}

impl Finding {
    fn text(&self) -> String {
        match self {
            Self::SmallTarget { size, min } => format!(
                "tap target {:.0}×{:.0} < {:.0}",
                f32::from(size.width),
                f32::from(size.height),
                f32::from(*min)
            ),
            Self::LowContrast { ratio, min } => format!("contrast {ratio:.2}:1 < {min}:1"),
            Self::Overflow { by } => format!("overflow by {:.1} px", f32::from(*by)),
            Self::OffGrid { edge } => format!("edge off the pixel grid at {edge:.2}"),
        }
    }
}

/// Whether GPUI's inspector still runs on an open window. GPUI keeps its open flag private; what it shows is that
/// it calls [`panel`] once per frame while open. So a stack's report schedules one check after the frame, and a
/// check that finds no panel call since the last one closes the window's entry (GPUI's inspector was closed another
/// way). Transitions: [`Watch::next`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Watch {
    /// No check scheduled, no panel call since the last check.
    Quiet,
    /// No check scheduled; the panel ran.
    PanelRan,
    /// A check is scheduled for after this frame; whether the panel ran since the last check.
    Scheduled { panel_ran: bool },
}

/// What happens to a window's [`Watch`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WatchEvent {
    /// GPUI called [`panel`]: its inspector is open.
    Panel,
    /// A stack reported this frame.
    Report,
    /// The scheduled check ran.
    Check,
}

/// What a [`Watch`] transition asks for besides the next state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WatchAct {
    None,
    /// Schedule the check for after this frame.
    Schedule,
    /// GPUI's inspector is closed: drop the window's entry.
    Close,
}

impl Watch {
    /// state × event → (next, act), the one place the watch changes.
    fn next(self, event: WatchEvent) -> (Self, WatchAct) {
        use {Watch::*, WatchAct as A, WatchEvent as E};
        match (self, event) {
            (Quiet | PanelRan, E::Panel) => (PanelRan, A::None),
            (Scheduled { .. }, E::Panel) => (Scheduled { panel_ran: true }, A::None),
            (Quiet, E::Report) => (Scheduled { panel_ran: false }, A::Schedule),
            (PanelRan, E::Report) => (Scheduled { panel_ran: true }, A::Schedule),
            (Scheduled { .. }, E::Report) => (self, A::None),
            (Scheduled { panel_ran: true }, E::Check) => (Quiet, A::None),
            (Scheduled { panel_ran: false }, E::Check) => (Quiet, A::Close),
            // Only a report schedules a check, so these do not happen; nothing to do.
            (Quiet | PanelRan, E::Check) => (self, A::None),
        }
    }
}

/// An open window's inspection: the stacks it reported this frame, the watch on GPUI's inspector and the style
/// editor.
struct OpenWindow {
    records: Vec<StackRecord>,
    watch: Watch,
    edit: style_edit::Edit,
    #[cfg(debug_assertions)]
    dev: dev_panel::DevPanel,
}

impl OpenWindow {
    fn new() -> Self {
        Self {
            records: Vec::new(),
            watch: Watch::Quiet,
            edit: style_edit::Edit::Idle,
            #[cfg(debug_assertions)]
            dev: dev_panel::DevPanel::default(),
        }
    }
}

/// The inspector's per-app state: which windows have it open, with what they reported. GPUI's inspector is the
/// source of truth: [`panel`] opens an entry GPUI opened another way, the [`Watch`] closes one GPUI closed, and a
/// closed window's entry goes with it. A GPUI global, so stacks built anywhere in the window can report without a
/// handle (allowed by AGENTS.md's exception for the inspector).
struct Inspection {
    open: HashMap<WindowId, OpenWindow>,
    /// The windows [`measure_stacks`] measures now, with what their stacks reported.
    measured: HashMap<WindowId, Vec<StackRecord>>,
    tokens: InspectorTokens,
}

/// Feeds `event` to `id`'s watch and does what it asks; nothing for a window without an entry.
fn watch(id: WindowId, event: WatchEvent, window: &Window, cx: &mut App) {
    let Some(entry) = inspection(cx).and_then(|inspection| inspection.open.get_mut(&id)) else {
        return;
    };
    let (next, act) = entry.watch.next(event);
    entry.watch = next;
    match act {
        WatchAct::None => {}
        WatchAct::Schedule => {
            window.on_next_frame(move |window, cx| watch(id, WatchEvent::Check, window, cx))
        }
        WatchAct::Close => {
            if let Some(inspection) = inspection(cx) {
                inspection.open.remove(&id);
            }
        }
    }
}

impl Global for Inspection {}

/// The inspector's state, `None` before [`init`] (GPUI has no fallible `global_mut`).
fn inspection(cx: &mut App) -> Option<&mut Inspection> {
    cx.has_global::<Inspection>()
        .then(|| cx.global_mut::<Inspection>())
}

/// Binds the toggle and hands GPUI the panel's renderers (called from [`crate::init`]).
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(
        TOGGLE_KEY,
        ToggleInspector,
        Some(crate::root::CONTEXT),
    )]);
    cx.set_global(Inspection {
        open: HashMap::new(),
        measured: HashMap::new(),
        tokens: InspectorTokens::derive(),
    });
    style_edit::bind_keys(cx);
    cx.set_inspector_renderer(Box::new(panel));
    cx.register_inspector_element(|_, _| picked);
    // A closed window's entry goes with it (its id is never reused for a live window it could confuse).
    cx.on_window_closed(|cx, id| {
        if let Some(inspection) = inspection(cx) {
            inspection.open.remove(&id);
            inspection.measured.remove(&id);
        }
    })
    .detach();
}

/// Replaces the inspector's look for every window.
pub fn set_inspector_tokens(cx: &mut App, tokens: InspectorTokens) {
    if let Some(inspection) = inspection(cx) {
        inspection.tokens = tokens;
    }
}

/// Opens the inspector on `window`, or closes it.
pub fn toggle(window: &mut Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    // Opening: the panel makes the window's entry as GPUI first draws it.
    if let Some(inspection) = inspection(cx) {
        inspection.open.remove(&id);
    }
    window.toggle_inspector(cx);
}

/// A stack's boxes, as the inspector draws them.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct StackBoxes {
    /// Its own box.
    pub bounds: Bounds<Pixels>,
    /// Its padding.
    pub padding: Edges<Pixels>,
    /// The room between neighbouring children.
    pub gaps: Vec<Bounds<Pixels>>,
    /// Each child's box, and how far it reaches past the stack's edges (0 when it fits).
    pub children: Vec<(Bounds<Pixels>, Pixels)>,
}

/// Draws `window` once more and hands `done` the boxes of every stack in it, without opening the inspector (`cargo
/// parallax inspect layout`, docs/cli-inspect.md). `done` runs at the start of the frame after that draw, so not while
/// the window draws none; before [`init`] it gets no boxes.
pub fn measure_stacks(
    window: &mut Window,
    cx: &mut App,
    done: impl FnOnce(Vec<StackBoxes>, &mut App) + 'static,
) {
    let id = window.window_handle().window_id();
    if let Some(inspection) = inspection(cx) {
        inspection.measured.insert(id, Vec::new());
    }
    window.refresh();
    // The first callback runs before the frame that measures, the second before the one after it.
    window.on_next_frame(move |window, _| {
        window.on_next_frame(move |_, cx| {
            let records = inspection(cx).and_then(|inspection| inspection.measured.remove(&id));
            let boxes = records.unwrap_or_default().into_iter().map(|r| StackBoxes {
                gaps: r
                    .children
                    .windows(2)
                    .filter_map(|pair| gap_between(pair[0], pair[1]))
                    .collect(),
                children: r
                    .children
                    .iter()
                    .map(|child| (*child, overhang(r.bounds, *child)))
                    .collect(),
                bounds: r.bounds,
                padding: r.padding,
            });
            done(boxes.collect(), cx);
        });
    });
}

/// `stack` reporting its box, padding and children while the inspector is open on `window`; unchanged otherwise.
/// An absolute probe child, as large as the stack, gives the stack's own box among its children's.
pub(crate) fn probe_stack(stack: Div, window: &Window, cx: &App) -> Div {
    let id = window.window_handle().window_id();
    if !cx.try_global::<Inspection>().is_some_and(|inspection| {
        inspection.open.contains_key(&id) || inspection.measured.contains_key(&id)
    }) {
        return stack;
    }
    let mut stack = stack;
    let padding = stack.style().padding.clone();
    stack
        .child(
            canvas(|_, _, _| {}, |_, _, _, _| {})
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
        )
        .on_children_prepainted(move |mut children, window, cx| {
            let Some(bounds) = children.pop() else {
                return;
            };
            let padding = padding_px(&padding, bounds.size.width, window.rem_size());
            if let Some(inspection) = inspection(cx) {
                let record = StackRecord {
                    bounds,
                    padding,
                    children,
                };
                if let Some(measured) = inspection.measured.get_mut(&id) {
                    measured.push(record.clone());
                }
                if let Some(entry) = inspection.open.get_mut(&id) {
                    entry.records.push(record);
                }
            }
            watch(id, WatchEvent::Report, window, cx);
        })
}

/// A style length in px (unset: 0); a fraction is of the box's own width (CSS takes the containing block's).
fn length_px(len: Option<DefiniteLength>, width: Pixels, rem: Pixels) -> Pixels {
    len.map_or(px(0.), |len| len.to_pixels(width.into(), rem))
}

/// A style's padding in px.
fn padding_px(
    padding: &EdgesRefinement<DefiniteLength>,
    width: Pixels,
    rem: Pixels,
) -> Edges<Pixels> {
    Edges {
        top: length_px(padding.top, width, rem),
        right: length_px(padding.right, width, rem),
        bottom: length_px(padding.bottom, width, rem),
        left: length_px(padding.left, width, rem),
    }
}

/// The four bands between `outer` and `outer` inset by `edges`.
fn bands(outer: Bounds<Pixels>, edges: Edges<Pixels>) -> [Bounds<Pixels>; 4] {
    let (o, s) = (outer.origin, outer.size);
    let middle = s.height - edges.top - edges.bottom;
    [
        Bounds::new(o, size(s.width, edges.top)),
        Bounds::new(
            point(o.x, o.y + s.height - edges.bottom),
            size(s.width, edges.bottom),
        ),
        Bounds::new(point(o.x, o.y + edges.top), size(edges.left, middle)),
        Bounds::new(
            point(o.x + s.width - edges.right, o.y + edges.top),
            size(edges.right, middle),
        ),
    ]
}

/// The gap between two neighbouring children: the room between them along the axis they are apart on, as tall (or
/// wide) as both together across it. `None` when they overlap both ways, or sit on different wrapped runs.
fn gap_between(a: Bounds<Pixels>, b: Bounds<Pixels>) -> Option<Bounds<Pixels>> {
    let apart = |axis: Axis| {
        let (a0, a1, b0, b1) = match axis {
            Axis::Horizontal => (a.left(), a.right(), b.left(), b.right()),
            Axis::Vertical => (a.top(), a.bottom(), b.top(), b.bottom()),
        };
        match (a1 <= b0, b1 <= a0) {
            (true, _) => Some((a1, b0)),
            (_, true) => Some((b1, a0)),
            (false, false) => None,
        }
    };
    let across = |axis: Axis| match axis {
        Axis::Horizontal => (a.top().min(b.top()), a.bottom().max(b.bottom())),
        Axis::Vertical => (a.left().min(b.left()), a.right().max(b.right())),
    };
    match (apart(Axis::Horizontal), apart(Axis::Vertical)) {
        (Some((x0, x1)), None) => {
            let (y0, y1) = across(Axis::Horizontal);
            Some(Bounds::new(point(x0, y0), size(x1 - x0, y1 - y0)))
        }
        (None, Some((y0, y1))) => {
            let (x0, x1) = across(Axis::Vertical);
            Some(Bounds::new(point(x0, y0), size(x1 - x0, y1 - y0)))
        }
        (Some(_), Some(_)) | (None, None) => None,
    }
}

/// How far `child` reaches past `parent`'s edges (0 when it fits).
fn overhang(parent: Bounds<Pixels>, child: Bounds<Pixels>) -> Pixels {
    [
        parent.left() - child.left(),
        child.right() - parent.right(),
        parent.top() - child.top(),
        child.bottom() - parent.bottom(),
    ]
    .into_iter()
    .fold(px(0.), Pixels::max)
}

/// The picked element's facts the checks read.
struct Facts {
    bounds: Bounds<Pixels>,
    content: Size<Pixels>,
    scale: f32,
    /// A pointing-hand cursor: the element is something to tap.
    tappable: bool,
    /// (text colour, the ground under it, font size, bold) when the element sets a text colour.
    text: Option<(Hsla, Hsla, Pixels, bool)>,
    min_touch: Pixels,
}

/// The flags on one picked element, in a fixed order.
fn findings(f: &Facts) -> Vec<Finding> {
    let device = Bounds::new(
        point(
            f32::from(f.bounds.origin.x) * f.scale,
            f32::from(f.bounds.origin.y) * f.scale,
        ),
        size(
            f32::from(f.bounds.size.width) * f.scale,
            f32::from(f.bounds.size.height) * f.scale,
        ),
    );
    let small =
        f.tappable && (f.bounds.size.width < f.min_touch || f.bounds.size.height < f.min_touch);
    let ratio = f.text.map(|(fg, ground, font, bold)| {
        let min = match (bold && font >= px(BOLD_TEXT_MINIMUM_SIZE))
            || font >= px(LARGE_TEXT_MINIMUM_SIZE)
        {
            true => MINIMUM_RATIO_LARGE_TEXT,
            false => MINIMUM_RATIO_NORMAL_TEXT,
        };
        (contrast(ground.blend(fg), ground), min)
    });
    let over = (f.content.width - f.bounds.size.width).max(f.content.height - f.bounds.size.height);
    [
        small.then_some(Finding::SmallTarget {
            size: f.bounds.size,
            min: f.min_touch,
        }),
        ratio
            .filter(|(ratio, min)| ratio < min)
            .map(|(ratio, min)| Finding::LowContrast { ratio, min }),
        (over > px(FIT_EPSILON)).then_some(Finding::Overflow { by: over }),
        off_grid_edge(&device).map(|edge| Finding::OffGrid { edge }),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The side panel's width as GPUI reserves it (`Window::draw_roots`): 30 rem, at most half the window.
fn panel_width(window: &Window) -> Pixels {
    (window.rem_size() * 30.).min(window.viewport_size().width / 2.)
}

/// The family of the window's text. GPUI draws the panel outside the root, whose family it does not inherit, and in a
/// browser GPUI's own default is no font.
fn family(window: &Window, cx: &App) -> Option<SharedString> {
    Root::read(window, cx).ok()?.family().cloned()
}

/// What the inspector paints over the app, its labels in `family`. Deferred: the panel scrolls, so it clips what is painted
/// inside it to itself. GPUI gives a deferred element's paint no text style, so it is set here.
fn over_the_app(
    family: Option<SharedString>,
    paint: impl FnOnce(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let style = TextStyleRefinement {
        font_family: family,
        ..TextStyleRefinement::default()
    };
    let paint = move |window: &mut Window, cx: &mut App| {
        window.with_text_style(Some(style), |window| paint(window, cx))
    };
    deferred(
        canvas(|_, _, _| {}, move |_, _, window, cx| paint(window, cx))
            .absolute()
            .size_0(),
    )
}

/// GPUI's side panel while the inspector is open: the mode, the picked element's rows (from [`picked`]) and the
/// window-wide stack overlay.
fn panel(
    inspector: &mut gpui::Inspector,
    window: &mut Window,
    cx: &mut Context<gpui::Inspector>,
) -> AnyElement {
    let id = window.window_handle().window_id();
    if inspection(cx).is_some_and(|inspection| !inspection.open.contains_key(&id)) {
        // GPUI opens it picking, when nothing but the pick gets a click, this panel's buttons included.
        inspector.stop_picking();
    }
    let mode = InspectorMode::of(inspector);
    let (records, tokens) = match inspection(cx) {
        Some(inspection) => {
            // GPUI runs the panel only while its inspector is open: with no entry it just opened, so make one and draw
            // once more for the stacks to report.
            let entry = inspection.open.entry(id).or_insert_with(|| {
                window.on_next_frame(|window, _| window.refresh());
                OpenWindow::new()
            });
            let edit = std::mem::replace(&mut entry.edit, style_edit::Edit::Idle);
            entry.edit = edit.follow(&mode);
            (std::mem::take(&mut entry.records), inspection.tokens)
        }
        None => (Vec::new(), InspectorTokens::derive()),
    };
    watch(id, WatchEvent::Panel, window, cx);
    let culprits: Vec<(Bounds<Pixels>, Pixels)> = records
        .iter()
        .flat_map(|r| {
            r.children
                .iter()
                .map(|c| (*c, overhang(r.bounds, *c)))
                .filter(|(_, by)| *by > px(FIT_EPSILON))
        })
        .collect();
    let summary = format!(
        "{} stacks on screen, {} children overflow their stack",
        records.len(),
        culprits.len()
    );
    let overlay = over_the_app(family(window, cx), move |window, cx| {
        for r in &records {
            for band in bands(r.bounds, r.padding) {
                window.paint_quad(fill(band, tokens.padding));
            }
            for pair in r.children.windows(2) {
                if let Some(gap) = gap_between(pair[0], pair[1]) {
                    window.paint_quad(fill(gap, tokens.gap));
                }
            }
        }
        for (child, by) in &culprits {
            outline_outside(window, *child, tokens.flag);
            let text = Finding::Overflow { by: *by }.text();
            let text_px = f32::from(tokens.text_size);
            label(
                window,
                cx,
                child.origin,
                &text,
                text_px,
                tokens.flag,
                Some(tokens.flag_ground),
            );
        }
    });
    let ink = blueprint_ink(cx);
    let (title, hint) = match &mode {
        InspectorMode::Off | InspectorMode::Open => {
            ("Layout inspector", format!("{TOGGLE_KEY} closes."))
        }
        InspectorMode::Hover => (
            "Layout inspector: hover",
            // GPUI hands the pointer to nothing else meanwhile, this panel included.
            format!("Click an element to pin it. Scroll to pick deeper, {TOGGLE_KEY} closes."),
        ),
        InspectorMode::Pinned(_) => ("Layout inspector: pinned", format!("{TOGGLE_KEY} closes.")),
    };
    let pick = match mode {
        InspectorMode::Open => Some("Pick an element"),
        InspectorMode::Pinned(_) => Some("Pick another"),
        InspectorMode::Off | InspectorMode::Hover => None,
    }
    .map(|name| {
        div()
            .id("inspector-pick")
            .cursor_pointer()
            .px(tokens.space)
            .py(tokens.space / 2.)
            .border_1()
            .border_color(ink.tick)
            .rounded(tokens.space / 2.)
            .child(name)
            .on_click(cx.listener(|inspector, _, _, cx| {
                inspector.start_picking();
                cx.notify();
            }))
    });
    let rows = inspector.render_inspector_states(window, cx);
    #[cfg(debug_assertions)]
    let (top, rows) = (
        dev_panel::top(tokens, &ink, window, cx),
        match dev_panel::content(tokens, &ink, window, cx) {
            Some(content) => vec![content],
            None => rows,
        },
    );
    let panel = div()
        .id("inspector-panel")
        .when_some(family(window, cx), |panel, family| {
            panel.font_family(family)
        })
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(tokens.space)
        .p(tokens.space)
        .bg(ink.ground)
        .text_color(ink.text)
        .text_size(tokens.text_size)
        .child(overlay);
    #[cfg(debug_assertions)]
    let panel = panel.child(top);
    panel
        .child(title)
        .child(div().text_color(ink.tick).child(hint))
        .children(pick)
        .children(rows)
        .child(div().text_color(ink.tick).child(summary))
        .into_any_element()
}

/// The picked element's rows, and its overlay: rulers from its origin, its outline, padding, baselines and flags.
fn picked(
    id: InspectorElementId,
    state: &DivInspectorState,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let tokens = cx
        .try_global::<Inspection>()
        .map_or(InspectorTokens::derive(), |inspection| inspection.tokens);
    let theme = Theme::try_global(cx).ok();
    let style = &state.base_style;
    let bounds = state.bounds;
    let rem = window.rem_size();
    let padding = padding_px(&style.padding, bounds.size.width, rem);
    let gap = |len| length_px(len, bounds.size.width, rem);
    let mut text = window.text_style();
    if let Some(family) = family(window, cx) {
        text.font_family = family;
    }
    text.refine(&style.text);
    let font = text.font_size.to_pixels(rem);
    let line = text.line_height_in_pixels(rem);
    let ground = style
        .background
        .as_ref()
        .and_then(|fill| fill.color())
        .and_then(|bg| bg.as_solid())
        .or(theme.map(|theme| theme.colors.background));
    let facts = Facts {
        bounds,
        content: state.content_size,
        scale: window.scale_factor(),
        tappable: style.mouse_cursor == Some(CursorStyle::PointingHand),
        text: style
            .text
            .color
            .zip(ground)
            .map(|(fg, ground)| (fg, ground, font, text.font_weight >= FontWeight::BOLD)),
        min_touch: theme.map_or(px(ElasticBase::DEFAULT.target), |theme| {
            theme.size.min_touch_target
        }),
    };
    let flags = findings(&facts);
    // Baselines only for an element that sets its own text: a plain container's would mark nothing.
    let baselines = (style.text.font_size.is_some() || style.text.color.is_some()).then(|| {
        let font_id = window.text_system().resolve_font(&text.font());
        let ascent = window.text_system().ascent(font_id, font);
        let descent = window.text_system().descent(font_id, font);
        // GPUI's line layout: the glyphs sit centred in the line height (text_system/line.rs, `baseline_offset`).
        (line - ascent - descent) / 2. + ascent
    });
    let location = id.path.source_location;
    let rows = [
        format!("{}:{}", location.file(), location.line()),
        format!(
            "{:.1}, {:.1}  {:.1} × {:.1}",
            f32::from(bounds.origin.x),
            f32::from(bounds.origin.y),
            f32::from(bounds.size.width),
            f32::from(bounds.size.height)
        ),
        format!(
            "content {:.1} × {:.1}",
            f32::from(state.content_size.width),
            f32::from(state.content_size.height)
        ),
        format!(
            "padding {:.1} {:.1} {:.1} {:.1}",
            f32::from(padding.top),
            f32::from(padding.right),
            f32::from(padding.bottom),
            f32::from(padding.left)
        ),
        format!(
            "gap {:.1} × {:.1}",
            f32::from(gap(style.gap.width)),
            f32::from(gap(style.gap.height))
        ),
        format!("font {:.1} / line {:.1}", f32::from(font), f32::from(line)),
    ];
    let flag_rows: Vec<String> = flags.iter().map(Finding::text).collect();
    let resolve = style_edit::Resolve {
        size: bounds.size,
        rem,
        font,
    };
    let ink = blueprint_ink(cx);
    let editor = style_edit::editor(&id, state, resolve, tokens, &ink, window, cx);
    let overlay = over_the_app(family(window, cx), move |window, cx| {
        let flagged = !flags.is_empty();
        for band in bands(bounds, padding) {
            window.paint_quad(fill(band, tokens.padding));
        }
        if let Some(first) = baselines {
            let top = bounds.top() + padding.top;
            let bottom = bounds.bottom() - padding.bottom;
            let width = bounds.size.width - padding.left - padding.right;
            let one = px(1. / window.scale_factor());
            let mut y = top + first;
            while y < bottom && line > px(0.) {
                let at = point(bounds.left() + padding.left, y);
                hair(window, Bounds::new(at, size(width, one)), tokens.baseline);
                y += line;
            }
        }
        let color = if flagged { tokens.flag } else { tokens.bounds };
        outline_outside(window, bounds, color);
        // Stacked under the element, one label line apart.
        let text_px = f32::from(tokens.text_size);
        for (i, finding) in flags.iter().enumerate() {
            let at = point(
                bounds.left(),
                bounds.bottom() + px(text_px * LABEL_LINE * i as f32),
            );
            label(
                window,
                cx,
                at,
                &finding.text(),
                text_px,
                tokens.flag,
                Some(tokens.flag_ground),
            );
        }
        // Rulers along the window's top and left, numbered from the element's origin.
        let ink = blueprint_ink(cx);
        // Up to the panel, whose title the top ruler would cover.
        let mut view = window.viewport_size();
        view.width -= panel_width(window);
        let cursor = Some(window.mouse_position());
        let top = Bounds::new(point(px(0.), px(0.)), size(view.width, tokens.ruler));
        let left = Bounds::new(point(px(0.), tokens.ruler), size(tokens.ruler, view.height));
        paint_ruler(
            window,
            cx,
            top,
            Axis::Horizontal,
            bounds.left(),
            cursor,
            &ink,
        );
        paint_ruler(window, cx, left, Axis::Vertical, bounds.top(), cursor, &ink);
    });
    div()
        .flex()
        .flex_col()
        .gap(tokens.space / 4.)
        .child(overlay)
        .children(rows.into_iter().map(|row| div().child(row)))
        .children(flag_rows.into_iter().map(|row| {
            div()
                .text_color(tokens.flag)
                .bg(tokens.flag_ground)
                .px(tokens.space / 4.)
                .child(row)
        }))
        .children(editor)
        .into_any_element()
}

/// The blueprint inks, dark or light with the app's look: the panel and the rulers are drawn in them.
fn blueprint_ink(cx: &App) -> RulerInk {
    RulerInk::blueprint(
        Theme::try_global(cx).is_ok_and(|theme| theme.appearance == crate::Appearance::Dark),
    )
}
