//! One sign of text in a round or square box, centred by its ink: its capitals' height, not its line box; the edges of
//! its outer letters, not the room a font leaves beside them. Read by `theme.parts.centre_ink` (docs/widgets-parts.md).

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, Font, FontId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, Pixels, ShapedLine, SharedString, Style, TextAlign, TextRun, Window,
    point, px, relative,
};

/// How far right `text` must move for its ink, not its letters' steps, to have the middle of its line: half of what the
/// last letter leaves free less what the first one does. Nothing for a script written right to left, whose outer letters
/// are not its first and last.
pub(crate) fn lean(text: &str, font: FontId, size: Pixels, window: &Window) -> Pixels {
    let ts = window.text_system();
    // The room a letter leaves (before, after) its ink.
    let room = |letter: char| {
        let ink = ts.typographic_bounds(font, size, letter).ok()?;
        let step = ts.advance(font, size, letter).ok()?.width;
        Some((ink.origin.x, step - ink.origin.x - ink.size.width))
    };
    let outer = || Some((room(text.chars().next()?)?.0, room(text.chars().last()?)?.1));
    match text.chars().all(|c| c < '\u{590}') {
        true => outer().map_or(px(0.), |(before, after)| (after - before) / 2.),
        false => px(0.),
    }
}

/// `text` for a flex box that centres it, in the box's text style: when `on` (`theme.parts.centre_ink`) it takes the
/// box's room and paints its ink in the middle, its line on a whole device pixel. A text element's own place is snapped
/// to whole pixels, too coarse for a circle.
pub(crate) fn centred(text: impl Into<SharedString>, on: bool) -> AnyElement {
    let text = text.into();
    match on {
        true => Centred(text).into_any_element(),
        false => text.into_any_element(),
    }
}

struct Centred(SharedString);

struct Shaped {
    line: ShapedLine,
    lean: Pixels,
    cap: Pixels,
}

impl Element for Centred {
    type RequestLayoutState = Option<Shaped>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Option<Shaped>) {
        let text = window.text_style();
        let size = text.font_size.to_pixels(window.rem_size());
        let font: Font = text.font();
        let run = TextRun {
            len: self.0.len(),
            font: font.clone(),
            color: text.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let ts = window.text_system();
        let line = ts.shape_line(self.0.clone(), size, &[run], None);
        let id = ts.resolve_font(&font);
        let shaped = Shaped {
            lean: lean(&self.0, id, size, window),
            cap: ts.cap_height(id, size),
            line,
        };
        let mut style = Style {
            flex_grow: 1.,
            ..Default::default()
        };
        style.size.height = relative(1.).into();
        style.min_size.width = shaped.line.width.into();
        (window.request_layout(style, [], cx), Some(shaped))
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Option<Shaped>,
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        shaped: &mut Option<Shaped>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(Shaped { line, lean, cap }) = shaped.take() else {
            return;
        };
        let (middle, scale) = (bounds.center(), window.scale_factor());
        let foot = px((f32::from(middle.y + cap / 2.) * scale).round() / scale);
        let at = point(middle.x - line.width / 2. + lean, foot - line.ascent);
        let height = line.ascent + line.descent;
        if let Err(error) = line.paint(at, height, TextAlign::Left, None, window, cx) {
            log::warn!("a centred sign: {error}");
        }
    }
}
