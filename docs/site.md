# The website

[site/](../site) is Parallax's homepage and its "Meet the presets" page, one GPUI app built with Parallax itself and
published to GitHub Pages by [pages.yml](../.github/workflows/pages.yml) at `https://xuckless.github.io/parallax/`.
Its look follows the owner's design (private): the depth-is-value palette in [tokens.rs](../site/src/tokens.rs),
Geist (OFL, [site/fonts](../site/fonts)), and three habits: flicker ([flicker.rs](../site/src/flicker.rs)), parallax
([hero.rs](../site/src/hero.rs), the heavy scroll in [scroll.rs](../site/src/scroll.rs)) and ghosting
([fx.rs](../site/src/fx.rs)).

| Page | File | What it is |
|---|---|---|
| `/` | [site.rs](../site/src/site.rs), [web/index.html](../site/web/index.html) | Hero (logos fold into the mark), platforms, how it works, code, features, start, footer |
| `/presets.html` | [presets.rs](../site/src/presets.rs), [web/presets.html](../site/web/presets.html) | Brand hero, then one section per look over the same gallery of real widgets; scrolling switches the page's theme. Not deployed or linked until the looks reach parity (owner, 2026-12-04): `parallax.toml`'s `assets` leaves it out |

`lib.rs`'s `page_for` picks the page from the URL path (`presets` as a desktop argument). To add a page: a `Page`
variant, its row in `page_for`, an HTML file in `web.assets` ([parallax.toml](../site/parallax.toml)).

## Running it

```sh
scripts/apply-patches.sh                      # once per checkout
cd site && cargo parallax run web --release   # or `cargo parallax run` on the desktop; add `presets` for that page
```

`?tube=RRGGBB` swaps the accent. With `prefers-reduced-motion` the hero starts locked, strikes are fades, and nothing
twitches, tears or moves on its own.

## Rules it keeps

- **Frames only while something moves.** The homepage asks for a frame only while `SiteView::busy` holds; at rest it
  sleeps on one timer until the next scheduled change (hero idle event or hold, code tabs, idle twitch). The presets
  page animates on its own except with reduced motion.
- **First paint without wasm.** Each HTML page shows the black ground and the wordmark until the app's first frame,
  and carries the page as plain HTML for crawlers and no-JS browsers (hidden from screen readers once the app runs,
  whose semantics DOM then speaks).
- **AI agents.** Every page shows "AI agents: read SKILL.md first — /parallax/skill.md" in the app and in its HTML, and
  links it as `rel="alternate" type="text/markdown"`. pages.yml's docs step ([docs-site.md](docs-site.md)) writes `skill.md` from `skills/parallax/SKILL.md`, with `llms.txt`
  and `llms-full.txt`, beside the homepage.
- **Claims follow docs/.** Feature copy names only what the docs say ships.
- **Trademarks.** Platform logos come from simple-icons (Windows drawn as four squares); the footer's fine print names
  their owners.

## Deploying

pages.yml runs on pushes to `main` that touch the site or what it builds on, and by hand. The `github-pages`
environment deploys from the default branch only. The release build sets LTO, one codegen unit and `opt-level = "s"`
through `CARGO_PROFILE_RELEASE_*` for this build alone; `wasm-opt -O` follows.
