//! The view as GPUI paints it: the hole's shape, its layer and who hears the input, per paint.

use std::rc::Rc;

use parallax::gpui::{
    AnyElement, CornerShape, Corners, IntoElement, NativeView, NativeViewGroup, NativeViewLayer,
    NativeViewStyle, NativeViewTouches, Pixels,
};

use crate::group::Placed;
use crate::host::RustInlay;
use crate::kind::{Input, Layer};

pub(crate) struct Shape {
    pub corners: Corners<Pixels>,
    pub corner_shape: CornerShape,
    pub layer: Layer,
    pub input: Input,
    /// The scroll container the view scrolls with, which the platform moves as one.
    pub group: Option<Placed>,
}

/// `rust`: the implementation to forward input to, where the window hears it (Windows, Wayland).
pub(crate) fn element(
    view: &NativeView,
    shape: Shape,
    _rust: Option<Rc<dyn RustInlay>>,
) -> AnyElement {
    view.styled(NativeViewStyle {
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
            Input::App => NativeViewTouches::Window,
        },
        group: shape.group.map(|group| NativeViewGroup {
            id: group.id.into(),
            viewport: group.viewport,
            offset: group.offset,
        }),
    })
    .into_any_element()
}
