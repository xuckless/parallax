//! The view as GPUI paints it, per paint.

use std::rc::Rc;

use parallax::gpui::{
    AnyElement, IntoElement, NativeView, NativeViewPointerInput, NativeViewStyle,
    ParentElement as _, Pixels, Size, Styled as _, div,
};

use crate::hear::Heard;
use crate::host::InlayImplementedInRust;

/// What GPUI is asked to let the view have. On Windows and Wayland the platform can give a view nothing
/// (`NativeViewInputSupport::ForwardedByApp`), and GPUI logs a style that asks for more: there [`Heard`] passes on what
/// the style grants.
fn delivered_by_platform(pointer_input: NativeViewPointerInput) -> NativeViewPointerInput {
    match cfg!(any(target_os = "windows", target_os = "linux")) {
        true => NativeViewPointerInput::PageOnly,
        false => pointer_input,
    }
}

/// `rust`: the implementation to ask for its place in `room`, the inlay's size, and to tell its size, place, focus and
/// input, where kinds are Rust.
pub(crate) fn element(
    view: &NativeView,
    style: NativeViewStyle,
    room: Size<Pixels>,
    rust: Option<Rc<dyn InlayImplementedInRust>>,
) -> AnyElement {
    let element = view.styled(NativeViewStyle {
        pointer_input: delivered_by_platform(style.pointer_input),
        ..style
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
                    pointer_input: style.pointer_input,
                })
                .into_any_element()
        }
        None => element.into_any_element(),
    }
}
