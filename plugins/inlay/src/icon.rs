use std::sync::Arc;

use parallax::gpui::{AnyElement, IntoElement, Pixels, SharedString, Styled as _, div};
use parallax::icons::{Icon as Drawing, lookup, parse_path};

use crate::value::{WireReader, WireValue};

/// An icon every target can draw: Apple's system symbol by name on iOS and macOS, a stroked drawing elsewhere.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct InlayIcon {
    /// SF Symbols' name ("house").
    pub apple_symbol: SharedString,
    /// SVG path data in a 24 by 24 box, stroked 2 wide.
    pub svg_path: SharedString,
}

impl InlayIcon {
    /// `apple_symbol` is SF Symbols' name. `lucide_icon` is the name of Parallax's icon (Lucide's: "house") for the
    /// other targets, which draw nothing for a name Parallax doesn't have.
    pub fn new(apple_symbol: impl Into<SharedString>, lucide_icon: &str) -> Self {
        let drawing = lookup(lucide_icon).map(|icon| icon.paths.join(" ").into());
        Self {
            apple_symbol: apple_symbol.into(),
            svg_path: drawing.unwrap_or_default(),
        }
    }

    /// A drawing of the app's own instead.
    pub fn svg_path(mut self, path: impl Into<SharedString>) -> Self {
        self.svg_path = path.into();
        self
    }

    /// The drawing, `size` wide, in the text colour around it: for a kind's fallback.
    pub fn draw_svg_path(&self, size: Pixels) -> AnyElement {
        match parse_path(&self.svg_path) {
            Ok(segments) => Drawing::paths(Arc::from(vec![segments]))
                .size(size)
                .into_any_element(),
            Err(error) => {
                log::warn!("inlay: icon path does not parse: {error}");
                div().size(size).into_any_element()
            }
        }
    }
}

impl WireValue for InlayIcon {
    fn write_to(&self, out: &mut Vec<u8>) {
        self.apple_symbol.write_to(out);
        self.svg_path.write_to(out);
    }
    fn read_from(from: &mut WireReader) -> Option<Self> {
        Some(Self {
            apple_symbol: WireValue::read_from(from)?,
            svg_path: WireValue::read_from(from)?,
        })
    }
}
