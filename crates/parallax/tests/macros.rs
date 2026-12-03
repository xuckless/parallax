//! GPUI's macros resolve through the facade alone, with no `gpui` dependency or name in scope (patch 0123,
//! docs/facade.md): `actions!`, `#[derive(IntoElement)]` and `#[parallax::gpui::test]`.

use parallax::gpui::{Action, TestAppContext};
use parallax::prelude::*;

actions!(facade, [Ping]);

#[derive(IntoElement)]
struct Label(SharedString);

impl RenderOnce for Label {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().child(self.0)
    }
}

#[parallax::gpui::test]
fn gpui_macros_resolve_through_the_facade(cx: &mut TestAppContext) {
    assert_eq!(Ping.name(), "facade::Ping");
    let (_, cx) = cx.add_window_view(|_, _| Shown);
    cx.run_until_parked();
}

/// A view rendering the derived component, so the derive's output is drawn.
struct Shown;

impl Render for Shown {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Label("facade".into())
    }
}
