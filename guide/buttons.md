# Buttons

`Button` comes from `parallax::prelude`. Give it an id and a label; pick a look with `variant`.

## Variants

```rust demo=buttons
.child(Button::new("primary").label("Save"))
.child(Button::new("outline").label("Cancel").variant(ButtonVariant::Outline))
.child(Button::new("ghost").label("More").variant(ButtonVariant::Ghost))
.child(Button::new("danger").label("Delete").variant(ButtonVariant::Danger))
```

| Variant | Use it for |
|---|---|
| `Primary` | The main action on a screen |
| `Outline` | A second action |
| `Ghost` | Toolbars and quiet actions |
| `Danger` | Actions that delete or cannot be undone |

## Clicks

`on_click` takes a handler. Inside a view, wrap it in `cx.listener` to reach the view's state, as in
[your first app](first-app.md).

Next: [switches](switches.md).
