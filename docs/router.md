# Router: typed pages, links and addresses

`parallax::router` (crate [parallax-router](../crates/router/src/lib.rs)) puts an app's pages behind one enum and a table of
addresses, on top of the [navigator](motion-navigator.md). It is optional: an app may still drive a `Navigator` itself.
Links, notifications, widgets, icon actions, files, the browser's address and back all end in the same table. Ported from
go_router ([ledger](../third_party/flutter/PORTED.md)). Working app: [examples/router](../examples/router/src/lib.rs).

```rust
#[derive(Clone, PartialEq)]
enum Page { List, Note { id: u32 }, NotFound }

let table = PageTable::new([
    PageRow::new("/", |_| Some(Page::List), |page| (*page == Page::List).then(PageValues::new)),
    PageRow::new("/notes/{id}", |values| Some(Page::Note { id: values.get("id")? }), |page| match page {
        Page::Note { id } => Some(PageValues::new().with("id", id)),
        _ => None,
    }).over(|_| Page::List), // a link to a note has the list under it
], |_path| Page::NotFound)?;
let config = RouterConfig::new(table, |opening, _, cx| route_of(opening, cx)); // each page as a `Route`
let router = parallax::router::open_router(config, |_opened, _| None, window, cx);
router.update(cx, |router, cx| router.push(Page::Note { id: 3 }, window, cx));
```

The window draws `router.read(cx).navigator()`.

## The table

A row says both ways: `values → page` (`None` refuses, so `/notes/abc` is an unknown page) and `page → values`. `{name}` is a
part of the path, `{*name}` its rest ([matchit](https://docs.rs/matchit)); a value the pattern does not name goes to the
query. `PageTable::parse(path)` and `path(&page)` need no window. Two rows that match the same address are `Error::Pattern`
at start-up. A page no row writes is logged and gets `/`. Values are percent-encoded and decoded once.

## Moving

| Call | Pages | Browser's history |
|---|---|---|
| `push(page)` | on top of what is there | a new entry |
| `replace(page)` | instead of the top one | the same entry |
| `go(page)`, a link, a notification | the page over those its row names; pages that stay keep their view | a new entry |
| `pop()`, a back key or swipe | one less | a new entry (go_router's rule) |
| the browser's back and forward | what that entry had | the browser's |

`RouterConfig::redirect(|page, cx| ..)` may answer another page (sign in first); it is asked of its own answer too, at most
`REDIRECT_LIMIT` (5) times; a loop is logged and shows the unknown page. When its answers change, call `refresh`.
The browser's back does not ask a route's `can_pop`, as in Flutter: the browser has already moved.

## What opens the app

`open_router` takes the app's one [`on_app_opened`](app-opened.md) handler. `myapp://notes/3` and
`https://example.com/notes/3` are `/notes/3`. Anything else opens a page when its `page` is an address in the table; the
closure may name the page itself. A link comes from anyone: check its values, and never let an address alone do something.
The app declares its scheme: see [the example's manifest](../examples/router/Cargo.toml).

On Android another app's link can start a second Activity while the first lives
([android-multi-window.md](android-multi-window.md)); the link goes to the newest router.

## Coming back after the OS ended the app

`RouterConfig::restore(Restore::new(env!("CARGO_PKG_VERSION")))` keeps the pages' addresses, and `opening.state`
(`PageState::save` and `load`) one small serde value per page:

| Target | Kept in |
|---|---|
| Android | the Activity's saved instance state ([android-lifecycle.md](android-lifecycle.md#saved-state)) |
| iOS | the scene's `stateRestorationActivity` ([patch 0246](../patches/0246-restoration-data.patch)) |
| Web | the history entry's state, always on: a reload is the same thing ([web-history.md](web-history.md)) |
| Desktop | `desktop_file(path)`, off without it |

**Never save a password, a token or anything secret**: it is plain text on the device. All pages together are at most
`MAX_SAVED_BYTES` (64 KiB), else `Error::SavedStateTooLarge`. What comes back is read as untrusted input: text that does not
parse, or that another app version wrote, starts the app fresh, and every address passes the table and the redirect again.
Saving waits 500 ms after a change, and happens at once when the app leaves the screen. A person who closes the app from
the recents list gets a fresh start, by the OS's own rule.

## On the web

The address is `web.base` and the page's path. `cargo parallax build web` writes the `404.html` GitHub Pages answers unknown
paths with; other hosts need a rule that does the same ([cli-web.md](cli-web.md#pages-at-their-own-address)).

---
*Last updated: 2026-12-26 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
