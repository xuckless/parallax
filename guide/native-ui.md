# Native OS UI

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

`parallax-native-ui` is a plugin: one function per piece of OS UI, the same on every OS. Where the OS has no
version, a Parallax widget stands in.

```toml
parallax = "0.6"
parallax-native-ui = "0.6"
```

```rust
parallax::widgets::init(cx);            // and a theme: Theme::neutral(..).set(cx) (widgets-theme.md)
parallax_native_ui::init(cx);            // after the widgets: the fallbacks draw with them
let answer = alert(window, cx, Alert::new("Delete the file?").message("This cannot be undone.")
    .button(AlertButton::cancel("Cancel")).button(AlertButton::destructive("Delete")));
cx.spawn(async move |_| if let Ok(Some(1)) = answer.await { /* delete */ }).detach();
```

Each call returns a GPUI `Task<Result<_, Error>>` that answers once.

| Call | Answers |
|---|---|
| `alert`, `action_sheet` | `Option<usize>`: the button |
| `popup_menu`, `el.native_context_menu(…)` | `Option<MenuItemId>` |
| `set_app_menus` + `AppMenuBar::new()` | the app menu bar |
| `pick_date` | `Option<DateTime>` |
| `share` | `ShareOutcome` |
| `pick_files`, `pick_images`, `save_file` | picked files, a saved file |
| `pick_colour` | `Option<Hsla>` |
| `route(Item)` | `Native`, `Fallback` or `Unsupported` on this target |

`Error` is `Busy`, `Unavailable`, `NeedsUserActivation` (web), `NoWindow`, `Invalid` or `Os`. Option structs are
`#[non_exhaustive]`: build them with `new` and the builders.

## Native views

A browser page, video or map inside a GPUI window: [Native views guide](../docs/native-views-guide.md).

API: [docs.rs/parallax-native-ui](https://docs.rs/parallax-native-ui), [api/parallax-native-ui.txt](../api/parallax-native-ui.txt).

Reference: [docs/native-ui.md](../docs/native-ui.md), [plugins](../docs/plugins.md).
Write your own: `cargo parallax new --plugin <name>`.

Next: [Platforms](platforms.md). Up: [The facade](facade.md).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.6.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
