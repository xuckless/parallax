//! One file per screen. Each screen is a GPUI view: `pub struct <Screen>` with `new(app, [params,] cx)` (nav.rs builds
//! it when its place opens or its route is pushed) and `impl Render`. A screen keeps its own state in its struct,
//! reads the world through `self.app.read(cx).store`, changes shared state through `Paraphrase`'s methods, moves with
//! `nav::push` / `nav::back` / `nav::open`, and shows toasts with `state::toast`. `new` must not read the app (it may
//! run while the app state is being built); read it in `render`.
//!
//! Shared pieces for every screen live here: the page header, the brand mark and the OS's controls.

pub mod bookmarks;
pub mod chat;
pub mod compose;
pub mod edit_profile;
pub mod explore;
pub mod home;
pub mod labs;
pub mod media_viewer;
pub mod messages;
pub mod money;
pub mod notifications;
pub mod post_detail;
pub mod prism;
pub mod profile;
pub mod settings;
pub mod spaces;

use parallax::gpui::{
    AnyElement, App, ElementId, Entity, EntityId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement as _, ParentElement as _, Pixels, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, img, prelude::FluentBuilder as _,
    px,
};
use parallax::icons::icon;
use parallax::widgets::{ActiveTheme as _, Appearance, Text};
use parallax_inlay::{Inlay, Kind};

use crate::data::Store;
use crate::nav;
use crate::state::Paraphrase;
use crate::theme::Palette;

/// The Parallax mark `size` square, as provided (assets/brand/mark.svg). Its near bar is white, so on a light ground
/// it sits on a black tile with the app icon's rounded corners.
pub fn mark(store: &Store, size: Pixels, cx: &App) -> AnyElement {
    let mark = img(store.mark.clone()).size(size);
    match cx.theme().appearance {
        Appearance::Dark => mark.into_any_element(),
        Appearance::Light => div()
            .size(size * 1.25)
            .rounded(size * 0.28)
            .bg(Palette::of(cx).text)
            .flex()
            .items_center()
            .justify_center()
            .child(img(store.mark.clone()).size(size * 0.9))
            .into_any_element(),
    }
}

/// X's page header: a back arrow when the page (the view `page`, `cx.entity_id()` in its render) was pushed, the
/// title and an optional subtitle ("1,204 posts"), hairline below. `trailing` sits at the end (an icon button).
pub fn header(
    app: &Entity<Paraphrase>,
    page: EntityId,
    title: impl Into<SharedString>,
    subtitle: Option<SharedString>,
    trailing: Option<AnyElement>,
    _: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let pushed = app.read(cx).is_pushed(page);
    let back = pushed.then(|| {
        let app = app.clone();
        div()
            .id("back")
            .role(Role::Button)
            .aria_label("Back")
            .size(px(36.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|s| s.bg(palette.raised_hover))
            .child(icon("arrow-left").size(px(20.)).color(palette.text))
            .on_click(move |_, window, cx| nav::back(&app, window, cx))
    });
    div()
        .flex_none()
        .h(px(53.))
        .px(px(16.))
        .flex()
        .items_center()
        .gap(px(24.))
        .bg(palette.ground)
        .border_b_1()
        .border_color(palette.hairline)
        .children(back)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    Text::body(title.into())
                        .text_size(px(20.))
                        .font_weight(FontWeight::BOLD)
                        .truncate(),
                )
                .when_some(subtitle, |c, s| c.child(Text::caption(s))),
        )
        .children(trailing)
        .into_any_element()
}

/// One of the OS's controls (`parallax-inlay-controls`), or Parallax's where the target has none. `ground` is the colour
/// it sits on, which its OS view paints round itself. A page that scrolls any is wrapped in `InlayGroup`.
pub fn control<K: Kind>(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    ground: Hsla,
    props: K,
    on: impl Fn(&K::Event, &mut Window, &mut App) + 'static,
) -> Inlay<K> {
    Inlay::new(id, props)
        .label(label)
        .background(ground)
        .on_event(on)
}
