# Your first app

A Parallax app is a GPUI view. It keeps its state in a struct and draws it in `render`.

## A counter

This view counts clicks. `cx.listener` turns a closure into a click handler that can change the view;
`cx.notify()` asks for a redraw.

```rust demo=counter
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
```

## Run it

`cargo parallax run` starts it on your desktop. Add a target to run it elsewhere:

```sh
cargo parallax run android
cargo parallax run ios
cargo parallax run web
```

Next: [buttons](buttons.md).
