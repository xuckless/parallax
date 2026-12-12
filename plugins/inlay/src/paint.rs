//! The view as GPUI paints it, per paint.

use std::rc::Rc;

use parallax::gpui::{
    AnyElement, IntoElement, NativeView, NativeViewStyle, ParentElement as _, Pixels, Size,
    Styled as _, div,
};

use crate::hear::Heard;
use crate::host::InlayImplementedInRust;

/// `rust`: the implementation to ask for its place in `room`, the inlay's size, and to tell its size, place, focus and
/// input, where kinds are Rust.
pub(crate) fn element(
    view: &NativeView,
    style: NativeViewStyle,
    room: Size<Pixels>,
    rust: Option<Rc<dyn InlayImplementedInRust>>,
) -> AnyElement {
    let pointer_input = style.pointer_input;
    let element = view.styled(style);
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
                    pointer_input,
                })
                .into_any_element()
        }
        None => element.into_any_element(),
    }
}
