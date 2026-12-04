# Site islands

A Parallax island is a live canvas in an HTML page: `<parallax-island demo="id" data-look data-appearance>` with its
height in the HTML. [islands.js](../site/docs-gen/assets/islands.js) is the one place that mounts them (docs pages
too, [docs-site.md](docs-site.md)): it loads the demos' wasm only as an island nears the viewport, so the first screen
stays wasm-free. Each island is its own GPUI window ([web-islands.md](web-islands.md)); a page's
`<meta name="parallax-islands">` sets the load margin and the live-window cap (the homepage keeps 2, presets 3).
Posters (`.demo-idle` spans) are not interactive; docs.css lifts them on their echoes while the island is hovered.
Page controls only change attributes; islands.js remounts. Every mount gives the island's window its own theme
(`Theme::set_for_window`; neutral and dark when it names none). The demos are guide-demos' `SITE_DEMOS`
([site.rs](../guide/demos/src/site.rs); `hello` is the "Write it once" app in [hello.rs](../guide/demos/src/hello.rs),
which the page shows verbatim and a test runs) and `GALLERY` ([gallery.rs](../guide/demos/src/gallery.rs)).

| Section | Island |
|---|---|
| Every platform | `generic_slider`, neutral: the homepage shows only the generic widgets (owner, 2026-12-04) |
| Write it once | `hello`, neutral |
| What's in the box | one island, tabs `generic_slider` and `generic_glass`, neutral (the Switch joins when the owner passes it) |
| Hero, how it works, ship it | none |

To add an island: a demo row in `SITE_DEMOS` (or `GALLERY`), then the element with its height in the page.
`every_demo_draws` renders every row of every table. Docs pages mount the guide's demos the same way.
