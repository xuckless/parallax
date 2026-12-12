//! The view as GPUI paints it: the hole's shape, its layer and who hears the input, per paint.

use std::rc::Rc;

use parallax::gpui::{AnyElement, CornerShape, Corners, IntoElement, NativeView, Pixels};

use crate::hear::Heard;
use crate::host::RustInlay;
use crate::kind::{Input, Layer};

pub(crate) struct Shape {
    pub corners: Corners<Pixels>,
    pub corner_shape: CornerShape,
    pub layer: Layer,
    pub input: Input,
}

/// `rust`: the implementation to tell its size, place, focus and input, where kinds are Rust.
// The fork patch that gives `NativeView` a shape, a layer and its own input lands with its lane; until then the hole
// is square and every view is under GPUI.
pub(crate) fn element(
    view: &NativeView,
    shape: Shape,
    rust: Option<Rc<dyn RustInlay>>,
) -> AnyElement {
    let element = view.clone().into_element();
    match rust {
        Some(rust) => Heard {
            element,
            view: view.clone(),
            rust,
            input: shape.input,
        }
        .into_any_element(),
        None => element.into_any_element(),
    }
}
