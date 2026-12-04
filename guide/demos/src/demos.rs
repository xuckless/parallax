//! One view per guide demo. A guide page shows a demo's code in a ```rust demo=<id>``` block, and site/docs-gen fails
//! the build unless that block's text appears here word for word: what the page shows is what runs.

use parallax::gpui::AnyView;
use parallax::prelude::*;

pub struct Counter {
    count: usize,
}

impl Render for Counter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .gap(px(12.))
            .items_center()
            .child(
                Button::new("add")
                    .label("Add one")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.count += 1;
                        cx.notify();
                    })),
            )
            .child(format!("Clicked {} times", self.count))
    }
}

pub fn counter(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Counter { count: 0 }).into()
}

pub struct Variants;

impl Render for Variants {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .child(Button::new("primary").label("Save"))
            .child(Button::new("outline").label("Cancel").variant(ButtonVariant::Outline))
            .child(Button::new("ghost").label("More").variant(ButtonVariant::Ghost))
            .child(Button::new("danger").label("Delete").variant(ButtonVariant::Danger))
    }
}

pub fn buttons(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Variants).into()
}

pub struct WifiSetting {
    on: bool,
}

impl Render for WifiSetting {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        Switch::new("wifi")
            .checked(self.on)
            .on_change(move |on, _, _, cx| {
                entity.update(cx, |this, cx| {
                    this.on = on;
                    cx.notify();
                })
            })
            .child(if self.on { "Wi-Fi on" } else { "Wi-Fi off" })
    }
}

pub fn switch(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| WifiSetting { on: true }).into()
}
