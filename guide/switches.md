# Switches

A `Switch` shows an on/off value your view owns. It never flips itself: `on_change` hands you the next value and
you store it.

```rust demo=switch
Switch::new("wifi")
    .checked(self.on)
    .on_change(move |on, _, _, cx| {
        entity.update(cx, |this, cx| {
            this.on = on;
            cx.notify();
        })
    })
    .child(if self.on { "Wi-Fi on" } else { "Wi-Fi off" })
```

The switch's children are its label. Screen readers read it with the switch's state.

Back to the [introduction](README.md).
