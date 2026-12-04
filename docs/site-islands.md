# Site islands

A Parallax island is a live canvas in an HTML page: `<parallax-island demo="id" data-look data-appearance>` with its
height in the HTML. [islands.js](../site/docs-gen/assets/islands.js) is the one place that mounts them (docs pages
too, [docs-site.md](docs-site.md)): it loads the demos' wasm only as an island nears the viewport, so the first screen
stays wasm-free, and keeps `MAX_LIVE` live (one today: one GPUI window; raise it with one window per island). Page
controls only change attributes; islands.js remounts. The demos are guide-demos' `SITE_DEMOS`
([site.rs](../guide/demos/src/site.rs); `hello` is the "Write it once" sample, checked against index.html by a test)
and `GALLERY` ([gallery.rs](../guide/demos/src/gallery.rs)). The theme is one per app, so a look shows one at a time.

| Section | Island |
|---|---|
| Every platform | `settings_card`; each platform card (an HTML button) re-skins it: iOS Liquid27, Android Matter, macOS Laptop Liquid27, Windows Doors11, Linux Donux, Web neutral, Touch Matter |
| Write it once | `hello`, with a look select and light/dark |
| What's in the box | one island, tabs `home_glass`, `home_motion`, `home_widgets` |
| Hero, how it works, ship it | none |

To add an island: a demo row in `SITE_DEMOS` (or `GALLERY`), then the element with its height in the page.
`every_demo_draws` renders every row of every table. Docs pages mount the guide's demos the same way.
