# Expander row and carousel

Two GNOME (libadwaita) widgets with no other Parallax equivalent, behaviour only: every look styles them through the
theme ([widgets-styling.md](widgets-styling.md)). Facts come from libadwaita's public docs
([ledger](../third_party/libadwaita/PORTED.md)); no LGPL source was read.

## Expander

[expander.rs](../crates/widgets/src/expander.rs): AdwExpanderRow. A header [`Button`](widgets-button.md) with a title,
a subtitle and an arrow that turns from down to up, the row's children revealed below it by the shared slide-down
reveal ([reveal.rs](../crates/widgets/src/reveal.rs): the content's measured height, clipped from nothing). An optional
[`Switch`](widgets-toggles.md) (`enable_switch`) turns the expansion off.

```rust
Expander::new("wifi").title("Wi-Fi").subtitle("Connected").state(state).enable_switch(true)
    .on_change(|next, _, cx| /* store next */).child(network_rows)
```

The state is one value, `Disclosure { Off, Collapsed, Expanded }`, and one table, `Disclosure::next`:

| State | Header (click, tap, Enter, Space) | Switch on | Switch off |
|---|---|---|---|
| `Collapsed` | `Expanded` | no change | `Off` |
| `Expanded` | `Collapsed` | no change | `Off` |
| `Off` | rejected | `Expanded` | no change |

Turning the switch on expands and off collapses (the docs are silent; GNOME Settings behaves so). Controlled: the app
stores what `on_change` reports and renders it back. Screen readers: the header is a button named by the title with
`expanded`; the switch is "Enable <title>"; collapsed content leaves the tree.

| Parts | States it sets | Motion |
|---|---|---|
| `Header` (forwarded to the button's `Surface`), `Title`, `Subtitle`, `Arrow` (its text colour paints the arrow), `Content` | `Open` (expanded), `Disabled` (off) | `ExpanderMotion { reveal, arrow }` (`theme.motion.open`, `toggle`) |
