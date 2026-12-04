# Web islands: many GPUI windows on one page

An HTML page with live GPUI views in it (the Figma and Linear pattern): each island is its own GPUI window on its
own `<canvas>`, one wasm app serves them all, islands in view are live and islands out of view sleep. The fork does
it in [patch 0164](../patches/0164-web-multiple-windows.patch); upstream gpui_web allows one window per page.

## For a page: `<parallax-island>`

[islands.js](../site/docs-gen/assets/islands.js), served at `/parallax/docs/islands.js`, defines the element; the
guide pages, the homepage and galleries use it. Stable API, change it only additively:

```html
<script type="module" src="/parallax/docs/islands.js"></script>
<parallax-island demo="slider" style="display:block; height:160px">poster</parallax-island>
```

| Part | Meaning |
|---|---|
| `demo` | A guide-demos id ([host.rs](../guide/demos/src/host.rs) `DEMOS`); changing it switches the demo in place |
| `touch="demo"` | The demo keeps every touch (it scrolls inside); otherwise a vertical swipe scrolls the page (`pan-y`) |
| size | The page's: reserve the height and `display: block` in its own CSS, so nothing shifts when it mounts |
| children | A poster, hidden once the island draws |
| `data-island` | `waiting`, `loading`, `live` or `failed` (no WebGPU or WebGL2, or the demo would not start), for CSS |
| events | `island-live`, `island-failed` (detail: the error), bubbling |

The bundle (`pkg/guide_demos.js` beside islands.js) loads when the first island comes within 400 px of the
viewport; each island mounts as it comes that near. Removing the element closes its window.

## In Rust

- `cx.open_window` works any number of times on the web. Each window's canvas is appended to `<body>`, tagged
  `data-gpui-window="<id>"`; `parallax::web::window_canvas(handle)` returns it, and the app moves it where the window
  belongs (it fills its parent). guide-demos' `mount(id, element)` does that, a promise per call; `unmount(element)`
  closes the window.
- Graphics: windows share the WebGPU device. On the WebGL2 fallback each later window has its own GL context (a
  WebGL2 device draws only into its own canvas; [upstream-notes-2.md](upstream-notes-2.md)); Chromium keeps 16 per
  page, so keep a page under that.
- Each window has its own input listeners, IME mirror, resize observer and semantics tree (parallax-web's
  `DomIds` make its element ids unique: `px-<window>-semantic-node-<node>`; the tree moves into the island after
  its canvas, so it reads in place).

## Sleep and focus

The patch's `island_state.rs` is pure; its tables are the spec:

| Sight × event | Next | Frame |
|---|---|---|
| in view × frame wanted | in view | requested |
| in view × left (64 px margin) | out of view, nothing owed | none |
| out of view × frame wanted (resize renders too) | out of view, owed | none |
| out of view, owed × entered | in view | requested |
| out of view, nothing owed × entered | in view | none (the last frame stays) |

GPUI hears `visible` while the page shows and the canvas is in view, `active` while also the page is active and the
window holds the focus. The focus is the last window clicked or whose IME mirror took focus, as a desktop's key
window; a window opened with `focus` takes it. Page states are [web-lifecycle.md](web-lifecycle.md)'s.

## Checks

- `scripts/patch-test.sh island_state`: `frame_loop` (9 rows) and `window_status` (11 rows), in CI's patch-tests.
- [islands-check.sh](../scripts/islands-check.sh) `<site dir>` (CI's `docs site` job, headless Chromium) runs
  [islands-check.mjs](../scripts/islands-check.mjs): on the overlays page every island live, its own window, all
  drawn at once, a semantics tree in each with unique ids, `touch-action` per island; on the sliders page the
  spinner draws in view and, with every island out of view, no canvas draws and no animation frame runs.

Measured 2026-12-04, headless Chromium 158 (WebGL2 fallback), release build without wasm-opt: spinner 60 fps,
progress 30 fps beside it, static demos 0 fps idle; every island out of view: 0 rAF callbacks in 5 s, main thread
0.06 % busy (main before: the one live spinner kept 60 rAF/s, 3.4 %). wasm +29.9 KB (+0.13 %), gzip +6.7 KB.
