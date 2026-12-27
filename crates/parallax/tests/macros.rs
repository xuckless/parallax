//! GPUI's macros resolve through the facade alone, with no `gpui` dependency or name in scope (patch 0123,
//! docs/facade.md): `actions!`, `#[derive(IntoElement)]` and `#[parallax::gpui::test]`. Paths already written through
//! the facade (`parallax::gpui::X`) pass through the macros unchanged.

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
    let (_, ref mut cx) = cx.add_window_view(|_, _| Shown);
    cx.run_until_parked();
}

/// A view rendering the derived component, so the derive's output is drawn.
struct Shown;

impl Render for Shown {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Label("facade".into())
    }
}

/// A derive whose generics name the facade path: `split_for_impl` echoes them into the impl.
#[derive(IntoElement)]
struct Wrapped<T: parallax::gpui::IntoElement + 'static>(T);

impl<T: parallax::gpui::IntoElement + 'static> RenderOnce for Wrapped<T> {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().child(self.0)
    }
}

/// The attribute macro echoes this whole fn: its signature, its body and the string literal must keep
/// `parallax::gpui::` as written, and a leading `::gpui::` still goes through the facade.
#[parallax::gpui::test]
fn facade_paths_pass_through_the_macros(cx: &mut parallax::gpui::TestAppContext) {
    assert_eq!(parallax::gpui::px(1.), ::gpui::px(1.));
    assert_eq!("::parallax::gpui::px".split("::").count(), 4);
    let (_, ref mut cx) = cx.add_window_view(|_, _| ShownWrapped);
    cx.run_until_parked();
}

/// A view rendering the generic derived component.
struct ShownWrapped;

impl Render for ShownWrapped {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Wrapped(Label("wrapped".into()))
    }
}
