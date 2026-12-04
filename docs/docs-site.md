# The docs site

https://xuckless.github.io/parallax/docs/ is the [user guide](../guide/README.md) as static HTML: real text that
people can select and that crawlers and LLMs read, code highlighted at build time, and a live demo after each
`rust demo=<id>` block. Build: [docs-site.sh](../scripts/docs-site.sh); published by
[pages.yml](../.github/workflows/pages.yml) beside the homepage; checked by CI's `docs site` job ([ci.md](ci.md)).

## Run it locally

```sh
scripts/apply-patches.sh
scripts/docs-site.sh target/site/parallax          # add --release for the size Pages ships
cd target/site && python3 -m http.server 8080      # open http://127.0.0.1:8080/parallax/docs/
```

It needs `cargo-parallax` and `wasm-bindgen-cli` on PATH ([cli-web.md](cli-web.md)).

## docs-gen

[site/docs-gen](../site/docs-gen/src/main.rs) (a dev tool, pulldown-cmark and syntect, both MIT) writes:

| Output | From |
|---|---|
| `docs/<page>.html` and `docs/<page>.md` | each guide page, in [llms.txt](../guide/llms.txt)'s order and sections ([nav.rs](../site/docs-gen/src/nav.rs)); a guide page missing from llms.txt fails the build |
| `docs/index.html` | a redirect to the first page (`README.html`) |
| `llms.txt`, `llms-full.txt`, `skill.md` | llms.txt as is; every page concatenated; [SKILL.md](../skills/parallax/SKILL.md) |
| `docs/docs.css`, `docs.js`, `islands.js`, `fonts/` | [assets/](../site/docs-gen/assets/), Geist from [site/fonts](../site/fonts/OFL.txt) |
| `index.html`, `home.css`, `home.js`, `px/`, icons | the homepage from [site/web](../site/web) ([site.md](site.md)) |

[markdown.rs](../site/docs-gen/src/markdown.rs) gives headings ids, turns `page.md` links into `page.html` and repo
links (`../docs/x.md`) into GitHub links, gives h2 and h3 a link to themselves, inlines local SVG images (the brand page's mark and wordmark), and
highlights code into `hl-*` classes that docs.css colours. [page.rs](../site/docs-gen/src/page.rs) is the shell:
title, description (the first paragraph outside a quote), canonical URL, `rel=alternate` links to SKILL.md, the
page's Markdown and llms files, the `ai-agent-instructions` meta tag, the nav (guide sections, then "For AI agents"
and "API on docs.rs" rows from its `AGENT_FILES` and `CRATES` tables), prev/next and the footer with the platform
marks' fine print. Every page must carry the guide's `> **AI agents: read SKILL.md first**` line; docs.css draws it
as a quiet line under the title. On phones the nav hides behind Menu (an SVG icon): one `closed`/`open` state in
docs.js, toggled by the button and closed by a tap outside, Escape or a picked link, with `aria-expanded` in step.

## Live demos

[guide-demos](../guide/demos/src/lib.rs) holds each `demo_<id>`; [host.rs](../guide/demos/src/host.rs) adds the
`DEMOS` table (id → fn; `every_demo_has_a_row` fails until a new demo has its row) and the web bundle's
`mount(id, element)`. [islands.js](../site/docs-gen/assets/islands.js) mounts them ([site-islands.md](site-islands.md)):
it imports the bundle when a demo nears the viewport, then mounts the demo most in view (or the one clicked); the
others wait behind "Run the live demo", a poster on the ruled ground that lifts on its echoes. Each demo's height is
reserved in the HTML (`DEMO_HEIGHTS` in markdown.rs, 160 px otherwise), so mounting never shifts the page, and a live
canvas settles in by opacity and a 6 px rise. Semantics are on, so a demo is in the accessibility tree. A vertical
swipe over a demo scrolls the page (docs.css overrides gpui_web's `touch-action: none` with `pan-y`); taps and
sideways drags reach the demo, and demos that scroll inside are listed there to keep the finger.

The shell speaks the site's motion language ([site.md](site.md)), quieter: the title strikes once, sections and code
blocks blink on as they scroll in (scroll-driven animations, where the browser has them), the nav's current page
blinks its tube bar, h2 and h3 carry a sheared-bar link to themselves, the pager and copy button lift on their echoes
and the copy button restrikes when it copies. With `prefers-reduced-motion`, strikes are 200 ms fades and nothing
blinks or lifts.

Headless Chromium whose WebGPU draws nothing falls back to WebGL2 and logs gpui_wgpu's "device lost" for the
dropped probe device; with a working WebGPU or none at all, a page logs no errors.
