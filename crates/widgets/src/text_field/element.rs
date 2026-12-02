//! Paints the field's one shaped line, its selection or caret, the composing underline, and the selection overlay
//! (handles, toolbar, magnifier) as plain shapes in the theme's colours; listens for the selection gestures GPUI
//! delivers outside the field's own mouse-down (docs/text-selection.md).

use std::ops::Range;

use gpui::{
    App, AvailableSpace, Bounds, DispatchPhase, Element, ElementId, ElementInputHandler, Entity,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, LongPressEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, PointerDevice,
    ShapedLine, SharedString, Size, Style, TextAlign, TextRun, TouchDragEvent, TouchDragStart,
    TouchPhase, UnderlineStyle, Window, canvas, fill, point, px, relative, size,
};
use parallax_ext::text_selection::{
    Affinity, Clipboard, Handle, HandleGeometry, HandleType, Input, MagnifierGeometry, TextLayout,
    TextSelection, TextVisibility, toolbar_origin,
};
use unicode_segmentation::UnicodeSegmentation;

use super::stand_in::{self, Tokens};
use super::{Changes, TOOLBAR, TextField, ToolbarAction};

/// The masking character, one per character of a secure field's text: the one GPUI's accessibility tree uses
/// (patch 0081).
const MASK: char = gpui::PASSWORD_MASKING_CHARACTER;

/// A byte offset in the field's text as one in the text drawn: the same, or as many masks as characters before it.
pub(super) fn shown_offset(visibility: TextVisibility, content: &str, offset: usize) -> usize {
    match visibility {
        TextVisibility::Plain => offset,
        TextVisibility::Obscured => content[..offset].chars().count() * MASK.len_utf8(),
    }
}

/// A byte offset in the text drawn as one in the field's text.
fn content_offset(visibility: TextVisibility, content: &str, shown: usize) -> usize {
    match visibility {
        TextVisibility::Plain => shown,
        TextVisibility::Obscured => content
            .char_indices()
            .nth(shown / MASK.len_utf8())
            .map_or(content.len(), |(index, _)| index),
    }
}

/// The text drawn for `content`.
fn shown_text(visibility: TextVisibility, content: &str) -> SharedString {
    match visibility {
        TextVisibility::Plain => content.to_string().into(),
        TextVisibility::Obscured => content.chars().map(|_| MASK).collect::<String>().into(),
    }
}

/// The shaped line as `parallax_ext`'s layout: one line in `bounds`, byte offsets into the field's text, words by
/// Unicode's rules.
pub(super) struct ShapedField<'a> {
    pub content: &'a str,
    /// `None` while the placeholder shows.
    pub line: Option<&'a ShapedLine>,
    pub bounds: Bounds<Pixels>,
    pub visibility: TextVisibility,
}

impl ShapedField<'_> {
    pub(super) fn x(&self, offset: usize) -> Pixels {
        self.line.map_or(px(0.), |line| {
            line.x_for_index(shown_offset(self.visibility, self.content, offset))
        })
    }
}

impl TextLayout for ShapedField<'_> {
    fn len(&self) -> usize {
        self.content.len()
    }

    fn position_for_point(&self, point: Point<Pixels>) -> usize {
        self.line.map_or(0, |line| {
            let shown = line.closest_index_for_x(point.x - self.bounds.left());
            content_offset(self.visibility, self.content, shown)
        })
    }

    fn word_boundary(&self, offset: usize) -> Range<usize> {
        self.content
            .split_word_bound_indices()
            .map(|(start, word)| start..start + word.len())
            .find(|word| word.contains(&offset))
            .unwrap_or(offset..offset)
    }

    fn line_at(&self, _offset: usize) -> Range<usize> {
        0..self.content.len()
    }

    fn paragraph_at(&self, _offset: usize) -> Range<usize> {
        0..self.content.len()
    }

    // One line: no soft wraps, so both affinities are the same caret.
    fn caret_rect(&self, offset: usize, _: Affinity) -> Bounds<Pixels> {
        Bounds::new(
            point(self.bounds.left() + self.x(offset), self.bounds.top()),
            size(px(2.), self.bounds.size.height),
        )
    }

    fn preferred_line_height(&self) -> Pixels {
        self.bounds.size.height
    }

    fn bounds(&self) -> Bounds<Pixels> {
        self.bounds
    }
}

pub(super) struct TextElement {
    pub field: Entity<TextField>,
}

/// One toolbar button: its label, shaped, and where it sits.
#[derive(Clone)]
struct DrawnButton {
    label: ShapedLine,
    bounds: Bounds<Pixels>,
    action: ToolbarAction,
}

pub(super) struct Prepaint {
    line: ShapedLine,
    marker: PaintQuad,
    overlay: DrawnOverlay,
}

/// The selection overlay as laid out this frame: drawn on top of the window (deferred), and hit-tested by the
/// gesture listeners.
#[derive(Clone)]
struct DrawnOverlay {
    handles: Vec<HandleGeometry>,
    toolbar: Vec<DrawnButton>,
    magnifier: Option<MagnifierGeometry>,
    /// The colours and sizes it is drawn in.
    look: OverlayLook,
}

/// The theme's overlay values.
#[derive(Clone, Copy)]
struct OverlayLook {
    accent: gpui::Hsla,
    toolbar: gpui::Hsla,
    toolbar_padding: Pixels,
    toolbar_height: Pixels,
    toolbar_line_height: Pixels,
    toolbar_radius: Pixels,
    magnifier: gpui::Hsla,
    magnifier_outline: gpui::Hsla,
    magnifier_outline_width: Pixels,
    /// The field's padding and border: a long press or touch drag there is the field's.
    margin: Pixels,
}

impl OverlayLook {
    fn of(look: &Tokens) -> Self {
        Self {
            accent: look.accent,
            toolbar: look.inverse_surface,
            toolbar_padding: look.toolbar_padding,
            toolbar_height: look.toolbar_height,
            toolbar_line_height: look.toolbar_line_height,
            toolbar_radius: look.toolbar_radius,
            magnifier: look.magnifier,
            magnifier_outline: look.magnifier_outline,
            magnifier_outline_width: look.magnifier_outline_width,
            margin: look.padding + look.border_width,
        }
    }
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let look = stand_in::tokens(cx);
        let field = self.field.read(cx);
        let style = window.text_style();
        let visibility = field.visibility();
        let shown = |offset| shown_offset(visibility, &field.content, offset);
        let (text, color) = if field.content.is_empty() {
            (field.placeholder.clone(), look.placeholder)
        } else {
            (shown_text(visibility, &field.content), style.color)
        };
        let run = |len, underline| TextRun {
            len,
            font: style.font(),
            color,
            background_color: None,
            underline,
            strikethrough: None,
        };
        let underline = Some(UnderlineStyle {
            color: Some(color),
            thickness: px(1.),
            wavy: false,
        });
        let runs: Vec<TextRun> = match &field.marked {
            Some(marked) => {
                let marked = shown(marked.start)..shown(marked.end);
                vec![
                    run(marked.start, None),
                    run(marked.len(), underline),
                    run(text.len() - marked.end, None),
                ]
            }
            None => vec![run(text.len(), None)],
        }
        .into_iter()
        .filter(|run| run.len > 0)
        .collect();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(text, font_size, &runs, None);
        let (selected, cursor) = (field.selected(), field.selection.extent);
        let x = |offset| bounds.left() + line.x_for_index(shown(offset));
        let marker = if selected.is_empty() {
            fill(
                Bounds::new(
                    point(x(cursor), bounds.top()),
                    size(look.caret_width, bounds.size.height),
                ),
                look.accent,
            )
        } else {
            fill(
                Bounds::from_corners(
                    point(x(selected.start), bounds.top()),
                    point(x(selected.end), bounds.bottom()),
                ),
                look.selection,
            )
        };
        let layout = ShapedField {
            content: &field.content,
            line: (!field.content.is_empty()).then_some(&line),
            bounds,
            visibility,
        };
        let engine_field = field.engine_field(window);
        let overlay = field
            .selection_ui
            .as_ref()
            .filter(|_| field.editing.selects())
            .map(|engine| (engine, engine.overlay(&engine_field, &layout)));
        let changes_allowed =
            |changes: Changes| changes == Changes::Nothing || field.editing.edits();
        let (handles, toolbar, magnifier) = match overlay {
            Some((engine, overlay)) => (
                overlay.handles,
                overlay.toolbar.map_or_else(Vec::new, |anchors| {
                    let clipboard = match cx.read_from_clipboard().and_then(|item| item.text()) {
                        Some(_) => Clipboard::Pasteable,
                        None => Clipboard::NotPasteable,
                    };
                    let buttons = engine.toolbar_buttons(&engine_field, &layout, clipboard);
                    let labels: Vec<_> = buttons
                        .iter()
                        .filter_map(|button| TOOLBAR.iter().find(|(kind, ..)| kind == button))
                        .filter(|(.., changes)| changes_allowed(*changes))
                        .map(|(_, label, action, _)| {
                            let runs = [TextRun {
                                len: label.len(),
                                color: look.on_inverse_surface,
                                ..run(0, None)
                            }];
                            let label = window.text_system().shape_line(
                                (*label).into(),
                                look.toolbar_text_size,
                                &runs,
                                None,
                            );
                            (label, *action)
                        })
                        .collect();
                    let width = labels
                        .iter()
                        .map(|(label, _)| label.width + look.toolbar_padding * 2.)
                        .fold(px(0.), |sum, width| sum + width);
                    let screen = Bounds::new(Point::default(), window.viewport_size());
                    let origin = toolbar_origin(
                        anchors,
                        Size {
                            width,
                            height: look.toolbar_height,
                        },
                        screen,
                        // The status bar takes touches there (Android draws edge to edge).
                        window.insets().safe_area.top,
                    );
                    let mut x = origin.x;
                    labels
                        .into_iter()
                        .map(|(label, action)| {
                            let width = label.width + look.toolbar_padding * 2.;
                            let bounds =
                                Bounds::new(point(x, origin.y), size(width, look.toolbar_height));
                            x += width;
                            DrawnButton {
                                label,
                                bounds,
                                action,
                            }
                        })
                        .collect()
                }),
                overlay.magnifier,
            ),
            None => (Vec::new(), Vec::new(), None),
        };
        let overlay = DrawnOverlay {
            handles,
            toolbar,
            magnifier,
            look: OverlayLook::of(&look),
        };
        // On top of everything painted after the field: handles and the toolbar hang outside it.
        let drawn = overlay.clone();
        let mut on_top = canvas(
            |_, _, _| {},
            move |_, _, window, cx| paint_overlay(&drawn, window, cx),
        )
        .into_any_element();
        on_top.layout_as_root(AvailableSpace::min_size(), window, cx);
        window.defer_draw(on_top, Point::default(), 1, None);
        Prepaint {
            line,
            marker,
            overlay,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (focus_handle, editing) = {
            let field = self.field.read(cx);
            (field.focus_handle.clone(), field.editing)
        };
        // A disabled field is no input target: no keyboard, IME or selection reaches it.
        if editing.selects() {
            window.handle_input(
                &focus_handle,
                ElementInputHandler::new(bounds, self.field.clone()),
                cx,
            );
        }
        let focused = focus_handle.is_focused(window);
        let selecting = !self.field.read(cx).selection.is_collapsed();
        if focused || selecting {
            window.paint_quad(prepaint.marker.clone());
        }
        if let Err(error) = prepaint.line.paint(
            bounds.origin,
            window.line_height(),
            TextAlign::Left,
            None,
            window,
            cx,
        ) {
            log::error!("cannot paint the text field: {error:#}");
        }
        if editing.selects() {
            listen_for_selection_gestures(&self.field, bounds, &prepaint.overlay, window);
        }
        let line = prepaint.line.clone();
        let caret = focused.then_some(prepaint.marker.bounds);
        let caret_moved = self.field.update(cx, |field, _| {
            // The layout belongs to the content only when the placeholder is not showing.
            field.last_layout = (!field.content.is_empty()).then_some(line);
            field.last_bounds = Some(bounds);
            std::mem::replace(&mut field.ime_caret, caret) != caret
        });
        // A moved caret moves the IME's candidate window (the web puts its IME mirror there). Asked here, after
        // the layout that moved it, so the next frame reads the new bounds.
        if caret_moved && focused {
            window.invalidate_character_coordinates();
        }
    }
}

/// The device of the pointer event being dispatched: a touch or pen's, or the mouse's (the platform reports no
/// source for a real mouse).
pub(super) fn pointer_device(window: &Window) -> PointerDevice {
    window
        .pointer_source()
        .map_or(PointerDevice::Mouse, |source| source.device)
}

/// Draws the overlay `parallax_ext` laid out, as plain shapes: Material's handle (a circle with a square in the
/// quadrant pointing at the text), a bordered loupe (GPUI can't magnify what's behind it), a toolbar.
fn paint_overlay(overlay: &DrawnOverlay, window: &mut Window, cx: &mut App) {
    let look = overlay.look;
    for handle in &overlay.handles {
        let rect = handle.rect;
        let half = rect.size.width / 2.;
        window.paint_quad(fill(rect, look.accent).corner_radii(half));
        let corner = match handle.kind {
            HandleType::Left => {
                Bounds::new(point(rect.left() + half, rect.top()), size(half, half))
            }
            HandleType::Right => Bounds::new(rect.origin, size(half, half)),
            // Points straight up: a square stem on the circle's top.
            HandleType::Collapsed => Bounds::new(
                point(rect.left() + half / 2., rect.top() - half / 2.),
                size(half, half),
            ),
        };
        window.paint_quad(fill(corner, look.accent));
    }
    if let Some(magnifier) = overlay.magnifier {
        window.paint_quad(
            fill(magnifier.rect, look.magnifier)
                .corner_radii(magnifier.rect.size.height / 2.)
                .border_widths(look.magnifier_outline_width)
                .border_color(look.magnifier_outline),
        );
    }
    if let (Some(first), Some(last)) = (overlay.toolbar.first(), overlay.toolbar.last()) {
        let bar = Bounds::from_corners(first.bounds.origin, last.bounds.bottom_right());
        window.paint_quad(fill(bar, look.toolbar).corner_radii(look.toolbar_radius));
        for button in &overlay.toolbar {
            let origin = point(
                button.bounds.left() + look.toolbar_padding,
                button.bounds.top() + (look.toolbar_height - look.toolbar_line_height) / 2.,
            );
            if let Err(error) = button.label.paint(
                origin,
                look.toolbar_line_height,
                TextAlign::Left,
                None,
                window,
                cx,
            ) {
                log::error!("cannot paint the selection toolbar: {error:#}");
            }
        }
    }
}

/// The selection gestures GPUI delivers outside the field's own mouse-down: mouse moves and releases (they may
/// leave the field), the long press and handle drags (touch) and the toolbar's buttons.
fn listen_for_selection_gestures(
    field: &Entity<TextField>,
    bounds: Bounds<Pixels>,
    overlay: &DrawnOverlay,
    window: &mut Window,
) {
    let send = |field: &Entity<TextField>, input, window: &mut Window, cx: &mut App| {
        field.update(cx, |field, cx| field.selection_input(input, window, cx));
    };
    let entity = field.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && event.pressed_button == Some(MouseButton::Left) {
            send(
                &entity,
                Input::Move {
                    position: event.position,
                },
                window,
                cx,
            );
        }
    });
    let entity = field.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
            send(&entity, Input::Up, window, cx);
        }
    });
    // The field's text area plus its padding: where a long press selects.
    let pressable = bounds.dilate(overlay.look.margin);
    let entity = field.clone();
    window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        let input = match event.phase {
            TouchPhase::Started if pressable.contains(&event.start_position) => {
                // Claims the press, so its moves follow.
                window.prevent_default();
                cx.stop_propagation();
                Input::LongPressStart {
                    position: event.start_position,
                }
            }
            TouchPhase::Started => return,
            TouchPhase::Moved => Input::LongPressMove {
                position: event.position,
            },
            TouchPhase::Ended => Input::LongPressEnd,
            TouchPhase::Cancelled => Input::Cancel,
        };
        send(&entity, input, window, cx);
    });
    let hits: Vec<(Handle, Bounds<Pixels>)> = overlay
        .handles
        .iter()
        .map(|handle| (handle.handle, handle.hit))
        .collect();
    // The toolbar sits above the handles (Flutter inserts it after them), so its buttons win a touch both reach.
    let on_toolbar: Vec<Bounds<Pixels>> =
        overlay.toolbar.iter().map(|button| button.bounds).collect();
    let entity = field.clone();
    window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        // A touch claimed at down is a handle's (the engine tells its tap from its drag); a drag won past the slop
        // moves the caret (or selects).
        let input = match (event.start, event.phase) {
            (TouchDragStart::Down, TouchPhase::Started) => {
                let toolbar = on_toolbar
                    .iter()
                    .any(|button| button.contains(&event.start_position));
                let handle = hits
                    .iter()
                    .find(|(_, hit)| hit.contains(&event.start_position));
                match (toolbar, handle) {
                    // Claims the touch: a touch on a handle never becomes a field tap or a scroll, as Flutter's
                    // handle sits in its own overlay arena.
                    (false, Some(&(handle, _))) => {
                        window.prevent_default();
                        cx.stop_propagation();
                        Input::HandleDown {
                            handle,
                            position: event.start_position,
                            touch_slop: window.gesture_tuning().touch_slop,
                        }
                    }
                    // Competes, as Flutter's tap-and-drag recognizer does: taps and long presses stay the
                    // field's until the touch passes the drag's slop.
                    (false, None) if pressable.contains(&event.start_position) => {
                        let kind = entity
                            .read(cx)
                            .selection_ui
                            .as_ref()
                            .map(TextSelection::touch_drag_kind);
                        if let Some(kind) = kind {
                            window.compete_for_touch_drag(kind);
                            cx.stop_propagation();
                        }
                        return;
                    }
                    (true, _) | (false, None) => return,
                }
            }
            (TouchDragStart::Down, TouchPhase::Moved) => Input::HandleMove {
                position: event.position,
            },
            (TouchDragStart::Down, TouchPhase::Ended) => Input::HandleUp,
            (TouchDragStart::Down, TouchPhase::Cancelled) => Input::Cancel,
            // Every field listens: a won drag is this field's only if it started on it.
            (TouchDragStart::PastSlop(_), _) if !pressable.contains(&event.start_position) => {
                return;
            }
            // Won: GPUI judged the slop, so the engine starts the drag at once.
            (TouchDragStart::PastSlop(_), TouchPhase::Started) => {
                cx.stop_propagation();
                Input::DragWon {
                    origin: event.start_position,
                    position: event.position,
                    device: pointer_device(window),
                }
            }
            (TouchDragStart::PastSlop(_), TouchPhase::Moved) => Input::Move {
                position: event.position,
            },
            (TouchDragStart::PastSlop(_), TouchPhase::Ended) => Input::Up,
            (TouchDragStart::PastSlop(_), TouchPhase::Cancelled) => Input::Cancel,
        };
        send(&entity, input, window, cx);
    });
    let buttons: Vec<_> = overlay
        .toolbar
        .iter()
        .map(|button| (button.bounds, button.action))
        .collect();
    let entity = field.clone();
    // Capture: the toolbar sits over other elements, and its press must not reach them.
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase != DispatchPhase::Capture {
            return;
        }
        if let Some(&(_, action)) = buttons
            .iter()
            .find(|(bounds, _)| bounds.contains(&event.position))
        {
            cx.stop_propagation();
            entity.update(cx, |field, cx| action(field, window, cx));
        }
    });
}
