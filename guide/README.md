# Parallax guide

Parallax runs one GPUI app on Android, iOS, the web, macOS, Windows and Linux. You write plain GPUI views in Rust;
Parallax adds the platforms, widgets and motion.

## How the guide works

Every page is short and shows running code. A code block marked as a demo is followed by the widget it builds,
live in your browser:

- Each demo is a function `fn(&mut Window, &mut App) -> AnyView` in the
  [guide-demos](https://github.com/xuckless/parallax/tree/main/guide/demos) crate.
- The code on the page is that function's source, word for word.

## Add Parallax

```toml
[dependencies]
parallax = "0.6"
```

```sh
cargo install cargo-parallax
cargo parallax run web
```

Next: [your first app](first-app.md).
