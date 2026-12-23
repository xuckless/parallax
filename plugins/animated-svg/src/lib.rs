//! SVG drawings styled and animated by CSS (docs/animated-svg.md): the same markup and the same style sheet a web page
//! uses, drawn by GPUI at any size. A [`Stylesheet`] and the [`Surroundings`] turn markup into a [`Drawing`];
//! [`animated_svg`] shows it.
//!
//! ```
//! use std::sync::Arc;
//! use parallax::{gpui::prelude::*, gpui::{App, IntoElement, px}};
//! use parallax_animated_svg::{Drawing, Error, Stylesheet, Surroundings, animated_svg};
//!
//! const SVG: &str = r#"<svg viewBox="0 0 24 24"><circle class="dot" cx="12" cy="12" r="6"/></svg>"#;
//! const CSS: &str = "
//!     .dot { fill: coral; transform-origin: 12px 12px }
//!     .busy .dot { animation: pulse 1s ease-in-out infinite alternate }
//!     @keyframes pulse { to { transform: scale(1.5) } }
//! ";
//!
//! // Once, or when it changes.
//! fn dot(cx: &App) -> Result<Arc<Drawing>, Error> {
//!     let around = Surroundings::new(cx).inside(".busy")?;
//!     Ok(Arc::new(Drawing::parse(SVG, &Stylesheet::parse(CSS), &around)?))
//! }
//!
//! // In `render`.
//! fn show(dot: &Arc<Drawing>) -> impl IntoElement {
//!     animated_svg("dot", dot.clone()).size(px(48.)).label("Busy")
//! }
//! ```

mod css;
mod drawing;
mod element;
mod paint;

pub use css::sheet::Stylesheet;
pub use drawing::{Drawing, Playback, Surroundings};
pub use element::{AnimatedSvg, Fit, animated_svg};
/// The geometry crate [`Drawing::view_box`] answers in.
pub use kurbo;

/// Why a drawing can't be read. Things that are only not drawn are no error: [`Drawing::skipped`].
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The markup is not XML.
    #[error("svg: {0}")]
    Xml(#[from] roxmltree::Error),
    /// The outermost element is another one.
    #[error("the outermost element is <{0}>, not <svg>")]
    NotSvg(String),
    /// Nothing says how large the drawing is.
    #[error("svg has no viewBox, and no width and height in pixels")]
    NoSize,
    /// A path's `d` can't be read.
    #[error("path data: {0}")]
    Path(String),
    /// A `transform` attribute can't be read.
    #[error("transform attribute `{0}`")]
    Transform(String),
    /// [`Surroundings::inside`] was given something other than one simple selector.
    #[error("`{0}` is not one element's selector, such as `.pet.walking:hover`")]
    Selector(String),
}
