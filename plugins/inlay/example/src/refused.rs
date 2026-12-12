//! The refused-change page: a switch whose handler keeps it off. The OS flips it as the finger lifts; the engine
//! sends the app's value back, so it must snap back (docs/inlay.md, Refused changes). The second switch is the same
//! kind taken as asked, to compare.

use parallax::gpui::{
    AnyElement, Context, IntoElement, ParentElement as _, Styled as _, Window, div, px,
};
use parallax_inlay::Inlay;
use parallax_inlay_controls::{self as c, SwitchInlayExt as _};

use crate::Demo;

/// How often the first switch was asked to turn on, and the second switch's value.
#[derive(Default)]
pub struct State {
    refused: u32,
    obeyed: bool,
}

pub fn draw(demo: &mut Demo, _: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let state = &demo.refused;
    // The value is always off: the handler only counts the ask.
    let refusing =
        Inlay::new("refused", c::Switch::new(false)).on_toggled(cx.listener(|demo, _, _, cx| {
            demo.refused.refused += 1;
            cx.notify();
        }));
    let obeying = Inlay::new("obeyed", c::Switch::new(state.obeyed)).on_toggled(cx.listener(
        |demo, on, _, cx| {
            demo.refused.obeyed = *on;
            cx.notify();
        },
    ));
    let line = |label: String, control: Inlay<c::Switch>| {
        div()
            .flex()
            .items_center()
            .justify_between()
            .p(px(16.))
            .child(label)
            .child(control)
    };
    div()
        .size_full()
        .child(line(
            format!("Refuses: asked {} times, stays off", state.refused),
            refusing,
        ))
        .child(line("Obeys".to_string(), obeying))
        .into_any_element()
}
