# parallax-presets

OS looks for [Parallax](https://github.com/xuckless/parallax) apps, each a theme (data) over `parallax-widgets`:
Matter, liquid27, laptop-liquid27, Doors11 and Donux, plus the neutral theme. It keeps the plugin contract
(docs/plugins.md): it depends on the `parallax` facade only and is not re-exported by it.

```toml
[dependencies]
parallax = "0.4"
parallax-presets = "0.4"
```

```rust
let theme = parallax_presets::Look::Matter.theme(Appearance::Dark, &behaviour);
```

Licence: Apache-2.0 AND MIT (laptop-liquid27 ports values from macos_ui: LICENSE-MACOS-UI).
