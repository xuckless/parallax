//! Paints the field's text (one line, or wrapped lines in a multi-line field), its selection or caret, the composing
//! underline, and the selection overlay (handles, toolbar, magnifier) as plain shapes in the theme's colours; scrolls
//! the text inside the field so the caret stays in view (Flutter's `EditableText` viewport); listens for the
//! selection gestures GPUI delivers outside the field's own mouse-down (docs/text-selection.md).

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    App, AvailableSpace, Bounds, DispatchPhase, Element, ElementId, ElementInputHandler, Entity,
    GlobalElementId, Hsla, InspectorElementId, IntoElement, LayoutId, LongPressEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, PointerDevice,
    ShapedLine, SharedString, Size, Style, TextAlign, TextRun, TouchDragEvent, TouchDragKind,
    TouchDragStart, TouchPhase, UnderlineStyle, Window, WrappedLine, canvas, fill, point, px,
    relative, size,
};
use parallax_ext::text_selection::{
    Affinity, Clipboard, Handle, HandleGeometry, HandleType, Input, MagnifierGeometry, Share,
    TextLayout, TextVisibility, toolbar_origin,
};
use unicode_segmentation::UnicodeSegmentation;

use super::look::{self, Tokens};
use super::{Changes, LineMode, Reveal, TOOLBAR, TextField, ToolbarAction};

/// The masking character, one per character of a secure field's text: the one GPUI's accessibility tree uses
/// (patch 0081).
const MASK: char = gpui::PASSWORD_MASKING_CHARACTER;

/// Flutter's `EditableText.scrollPadding` default (`EdgeInsets.all(20)`): the room kept around the caret when a
/// focused field is scrolled into view.
const SCROLL_PADDING: Pixels = px(20.);

/// A byte offset in the field's text as one in the text drawn: the same, or as many masks as characters before it.
pub(super) fn shown_offset(visibility: TextVisibility, content: &str, offset: usize) -> usize {
    match visibility {
        TextVisibility::Plain => offset,
        TextVisibility::Obscured => content[..offset].chars().count() * MASK.len_utf8(),
    }
}

/// A byte offset in the text drawn as one in the field's text, at a grapheme boundary: the shaper's index for a
/// point may fall inside a cluster (between a letter and its combining mark, inside a character's bytes), where no
/// caret may stand. Inside one, its start.
fn content_offset(visibility: TextVisibility, content: &str, shown: usize) -> usize {
    let offset = match visibility {
        TextVisibility::Plain => shown.min(content.len()),
        TextVisibility::Obscured => content
            .char_indices()
            .nth(shown / MASK.len_utf8())
            .map_or(content.len(), |(index, _)| index),
    };
    content
        .grapheme_indices(true)
        .map(|(index, _)| index)
        .chain([content.len()])
        .take_while(|index| *index <= offset)
        .last()
        .unwrap_or(0)
}

/// The text drawn for `content`.
fn shown_text(visibility: TextVisibility, content: &str) -> SharedString {
    match visibility {
        TextVisibility::Plain => content.to_string().into(),
        TextVisibility::Obscured => content.chars().map(|_| MASK).collect::<String>().into(),
    }
}

/// One visual row of shaped text, in offsets of the text drawn: a hard line, or a piece of one its wrap made.
#[derive(Debug, Clone, Copy)]
pub(super) struct Row {
    pub start: usize,
    pub end: usize,
    /// Its hard line (paragraph) in `Shaped::paragraphs`.
    paragraph: usize,
    /// Where it starts in its paragraph's unwrapped layout.
    x0: Pixels,
}

/// The text drawn, shaped: one wrapped line per hard line, and the rows they make, `line_height` apart.
pub(super) struct Shaped {
    /// Each hard line's start in the text drawn, and its layout.
    paragraphs: Vec<(usize, WrappedLine)>,
    pub rows: Vec<Row>,
    pub line_height: Pixels,
    /// The widest row.
    pub width: Pixels,
}

impl Shaped {
    /// Shapes `text` in `runs`; wraps at `wrap_width` when given (a multi-line field).
    fn new(
        text: SharedString,
        runs: &[TextRun],
        font_size: Pixels,
        wrap_width: Option<Pixels>,
        line_height: Pixels,
        window: &Window,
    ) -> Self {
        let lines = window
            .text_system()
            .shape_text(text, font_size, runs, wrap_width, None)
            .unwrap_or_default();
        let mut paragraphs = Vec::new();
        let mut rows = Vec::new();
        let mut start = 0;
        for (paragraph, line) in lines.into_iter().enumerate() {
            let layout = &line.unwrapped_layout;
            let breaks: Vec<usize> = line
                .wrap_boundaries()
                .iter()
                .map(|wrap| layout.runs[wrap.run_ix].glyphs[wrap.glyph_ix].index)
                .collect();
            let starts = std::iter::once(0).chain(breaks.iter().copied());
            let ends = breaks.iter().copied().chain(std::iter::once(line.len()));
            for (row_start, row_end) in starts.zip(ends) {
                rows.push(Row {
                    start: start + row_start,
                    end: start + row_end,
                    paragraph,
                    x0: layout.x_for_index(row_start),
                });
            }
            let next = start + line.len() + 1;
            paragraphs.push((start, line));
            start = next;
        }
        let mut shaped = Self {
            paragraphs,
            rows,
            line_height,
            width: px(0.),
        };
        shaped.width = (0..shaped.rows.len())
            .map(|row| shaped.x(row, shaped.rows[row].end))
            .fold(px(0.), Pixels::max);
        shaped
    }

    /// The text drawn.
    #[cfg(test)]
    pub fn text(&self) -> String {
        let lines: Vec<&str> = self
            .paragraphs
            .iter()
            .map(|(_, line)| line.text.as_ref())
            .collect();
        lines.join("\n")
    }

    /// The rows' total height.
    pub fn height(&self) -> Pixels {
        self.line_height * self.rows.len().max(1) as f32
    }

    /// The row an offset's caret sits on: at a soft wrap, `Upstream` is the end of the row before it, `Downstream`
    /// the start of the row after it.
    fn row_of(&self, shown: usize, affinity: Affinity) -> usize {
        let last_of_paragraph = |row: usize| {
            self.rows
                .get(row + 1)
                .is_none_or(|next| next.paragraph != self.rows[row].paragraph)
        };
        let downstream = self.rows.iter().enumerate().position(|(index, row)| {
            shown >= row.start
                && (shown < row.end || (shown == row.end && last_of_paragraph(index)))
        });
        let upstream = self
            .rows
            .iter()
            .position(|row| shown > row.start && shown <= row.end);
        match affinity {
            Affinity::Upstream => upstream.or(downstream),
            Affinity::Downstream => downstream.or(upstream),
        }
        .unwrap_or(self.rows.len().saturating_sub(1))
    }

    /// `shown`'s x on `row`, from the row's start.
    fn x(&self, row: usize, shown: usize) -> Pixels {
        let row = self.rows[row];
        let (start, line) = &self.paragraphs[row.paragraph];
        line.unwrapped_layout
            .x_for_index(shown.saturating_sub(*start))
            - row.x0
    }

    /// The offset on `row` closest to `x` (from the row's start).
    fn index_at(&self, row: usize, x: Pixels) -> usize {
        let row = self.rows[row];
        let (start, line) = &self.paragraphs[row.paragraph];
        (start + line.unwrapped_layout.closest_index_for_x(x + row.x0)).clamp(row.start, row.end)
    }

    /// Paints every hard line, its first row at `origin` plus its rows' offset.
    fn paint(&self, origin: Point<Pixels>, window: &mut Window, cx: &mut App) {
        for (paragraph, (_, line)) in self.paragraphs.iter().enumerate() {
            let first = self
                .rows
                .iter()
                .position(|row| row.paragraph == paragraph)
                .unwrap_or(0);
            let at = point(origin.x, origin.y + self.line_height * first as f32);
            if let Err(error) = line.paint(at, self.line_height, TextAlign::Left, None, window, cx)
            {
                log::error!("cannot paint the text field: {error:#}");
            }
        }
    }
}

/// The shaped text as `parallax_ext`'s layout: byte offsets into the field's text, words by Unicode's rules, the
/// rows scrolled to `origin`.
pub(super) struct ShapedField<'a> {
    pub content: &'a str,
    /// `None` while the placeholder shows.
    pub shaped: Option<&'a Shaped>,
    /// The field's text area on screen (`paintBounds`).
    pub bounds: Bounds<Pixels>,
    /// Where the text's first row starts on screen: `bounds`' origin less the scroll.
    pub origin: Point<Pixels>,
    pub visibility: TextVisibility,
}

impl ShapedField<'_> {
    /// `offset` may sit inside a character: Flutter's `_moveToTextBoundary` steps one unit back from the text's end.
    fn shown(&self, offset: usize) -> usize {
        shown_offset(
            self.visibility,
            self.content,
            self.content.floor_char_boundary(offset),
        )
    }

    /// The caret's top-left at `offset`, from the text's origin.
    pub(super) fn local(&self, offset: usize, affinity: Affinity) -> Point<Pixels> {
        self.shaped.map_or(Point::default(), |shaped| {
            let shown = self.shown(offset);
            let row = shaped.row_of(shown, affinity);
            point(shaped.x(row, shown), shaped.line_height * row as f32)
        })
    }

    fn line_height(&self) -> Pixels {
        self.shaped
            .map_or(self.bounds.size.height, |shaped| shaped.line_height)
    }

    /// `offset`'s row, as an index.
    fn row(&self, offset: usize) -> usize {
        self.shaped.map_or(0, |shaped| {
            shaped.row_of(self.shown(offset), Affinity::Downstream)
        })
    }

    /// How many rows the field shows at once (at least one): a page.
    pub(super) fn page_rows(&self) -> usize {
        ((self.bounds.size.height / self.line_height()).floor() as usize).max(1)
    }

    /// The offset `rows` rows above (negative) or below `offset`, at `x` (from the text's start) or `offset`'s own;
    /// `None` past the first or last row. Returns the x used, so a run of vertical moves keeps its column (Flutter's
    /// `VerticalCaretMovementRun`).
    pub(super) fn vertical(
        &self,
        offset: usize,
        rows: isize,
        x: Option<Pixels>,
    ) -> Option<(usize, Pixels)> {
        let shaped = self.shaped?;
        let x = x.unwrap_or(self.local(offset, Affinity::Downstream).x);
        let row = self.row(offset).checked_add_signed(rows)?;
        (row < shaped.rows.len()).then(|| {
            let shown = shaped.index_at(row, x);
            (content_offset(self.visibility, self.content, shown), x)
        })
    }

    /// The highlight rectangles for `range`, one per row it covers, on screen; an empty range is its caret's
    /// zero-width rectangle.
    pub(super) fn range_rects(&self, range: Range<usize>) -> Vec<Bounds<Pixels>> {
        let empty = || {
            let caret = self.caret_rect(range.start, Affinity::Downstream);
            vec![Bounds::new(caret.origin, size(px(0.), caret.size.height))]
        };
        let Some(shaped) = self.shaped else {
            return empty();
        };
        let (start, end) = (self.shown(range.start), self.shown(range.end));
        let rects: Vec<_> = shaped
            .rows
            .iter()
            .enumerate()
            .map(|(index, row)| (index, start.max(row.start), end.min(row.end)))
            .filter(|(_, from, to)| from < to)
            .map(|(index, from, to)| {
                let top = self.origin.y + shaped.line_height * index as f32;
                Bounds::from_corners(
                    point(self.origin.x + shaped.x(index, from), top),
                    point(
                        self.origin.x + shaped.x(index, to),
                        top + shaped.line_height,
                    ),
                )
            })
            .collect();
        if rects.is_empty() { empty() } else { rects }
    }
}

impl TextLayout for ShapedField<'_> {
    fn len(&self) -> usize {
        self.content.len()
    }

    fn position_for_point(&self, point: Point<Pixels>) -> usize {
        self.shaped.map_or(0, |shaped| {
            let row = ((point.y - self.origin.y) / shaped.line_height)
                .floor()
                .max(0.) as usize;
            let row = row.min(shaped.rows.len().saturating_sub(1));
            let shown = shaped.index_at(row, point.x - self.origin.x);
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

    fn line_at(&self, offset: usize) -> Range<usize> {
        match self.shaped {
            Some(shaped) => {
                let row = shaped.rows[self.row(offset)];
                content_offset(self.visibility, self.content, row.start)
                    ..content_offset(self.visibility, self.content, row.end)
            }
            None => 0..self.content.len(),
        }
    }

    fn paragraph_at(&self, offset: usize) -> Range<usize> {
        // Inside a character (see `shown`): its start.
        let offset = self.content.floor_char_boundary(offset);
        let start = self.content[..offset]
            .rfind('\n')
            .map_or(0, |index| index + 1);
        let end = self.content[offset..]
            .find('\n')
            .map_or(self.content.len(), |index| offset + index);
        start..end
    }

    fn caret_rect(&self, offset: usize, affinity: Affinity) -> Bounds<Pixels> {
        Bounds::new(
            self.origin + self.local(offset, affinity),
            size(px(2.), self.line_height()),
        )
    }

    fn preferred_line_height(&self) -> Pixels {
        self.line_height()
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
    shaped: Rc<Shaped>,
    /// The visible text area.
    view: Bounds<Pixels>,
    /// How a touch drag on the field competes (`TextField::touch_drag_kind`).
    drag_kind: Option<TouchDragKind>,
    markers: Vec<PaintQuad>,
    caret: Option<Caret>,
    overlay: DrawnOverlay,
}

/// The caret of a focused field with nothing selected: where it stands, and whether this frame of its blink shows it.
/// The IME follows where it stands, lit or not.
#[derive(Clone, Copy)]
struct Caret {
    bounds: Bounds<Pixels>,
    lit: bool,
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
    accent: Hsla,
    toolbar: Hsla,
    toolbar_padding: Pixels,
    toolbar_height: Pixels,
    toolbar_radius: Pixels,
    shape: gpui::CornerShape,
    magnifier: Hsla,
    magnifier_outline: Hsla,
    magnifier_outline_width: Pixels,
    /// The field's padding and border: a long press or touch drag there is the field's.
    margin: Pixels,
}

impl OverlayLook {
    fn of(look: &Tokens) -> Self {
        Self {
            accent: look.accent,
            toolbar: look.toolbar,
            toolbar_padding: look.toolbar_padding,
            toolbar_height: look.toolbar_height,
            toolbar_radius: look.toolbar_radius,
            shape: look.shape,
            magnifier: look.magnifier,
            magnifier_outline: look.magnifier_outline,
            magnifier_outline_width: look.magnifier_outline_width,
            margin: look.padding + look.border_width,
        }
    }
}

/// What the field draws as text this frame: its text (masked when secure) with the composing range underlined, or
/// the placeholder.
fn text_and_runs(
    field: &TextField,
    window: &Window,
    placeholder: Hsla,
) -> (SharedString, Vec<TextRun>) {
    let style = window.text_style();
    let visibility = field.visibility();
    let shown = |offset| shown_offset(visibility, &field.content, offset);
    let (text, color) = if field.content.is_empty() {
        (field.placeholder.clone(), placeholder)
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
    let runs = match (&field.marked, field.content.is_empty()) {
        (Some(marked), false) => {
            let marked = shown(marked.start)..shown(marked.end);
            vec![
                run(marked.start, None),
                run(marked.len(), underline),
                run(text.len() - marked.end, None),
            ]
        }
        (Some(_), true) | (None, _) => vec![run(text.len(), None)],
    }
    .into_iter()
    .filter(|run| run.len > 0)
    .collect();
    (text, runs)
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
        // The text's whole size: the scroll view around it (render) shows a window of it. Wrapped text is the
        // field's width and as tall as its rows.
        let line_height = window.line_height();
        let field = self.field.read(cx);
        let parts = field.part_looks(window, cx);
        let (text, runs) = text_and_runs(field, window, parts.placeholder);
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let mut style = Style::default();
        if let LineMode::Single = field.line_mode() {
            // As wide as its text (at least the field): the scroll view clips and scrolls it.
            let shaped = Shaped::new(text, &runs, font_size, None, line_height, window);
            style.size.width = (shaped.width + parts.caret_width).into();
            style.min_size.width = relative(1.).into();
            style.size.height = line_height.into();
            style.flex_shrink = 0.;
            return (window.request_layout(style, [], cx), ());
        }
        style.size.width = relative(1.).into();
        let layout = window.request_measured_layout(style, move |known, available, window, _| {
            let width = known.width.or(match available.width {
                AvailableSpace::Definite(width) => Some(width),
                AvailableSpace::MinContent | AvailableSpace::MaxContent => None,
            });
            let shaped = Shaped::new(text.clone(), &runs, font_size, width, line_height, window);
            size(width.unwrap_or(shaped.width), shaped.height())
        });
        (layout, ())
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
        let field = self.field.read(cx);
        let look = look::tokens(cx, field.editing);
        let parts = field.part_looks(window, cx);
        let visibility = field.visibility();
        let (text, runs) = text_and_runs(field, window, parts.placeholder);
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let wrap_width = match field.line_mode() {
            LineMode::Single => None,
            LineMode::Multi { .. } => Some(bounds.size.width),
        };
        let shaped = Rc::new(Shaped::new(
            text,
            &runs,
            font_size,
            wrap_width,
            window.line_height(),
            window,
        ));
        let focused = field.focus_handle.is_focused(window);
        let showing = (!field.content.is_empty()).then_some(&*shaped);
        // The field's visible text area: the scroll view's bounds (this element is the whole text, scrolled).
        let view = match field.scroll.bounds() {
            view if view.size.width > px(0.) => view,
            _ => bounds,
        };
        let layout = ShapedField {
            content: &field.content,
            shaped: showing,
            bounds: view,
            origin: bounds.origin,
            visibility,
        };
        let caret_width = parts.caret_width;
        // Keep the caret in view: the scroll view around the text reveals it, then the ones around the field
        // (patch 0111). On focus, an edit or the keyboard's inset changing, the field is shown with Flutter's
        // `scrollPadding` (`showOnScreen`); the scroll views keep it above the on-screen keyboard (patch 0268).
        let ime = window.insets().ime.bottom;
        // Focus just came: no caret was painted for the IME last frame.
        let focus_came = focused && field.ime_caret.is_none();
        let caret_rect = layout.caret_rect(field.selection.extent, Affinity::Downstream);
        let caret_rect = Bounds::new(caret_rect.origin, size(caret_width, caret_rect.size.height));
        // Only a focused field reveals its caret (Flutter's `EditableText` schedules `showOnScreen` only with focus):
        // an unfocused field whose text was set (a colour picker's hex, a spin button's value) must not scroll the
        // page around it on its first frame.
        let on_screen = focus_came || field.reveal == Reveal::OnScreen || ime != field.ime_inset;
        match (focused, on_screen, field.reveal) {
            (true, true, _) => {
                let padded = caret_rect.dilate(SCROLL_PADDING);
                // The padding above and below only: sideways the text's own scroll view shows just the caret.
                window.request_autoscroll(Bounds::from_corners(
                    point(caret_rect.left(), padded.top()),
                    point(caret_rect.right(), padded.bottom()),
                ));
            }
            (true, false, Reveal::Caret | Reveal::OnScreen) => {
                window.request_autoscroll(caret_rect)
            }
            (true, false, Reveal::Idle) | (false, _, _) => {}
        }
        let selected = field.selected();
        let caret_placed = focused && selected.is_empty();
        let caret_lit = field.blink.read(cx).visible();
        let markers = match selected.is_empty() {
            true => Vec::new(),
            false => layout
                .range_rects(selected.clone())
                .into_iter()
                .map(|rect| fill(rect, parts.selection))
                .collect(),
        };
        let caret = caret_placed.then_some(Caret {
            bounds: caret_rect,
            lit: caret_lit,
        });
        let drag_kind = field.touch_drag_kind();
        let engine_field = field.engine_field(window);
        let overlay = field
            .selection_ui
            .as_ref()
            .filter(|_| field.editing.selects())
            .map(|engine| (engine, engine.overlay(&engine_field, &layout)));
        let changes_allowed =
            |changes: Changes| changes == Changes::Nothing || field.editing.edits();
        let style = window.text_style();
        let (handles, toolbar, magnifier) = match overlay {
            Some((engine, overlay)) => (
                overlay.handles,
                overlay.toolbar.map_or_else(Vec::new, |anchors| {
                    let clipboard = match cx
                        .read_clipboard(gpui::ClipboardKind::Standard)
                        .and_then(|item| item.text())
                    {
                        Some(_) => Clipboard::Pasteable,
                        None => Clipboard::NotPasteable,
                    };
                    // Share: a share sheet, and more than spaces selected (Flutter's `shareEnabled`).
                    let share = match (
                        cx.has_global::<super::ShareText>(),
                        field.content[field.selected()].trim().is_empty(),
                    ) {
                        (true, false) => Share::Available,
                        (true, true) | (false, _) => Share::Unavailable,
                    };
                    let buttons = engine.toolbar_buttons(&engine_field, &layout, clipboard, share);
                    let labels: Vec<_> = buttons
                        .iter()
                        .filter_map(|button| TOOLBAR.iter().find(|(kind, ..)| kind == button))
                        .filter(|(.., changes)| changes_allowed(*changes))
                        .map(|(_, label, action, _)| {
                            let runs = [TextRun {
                                len: label.len(),
                                font: style.font(),
                                color: look.on_toolbar,
                                background_color: None,
                                underline: None,
                                strikethrough: None,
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
            look: OverlayLook {
                accent: parts.caret,
                ..OverlayLook::of(&look)
            },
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
            shaped,
            view,
            drag_kind,
            markers,
            caret,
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
        let (focus_handle, editing, caret_color) = {
            let field = self.field.read(cx);
            let parts = field.part_looks(window, cx);
            (field.focus_handle.clone(), field.editing, parts.caret)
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
        for marker in &prepaint.markers {
            window.paint_quad(marker.clone());
        }
        if let Some(Caret {
            bounds: caret,
            lit: true,
        }) = prepaint.caret
        {
            // On whole device pixels, so the caret is the same crisp bar at every position (owner's baseline).
            let scale = window.scale_factor();
            let whole = |v: Pixels| px((f32::from(v) * scale).round() / scale);
            let edge = |from: Pixels, to: Pixels| (whole(from), whole(to) - whole(from));
            let ((x, w), (y, h)) = (
                edge(caret.left(), caret.right()),
                edge(caret.top(), caret.bottom()),
            );
            let w = w.max(px(1. / scale));
            window.paint_quad(fill(Bounds::new(point(x, y), size(w, h)), caret_color));
        }
        prepaint.shaped.paint(bounds.origin, window, cx);
        if editing.selects() {
            listen_for_selection_gestures(
                &self.field,
                prepaint.view,
                &prepaint.overlay,
                prepaint.drag_kind,
                window,
            );
        }
        let shaped = prepaint.shaped.clone();
        let caret = focused.then(|| {
            prepaint.caret.map(|caret| caret.bounds).unwrap_or_else(|| {
                Bounds::new(bounds.origin, size(px(0.), prepaint.shaped.line_height))
            })
        });
        let (view, ime) = (prepaint.view, window.insets().ime.bottom);
        let caret_moved = self.field.update(cx, |field, _| {
            // The layout belongs to the content only when the placeholder is not showing.
            field.last_layout = (!field.content.is_empty()).then_some(shaped);
            field.last_bounds = Some(view);
            field.last_origin = bounds.origin;
            field.reveal = Reveal::Idle;
            if focused {
                field.ime_inset = ime;
            }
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
        window.paint_quad(
            fill(bar, look.toolbar)
                .corner_radii(look.toolbar_radius)
                .corner_shape(look.shape),
        );
        for button in &overlay.toolbar {
            // A line the bar's height centres the label in it.
            let origin = point(
                button.bounds.left() + look.toolbar_padding,
                button.bounds.top(),
            );
            if let Err(error) = button.label.paint(
                origin,
                look.toolbar_height,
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
    drag_kind: Option<TouchDragKind>,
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
                        if let Some(kind) = drag_kind {
                            window.compete_for_touch_drag(kind);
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
            // Every field listens: a won drag is this field's only if it started on it and is of the kind it
            // competed with (another kind won for what holds the field).
            (TouchDragStart::PastSlop(won), _)
                if Some(won) != drag_kind || !pressable.contains(&event.start_position) =>
            {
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
