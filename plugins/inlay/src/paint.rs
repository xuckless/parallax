//! The view as GPUI paints it: the hole's shape, its layer and who hears the input, per paint.

use std::rc::Rc;

use parallax::gpui::{AnyElement, CornerShape, Corners, IntoElement, NativeView, Pixels};

use crate::group::Placed;
use crate::host::RustInlay;
use crate::kind::{Input, Layer};

pub(crate) struct Shape {
    pub corners: Corners<Pixels>,
    pub corner_shape: CornerShape,
    pub layer: Layer,
    pub input: Input,
    pub group: Option<Placed>,
}

/// `rust`: the implementation to forward input to, where the window hears it (Windows, Wayland).
// The fork patch that gives `NativeView` a shape, a layer and its own input lands with its lane; until then the hole
// is square and every view is under GPUI.
pub(crate) fn element(view: &NativeView, _: Shape, _rust: Option<Rc<dyn RustInlay>>) -> AnyElement {
    view.clone().into_any_element()
}
