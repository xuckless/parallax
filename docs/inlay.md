# Inlays: OS views inside Parallax

`parallax-inlay` ([plugins/inlay](../plugins/inlay/src/lib.rs)) shows real OS views (a switch, a map, a video, a glass
tab bar) as ordinary elements, on GPUI's [NativeView](native-view.md). Specs and generated code:
[inlay-specs.md](inlay-specs.md). Its mirror, Parallax inside a host page: [web-islands.md](web-islands.md).

```rust
Inlay::new("wifi", Switch::new(on)).on_changed(|on, window, cx| …)   // a kind, its props, its events
    .corners(px(16.)).poster(skeleton())                             // the hole's shape; what shows until it draws
```

## Why it is cheap

| Rule | Where |
|---|---|
| Pay for what is visible: views exist for inlays in sight or within 120 px of it | [visibility_lifecycle.rs](../crates/parallax/src/visibility_lifecycle.rs), the lifecycle table native islands use too |
| Create before you need: a pool per kind and window, warmed one view per 32 ms after the kind's first frame | `Engine::warm`, `lend`, `take_back` |
| One crossing per frame: every inlay's changes are one byte batch | [wire.rs](../plugins/inlay/src/wire.rs) |
| Measure synchronously inside layout, once per kind, props and constraint | `Engine::measure` |
| GPUI's paint order is the z-order | `NativeView`'s hole; `Layer::Over` only for chrome nothing covers |

## The pieces

| Piece | What it does |
|---|---|
| [inlay.rs](../plugins/inlay/src/inlay.rs) | The element. Each prepaint: sight → life step → mount or release, then the props that differ |
| [engine.rs](../plugins/inlay/src/engine.rs) | One per app: pools, batch, size cache, event routes, the cap on kept-alive views |
| [group.rs](../plugins/inlay/src/group.rs) | `InlayGroup::new(id, scroller)`: pooled inlays in a scroller move as one OS container, one op per scroll step. The offset is read off the inlays, so any scroller works |
| [object.rs](../plugins/inlay/src/object.rs) | `Object<K>`: OS state that outlives a view (a player, a web session), passed as a prop |
| [host.rs](../plugins/inlay/src/host.rs) | The OS side per target: Swift (macOS, iOS), Kotlin (Android), [`RustInlay`](../plugins/inlay/src/host/rust.rs) (Windows, Linux, the web) |
| [kind.rs](../plugins/inlay/src/kind.rs) | What a kind is; generated from its spec |

- **Pooled or kept.** A `pool` kind's view goes back the moment its inlay leaves; an `asleep` kind (a page, a map) keeps
  its view asleep, and past the cap the one out of sight longest is destroyed.
- **Generations.** A view that changes hands gets a new generation; events from its past life are dropped.
- **See-through views.** The app's pixels are cut away under a view, so a switch's corners or a slider's track would show
  the window. `.background(color)` is the colour the inlay sits on: the view paints it behind itself, inside `.corners`.
- **Over is over everything.** An `Over` inlay (a tab bar, a toolbar) is above all of the window's GPUI content, menus
  and dialogs included: leave it out while one of those is open.
- **Refused changes.** A switch flips itself before the app hears of it. An event that `echoes` a prop updates the
  engine's copy, so an app that keeps the old value has it sent back.
- **Fallback.** Where the target has no OS view for a kind, or the binary was built without the plugin's native code,
  the kind's Parallax widget stands in with the same events.
- **Batches cross** when the frame's update ends, in the same turn of the OS run loop.

Never: block or call into GPUI from an OS callback (emit an event), emit during measure (Compose crashes), fade `Over`
glass in from opacity 0 (iOS drops the effect for good).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
