# Web: the browser's history

How the browser's back button goes back in a GPUI app's page stack. An app without a router gets Flutter's single-entry
history ([patch 0101](../patches/0101-web-browser-history.patch), the trap below); one with the [router](router.md) an entry
and an address per page ([patch 0245](../patches/0245-web-entry-per-page-history.patch), last section). Ledger row:
[PORTED.md](../third_party/flutter/PORTED.md). The navigator side: [motion-navigator.md](motion-navigator-back.md).

## How it works

- **Installed on demand.** The navigator calls `Window::set_framework_handles_back` ([patch 0100](../patches/0100-framework-handles-back.patch));
  gpui_platform_web's `true` installs the history, as Flutter's Navigator selects the single-entry history. It stays while it
  listens: the app's answer to each back press decides whether the page leaves. After an exit that could not leave
  (the page was the tab's first entry) it is disposed, and the app's next `true` installs it again. A page loaded on
  its flutter entry (a reload) installs it at once, so its first back press is the app's. An app without a page stack
  never installs it and the browser's history is untouched.
- **The trap** (`browser_history.rs`, pure, in the patch): the entry the page landed on is marked
  `{origin: true, state}` and a `{flutter: true}` entry is pushed on top, at the same URL (no reload: a page reloaded
  on its flutter entry keeps it). The back button lands on the origin with a `popstate`.
- **The question** (`url_strategy.rs`): `popRoute` is a back press, a `BackGestureEvent` with `source: Key` at
  `BackGestureEvent::key_press_position` (`Started`, then `Committed` when claimed). Claimed: the flutter entry is pushed
  again, ready for the next back. Not claimed (the first route): the origin's own state is restored and the browser
  goes back for real, leaving the app.
- **A user-made entry** (the user edits the URL's hash): removed with `history.back()`, back to the flutter entry.
- **In-app pops** need no history change: there is one entry whatever the stack's depth, so forward never returns to
  a popped page. The URL does not follow the pages; with the router it does.

Behaviour as data: `setup` and `on_pop_state` return `HistoryCall` lists, one `run` executes them against a
`UrlStrategy` (the browser's, or the tests' port of Flutter's `TestUrlStrategy`). To change a reaction: its row in
`on_pop_state` and in `browser_history::tests`.

## An entry per page: the router

`Window::follow_route_information` (the router calls it) puts Flutter's `MultiEntriesBrowserHistory` in the trap's place for
good; a trap already set is taken down. `Window::set_route_information` then writes the page's address and state, as a new
entry or over the current one. The entry's state is `{serialCount, state}`; when the browser moves to another entry, the
app is told its address and state, and an entry without a serial count (an address the person typed after `#`) gets the
next one. The address is `<base href>`'s path and the page's, `/index.html` is `/`. A host page without a `<base>` gets one,
the directory it was loaded from, since `./pkg/` must not follow the address.

## Checking it

- The router by hand on [examples/router](../examples/router/src/lib.rs), `cargo parallax run web`: open `/notes/3`, push, back,
  forward, reload, then the same with `base = "/app/"` under `[web]`.
- `scripts/patch-test.sh browser_history`: one row per Flutter `SingleEntryBrowserHistory` test (route names dropped).
- [web-back-check.mjs](../scripts/web-back-check.mjs) in headless Chromium: serve the demo
  (`cargo parallax build web` in `examples/motion`, then any static server on `target/parallax/web/motion`), start
  `chromium --headless=new --remote-debugging-port=9580 about:blank` and run
  `node scripts/web-back-check.mjs http://127.0.0.1:<port>/ 9580`. Three cases, each in a fresh tab: *back pops*
  (push, `history.back()` pops the page, `motion: navigator DidPop`, and stays on the flutter entry; a second back
  leaves for `about:blank`), *reload* (push, back, reload: the root route on the flutter entry, and one back leaves)
  and *exit then push* (the demo as the tab's first entry: push, back, back with nowhere to go, push: the flutter
  entry is back and the next back pops). It taps the Pages tab and Push button found by accessible name in the
  semantics tree ([web-a11y.md](web-a11y.md)). CI's `gate5 web` runs it on the motion demo.
- Owner check, a real browser: the back button and the mouse's back button, after clicking in the page. Chrome skips
  history entries a page added without a user gesture when the user presses back; the flutter entry is pushed on the
  first push, which follows a click.

## Not yet

- Same-document entries below the origin (an earlier hash change on the page) are walked back one by one on exit,
  each a back press of its own; Flutter's single-entry history does the same.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
