//! The sizing contract of the generic (elastic) widgets (docs/widgets-fluid.md): each one hugs its content or fills
//! its column, down to a minimum derived from its own metrics, up to an opt-in `.max_w(…)`; `.width(…)` still fixes
//! it. Labels painted on a canvas are cut with an ellipsis to the room they have, so a long one never pushes a control
//! off-screen.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Font, Hsla, ShapedLine, SharedString, Styled, TextRun, TruncateFrom, Window, px};

use crate::text_field::elastic::text_width;

/// How a widget takes its width. Each widget's default is its row in docs/widgets-fluid.md.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Width {
    /// As wide as its content, and never squeezed by its siblings (button, badge, bare switch).
    Hug,
    /// The column's width, down to the widget's derived minimum (slider, field, select, labelled switch).
    Fill,
    /// Exactly this many logical px (the `.width(…)` setters), never squeezed.
    Fixed(f32),
}

impl Width {
    /// `Fill` for a labelled row, `Hug` for a bare control: a switch or checkbox with a label is a full-width row
    /// (owner decision, 2026-12-08).
    pub(crate) fn row(label: &str) -> Self {
        match label.is_empty() {
            true => Width::Hug,
            false => Width::Fill,
        }
    }

    /// Sizes `root`: `hug` is its content's width, `min` its derived minimum, `max` the app's cap. Hug and Fixed are
    /// `flex_none`: a control's layout box is what it paints, so siblings cannot squeeze it under its drawing.
    pub(crate) fn apply<E: Styled>(self, root: E, hug: f32, min: f32, max: Option<f32>) -> E {
        let root = match self {
            Width::Hug => root.w(px(hug)).flex_none(),
            Width::Fill => root.w_full().min_w(px(min)),
            Width::Fixed(w) => root.w(px(w)).flex_none(),
        };
        match max {
            Some(max) => root.max_w(px(max)),
            None => root,
        }
    }
}

/// The widths one render measures, shared by its closures: no text is measured twice at one size.
#[derive(Clone)]
pub(crate) struct Ruler {
    font: Font,
    seen: Rc<RefCell<Vec<(SharedString, f32, f32)>>>,
}

impl Ruler {
    /// For text in `font`; one a render.
    pub(crate) fn new(font: Font) -> Self {
        Self {
            font,
            seen: Rc::default(),
        }
    }

    /// The width of `text` on one line at `size`, logical px.
    pub(crate) fn width(&self, window: &Window, text: &str, size: f32) -> f32 {
        let known = |seen: &[(SharedString, f32, f32)]| {
            let row = seen.iter().find(|(t, s, _)| t == text && *s == size);
            row.map(|(_, _, width)| *width)
        };
        if let Some(width) = known(&self.seen.borrow()) {
            return width;
        }
        let text = SharedString::from(text.to_string());
        let width = text_width(window, &text, &self.font, size);
        self.seen.borrow_mut().push((text, size, width));
        width
    }

    /// `text` as it fits `room` logical px: whole, or cut with an ellipsis.
    pub(crate) fn cut(
        &self,
        window: &mut Window,
        text: &SharedString,
        size: f32,
        room: f32,
    ) -> SharedString {
        if self.width(window, text, size) <= room.max(0.) {
            return text.clone();
        }
        let line = cut_line(window, text, &self.font, size, gpui::black(), room);
        let width = f32::from(line.width);
        self.seen
            .borrow_mut()
            .push((line.text.clone(), size, width));
        line.text.clone()
    }
}

/// The widest a label may be for labels as wide as `widths` to share `room`: no limit while they all fit, else the long
/// ones are cut to one width and the short ones stay whole.
pub(crate) fn shared_cap(widths: &[f32], room: f32) -> f32 {
    let mut widths = widths.to_vec();
    widths.sort_by(f32::total_cmp);
    let (mut left, mut n) = (room.max(0.), widths.len() as f32);
    for w in widths {
        if w * n > left {
            return left / n;
        }
        left -= w;
        n -= 1.;
    }
    f32::INFINITY
}

/// `text` shaped on one line at `size`, cut at the end with an ellipsis to fit `room` logical px. Shaped whole first:
/// GPUI's cut sums advances without kerning, so text that fits as shaped is kept whole (as GPUI's own text element).
pub(crate) fn fitted_line(
    window: &mut Window,
    text: &SharedString,
    font: &Font,
    size: f32,
    color: Hsla,
    room: f32,
) -> ShapedLine {
    let run = |len: usize| TextRun {
        len,
        font: font.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let whole = window
        .text_system()
        .shape_line(text.clone(), px(size), &[run(text.len())], None);
    match f32::from(whole.width) <= room.max(0.) {
        true => whole,
        false => cut_line(window, text, font, size, color, room),
    }
}

/// `text`, wider than `room`, cut to it with an ellipsis.
fn cut_line(
    window: &mut Window,
    text: &SharedString,
    font: &Font,
    size: f32,
    color: Hsla,
    room: f32,
) -> ShapedLine {
    let runs = [TextRun {
        len: text.len(),
        font: font.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    }];
    let (cut, cut_runs) = window
        .text_system()
        .line_wrapper(font.clone(), px(size))
        .truncate_line(
            text.clone(),
            px(room.max(0.)),
            "…",
            &runs,
            TruncateFrom::End,
        );
    let cut_runs = cut_runs.into_owned();
    window
        .text_system()
        .shape_line(cut, px(size), &cut_runs, None)
}
