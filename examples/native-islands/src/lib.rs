//! Two islands for apps that are not Parallax's: `counter` talks with its host, `settings` has a real OS switch (an
//! inlay) inside. hosts/ios and hosts/android are the apps that show them (docs/native-islands.md).

use parallax::{
    gpui::{
        Context, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window, div,
        px,
    },
    native_island::{NativeIsland, NativeIslandMessage},
    prelude::*,
};
use parallax_inlay::Inlay;
use parallax_inlay_controls as controls;

parallax::native_islands!({
    "counter" => Counter::new,
    "settings" => Settings::new,
});

/// Counts taps. The host may pass where to start (`{"from": 3}`) and send `reset`; it hears `count`.
struct Counter {
    island: NativeIsland,
    count: i64,
}

impl Counter {
    fn new(island: NativeIsland, _: &mut Window, cx: &mut Context<Self>) -> Self {
        island.on_message_from_host(cx, |this, message: &NativeIslandMessage, cx| match message
            .name
            .as_str()
        {
            "reset" => this.set(0, cx),
            other => log::warn!("the counter knows no message {other:?}"),
        });
        let args: serde_json::Value =
            serde_json::from_str(island.arguments_json()).unwrap_or_default();
        Self {
            count: args["from"].as_i64().unwrap_or(0),
            island,
        }
    }

    fn set(&mut self, count: i64, cx: &mut Context<Self>) {
        self.count = count;
        self.island
            .send_message_to_host("count", &count.to_string());
        cx.notify();
    }
}

impl Render for Counter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        card("Parallax island", cx)
            .child(format!("Counted to {}", self.count))
            .child(
                Button::new("more")
                    .label("Count")
                    .on_click(cx.listener(|this, _, _, cx| this.set(this.count + 1, cx))),
            )
    }
}

/// A row with the OS's own switch in it.
struct Settings {
    island: NativeIsland,
    on: bool,
}

impl Settings {
    fn new(island: NativeIsland, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self { island, on: true }
    }
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let switch = Inlay::new("wifi", controls::Switch::new(self.on))
            .background(cx.theme().colors.surface)
            .on_event(move |event, _, cx| {
                this.update(cx, |this, cx| {
                    match event {
                        controls::SwitchEvent::Changed(on) => this.on = *on,
                    }
                    this.island
                        .send_message_to_host("wifi", &this.on.to_string());
                    cx.notify();
                });
            });
        card("Parallax island, native switch", cx).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(match self.on {
                    true => "Wi-Fi is on",
                    false => "Wi-Fi is off",
                })
                .child(switch),
        )
    }
}

/// What both islands sit in.
fn card(title: impl Into<SharedString>, cx: &mut App) -> Div {
    let theme = cx.theme();
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(16.))
        .bg(theme.colors.surface)
        .text_color(theme.colors.surface_foreground)
        .child(title.into())
}
