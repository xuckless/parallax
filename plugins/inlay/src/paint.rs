//! The view as GPUI paints it: the hole's shape, its layer and who hears the input, per paint.

use std::rc::Rc;

use parallax::gpui::{
    AnyElement, CornerShape, Corners, DragAxes, IntoElement, NativeView, NativeViewPointerInput,
    NativeViewStacking, NativeViewStyle, ParentElement as _, Pixels, Size, Styled as _, div,
};

use crate::hear::Heard;
use crate::host::InlayImplementedInRust;
use crate::kind::{Input, Layer};

pub(crate) struct Shape {
    pub corners: Corners<Pixels>,
    pub corner_shape: CornerShape,
    pub layer: Layer,
    pub input: Input,
}

/// `rust`: the implementation to ask for its place in `room`, the inlay's size, and to tell its size, place, focus and
/// input, where kinds are Rust.
pub(crate) fn element(
    view: &NativeView,
    shape: Shape,
    room: Size<Pixels>,
    rust: Option<Rc<dyn InlayImplementedInRust>>,
) -> AnyElement {
    let element = view.styled(NativeViewStyle {
        corner_radii: shape.corners,
        corner_shape: shape.corner_shape,
        stacking: match shape.layer {
            Layer::Under => NativeViewStacking::BelowGpuiContent,
            Layer::Over => NativeViewStacking::AboveGpuiContent,
        },
        pointer_input: match (shape.input, &rust) {
            // A Rust-hosted view's input is the window's: its element passes it on (hear.rs).
            (Input::App, _) | (Input::Os { .. }, Some(_)) => NativeViewPointerInput::PageOnly,
            (Input::Os { claims }, None) => NativeViewPointerInput::SharedWithPage {
                drags_kept_by_view: DragAxes {
                    horizontal: claims.horizontal,
                    vertical: claims.vertical,
                },
            },
        },
    });
    match rust {
        Some(rust) => {
            let place = rust.view_bounds_in_element(room);
            div()
                .absolute()
                .left(place.origin.x)
                .top(place.origin.y)
                .w(place.size.width)
                .h(place.size.height)
                .child(Heard {
                    element,
                    view: view.clone(),
                    rust,
                    input: shape.input,
                })
                .into_any_element()
        }
        None => element.into_any_element(),
    }
}
