# Media inlays in the browser

What is behind the kinds of [inlay-media.md](inlay-media.md) on the web: Rust on DOM elements under GPUI's canvas
([native-view-web.md](native-view-web.md)). Pay has no web kind.

**One element, moved.** A session's `<iframe>`, a player's or camera's `<video>` belongs to the object. A view is a box the
element moves into, with `moveBefore` where the browser has it; elsewhere a moved page loads again and a video leaves
picture in picture. Without a view the element waits in a hidden `<parallax-parked>`.

## Web

An `<iframe>`: [web.rs](../plugins/inlay-web/src/web.rs). **The browser hides another site's page from the app:**

| | The app's own site, or `html` | Another site |
|---|---|---|
| `state` | The page's | The URL the app asked for, no title |
| `can_go_back`, `back` | Right with the Navigation API | Counted from the loads; `back` moves the app page's shared history |
| `scripts`, `evaluate` | Run; before the page's own only with `html` | Never; `evaluate` answers `ok: false` |
| `opened` | Links to other windows and `external_schemes` | The browser opens them itself |
| `message` | `window.parallax.postMessage(text)` | Only if the page sends `parent.postMessage({ parallax: { message: text } }, "*")` |
| `stop`, `insets` | Work | Do nothing |

A page that can't be reached looks loaded: `failed` can't say. A site may refuse to be framed (`X-Frame-Options`).
`user_agent`, `inspectable` and `swipe_navigation` do nothing. `private` needs `credentialless` frames (Chromium); elsewhere
`failed`. A page can't take the app's page elsewhere, nor use the app's camera, microphone or place.

## Video

`<video>`: [web.rs](../plugins/inlay-video/src/web.rs).

- Plays what the browser does: MP4 and WebM, HLS in Safari and new Chromium, no DASH, no protected video (`failed`), no
  `headers`.
- Sound can't start before the person has touched the page: `playing(false)` comes back at once. Start muted.
- `auto_picture_in_picture` is Safari's alone; `enter_picture_in_picture` must follow the person's click.

## Map

MapLibre GL JS 4 or 5: [web.rs](../plugins/inlay-map/src/web.rs). **The app brings it**; nothing is loaded from a CDN. Either put `maplibre-gl.js` and
`maplibre-gl.css` in the app's assets (`assets/` next to `index.html`, [cli-assets.md](cli-assets.md)), or load both in the
app's own `web.index` page, from any URL. With neither, the map breaks and the log says so. A style that does not load
gives `failed` and leaves the poster; tiles that don't come leave gaps.

`maplibre_style` is the style; `style` does nothing. The contract's zoom counts 256 px tiles, MapLibre 512: one less. Pitch
goes to 60°.

## Camera

getUserMedia: [web.rs](../plugins/inlay-camera/src/web.rs). The page needs HTTPS. Photos are JPEG `blob:` URLs of the video's frame; the
browser keeps each until the app gives it back with `URL.revokeObjectURL`. Scanning needs
`BarcodeDetector` (Chromium on Android and macOS); elsewhere the page may bring one under that name, else `failed`.
`torch` and `zoom` work where the track has them.

## PDF

The browser's viewer in an `<iframe>`: [web.rs](../plugins/inlay-pdf/src/web.rs). It tells nothing: no `opened`, `page` or `link`, and it asks for the
password itself. A phone's browser without a viewer gives `failed`; Safari on iOS shows the first page.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.8.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
