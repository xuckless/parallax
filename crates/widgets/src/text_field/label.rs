//! G8: where a floating label sits while it moves from inside the field to the border (docs/widgets-parts.md). Pure:
//! `t` is the float progress, 0 resting inside, 1 sitting on the border.

use gpui::Pixels;

/// The floated label's size against the resting one (Material's 12 against 16).
pub(super) const FLOAT_SCALE: f32 = 0.75;

/// A label's line height against its size.
const LINE: f32 = 1.25;

/// The side padding a notch leaves around the floated label, so the border breaks a little beyond the text.
pub(super) const NOTCH_PADDING: Pixels = gpui::px(4.);

/// One frame of the label.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LabelFrame {
    pub size: Pixels,
    pub line: Pixels,
    /// From the top of the field's padding box (inside its border).
    pub top: Pixels,
}

/// The label at progress `t`: its size from `text_size` to `FLOAT_SCALE` of it, its line centred in the field's
/// `height` at rest and centred on the border's line when floated.
pub(super) fn label_frame(t: f32, text_size: Pixels, height: Pixels, border: Pixels) -> LabelFrame {
    let t = t.clamp(0., 1.);
    let size = text_size + text_size * (FLOAT_SCALE - 1.) * t;
    let line = size * LINE;
    let rest = (height - border * 2. - text_size * LINE) / 2.;
    let floated = -border / 2. - text_size * FLOAT_SCALE * LINE / 2.;
    LabelFrame {
        size,
        line,
        top: rest + (floated - rest) * t,
    }
}
