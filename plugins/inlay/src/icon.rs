use std::sync::Arc;

use parallax::gpui::{AnyElement, IntoElement, Pixels, SharedString, Styled as _, div};
use parallax::icons::{Icon as Drawing, lookup, parse_path};

use crate::value::{Reader, Value};

/// An icon every target can draw: Apple's system symbol by name on iOS and macOS, a stroked drawing elsewhere.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Icon {
    /// SF Symbols' name ("house").
    pub symbol: SharedString,
    /// SVG path data in a 24 by 24 box, stroked 2 wide.
    pub path: SharedString,
}

impl Icon {
    /// Apple's `symbol`, and Parallax's icon `name` (Lucide's: "house") for the other targets, which draw nothing for a
    /// name they don't have.
    pub fn new(symbol: impl Into<SharedString>, name: &str) -> Self {
        let drawing = lookup(name).map(|icon| icon.paths.join(" ").into());
        Self {
            symbol: symbol.into(),
            path: drawing.unwrap_or_default(),
        }
    }

    /// A drawing of the app's own instead.
    pub fn path(mut self, path: impl Into<SharedString>) -> Self {
        self.path = path.into();
        self
    }

    /// The drawing, `size` wide, in the text colour around it: for a kind's fallback.
    pub fn draw(&self, size: Pixels) -> AnyElement {
        match parse_path(&self.path) {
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

impl Value for Icon {
    fn put(&self, out: &mut Vec<u8>) {
        self.symbol.put(out);
        self.path.put(out);
    }
    fn take(from: &mut Reader) -> Option<Self> {
        Some(Self {
            symbol: Value::take(from)?,
            path: Value::take(from)?,
        })
    }
}
