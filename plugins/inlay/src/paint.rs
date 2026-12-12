//! The view as GPUI paints it: the hole's shape, its layer and who hears the input, per paint.

use std::rc::Rc;

use parallax::gpui::{
    AnyElement, CornerShape, Corners, IntoElement, NativeView, NativeViewLayer, NativeViewStyle,
    NativeViewTouches, ParentElement as _, Pixels, Size, Styled as _, div,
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
        layer: match shape.layer {
            Layer::Under => NativeViewLayer::Under,
            Layer::Over => NativeViewLayer::Over,
        },
        input: match shape.input {
            Input::Os { claims } => NativeViewTouches::View {
                claims_horizontal: claims.horizontal,
                claims_vertical: claims.vertical,
            },
            Input::App => NativeViewTouches::PassThrough,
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
