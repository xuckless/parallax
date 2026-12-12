# Inlays: OS views inside Parallax

`parallax-inlay` ([plugins/inlay](../plugins/inlay/src/lib.rs)) shows real OS views (a switch, a map, a video, a glass
tab bar) as ordinary elements, on GPUI's [NativeView](native-view.md). Specs and generated code:
[inlay-specs.md](inlay-specs.md). Its mirror, Parallax inside a host page: [web-islands.md](web-islands.md).

```rust
Inlay::new("wifi", Switch::new(self.on))                       // a kind and its props
    .label("Wi-Fi")                                            // for screen readers; a fallback has it too
    .background(theme.card)                                    // what it sits on, for the see-through parts
    .on_changed(cx.listener(|this, on, _, cx| { this.on = *on; cx.notify() }))
```

## What an app uses

| | |
|---|---|
| `.on_<event>(…)` | One per event, in the kind's `…InlayExt` trait. A handler takes `(&value, window, cx)`, as `cx.listener` makes it: `&bool`, `&SharedString`, the event's record, or `&()` for an event without a value. `.on_event` hears all of them as one enum |
| `.corners(px(16.))`, `.corner_shape(…)` | The hole: the view shows, and is touched, inside it only |
| `.poster(element)` | Stands in until the view draws, and for good where the kind has neither a view nor a widget (a map on X11) |
| `.layer(Layer::Under)` | Puts glass under a page of the app's own that covers it. Dialogs, sheets, drawers, popovers and menus need nothing: an `Over` inlay steps under them by itself |
| `.track(&inlay_ref)` | Keeps an `InlayRef`, which sends the live view commands: `map.send(MapViewCommand::FlyTo(to), cx)` |
| `.on_view(\|view, window, cx\| …)` | The real OS object, for what the spec doesn't cover |
| `Object::new(props, window, cx)` | A player, a web session, a camera: OS state the app holds, and gives to a view as a prop. `update`, `send`, `on_event` |
| `InlayGroup::new(id, scroller)` | Round a list: the pooled inlays in it scroll as one OS container |
| `Icon::new("house.fill", "house")` | Apple's symbol, and a Parallax icon's name for the other targets |
| `asset("video/intro.mp4")` | A shipped file's address ([cli-assets.md](cli-assets.md)), for a player, a PDF view or a web session |

Enums, records and events may grow in a patch release: build records with `new` and their methods, and give a `match` a
`_` arm ([api-stability.md](api-stability.md)).

## Why it is cheap

| Rule | Where |
|---|---|
| Pay for what is visible: views exist for inlays in sight or within 120 px of it | [life.rs](../plugins/inlay/src/life.rs), the islands' lifecycle table |
| Create before you need: a pool per kind and window, warmed one view per 32 ms after the kind's first frame | `Engine::warm`, `lend`, `take_back` |
| One crossing per frame: every inlay's changes are one byte batch | [wire.rs](../plugins/inlay/src/wire.rs) |
| Measure synchronously inside layout, once per kind, props and constraint | `Engine::measure` |
| GPUI's paint order is the z-order | `NativeView`'s hole; `Layer::Over` only for chrome, whose glass samples the app |

## The pieces

| Piece | What it does |
|---|---|
| [inlay.rs](../plugins/inlay/src/inlay.rs) | The element. Each prepaint: sight → life step → mount or release, then the props that differ |
| [engine.rs](../plugins/inlay/src/engine.rs) | One per app: pools, batch, size cache, event routes, the cap on kept-alive views |
| [group.rs](../plugins/inlay/src/group.rs) | `InlayGroup`: one op per scroll step. The offset is read off the inlays, so any scroller works |
| [object.rs](../plugins/inlay/src/object.rs) | `Object<K>`: OS state that outlives a view |
| [host.rs](../plugins/inlay/src/host.rs) | The OS side per target: Swift (macOS, iOS), Kotlin (Android), [`RustInlay`](../plugins/inlay/src/host/rust.rs) (Windows, Linux, the web) |
| [kind.rs](../plugins/inlay/src/kind.rs) | What a kind is; generated from its spec |

- **Pooled or kept.** A `pool` kind's view goes back the moment its inlay leaves; an `asleep` kind (a page, a map) keeps
  its view asleep, and past the cap the one out of sight longest is destroyed.
- **Generations.** A view that changes hands gets a new generation; events from its past life are dropped.
- **See-through views.** The app's pixels are cut away under a view, so a switch's corners or a slider's track would show
  the window: the view paints `.background` behind itself, inside `.corners`.
- **Over is over everything.** An `Over` inlay (a tab bar, a toolbar) is above all of the window's GPUI content, so it
  goes `Under` while `Root` shows an overlay.
- **Light and dark.** OS views follow the app's theme, not the OS's setting.
- **Refused changes.** A switch flips itself before the app hears of it. An event that `echoes` a prop updates the
  engine's copy, so an app that keeps the old value has it sent back.
- **Fallback.** Where the target has no OS view for a kind, or the binary was built without the plugin's native code,
  the kind's Parallax widget stands in with the same events and label (controls and chrome). The media kinds have no
  widget: their poster stays.
- **Batches cross** when the frame's update ends, in the same turn of the OS run loop.

Never: block or call into GPUI from an OS callback (emit an event), emit during measure (Compose crashes), fade `Over`
glass in from opacity 0 (iOS drops the effect for good).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
