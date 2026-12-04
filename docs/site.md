# The website

`https://xuckless.github.io/parallax/` is Parallax's homepage, published to GitHub Pages with the
[docs section](docs-site.md) by [pages.yml](../.github/workflows/pages.yml). Its look follows the owner's design
(private): the depth-is-value palette (black, carbon, graphite, steel, ash, white, tube `#FF4A1C`), Geist (OFL,
[site/fonts](../site/fonts)), square corners, 2px rules, the ruled-line ground, and three habits: flicker, parallax
depth and ghosting.

| Page | File | What it is |
|---|---|---|
| `/` | [web/index.html](../site/web/index.html), [web/home.css](../site/web/home.css) | Static HTML and CSS, no wasm: hero (the platform marks fold into the mark), platforms, how it works, code, features, start, footer |
| `/presets.html` | [presets.rs](../site/src/presets.rs), [web/presets.html](../site/web/presets.html) | A Parallax web app: brand hero, then one section per look over the same gallery of real widgets. Not deployed or linked until the looks reach parity (owner, 2026-12-04) |

## The homepage: as web native as possible (owner rule)

- **HTML and CSS do the work.** Real `<nav>`, `<button>`, `<a>`, headings and lists; native scrolling, text
  selection, find-in-page and zoom. No script runs a frame; the only script keeps the menu's `aria-expanded` in step
  and closes it after a link is picked.
- **One system with the docs.** It links [docs.css](../site/docs-gen/assets/docs.css) (tokens, Geist faces, the `.top`
  header, the menu button) and adds [home.css](../site/web/home.css). The menu is a `popover` (the browser opens it,
  closes it on a tap outside or Escape); its icon is drawn in SVG, never a font glyph.
- **The habits, done by the browser.** The hero is an inline SVG with CSS keyframes from
  [hero-animated.svg](../assets/brand/hero-animated.svg), played once (marks flicker in, fold into the three bars,
  the bars strike in the tube colour and leave ghost outlines). Headings carry their two echoes as `text-shadow`
  and strike on as they scroll into view; the "how it works" planes are CSS 3D and spread with the scroll, both
  through scroll-driven animations where the browser has them. The ticker slides by `transform`. With
  `prefers-reduced-motion` the hero shows the lit mark and nothing moves.
- **Phones.** Nothing may widen the layout viewport (`main` clips sideways overflow, grids use `minmax(0, 1fr)`): a
  page wider than the screen makes the browser wait to pick a swipe's axis, which reads as janky scrolling.
- **AI agents.** The line "AI agents: read SKILL.md first" stays in the page as text (quiet, in the footer), with
  the `ai-agent-instructions` meta tag and `rel="alternate"` links to `skill.md`, `llms.txt` and `llms-full.txt`.
- **Claims follow docs/.** Feature copy names only what the docs say ships.
- **Trademarks.** Platform marks come from simple-icons (Windows drawn as four squares), in the hero only; the footer's
  fine print names their owners.

To change the hero's marks, edit them in the brand SVG first and copy the `.lg` groups over.

## Running it

```sh
scripts/apply-patches.sh                                   # once per checkout
cargo run -p docs-gen -- --guide guide --skill skills/parallax/SKILL.md --out target/site/parallax \
  --site-url https://xuckless.github.io/parallax/          # the homepage and docs (add the demos: docs-site.sh)
cd target/site && python3 -m http.server 8080              # open http://127.0.0.1:8080/parallax/
cd site && cargo parallax run web --release                # the presets page; `cargo parallax run` on the desktop
```

docs-gen's `ASSETS` table ships the homepage's files; add a row for a new one.

## Deploying

pages.yml runs on pushes to `main` that touch the site or what it builds on, and by hand. The `github-pages`
environment deploys from the default branch only. It runs [docs-site.sh](../scripts/docs-site.sh) `--release`, which
builds the demos' wasm with LTO, one codegen unit and `opt-level = "s"` (`CARGO_PROFILE_RELEASE_*`, this build
alone), then `wasm-opt -O`.
